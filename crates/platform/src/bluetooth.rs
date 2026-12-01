//! Bluetooth (`Windows.Devices.Bluetooth` / `Windows.Devices.Enumeration`): adapter, thiết bị đã ghép đôi,
//! tìm thiết bị chưa ghép đôi (`DeviceWatcher`), ghép đôi tuỳ biến (`DeviceInformationCustomPairing`).
//! Hàm chặn (`.join()`): chỉ gọi ở luồng phụ (`run_in_background`, COM MTA). `Discovery` / `Pairing` dựng ở luồng
//! phụ rồi đưa về luồng island; drop ở đó được (đối tượng WinRT agile). Callback của Windows chạy ở luồng hệ thống,
//! bọc `catch_unwind`, chỉ gọi closure của bên đăng ký (thường là `post_to`).
//! Mã ghép đôi / PIN không bao giờ ghi log.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::worker::guard_callback;

use windows::core::{Error, Interface, Result, HRESULT, HSTRING};
use windows::Devices::Bluetooth::{BluetoothAdapter, BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{
    DeviceInformation, DeviceInformationCustomPairing, DeviceInformationKind, DeviceInformationUpdate,
    DevicePairingKinds, DevicePairingRequestedEventArgs, DevicePairingResult, DevicePairingResultStatus,
    DeviceWatcher, DeviceWatcherStatus,
};
use windows::Foundation::{Deferral, IReference, TypedEventHandler};
use windows_collections::IIterable;
use windows_future::{AsyncOperationCompletedHandler, AsyncStatus, IAsyncOperation};
use windypill_core::log;
use windypill_core::panel::bluetooth::{kind_from_cod, BtDevice, BtKind, PairOutcome, PairPrompt};

/// `E_NOTIMPL`.
const E_NOTIMPL: HRESULT = HRESULT(0x8000_4001_u32 as i32);
/// Class of device của thiết bị AEP Bluetooth Classic.
const COD_PROP: &str = "System.Devices.Aep.Bluetooth.Cod";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Callback panic giữa chừng không làm hỏng dữ liệu (chỉ thay/take): dùng tiếp.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Gọi từ callback WinRT (luồng threadpool của hệ thống): `guard_callback` bắt panic (không vượt FFI) và đánh dấu
/// luồng để hook panic không trả taskbar khi app vẫn chạy.
fn guarded(what: &str, f: impl FnOnce()) {
    if guard_callback(f).is_none() {
        log::line(&format!("bt_callback_panicked {what}"));
    }
}

/// Máy có adapter Bluetooth (adapter mặc định đọc được).
pub fn adapter_present() -> bool {
    match BluetoothAdapter::GetDefaultAsync().and_then(|op| op.join()) {
        Ok(_) => true,
        Err(e) => {
            log::line(&format!("bt_no_adapter {:#x}", e.code().0));
            false
        }
    }
}

/// Loại thiết bị LE theo nhóm Appearance (bit 6..=15): 1 điện thoại, 15 HID.
fn kind_from_appearance(raw: u16) -> BtKind {
    match raw >> 6 {
        1 => BtKind::Phone,
        15 => BtKind::Input,
        _ => BtKind::Other,
    }
}

/// Thiết bị đã ghép đôi (Classic + LE, trùng địa chỉ giữ bản Classic), đang nối lên trước rồi theo tên.
/// Trạng thái nối đọc từ `ConnectionStatus` (Ruling Task 12: devnode có sẵn cả khi đã ngắt). Lỗi: log, trả phần
/// đọc được.
pub fn paired_devices() -> Vec<BtDevice> {
    let mut out = Vec::new();
    let mut addrs = HashSet::new();
    if let Err(e) = paired_classic(&mut out, &mut addrs) {
        log::line(&format!("bt_paired_classic_failed {:#x}", e.code().0));
    }
    if let Err(e) = paired_le(&mut out, &mut addrs) {
        log::line(&format!("bt_paired_le_failed {:#x}", e.code().0));
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

fn paired_classic(out: &mut Vec<BtDevice>, addrs: &mut HashSet<u64>) -> Result<()> {
    let sel = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
    for di in DeviceInformation::FindAllAsyncAqsFilter(&sel)?.join()? {
        let id = di.Id()?;
        let name = di.Name().map(|n| n.to_string_lossy()).unwrap_or_default();
        match BluetoothDevice::FromIdAsync(&id).and_then(|op| op.join()) {
            Ok(d) => {
                addrs.insert(d.BluetoothAddress().unwrap_or(0));
                let cod = d.ClassOfDevice().and_then(|c| c.RawValue()).unwrap_or(0);
                let name = d.Name().map(|n| n.to_string_lossy()).ok().filter(|n| !n.is_empty()).unwrap_or(name);
                out.push(BtDevice {
                    id: id.to_string_lossy(),
                    name,
                    kind: kind_from_cod(cod),
                    connected: d.ConnectionStatus() == Ok(BluetoothConnectionStatus::Connected),
                });
            }
            Err(e) => {
                log::line(&format!("bt_device_open_failed {:#x}", e.code().0));
                out.push(BtDevice { id: id.to_string_lossy(), name, kind: BtKind::Other, connected: false });
            }
        }
    }
    Ok(())
}

fn paired_le(out: &mut Vec<BtDevice>, addrs: &mut HashSet<u64>) -> Result<()> {
    let sel = BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?;
    for di in DeviceInformation::FindAllAsyncAqsFilter(&sel)?.join()? {
        let id = di.Id()?;
        let d = match BluetoothLEDevice::FromIdAsync(&id).and_then(|op| op.join()) {
            Ok(d) => d,
            Err(e) => {
                log::line(&format!("bt_le_device_open_failed {:#x}", e.code().0));
                continue;
            }
        };
        let addr = d.BluetoothAddress().unwrap_or(0);
        if !addrs.insert(addr) {
            continue;
        }
        let name = d.Name().or_else(|_| di.Name()).map(|n| n.to_string_lossy()).unwrap_or_default();
        let appearance = d.Appearance().and_then(|a| a.RawValue()).unwrap_or(0);
        out.push(BtDevice {
            id: id.to_string_lossy(),
            name,
            kind: kind_from_appearance(appearance),
            connected: d.ConnectionStatus() == Ok(BluetoothConnectionStatus::Connected),
        });
    }
    Ok(())
}

/// Chưa có cách nối tai nghe đã kiểm chứng (Ruling Task 12): app dùng `BluetoothModel::new(false)`, nút "Nối"
/// mở Settings, nên hàm này không được gọi. Luôn trả lỗi `E_NOTIMPL`.
pub fn connect_audio(_id: &str) -> Result<()> {
    Err(Error::new(E_NOTIMPL, "bluetooth audio connect not verified (Task 12)"))
}

/// Như `connect_audio`.
pub fn disconnect_audio(_id: &str) -> Result<()> {
    Err(Error::new(E_NOTIMPL, "bluetooth audio disconnect not verified (Task 12)"))
}

pub enum DiscoveryEvent {
    Found(BtDevice),
    Lost(String),
}

type OnDiscovery = Arc<dyn Fn(DiscoveryEvent) + Send + Sync>;
type Seen = Arc<Mutex<HashMap<String, DeviceInformation>>>;

/// Tìm thiết bị Bluetooth Classic chưa ghép đôi ở gần. Drop: gỡ callback, dừng watcher (Windows thôi tìm).
pub struct Discovery {
    watcher: DeviceWatcher,
    /// Added / Updated / Removed; `None` = chưa đăng ký (lỗi giữa chừng lúc dựng).
    tokens: [Option<i64>; 3],
}

/// Thiết bị từ thông tin AEP; chưa có tên thì chưa hiện (thường `Updated` mang tên tới sau).
fn found_device(di: &DeviceInformation) -> Option<BtDevice> {
    let name = di.Name().ok()?.to_string_lossy();
    if name.trim().is_empty() {
        return None;
    }
    let cod = di
        .Properties()
        .and_then(|p| p.Lookup(&HSTRING::from(COD_PROP)))
        .and_then(|v| v.cast::<IReference<u32>>())
        .and_then(|r| r.Value())
        .unwrap_or(0);
    Some(BtDevice { id: di.Id().ok()?.to_string_lossy(), name, kind: kind_from_cod(cod), connected: false })
}

/// Bắt đầu tìm; `on` chạy ở luồng hệ thống. Gọi ở luồng phụ.
pub fn start_discovery(on: Box<dyn Fn(DiscoveryEvent) + Send + Sync>) -> Result<Discovery> {
    let on: OnDiscovery = Arc::from(on);
    let sel = BluetoothDevice::GetDeviceSelectorFromPairingState(false)?;
    let props: IIterable<HSTRING> = vec![HSTRING::from(COD_PROP)].into();
    let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
        &sel,
        &props,
        DeviceInformationKind::AssociationEndpoint,
    )?;
    let seen: Seen = Arc::new(Mutex::new(HashMap::new()));
    // Guard dựng trước: lỗi ở bất kỳ bước nào sau đây (`?`) thì Drop gỡ những callback đã đăng ký.
    let mut d = Discovery { watcher, tokens: [None; 3] };

    let (s, o) = (seen.clone(), on.clone());
    d.tokens[0] = Some(d.watcher.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_, di| {
        guarded("added", || {
            let Ok(di) = di.ok() else { return };
            let Ok(id) = di.Id() else { return };
            lock(&s).insert(id.to_string_lossy(), di.clone());
            if let Some(d) = found_device(di) {
                o(DiscoveryEvent::Found(d));
            }
        });
        Ok(())
    }))?);

    let (s, o) = (seen.clone(), on.clone());
    d.tokens[1] = Some(d.watcher.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, u| {
        guarded("updated", || {
            let Ok(u) = u.ok() else { return };
            let Ok(id) = u.Id() else { return };
            let dev = {
                let map = lock(&s);
                let Some(di) = map.get(&id.to_string_lossy()) else { return };
                if di.Update(u).is_err() {
                    return;
                }
                found_device(di)
            };
            if let Some(d) = dev {
                o(DiscoveryEvent::Found(d));
            }
        });
        Ok(())
    }))?);

    let (s, o) = (seen, on);
    d.tokens[2] = Some(d.watcher.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, u| {
        guarded("removed", || {
            let Ok(u) = u.ok() else { return };
            let Ok(id) = u.Id() else { return };
            let id = id.to_string_lossy();
            lock(&s).remove(&id);
            o(DiscoveryEvent::Lost(id));
        });
        Ok(())
    }))?);

    d.watcher.Start()?;
    Ok(d)
}

impl Drop for Discovery {
    fn drop(&mut self) {
        let w = &self.watcher;
        if let Some(t) = self.tokens[0] {
            let _ = w.RemoveAdded(t);
        }
        if let Some(t) = self.tokens[1] {
            let _ = w.RemoveUpdated(t);
        }
        if let Some(t) = self.tokens[2] {
            let _ = w.RemoveRemoved(t);
        }
        if matches!(w.Status(), Ok(DeviceWatcherStatus::Started | DeviceWatcherStatus::EnumerationCompleted)) {
            if let Err(e) = w.Stop() {
                log::line(&format!("bt_discovery_stop_failed {:#x}", e.code().0));
            }
        }
    }
}

/// Lời hỏi đang chờ người dùng trả lời: Windows chờ tới khi `deferral` xong.
struct Pending {
    args: DevicePairingRequestedEventArgs,
    deferral: Deferral,
}

struct PairState {
    pending: Option<Pending>,
    /// Lượt ghép đôi đã có kết quả (không huỷ nữa).
    finished: bool,
}

/// Một lượt ghép đôi. Lời hỏi tới `on_prompt`; ConfirmOnly / ConfirmPinMatch / ProvidePin giữ args + deferral tới
/// `respond`; DisplayPin tự `Accept` (người dùng gõ mã trên thiết bị, Ruling Task 13). Kết quả cuối tới `on_done`
/// một lần. Drop: từ chối lời hỏi đang chờ, huỷ lượt ghép nếu chưa xong, gỡ callback.
pub struct Pairing {
    custom: DeviceInformationCustomPairing,
    token: i64,
    op: IAsyncOperation<DevicePairingResult>,
    state: Arc<Mutex<PairState>>,
}

fn on_request(args: &DevicePairingRequestedEventArgs, state: &Mutex<PairState>, on_prompt: &(dyn Fn(PairPrompt) + Send + Sync)) -> Result<()> {
    let kind = args.PairingKind()?;
    let prompt = if kind == DevicePairingKinds::DisplayPin {
        args.Accept()?;
        on_prompt(PairPrompt::DisplayPin(args.Pin()?.to_string_lossy()));
        return Ok(());
    } else if kind == DevicePairingKinds::ConfirmOnly {
        PairPrompt::ConfirmOnly
    } else if kind == DevicePairingKinds::ConfirmPinMatch {
        PairPrompt::ConfirmPinMatch(args.Pin()?.to_string_lossy())
    } else if kind == DevicePairingKinds::ProvidePin {
        PairPrompt::ProvidePin
    } else {
        // Không xin kiểu khác; không Accept → Windows báo ghép đôi thất bại.
        log::line(&format!("bt_pair_kind_unsupported {}", kind.0));
        return Ok(());
    };
    let deferral = args.GetDeferral()?;
    let old = lock(state).pending.replace(Pending { args: args.clone(), deferral });
    if let Some(old) = old {
        let _ = old.deferral.Complete();
    }
    on_prompt(prompt);
    Ok(())
}

fn outcome(op: Option<&IAsyncOperation<DevicePairingResult>>, status: AsyncStatus) -> PairOutcome {
    if status == AsyncStatus::Canceled {
        return PairOutcome::Failed("canceled".to_owned());
    }
    if status != AsyncStatus::Completed {
        return PairOutcome::Failed(format!("async status {}", status.0));
    }
    let r = op.ok_or_else(Error::empty).and_then(|op| op.GetResults()).and_then(|r| r.Status());
    match r {
        Ok(DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired) => PairOutcome::Paired,
        Ok(s) => PairOutcome::Failed(format!("status {}", s.0)),
        Err(e) => PairOutcome::Failed(format!("{:#x}", e.code().0)),
    }
}

impl Pairing {
    /// Bắt đầu ghép đôi thiết bị `id` (id AEP từ `Discovery`). Gọi ở luồng phụ (đọc `DeviceInformation` chặn).
    /// `on_prompt` / `on_done` chạy ở luồng hệ thống.
    pub fn start(
        id: &str,
        on_prompt: Box<dyn Fn(PairPrompt) + Send + Sync>,
        on_done: Box<dyn FnOnce(PairOutcome) + Send>,
    ) -> Result<Pairing> {
        let di = DeviceInformation::CreateFromIdAsync(&HSTRING::from(id))?.join()?;
        let custom = di.Pairing()?.Custom()?;
        let state = Arc::new(Mutex::new(PairState { pending: None, finished: false }));
        let s = state.clone();
        let handler = TypedEventHandler::<DeviceInformationCustomPairing, DevicePairingRequestedEventArgs>::new(
            move |_, args| {
                guarded("pairing_requested", || {
                    let Ok(args) = args.ok() else { return };
                    if let Err(e) = on_request(args, &s, on_prompt.as_ref()) {
                        log::line(&format!("bt_pair_request_failed {:#x}", e.code().0));
                    }
                });
                Ok(())
            },
        );
        let token = custom.PairingRequested(&handler)?;
        let kinds = DevicePairingKinds::ConfirmOnly
            | DevicePairingKinds::DisplayPin
            | DevicePairingKinds::ConfirmPinMatch
            | DevicePairingKinds::ProvidePin;
        let op = match custom.PairAsync(kinds) {
            Ok(op) => op,
            Err(e) => {
                let _ = custom.RemovePairingRequested(token);
                return Err(e);
            }
        };
        let pairing = Pairing { custom, token, op, state };
        let s = pairing.state.clone();
        let done = Mutex::new(Some(on_done));
        pairing.op.SetCompleted(&AsyncOperationCompletedHandler::<DevicePairingResult>::new(move |op, status| {
            guarded("pairing_completed", || {
                let o = outcome(op.ok().ok(), status);
                {
                    let mut st = lock(&s);
                    st.finished = true;
                    if let Some(p) = st.pending.take() {
                        let _ = p.deferral.Complete();
                    }
                }
                if let Some(f) = lock(&done).take() {
                    f(o);
                }
            });
            Ok(())
        }))?;
        Ok(pairing)
    }

    /// Trả lời lời hỏi đang chờ. `accept == false`: từ chối và huỷ lượt ghép (kể cả khi chưa có lời hỏi).
    /// PIN chỉ đưa cho Windows (`AcceptWithPin`); bên gọi xoá bộ đệm của mình.
    pub fn respond(&self, accept: bool, pin: Option<&str>) {
        let (pending, finished) = {
            let mut st = lock(&self.state);
            (st.pending.take(), st.finished)
        };
        if let Some(p) = pending {
            if accept {
                let r = match pin {
                    Some(pin) => p.args.AcceptWithPin(&HSTRING::from(pin)),
                    None => p.args.Accept(),
                };
                if let Err(e) = r {
                    log::line(&format!("bt_pair_accept_failed {:#x}", e.code().0));
                }
            }
            if let Err(e) = p.deferral.Complete() {
                log::line(&format!("bt_pair_deferral_failed {:#x}", e.code().0));
            }
        } else if accept {
            log::line("bt_pair_respond_no_prompt");
        }
        if !accept && !finished {
            if let Err(e) = self.op.Cancel() {
                log::line(&format!("bt_pair_cancel_failed {:#x}", e.code().0));
            }
        }
    }
}

impl Drop for Pairing {
    fn drop(&mut self) {
        self.respond(false, None);
        let _ = self.custom.RemovePairingRequested(self.token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_kinds() {
        assert_eq!(kind_from_appearance(0x03C2), BtKind::Input); // HID mouse
        assert_eq!(kind_from_appearance(0x0040), BtKind::Phone);
        assert_eq!(kind_from_appearance(0), BtKind::Other);
    }

    #[test]
    fn audio_connect_is_not_implemented() {
        assert_eq!(connect_audio("x").unwrap_err().code(), E_NOTIMPL);
        assert_eq!(disconnect_audio("x").unwrap_err().code(), E_NOTIMPL);
    }

    /// Chỉ đọc (không tìm, không ghép đôi). Chạy tay:
    /// `cargo test -p windypill-platform bluetooth -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn read_adapter_and_paired() {
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) }
            .ok()
            .unwrap();
        let t = std::time::Instant::now();
        println!("adapter={} in {} ms", adapter_present(), t.elapsed().as_millis());
        let t = std::time::Instant::now();
        let v = paired_devices();
        println!("paired={} in {} ms", v.len(), t.elapsed().as_millis());
        for d in v {
            println!("  {:?} connected={}", d.kind, d.connected);
        }
    }
}

//! Bluetooth (`Windows.Devices.Bluetooth` / `Windows.Devices.Enumeration`): adapter, thiết bị đã ghép đôi, nối /
//! ngắt tai nghe (KS one-shot), quên thiết bị. Ghép đôi thiết bị mới làm trong Settings (Ruling C2).
//! Hàm chặn (`.join()`): chỉ gọi ở luồng phụ (`run_in_background`, COM MTA).

use std::collections::HashSet;

use windows::core::{Error, Result, HRESULT, HSTRING};
use windows::Devices::Bluetooth::{BluetoothAdapter, BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{DeviceInformation, DeviceUnpairingResultStatus};
use windypill_core::log;
use windypill_core::panel::bluetooth::{kind_from_cod, BtDevice, BtKind};

/// `E_NOTIMPL`.
const E_NOTIMPL: HRESULT = HRESULT(0x8000_4001_u32 as i32);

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

/// Nối lại tai nghe đã ghép đôi `id` (id WinRT từ `paired_devices`) rồi chờ `ConnectionStatus == Connected`
/// (≤ 10 s). Chặn: gọi ở luồng phụ. Tai nghe tắt / ngoài tầm → lỗi `ERROR_TIMEOUT`. Xem `ks_audio`.
pub fn connect_audio(id: &str) -> Result<()> {
    ks_audio(id, true)
}

/// Ngắt tai nghe `id` rồi chờ `ConnectionStatus == Disconnected` (≤ 5 s; đo được ~0,3 s). Chặn: luồng phụ.
pub fn disconnect_audio(id: &str) -> Result<()> {
    ks_audio(id, false)
}

/// Quên (bỏ ghép đôi) thiết bị `id` (id WinRT từ `paired_devices`, Classic hoặc LE):
/// `DeviceInformation::CreateFromIdAsync(id).Pairing().UnpairAsync()` (Ruling spike BT 2). `Unpaired` /
/// `AlreadyUnpaired` = được. Chặn: gọi ở luồng phụ.
pub fn forget(id: &str) -> Result<()> {
    let di = DeviceInformation::CreateFromIdAsync(&HSTRING::from(id))?.join()?;
    let status = di.Pairing()?.UnpairAsync()?.join()?.Status()?;
    match status {
        DeviceUnpairingResultStatus::Unpaired | DeviceUnpairingResultStatus::AlreadyUnpaired => Ok(()),
        s => Err(Error::new(E_BT_UNPAIR, format!("unpair status {}", s.0))),
    }
}

/// `E_FAIL`: bỏ ghép đôi trả trạng thái lỗi.
const E_BT_UNPAIR: HRESULT = HRESULT(0x8000_4005_u32 as i32);

/// `ERROR_TIMEOUT` (1460) dạng HRESULT.
const E_BT_TIMEOUT: HRESULT = HRESULT(0x8007_05B4_u32 as i32);

/// Spike 2 (EDIFIER T10, Windows 10): gửi `KSPROPSETID_BtAudio` ONESHOT_RECONNECT / ONESHOT_DISCONNECT tới **mọi**
/// KS filter âm thanh (`KSCATEGORY_AUDIO`) cùng `DEVPKEY_Device_ContainerId` với thiết bị — A2DP (`BTHENUM\{0000110B…}`,
/// đường dẫn có địa chỉ) và HFP (`BTHHFENUM\BTHHFPAUDIO`, đường dẫn không có địa chỉ). Chỉ A2DP thì không ngắt được
/// (HFP giữ liên kết). Rồi chờ WinRT `ConnectionStatus`.
fn ks_audio(id: &str, connect: bool) -> Result<()> {
    let dev = BluetoothDevice::FromIdAsync(&HSTRING::from(id))?.join()?;
    let addr = format!("{:012x}", dev.BluetoothAddress()? & 0xFFFF_FFFF_FFFF);
    let filters = ks::device_filters(&addr);
    if filters.is_empty() {
        return Err(Error::new(E_NOTIMPL, "no bluetooth audio KS filter for device"));
    }
    let prop = if connect { ks::ONESHOT_RECONNECT } else { ks::ONESHOT_DISCONNECT };
    let mut sent = 0;
    let mut last_err = None;
    for f in &filters {
        match ks::oneshot(f, prop) {
            Ok(()) => sent += 1,
            Err(e) => last_err = Some(e),
        }
    }
    if sent == 0 {
        return Err(last_err.unwrap_or_else(Error::empty));
    }
    let want = if connect { BluetoothConnectionStatus::Connected } else { BluetoothConnectionStatus::Disconnected };
    let limit = std::time::Duration::from_secs(if connect { 10 } else { 5 });
    let t = std::time::Instant::now();
    while t.elapsed() < limit {
        if dev.ConnectionStatus() == Ok(want) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err(Error::new(E_BT_TIMEOUT, "bluetooth audio connection status did not change"))
}

/// KS filter âm thanh của tai nghe Bluetooth (SetupAPI) và IOCTL_KS_PROPERTY (như `IKsControl::KsProperty`).
mod ks {
    use windows::core::{Result, GUID, HSTRING, PCWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
        SetupDiGetDevicePropertyW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
    };
    use windows::Win32::Devices::Properties::{DEVPKEY_Device_ContainerId, DEVPROPTYPE};
    use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Threading::CreateEventW;
    use windows::Win32::System::IO::{DeviceIoControl, GetOverlappedResult, OVERLAPPED};

    /// {6994AD04-93EF-11D0-A3CC-00A0C9223196}
    const KSCATEGORY_AUDIO: GUID = GUID::from_u128(0x6994ad04_93ef_11d0_a3cc_00a0c9223196);
    /// {7FA06C40-B8F6-4C7E-8556-E8C33A12E54D} (ksmedia.h)
    const KSPROPSETID_BT_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
    pub const ONESHOT_RECONNECT: u32 = 0;
    pub const ONESHOT_DISCONNECT: u32 = 1;
    const KSPROPERTY_TYPE_GET: u32 = 1;
    /// CTL_CODE(FILE_DEVICE_KS, 0, METHOD_NEITHER, FILE_ANY_ACCESS)
    const IOCTL_KS_PROPERTY: u32 = 0x002f_0003;

    #[repr(C)]
    struct KsProperty {
        set: GUID,
        id: u32,
        flags: u32,
    }

    /// Đường dẫn interface của mọi KS filter âm thanh cùng ContainerId với filter có `addr` (12 hex thường) trong
    /// đường dẫn.
    pub fn device_filters(addr: &str) -> Vec<String> {
        let all = all_filters();
        let Some(c) = all.iter().find(|(p, _)| p.to_ascii_lowercase().contains(addr)).and_then(|f| f.1) else {
            return Vec::new();
        };
        all.into_iter().filter(|f| f.1 == Some(c)).map(|f| f.0).collect()
    }

    fn all_filters() -> Vec<(String, Option<GUID>)> {
        let mut out = Vec::new();
        unsafe {
            let Ok(set) =
                SetupDiGetClassDevsW(Some(&KSCATEGORY_AUDIO), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
            else {
                return out;
            };
            let mut i = 0;
            loop {
                let mut ifd =
                    SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
                if SetupDiEnumDeviceInterfaces(set, None, &KSCATEGORY_AUDIO, i, &mut ifd).is_err() {
                    break;
                }
                i += 1;
                let mut need = 0u32;
                let _ = SetupDiGetDeviceInterfaceDetailW(set, &ifd, None, 0, Some(&mut need), None);
                if (need as usize) < size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() {
                    continue;
                }
                // Bộ đệm u64 để căn hàng; cbSize là cỡ phần đầu cố định.
                let mut buf = vec![0u64; (need as usize).div_ceil(8)];
                let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                let mut dev = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
                if SetupDiGetDeviceInterfaceDetailW(set, &ifd, Some(detail), need, None, Some(&mut dev)).is_err() {
                    continue;
                }
                let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
                let w = std::slice::from_raw_parts(path_ptr, (need as usize - 4) / 2);
                let n = w.iter().position(|&c| c == 0).unwrap_or(w.len());
                let path = String::from_utf16_lossy(&w[..n]);
                let mut ty = DEVPROPTYPE::default();
                let mut g = [0u8; 16];
                let container =
                    SetupDiGetDevicePropertyW(set, &dev, &DEVPKEY_Device_ContainerId, &mut ty, Some(&mut g), None, 0)
                        .ok()
                        .map(|_| std::ptr::read_unaligned(g.as_ptr() as *const GUID));
                out.push((path, container));
            }
            let _ = SetupDiDestroyDeviceInfoList(set);
        }
        out
    }

    /// KSPROPERTY GET không dữ liệu tới filter `path`, đồng bộ qua OVERLAPPED.
    pub fn oneshot(path: &str, id: u32) -> Result<()> {
        unsafe {
            let h = CreateFileW(
                &HSTRING::from(path),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )?;
            let ev = match CreateEventW(None, true, false, PCWSTR::null()) {
                Ok(ev) => ev,
                Err(e) => {
                    let _ = CloseHandle(h);
                    return Err(e);
                }
            };
            let mut ov = OVERLAPPED { hEvent: ev, ..Default::default() };
            let prop = KsProperty { set: KSPROPSETID_BT_AUDIO, id, flags: KSPROPERTY_TYPE_GET };
            let mut ret = 0u32;
            let mut r = DeviceIoControl(
                h,
                IOCTL_KS_PROPERTY,
                Some(&prop as *const _ as *const _),
                size_of::<KsProperty>() as u32,
                None,
                0,
                Some(&mut ret),
                Some(&mut ov),
            );
            if let Err(e) = &r {
                if e.code() == ERROR_IO_PENDING.to_hresult() {
                    r = GetOverlappedResult(h, &ov, &mut ret, true);
                }
            }
            let _ = CloseHandle(ev);
            let _ = CloseHandle(h);
            r
        }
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
    fn audio_connect_bad_id_fails() {
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) }
            .ok()
            .unwrap();
        assert!(connect_audio("not-a-device").is_err());
        assert!(disconnect_audio("not-a-device").is_err());
        // Id không tồn tại: không bỏ ghép đôi được gì, báo lỗi.
        assert!(forget("not-a-device").is_err());
        // Không có filter nào trùng địa chỉ không tồn tại.
        assert!(ks::device_filters("000000000000").is_empty());
    }

    /// NGẮT rồi NỐI LẠI tai nghe thật (đổi trạng thái máy). Chạy tay với id WinRT:
    /// `$env:BT_ID='Bluetooth#Bluetooth…-…'; cargo test -p windypill-platform live_audio_toggle -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_audio_toggle() {
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) }
            .ok()
            .unwrap();
        let id = std::env::var("BT_ID").expect("BT_ID");
        let t = std::time::Instant::now();
        let d = disconnect_audio(&id);
        println!("disconnect {:?} in {} ms", d, t.elapsed().as_millis());
        std::thread::sleep(std::time::Duration::from_secs(2));
        let t = std::time::Instant::now();
        let c = connect_audio(&id);
        println!("connect {:?} in {} ms", c, t.elapsed().as_millis());
        if c.is_err() {
            // Lần nữa: tai nghe phải ở lại trạng thái nối.
            println!("connect retry {:?}", connect_audio(&id));
        }
        d.unwrap();
        c.unwrap();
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

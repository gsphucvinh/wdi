//! Spike Bluetooth lần 2 (không dùng trong app): ngắt/nối một tai nghe đã ghép đôi bằng
//! `KSPROPSETID_BtAudio` / `KSPROPERTY_ONESHOT_DISCONNECT` / `KSPROPERTY_ONESHOT_RECONNECT` gửi tới **mọi** KS filter
//! âm thanh của thiết bị (A2DP + HFP, khớp theo `DEVPKEY_Device_ContainerId`), đo bằng ba thước cùng lúc:
//! trạng thái audio endpoint (MMDevice `GetState`), `BLUETOOTH_DEVICE_INFO.fConnected`, WinRT `ConnectionStatus`.
//! Chỉ ĐỌC đường "quên thiết bị" (không unpair). Không dùng `BluetoothSetServiceState`.
//!
//! Chạy: `cargo run -p windypill-platform --example bt_spike -- <địa chỉ 12 hex> [--order all|a2dp-first|hfp-first|a2dp-only|hfp-only] [--read]`
//! Lúc đầu đang nối: ngắt → đo ≤15 s → nối lại → đo ≤15 s. Luôn kết thúc bằng nối lại (thử tối đa 3 lần).

use std::time::{Duration, Instant};

use windows::core::{Interface, GUID, HSTRING, PCWSTR};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice};
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationPairing};
use windows::Win32::Devices::Bluetooth::{BluetoothGetDeviceInfo, BluetoothRemoveDevice, BLUETOOTH_DEVICE_INFO};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW,
    SetupDiGetDeviceInterfaceDetailW, SetupDiGetDevicePropertyW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
};
use windows::Win32::Devices::Properties::{DEVPKEY_Device_ContainerId, DEVPROPTYPE};
use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, PROPERTYKEY};
use windows::Win32::Media::Audio::{
    eAll, eCapture, IMMDevice, IMMDeviceEnumerator, IMMEndpoint, MMDeviceEnumerator, DEVICE_STATE, DEVICE_STATEMASK_ALL,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};
use windows::Win32::System::Threading::CreateEventW;
use windows::Win32::System::Variant::{VT_CLSID, VT_LPWSTR};
use windows::Win32::System::IO::{DeviceIoControl, GetOverlappedResult, OVERLAPPED};

/// {6994AD04-93EF-11D0-A3CC-00A0C9223196}
const KSCATEGORY_AUDIO: GUID = GUID::from_u128(0x6994ad04_93ef_11d0_a3cc_00a0c9223196);
/// {7FA06C40-B8F6-4C7E-8556-E8C33A12E54D} (bthhfpddi.h / ksmedia.h)
const KSPROPSETID_BT_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
const KSPROPERTY_ONESHOT_RECONNECT: u32 = 0;
const KSPROPERTY_ONESHOT_DISCONNECT: u32 = 1;
const KSPROPERTY_TYPE_GET: u32 = 1;
/// CTL_CODE(FILE_DEVICE_KS = 0x2f, 0, METHOD_NEITHER, FILE_ANY_ACCESS)
const IOCTL_KS_PROPERTY: u32 = 0x002f_0003;
/// `PKEY_Device_ContainerId` (= DEVPKEY_Device_ContainerId) trong property store của MMDevice.
const PKEY_CONTAINER_ID: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c), pid: 2 };
const PKEY_FRIENDLY_NAME: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };

/// KSPROPERTY (= KSIDENTIFIER): Set, Id, Flags.
#[repr(C)]
struct KsProperty {
    set: GUID,
    id: u32,
    flags: u32,
}

fn wide_to_string(w: &[u16]) -> String {
    let n = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..n])
}

fn addr_hex(a: u64) -> String {
    format!("{:012x}", a & 0xFFFF_FFFF_FFFF)
}

fn win32_connected(addr: u64) -> Option<bool> {
    let mut info = BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
    info.Address.Anonymous.ullLong = addr;
    let rc = unsafe { BluetoothGetDeviceInfo(None, &mut info) };
    (rc == 0).then(|| info.fConnected.as_bool())
}

/// WinRT `ConnectionStatus` (mở lại đối tượng mỗi lần đọc để không đọc giá trị cũ).
fn winrt_connected(addr: u64) -> Option<bool> {
    let d = BluetoothDevice::FromBluetoothAddressAsync(addr).ok()?.join().ok()?;
    Some(d.ConnectionStatus().ok()? == BluetoothConnectionStatus::Connected)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Profile {
    A2dp,
    Hfp,
    Other,
}

struct Filter {
    path: String,
    instance: String,
    container: Option<GUID>,
    profile: Profile,
}

/// Mọi KS filter âm thanh đang có mặt, kèm instance id và ContainerId của devnode.
fn audio_filters() -> Vec<Filter> {
    let mut out = Vec::new();
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(Some(&KSCATEGORY_AUDIO), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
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
            if need == 0 {
                continue;
            }
            let mut buf = vec![0u64; (need as usize).div_ceil(8)];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut dev = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiGetDeviceInterfaceDetailW(set, &ifd, Some(detail), need, None, Some(&mut dev)).is_err() {
                continue;
            }
            let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let path = wide_to_string(std::slice::from_raw_parts(path_ptr, (need as usize - 4) / 2));

            let mut inst = [0u16; 512];
            let instance = if SetupDiGetDeviceInstanceIdW(set, &dev, Some(&mut inst), None).is_ok() {
                wide_to_string(&inst)
            } else {
                String::new()
            };
            let mut ty = DEVPROPTYPE::default();
            let mut gbuf = [0u8; 16];
            let container = SetupDiGetDevicePropertyW(set, &dev, &DEVPKEY_Device_ContainerId, &mut ty, Some(&mut gbuf), None, 0)
                .ok()
                .map(|_| std::ptr::read_unaligned(gbuf.as_ptr() as *const GUID));
            let up = instance.to_ascii_uppercase();
            let profile = if up.contains("0000110B") {
                Profile::A2dp
            } else if up.starts_with("BTHHFENUM") {
                Profile::Hfp
            } else {
                Profile::Other
            };
            out.push(Filter { path, instance, container, profile });
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}

/// KS filter của thiết bị: filter có địa chỉ trong đường dẫn cho ContainerId; lấy mọi filter cùng ContainerId.
fn device_filters(addr: u64) -> (Option<GUID>, Vec<Filter>) {
    let all = audio_filters();
    let needle = addr_hex(addr);
    let container = all
        .iter()
        .find(|f| f.path.to_ascii_lowercase().contains(&needle) || f.instance.to_ascii_lowercase().contains(&needle))
        .and_then(|f| f.container);
    let Some(c) = container else { return (None, Vec::new()) };
    (Some(c), all.into_iter().filter(|f| f.container == Some(c)).collect())
}

struct Endpoint {
    name: String,
    capture: bool,
    state: u32,
}

fn prop_string(d: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let store = d.OpenPropertyStore(STGM_READ).ok()?;
        let mut pv = store.GetValue(key).ok()?;
        let inner = &pv.Anonymous.Anonymous;
        let s = if inner.vt == VT_LPWSTR && !inner.Anonymous.pwszVal.is_null() {
            inner.Anonymous.pwszVal.to_string().ok()
        } else {
            None
        };
        let _ = PropVariantClear(&mut pv);
        s
    }
}

fn prop_guid(d: &IMMDevice, key: &PROPERTYKEY) -> Option<GUID> {
    unsafe {
        let store = d.OpenPropertyStore(STGM_READ).ok()?;
        let mut pv = store.GetValue(key).ok()?;
        let inner = &pv.Anonymous.Anonymous;
        let g = (inner.vt == VT_CLSID && !inner.Anonymous.puuid.is_null()).then(|| *inner.Anonymous.puuid);
        let _ = PropVariantClear(&mut pv);
        g
    }
}

/// Audio endpoint (render + capture, mọi trạng thái) có ContainerId trùng.
fn endpoints(en: &IMMDeviceEnumerator, container: GUID) -> Vec<Endpoint> {
    let mut out = Vec::new();
    unsafe {
        let Ok(col) = en.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL)) else { return out };
        for i in 0..col.GetCount().unwrap_or(0) {
            let Ok(d) = col.Item(i) else { continue };
            if prop_guid(&d, &PKEY_CONTAINER_ID) != Some(container) {
                continue;
            }
            let capture = d.cast::<IMMEndpoint>().and_then(|e| e.GetDataFlow()).map(|f| f == eCapture).unwrap_or(false);
            let state = d.GetState().map(|s| s.0).unwrap_or(0);
            let name = prop_string(&d, &PKEY_FRIENDLY_NAME).unwrap_or_default();
            if let Ok(p) = d.GetId() {
                CoTaskMemFree(Some(p.0 as *const _));
            }
            out.push(Endpoint { name, capture, state });
        }
    }
    out
}

fn state_str(s: u32) -> &'static str {
    match s {
        1 => "ACTIVE",
        2 => "DISABLED",
        4 => "NOTPRESENT",
        8 => "UNPLUGGED",
        _ => "?",
    }
}

#[derive(PartialEq, Clone)]
struct Snap {
    eps: String,
    any_active: bool,
    /// Mọi endpoint render ACTIVE (A2DP Stereo + HFP).
    render_active: bool,
    fconn: Option<bool>,
    winrt: Option<bool>,
}

fn snap(en: &IMMDeviceEnumerator, container: GUID, addr: u64) -> Snap {
    let eps = endpoints(en, container);
    let any_active = eps.iter().any(|e| e.state == 1);
    let render_active = eps.iter().filter(|e| !e.capture).all(|e| e.state == 1) && eps.iter().any(|e| !e.capture);
    let eps = eps
        .iter()
        .map(|e| format!("{}/{}:{}", e.name, if e.capture { "C" } else { "R" }, state_str(e.state)))
        .collect::<Vec<_>>()
        .join(", ");
    Snap { eps, any_active, render_active, fconn: win32_connected(addr), winrt: winrt_connected(addr) }
}

fn print_snap(t: u128, s: &Snap) {
    println!("    t={t:>5} ms  anyActive={} renderAllActive={} fConnected={:?} winrt={:?}  [{}]", s.any_active, s.render_active, s.fconn, s.winrt, s.eps);
}

/// Đo ≤ `secs` giây: in mỗi khi có thay đổi; dừng sớm khi cả ba thước đạt `want`. Trả về thời điểm (ms) từng
/// thước đạt `want` lần đầu: (endpoint, fConnected, winrt).
fn measure(en: &IMMDeviceEnumerator, container: GUID, addr: u64, want: bool, secs: u64) -> (Option<u128>, Option<u128>, Option<u128>) {
    let t = Instant::now();
    let mut last: Option<Snap> = None;
    let (mut te, mut tf, mut tw) = (None, None, None);
    while t.elapsed() < Duration::from_secs(secs) {
        let s = snap(en, container, addr);
        let ms = t.elapsed().as_millis();
        if last.as_ref() != Some(&s) {
            print_snap(ms, &s);
        }
        if te.is_none() && (if want { s.render_active } else { !s.any_active }) {
            te = Some(ms);
        }
        if tf.is_none() && s.fconn == Some(want) {
            tf = Some(ms);
        }
        if tw.is_none() && s.winrt == Some(want) {
            tw = Some(ms);
        }
        last = Some(s);
        if te.is_some() && tf.is_some() && tw.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    println!(
        "  => want={want}: endpoint {} | fConnected {} | winrt {}",
        fmt_t(te, secs),
        fmt_t(tf, secs),
        fmt_t(tw, secs)
    );
    (te, tf, tw)
}

fn fmt_t(t: Option<u128>, secs: u64) -> String {
    t.map(|t| format!("{t} ms")).unwrap_or_else(|| format!("KHÔNG (>{secs} s)"))
}

/// Gửi một KSPROPERTY (GET, không dữ liệu) tới filter, đồng bộ qua OVERLAPPED.
fn ks_oneshot(path: &str, id: u32) -> windows::core::Result<()> {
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
        let ev = CreateEventW(None, true, false, PCWSTR::null())?;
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

/// Gửi `id` tới các filter theo thứ tự `order`, 1 s giữa hai nhóm.
fn send(filters: &[Filter], id: u32, order: &str) {
    let name = if id == KSPROPERTY_ONESHOT_DISCONNECT { "ONESHOT_DISCONNECT" } else { "ONESHOT_RECONNECT" };
    let groups: Vec<Vec<Profile>> = match order {
        "a2dp-first" => vec![vec![Profile::A2dp], vec![Profile::Hfp, Profile::Other]],
        "hfp-first" => vec![vec![Profile::Hfp], vec![Profile::A2dp, Profile::Other]],
        "a2dp-only" => vec![vec![Profile::A2dp]],
        "hfp-only" => vec![vec![Profile::Hfp]],
        _ => vec![vec![Profile::A2dp, Profile::Hfp, Profile::Other]],
    };
    for (gi, g) in groups.iter().enumerate() {
        if gi > 0 {
            std::thread::sleep(Duration::from_secs(1));
        }
        for f in filters.iter().filter(|f| g.contains(&f.profile)) {
            let t = Instant::now();
            let r = ks_oneshot(&f.path, id);
            println!("  {name} {:?} {}: {r:?} ({} ms)", f.profile, f.instance, t.elapsed().as_millis());
        }
    }
}

/// Đường "quên thiết bị": chỉ đọc IsPaired/CanPair, xác nhận hàm có (không gọi).
fn forget_readout(addr: u64) {
    println!("== Quên thiết bị (chỉ đọc) ==");
    // Tham chiếu hàm để chắc chúng có trong bản `windows` đang dùng; KHÔNG gọi.
    let _unpair = DeviceInformationPairing::UnpairAsync;
    let _remove = BluetoothRemoveDevice;
    let r = (|| -> windows::core::Result<()> {
        let d = BluetoothDevice::FromBluetoothAddressAsync(addr)?.join()?;
        let id = d.DeviceId()?;
        let di = DeviceInformation::CreateFromIdAsync(&id)?.join()?;
        let p = di.Pairing()?;
        println!(
            "  id={id} IsPaired={} CanPair={} ProtectionLevel={:?}",
            p.IsPaired()?,
            p.CanPair()?,
            p.ProtectionLevel()?.0
        );
        println!("  DeviceInformationPairing::UnpairAsync có; BluetoothRemoveDevice(&BLUETOOTH_ADDRESS) có (không gọi)");
        Ok(())
    })();
    if let Err(e) = r {
        println!("  lỗi đọc pairing: {e}");
    }
}

fn main() -> windows::core::Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(a) = args.iter().find(|a| !a.starts_with("--")) else {
        println!("cần địa chỉ 12 hex");
        return Ok(());
    };
    let addr = u64::from_str_radix(&a.replace(':', ""), 16).expect("địa chỉ hex");
    let order = args
        .iter()
        .position(|a| a == "--order")
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
        .unwrap_or("all");
    let read_only = args.iter().any(|a| a == "--read");
    let en: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };

    let (container, filters) = device_filters(addr);
    let Some(container) = container else {
        println!("KẾT QUẢ: không thấy KS filter nào có địa chỉ {}", addr_hex(addr));
        return Ok(());
    };
    println!("== ContainerId {container:?}: {} KS filter ==", filters.len());
    for f in &filters {
        println!("  {:?} {} | {}", f.profile, f.instance, f.path);
    }
    println!("== Audio endpoint cùng ContainerId ==");
    for e in endpoints(&en, container) {
        println!("  {} [{}] {}", e.name, if e.capture { "capture" } else { "render" }, state_str(e.state));
    }
    forget_readout(addr);
    let s0 = snap(&en, container, addr);
    println!("== Lúc đầu ==");
    print_snap(0, &s0);
    if read_only {
        return Ok(());
    }
    let start = s0.any_active || s0.fconn == Some(true);

    if start {
        println!("== NGẮT (order={order}) ==");
        let t = Instant::now();
        send(&filters, KSPROPERTY_ONESHOT_DISCONNECT, order);
        println!("  (gửi xong sau {} ms)", t.elapsed().as_millis());
        measure(&en, container, addr, false, 15);
        std::thread::sleep(Duration::from_secs(2));
    }
    println!("== NỐI (mọi filter) ==");
    // Filter có thể đổi (devnode HFP nạp lại): liệt kê lại.
    let (_, filters) = device_filters(addr);
    let t = Instant::now();
    send(&filters, KSPROPERTY_ONESHOT_RECONNECT, "all");
    println!("  (gửi xong sau {} ms)", t.elapsed().as_millis());
    let (te, tf, _) = measure(&en, container, addr, true, 15);
    let mut ok = te.is_some() && tf.is_some();
    for attempt in 1..=3 {
        if ok {
            break;
        }
        println!("== NỐI LẠI lần {attempt} (an toàn) ==");
        let (_, filters) = device_filters(addr);
        send(&filters, KSPROPERTY_ONESHOT_RECONNECT, "all");
        let (te, tf, _) = measure(&en, container, addr, true, 15);
        ok = te.is_some() && tf.is_some();
    }
    println!("== Cuối ==");
    print_snap(0, &snap(&en, container, addr));
    println!("TRẠNG THÁI CUỐI: {}", if ok { "ĐÃ NỐI" } else { "CHƯA NỐI — cần bật lại tai nghe tay" });
    Ok(())
}

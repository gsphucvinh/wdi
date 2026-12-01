//! Spike Task 12 (không dùng trong app): liệt kê thiết bị Bluetooth đã ghép đôi (Classic + LE) và thử
//! ngắt/nối một tai nghe đã ghép đôi.
//!
//! Cách 1: `KSPROPSETID_BtAudio` / `KSPROPERTY_ONESHOT_DISCONNECT` / `KSPROPERTY_ONESHOT_RECONNECT` gửi tới các
//! KS filter âm thanh (`KSCATEGORY_AUDIO`) của thiết bị đó. `IKsControl::KsProperty` chỉ bọc `IOCTL_KS_PROPERTY`,
//! nên spike gửi thẳng IOCTL (CreateFile overlapped + DeviceIoControl), như `KsSynchronousDeviceControl`.
//! Cách 2 (dự phòng): `BluetoothSetServiceState` tắt rồi bật lại dịch vụ A2DP sink / HFP.
//!
//! Chạy: `cargo run -p windypill-platform --example bt_spike -- [địa chỉ | tên | --service]`
//! Không có tham số: lấy tai nghe đã ghép đôi đầu tiên (major class Audio). Trạng thái cuối = trạng thái đầu.

use std::time::{Duration, Instant};

use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Win32::Devices::Bluetooth::{
    BluetoothFindDeviceClose, BluetoothFindFirstDevice, BluetoothFindNextDevice, BluetoothGetDeviceInfo,
    BluetoothSetServiceState, BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS,
};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::CreateEventW;
use windows::Win32::System::IO::{DeviceIoControl, GetOverlappedResult, OVERLAPPED};
use windypill_core::panel::bluetooth::{kind_from_cod, BtKind};

/// {6994AD04-93EF-11D0-A3CC-00A0C9223196}
const KSCATEGORY_AUDIO: GUID = GUID::from_u128(0x6994ad04_93ef_11d0_a3cc_00a0c9223196);
/// {7FA06C40-B8F6-4C7E-8556-E8C33A12E54D} (bthhfpddi.h / ksmedia.h)
const KSPROPSETID_BT_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
const KSPROPERTY_ONESHOT_RECONNECT: u32 = 0;
const KSPROPERTY_ONESHOT_DISCONNECT: u32 = 1;
const KSPROPERTY_TYPE_GET: u32 = 1;
/// CTL_CODE(FILE_DEVICE_KS = 0x2f, 0, METHOD_NEITHER, FILE_ANY_ACCESS)
const IOCTL_KS_PROPERTY: u32 = 0x002f_0003;
const A2DP_SINK: GUID = GUID::from_u128(0x0000110b_0000_1000_8000_00805f9b34fb);
const HFP: GUID = GUID::from_u128(0x0000111e_0000_1000_8000_00805f9b34fb);
const BLUETOOTH_SERVICE_DISABLE: u32 = 0;
const BLUETOOTH_SERVICE_ENABLE: u32 = 1;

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

fn info_for(addr: u64) -> BLUETOOTH_DEVICE_INFO {
    let mut info = BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
    info.Address.Anonymous.ullLong = addr;
    info
}

/// Thiết bị Classic đã ghép đôi (Win32): địa chỉ, tên, class of device, đang nối.
fn win32_paired() -> Vec<(u64, String, u32, bool)> {
    let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
        dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
        fReturnAuthenticated: true.into(),
        fReturnRemembered: true.into(),
        fReturnUnknown: false.into(),
        fReturnConnected: true.into(),
        fIssueInquiry: false.into(),
        cTimeoutMultiplier: 0,
        hRadio: HANDLE::default(),
    };
    let mut out = Vec::new();
    let mut info = BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
    unsafe {
        let Ok(find) = BluetoothFindFirstDevice(&params, &mut info) else { return out };
        loop {
            if info.fRemembered.as_bool() || info.fAuthenticated.as_bool() {
                out.push((
                    info.Address.Anonymous.ullLong,
                    wide_to_string(&info.szName),
                    info.ulClassofDevice,
                    info.fConnected.as_bool(),
                ));
            }
            info = BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
            if BluetoothFindNextDevice(find, &mut info).is_err() {
                break;
            }
        }
        let _ = BluetoothFindDeviceClose(find);
    }
    out
}

fn win32_connected(addr: u64) -> Option<bool> {
    let mut info = info_for(addr);
    let rc = unsafe { BluetoothGetDeviceInfo(None, &mut info) };
    (rc == 0).then(|| info.fConnected.as_bool())
}

fn status_str(s: windows::core::Result<BluetoothConnectionStatus>) -> &'static str {
    match s {
        Ok(BluetoothConnectionStatus::Connected) => "Connected",
        Ok(_) => "Disconnected",
        Err(_) => "?",
    }
}

/// Liệt kê qua WinRT (Classic + LE): id (Task 14 dùng làm `BtDevice.id`), tên, ConnectionStatus, class of device.
fn winrt_list() -> windows::core::Result<()> {
    println!("== WinRT Classic (BluetoothDevice, paired) ==");
    let sel = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
    for di in DeviceInformation::FindAllAsyncAqsFilter(&sel)?.join()? {
        let id = di.Id()?;
        match BluetoothDevice::FromIdAsync(&id).and_then(|op| op.join()) {
            Ok(d) => {
                let cod = d.ClassOfDevice().and_then(|c| c.RawValue()).unwrap_or(0);
                println!(
                    "  {} | {} | cod=0x{cod:06x} ({:?}) | {} | addr={}",
                    di.Name()?,
                    id,
                    kind_from_cod(cod),
                    status_str(d.ConnectionStatus()),
                    addr_hex(d.BluetoothAddress().unwrap_or(0))
                );
            }
            Err(e) => println!("  {} | {} | FromIdAsync lỗi {e}", di.Name()?, id),
        }
    }
    println!("== WinRT LE (BluetoothLEDevice, paired) ==");
    let sel = BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?;
    for di in DeviceInformation::FindAllAsyncAqsFilter(&sel)?.join()? {
        let id = di.Id()?;
        match BluetoothLEDevice::FromIdAsync(&id).and_then(|op| op.join()) {
            Ok(d) => println!(
                "  {} | {} | appearance=0x{:04x} | {} | addr={}",
                di.Name()?,
                id,
                d.Appearance().and_then(|a| a.RawValue()).unwrap_or(0),
                status_str(d.ConnectionStatus()),
                addr_hex(d.BluetoothAddress().unwrap_or(0))
            ),
            Err(e) => println!("  {} | {} | FromIdAsync lỗi {e}", di.Name()?, id),
        }
    }
    Ok(())
}

/// Đường dẫn interface KS filter âm thanh có địa chỉ Bluetooth của thiết bị (BTHENUM A2DP, BTHHFENUM HFP).
fn ks_filters(addr: u64) -> Vec<String> {
    let needle = addr_hex(addr);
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
            // Bộ đệm u64 để căn hàng; cbSize là cỡ phần đầu cố định (8 trên x64).
            let mut buf = vec![0u64; (need as usize).div_ceil(8)];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &ifd, Some(detail), need, None, None).is_err() {
                continue;
            }
            let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let max = (need as usize - 4) / 2;
            let path = wide_to_string(std::slice::from_raw_parts(path_ptr, max));
            if path.to_ascii_lowercase().contains(&needle) {
                out.push(path);
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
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

/// Chờ `fConnected == want` (tối đa `secs` giây), in thời gian.
fn wait_connected(addr: u64, want: bool, secs: u64) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        if win32_connected(addr) == Some(want) {
            println!("    -> fConnected={want} sau {} ms", t.elapsed().as_millis());
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    println!("    -> KHÔNG đạt fConnected={want} trong {secs} s (hiện {:?})", win32_connected(addr));
    false
}

fn ks_all(filters: &[String], id: u32) -> bool {
    let name = if id == KSPROPERTY_ONESHOT_DISCONNECT { "ONESHOT_DISCONNECT" } else { "ONESHOT_RECONNECT" };
    let mut any = false;
    for f in filters {
        let r = ks_oneshot(f, id);
        println!("  {name} {f}: {r:?}");
        any |= r.is_ok();
    }
    any
}

/// Thử cách KS: đổi trạng thái rồi trả về trạng thái đầu. `true` khi cả hai chiều đổi được.
fn try_ks(addr: u64, start: bool) -> bool {
    let filters = ks_filters(addr);
    println!("== KS filters ({}) ==", filters.len());
    for f in &filters {
        println!("  {f}");
    }
    if filters.is_empty() {
        return false;
    }
    let (first, second) = if start {
        (KSPROPERTY_ONESHOT_DISCONNECT, KSPROPERTY_ONESHOT_RECONNECT)
    } else {
        (KSPROPERTY_ONESHOT_RECONNECT, KSPROPERTY_ONESHOT_DISCONNECT)
    };
    let a = ks_all(&filters, first) && wait_connected(addr, !start, 15);
    std::thread::sleep(Duration::from_secs(2));
    let b = ks_all(&filters, second) && wait_connected(addr, start, 15);
    a && b
}

/// Tắt rồi BẬT LẠI dịch vụ (luôn kết thúc bằng ENABLE: tắt dịch vụ là gỡ devnode A2DP/HFP của thiết bị).
/// Chỉ đụng tới dịch vụ thiết bị thật sự có (KS filter A2DP/HFP đang có mặt).
/// `true` khi tắt làm thiết bị ngắt (nếu đang nối) và bật lại làm thiết bị nối.
fn try_service(addr: u64, start: bool) -> bool {
    println!("== BluetoothSetServiceState (tắt rồi bật lại) ==");
    let info = info_for(addr);
    let filters = ks_filters(addr).join(" ").to_ascii_lowercase();
    let services: Vec<(&str, &GUID)> = [("A2DP", &A2DP_SINK), ("HFP", &HFP)]
        .into_iter()
        .filter(|(n, _)| filters.contains(if *n == "A2DP" { "0000110b" } else { "0000111e" }))
        .collect();
    let set = |flag: u32| {
        for (n, g) in &services {
            let rc = unsafe { BluetoothSetServiceState(None, &info, *g, flag) };
            println!("  {n} flag={flag}: rc={rc}");
        }
    };
    set(BLUETOOTH_SERVICE_DISABLE);
    let a = !start || wait_connected(addr, false, 15);
    std::thread::sleep(Duration::from_secs(2));
    set(BLUETOOTH_SERVICE_ENABLE);
    let b = wait_connected(addr, true, 20);
    if !start && b {
        println!("  trả về trạng thái ngắt:");
        ks_all(&ks_filters(addr), KSPROPERTY_ONESHOT_DISCONNECT);
        wait_connected(addr, false, 15);
    }
    a && b
}

fn main() -> windows::core::Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let force_service = args.iter().any(|a| a == "--service");
    let pick = args.iter().find(|a| !a.starts_with("--")).map(|s| s.to_ascii_lowercase());

    if let Err(e) = winrt_list() {
        println!("WinRT lỗi: {e}");
    }
    println!("== Win32 BluetoothFindFirstDevice ==");
    let devs = win32_paired();
    for (a, n, cod, c) in &devs {
        println!("  {n} | addr={} | cod=0x{cod:06x} ({:?}) | fConnected={c}", addr_hex(*a), kind_from_cod(*cod));
    }
    if args.iter().any(|a| a == "--all") {
        // Không biết tai nghe nào đang bật: thử KS với từng thiết bị âm thanh (trạng thái cuối = trạng thái đầu).
        for &(addr, ref name, cod, start) in devs.iter().filter(|d| kind_from_cod(d.2) == BtKind::Audio) {
            println!("== {name} ({}) cod=0x{cod:06x} lúc đầu fConnected={start} ==", addr_hex(addr));
            let ok = try_ks(addr, start);
            println!("KẾT QUẢ KS {name}: {}", if ok { "CHẠY" } else { "KHÔNG chạy" });
        }
        return Ok(());
    }
    let target = devs.iter().find(|(a, n, cod, _)| match &pick {
        Some(p) => addr_hex(*a) == p.replace(':', "") || n.to_ascii_lowercase().contains(p),
        None => kind_from_cod(*cod) == BtKind::Audio,
    });
    let Some(&(addr, ref name, _, start)) = target else {
        println!("KẾT QUẢ: không có thiết bị âm thanh đã ghép đôi để thử");
        return Ok(());
    };
    if args.iter().any(|a| a == "--restore") {
        // Bật lại dịch vụ A2DP sink (HFP chỉ khi thiết bị có): sửa hậu quả của lượt tắt dịch vụ.
        let info = info_for(addr);
        let rc = unsafe { BluetoothSetServiceState(None, &info, &A2DP_SINK, BLUETOOTH_SERVICE_ENABLE) };
        println!("restore A2DP {name}: rc={rc}");
        std::thread::sleep(Duration::from_secs(3));
        println!("KS filters sau restore: {:?}", ks_filters(addr));
        return Ok(());
    }
    println!("== Thử với {name} ({}) , lúc đầu fConnected={start} ==", addr_hex(addr));

    let ks = !force_service && try_ks(addr, start);
    println!("KẾT QUẢ KS one-shot: {}", if ks { "CHẠY" } else { "KHÔNG chạy" });
    if !ks {
        let sv = try_service(addr, start);
        println!("KẾT QUẢ BluetoothSetServiceState: {}", if sv { "CHẠY" } else { "KHÔNG chạy" });
    }
    let end = win32_connected(addr);
    println!("Trạng thái cuối fConnected={end:?} (đầu {start})");
    if end != Some(start) && start {
        println!("Trả lại trạng thái nối...");
        ks_all(&ks_filters(addr), KSPROPERTY_ONESHOT_RECONNECT);
        wait_connected(addr, true, 15);
    }
    Ok(())
}

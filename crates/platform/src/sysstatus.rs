//! Trạng thái âm lượng, mạng, pin — đọc theo yêu cầu (lúc island giãn), không theo dõi nền.
//! Và các thao tác mở flyout/cài đặt tương ứng của Windows.

use windows::core::{w, PCWSTR};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WiFi::{
    wlan_intf_opcode_current_connection, wlan_interface_state_connected, WlanCloseHandle, WlanEnumInterfaces,
    WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
};
use windows::Win32::Networking::WinSock::AF_UNSPEC;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windypill_core::glyphs::Net;

/// Mức âm lượng 0–1 và tắt tiếng của loa mặc định.
pub fn volume() -> Option<(f32, bool)> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let vol: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None).ok()?;
        Some((vol.GetMasterVolumeLevelScalar().ok()?, vol.GetMute().ok()?.as_bool()))
    }
}

const IF_TYPE_IEEE80211: u32 = 71;

fn wifi_bars() -> u8 {
    unsafe {
        let (mut ver, mut h) = (0u32, Default::default());
        if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 {
            return 2;
        }
        let mut best = 0u32;
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() {
            let n = (*list).dwNumberOfItems as usize;
            let items = std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), n);
            for it in items.iter().filter(|i| i.isState == wlan_interface_state_connected) {
                let (mut size, mut data) = (0u32, std::ptr::null_mut());
                if WlanQueryInterface(h, &it.InterfaceGuid, wlan_intf_opcode_current_connection, None, &mut size, &mut data, None) == 0
                    && !data.is_null()
                {
                    let attrs = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                    best = best.max(attrs.wlanAssociationAttributes.wlanSignalQuality);
                    WlanFreeMemory(data);
                }
            }
            WlanFreeMemory(list as *const _);
        }
        WlanCloseHandle(h, None);
        match best {
            0 => 2,
            q if q >= 67 => 3,
            q if q >= 34 => 2,
            _ => 1,
        }
    }
}

/// Kết nối đang dùng: card đang chạy có gateway. Ưu tiên mạng dây nếu có cả hai.
pub fn network() -> Net {
    unsafe {
        let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut size = 16 * 1024u32;
        let mut buf: Vec<u64> = Vec::new();
        for _ in 0..3 {
            buf.resize(size as usize / 8 + 1, 0);
            let r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH), &mut size);
            if r == 0 {
                let (mut wired, mut wifi) = (false, false);
                let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
                while !p.is_null() {
                    let a = &*p;
                    if a.OperStatus == IfOperStatusUp && !a.FirstGatewayAddress.is_null() {
                        if a.IfType == IF_TYPE_IEEE80211 { wifi = true } else { wired = true }
                    }
                    p = a.Next;
                }
                return if wired {
                    Net::Ethernet
                } else if wifi {
                    Net::Wifi(wifi_bars())
                } else {
                    Net::Offline
                };
            }
            if r != 111 {
                // 111 = ERROR_BUFFER_OVERFLOW: thử lại với `size` mới.
                break;
            }
        }
        Net::Offline
    }
}

/// Phần trăm pin và đang sạc; `None` nếu máy không có pin.
pub fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    if s.BatteryFlag & 128 != 0 || s.BatteryFlag == 255 || s.BatteryLifePercent == 255 {
        return None;
    }
    Some((s.BatteryLifePercent, s.ACLineStatus == 1))
}

fn shell_open(target: PCWSTR, params: PCWSTR) {
    unsafe {
        ShellExecuteW(None, w!("open"), target, params, None, SW_SHOWNORMAL);
    }
}

/// Thanh trượt âm lượng nhỏ của Windows, mở gần điểm (x, y) trên màn hình.
pub fn open_volume_flyout(x: i16, y: i16) {
    let lparam = ((y as u16 as u32) << 16) | x as u16 as u32;
    let params: Vec<u16> = format!("-f {lparam}").encode_utf16().chain(Some(0)).collect();
    shell_open(w!("sndvol.exe"), PCWSTR(params.as_ptr()));
}

pub fn open_sound_settings() {
    shell_open(w!("ms-settings:sound"), PCWSTR::null());
}

/// Flyout chọn mạng của Windows 10.
pub fn open_network_flyout() {
    shell_open(w!("ms-availablenetworks:"), PCWSTR::null());
}

pub fn open_network_settings() {
    shell_open(w!("ms-settings:network"), PCWSTR::null());
}

pub fn open_battery_settings() {
    shell_open(w!("ms-settings:batterysaver"), PCWSTR::null());
}

/// Mở một trang Settings (`ms-settings:…`) hay URI bất kỳ bằng `ShellExecuteW`.
pub fn open_settings(uri: &str) {
    let wide: Vec<u16> = uri.encode_utf16().chain(Some(0)).collect();
    shell_open(PCWSTR(wide.as_ptr()), PCWSTR::null());
}

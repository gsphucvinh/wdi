//! Phiên WLAN của bảng Wi-Fi: mở khi bảng mở, Drop khi bảng đóng (huỷ đăng ký thông báo, đóng handle).
//! Các hàm WLAN ở đây trả về ngay (việc thật chạy trong dịch vụ WLAN): gọi ở luồng island. Thông báo ACM/MSM (quét xong,
//! nối xong/thất bại, ngắt) đến ở luồng của WLAN → `on_event` (thường chỉ `post_to` về island).
//! Không ghi SSID, tên profile hay mật khẩu vào log; chỉ mã lỗi.

use std::cell::RefCell;
use std::ffi::c_void;

use windows::core::{Error, Result, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    dot11_BSS_type_infrastructure, wlan_connection_mode_profile, wlan_interface_state_associating,
    wlan_interface_state_authenticating, wlan_interface_state_connected, wlan_interface_state_disconnecting,
    wlan_interface_state_discovering, wlan_intf_opcode_current_connection, wlan_intf_opcode_interface_state,
    wlan_notification_acm_connection_attempt_fail, wlan_notification_acm_connection_complete,
    wlan_notification_acm_connection_start, wlan_notification_acm_disconnected, wlan_notification_acm_scan_complete,
    wlan_notification_acm_scan_fail, wlan_notification_msm_associating, wlan_notification_msm_disassociating,
    wlan_notification_msm_disconnected,
    WlanCloseHandle, WlanConnect, WlanDeleteProfile, WlanDisconnect, WlanEnumInterfaces, WlanFreeMemory,
    WlanGetAvailableNetworkList, WlanGetProfile, WlanOpenHandle, WlanQueryInterface, WlanRegisterNotification,
    WlanScan, WlanSetProfile, DOT11_AUTH_ALGORITHM, DOT11_AUTH_ALGO_80211_OPEN, DOT11_AUTH_ALGO_RSNA,
    DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA, DOT11_AUTH_ALGO_WPA3_ENT, DOT11_AUTH_ALGO_WPA3_ENT_192,
    DOT11_AUTH_ALGO_WPA3_SAE, DOT11_SSID, L2_NOTIFICATION_DATA, WLAN_AVAILABLE_NETWORK_CONNECTED,
    WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_ATTRIBUTES,
    WLAN_CONNECTION_NOTIFICATION_DATA, WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO_LIST, WLAN_INTERFACE_STATE,
    WLAN_INTF_OPCODE, WLAN_MSM_NOTIFICATION_DATA, WLAN_NOTIFICATION_ACM, WLAN_NOTIFICATION_MSM,
    WLAN_NOTIFICATION_SOURCE_ACM, WLAN_NOTIFICATION_SOURCE_MSM, WLAN_NOTIFICATION_SOURCE_NONE,
};
use windypill_core::log;
use windypill_core::panel::wifi::{auth_phase, profile_name, profile_xml, LinkState, RawNetwork};

use crate::secret::{wide, wipe, wipe_u16};
use crate::worker::guard_callback;
use windypill_core::panel::WifiAuth;

/// Thông báo của WLAN cho bảng. `Debug` không in SSID.
pub enum WlanEvent {
    ScanDone,
    ScanFailed,
    /// Windows bắt đầu một lượt nối (`connection_start`).
    Started { ssid: Vec<u8> },
    Connected { ssid: Vec<u8> },
    ConnectFailed { ssid: Vec<u8>, reason: u32 },
    /// Một lần thử hỏng ở pha xác thực (MSM `disassociating`/`disconnected` hoặc ACM `connection_attempt_fail` với
    /// lý do `auth_phase`), vd. 0x48014 "PSK mismatch suspected" mỗi ~3,5 s khi khoá sai (C4). Lượt nối có thể vẫn
    /// chạy tiếp.
    AuthFailed { ssid: Vec<u8>, reason: u32 },
    /// MSM `associating`: Windows bắt đầu liên kết với SSID này (một lần thử của lượt nối đang chạy).
    Associating { ssid: Vec<u8> },
    Disconnected,
}

impl std::fmt::Debug for WlanEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ScanDone => f.write_str("ScanDone"),
            Self::ScanFailed => f.write_str("ScanFailed"),
            Self::Started { .. } => f.write_str("Started"),
            Self::Connected { .. } => f.write_str("Connected"),
            Self::ConnectFailed { reason, .. } => write!(f, "ConnectFailed({reason:#x})"),
            Self::AuthFailed { reason, .. } => write!(f, "AuthFailed({reason:#x})"),
            Self::Associating { .. } => f.write_str("Associating"),
            Self::Disconnected => f.write_str("Disconnected"),
        }
    }
}

type OnEvent = Box<dyn Fn(WlanEvent) + Send + Sync>;

/// Ngữ cảnh của callback (con trỏ đưa cho WLAN); giải phóng sau `WlanCloseHandle`.
struct Ctx {
    iface: GUID,
    on_event: OnEvent,
}

/// `E_INVALIDARG`: kiểu bảo mật không tạo được profile (doanh nghiệp, WEP…).
const E_INVALIDARG: HRESULT = HRESULT(0x8007_0057_u32 as i32);

fn check(code: u32) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(Error::from(HRESULT::from_win32(code)))
    }
}

fn ssid_bytes(s: &DOT11_SSID) -> Vec<u8> {
    s.ucSSID[..(s.uSSIDLength as usize).min(s.ucSSID.len())].to_vec()
}

fn from_wide(buf: &[u16]) -> String {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

/// Kiểu bảo mật mặc định của mạng → loại bảng hỗ trợ.
fn map_auth(algo: DOT11_AUTH_ALGORITHM, secured: bool) -> WifiAuth {
    match algo {
        DOT11_AUTH_ALGO_80211_OPEN if !secured => WifiAuth::Open,
        DOT11_AUTH_ALGO_RSNA_PSK => WifiAuth::Wpa2Psk,
        DOT11_AUTH_ALGO_WPA3_SAE => WifiAuth::Wpa3Sae,
        DOT11_AUTH_ALGO_WPA | DOT11_AUTH_ALGO_RSNA | DOT11_AUTH_ALGO_WPA3_ENT_192 | DOT11_AUTH_ALGO_WPA3_ENT => {
            WifiAuth::Enterprise
        }
        // WEP (mở + mã hoá), shared key, WPA-PSK đời đầu, OWE…: nối trong Settings.
        _ => WifiAuth::Other,
    }
}

/// Thông báo nối xong (`connection_complete`, luôn kết thúc một lần nối): mã 0 = nối được, khác 0 = thất bại.
/// `connection_attempt_fail` là từng lần thử (vd. mỗi BSSID) nên không dùng.
fn connection_event(ssid: Vec<u8>, reason: u32) -> WlanEvent {
    match reason {
        0 => WlanEvent::Connected { ssid },
        reason => WlanEvent::ConnectFailed { ssid, reason },
    }
}

unsafe extern "system" fn on_notification(data: *mut L2_NOTIFICATION_DATA, ctx: *mut c_void) {
    // Panic ở callback của hệ thống sẽ huỷ tiến trình: nuốt lại (hook panic không trả taskbar).
    let _ = guard_callback(|| unsafe { notification(data, ctx) });
}

/// Lần thử hỏng ở pha xác thực → `AuthFailed`; lý do khác (vd. ngắt bình thường, mã 0) → không báo.
fn auth_event(ssid: Vec<u8>, reason: u32) -> Option<WlanEvent> {
    auth_phase(reason).then_some(WlanEvent::AuthFailed { ssid, reason })
}

// Hằng `wlan_notification_acm_*` / `msm_*` của windows-rs viết thường.
#[allow(non_upper_case_globals)]
unsafe fn notification(data: *mut L2_NOTIFICATION_DATA, ctx: *mut c_void) {
    if data.is_null() || ctx.is_null() {
        return;
    }
    let d = unsafe { &*data };
    let c = unsafe { &*(ctx as *const Ctx) };
    if d.InterfaceGuid != c.iface {
        return;
    }
    let ev = if d.NotificationSource == WLAN_NOTIFICATION_SOURCE_ACM {
        unsafe { acm_event(d) }
    } else if d.NotificationSource == WLAN_NOTIFICATION_SOURCE_MSM {
        unsafe { msm_event(d) }
    } else {
        None
    };
    if let Some(ev) = ev {
        (c.on_event)(ev);
    }
}

#[allow(non_upper_case_globals)]
unsafe fn acm_event(d: &L2_NOTIFICATION_DATA) -> Option<WlanEvent> {
    let code = WLAN_NOTIFICATION_ACM(d.NotificationCode as i32);
    match code {
        wlan_notification_acm_scan_complete => Some(WlanEvent::ScanDone),
        wlan_notification_acm_scan_fail => Some(WlanEvent::ScanFailed),
        wlan_notification_acm_disconnected => Some(WlanEvent::Disconnected),
        wlan_notification_acm_connection_start
        | wlan_notification_acm_connection_complete
        | wlan_notification_acm_connection_attempt_fail => {
            let min = std::mem::offset_of!(WLAN_CONNECTION_NOTIFICATION_DATA, strProfileXml);
            if d.pData.is_null() || (d.dwDataSize as usize) < min {
                log::line(&format!("wlan_connection_data_short code={} size={}", code.0, d.dwDataSize));
                return None;
            }
            let cd = unsafe { &*(d.pData as *const WLAN_CONNECTION_NOTIFICATION_DATA) };
            let ssid = ssid_bytes(&cd.dot11Ssid);
            match code {
                wlan_notification_acm_connection_start => Some(WlanEvent::Started { ssid }),
                wlan_notification_acm_connection_complete => Some(connection_event(ssid, cd.wlanReasonCode)),
                // Từng lần thử (vd. mỗi BSSID): không kết thúc lượt nối, chỉ là gợi ý pha xác thực.
                _ => auth_event(ssid, cd.wlanReasonCode),
            }
        }
        _ => None,
    }
}

/// Mã MSM được dùng (đều mang `WLAN_MSM_NOTIFICATION_DATA`; mã MSM khác mang kiểu dữ liệu khác).
fn msm_used(code: WLAN_NOTIFICATION_MSM) -> bool {
    code == wlan_notification_msm_associating
        || code == wlan_notification_msm_disassociating
        || code == wlan_notification_msm_disconnected
}

/// MSM → sự kiện: `associating` → `Associating` (lượt sau Huỷ chỉ tính `AuthFailed` sau nó, review M2);
/// `disassociating` / `disconnected` mà lý do thuộc pha xác thực → `AuthFailed`.
fn msm_kind(code: WLAN_NOTIFICATION_MSM, ssid: Vec<u8>, reason: u32) -> Option<WlanEvent> {
    if code == wlan_notification_msm_associating {
        Some(WlanEvent::Associating { ssid })
    } else if msm_used(code) {
        auth_event(ssid, reason)
    } else {
        None
    }
}

unsafe fn msm_event(d: &L2_NOTIFICATION_DATA) -> Option<WlanEvent> {
    let code = WLAN_NOTIFICATION_MSM(d.NotificationCode as i32);
    if !msm_used(code) {
        return None;
    }
    if d.pData.is_null() || (d.dwDataSize as usize) < std::mem::size_of::<WLAN_MSM_NOTIFICATION_DATA>() {
        return None;
    }
    let md = unsafe { &*(d.pData as *const WLAN_MSM_NOTIFICATION_DATA) };
    msm_kind(code, ssid_bytes(&md.dot11Ssid), md.wlanReasonCode)
}

/// Trạng thái giao diện (`WlanQueryInterface(interface_state)`) → `LinkState`. Đã nối mà không đọc được SSID:
/// `Busy` (không kết luận).
fn link_from(state: WLAN_INTERFACE_STATE, ssid: Option<Vec<u8>>) -> LinkState {
    match state {
        s if s == wlan_interface_state_connected => ssid.map_or(LinkState::Busy, LinkState::Connected),
        s if s == wlan_interface_state_associating
            || s == wlan_interface_state_authenticating
            || s == wlan_interface_state_discovering
            || s == wlan_interface_state_disconnecting =>
        {
            LinkState::Busy
        }
        _ => LinkState::Idle,
    }
}

pub struct WlanSession {
    handle: HANDLE,
    iface: GUID,
    ctx: *mut Ctx,
    /// Profile do chính phiên này tạo (SSID, tên profile) và trước đó chưa có: được xoá khi sai mật khẩu.
    created: RefCell<Vec<(Vec<u8>, String)>>,
}

impl WlanSession {
    /// Mở handle WLAN, chọn giao diện Wi-Fi (đang nối, không thì cái đầu) và đăng ký thông báo ACM.
    /// `Ok(None)`: máy không có giao diện Wi-Fi.
    pub fn open(on_event: OnEvent) -> Result<Option<WlanSession>> {
        let (mut ver, mut handle) = (0u32, HANDLE::default());
        check(unsafe { WlanOpenHandle(2, None, &mut ver, &mut handle) })?;
        let iface = match pick_interface(handle) {
            Ok(Some(g)) => g,
            other => {
                unsafe { WlanCloseHandle(handle, None) };
                return other.map(|_| None);
            }
        };
        let ctx = Box::into_raw(Box::new(Ctx { iface, on_event }));
        let r = unsafe {
            // bIgnoreDuplicate = false: một kết quả nối giống hệt lần trước (vd. thử lại cùng mạng, cùng mã lỗi) vẫn
            // phải tới, nếu không bảng kẹt "Đang kết nối…". MSM (C4): lần bắt tay hỏng vì khoá sai tới ngay (~3 s),
            // còn ACM chỉ kết thúc lượt sau ~18 s. Mã MSM khác (sóng đổi…) bị lọc trong callback, không post.
            WlanRegisterNotification(
                handle,
                WLAN_NOTIFICATION_SOURCE_ACM | WLAN_NOTIFICATION_SOURCE_MSM,
                false,
                Some(on_notification),
                Some(ctx as *const c_void),
                None,
                None,
            )
        };
        if r != 0 {
            unsafe {
                WlanCloseHandle(handle, None);
                drop(Box::from_raw(ctx));
            }
            return Err(Error::from(HRESULT::from_win32(r)));
        }
        Ok(Some(WlanSession { handle, iface, ctx, created: RefCell::new(Vec::new()) }))
    }

    /// Yêu cầu quét (trả về ngay; xong thì có `ScanDone`/`ScanFailed`).
    pub fn scan(&self) -> Result<()> {
        check(unsafe { WlanScan(self.handle, &self.iface, None, None, None) })
    }

    /// Kết quả quét gần nhất của Windows (mạng hạ tầng; mạng có profile có thể xuất hiện hai lần). Lỗi → rỗng.
    pub fn networks(&self) -> Vec<RawNetwork> {
        let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
        let r = unsafe { WlanGetAvailableNetworkList(self.handle, &self.iface, 0, None, &mut list) };
        if r != 0 || list.is_null() {
            log::line(&format!("wlan_networks_failed {r}"));
            return Vec::new();
        }
        let mut out = Vec::new();
        unsafe {
            let n = (*list).dwNumberOfItems as usize;
            let items = std::slice::from_raw_parts((*list).Network.as_ptr(), n);
            for it in items.iter().filter(|it| it.dot11BssType == dot11_BSS_type_infrastructure) {
                let has_profile = it.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0;
                out.push(RawNetwork {
                    ssid: ssid_bytes(&it.dot11Ssid),
                    signal: it.wlanSignalQuality.min(100) as u8,
                    auth: map_auth(it.dot11DefaultAuthAlgorithm, it.bSecurityEnabled.as_bool()),
                    connected: it.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                    profile: has_profile.then(|| from_wide(&it.strProfileName)).filter(|p| !p.is_empty()),
                });
            }
            WlanFreeMemory(list as *const c_void);
        }
        out
    }

    /// Nối theo profile đã lưu (trả về ngay; kết quả đến bằng thông báo).
    pub fn connect_profile(&self, profile: &str) -> Result<()> {
        let name = wide(profile);
        let params = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(name.as_ptr()),
            pDot11Ssid: std::ptr::null_mut(),
            pDesiredBssidList: std::ptr::null_mut(),
            dot11BssType: dot11_BSS_type_infrastructure,
            dwFlags: 0,
        };
        check(unsafe { WlanConnect(self.handle, &self.iface, &params, None) })
    }

    /// Tạo profile (toàn máy, như Settings) từ `profile_xml` rồi nối. Profile chưa có trước đó được nhớ để
    /// `forget_created` xoá khi sai mật khẩu. Bản XML (chứa mật khẩu) bị ghi đè 0 ngay sau `WlanSetProfile`.
    pub fn connect_new(&self, ssid: &[u8], auth: WifiAuth, password: Option<&str>) -> Result<()> {
        let mut xml = profile_xml(ssid, auth, password).ok_or_else(|| Error::new(E_INVALIDARG, "unsupported auth"))?;
        let mut xml_w = wide(&xml);
        wipe(&mut xml);
        let name = profile_name(ssid);
        let name_w = wide(&name);
        let existed = self.profile_exists(&name_w);
        let mut reason = 0u32;
        let r = unsafe {
            WlanSetProfile(
                self.handle,
                &self.iface,
                0,
                PCWSTR(xml_w.as_ptr()),
                PCWSTR::null(),
                true,
                None,
                &mut reason,
            )
        };
        wipe_u16(&mut xml_w);
        if r != 0 {
            log::line(&format!("wlan_set_profile_failed {r} reason={reason:#x}"));
            return Err(Error::from(HRESULT::from_win32(r)));
        }
        if !existed {
            let mut created = self.created.borrow_mut();
            created.retain(|(s, _)| s != ssid);
            created.push((ssid.to_vec(), name.clone()));
        }
        self.connect_profile(&name)
    }

    fn profile_exists(&self, name_w: &[u16]) -> bool {
        let mut xml = PWSTR::null();
        let r = unsafe { WlanGetProfile(self.handle, &self.iface, PCWSTR(name_w.as_ptr()), None, &mut xml, None, None) };
        if r == 0 && !xml.is_null() {
            // XML của profile cũ có thể chứa khoá: ghi đè trước khi trả.
            unsafe {
                let n = xml.len();
                wipe_u16(std::slice::from_raw_parts_mut(xml.0, n));
                WlanFreeMemory(xml.0 as *const c_void);
            }
        }
        r == 0
    }

    /// Xoá profile mà phiên này tạo cho `ssid` (vd. sai mật khẩu). Không phải do phiên tạo: không làm gì.
    pub fn forget_created(&self, ssid: &[u8]) {
        let taken = {
            let mut created = self.created.borrow_mut();
            created.iter().position(|(s, _)| s == ssid).map(|i| created.remove(i))
        };
        let Some((_, name)) = taken else { return };
        let name_w = wide(&name);
        let r = unsafe { WlanDeleteProfile(self.handle, &self.iface, PCWSTR(name_w.as_ptr()), None) };
        log::line(&format!("wlan_forget_created r={r}"));
    }

    /// Profile vừa tạo cho `ssid` đã nối được: giữ lại (không còn bị `forget_created` xoá).
    pub fn keep_created(&self, ssid: &[u8]) {
        self.created.borrow_mut().retain(|(s, _)| s != ssid);
    }

    /// "Quên" mạng: xoá profile `profile` (đang nối bằng nó thì Windows tự ngắt). Trả về ngay.
    pub fn forget(&self, profile: &str) -> Result<()> {
        self.created.borrow_mut().retain(|(_, p)| p != profile);
        let name_w = wide(profile);
        check(unsafe { WlanDeleteProfile(self.handle, &self.iface, PCWSTR(name_w.as_ptr()), None) })
    }

    /// Đọc một mục `WlanQueryInterface` (bộ nhớ của WLAN, giải phóng sau `f`). Lỗi → `None`.
    fn query<T, R>(&self, op: WLAN_INTF_OPCODE, f: impl FnOnce(&T) -> R) -> Option<R> {
        let (mut size, mut data) = (0u32, std::ptr::null_mut::<c_void>());
        let r = unsafe { WlanQueryInterface(self.handle, &self.iface, op, None, &mut size, &mut data, None) };
        if r != 0 || data.is_null() {
            return None;
        }
        let out = ((size as usize) >= std::mem::size_of::<T>()).then(|| f(unsafe { &*(data as *const T) }));
        unsafe { WlanFreeMemory(data as *const c_void) };
        out
    }

    /// Trạng thái giao diện lúc này (đang nối / rảnh / đã nối mạng nào). Đọc không được: `Busy` (không kết luận).
    pub fn link_state(&self) -> LinkState {
        let Some(state) = self.query(wlan_intf_opcode_interface_state, |s: &WLAN_INTERFACE_STATE| *s) else {
            return LinkState::Busy;
        };
        let ssid = (state == wlan_interface_state_connected)
            .then(|| {
                self.query(wlan_intf_opcode_current_connection, |a: &WLAN_CONNECTION_ATTRIBUTES| {
                    ssid_bytes(&a.wlanAssociationAttributes.dot11Ssid)
                })
            })
            .flatten();
        link_from(state, ssid)
    }

    pub fn disconnect(&self) -> Result<()> {
        check(unsafe { WlanDisconnect(self.handle, &self.iface, None) })
    }
}

impl Drop for WlanSession {
    fn drop(&mut self) {
        unsafe {
            let r = WlanRegisterNotification(self.handle, WLAN_NOTIFICATION_SOURCE_NONE, true, None, None, None, None);
            if r != 0 {
                log::line(&format!("wlan_unregister_failed {r}"));
            }
            // Trả về khi không còn callback nào chạy: sau đó mới giải phóng ngữ cảnh.
            WlanCloseHandle(self.handle, None);
            drop(Box::from_raw(self.ctx));
        }
    }
}

/// Giao diện Wi-Fi đang nối, không thì cái đầu tiên; không có → `None`.
fn pick_interface(handle: HANDLE) -> Result<Option<GUID>> {
    let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
    check(unsafe { WlanEnumInterfaces(handle, None, &mut list) })?;
    if list.is_null() {
        return Ok(None);
    }
    unsafe {
        let n = (*list).dwNumberOfItems as usize;
        let items = std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), n);
        let pick = items
            .iter()
            .find(|i| i.isState == wlan_interface_state_connected)
            .or_else(|| items.first())
            .map(|i| i.InterfaceGuid);
        WlanFreeMemory(list as *const c_void);
        Ok(pick)
    }
}

/// Tên mạng Wi-Fi đang nối (giao diện đầu tiên ở trạng thái đã nối), không nối / không có Wi-Fi / lỗi → `None`.
/// Mở và đóng handle WLAN trong hàm, có thể chặn: gọi ở luồng phụ.
pub fn current_ssid() -> Option<String> {
    unsafe {
        let (mut ver, mut handle) = (0u32, HANDLE::default());
        if WlanOpenHandle(2, None, &mut ver, &mut handle) != 0 {
            return None;
        }
        let mut out = None;
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(handle, None, &mut list) == 0 && !list.is_null() {
            let n = (*list).dwNumberOfItems as usize;
            let items = std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), n);
            for it in items.iter().filter(|i| i.isState == wlan_interface_state_connected) {
                let (mut size, mut data) = (0u32, std::ptr::null_mut::<c_void>());
                let r = WlanQueryInterface(
                    handle,
                    &it.InterfaceGuid,
                    wlan_intf_opcode_current_connection,
                    None,
                    &mut size,
                    &mut data,
                    None,
                );
                if r != 0 || data.is_null() {
                    continue;
                }
                if (size as usize) >= std::mem::size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
                    let a = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                    let ssid = ssid_bytes(&a.wlanAssociationAttributes.dot11Ssid);
                    if !ssid.is_empty() {
                        out = Some(String::from_utf8_lossy(&ssid).into_owned());
                    }
                }
                WlanFreeMemory(data as *const c_void);
                if out.is_some() {
                    break;
                }
            }
            WlanFreeMemory(list as *const c_void);
        }
        WlanCloseHandle(handle, None);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_mapping() {
        use windows::Win32::NetworkManagement::WiFi::{DOT11_AUTH_ALGO_OWE, DOT11_AUTH_ALGO_WPA_PSK};
        assert_eq!(map_auth(DOT11_AUTH_ALGO_80211_OPEN, false), WifiAuth::Open);
        assert_eq!(map_auth(DOT11_AUTH_ALGO_80211_OPEN, true), WifiAuth::Other, "WEP");
        assert_eq!(map_auth(DOT11_AUTH_ALGO_RSNA_PSK, true), WifiAuth::Wpa2Psk);
        assert_eq!(map_auth(DOT11_AUTH_ALGO_WPA3_SAE, true), WifiAuth::Wpa3Sae);
        assert_eq!(map_auth(DOT11_AUTH_ALGO_RSNA, true), WifiAuth::Enterprise);
        assert_eq!(map_auth(DOT11_AUTH_ALGO_WPA3_ENT, true), WifiAuth::Enterprise);
        assert_eq!(map_auth(DOT11_AUTH_ALGO_WPA_PSK, true), WifiAuth::Other);
        assert_eq!(map_auth(DOT11_AUTH_ALGO_OWE, false), WifiAuth::Other);
    }

    #[test]
    fn event_debug_hides_ssid() {
        let s = format!("{:?}", WlanEvent::ConnectFailed { ssid: b"Nha_Bill".to_vec(), reason: 0x48014 });
        assert_eq!(s, "ConnectFailed(0x48014)");
        assert_eq!(format!("{:?}", WlanEvent::Connected { ssid: b"Nha_Bill".to_vec() }), "Connected");
    }

    #[test]
    fn ssid_and_wide_helpers() {
        let mut s = DOT11_SSID { uSSIDLength: 40, ucSSID: [0x41; 32] };
        assert_eq!(ssid_bytes(&s).len(), 32, "length clamped to the buffer");
        s.uSSIDLength = 2;
        assert_eq!(ssid_bytes(&s), b"AA");
        assert_eq!(from_wide(&[0x4E, 0x68, 0, 0x41]), "Nh");
    }

    #[test]
    fn link_state_mapping() {
        use windows::Win32::NetworkManagement::WiFi::{
            wlan_interface_state_ad_hoc_network_formed, wlan_interface_state_associating,
            wlan_interface_state_authenticating, wlan_interface_state_disconnected,
            wlan_interface_state_disconnecting, wlan_interface_state_discovering, wlan_interface_state_not_ready,
        };
        for s in [
            wlan_interface_state_associating,
            wlan_interface_state_authenticating,
            wlan_interface_state_discovering,
            wlan_interface_state_disconnecting,
        ] {
            assert_eq!(link_from(s, None), LinkState::Busy, "{s:?}");
        }
        for s in [wlan_interface_state_disconnected, wlan_interface_state_not_ready, wlan_interface_state_ad_hoc_network_formed] {
            assert_eq!(link_from(s, None), LinkState::Idle, "{s:?}");
        }
        assert_eq!(link_from(wlan_interface_state_connected, Some(b"Nha".to_vec())), LinkState::Connected(b"Nha".to_vec()));
        assert_eq!(link_from(wlan_interface_state_connected, None), LinkState::Busy, "SSID unreadable: no verdict");
    }

    #[test]
    fn auth_hint_only_for_security_reasons() {
        assert!(matches!(auth_event(b"A".to_vec(), 0x48014), Some(WlanEvent::AuthFailed { reason: 0x48014, .. })));
        assert!(matches!(auth_event(b"A".to_vec(), 0x38006), Some(WlanEvent::AuthFailed { .. })));
        assert!(auth_event(b"A".to_vec(), 0).is_none());
        assert!(auth_event(b"A".to_vec(), 0x38001).is_none(), "user cancelled is not an auth failure");
        assert!(auth_event(b"A".to_vec(), 0x2800B).is_none());
        assert_eq!(format!("{:?}", WlanEvent::AuthFailed { ssid: b"Nha_Bill".to_vec(), reason: 0x48014 }), "AuthFailed(0x48014)");
    }

    #[test]
    fn msm_mapping() {
        use windows::Win32::NetworkManagement::WiFi::wlan_notification_msm_signal_quality_change;
        let assoc = msm_kind(wlan_notification_msm_associating, b"A".to_vec(), 0);
        assert!(matches!(assoc, Some(WlanEvent::Associating { ref ssid }) if ssid == b"A"));
        assert_eq!(format!("{:?}", assoc.unwrap()), "Associating", "SSID hidden");
        assert!(matches!(
            msm_kind(wlan_notification_msm_disconnected, b"A".to_vec(), 0x48014),
            Some(WlanEvent::AuthFailed { reason: 0x48014, .. })
        ));
        assert!(msm_kind(wlan_notification_msm_disassociating, b"A".to_vec(), 0).is_none());
        assert!(msm_kind(wlan_notification_msm_signal_quality_change, b"A".to_vec(), 0x48014).is_none());
    }

    #[test]
    fn start_event_hides_ssid() {
        assert_eq!(format!("{:?}", WlanEvent::Started { ssid: b"Nha_Bill".to_vec() }), "Started");
    }

    #[test]
    fn only_completion_reason_decides() {
        assert!(matches!(connection_event(b"A".to_vec(), 0), WlanEvent::Connected { ssid } if ssid == b"A"));
        assert!(matches!(
            connection_event(b"A".to_vec(), 0x48014),
            WlanEvent::ConnectFailed { reason: 0x48014, .. }
        ));
    }

    /// Chỉ đọc (mở phiên, đọc danh sách, quét; không nối, không tạo profile). In số mạng và thời gian, không in SSID.
    /// Chạy tay: `cargo test -p windypill-platform wlan -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn read_only_timings() {
        let t = std::time::Instant::now();
        let s = WlanSession::open(Box::new(|e| println!("event {e:?}"))).unwrap();
        println!("open {} ms some={}", t.elapsed().as_millis(), s.is_some());
        let Some(s) = s else { return };
        let t = std::time::Instant::now();
        let v = s.networks();
        println!("networks {} ms n={}", t.elapsed().as_millis(), v.len());
        let t = std::time::Instant::now();
        let link = match s.link_state() {
            LinkState::Busy => "busy",
            LinkState::Idle => "idle",
            LinkState::Connected(_) => "connected",
        };
        println!("link {link} {} ms", t.elapsed().as_millis());
        let t = std::time::Instant::now();
        println!("scan {:?} {} ms", s.scan().map_err(|e| e.code()), t.elapsed().as_millis());
        std::thread::sleep(std::time::Duration::from_secs(12));
        let t = std::time::Instant::now();
        drop(s);
        println!("drop {} ms", t.elapsed().as_millis());
    }

    /// Chỉ đọc; không in tên mạng. Chạy tay: `cargo test -p windypill-platform current_ssid -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn current_ssid_read_only() {
        let t = std::time::Instant::now();
        let s = current_ssid();
        println!("current_ssid some={} len={} {} ms", s.is_some(), s.map_or(0, |s| s.len()), t.elapsed().as_millis());
    }
}

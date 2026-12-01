//! Pin và chế độ hiệu năng cho bảng pin: `GetSystemPowerStatus`; overlay của gói Balanced qua
//! `PowerGetEffectiveOverlayScheme`/`PowerSetActiveOverlayScheme` (không tài liệu — chính thanh trượt pin của
//! Windows 10 dùng) nạp bằng `GetProcAddress`, thiếu hàm thì `ModeState::Unavailable` chứ không crash.
//!
//! `watch`: thông báo nguồn (`PowerSettingRegisterNotification`, callback) chỉ khi bảng pin mở; `PowerWatch` Drop
//! huỷ đăng ký. Callback chạy ở luồng của hệ thống: đọc lại trạng thái, chỉ gọi closure khi trạng thái đổi.

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::core::{s, w, Error, Result, GUID};
use windows::Win32::Foundation::{LocalFree, E_NOTIMPL, HANDLE, HLOCAL, WIN32_ERROR};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, PowerGetActiveScheme, PowerReadFriendlyName, PowerSettingRegisterNotification,
    PowerSettingUnregisterNotification, DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, HPOWERNOTIFY, SYSTEM_POWER_STATUS,
};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK;
use windypill_core::log;
pub use windypill_core::panel::battery::{ModeState, PowerInfo, PowerSnapshot};
pub use windypill_core::panel::PowerMode;

/// Gói nguồn Balanced: overlay chỉ có tác dụng trên gói này.
const SCHEME_BALANCED: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);

/// Thông báo nguồn theo dõi khi bảng pin mở: cắm/rút sạc, phần trăm pin, Trình tiết kiệm pin, đổi gói nguồn.
const WATCHED: [GUID; 4] = [
    // GUID_ACDC_POWER_SOURCE
    GUID::from_u128(0x5d3e9a59_e9d5_4b00_a6bd_ff34ff516548),
    // GUID_BATTERY_PERCENTAGE_REMAINING
    GUID::from_u128(0xa7ad8041_b45a_4cae_87a3_eecbb468a9e1),
    // GUID_POWER_SAVING_STATUS
    GUID::from_u128(0xe00958c0_c213_4ace_ac77_fecced2eeea5),
    // GUID_POWERSCHEME_PERSONALITY
    GUID::from_u128(0x245d8541_3943_4422_b025_13a784f679b7),
];

/// `PBT_POWERSETTINGCHANGE`.
const PBT_POWERSETTINGCHANGE: u32 = 0x8013;

/// Phần trăm, cắm sạc, thời gian còn lại, Trình tiết kiệm pin; `None` nếu máy không có pin.
pub fn power_info() -> Option<PowerInfo> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    // 128 = không có pin, 255 = không rõ.
    if s.BatteryFlag & 128 != 0 || s.BatteryFlag == 255 || s.BatteryLifePercent == 255 {
        return None;
    }
    Some(PowerInfo {
        percent: s.BatteryLifePercent.min(100),
        on_ac: s.ACLineStatus == 1,
        seconds_left: (s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime),
        saver_on: s.SystemStatusFlag == 1,
    })
}

type GetOverlay = unsafe extern "system" fn(*mut GUID) -> u32;
type SetOverlay = unsafe extern "system" fn(GUID) -> u32;

/// Hai hàm overlay của powrprof.dll (tra một lần); `None` nếu Windows không có.
fn overlay_fns() -> Option<(GetOverlay, SetOverlay)> {
    static FNS: OnceLock<Option<(GetOverlay, SetOverlay)>> = OnceLock::new();
    *FNS.get_or_init(|| unsafe {
        let module = GetModuleHandleW(w!("powrprof.dll"))
            .or_else(|_| LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32));
        let Ok(module) = module else {
            log::line("power_overlay_unavailable no powrprof.dll");
            return None;
        };
        let get = GetProcAddress(module, s!("PowerGetEffectiveOverlayScheme"));
        let set = GetProcAddress(module, s!("PowerSetActiveOverlayScheme"));
        match (get, set) {
            (Some(get), Some(set)) => Some((
                std::mem::transmute::<unsafe extern "system" fn() -> isize, GetOverlay>(get),
                std::mem::transmute::<unsafe extern "system" fn() -> isize, SetOverlay>(set),
            )),
            _ => {
                log::line(&format!("power_overlay_unavailable get={} set={}", get.is_some(), set.is_some()));
                None
            }
        }
    })
}

/// GUID dạng "XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX" (chữ hoa, không ngoặc).
fn guid_str(g: &GUID) -> String {
    let d4 = g.data4;
    format!(
        "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        g.data1, g.data2, g.data3, d4[0], d4[1], d4[2], d4[3], d4[4], d4[5], d4[6], d4[7]
    )
}

/// Gói nguồn đang hoạt động.
fn active_scheme() -> Option<GUID> {
    let mut p: *mut GUID = std::ptr::null_mut();
    let r = unsafe { PowerGetActiveScheme(None, &mut p) };
    if r.0 != 0 || p.is_null() {
        log::line(&format!("power_active_scheme_failed {}", r.0));
        return None;
    }
    let g = unsafe { *p };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(p as *mut c_void)));
    }
    Some(g)
}

/// Tên thân thiện của gói nguồn (vd. "High performance"); lỗi → "khác".
fn scheme_name(scheme: &GUID) -> String {
    unsafe {
        let mut size = 0u32;
        if PowerReadFriendlyName(None, Some(scheme), None, None, None, &mut size).0 != 0 || size < 2 {
            return "khác".to_owned();
        }
        let mut buf = vec![0u16; (size as usize).div_ceil(2)];
        if PowerReadFriendlyName(None, Some(scheme), None, None, Some(buf.as_mut_ptr() as *mut u8), &mut size).0 != 0 {
            return "khác".to_owned();
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let name = String::from_utf16_lossy(&buf[..end]);
        if name.trim().is_empty() {
            "khác".to_owned()
        } else {
            name
        }
    }
}

/// Chế độ hiệu năng hiện tại: gói khác Balanced → `OtherScheme(tên)`; thiếu hàm overlay, lỗi hay overlay lạ →
/// `Unavailable`.
pub fn power_mode() -> ModeState {
    let Some(scheme) = active_scheme() else { return ModeState::Unavailable };
    if scheme != SCHEME_BALANCED {
        return ModeState::OtherScheme(scheme_name(&scheme));
    }
    let Some((get, _)) = overlay_fns() else { return ModeState::Unavailable };
    let mut g = GUID::zeroed();
    let r = unsafe { get(&mut g) };
    if r != 0 {
        log::line(&format!("power_overlay_get_failed {r}"));
        return ModeState::Unavailable;
    }
    let s = guid_str(&g);
    match PowerMode::from_guid(&s) {
        Some(m) => ModeState::Mode(m),
        None => {
            log::line(&format!("power_overlay_unknown {s}"));
            ModeState::Unavailable
        }
    }
}

/// Đặt overlay của gói Balanced (như kéo thanh trượt pin của Windows).
pub fn set_power_mode(m: PowerMode) -> Result<()> {
    let Some((_, set)) = overlay_fns() else { return Err(Error::from(E_NOTIMPL)) };
    let g = GUID::try_from(m.guid())?;
    WIN32_ERROR(unsafe { set(g) }).ok()
}

/// Pin và chế độ đọc cùng lúc.
pub fn snapshot() -> PowerSnapshot {
    PowerSnapshot { info: power_info(), mode: power_mode() }
}

type Notify = Box<dyn Fn(PowerSnapshot) + Send>;

/// Đăng ký đang sống, theo id (context của callback là id chứ không phải con trỏ: callback muộn sau Drop chỉ
/// không tìm thấy id).
struct Watcher {
    id: usize,
    last: PowerSnapshot,
    notify: Notify,
}

static WATCHERS: Mutex<Vec<Watcher>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

fn watchers() -> std::sync::MutexGuard<'static, Vec<Watcher>> {
    WATCHERS.lock().unwrap_or_else(|e| e.into_inner())
}

unsafe extern "system" fn on_power_setting(context: *const c_void, kind: u32, _setting: *const c_void) -> u32 {
    if kind != PBT_POWERSETTINGCHANGE {
        return 0;
    }
    let id = context as usize;
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // Đọc ngoài khoá (gọi dịch vụ nguồn).
        let snap = snapshot();
        let mut list = watchers();
        if let Some(w) = list.iter_mut().find(|w| w.id == id) {
            // Windows gửi giá trị hiện tại ngay khi đăng ký, và vài GUID cùng đổi một lúc: chỉ báo khi khác.
            if w.last != snap {
                w.last = snap.clone();
                (w.notify)(snap);
            }
        }
    }));
    0
}

/// Theo dõi nguồn khi bảng pin mở; Drop huỷ đăng ký.
pub struct PowerWatch {
    id: usize,
    handles: Vec<*mut c_void>,
    /// Giữ sống suốt thời gian đăng ký.
    _params: Box<DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS>,
}

/// Bắt đầu theo dõi; `initial` là trạng thái bảng vừa đọc (chỉ báo khi khác nó). `notify` chạy ở luồng hệ thống.
pub fn watch(initial: PowerSnapshot, notify: Notify) -> Result<PowerWatch> {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    watchers().push(Watcher { id, last: initial, notify });
    let params =
        Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(on_power_setting), Context: id as *mut c_void });
    let mut handles = Vec::with_capacity(WATCHED.len());
    let mut last_err = WIN32_ERROR(0);
    for g in &WATCHED {
        let mut h: *mut c_void = std::ptr::null_mut();
        let r = unsafe {
            PowerSettingRegisterNotification(
                g,
                DEVICE_NOTIFY_CALLBACK,
                HANDLE(&*params as *const DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS as *mut c_void),
                &mut h,
            )
        };
        if r.0 == 0 && !h.is_null() {
            handles.push(h);
        } else {
            log::line(&format!("power_watch_register_failed {} {}", guid_str(g), r.0));
            last_err = r;
        }
    }
    let watch = PowerWatch { id, handles, _params: params };
    if watch.handles.is_empty() {
        // Drop gỡ watcher khỏi danh sách.
        drop(watch);
        return Err(Error::from(last_err.to_hresult()));
    }
    Ok(watch)
}

impl Drop for PowerWatch {
    fn drop(&mut self) {
        for h in self.handles.drain(..) {
            let r = unsafe { PowerSettingUnregisterNotification(HPOWERNOTIFY(h as isize)) };
            if r.0 != 0 {
                log::line(&format!("power_watch_unregister_failed {}", r.0));
            }
        }
        let id = self.id;
        watchers().retain(|w| w.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_text_matches_core_modes() {
        for m in [PowerMode::Saver, PowerMode::Balanced, PowerMode::Performance] {
            let g = GUID::try_from(m.guid()).unwrap();
            assert_eq!(guid_str(&g), m.guid());
        }
        assert_eq!(guid_str(&SCHEME_BALANCED), "381B4222-F694-41F0-9685-FF5BB260DF2E");
    }
}

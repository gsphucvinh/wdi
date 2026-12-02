//! Phím tắt mở dashboard: Alt+Space (`RegisterHotKey`, chiếm luôn phím menu cửa sổ của Windows như PowerToys Run).
//! `WM_HOTKEY` tới `hwnd` với `wParam == DASHBOARD_HOTKEY_ID`.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_SPACE};
use windypill_core::log;

/// Id của hotkey (wParam của `WM_HOTKEY`).
pub const DASHBOARD_HOTKEY_ID: i32 = 0x5750;

/// Id của phím đánh thức Ctrl+Alt+Space (hiện lại pill đang tự ẩn).
pub const WAKE_HOTKEY_ID: i32 = 0x5751;

/// Đăng ký Alt+Space cho `hwnd`. `false`: app khác đang giữ phím (hoặc lỗi khác) — người gọi hiện
/// `Alt+Space đang bị app khác dùng` và thử lại lần mở dashboard sau. Đã đăng ký rồi thì gỡ trước rồi đăng ký lại.
pub fn register_dashboard_hotkey(hwnd: HWND) -> bool {
    unsafe {
        // Phím đánh thức: hỏng thì chỉ log (không ảnh hưởng Alt+Space).
        let _ = UnregisterHotKey(Some(hwnd), WAKE_HOTKEY_ID);
        match RegisterHotKey(Some(hwnd), WAKE_HOTKEY_ID, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32) {
            Ok(()) => log::line("hotkey_registered ctrl_alt_space"),
            Err(e) => log::line(&format!("hotkey_register_failed ctrl_alt_space {e}")),
        }
        let _ = UnregisterHotKey(Some(hwnd), DASHBOARD_HOTKEY_ID);
        match RegisterHotKey(Some(hwnd), DASHBOARD_HOTKEY_ID, MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32) {
            Ok(()) => {
                log::line("hotkey_registered alt_space");
                true
            }
            Err(e) => {
                log::line(&format!("hotkey_register_failed {e}"));
                false
            }
        }
    }
}

/// Gỡ Alt+Space (chưa đăng ký thì không làm gì).
pub fn unregister_dashboard_hotkey(hwnd: HWND) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), DASHBOARD_HOTKEY_ID);
        let _ = UnregisterHotKey(Some(hwnd), WAKE_HOTKEY_ID);
    }
}

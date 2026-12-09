//! Phím tắt mở dashboard: Alt+Space (`RegisterHotKey`, chiếm luôn phím menu cửa sổ của Windows như PowerToys Run).
//! `WM_HOTKEY` tới `hwnd` với `wParam == DASHBOARD_HOTKEY_ID`. Alt+` ẩn / hiện island (`HIDE_HOTKEY_ID`).

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, VK_OEM_3, VK_SPACE};
use windypill_core::log;

/// Id của hotkey (wParam của `WM_HOTKEY`).
pub const DASHBOARD_HOTKEY_ID: i32 = 0x5750;

/// Id của phím ẩn / hiện island Alt+` (phím dấu huyền, trên phím Tab).
pub const HIDE_HOTKEY_ID: i32 = 0x5752;

/// Id của phím bật / tắt tự động ẩn Win+`.
pub const AUTOHIDE_HOTKEY_ID: i32 = 0x5753;

/// Id của phím mở thẳng trang Tiện ích Alt+Shift+Space.
pub const TOOLS_HOTKEY_ID: i32 = 0x5754;

/// Id của phím đánh thức Ctrl+Alt+Space (hiện lại pill đang tự ẩn).
pub const WAKE_HOTKEY_ID: i32 = 0x5751;

/// Id của phím Trích chữ Win+Shift+T. Hai phím công cụ không đăng ký bằng `RegisterHotKey` (Windows giữ):
/// hook bàn phím (`keyhook`) bắt và post `WM_HOTKEY` với id này.
pub const OCR_HOTKEY_ID: i32 = 0x5755;

/// Id của phím Lấy màu Win+Shift+C.
pub const PICK_HOTKEY_ID: i32 = 0x5756;
/// Win+Shift+M (Thước đo), cũng do hook bắn.
pub const RULER_HOTKEY_ID: i32 = 0x5757;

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
        // Alt+` ẩn / hiện island: hỏng thì chỉ log (Alt+Space vẫn hiện lại island đang ẩn).
        let _ = UnregisterHotKey(Some(hwnd), HIDE_HOTKEY_ID);
        match RegisterHotKey(Some(hwnd), HIDE_HOTKEY_ID, MOD_ALT | MOD_NOREPEAT, VK_OEM_3.0 as u32) {
            Ok(()) => log::line("hotkey_registered alt_backtick"),
            Err(e) => log::line(&format!("hotkey_register_failed alt_backtick {e}")),
        }
        // Alt+Shift+Space mở trang Tiện ích: hỏng thì chỉ log (còn vuốt trên đồng hồ).
        let _ = UnregisterHotKey(Some(hwnd), TOOLS_HOTKEY_ID);
        match RegisterHotKey(Some(hwnd), TOOLS_HOTKEY_ID, MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, VK_SPACE.0 as u32) {
            Ok(()) => log::line("hotkey_registered alt_shift_space"),
            Err(e) => log::line(&format!("hotkey_register_failed alt_shift_space {e}")),
        }
        // Win+` bật / tắt tự động ẩn: hỏng thì chỉ log.
        let _ = UnregisterHotKey(Some(hwnd), AUTOHIDE_HOTKEY_ID);
        match RegisterHotKey(Some(hwnd), AUTOHIDE_HOTKEY_ID, MOD_WIN | MOD_NOREPEAT, VK_OEM_3.0 as u32) {
            Ok(()) => log::line("hotkey_registered win_backtick"),
            Err(e) => log::line(&format!("hotkey_register_failed win_backtick {e}")),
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

/// Gỡ mọi phím tắt của WindyPill (chưa đăng ký thì không làm gì).
pub fn unregister_dashboard_hotkey(hwnd: HWND) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), DASHBOARD_HOTKEY_ID);
        let _ = UnregisterHotKey(Some(hwnd), WAKE_HOTKEY_ID);
        let _ = UnregisterHotKey(Some(hwnd), HIDE_HOTKEY_ID);
        let _ = UnregisterHotKey(Some(hwnd), AUTOHIDE_HOTKEY_ID);
        let _ = UnregisterHotKey(Some(hwnd), TOOLS_HOTKEY_ID);
    }
}

//! Ghim cửa sổ lên trên (thay Always On Top của PowerToys): `SetWindowPos(HWND_TOPMOST / HWND_NOTOPMOST)`.
//! Trạng thái đọc lại từ `WS_EX_TOPMOST` của chính cửa sổ, không lưu gì.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, IsWindow, SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, WS_EX_TOPMOST,
};

fn hwnd(wid: isize) -> HWND {
    HWND(wid as *mut _)
}

/// Cửa sổ còn sống và đang ghim không; `None` khi cửa sổ đã mất.
pub fn is_pinned(wid: isize) -> Option<bool> {
    let h = hwnd(wid);
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return None;
        }
        Some(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0)
    }
}

/// Ghim / bỏ ghim; `false` khi Windows từ chối (cửa sổ chạy quyền cao hơn, đã mất).
pub fn set_pinned(wid: isize, on: bool) -> bool {
    let after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    unsafe { SetWindowPos(hwnd(wid), Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) }.is_ok()
}

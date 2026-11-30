//! Phím tắt toàn cục dạng modifier + phím (RegisterHotKey).

use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, HWND};
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS};

// Phím ẩn/hiện island (` + Space) không đăng ký được bằng RegisterHotKey: xem `keyhook`.

#[derive(Debug, PartialEq)]
pub enum HotkeyError {
    Taken,
    Other(i32),
}

pub fn register_hotkey(hwnd: HWND, id: i32, mods: HOT_KEY_MODIFIERS, vk: u32) -> Result<(), HotkeyError> {
    unsafe { RegisterHotKey(Some(hwnd), id, mods, vk) }.map_err(|e| {
        if e.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() {
            HotkeyError::Taken
        } else {
            HotkeyError::Other(e.code().0)
        }
    })
}

pub fn unregister_hotkey(hwnd: HWND, id: i32) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), id);
    }
}

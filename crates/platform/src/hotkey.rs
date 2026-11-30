//! Phím tắt toàn cục.

use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, HWND};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_SPACE,
};

/// Ctrl+Alt+Space: ẩn/hiện island.
pub const TOGGLE_HOTKEY: (HOT_KEY_MODIFIERS, u32) =
    (HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_NOREPEAT.0), VK_SPACE.0 as u32);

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

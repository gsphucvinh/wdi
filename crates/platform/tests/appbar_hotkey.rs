use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, VK_F13};
use windows::Win32::UI::Shell::{ABN_FULLSCREENAPP, ABN_POSCHANGED};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SPI_GETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOW_EX_STYLE, WS_POPUP,
};
use windypill_core::geometry::Rect;
use windypill_platform::appbar::*;
use windypill_platform::hotkey::*;

fn hidden_window() -> HWND {
    unsafe {
        // Như windypill.exe: per-monitor V2, để work area và AppBar cùng đơn vị px vật lý.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None)
            .unwrap()
    }
}
fn primary_width() -> i32 { unsafe { GetSystemMetrics(SM_CXSCREEN) } }
fn work_area() -> RECT {
    let mut r = RECT::default();
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut RECT as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).unwrap();
    }
    r
}

#[test] fn second_registration_is_taken() {
    let (a, b) = (hidden_window(), hidden_window());
    let combo = (MOD_CONTROL | MOD_ALT | MOD_SHIFT, VK_F13.0 as u32);
    assert_eq!(register_hotkey(a, 1, combo.0, combo.1), Ok(()));
    assert_eq!(register_hotkey(b, 1, combo.0, combo.1), Err(HotkeyError::Taken));
    unregister_hotkey(a, 1);
}
#[test] fn decodes_fullscreen() {
    assert_eq!(decode_appbar_notify(ABN_FULLSCREENAPP as usize, 1), AppBarNotify::FullScreen(true));
    assert_eq!(decode_appbar_notify(ABN_POSCHANGED as usize, 0), AppBarNotify::PosChanged);
}
#[test] #[ignore] // đổi work area thật: chạy riêng, đóng mọi cửa sổ phóng to trước
fn appbar_reserves_top_strip() {
    let h = hidden_window();
    let mut bar = AppBar::register(h, 0x8000 + 1).unwrap();
    let got = bar.set_rect(Rect { left: 0, top: 0, right: primary_width(), bottom: 32 }).unwrap();
    assert_eq!(work_area().top, got.bottom);
    bar.unregister();
    assert_eq!(work_area().top, 0);
}

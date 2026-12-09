use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Shell::{ABN_FULLSCREENAPP, ABN_POSCHANGED};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SPI_GETWORKAREA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOW_EX_STYLE, WS_POPUP,
};
use windypill_core::geometry::Rect;
use windypill_platform::appbar::*;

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

#[test] fn tool_hotkey_ids_are_unique() {
    use windypill_platform::*;
    let ids = [DASHBOARD_HOTKEY_ID, WAKE_HOTKEY_ID, HIDE_HOTKEY_ID, AUTOHIDE_HOTKEY_ID, TOOLS_HOTKEY_ID, OCR_HOTKEY_ID, PICK_HOTKEY_ID];
    assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(), ids.len());
}

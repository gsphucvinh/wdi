use std::time::{Duration, Instant};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE};
use windypill_core::taskbar_guard::TaskbarOps;
use windypill_platform::tray_host::*;
use windypill_platform::Win32TaskbarOps;

fn pump_messages_for(d: Duration) {
    let end = Instant::now() + d;
    let mut msg = MSG::default();
    while Instant::now() < end {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test] #[ignore] // cần Explorer đang chạy
fn own_tray_window_is_not_treated_as_taskbar() {
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let host = TrayHost::start(Box::new(|| {})).unwrap();
    let wins = Win32TaskbarOps.taskbar_windows();
    assert!(!wins.contains(&(host.hwnd().0 as isize)));
    assert!(explorer_tray_hwnd().is_some());
}
#[test] #[ignore] // cần Explorer và ít nhất một app có icon khay
fn receives_icons_after_broadcast() {
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let host = TrayHost::start(Box::new(|| {})).unwrap();
    pump_messages_for(Duration::from_secs(3));
    // In ra để đối chiếu offset byte: tip đọc được nghĩa là bố cục đúng.
    for e in host.snapshot().iter() {
        let i = &e.icon;
        println!("icon id={} gen={} hwnd={:#x} uid={} flags={:#x} cb={:#x} hicon={:#x} copy={:#x} ver={} guid={} tip={:?}",
            i.id, i.generation, i.data.owner_hwnd, i.data.uid, i.data.flags, i.data.callback_message, i.data.icon,
            e.hicon, i.data.version, i.data.guid.is_some(), i.data.tip);
    }
    assert!(!host.snapshot().is_empty());
}

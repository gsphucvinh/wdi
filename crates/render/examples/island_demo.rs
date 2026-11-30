//! Viên thuốc trên màn hình chính, đồng hồ "14:05". Thoát bằng Ctrl+C trong console
//! hoặc kết thúc tiến trình (demo không ẩn taskbar nên giết tiến trình là an toàn).

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, TranslateMessage, WaitMessage, MSG, PM_REMOVE, WM_QUIT};
use windypill_core::geometry::Rect;
use windypill_render::Island;

fn main() -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut info);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let r = info.rcMonitor;
        let monitor = Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
        let mut island = Island::create(monitor, dx as f32 / 96.0)?;
        island.set_clock("14:05", "Thứ 2, 30/11");
        island.on_hit(Box::new(|hit, button, x, y| println!("hit {hit:?} {button:?} at ({x}, {y})")));
        island.show(true);
        let mut msg = MSG::default();
        loop {
            if !island.animating() {
                let _ = WaitMessage();
            }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if island.animating() {
                island.tick();
                let _ = DwmFlush();
            }
        }
    }
}

//! Màn hình chính và hệ số DPI của nó.

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windypill_core::geometry::Rect;

fn primary_info() -> (MONITORINFO, f32) {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut info);
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err() {
            dx = 96;
        }
        (info, dx as f32 / 96.0)
    }
}

pub fn primary_monitor() -> (Rect, f32) {
    let (info, scale) = primary_info();
    let r = info.rcMonitor;
    (Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }, scale)
}

/// Work area của màn hình chính (px vật lý): phải bằng cả màn hình vì island không giữ chỗ.
pub fn primary_work_area() -> Rect {
    let r = primary_info().0.rcWork;
    Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

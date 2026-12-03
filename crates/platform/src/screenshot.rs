//! Chụp màn hình: mở công cụ chụp vùng của Windows (`ms-screenclip:`), và loại cửa sổ island khỏi ảnh chụp.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, SW_SHOWNORMAL, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};
use windypill_core::log;

/// `on = true`: cửa sổ không lọt vào ảnh/quay màn hình (Windows 10 2004+). Chỉ dùng cho cửa sổ của tiến trình này.
pub fn exclude_from_capture(hwnd: HWND, on: bool) {
    let affinity = if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    if let Err(e) = unsafe { SetWindowDisplayAffinity(hwnd, affinity) } {
        log::line(&format!("capture_affinity_failed on={on} {e}"));
    }
}

/// Mở lớp chọn vùng của Windows; `false` khi shell không mở được.
pub fn open_snip() -> bool {
    let r = unsafe { ShellExecuteW(None, w!("open"), w!("ms-screenclip:"), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    // ShellExecuteW: giá trị > 32 là thành công.
    let ok = r.0 as usize > 32;
    if !ok {
        log::line(&format!("screenclip_failed {}", r.0 as usize));
    }
    ok
}

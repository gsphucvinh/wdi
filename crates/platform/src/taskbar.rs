//! Thao tác thật trên taskbar của Explorer.

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, ShowWindow, SW_HIDE, SW_SHOWNA,
};
use windypill_core::taskbar_guard::TaskbarOps;

const ABS_AUTOHIDE: u32 = 0x1;

pub struct Win32TaskbarOps;

/// Tên lớp cửa sổ (tối đa 63 ký tự).
pub(crate) fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub(crate) fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

/// Mọi cửa sổ top-level có lớp nằm trong `classes` và **không** thuộc tiến trình hiện tại.
pub(crate) fn foreign_windows_of_class(classes: &[&str]) -> Vec<HWND> {
    struct Ctx<'a> {
        classes: &'a [&'a str],
        own_pid: u32,
        out: Vec<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        if ctx.classes.contains(&class_name(hwnd).as_str()) && window_pid(hwnd) != ctx.own_pid {
            ctx.out.push(hwnd);
        }
        BOOL(1)
    }
    let mut ctx = Ctx { classes, own_pid: unsafe { GetCurrentProcessId() }, out: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

fn appbar_data() -> APPBARDATA {
    APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() }
}

impl TaskbarOps for Win32TaskbarOps {
    fn taskbar_windows(&self) -> Vec<isize> {
        foreign_windows_of_class(&["Shell_TrayWnd", "Shell_SecondaryTrayWnd"])
            .into_iter()
            .map(|h| h.0 as isize)
            .collect()
    }

    fn set_visible(&self, hwnd: isize, visible: bool) {
        let cmd = if visible { SW_SHOWNA } else { SW_HIDE };
        unsafe {
            let _ = ShowWindow(HWND(hwnd as *mut _), cmd);
        }
    }

    fn autohide(&self) -> bool {
        let mut abd = appbar_data();
        let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) } as u32;
        state & ABS_AUTOHIDE != 0
    }

    fn set_autohide(&self, on: bool) {
        let mut abd = appbar_data();
        // Giữ nguyên các bit khác (ABS_ALWAYSONTOP).
        let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) } as u32;
        let new_state = if on { state | ABS_AUTOHIDE } else { state & !ABS_AUTOHIDE };
        if let Some(&tray) = foreign_windows_of_class(&["Shell_TrayWnd"]).first() {
            abd.hWnd = tray;
        }
        abd.lParam = LPARAM(new_state as isize);
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut abd) };
    }
}

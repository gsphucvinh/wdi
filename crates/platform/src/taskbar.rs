//! Thao tác thật trên taskbar của Explorer.

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, ShowWindow, ShowWindowAsync, EVENT_OBJECT_SHOW, OBJID_WINDOW, SW_HIDE,
    SW_SHOWNA, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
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
    windows_of_class(classes, false)
}

/// Mọi cửa sổ top-level có lớp nằm trong `classes` và thuộc tiến trình hiện tại.
pub(crate) fn own_windows_of_class(classes: &[&str]) -> Vec<HWND> {
    windows_of_class(classes, true)
}

fn windows_of_class(classes: &[&str], own: bool) -> Vec<HWND> {
    struct Ctx<'a> {
        classes: &'a [&'a str],
        own_pid: u32,
        own: bool,
        out: Vec<HWND>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        if ctx.classes.contains(&class_name(hwnd).as_str()) && (window_pid(hwnd) == ctx.own_pid) == ctx.own {
            ctx.out.push(hwnd);
        }
        BOOL(1)
    }
    let mut ctx = Ctx { classes, own_pid: unsafe { GetCurrentProcessId() }, own, out: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.out
}

fn appbar_data() -> APPBARDATA {
    APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() }
}

const TASKBAR_CLASSES: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

thread_local! {
    static ON_TASKBAR_SHOWN: std::cell::RefCell<Option<Box<dyn FnMut()>>> = const { std::cell::RefCell::new(None) };
}

/// Báo khi Explorer tự hiện lại một taskbar (vd. sau khi đổi auto-hide), để ẩn lại ngay.
/// Hook out-of-context: callback chạy trong vòng lặp message của luồng gọi, không polling.
pub struct TaskbarShowWatch {
    hook: HWINEVENTHOOK,
}

unsafe extern "system" fn on_win_event(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_object != OBJID_WINDOW.0 || hwnd.is_invalid() {
        return;
    }
    let class = class_name(hwnd);
    if TASKBAR_CLASSES.contains(&class.as_str()) {
        ON_TASKBAR_SHOWN.with(|f| {
            if let Ok(mut f) = f.try_borrow_mut() {
                if let Some(f) = f.as_mut() {
                    f();
                }
            }
        });
    } else if class == TOAST_CLASS {
        ON_TOAST_SHOWN.with(|f| {
            if let Ok(mut f) = f.try_borrow_mut() {
                if let Some(f) = f.as_mut() {
                    f();
                }
            }
        });
    }
}

/// Lớp cửa sổ của toast thông báo (ShellExperienceHost); cũng là lớp của nhiều cửa sổ UWP khác, nên người gọi
/// phải giới hạn tần suất việc làm khi nhận tin.
const TOAST_CLASS: &str = "Windows.UI.Core.CoreWindow";

thread_local! {
    static ON_TOAST_SHOWN: std::cell::RefCell<Option<Box<dyn FnMut()>>> = const { std::cell::RefCell::new(None) };
}

/// Báo khi có cửa sổ toast hiện (dùng hook `watch_taskbar_shows`, nên chỉ có tác dụng khi hook đó còn sống).
pub fn watch_toast_shows(on_shown: Box<dyn FnMut()>) {
    ON_TOAST_SHOWN.with(|f| *f.borrow_mut() = Some(on_shown));
}

pub fn watch_taskbar_shows(on_shown: Box<dyn FnMut()>) -> Option<TaskbarShowWatch> {
    ON_TASKBAR_SHOWN.with(|f| *f.borrow_mut() = Some(on_shown));
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_SHOW,
            None,
            Some(on_win_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if hook.is_invalid() { None } else { Some(TaskbarShowWatch { hook }) }
}

impl Drop for TaskbarShowWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.hook);
        }
        ON_TASKBAR_SHOWN.with(|f| *f.borrow_mut() = None);
    }
}

/// Như `Win32TaskbarOps` nhưng hiện/ẩn bằng `ShowWindowAsync`: dùng khi hết phiên, để Explorer
/// bị treo không giữ chân việc tắt máy (ShowWindow tới cửa sổ luồng khác chờ luồng đó trả lời).
pub struct Win32TaskbarOpsAsync;

impl TaskbarOps for Win32TaskbarOpsAsync {
    fn taskbar_windows(&self) -> Vec<isize> {
        Win32TaskbarOps.taskbar_windows()
    }

    fn set_visible(&self, hwnd: isize, visible: bool) {
        let cmd = if visible { SW_SHOWNA } else { SW_HIDE };
        unsafe {
            let _ = ShowWindowAsync(HWND(hwnd as *mut _), cmd);
        }
    }

    fn autohide(&self) -> bool {
        Win32TaskbarOps.autohide()
    }

    fn set_autohide(&self, on: bool) {
        Win32TaskbarOps.set_autohide(on)
    }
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

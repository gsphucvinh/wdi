//! Đăng ký AppBar ở mép trên. Rect cao 0 thì không trừ work area nhưng Explorer vẫn
//! báo `ABN_FULLSCREENAPP` / `ABN_POSCHANGED`.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABN_FULLSCREENAPP,
    ABN_POSCHANGED, APPBARDATA,
};
use windypill_core::geometry::Rect;

pub struct AppBar {
    hwnd: HWND,
    registered: bool,
}

fn data(hwnd: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

fn to_rect(r: RECT) -> Rect {
    Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

impl AppBar {
    pub fn register(hwnd: HWND, callback_msg: u32) -> windows::core::Result<AppBar> {
        let mut abd = data(hwnd);
        abd.uCallbackMessage = callback_msg;
        if unsafe { SHAppBarMessage(ABM_NEW, &mut abd) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
        Ok(AppBar { hwnd, registered: true })
    }

    /// Hỏi Explorer chỗ cho dải (`ABM_QUERYPOS`), giữ chiều cao mong muốn, rồi chốt (`ABM_SETPOS`).
    pub fn set_rect(&mut self, wanted: Rect) -> windows::core::Result<Rect> {
        if !self.registered {
            return Err(windows::core::Error::empty());
        }
        let height = wanted.height();
        let mut abd = data(self.hwnd);
        abd.uEdge = ABE_TOP;
        abd.rc = RECT { left: wanted.left, top: wanted.top, right: wanted.right, bottom: wanted.bottom };
        unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut abd) };
        abd.rc.bottom = abd.rc.top + height;
        unsafe { SHAppBarMessage(ABM_SETPOS, &mut abd) };
        Ok(to_rect(abd.rc))
    }

    pub fn is_registered(&self) -> bool {
        self.registered
    }

    pub fn unregister(&mut self) {
        if self.registered {
            self.registered = false;
            let mut abd = data(self.hwnd);
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut abd) };
        }
    }
}

impl Drop for AppBar {
    fn drop(&mut self) {
        self.unregister();
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum AppBarNotify {
    PosChanged,
    FullScreen(bool),
    Other,
}

/// Giải mã callback message của AppBar (wParam = mã ABN_*).
pub fn decode_appbar_notify(wparam: usize, lparam: isize) -> AppBarNotify {
    match wparam as u32 {
        ABN_POSCHANGED => AppBarNotify::PosChanged,
        ABN_FULLSCREENAPP => AppBarNotify::FullScreen(lparam != 0),
        _ => AppBarNotify::Other,
    }
}

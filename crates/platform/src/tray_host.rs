//! Cửa sổ `Shell_TrayWnd` riêng của WindyPill: nhận `Shell_NotifyIcon` của mọi app (WM_COPYDATA).
//! Gói khay (dwData = 1) do WindyPill giữ; mọi gói WM_COPYDATA khác (AppBar, …) chuyển nguyên
//! sang `Shell_TrayWnd` thật của Explorer để Start, Win+A, AppBar… vẫn chạy như cũ.
//! Khi đóng, phát `TaskbarCreated` để app đăng ký lại icon với Explorer.

use std::cell::UnsafeCell;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
    GetWindowLongPtrW, PostMessageW, RegisterClassW, RegisterWindowMessageW, SendMessageTimeoutW,
    SendNotifyMessageW, SetWindowLongPtrW, SetWindowPos, GWLP_USERDATA, HWND_BROADCAST, HWND_TOPMOST,
    MSGFLT_ALLOW, SMTO_ABORTIFHUNG, SMTO_NORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WM_COPYDATA,
    WM_NCDESTROY, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windypill_core::tray_proto::{
    callback_params, click_sequence, parse_tray_copydata, route_copydata, CopyDataRoute, MouseButton, TrayState,
};

use crate::taskbar::{foreign_windows_of_class, window_pid};

const CLASS_NAME: PCWSTR = w!("Shell_TrayWnd");
const FORWARD_TIMEOUT_MS: u32 = 3000;

struct Inner {
    state: TrayState,
    on_change: Box<dyn FnMut(&TrayState)>,
}

pub struct TrayHost {
    hwnd: HWND,
    // Con trỏ ổn định cho WndProc (GWLP_USERDATA); chỉ truy cập trên luồng tạo cửa sổ.
    inner: Box<UnsafeCell<Inner>>,
}

/// `Shell_TrayWnd` của Explorer (không thuộc tiến trình hiện tại).
pub fn explorer_tray_hwnd() -> Option<HWND> {
    foreign_windows_of_class(&["Shell_TrayWnd"]).into_iter().next()
}

fn hwnd_from_u32(h: u32) -> HWND {
    // Handle USER 32-bit được mở rộng dấu khi đổi sang 64-bit.
    HWND(h as i32 as isize as *mut _)
}

impl TrayHost {
    pub fn start(on_change: Box<dyn FnMut(&TrayState)>) -> windows::core::Result<TrayHost> {
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(windows::core::Error::from_thread());
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                CLASS_NAME,
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            let inner = Box::new(UnsafeCell::new(Inner { state: TrayState::default(), on_change }));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, inner.get() as isize);
            ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, None)?;
            let host = TrayHost { hwnd, inner };
            host.reassert_topmost();
            Self::broadcast_taskbar_created();
            Ok(host)
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn state(&self) -> &TrayState {
        unsafe { &(*self.inner.get()).state }
    }

    /// Đưa cửa sổ lên đầu nhóm topmost để `FindWindow("Shell_TrayWnd")` của app thấy mình trước Explorer.
    pub fn reassert_topmost(&self) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    /// Yêu cầu mọi app đăng ký lại icon khay.
    pub fn broadcast_taskbar_created() {
        unsafe {
            let msg = RegisterWindowMessageW(w!("TaskbarCreated"));
            let _ = SendNotifyMessageW(HWND_BROADCAST, msg, WPARAM(0), LPARAM(0));
        }
    }

    /// Chuyển một lần bấm về app sở hữu icon (toạ độ màn hình).
    pub fn click(&self, index: usize, button: MouseButton, screen_x: i16, screen_y: i16) {
        let Some(icon) = self.state().icons.get(index) else { return };
        let d = &icon.data;
        let owner = hwnd_from_u32(d.owner_hwnd);
        unsafe {
            let pid = window_pid(owner);
            if pid != 0 {
                let _ = AllowSetForegroundWindow(pid);
            }
            for msg in click_sequence(d.version, button) {
                let (wp, lp) = callback_params(d.version, d.uid, msg, screen_x, screen_y);
                let _ = PostMessageW(Some(owner), d.callback_message, WPARAM(wp), LPARAM(lp));
            }
        }
    }
}

impl Drop for TrayHost {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
        // Gói khay không được chuyển cho Explorer trong lúc chạy: yêu cầu mọi app đăng ký lại với Explorer.
        Self::broadcast_taskbar_created();
    }
}

/// Gửi nguyên gói WM_COPYDATA sang Explorer, trả kết quả của Explorer (0 nếu không có / treo).
unsafe fn forward_to_explorer(wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(explorer) = explorer_tray_hwnd() else { return LRESULT(0) };
    let mut result = 0usize;
    let ok = SendMessageTimeoutW(
        explorer,
        WM_COPYDATA,
        wparam,
        lparam,
        SMTO_NORMAL | SMTO_ABORTIFHUNG,
        FORWARD_TIMEOUT_MS,
        Some(&mut result),
    );
    if ok.0 == 0 { LRESULT(0) } else { LRESULT(result as isize) }
}

#[cfg(debug_assertions)]
fn log_hex(bytes: &[u8]) {
    let hex: Vec<String> = bytes.iter().take(64).map(|b| format!("{b:02x}")).collect();
    eprintln!("tray copydata len={} {}", bytes.len(), hex.join(" "));
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_COPYDATA && lparam.0 != 0 {
        let cds = &*(lparam.0 as *const COPYDATASTRUCT);
        return match route_copydata(cds.dwData) {
            CopyDataRoute::ForwardOnly => forward_to_explorer(wparam, lparam),
            CopyDataRoute::ParseOnly => {
                let bytes: &[u8] = if cds.lpData.is_null() || cds.cbData == 0 {
                    &[]
                } else {
                    std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize)
                };
                #[cfg(debug_assertions)]
                log_hex(bytes);
                let inner = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Inner;
                if let (Some(inner), Some((m, d))) = (inner.as_mut(), parse_tray_copydata(cds.dwData, bytes)) {
                    if inner.state.apply(m, d) {
                        (inner.on_change)(&inner.state);
                    }
                }
                LRESULT(1)
            }
        };
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

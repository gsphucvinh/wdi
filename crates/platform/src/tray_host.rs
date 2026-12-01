//! Cửa sổ `Shell_TrayWnd` riêng của WindyPill: nhận `Shell_NotifyIcon` của mọi app (WM_COPYDATA).
//! Gói khay (dwData = 1) do WindyPill giữ; mọi gói WM_COPYDATA khác (AppBar, …) và mọi message
//! khác nhắm vào Explorer (`WM_COMMAND`, `WM_USER+…`, message đăng ký…) chuyển sang `Shell_TrayWnd`
//! thật của Explorer để Start, Win+A, AppBar, Show desktop… vẫn chạy như cũ.
//! Khi đóng, phát `TaskbarCreated` để app đăng ký lại icon với Explorer.

use std::cell::UnsafeCell;
use std::rc::Rc;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, CopyIcon, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyWindow, GetWindowLongPtrW, InSendMessage, IsWindow, PostMessageW, RegisterClassW, RegisterWindowMessageW,
    SendMessageTimeoutW, SendNotifyMessageW, SetWindowLongPtrW, SetWindowPos, GWLP_USERDATA, HICON, HWND_BROADCAST,
    HWND_TOPMOST, MSGFLT_ALLOW, SMTO_ABORTIFHUNG, SMTO_NORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WM_COPYDATA,
    WM_NCDESTROY, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windypill_core::tray_proto::{
    callback_params, click_sequence, forward_to_explorer, parse_tray_copydata, route_copydata, CopyDataRoute,
    IconCopies, MouseButton, TrayIcon, TrayIconId, TrayState,
};

use crate::taskbar::{foreign_windows_of_class, window_pid};

const CLASS_NAME: PCWSTR = w!("Shell_TrayWnd");
/// Người gửi đang chờ (và luồng này giữ hook bàn phím): không chờ Explorer treo quá nửa giây.
const FORWARD_TIMEOUT_MS: u32 = 500;

/// Một icon khay kèm bản sao HICON do khay giữ (0 nếu chép thất bại / app không gửi icon).
/// HICON thuộc `TrayHost`, sống tới gói kế tiếp đổi ảnh icon đó — dùng ngay, không giữ lại.
#[derive(Clone, Debug)]
pub struct TrayEntry {
    pub icon: TrayIcon,
    pub hicon: isize,
}

struct Inner {
    state: TrayState,
    copies: IconCopies<isize>,
    /// Ảnh chụp danh sách, thay (không sửa) mỗi khi đổi: người giữ `Rc` cũ không bị WndProc đụng tới.
    snapshot: Rc<[TrayEntry]>,
    taskbar_created: u32,
    on_change: Box<dyn FnMut()>,
}

impl Inner {
    /// Đồng bộ bản sao HICON với `state` rồi dựng ảnh chụp mới. Gọi ngay sau khi `state` đổi.
    fn commit(&mut self) {
        self.copies.sync(
            &self.state,
            |h| unsafe { CopyIcon(HICON(h as i32 as isize as *mut _)).ok().map(|c| c.0 as isize) },
            |h| unsafe {
                let _ = DestroyIcon(HICON(h as *mut _));
            },
        );
        let copies = &self.copies;
        self.snapshot =
            self.state.icons.iter().map(|i| TrayEntry { icon: i.clone(), hicon: copies.get(i.id).unwrap_or(0) }).collect();
    }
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

fn window_alive(h: u32) -> bool {
    unsafe { IsWindow(Some(hwnd_from_u32(h))).as_bool() }
}

impl TrayHost {
    pub fn start(on_change: Box<dyn FnMut()>) -> windows::core::Result<TrayHost> {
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
            let inner = Box::new(UnsafeCell::new(Inner {
                state: TrayState::default(),
                copies: IconCopies::default(),
                snapshot: Rc::from(Vec::new()),
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                on_change,
            }));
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

    /// Ảnh chụp danh sách icon hiện tại (không mượn trạng thái mà WndProc sửa).
    pub fn snapshot(&self) -> Rc<[TrayEntry]> {
        unsafe { (*self.inner.get()).snapshot.clone() }
    }

    /// Bỏ icon có cửa sổ chủ đã chết (app crash/bị kill không gửi NIM_DELETE). Trả `true` nếu có icon bị bỏ.
    /// Gọi từ vòng lặp chính (không phải trong WndProc); `IsWindow`/`DestroyIcon` không bơm message.
    pub fn prune_dead(&self) -> bool {
        let inner = unsafe { &mut *self.inner.get() };
        let changed = inner.state.retain_alive(window_alive);
        if changed {
            inner.commit();
        }
        changed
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

    /// Chuyển một lần bấm về app sở hữu icon `id` (toạ độ màn hình). Không làm gì nếu icon đã mất
    /// hoặc cửa sổ chủ đã chết (không post tới HWND chết hay bị dùng lại).
    pub fn click(&self, id: TrayIconId, button: MouseButton, screen_x: i16, screen_y: i16) {
        let snap = self.snapshot();
        let Some(entry) = snap.iter().find(|e| e.icon.id == id) else { return };
        let d = &entry.icon.data;
        if !window_alive(d.owner_hwnd) {
            return;
        }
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
            (*self.inner.get()).copies.clear(|h| {
                let _ = DestroyIcon(HICON(h as *mut _));
            });
        }
        // Gói khay không được chuyển cho Explorer trong lúc chạy: yêu cầu mọi app đăng ký lại với Explorer.
        Self::broadcast_taskbar_created();
    }
}

/// Gửi nguyên gói WM_COPYDATA sang Explorer, trả kết quả của Explorer (0 nếu không có / treo).
/// Luôn gửi đồng bộ: WM_COPYDATA không post được (kể cả khi người gửi là chính luồng này).
unsafe fn forward_copydata(wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(explorer) = explorer_tray_hwnd() else { return LRESULT(0) };
    send_to(explorer, WM_COPYDATA, wparam, lparam)
}

unsafe fn send_to(explorer: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mut result = 0usize;
    let ok = SendMessageTimeoutW(
        explorer,
        msg,
        wparam,
        lparam,
        SMTO_NORMAL | SMTO_ABORTIFHUNG,
        FORWARD_TIMEOUT_MS,
        Some(&mut result),
    );
    if ok.0 == 0 { LRESULT(0) } else { LRESULT(result as isize) }
}

/// Message khác nhắm vào Explorer: người gửi đang chờ (SendMessage từ luồng khác) thì gửi đồng bộ và
/// trả kết quả của Explorer; message được post thì post tiếp.
unsafe fn forward_message(msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(explorer) = explorer_tray_hwnd() else { return LRESULT(0) };
    if InSendMessage().as_bool() {
        send_to(explorer, msg, wparam, lparam)
    } else {
        let _ = PostMessageW(Some(explorer), msg, wparam, lparam);
        LRESULT(0)
    }
}

#[cfg(debug_assertions)]
fn log_hex(bytes: &[u8]) {
    let hex: Vec<String> = bytes.iter().take(64).map(|b| format!("{b:02x}")).collect();
    eprintln!("tray copydata len={} {}", bytes.len(), hex.join(" "));
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let inner = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Inner;
    if msg == WM_COPYDATA && lparam.0 != 0 {
        let cds = &*(lparam.0 as *const COPYDATASTRUCT);
        return match route_copydata(cds.dwData) {
            CopyDataRoute::ForwardOnly => forward_copydata(wparam, lparam),
            CopyDataRoute::ParseOnly => {
                let bytes: &[u8] = if cds.lpData.is_null() || cds.cbData == 0 {
                    &[]
                } else {
                    std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize)
                };
                #[cfg(debug_assertions)]
                log_hex(bytes);
                if let (Some(inner), Some((m, d))) = (inner.as_mut(), parse_tray_copydata(cds.dwData, bytes)) {
                    if inner.state.apply(m, d) {
                        // Chép HICON ngay, trước khi trả lời: app thường DestroyIcon ngay sau Shell_NotifyIcon.
                        inner.commit();
                        (inner.on_change)();
                    }
                }
                LRESULT(1)
            }
        };
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    } else if let Some(inner) = inner.as_ref() {
        if forward_to_explorer(msg, inner.taskbar_created) {
            return forward_message(msg, wparam, lparam);
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

//! Low-level keyboard hook cho phím tắt dạng chord (` + Space). Logic ở `windypill_core::chord`.
//!
//! Hook chạy trên luồng riêng chỉ có vòng `GetMessage`: mọi phím gõ trong phiên chờ luồng cài hook
//! bơm message, nên luồng đó không được làm gì chậm (luồng chính đọc hệ thống, gửi tới Explorer…).
//! Khi bắn, hook `PostMessageW(target, msg)`; trạng thái máy chord nằm trong thread_local của luồng hook.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;

use windows::core::{Error, Result, HRESULT};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, MSG, PM_NOREMOVE,
    WH_KEYBOARD_LL, WM_KEYUP, WM_QUIT, WM_SYSKEYUP, WM_USER,
};
use windypill_core::chord::{ChordAction, ChordMachine, Key, KeyInput};
use windypill_core::log;

struct HookState {
    machine: ChordMachine,
    enabled: Arc<AtomicBool>,
    /// HWND (dạng số để qua được ranh giới luồng) và message báo phím tắt.
    target: isize,
    msg: u32,
}

thread_local! {
    static STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
}

pub struct ChordHook {
    enabled: Arc<AtomicBool>,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl ChordHook {
    /// Mở luồng hook; mỗi lần bắn `PostMessageW(target, msg, 0, 0)`.
    /// Chờ luồng cài xong hook (vài ms, chỉ lúc khởi động) để trả lỗi nếu cài thất bại.
    pub fn install(target: HWND, msg: u32) -> Result<ChordHook> {
        let enabled = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel::<std::result::Result<u32, HRESULT>>();
        let target = target.0 as isize;
        let flag = enabled.clone();
        let thread = std::thread::Builder::new()
            .name("windypill-hotkey".into())
            .spawn(move || hook_thread(target, msg, flag, tx))
            .map_err(|e| Error::new(HRESULT(0x8000_4005u32 as i32), format!("spawn hotkey thread: {e}")))?;
        match rx.recv() {
            Ok(Ok(thread_id)) => Ok(ChordHook { enabled, thread_id, thread: Some(thread) }),
            Ok(Err(hr)) => {
                let _ = thread.join();
                Err(Error::from_hresult(hr))
            }
            Err(_) => {
                let _ = thread.join();
                Err(Error::new(HRESULT(0x8000_4005u32 as i32), "hotkey thread exited before installing the hook"))
            }
        }
    }

    pub fn thread_id(&self) -> u32 {
        self.thread_id
    }

    /// Tắt khi có app toàn màn hình.
    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::SeqCst);
    }
}

impl Drop for ChordHook {
    fn drop(&mut self) {
        let posted = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        match (posted, self.thread.take()) {
            (Ok(()), Some(t)) => {
                if t.join().is_err() {
                    log::line("hotkey_thread_panicked");
                }
            }
            // Không báo được thì không chờ (tránh treo lúc thoát); hook chết theo tiến trình.
            (Err(e), _) => log::line(&format!("hotkey_thread_stop_failed {e}")),
            (Ok(()), None) => {}
        }
    }
}

fn hook_thread(target: isize, msg: u32, enabled: Arc<AtomicBool>, tx: mpsc::Sender<std::result::Result<u32, HRESULT>>) {
    STATE.with(|s| *s.borrow_mut() = Some(HookState { machine: ChordMachine::default(), enabled, target, msg }));
    let hook = match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), None, 0) } {
        Ok(h) => h,
        Err(e) => {
            let _ = tx.send(Err(e.code()));
            return;
        }
    };
    let mut m = MSG::default();
    unsafe {
        // Tạo hàng đợi message trước khi báo thread id, để PostThreadMessageW(WM_QUIT) không thể lỡ.
        let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
    }
    let _ = tx.send(Ok(unsafe { GetCurrentThreadId() }));
    drop(tx);
    // Hook LL được gọi trong lúc GetMessage chờ; không có cửa sổ nên không cần Dispatch.
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {}
    unsafe {
        let _ = UnhookWindowsHookEx(hook);
    }
    STATE.with(|s| *s.borrow_mut() = None);
}

fn held(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000 != 0 }
}

fn replay(keys: &[Key]) {
    let inputs: Vec<INPUT> = keys
        .iter()
        .map(|k| {
            let mut flags = KEYBD_EVENT_FLAGS(0);
            if k.up {
                flags |= KEYEVENTF_KEYUP;
            }
            if k.extended {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT { wVk: VIRTUAL_KEY(k.vk as u16), wScan: k.scan as u16, dwFlags: flags, time: 0, dwExtraInfo: 0 },
                },
            }
        })
        .collect();
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && lparam.0 != 0 {
        let k = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let msg = wparam.0 as u32;
        let input = KeyInput {
            key: Key {
                vk: k.vkCode,
                scan: k.scanCode,
                extended: k.flags.0 & LLKHF_EXTENDED.0 != 0,
                up: msg == WM_KEYUP || msg == WM_SYSKEYUP,
            },
            injected: k.flags.0 & LLKHF_INJECTED.0 != 0,
            modifiers: held(VK_SHIFT) || held(VK_CONTROL) || held(VK_MENU) || held(VK_LWIN) || held(VK_RWIN),
        };
        let action = STATE.with(|s| {
            s.borrow_mut().as_mut().map(|st| {
                st.machine.set_enabled(st.enabled.load(Ordering::Relaxed));
                (st.machine.feed(input), st.target, st.msg)
            })
        });
        match action {
            Some((ChordAction::Swallow, ..)) => return LRESULT(1),
            Some((ChordAction::Fire, target, fire_msg)) => {
                // Chỉ post: không chờ luồng chính.
                let posted = PostMessageW(Some(HWND(target as *mut _)), fire_msg, WPARAM(0), LPARAM(0));
                log::line(&format!("chord_fire posted={}", posted.is_ok()));
                return LRESULT(1);
            }
            Some((ChordAction::Replay(keys), ..)) => {
                replay(&keys);
                return LRESULT(1);
            }
            Some((ChordAction::Pass, ..)) | None => {}
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

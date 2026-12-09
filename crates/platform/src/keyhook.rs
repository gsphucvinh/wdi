//! Low-level keyboard hook cho phím công cụ Win+Shift+T / C (`windypill_core::tool_keys`), phím tắt dạng chord
//! (` + Space, logic ở `windypill_core::chord`) và cho ô nhập
//! của island khi có focus (`windypill_core::text_capture`: phím vật lý dịch sang ký tự, đưa thẳng vào ô, để bộ gõ
//! tiếng Việt không biến đổi/xoá chữ trong ô mật khẩu).
//!
//! Hook chạy trên luồng riêng chỉ có vòng `GetMessage`: mọi phím gõ trong phiên chờ luồng cài hook
//! bơm message, nên luồng đó không được làm gì chậm (luồng chính đọc hệ thống, gửi tới Explorer…).
//! Khi bắn, hook `PostMessageW(target, msg)`; trạng thái máy chord nằm trong thread_local của luồng hook.
//! Hook LL gọi theo thứ tự ngược lúc cài (cài sau được gọi trước): khi ô nhập có focus, luồng hook cài lại hook để
//! đứng trước hook của bộ gõ.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;

use windows::core::{Error, Result, HRESULT};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, SendInput, ToUnicodeEx, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CAPITAL,
    VK_CONTROL, VK_LSHIFT, VK_LWIN, VK_MENU, VK_NUMLOCK, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, PeekMessageW, PostMessageW,
    PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
    LLKHF_INJECTED, MSG, PM_NOREMOVE, WH_KEYBOARD_LL, WM_CHAR, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYUP, WM_USER,
};
use windypill_core::chord::{ChordAction, ChordMachine, Key, KeyInput};
use windypill_core::log;
use windypill_core::text_capture::{Deliver, KeyEvent, TextCapture};
use windypill_core::tool_keys::{Mods, Tool, ToolKeyAction, ToolKeys};

use crate::hotkey::{OCR_HOTKEY_ID, PICK_HOTKEY_ID, RULER_HOTKEY_ID};
use crate::worker::guard_callback;

/// Mã phím không gán cho phím nào: tiêm một lần nhả để Windows không coi Win là bấm một mình (mở Start), và để
/// tiến trình này là nơi tạo sự kiện nhập mới nhất (được quyền đưa cửa sổ lên foreground).
const MASK_VK: u16 = 0xFF;

/// Message luồng: bật/tắt bắt phím cho ô nhập. `LPARAM` = HWND island (0 = tắt), `WPARAM` = bit 0 Caps Lock,
/// bit 1 Num Lock (trạng thái bật/tắt đọc ở luồng island lúc ô nhận focus).
const WM_TEXT_CAPTURE: u32 = WM_USER + 1;
/// Message luồng: cài lại hook để đứng đầu chuỗi (hook thấy một hook khác vẫn viết lại chữ trước mình).
const WM_REHOOK: u32 = WM_USER + 2;
/// `ToUnicodeEx` không đổi trạng thái bàn phím của luồng (Windows 10 1607+).
const TOUNICODE_NO_STATE_CHANGE: u32 = 0x4;

struct HookState {
    machine: ChordMachine,
    tools: ToolKeys,
    enabled: Arc<AtomicBool>,
    /// HWND (dạng số để qua được ranh giới luồng) và message báo phím tắt.
    target: isize,
    msg: u32,
    capture: TextCapture,
    /// Cửa sổ island nhận ký tự khi bắt phím (0 = không bắt).
    text_target: isize,
    /// Caps Lock / Num Lock đang bật (đọc lúc bật bắt phím, rồi tự lật theo phím vật lý).
    caps: bool,
    numlock: bool,
    /// Đang giữ Caps / Num (lặp phím không lật lại).
    caps_down: bool,
    num_down: bool,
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
    /// Mở luồng hook; chord bắn `PostMessageW(target, msg, 0, 0)`, phím công cụ bắn `WM_HOTKEY` tới `target`
    /// với `wParam` = `OCR_HOTKEY_ID` / `PICK_HOTKEY_ID` (không phụ thuộc `set_enabled`).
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

    /// Ô nhập của island nhận focus (`Some(hwnd island)`) hoặc mất focus (`None`). Gọi ở luồng island: Caps/Num Lock
    /// đọc ở đây (trạng thái của luồng đang nhận phím). Bật thì luồng hook cài lại hook để đứng đầu chuỗi.
    pub fn set_text_capture(&self, target: Option<HWND>) {
        let (hwnd, flags) = match target {
            Some(h) => {
                let toggled = |vk: VIRTUAL_KEY| unsafe { GetKeyState(vk.0 as i32) } & 1 != 0;
                (h.0 as isize, usize::from(toggled(VK_CAPITAL)) | usize::from(toggled(VK_NUMLOCK)) << 1)
            }
            None => (0, 0),
        };
        let r = unsafe { PostThreadMessageW(self.thread_id, WM_TEXT_CAPTURE, WPARAM(flags), LPARAM(hwnd)) };
        log::line(&format!("text_capture on={} posted={}", hwnd != 0, r.is_ok()));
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
    STATE.with(|s| {
        *s.borrow_mut() = Some(HookState {
            machine: ChordMachine::default(),
            tools: ToolKeys::default(),
            enabled,
            target,
            msg,
            capture: TextCapture::default(),
            text_target: 0,
            caps: false,
            numlock: false,
            caps_down: false,
            num_down: false,
        })
    });
    let mut hook = match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), None, 0) } {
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
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        match m.message {
            WM_TEXT_CAPTURE => {
                let on = m.lParam.0 != 0;
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        // Backspace tiêm còn giữ: trả cho cửa sổ cũ, không mất.
                        post_all(st.text_target, &st.capture.set_active(on));
                        st.text_target = m.lParam.0;
                        st.caps = m.wParam.0 & 1 != 0;
                        st.numlock = m.wParam.0 & 2 != 0;
                        st.caps_down = false;
                        st.num_down = false;
                    }
                });
                if on {
                    rehook(&mut hook);
                }
            }
            WM_REHOOK => {
                if STATE.with(|s| s.borrow().as_ref().is_some_and(|st| st.capture.active())) {
                    rehook(&mut hook);
                }
            }
            _ => {}
        }
    }
    unsafe {
        let _ = UnhookWindowsHookEx(hook);
    }
    STATE.with(|s| *s.borrow_mut() = None);
}

/// Cài hook mới (đứng đầu chuỗi hook LL) rồi gỡ hook cũ. Cài lỗi: giữ hook cũ.
fn rehook(hook: &mut HHOOK) {
    match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), None, 0) } {
        Ok(h) => {
            unsafe {
                let _ = UnhookWindowsHookEx(*hook);
            }
            *hook = h;
            log::line("keyhook_rehooked");
        }
        Err(e) => log::line(&format!("keyhook_rehook_failed {:#x}", e.code().0)),
    }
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
        // Panic không được vượt ranh giới FFI (huỷ tiến trình, taskbar còn hiện): bắt lại, phím đi tiếp như thường.
        if let Some(Some(r)) = guard_callback(|| unsafe { handle(wparam, lparam) }) {
            return r;
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Tiêm một lần nhả `MASK_VK` (xem hằng số).
pub(crate) fn tap_mask_key() {
    replay(&[Key { vk: u32::from(MASK_VK), scan: 0, extended: false, up: true }]);
}

/// Phím công cụ. `Some(LRESULT(1))` = nuốt.
fn tool_key(k: &KBDLLHOOKSTRUCT, up: bool, injected: bool) -> Option<LRESULT> {
    let mods = Mods {
        win: held(VK_LWIN) || held(VK_RWIN),
        shift: held(VK_SHIFT),
        ctrl: held(VK_CONTROL),
        alt: held(VK_MENU),
    };
    let (action, target) = STATE.with(|s| s.borrow_mut().as_mut().map(|st| (st.tools.feed(k.vkCode, up, injected, mods), st.target)))?;
    match action {
        ToolKeyAction::Pass => None,
        ToolKeyAction::Swallow => Some(LRESULT(1)),
        ToolKeyAction::Fire(tool) => {
            tap_mask_key();
            let (id, name) = match tool {
                Tool::Ocr => (OCR_HOTKEY_ID, "win_shift_t"),
                Tool::PickColor => (PICK_HOTKEY_ID, "win_shift_c"),
                Tool::Ruler => (RULER_HOTKEY_ID, "win_shift_m"),
            };
            let posted = unsafe { PostMessageW(Some(HWND(target as *mut _)), WM_HOTKEY, WPARAM(id as usize), LPARAM(0)) };
            log::line(&format!("tool_key_fire {name} posted={}", posted.is_ok()));
            Some(LRESULT(1))
        }
    }
}

/// `Some(r)`: hook trả `r` (nuốt phím); `None`: chuyển cho hook sau.
unsafe fn handle(wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let k = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
    let msg = wparam.0 as u32;
    let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    let injected = k.flags.0 & LLKHF_INJECTED.0 != 0;
    if let Some(r) = capture(k, up, injected) {
        return Some(r);
    }
    if let Some(r) = tool_key(k, up, injected) {
        return Some(r);
    }
    let input = KeyInput {
        key: Key { vk: k.vkCode, scan: k.scanCode, extended: k.flags.0 & LLKHF_EXTENDED.0 != 0, up },
        injected,
        modifiers: held(VK_SHIFT) || held(VK_CONTROL) || held(VK_MENU) || held(VK_LWIN) || held(VK_RWIN),
    };
    let action = STATE.with(|s| {
        s.borrow_mut().as_mut().map(|st| {
            st.machine.set_enabled(st.enabled.load(Ordering::Relaxed));
            (st.machine.feed(input), st.target, st.msg)
        })
    });
    match action {
        Some((ChordAction::Swallow, ..)) => Some(LRESULT(1)),
        Some((ChordAction::Fire, target, fire_msg)) => {
            // Chỉ post: không chờ luồng chính.
            let posted = unsafe { PostMessageW(Some(HWND(target as *mut _)), fire_msg, WPARAM(0), LPARAM(0)) };
            log::line(&format!("chord_fire posted={}", posted.is_ok()));
            Some(LRESULT(1))
        }
        Some((ChordAction::Replay(keys), ..)) => {
            replay(&keys);
            Some(LRESULT(1))
        }
        Some((ChordAction::Pass, ..)) | None => None,
    }
}

/// Lật trạng thái khoá (Caps / Num Lock) theo phím vật lý: lần nhấn đầu lật, lặp phím không lật.
fn track_lock(on: &mut bool, down: &mut bool, up: bool) {
    if up {
        *down = false;
    } else if !*down {
        *down = true;
        *on = !*on;
    }
}

/// Ký tự của phím vật lý theo layout của luồng island, Shift và Caps/Num Lock hiện tại (không đổi trạng thái
/// phím chết của luồng hook). Không ra đúng một ký tự → `None`.
fn translate(k: &KBDLLHOOKSTRUCT, target: isize, caps: bool, numlock: bool) -> Option<char> {
    let mut state = [0u8; 256];
    for vk in [VK_SHIFT, VK_LSHIFT, VK_RSHIFT] {
        if held(vk) {
            state[vk.0 as usize] = 0x80;
        }
    }
    if caps {
        state[VK_CAPITAL.0 as usize] = 0x01;
    }
    if numlock {
        state[VK_NUMLOCK.0 as usize] = 0x01;
    }
    let mut buf = [0u16; 8];
    let n = unsafe {
        let thread = GetWindowThreadProcessId(HWND(target as *mut _), None);
        let layout = GetKeyboardLayout(thread);
        ToUnicodeEx(k.vkCode, k.scanCode, &state, &mut buf, TOUNICODE_NO_STATE_CHANGE, Some(layout))
    };
    match n {
        1 | 2 => {
            let mut it = char::decode_utf16(buf[..n as usize].iter().copied());
            match (it.next(), it.next()) {
                (Some(Ok(c)), None) => Some(c),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Đưa vào cửa sổ island theo đúng thứ tự, tất cả bằng message post (một hàng): ký tự (cả cặp surrogate) thành
/// `WM_CHAR`, phím sửa thành `WM_KEYDOWN` như phím thật — island xử lý như thường.
fn post_all(target: isize, deliver: &[Deliver]) {
    if target == 0 {
        return;
    }
    let hwnd = Some(HWND(target as *mut _));
    for d in deliver {
        match *d {
            Deliver::Char(c) => {
                let mut units = [0u16; 2];
                for u in c.encode_utf16(&mut units) {
                    let _ = unsafe { PostMessageW(hwnd, WM_CHAR, WPARAM(usize::from(*u)), LPARAM(0)) };
                }
            }
            Deliver::Key(vk) => {
                let _ = unsafe { PostMessageW(hwnd, WM_KEYDOWN, WPARAM(vk as usize), LPARAM(0)) };
            }
        }
    }
}

/// Bắt phím cho ô nhập của island (chỉ khi đang bật và island là cửa sổ foreground). `Some(LRESULT(1))` = nuốt.
fn capture(k: &KBDLLHOOKSTRUCT, up: bool, injected: bool) -> Option<LRESULT> {
    let (verdict, target) = STATE.with(|s| {
        let mut b = s.borrow_mut();
        let st = b.as_mut()?;
        if !st.capture.active() {
            return None;
        }
        if !injected {
            if k.vkCode == u32::from(VK_CAPITAL.0) {
                track_lock(&mut st.caps, &mut st.caps_down, up);
            } else if k.vkCode == u32::from(VK_NUMLOCK.0) {
                track_lock(&mut st.numlock, &mut st.num_down, up);
            }
        }
        let target = st.text_target;
        // Focus vừa rời island mà lệnh tắt chưa tới: không bắt phím của cửa sổ khác.
        if unsafe { GetForegroundWindow() }.0 as isize != target {
            return None;
        }
        let ctrl_or_alt = held(VK_CONTROL) || held(VK_MENU) || held(VK_LWIN) || held(VK_RWIN);
        let ch = if injected {
            (k.vkCode == windypill_core::text_capture::VK_PACKET).then(|| char::from_u32(k.scanCode)).flatten()
        } else if up || ctrl_or_alt {
            None
        } else {
            translate(k, target, st.caps, st.numlock)
        };
        let v = st.capture.feed(KeyEvent { vk: k.vkCode, up, injected, ctrl_or_alt, ch });
        Some((v, target))
    })?;
    post_all(target, &verdict.deliver);
    if verdict.rehook {
        // Một hook khác vẫn đứng trước và viết lại chữ: đã bỏ cặp viết lại; xin luồng cài lại hook (sau khi hook trả về).
        let r = unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_REHOOK, WPARAM(0), LPARAM(0)) };
        log::line(&format!("text_capture_rewrite_dropped rehook_posted={}", r.is_ok()));
    }
    verdict.swallow.then_some(LRESULT(1))
}

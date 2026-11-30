//! Low-level keyboard hook cho phím tắt dạng chord (` + Space). Logic ở `windypill_core::chord`.
//! Hook chạy trên luồng cài nó (luồng có vòng lặp message), nên trạng thái để trong thread_local.

use std::cell::RefCell;

use windows::core::Result;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
    LLKHF_INJECTED, WH_KEYBOARD_LL, WM_KEYUP, WM_SYSKEYUP,
};
use windypill_core::chord::{ChordAction, ChordMachine, Key, KeyInput};

struct HookState {
    machine: ChordMachine,
    on_fire: Box<dyn FnMut()>,
}

thread_local! {
    static STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
}

pub struct ChordHook {
    hook: HHOOK,
}

impl ChordHook {
    pub fn install(on_fire: Box<dyn FnMut()>) -> Result<ChordHook> {
        STATE.with(|s| *s.borrow_mut() = Some(HookState { machine: ChordMachine::default(), on_fire }));
        let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), None, 0) };
        match hook {
            Ok(hook) => Ok(ChordHook { hook }),
            Err(e) => {
                STATE.with(|s| *s.borrow_mut() = None);
                Err(e)
            }
        }
    }

    /// Tắt khi có app toàn màn hình.
    pub fn set_enabled(&self, on: bool) {
        STATE.with(|s| {
            if let Some(st) = s.borrow_mut().as_mut() {
                st.machine.set_enabled(on);
            }
        });
    }
}

impl Drop for ChordHook {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.hook);
        }
        STATE.with(|s| *s.borrow_mut() = None);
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
        // Lấy hành động trong borrow, chạy callback/SendInput ngoài borrow.
        let action = STATE.with(|s| s.borrow_mut().as_mut().map(|st| st.machine.feed(input)));
        match action {
            Some(ChordAction::Swallow) => return LRESULT(1),
            Some(ChordAction::Fire) => {
                let cb = STATE.with(|s| s.borrow_mut().as_mut().map(|st| std::mem::replace(&mut st.on_fire, Box::new(|| {}))));
                if let Some(mut cb) = cb {
                    cb();
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            st.on_fire = cb;
                        }
                    });
                }
                return LRESULT(1);
            }
            Some(ChordAction::Replay(keys)) => {
                replay(&keys);
                return LRESULT(1);
            }
            Some(ChordAction::Pass) | None => {}
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

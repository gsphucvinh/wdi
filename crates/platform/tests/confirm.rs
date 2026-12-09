use std::time::Duration;

use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE, WM_KEYDOWN};
use windypill_platform::confirm;

/// Chờ hộp thoại hiện rồi gửi lần lượt các message.
fn answer(messages: &'static [(u32, usize)]) -> bool {
    let driver = std::thread::spawn(move || {
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(25));
            let Ok(hwnd) = (unsafe { FindWindowW(w!("WindyPillConfirm"), None) }) else { continue };
            std::thread::sleep(Duration::from_millis(100));
            for &(msg, w) in messages {
                let _ = unsafe { PostMessageW(Some(hwnd), msg, WPARAM(w), LPARAM(0)) };
            }
            return;
        }
    });
    let yes = confirm::ask("Thoát WindyPill?", "Taskbar Windows sẽ hiện lại.", "Thoát");
    driver.join().unwrap();
    yes
}

#[test]
#[ignore = "tạo cửa sổ thật"]
fn defaults_to_cancel_and_only_explicit_choice_confirms() {
    assert!(!answer(&[(WM_KEYDOWN, VK_ESCAPE.0 as usize)]), "Esc = Huỷ");
    assert!(!answer(&[(WM_CLOSE, 0)]), "đóng cửa sổ = Huỷ");
    assert!(!answer(&[(WM_KEYDOWN, VK_RETURN.0 as usize)]), "Enter mặc định = Huỷ");
    assert!(answer(&[(WM_KEYDOWN, VK_TAB.0 as usize), (WM_KEYDOWN, VK_RETURN.0 as usize)]), "Tab sang Thoát rồi Enter");
}

//! Khôi phục taskbar khi WindyPill panic hoặc gặp ngoại lệ SEH không bắt.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
use windypill_core::taskbar_guard::restore_with;

use crate::taskbar::Win32TaskbarOps;

static ORIGINAL_AUTOHIDE: AtomicBool = AtomicBool::new(false);
static RESTORED: AtomicBool = AtomicBool::new(false);

const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

fn restore_once() {
    if !RESTORED.swap(true, Ordering::SeqCst) {
        restore_with(&Win32TaskbarOps, ORIGINAL_AUTOHIDE.load(Ordering::SeqCst));
    }
}

unsafe extern "system" fn on_unhandled(_info: *const EXCEPTION_POINTERS) -> i32 {
    restore_once();
    EXCEPTION_CONTINUE_SEARCH
}

pub fn install_crash_restore(original_autohide: bool) {
    ORIGINAL_AUTOHIDE.store(original_autohide, Ordering::SeqCst);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_once();
        previous(info);
    }));
    unsafe {
        SetUnhandledExceptionFilter(Some(on_unhandled));
    }
}

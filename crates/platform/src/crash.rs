//! Khôi phục taskbar khi WindyPill panic, gặp ngoại lệ SEH không bắt, hoặc phiên Windows kết thúc
//! (WM_QUERYENDSESSION / WM_ENDSESSION). Dùng chung cờ "đã khôi phục" với `TaskbarGuard`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, SetWindowPos, HWND_BOTTOM, SWP_ASYNCWINDOWPOS, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE,
};
use windypill_core::taskbar_guard::{restore_and_clear, TaskbarOps};

use crate::state_store::RegistryStateStore;
use crate::taskbar::{own_windows_of_class, Win32TaskbarOps, Win32TaskbarOpsAsync};
use crate::tray_host::TrayHost;

/// (auto-hide gốc, cờ đã khôi phục của guard).
static STATE: OnceLock<(bool, Arc<AtomicBool>)> = OnceLock::new();

const EXCEPTION_CONTINUE_SEARCH: i32 = 0;

/// Bỏ `Shell_TrayWnd` của chính mình để `FindWindow` trả về khay của Explorer
/// trước khi phát `TaskbarCreated` (app sẽ đăng ký lại icon với Explorer).
fn retire_own_tray_windows() {
    for hwnd in own_windows_of_class(&["Shell_TrayWnd"]) {
        unsafe {
            if DestroyWindow(hwnd).is_err() {
                // Cửa sổ của luồng khác (không huỷ được): ẩn và đẩy xuống đáy, bất đồng bộ để không treo.
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_HIDEWINDOW | SWP_ASYNCWINDOWPOS,
                );
            }
        }
    }
}

/// Khôi phục ngay, đồng bộ: hiện taskbar, trả auto-hide gốc, xoá Dirty, bỏ khay của mình,
/// phát `TaskbarCreated`. Chạy tối đa một lần (chung cờ với Drop của guard); trước
/// `install_crash_restore` thì không làm gì.
pub fn restore_taskbar_now() {
    restore_with_ops(&Win32TaskbarOps);
}

/// Như `restore_taskbar_now`, cho WM_QUERYENDSESSION/WM_ENDSESSION: hiện taskbar bằng
/// `ShowWindowAsync` để Explorer treo không làm treo việc tắt máy.
pub fn restore_taskbar_for_session_end() {
    restore_with_ops(&Win32TaskbarOpsAsync);
}

fn restore_with_ops<O: TaskbarOps>(ops: &O) {
    let Some((original, restored)) = STATE.get() else { return };
    if restored.swap(true, Ordering::SeqCst) {
        return;
    }
    retire_own_tray_windows();
    restore_and_clear(ops, &RegistryStateStore, *original);
    TrayHost::broadcast_taskbar_created();
}

unsafe extern "system" fn on_unhandled(_info: *const EXCEPTION_POINTERS) -> i32 {
    restore_taskbar_now();
    EXCEPTION_CONTINUE_SEARCH
}

pub fn install_crash_restore(original_autohide: bool, restored: Arc<AtomicBool>) {
    let _ = STATE.set((original_autohide, restored));
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // App GUI không có stderr: ghi panic (vị trí + thông điệp) vào spike.log để còn dấu vết.
        windypill_core::log::line(&format!("panic {info}"));
        // Việc ở luồng phụ / callback hệ thống panic: `run_in_background` / `guard_callback` bắt lại, app vẫn chạy —
        // không trả taskbar.
        if !crate::worker::is_worker_thread() && !crate::worker::in_system_callback() {
            restore_taskbar_now();
        }
        previous(info);
    }));
    unsafe {
        SetUnhandledExceptionFilter(Some(on_unhandled));
    }
}

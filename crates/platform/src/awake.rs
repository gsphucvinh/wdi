//! Giữ máy thức (thay Awake của PowerToys): `SetThreadExecutionState` giữ hệ thống và màn hình không ngủ.
//! Cờ gắn với luồng gọi nên chỉ gọi từ luồng giao diện; luồng chết thì Windows tự bỏ cờ (thoát/crash an toàn).

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};

static ON: AtomicBool = AtomicBool::new(false);

/// Đang giữ thức không.
pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Bật/tắt; `false` khi Windows từ chối.
pub fn set(on: bool) -> bool {
    let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS };
    let ok = unsafe { SetThreadExecutionState(flags) }.0 != 0;
    if ok {
        ON.store(on, Ordering::Relaxed);
    }
    ok
}
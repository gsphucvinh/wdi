//! Ẩn taskbar khi WindyPill chạy và luôn trả lại như cũ khi thoát, kể cả lúc panic.

pub trait TaskbarOps {
    fn taskbar_windows(&self) -> Vec<isize>;
    fn set_visible(&self, hwnd: isize, visible: bool);
    fn autohide(&self) -> bool;
    fn set_autohide(&self, on: bool);
}

pub struct TaskbarGuard<O: TaskbarOps> {
    ops: O,
    original_autohide: bool,
    restored: bool,
}

impl<O: TaskbarOps> TaskbarGuard<O> {
    /// Ghi nhớ auto-hide ban đầu, bật auto-hide (để Windows không giữ chỗ ở đáy) và ẩn mọi taskbar.
    pub fn hide(ops: O) -> Self {
        let original_autohide = ops.autohide();
        ops.set_autohide(true);
        let guard = Self { ops, original_autohide, restored: false };
        guard.rehide();
        guard
    }

    /// Ẩn lại (Explorer khởi động lại tạo taskbar mới).
    pub fn rehide(&self) {
        if self.restored {
            return;
        }
        for h in self.ops.taskbar_windows() {
            self.ops.set_visible(h, false);
        }
    }

    pub fn restore(&mut self) {
        if self.restored {
            return;
        }
        self.restored = true;
        restore_with(&self.ops, self.original_autohide);
    }

    pub fn original_autohide(&self) -> bool {
        self.original_autohide
    }
}

impl<O: TaskbarOps> Drop for TaskbarGuard<O> {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Hiện lại mọi taskbar và trả auto-hide ban đầu. Dùng chung cho Drop và crash hook.
pub fn restore_with<O: TaskbarOps>(ops: &O, original_autohide: bool) {
    ops.set_autohide(original_autohide);
    for h in ops.taskbar_windows() {
        ops.set_visible(h, true);
    }
}

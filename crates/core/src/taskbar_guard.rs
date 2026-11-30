//! Ẩn taskbar khi WindyPill chạy và luôn trả lại như cũ khi thoát, kể cả lúc panic,
//! bị kill hay tắt máy: auto-hide gốc được lưu bền (Dirty) trước khi WindyPill bật auto-hide.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub trait TaskbarOps {
    fn taskbar_windows(&self) -> Vec<isize>;
    fn set_visible(&self, hwnd: isize, visible: bool);
    fn autohide(&self) -> bool;
    fn set_autohide(&self, on: bool);
}

/// Nơi lưu bền auto-hide gốc (registry ở platform). "Dirty" = WindyPill đã đổi auto-hide và chưa trả lại.
pub trait StateStore {
    /// Auto-hide gốc nếu Dirty còn đặt (lần chạy trước chưa khôi phục), ngược lại None.
    fn load_dirty(&self) -> Option<bool>;
    /// Ghi auto-hide gốc và đặt Dirty.
    fn save_dirty(&self, original_autohide: bool);
    /// Xoá Dirty.
    fn clear_dirty(&self);
}

pub struct TaskbarGuard<O: TaskbarOps, S: StateStore> {
    ops: O,
    store: S,
    original_autohide: bool,
    /// Chung cho Drop, crash hook và WM_ENDSESSION: khôi phục chạy tối đa một lần.
    restored: Arc<AtomicBool>,
}

impl<O: TaskbarOps, S: StateStore> TaskbarGuard<O, S> {
    /// Lấy auto-hide gốc (giá trị đã lưu nếu lần trước còn Dirty, không thì trạng thái hiện tại),
    /// lưu bền nó, rồi mới bật auto-hide (để Windows không giữ chỗ ở đáy) và ẩn mọi taskbar.
    pub fn hide(ops: O, store: S) -> Self {
        let original_autohide = store.load_dirty().unwrap_or_else(|| ops.autohide());
        store.save_dirty(original_autohide);
        ops.set_autohide(true);
        let guard = Self { ops, store, original_autohide, restored: Arc::new(AtomicBool::new(false)) };
        guard.rehide();
        guard
    }

    /// Ẩn lại (Explorer khởi động lại tạo taskbar mới).
    pub fn rehide(&self) {
        if self.restored.load(Ordering::SeqCst) {
            return;
        }
        for h in self.ops.taskbar_windows() {
            self.ops.set_visible(h, false);
        }
    }

    pub fn restore(&mut self) {
        restore_once(&self.restored, &self.ops, &self.store, self.original_autohide);
    }

    pub fn original_autohide(&self) -> bool {
        self.original_autohide
    }

    /// Cờ "đã khôi phục" dùng chung với đường crash / kết thúc phiên.
    pub fn restored_flag(&self) -> Arc<AtomicBool> {
        self.restored.clone()
    }
}

impl<O: TaskbarOps, S: StateStore> Drop for TaskbarGuard<O, S> {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Hiện lại mọi taskbar và trả auto-hide ban đầu (không đụng tới kho lưu).
pub fn restore_with<O: TaskbarOps>(ops: &O, original_autohide: bool) {
    ops.set_autohide(original_autohide);
    for h in ops.taskbar_windows() {
        ops.set_visible(h, true);
    }
}

/// Khôi phục rồi xoá Dirty — chỉ khi Explorer thật sự nhận auto-hide gốc; nếu không
/// (Explorer đã thoát lúc tắt máy…) giữ Dirty để lần chạy sau hoặc `--restore` làm lại.
pub fn restore_and_clear<O: TaskbarOps, S: StateStore>(ops: &O, store: &S, original_autohide: bool) {
    restore_with(ops, original_autohide);
    if ops.autohide() == original_autohide {
        store.clear_dirty();
    }
}

/// `restore_and_clear` tối đa một lần cho mỗi `flag`.
pub fn restore_once<O: TaskbarOps, S: StateStore>(flag: &AtomicBool, ops: &O, store: &S, original_autohide: bool) {
    if !flag.swap(true, Ordering::SeqCst) {
        restore_and_clear(ops, store, original_autohide);
    }
}

/// Cho `--restore`: hiện mọi taskbar; nếu Dirty thì trả auto-hide đã lưu và xoá Dirty.
/// Trả về auto-hide gốc đã trả lại (None khi không Dirty: auto-hide giữ nguyên).
pub fn restore_persisted<O: TaskbarOps, S: StateStore>(ops: &O, store: &S) -> Option<bool> {
    match store.load_dirty() {
        Some(original) => {
            restore_and_clear(ops, store, original);
            Some(original)
        }
        None => {
            for h in ops.taskbar_windows() {
                ops.set_visible(h, true);
            }
            None
        }
    }
}

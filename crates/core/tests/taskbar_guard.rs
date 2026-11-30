use std::cell::RefCell;
use std::sync::atomic::Ordering;
use windypill_core::taskbar_guard::*;
#[derive(Default)]
struct Fake {
    wins: RefCell<Vec<(isize, bool)>>,
    auto: RefCell<bool>,
    auto_calls: RefCell<u32>,
    /// Explorer không nhận ABM_SETSTATE (vd. đã thoát lúc tắt máy).
    auto_stuck: RefCell<bool>,
    /// Giá trị gốc đã lưu khi Dirty; None = sạch.
    stored: RefCell<Option<bool>>,
    /// Ghi registry thất bại.
    save_fails: RefCell<bool>,
    clear_fails: RefCell<bool>,
    log: RefCell<Vec<String>>,
}
impl TaskbarOps for &Fake {
    fn taskbar_windows(&self) -> Vec<isize> { self.wins.borrow().iter().map(|w| w.0).collect() }
    fn set_visible(&self, h: isize, v: bool) { for w in self.wins.borrow_mut().iter_mut() { if w.0 == h { w.1 = v } } }
    fn autohide(&self) -> bool { *self.auto.borrow() }
    fn set_autohide(&self, on: bool) {
        if !*self.auto_stuck.borrow() { *self.auto.borrow_mut() = on; }
        *self.auto_calls.borrow_mut() += 1;
        self.log.borrow_mut().push(format!("set_autohide {on}"));
    }
}
impl StateStore for &Fake {
    fn load_dirty(&self) -> Option<bool> { *self.stored.borrow() }
    fn save_dirty(&self, original: bool) -> Result<(), String> {
        if *self.save_fails.borrow() { return Err("access denied".into()); }
        *self.stored.borrow_mut() = Some(original); self.log.borrow_mut().push(format!("save {original}")); Ok(())
    }
    fn clear_dirty(&self) -> Result<(), String> {
        if *self.clear_fails.borrow() { return Err("access denied".into()); }
        *self.stored.borrow_mut() = None; self.log.borrow_mut().push("clear".into()); Ok(())
    }
}
fn fake() -> Fake { let f = Fake::default(); *f.wins.borrow_mut() = vec![(1, true), (2, true)]; f }

#[test] fn hide_hides_all_and_sets_autohide() {
    let f = fake(); let _g = TaskbarGuard::hide(&f, &f);
    assert!(f.wins.borrow().iter().all(|w| !w.1)); assert!(*f.auto.borrow());
}
#[test] fn restore_returns_original() {
    let f = fake(); let mut g = TaskbarGuard::hide(&f, &f); g.restore();
    assert!(f.wins.borrow().iter().all(|w| w.1)); assert!(!*f.auto.borrow());
}
#[test] fn original_autohide_true_is_kept() {
    let f = fake(); *f.auto.borrow_mut() = true; let mut g = TaskbarGuard::hide(&f, &f); g.restore(); assert!(*f.auto.borrow());
}
#[test] fn restore_is_idempotent() {
    let f = fake(); let mut g = TaskbarGuard::hide(&f, &f); g.restore(); g.restore(); drop(g);
    assert_eq!(*f.auto_calls.borrow(), 2);
}
#[test] fn drop_restores() { let f = fake(); { let _g = TaskbarGuard::hide(&f, &f); } assert!(f.wins.borrow().iter().all(|w| w.1)); }
#[test] fn rehide_after_explorer_restart() {
    let f = fake(); let g = TaskbarGuard::hide(&f, &f);
    *f.wins.borrow_mut() = vec![(3, true)]; g.rehide();
    assert!(!f.wins.borrow()[0].1);
}
#[test] fn panic_path_restores() {
    let f = fake(); *f.auto.borrow_mut() = false; let _g = TaskbarGuard::hide(&f, &f);
    restore_with(&&f, false);
    assert!(f.wins.borrow().iter().all(|w| w.1)); assert!(!*f.auto.borrow());
}

// --- Lưu trạng thái gốc (C1) ---

#[test] fn clean_start_persists_current_autohide_before_enabling() {
    let f = fake();
    let g = TaskbarGuard::hide(&f, &f);
    assert!(!g.original_autohide());
    assert_eq!(*f.stored.borrow(), Some(false));
    assert_eq!(f.log.borrow()[..2], ["save false".to_string(), "set_autohide true".to_string()]);
}
#[test] fn dirty_start_uses_stored_original_not_current() {
    // Lần trước bị kill: auto-hide vẫn bật, Dirty còn giữ giá trị gốc = tắt.
    let f = fake(); *f.auto.borrow_mut() = true; *f.stored.borrow_mut() = Some(false);
    let mut g = TaskbarGuard::hide(&f, &f);
    assert!(!g.original_autohide());
    assert_eq!(*f.stored.borrow(), Some(false));
    g.restore();
    assert!(!*f.auto.borrow());
}
#[test] fn restore_clears_dirty() {
    let f = fake(); let mut g = TaskbarGuard::hide(&f, &f); g.restore();
    assert_eq!(*f.stored.borrow(), None);
}
#[test] fn restore_keeps_dirty_when_autohide_was_not_applied() {
    let f = fake(); let mut g = TaskbarGuard::hide(&f, &f);
    *f.auto_stuck.borrow_mut() = true; *f.auto.borrow_mut() = true;
    g.restore();
    assert_eq!(*f.stored.borrow(), Some(false));
}
#[test] fn shared_flag_makes_restore_run_once_across_paths() {
    // Đường crash/WM_ENDSESSION đã khôi phục: Drop không khôi phục lần nữa.
    let f = fake(); let g = TaskbarGuard::hide(&f, &f);
    let flag = g.restored_flag();
    assert!(!flag.load(Ordering::SeqCst));
    restore_once(&flag, &&f, &&f, g.original_autohide());
    restore_once(&flag, &&f, &&f, g.original_autohide());
    drop(g);
    assert!(flag.load(Ordering::SeqCst));
    assert_eq!(*f.auto_calls.borrow(), 2); // bật lúc hide + đúng một lần trả lại
    assert_eq!(*f.stored.borrow(), None);
}
#[test] fn restore_persisted_when_dirty() {
    let f = fake(); *f.auto.borrow_mut() = true; *f.stored.borrow_mut() = Some(false);
    for w in f.wins.borrow_mut().iter_mut() { w.1 = false; }
    assert_eq!(restore_persisted(&&f, &&f), Some(false));
    assert!(!*f.auto.borrow());
    assert!(f.wins.borrow().iter().all(|w| w.1));
    assert_eq!(*f.stored.borrow(), None);
}
// --- Ghi kho lưu thất bại (Fix-C) ---

#[test] fn persist_failure_keeps_taskbar_visible_and_autohide_untouched() {
    let f = fake(); *f.save_fails.borrow_mut() = true;
    let g = TaskbarGuard::hide(&f, &f);
    assert_eq!(*f.auto_calls.borrow(), 0, "không được bật auto-hide khi chưa lưu được giá trị gốc");
    assert!(!*f.auto.borrow());
    assert!(f.wins.borrow().iter().all(|w| w.1), "taskbar phải còn hiện");
    assert!(!g.is_hiding());
    assert_eq!(g.persist_error(), Some("access denied"));
}
#[test] fn persist_failure_makes_rehide_a_no_op() {
    let f = fake(); *f.save_fails.borrow_mut() = true;
    let g = TaskbarGuard::hide(&f, &f);
    *f.wins.borrow_mut() = vec![(3, true)];
    g.rehide();
    assert!(f.wins.borrow()[0].1);
}
#[test] fn persist_failure_drop_leaves_autohide_as_it_was() {
    let f = fake(); *f.auto.borrow_mut() = true; *f.save_fails.borrow_mut() = true;
    { let _g = TaskbarGuard::hide(&f, &f); }
    assert!(*f.auto.borrow());
    assert!(f.wins.borrow().iter().all(|w| w.1));
}
#[test] fn persist_success_reports_hiding() {
    let f = fake(); let g = TaskbarGuard::hide(&f, &f);
    assert!(g.is_hiding());
    assert_eq!(g.persist_error(), None);
}
#[test] fn clear_failure_still_restores_taskbar() {
    let f = fake(); let mut g = TaskbarGuard::hide(&f, &f);
    *f.clear_fails.borrow_mut() = true;
    g.restore();
    assert!(f.wins.borrow().iter().all(|w| w.1)); assert!(!*f.auto.borrow());
    assert_eq!(*f.stored.borrow(), Some(false), "Dirty còn lại: lần sau/--restore làm lại");
}
#[test] fn restore_persisted_when_clean_only_shows_taskbars() {
    let f = fake(); *f.auto.borrow_mut() = true;
    for w in f.wins.borrow_mut().iter_mut() { w.1 = false; }
    assert_eq!(restore_persisted(&&f, &&f), None);
    assert!(*f.auto.borrow());
    assert_eq!(*f.auto_calls.borrow(), 0);
    assert!(f.wins.borrow().iter().all(|w| w.1));
}

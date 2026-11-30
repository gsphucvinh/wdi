use std::cell::RefCell;
use windypill_core::taskbar_guard::*;
#[derive(Default)] struct Fake { wins: RefCell<Vec<(isize, bool)>>, auto: RefCell<bool>, auto_calls: RefCell<u32> }
impl TaskbarOps for &Fake {
    fn taskbar_windows(&self) -> Vec<isize> { self.wins.borrow().iter().map(|w| w.0).collect() }
    fn set_visible(&self, h: isize, v: bool) { for w in self.wins.borrow_mut().iter_mut() { if w.0 == h { w.1 = v } } }
    fn autohide(&self) -> bool { *self.auto.borrow() }
    fn set_autohide(&self, on: bool) { *self.auto.borrow_mut() = on; *self.auto_calls.borrow_mut() += 1; }
}
fn fake() -> Fake { let f = Fake::default(); *f.wins.borrow_mut() = vec![(1, true), (2, true)]; f }

#[test] fn hide_hides_all_and_sets_autohide() {
    let f = fake(); let _g = TaskbarGuard::hide(&f);
    assert!(f.wins.borrow().iter().all(|w| !w.1)); assert!(*f.auto.borrow());
}
#[test] fn restore_returns_original() {
    let f = fake(); let mut g = TaskbarGuard::hide(&f); g.restore();
    assert!(f.wins.borrow().iter().all(|w| w.1)); assert!(!*f.auto.borrow());
}
#[test] fn original_autohide_true_is_kept() {
    let f = fake(); *f.auto.borrow_mut() = true; let mut g = TaskbarGuard::hide(&f); g.restore(); assert!(*f.auto.borrow());
}
#[test] fn restore_is_idempotent() {
    let f = fake(); let mut g = TaskbarGuard::hide(&f); g.restore(); g.restore(); drop(g);
    assert_eq!(*f.auto_calls.borrow(), 2);
}
#[test] fn drop_restores() { let f = fake(); { let _g = TaskbarGuard::hide(&f); } assert!(f.wins.borrow().iter().all(|w| w.1)); }
#[test] fn rehide_after_explorer_restart() {
    let f = fake(); let g = TaskbarGuard::hide(&f);
    *f.wins.borrow_mut() = vec![(3, true)]; g.rehide();
    assert!(!f.wins.borrow()[0].1);
}
#[test] fn panic_path_restores() {
    let f = fake(); *f.auto.borrow_mut() = false; let _g = TaskbarGuard::hide(&f);
    restore_with(&&f, false);
    assert!(f.wins.borrow().iter().all(|w| w.1)); assert!(!*f.auto.borrow());
}

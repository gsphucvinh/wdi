use windypill_core::leave_guard::LeaveGuard;

/// Chuột đang trong dashboard (đã mở bằng bấm vào pill).
fn hovering() -> LeaveGuard {
    let mut g = LeaveGuard::default();
    g.opened(true);
    g
}

#[test]
fn leaving_a_hovered_panel_closes_it() {
    let g = hovering();
    assert!(g.may_close(false));
    assert!(g.may_close(true));
    assert!(!g.stranded());
}

#[test]
fn keyboard_opened_panel_waits_for_the_pointer() {
    let mut g = LeaveGuard::default();
    g.opened(false);
    assert!(!g.may_close(true), "focus holds it until the pointer has been inside");
    assert!(g.may_close(false), "no focus: nothing else can close it");
    g.pointer_inside();
    assert!(g.may_close(true));
}

#[test]
fn resize_that_strands_the_pointer_never_auto_closes() {
    let mut g = hovering();
    g.resized(true, false);
    assert!(g.stranded());
    assert!(!g.may_close(true));
    assert!(!g.may_close(false));
}

#[test]
fn coming_back_then_leaving_closes_again() {
    let mut g = hovering();
    g.resized(true, false);
    g.pointer_inside();
    assert!(!g.stranded());
    assert!(g.may_close(true));
    assert!(g.may_close(false));
}

#[test]
fn a_second_resize_keeps_the_pointer_stranded() {
    let mut g = hovering();
    g.resized(true, false);
    // Tải xong dữ liệu, bảng đổi cao lần nữa; chuột vẫn ở ngoài.
    g.resized(false, false);
    assert!(g.stranded());
}

#[test]
fn growing_back_under_the_pointer_alone_does_not_count_as_returning() {
    let mut g = hovering();
    g.resized(true, false);
    g.resized(false, true);
    assert!(g.stranded(), "only a real pointer move releases the panel");
}

#[test]
fn resize_after_the_user_already_left_does_not_cancel_leaving() {
    let mut g = hovering();
    g.resized(false, false);
    assert!(!g.stranded());
    assert!(g.may_close(false));
}

#[test]
fn resize_with_the_pointer_still_inside_changes_nothing() {
    let mut g = hovering();
    g.resized(true, true);
    assert!(!g.stranded());
    assert!(g.may_close(true));
}

#[test]
fn reopening_clears_the_stranded_state() {
    let mut g = hovering();
    g.resized(true, false);
    g.opened(true);
    assert!(!g.stranded());
    assert!(g.may_close(false));
}

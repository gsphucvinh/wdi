use windypill_core::panel::notice::{earliest, Deadline, Notice, COUNTDOWN_SECS, STEP_MS};

#[test]
fn deadline_arms_once() {
    let mut d = Deadline::after(20_000);
    assert_eq!(d.at(), None);
    assert!(!d.passed(u64::MAX), "unarmed never passes");
    d.arm(100);
    d.arm(5_000);
    assert_eq!(d.at(), Some(20_100), "re-arming never extends");
    assert!(!d.passed(20_099));
    assert!(d.passed(20_100));
    let mut big = Deadline::after(10);
    big.arm(u64::MAX - 1);
    assert_eq!(big.at(), Some(u64::MAX));
}

#[test]
fn notice_counts_down_then_ends() {
    let mut n = Notice::new(7u32, "Không kết nối được");
    assert_eq!(COUNTDOWN_SECS, 3);
    assert_eq!(n.label(), "Không kết nối được · 3");
    assert_eq!(n.deadline(), None);
    n.arm(1_000);
    assert_eq!(n.deadline(), Some(1_000 + STEP_MS));
    assert!(n.tick(1_500));
    assert_eq!(n.label(), "Không kết nối được · 3");
    assert!(n.tick(2_000));
    assert_eq!(n.label(), "Không kết nối được · 2");
    assert_eq!(n.deadline(), Some(3_000));
    assert!(n.tick(3_000));
    assert_eq!(n.label(), "Không kết nối được · 1");
    assert!(!n.tick(4_000), "gone after 3 s");
    assert_eq!(*n.key(), 7);
    assert_eq!(n.text(), "Không kết nối được");
}

#[test]
fn late_timer_catches_up() {
    let mut n = Notice::new((), "x");
    n.arm(0);
    assert!(n.tick(2_100));
    assert_eq!(n.label(), "x · 1");
    let mut m = Notice::new((), "x");
    m.arm(0);
    assert!(!m.tick(60_000));
}

#[test]
fn earliest_of_two() {
    assert_eq!(earliest(None, None), None);
    assert_eq!(earliest(Some(3), None), Some(3));
    assert_eq!(earliest(None, Some(4)), Some(4));
    assert_eq!(earliest(Some(9), Some(4)), Some(4));
}

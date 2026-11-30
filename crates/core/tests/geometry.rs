use windypill_core::geometry::*;
const FHD: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
const QHD: Rect = Rect { left: 0, top: 0, right: 2560, bottom: 1440 };

#[test] fn appbar_100() { assert_eq!(appbar_rect(FHD, 1.0), Rect { left: 0, top: 0, right: 1920, bottom: 32 }); }
#[test] fn appbar_125() { assert_eq!(appbar_rect(FHD, 1.25).bottom, 40); }
#[test] fn appbar_150() { assert_eq!(appbar_rect(QHD, 1.5).bottom, 48); }
#[test] fn appbar_left_monitor() {
    let m = Rect { left: -1920, top: 0, right: 0, bottom: 1080 };
    assert_eq!(appbar_rect(m, 1.0), Rect { left: -1920, top: 0, right: 0, bottom: 32 });
}
#[test] fn window_rect_100() { assert_eq!(island_window_rect(FHD, 1.0), Rect { left: 764, top: 0, right: 1156, bottom: 100 }); }
#[test] fn window_rect_150() { assert_eq!(island_window_rect(QHD, 1.5), Rect { left: 986, top: 0, right: 1574, bottom: 150 }); }
#[test] fn clip_idle() { assert_eq!(pill_clip_at(0.0, 1.0), (Rect { left: 136, top: 0, right: 256, bottom: 32 }, 16.0)); }
#[test] fn clip_expanded() { assert_eq!(pill_clip_at(1.0, 1.0), (Rect { left: 16, top: 0, right: 376, bottom: 84 }, 28.0)); }
#[test] fn clip_overshoot_visible() { let (r, _) = pill_clip_at(1.05, 1.0); assert_eq!((r.left, r.right, r.bottom), (10, 382, 87)); }
#[test] fn clip_overshoot_clamped() { let (r, _) = pill_clip_at(1.3, 1.0); assert_eq!((r.left, r.right), (0, 392)); }
#[test] fn hit_idle_outside_pill_is_transparent() { assert_eq!(hit_test(20, 60, PillState::Idle, 1.0, 0), Hit::Transparent); }
#[test] fn hit_idle_on_pill() { assert_eq!(hit_test(196, 16, PillState::Idle, 1.0, 0), Hit::Pill); }
#[test] fn hit_expanded_tray_icon() {
    let s = tray_icon_slot(2, 1.0);
    assert_eq!(hit_test(s.left + 2, s.top + 2, PillState::Expanded, 1.0, 3), Hit::TrayIcon(2));
}
#[test] fn hit_expanded_missing_icon_is_pill() {
    let s = tray_icon_slot(5, 1.0);
    assert_eq!(hit_test(s.left + 2, s.top + 2, PillState::Expanded, 1.0, 3), Hit::Pill);
}

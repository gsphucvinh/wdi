use windypill_core::geometry::*;
const FHD: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

#[test] fn appbar_100() { assert_eq!(appbar_rect(FHD, 1.0), Rect { left: 0, top: 0, right: 1920, bottom: 32 }); }
#[test] fn appbar_125() { assert_eq!(appbar_rect(FHD, 1.25).bottom, 40); }
#[test] fn appbar_left_monitor() {
    let m = Rect { left: -1920, top: 0, right: 0, bottom: 1080 };
    assert_eq!(appbar_rect(m, 1.0), Rect { left: -1920, top: 0, right: 0, bottom: 32 });
}

#[test] fn window_holds_overshoot_and_shadow() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (w, h) = window_size(scale);
        let (p, _) = pill_at(OVERSHOOT_MAX, scale);
        let m = SHADOW_MARGIN_DIP * scale;
        assert!(p.left >= m - 1.0 && p.right <= w as f32 - m + 1.0, "scale {scale}");
        assert!(p.bottom + m <= h as f32 + 1.0, "scale {scale}");
    }
}
#[test] fn window_centered_on_monitor() {
    let r = island_window_rect(FHD, 1.0);
    assert_eq!(r.left + r.width() / 2, 960);
    assert_eq!(r.top, 0);
}

#[test] fn pill_at_rest_is_pixel_aligned() {
    for scale in [1.0, 1.25, 1.5, 1.75] {
        for p in [0.0, 1.0] {
            let (r, _) = pill_at(p, scale);
            for v in [r.left, r.top, r.right, r.bottom] {
                assert_eq!(v, v.round(), "scale {scale} p {p}");
            }
        }
    }
}
#[test] fn pill_idle_size_and_round_ends() {
    let (r, rad) = pill_at(0.0, 1.0);
    assert_eq!((r.width(), r.height(), r.top), (128.0, 26.0, 3.0));
    assert_eq!(rad, 13.0);
}
#[test] fn pill_grows_symmetrically() {
    let (a, _) = pill_at(0.0, 1.25);
    let (b, _) = pill_at(0.5, 1.25);
    assert!(((a.left + a.right) - (b.left + b.right)).abs() < 1.0);
    assert_eq!(a.top, b.top);
}

#[test] fn clock_does_not_move_when_expanding() {
    assert_eq!(clock_rect(1.25), pill_at(0.0, 1.25).0);
}

#[test] fn tray_icon_px_uses_native_sizes() {
    assert_eq!(tray_icon_px(1.0), 20);
    assert_eq!(tray_icon_px(1.25), 24);
    assert_eq!(tray_icon_px(1.5), 32);
    assert_eq!(tray_icon_px(2.0), 40);
}

#[test] fn tray_slots_fit_inside_expanded_pill() {
    for scale in [1.0, 1.25, 1.5] {
        let (pill, _) = pill_at(1.0, scale);
        let n = max_tray_icons(scale);
        assert!(n >= 8, "scale {scale}: {n}");
        let last = tray_icon_slot(n - 1, scale);
        assert!(last.right as f32 <= pill.right && last.bottom as f32 <= pill.bottom, "scale {scale}");
        assert!(tray_icon_slot(0, scale).top as f32 >= pill_at(0.0, scale).0.bottom);
    }
}

#[test] fn sys_slots_right_aligned_in_row1() {
    let s = 1.25;
    let (pill, _) = pill_at(1.0, s);
    let last = sys_icon_slot(2, 3, s);
    assert_eq!(last.right, pill.right.round() as i32 - dip_to_px(CONTENT_PAD_DIP, s));
    assert!(sys_icon_slot(0, 3, s).right < sys_icon_slot(1, 3, s).left);
    let clock = clock_rect(s);
    assert!(sys_icon_slot(0, 3, s).left as f32 > clock.right);
    assert_eq!(sys_icon_px(s) % 2, 0);
}

#[test] fn date_left_of_clock() {
    let s = 1.25;
    assert!(date_rect(s).right < clock_rect(s).left);
    assert!(date_rect(s).left > pill_at(1.0, s).0.left);
}

#[test] fn idle_region_covers_pill_and_top_edge() {
    let (r, rad) = idle_region(1.25);
    let (p, prad) = pill_at(0.0, 1.25);
    assert_eq!(r.top, 0);
    assert!(r.left as f32 <= p.left - 1.0 && r.right as f32 >= p.right + 1.0 && r.bottom as f32 >= p.bottom + 1.0);
    assert!(rad as f32 >= prad);
}

#[test] fn hit_idle() {
    let (p, _) = pill_at(0.0, 1.0);
    let cx = ((p.left + p.right) / 2.0) as i32;
    assert_eq!(hit_test(cx, 1, PillState::Idle, 1.0, &[], 0), Hit::Pill);
    assert_eq!(hit_test(cx, 12, PillState::Idle, 1.0, &[], 0), Hit::Pill);
    assert_eq!(hit_test(5, 60, PillState::Idle, 1.0, &[], 0), Hit::Transparent);
}
#[test] fn hit_expanded_tray_and_system() {
    // Ô khay trả id ổn định của icon trong ô đó, không phải vị trí.
    let s = tray_icon_slot(2, 1.0);
    assert_eq!(hit_test(s.left + 2, s.top + 2, PillState::Expanded, 1.0, &[70, 71, 72], 0), Hit::TrayIcon(72));
    let s = tray_icon_slot(5, 1.0);
    assert_eq!(hit_test(s.left + 2, s.top + 2, PillState::Expanded, 1.0, &[70, 71, 72], 0), Hit::Pill);
    let s = sys_icon_slot(1, 3, 1.0);
    assert_eq!(hit_test(s.left + 1, s.top + 1, PillState::Expanded, 1.0, &[], 3), Hit::System(1));
}

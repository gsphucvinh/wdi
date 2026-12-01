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
    // Phase0 M13: count = 0 không tràn, như một ô sát phải.
    assert_eq!(sys_icon_slot(0, 0, s), sys_icon_slot(0, 1, s));
}

#[test] fn date_left_of_clock() {
    let s = 1.25;
    assert!(date_rect(s).right < clock_rect(s).left);
    assert!(date_rect(s).left > pill_at(1.0, s).0.left);
}

#[test] fn idle_region_covers_pill_and_top_edge() {
    let (r, rad) = idle_region(shape_idle(), 1.25);
    let (p, prad) = pill_at(0.0, 1.25);
    assert_eq!(r.top, 0);
    assert!(r.left as f32 <= p.left - 1.0 && r.right as f32 >= p.right + 1.0 && r.bottom as f32 >= p.bottom + 1.0);
    assert!(rad as f32 >= prad);
}

#[test] fn hit_idle() {
    let (p, _) = pill_at(0.0, 1.0);
    let cx = ((p.left + p.right) / 2.0) as i32;
    assert_eq!(hit_test(cx, 1, PillState::Idle, 1.0, shape_idle(), &[], 0, None), Hit::Pill);
    assert_eq!(hit_test(cx, 12, PillState::Idle, 1.0, shape_idle(), &[], 0, None), Hit::Pill);
    assert_eq!(hit_test(5, 60, PillState::Idle, 1.0, shape_idle(), &[], 0, None), Hit::Transparent);
}
#[test] fn hit_expanded_tray_and_system() {
    // Ô khay trả id ổn định của icon trong ô đó, không phải vị trí.
    let s = tray_icon_slot(2, 1.0);
    assert_eq!(hit_test(s.left + 2, s.top + 2, PillState::Expanded, 1.0, shape_idle(), &[70, 71, 72], 0, None), Hit::TrayIcon(72));
    let s = tray_icon_slot(5, 1.0);
    assert_eq!(hit_test(s.left + 2, s.top + 2, PillState::Expanded, 1.0, shape_idle(), &[70, 71, 72], 0, None), Hit::Pill);
    let s = sys_icon_slot(1, 3, 1.0);
    assert_eq!(hit_test(s.left + 1, s.top + 1, PillState::Expanded, 1.0, shape_idle(), &[], 3, None), Hit::System(1));
}

// --- Bảng hệ thống (Task 4) ---

use windypill_core::panel::layout::layout_panel;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{PanelKind, WidgetId};

/// Số chép từ lần chạy `pill_at` trên code trước Task 4 (33f7b99), scale 1.25; O6 dịch phải 1 px (cửa sổ rộng
/// thêm cho spring nảy từ idle 100 DIP, tâm khung từ 285 sang 286).
#[test] fn pill_at_unchanged() {
    let want = [
        (0.0, RectF { left: 206.0, top: 4.0, right: 366.0, bottom: 37.0 }, 16.25),
        (0.5, RectF { left: 127.25, top: 4.0, right: 444.75, bottom: 66.5 }, 21.875),
        (1.0, RectF { left: 49.0, top: 4.0, right: 524.0, bottom: 97.0 }, 27.5),
    ];
    for (p, rect, rad) in want {
        assert_eq!(pill_at(p, 1.25), (rect, rad), "progress {p}");
    }
}

#[test] fn panel_shape_height() {
    assert_eq!(shape_panel(100.0).h, 26.0 + 6.0 + 100.0 + 10.0);
    assert_eq!((shape_panel(100.0).w, shape_panel(100.0).radius), (380.0, 22.0));
}

#[test] fn window_height_grows_for_panel() {
    assert!(window_height_for(shape_expanded(), shape_panel(300.0), 1.25) > window_height_for(shape_idle(), shape_expanded(), 1.25));
}

const SLIDER: WidgetId = WidgetId(1);
const MUTE: WidgetId = WidgetId(2);

/// Bảng âm lượng nhỏ: một thanh trượt, một hàng liên kết.
/// R8: `layout_panel` nhận bề rộng vùng nội dung (đã trừ lề ngang) và không thụt thêm.
fn volume_layout(scale: f32) -> (windypill_core::panel::layout::PanelLayout, Rect) {
    let rows = vec![
        Row::Slider { id: SLIDER, icon: (MUTE, String::new()), value: 0.5, label: "50%".into() },
        Row::Link { id: WidgetId(3), icon: String::new(), title: "Cài đặt âm thanh".into() },
    ];
    let width = panel_content_rect(shape_panel(0.0), scale).width();
    let layout = layout_panel(&rows, width, scale);
    let content = panel_content_rect(shape_panel(layout.viewport_height as f32 / scale), scale);
    (layout, content)
}

/// R9: đáy vùng nội dung = đỉnh + viewport_height (vẽ và hit-test cùng một số), ở mọi scale.
#[test] fn panel_content_matches_viewport() {
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
        let (layout, content) = volume_layout(scale);
        assert_eq!(content.height(), layout.viewport_height, "scale {scale}");
        assert_eq!(content.width(), layout.rows[0].width(), "scale {scale}");
        let (pill, _) = pill_rect(shape_panel(layout.viewport_height as f32 / scale), scale, true);
        let pad = pill.bottom as i32 - content.bottom;
        assert!((pad - dip_to_px(PANEL_BOTTOM_PAD_DIP, scale)).abs() <= 1, "scale {scale}: pad {pad}");
    }
}

fn check_panel_hits(scale: f32) {
    let (layout, content) = volume_layout(scale);
    let state = PillState::Panel(PanelKind::Volume);
    let hit = |x: i32, y: i32| hit_test(x, y, state, scale, shape_idle(), &[70, 71], 4, Some((&layout, 0)));

    let s = sys_icon_slot(2, 4, scale);
    assert_eq!(hit((s.left + s.right) / 2, (s.top + s.bottom) / 2), Hit::System(2), "scale {scale}");

    let r = layout.rect_of(SLIDER).unwrap();
    let (x, y) = (content.left + (r.left + r.right) / 2, content.top + (r.top + r.bottom) / 2);
    assert_eq!(hit(x, y), Hit::Panel(SLIDER), "scale {scale}");

    // Ô số bên phải thanh trượt không có hot.
    let row = layout.rows[0];
    assert_eq!(hit(content.left + row.right - 2, y), Hit::PanelBody, "scale {scale}");
    // Hàng icon khay bị ẩn: ô khay đầu tiên không trúng icon khay. Từ R8 hàng bảng bắt đầu sát lề
    // 10 DIP nên điểm này rơi vào nút tắt tiếng của thanh trượt (trước R8 là thân bảng).
    let t = tray_icon_slot(0, scale);
    assert_eq!(hit(t.left + 2, t.top + 2), Hit::Panel(MUTE), "scale {scale}");

    let (pill, _) = pill_rect(shape_panel(layout.viewport_height as f32 / scale), scale, true);
    assert_eq!(hit(2, 2), Hit::Transparent, "scale {scale}");
    assert_eq!(hit((pill.left + pill.right) as i32 / 2, pill.bottom as i32 + 3), Hit::Transparent, "scale {scale}");
}

#[test] fn panel_hit_routes() { check_panel_hits(1.25); }
#[test] fn panel_hit_at_150() { check_panel_hits(1.5); }

use windypill_core::appearance::Appearance;

#[test] fn idle_shape_follows_appearance() {
    assert_eq!(shape_idle_for(&Appearance::default()), shape_idle());
    let a = Appearance { pill_width_dip: 180.0, pill_height_dip: 30.0, ..Appearance::default() };
    assert_eq!(shape_idle_for(&a), Shape { w: 180.0, h: 30.0, radius: 15.0, lift: 0.0 });
    // Kẹp: giá trị lạ không làm hỏng hình.
    let odd = Appearance { pill_width_dip: 5.0, pill_height_dip: f32::NAN, ..Appearance::default() };
    assert_eq!(shape_idle_for(&odd), Shape { w: 100.0, h: 26.0, radius: 13.0, lift: 0.0 });
}

#[test] fn window_holds_overshoot_from_any_idle() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (w, h) = window_size(scale);
        let m = SHADOW_MARGIN_DIP * scale;
        for (iw, ih) in [(100.0, 22.0), (200.0, 34.0), (100.0, 34.0)] {
            let idle = Shape { w: iw, h: ih, radius: ih / 2.0, lift: 0.0 };
            let (p, _) = pill_rect(lerp_shape(idle, shape_expanded(), OVERSHOOT_MAX), scale, false);
            assert!(p.left >= m - 1.0 && p.right <= w as f32 - m + 1.0, "scale {scale} idle {iw}x{ih}");
            assert!(p.bottom + m <= h as f32 + 1.0, "scale {scale} idle {iw}x{ih}");
        }
    }
}

#[test] fn idle_region_and_hit_follow_idle_shape() {
    assert_eq!(idle_region(shape_idle(), 1.25), idle_region(shape_idle(), 1.25));
    let wide = Shape { w: 200.0, h: 34.0, radius: 17.0, lift: 0.0 };
    let (r, _) = idle_region(wide, 1.0);
    let (d, _) = idle_region(shape_idle(), 1.0);
    assert!(r.width() > d.width() && r.bottom > d.bottom);
    // Điểm ở mép phải viên thuốc rộng: trúng với hình rộng, không trúng với hình mặc định.
    let (x, y) = (r.right - 20, 12);
    assert_eq!(hit_test(x, y, PillState::Idle, 1.0, shape_idle(), &[], 0, None), Hit::Transparent);
    assert_eq!(hit_test(x, y, PillState::Idle, 1.0, wide, &[], 0, None), Hit::Pill);
}

#[test] fn clock_centred_in_idle_then_row1() {
    let s = 1.25;
    assert_eq!(clock_rect_for(shape_idle(), shape_idle(), s), clock_rect(s));
    let tall = Shape { w: 150.0, h: 34.0, radius: 17.0, lift: 0.0 };
    let at_idle = clock_rect_for(tall, tall, s);
    let pill = pill_rect(tall, s, true).0;
    assert_eq!((at_idle.top, at_idle.bottom), (pill.top, pill.bottom));
    assert_eq!((at_idle.left, at_idle.right), (clock_rect(s).left, clock_rect(s).right));
    assert_eq!(clock_rect_for(tall, shape_expanded(), s), clock_rect(s));
    let mid = clock_rect_for(tall, lerp_shape(tall, shape_expanded(), 0.5), s);
    assert!(mid.bottom < at_idle.bottom && mid.bottom > clock_rect(s).bottom);
}

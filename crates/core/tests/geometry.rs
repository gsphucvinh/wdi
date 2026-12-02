use windypill_core::geometry::*;
const FHD: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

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

/// 1b: viên thuốc mở rộng chỉ còn hàng 1 (đồng hồ + icon hệ thống), cao đúng hàng 1.
#[test] fn expanded_is_single_row() {
    for scale in [1.0, 1.25, 1.5] {
        let (pill, _) = pill_at(1.0, scale);
        let (idle, _) = pill_at(0.0, scale);
        assert_eq!((pill.top, pill.bottom), (idle.top, idle.bottom), "scale {scale}");
        assert_eq!(pill.width(), (PILL_EXPANDED_DIP.0 * scale).round(), "scale {scale}");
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
/// 1b: trạng thái mở rộng không còn hàng khay: không điểm nào trả `Hit::TrayIcon`, kể cả khi có icon khay.
#[test] fn expanded_has_no_tray_row() {
    for scale in [1.0, 1.25] {
        let (w, h) = window_size(scale);
        for y in 0..h {
            for x in (0..w).step_by(3) {
                let hit = hit_test(x, y, PillState::Expanded, scale, shape_idle(), &[70, 71, 72], 3, None);
                assert!(!matches!(hit, Hit::TrayIcon(_)), "({x}, {y}) at {scale}: {hit:?}");
                let shown = hit_test_shown(x, y, PillState::Expanded, shape_expanded(), scale, &[70, 71, 72], 3, None);
                assert!(!matches!(shown, Hit::TrayIcon(_)), "shown ({x}, {y}) at {scale}: {shown:?}");
            }
        }
    }
    let s = sys_icon_slot(1, 3, 1.0);
    assert_eq!(hit_test(s.left + 1, s.top + 1, PillState::Expanded, 1.0, shape_idle(), &[70], 3, None), Hit::System(1));
    let (p, _) = pill_at(1.0, 1.0);
    assert_eq!(hit_test(p.left as i32 + 30, 15, PillState::Expanded, 1.0, shape_idle(), &[70], 3, None), Hit::Pill);
}

// --- Bảng hệ thống (Task 4) ---

use windypill_core::panel::layout::layout_panel;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{PanelKind, WidgetId};

/// Số chép từ lần chạy `pill_at` trên code trước Task 4 (33f7b99), scale 1.25; O6 dịch phải 1 px (cửa sổ rộng
/// thêm cho spring nảy từ idle 100 DIP, tâm khung từ 285 sang 286). 1b Task 4: cửa sổ rộng cho dashboard 540 DIP
/// (tâm khung 392) và mở rộng chỉ còn một hàng (cao 26 DIP, bo tròn hai đầu).
#[test] fn pill_at_unchanged() {
    let want = [
        (0.0, RectF { left: 312.0, top: 4.0, right: 472.0, bottom: 37.0 }, 16.25),
        (0.5, RectF { left: 233.25, top: 4.0, right: 550.75, bottom: 36.5 }, 16.25),
        (1.0, RectF { left: 155.0, top: 4.0, right: 630.0, bottom: 37.0 }, 16.25),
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

// --- Dashboard 1b (Task 4) ---

use windypill_core::panel::layout::layout_panel_with;

fn dash_rows() -> Vec<Row> {
    vec![
        Row::Search { id: WidgetId(50), placeholder: "Tìm".into(), display: String::new(), cursor: 0, focused: false },
        Row::TrayGrid,
        Row::Footer { left: vec![(WidgetId(60), String::new(), "Cài đặt")], right: vec![] },
    ]
}

/// Bố cục dashboard dựng như island: bề rộng vùng nội dung của `shape_dashboard(0)`.
fn dash_layout(scale: f32, tray: usize) -> (windypill_core::panel::layout::PanelLayout, Rect) {
    let width = panel_content_rect(shape_dashboard(0.0), scale).width();
    let layout = layout_panel_with(&dash_rows(), width, scale, tray, 10_000);
    let content = panel_content_rect(shape_dashboard(layout.viewport_height as f32 / scale), scale);
    (layout, content)
}

#[test] fn dashboard_shape_and_budget() {
    assert_eq!(DASHBOARD_WIDTH_DIP, 540.0);
    let s = shape_dashboard(100.0);
    assert_eq!((s.w, s.h, s.radius), (540.0, shape_panel(100.0).h, shape_panel(100.0).radius));
    assert_eq!(shape_for_panel(PanelKind::Dashboard, 100.0), s);
    assert_eq!(shape_for_panel(PanelKind::Volume, 100.0), shape_panel(100.0));
    assert_eq!(dashboard_max_height_px(1040), 624);
    assert_eq!(dashboard_max_height_px(1000), 600);
    // Cửa sổ đủ cho spring nảy từ idle nhỏ nhất tới dashboard.
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (w, _) = window_size(scale);
        let m = SHADOW_MARGIN_DIP * scale;
        let idle = Shape { w: 100.0, h: 22.0, radius: 11.0, lift: 0.0 };
        let (p, _) = pill_rect(lerp_shape(idle, shape_dashboard(100.0), OVERSHOOT_MAX), scale, false);
        assert!(p.left >= m - 1.0 && p.right <= w as f32 - m + 1.0, "scale {scale}");
    }
}

#[test] fn panel_head_vs_body() {
    for scale in [1.0, 1.25, 1.5] {
        let (layout, content) = dash_layout(scale, 0);
        let state = PillState::Panel(PanelKind::Dashboard);
        let hit = |x: i32, y: i32| hit_test(x, y, state, scale, shape_idle(), &[], 4, Some((&layout, 0)));
        let (pill, _) = pill_rect(shape_dashboard(layout.viewport_height as f32 / scale), scale, true);
        let row1_y = (pill.top as i32 + clock_rect(scale).bottom as i32) / 2;
        // Hàng 1, không trúng icon: giữa, và sát trái (ngoài bề ngang 380 DIP của bảng hệ thống).
        let cx = (pill.left + pill.right) as i32 / 2;
        assert_eq!(hit(cx, row1_y), Hit::PanelHead, "centre at {scale}");
        assert_eq!(hit(pill.left as i32 + dip_to_px(24.0, scale), row1_y), Hit::PanelHead, "left at {scale}");
        // Icon hệ thống ở hàng 1.
        // Dashboard rộng 540 DIP: icon dãn sát mép phải của nó (không còn ở bề ngang 380).
        let s = sys_icon_slot_w(3, 4, scale, row_width_dip(DASHBOARD_WIDTH_DIP));
        assert_eq!(hit((s.left + s.right) / 2, (s.top + s.bottom) / 2), Hit::System(3), "sys at {scale}");
        assert!(s.right as f32 > pill.right - dip_to_px(24.0, scale) as f32 - 1.0, "right edge at {scale}");
        // Dưới hàng 1: widget, hoặc thân bảng.
        let search = layout.rect_of(WidgetId(50)).unwrap();
        assert_eq!(hit(content.left + search.left + 4, content.top + search.top + 4), Hit::Panel(WidgetId(50)), "search at {scale}");
        let gap_y = content.top - 1;
        assert_eq!(hit(cx, gap_y), Hit::PanelBody, "gap at {scale}");
        assert_eq!(hit(cx, pill.bottom as i32 - 2), Hit::PanelBody, "bottom pad at {scale}");
        assert_eq!(hit(cx, pill.bottom as i32 + 3), Hit::Transparent, "below at {scale}");
        // Lúc hiệu ứng: cùng quy tắc theo hình đang vẽ.
        let shape = shape_dashboard(layout.viewport_height as f32 / scale);
        let shown = |x: i32, y: i32| hit_test_shown(x, y, state, shape, scale, &[], 4, Some((&layout, 0)));
        assert_eq!(shown(cx, row1_y), Hit::PanelHead, "shown head at {scale}");
        assert_eq!(shown(cx, gap_y), Hit::PanelBody, "shown body at {scale}");
    }
}

#[test] fn tray_grid_hits_tray_ids() {
    let scale = 1.25;
    let (layout, content) = dash_layout(scale, 3);
    let row = layout.rows[1];
    let state = PillState::Panel(PanelKind::Dashboard);
    let ids = [70u64, 71, 72];
    for (i, id) in ids.iter().enumerate() {
        let c = windypill_core::panel::layout::tray_grid_cell(row, i, scale);
        let (x, y) = (content.left + (c.left + c.right) / 2, content.top + (c.top + c.bottom) / 2);
        assert_eq!(hit_test(x, y, state, scale, shape_idle(), &ids, 0, Some((&layout, 0))), Hit::TrayIcon(*id));
        let shape = shape_dashboard(layout.viewport_height as f32 / scale);
        assert_eq!(hit_test_shown(x, y, state, shape, scale, &ids, 0, Some((&layout, 0))), Hit::TrayIcon(*id));
    }
    // Ô thứ tư (không có icon): thân bảng.
    let c = windypill_core::panel::layout::tray_grid_cell(row, 3, scale);
    let (x, y) = (content.left + (c.left + c.right) / 2, content.top + (c.top + c.bottom) / 2);
    assert_eq!(hit_test(x, y, state, scale, shape_idle(), &ids, 0, Some((&layout, 0))), Hit::PanelBody);
}
// --- Task 8: cửa sổ cho dashboard cao 60% vùng làm việc và dải thumbnail ---

#[test] fn dashboard_content_max_is_sixty_percent_minus_chrome() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let work_h = (1040.0 * scale) as i32;
        let max = dashboard_content_max_px(work_h, scale);
        // Cả dashboard (hàng 1 + khoảng trên + nội dung + lề dưới) đúng 60% vùng làm việc (sai số làm tròn).
        let chrome = dip_to_px(PILL_IDLE_DIP.1 + PANEL_TOP_GAP_DIP + PANEL_BOTTOM_PAD_DIP, scale);
        assert!((max + chrome - dashboard_max_height_px(work_h)).abs() <= 2, "scale {scale}");
    }
    // Màn hình tí hon: không âm.
    assert_eq!(dashboard_content_max_px(10, 1.0), 0);
}

#[test] fn dashboard_window_holds_tallest_dashboard_plus_strip() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let work_h = (1040.0 * scale) as i32;
        let content = dashboard_content_max_px(work_h, scale);
        let strip = 300;
        let (w, h) = window_size_for_dashboard(scale, content, strip);
        assert_eq!(w, window_size(scale).0);
        let tallest = shape_dashboard(content as f32 / scale);
        let (pill, _) = pill_rect(tallest, scale, false);
        assert!(h as f32 >= pill.bottom + strip as f32 + SHADOW_MARGIN_DIP * scale - 1.0, "scale {scale}");
        // Không nhỏ hơn cửa sổ của bảng thường.
        assert!(h >= window_size_max(scale).1, "scale {scale}");
    }
}

#[test] fn dashboard_window_without_room_falls_back_to_panel_window() {
    assert_eq!(window_size_for_dashboard(1.25, 0, 0).1, window_size_max(1.25).1);
}

#[test]
fn badge_slots_sit_right_of_clock_inside_idle_pill() {
    use windypill_core::geometry::{badge_divider_x, badge_ext_for, badge_slot, pill_rect, shape_idle, Shape};
    assert_eq!(badge_ext_for(0), 0.0);
    assert!(badge_ext_for(3) > badge_ext_for(1));
    let idle = Shape { w: shape_idle().w + badge_ext_for(2), ..shape_idle() };
    let pill = pill_rect(idle, 1.0, true).0;
    let (a, b) = (badge_slot(0, 2, idle, 1.0), badge_slot(1, 2, idle, 1.0));
    assert!(a.right <= b.left && b.right <= pill.right as i32);
    // Vạch ngăn nằm sau ô đồng hồ (nửa trái rộng 128 DIP) và trước icon đầu.
    let div = badge_divider_x(2, idle, 1.0);
    assert!(div >= pill.left as i32 + 128 - 1 && div < a.left);
}

#[test]
fn row_badges_sit_between_clock_and_system_icons() {
    use windypill_core::geometry::{badge_divider_x_row, badge_ext_for, badge_slot_row, clock_rect, sys_icon_slot_w, PILL_EXPANDED_DIP};
    let w = PILL_EXPANDED_DIP.0 + badge_ext_for(3);
    let (a, b, c) = (badge_slot_row(0, 3, 5, 1.0, w), badge_slot_row(1, 3, 5, 1.0, w), badge_slot_row(2, 3, 5, 1.0, w));
    let sys0 = sys_icon_slot_w(0, 5, 1.0, w);
    assert!(a.right <= b.left && b.right <= c.left && c.right < sys0.left);
    // Vạch ngăn nằm sau chữ đồng hồ (đồng hồ lệch trái nửa phần rộng thêm) và trước icon đầu.
    let clock = clock_rect(1.0);
    let clock_mid = (clock.left + clock.right) / 2.0 - badge_ext_for(3) / 2.0;
    let div = badge_divider_x_row(3, 5, 1.0, w);
    assert!(div as f32 > clock_mid + 30.0 && div < a.left);
}

#[test]
fn app_cluster_sits_left_of_clock_and_scrolls() {
    use windypill_core::geometry::{
        app_pitch, app_slot, apps_max_scroll, apps_region, clock_rect_for, countdown_rect, pill_rect, shape_expanded, shape_idle,
        shape_panel, TIMER_EXT_DIP,
    };
    let (idle, exp) = (shape_idle(), shape_expanded());
    let region = apps_region(idle, exp, 1.0);
    let pill = pill_rect(exp, 1.0, true).0;
    let clock = clock_rect_for(idle, exp, 1.0);
    assert!(region.left >= pill.left as i32 && region.right <= ((clock.left + clock.right) / 2.0) as i32, "{region:?}");
    assert!(region.width() > 0);
    // Vừa thì không cuộn; nhiều icon thì cuộn tối đa = tổng − vùng.
    assert_eq!(apps_max_scroll(2, region, 1.0), 0);
    let n = 30;
    let max = apps_max_scroll(n, region, 1.0);
    assert!(max > 0);
    let last = app_slot(n - 1, region, max, 1.0);
    assert_eq!(last.right, region.left + region.width(), "cuộn hết: icon cuối sát mép phải vùng");
    assert_eq!(app_slot(1, region, 0, 1.0).left - app_slot(0, region, 0, 1.0).left, app_pitch(1.0));
    // Dashboard rộng hơn: vùng cụm rộng hơn.
    assert!(apps_region(idle, shape_panel(100.0), 1.0).width() >= region.width());
    // Đếm ngược nằm ngay phải chữ giờ, không đè lên cụm app.
    let cd = countdown_rect(idle, exp, 1.0);
    assert!(cd.left >= region.right as f32 && cd.right - cd.left <= TIMER_EXT_DIP);
}

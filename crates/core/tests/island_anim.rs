use windypill_core::geometry::*;
use windypill_core::island_anim::*;
use windypill_core::panel::layout::{layout_panel, PanelLayout, PANEL_MAX_DIP, ROW_DIP};
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{PanelKind, WidgetId};

const VOL: PillState = PillState::Panel(PanelKind::Volume);
const NET: PillState = PillState::Panel(PanelKind::Network);

/// Viên thuốc idle mặc định, bảng cũ (nếu có) đã hiện hẳn lúc bắt đầu.
fn alphas(from: PillState, to: PillState, p: f32, shape: Shape) -> Alphas {
    windypill_core::island_anim::alphas(from, to, p, shape, PILL_IDLE_DIP.0, 1.0)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

/// Danh sách `n` hàng Item (id 1..=n), mỗi hàng 36 DIP.
fn list_layout(n: u32, scale: f32) -> PanelLayout {
    let rows: Vec<Row> = (1..=n)
        .map(|i| Row::Item {
            id: WidgetId(i),
            icon: String::new(),
            title: format!("Mạng {i}"),
            subtitle: None,
            trailing: None,
            selected: false,
            enabled: true,
        })
        .collect();
    let width = panel_content_rect(shape_panel(0.0), scale).width();
    layout_panel(&rows, width, scale)
}

fn rest_shape(layout: &PanelLayout, scale: f32) -> Shape {
    shape_panel(layout.viewport_height as f32 / scale)
}

#[test]
fn rest_alphas_per_state() {
    let a = alphas(PillState::Idle, PillState::Idle, 1.0, shape_idle());
    assert_eq!(a, Alphas { row1: 0.0, tray: 0.0, old_panel: 0.0, new_panel: 0.0 });
    let a = alphas(PillState::Expanded, PillState::Expanded, 1.0, shape_expanded());
    assert_eq!(a, Alphas { row1: 1.0, tray: 1.0, old_panel: 0.0, new_panel: 0.0 });
    let a = alphas(VOL, VOL, 1.0, shape_panel(100.0));
    assert_eq!(a, Alphas { row1: 1.0, tray: 0.0, old_panel: 0.0, new_panel: 1.0 });
}

#[test]
fn idle_expanded_tray_follows_width_like_row1() {
    for t in [0.0, 0.3, 0.6, 0.8, 0.9, 1.0, 1.04] {
        let s = lerp_shape(shape_idle(), shape_expanded(), t);
        for (from, to) in [(PillState::Idle, PillState::Expanded), (PillState::Expanded, PillState::Idle)] {
            let a = alphas(from, to, t, s);
            assert!(close(a.tray, a.row1), "t {t}");
            assert!(close(a.row1, content_alpha(widen(s, PILL_IDLE_DIP.0))), "t {t}");
        }
    }
    // Hẹp như idle thì không hiện gì.
    assert_eq!(alphas(PillState::Expanded, PillState::Idle, 0.9, shape_idle()).row1, 0.0);
}

#[test]
fn expanded_to_panel_fades_tray_out_first_then_panel_in() {
    let s = shape_expanded();
    let a = alphas(PillState::Expanded, VOL, 0.0, s);
    assert_eq!((a.tray, a.new_panel), (1.0, 0.0));
    let a = alphas(PillState::Expanded, VOL, FADE_SPLIT, s);
    assert_eq!((a.tray, a.new_panel), (0.0, 0.0));
    let a = alphas(PillState::Expanded, VOL, 1.0, s);
    assert_eq!((a.tray, a.new_panel, a.row1), (0.0, 1.0, 1.0));
    // Nảy vượt 1 vẫn kẹp.
    assert_eq!(alphas(PillState::Expanded, VOL, 1.05, s).new_panel, 1.0);
}

#[test]
fn panel_to_expanded_fades_panel_out_then_tray_in() {
    let s = shape_expanded();
    let a = alphas(VOL, PillState::Expanded, 0.0, s);
    assert_eq!((a.old_panel, a.new_panel, a.tray), (1.0, 0.0, 0.0));
    let a = alphas(VOL, PillState::Expanded, 0.2, s);
    assert!(a.old_panel > 0.0 && a.old_panel < 1.0 && a.tray == 0.0);
    let a = alphas(VOL, PillState::Expanded, 1.0, s);
    assert_eq!((a.old_panel, a.tray), (0.0, 1.0));
}

#[test]
fn switching_panels_crossfades_in_40_60_split() {
    let s = shape_panel(200.0);
    for p in [0.0f32, 0.1, 0.2, 0.3, 0.4, 0.5, 0.7, 0.9, 1.0] {
        let a = alphas(VOL, NET, p, s);
        if p <= FADE_SPLIT {
            assert_eq!(a.new_panel, 0.0, "p {p}");
        }
        if p >= FADE_SPLIT {
            assert_eq!(a.old_panel, 0.0, "p {p}");
        }
        assert_eq!(a.tray, 0.0);
    }
    assert_eq!(alphas(VOL, NET, 0.0, s).old_panel, 1.0);
    assert_eq!(alphas(VOL, NET, 1.0, s).new_panel, 1.0);
    // Cùng bảng (chỉ đổi chiều cao): nội dung giữ nguyên.
    let a = alphas(VOL, VOL, 0.3, s);
    assert_eq!((a.old_panel, a.new_panel), (0.0, 1.0));
}

#[test]
fn panel_to_idle_and_idle_to_panel() {
    let a = alphas(VOL, PillState::Idle, 0.0, shape_panel(200.0));
    assert_eq!((a.old_panel, a.new_panel, a.tray), (1.0, 0.0, 0.0));
    let a = alphas(PillState::Idle, VOL, 1.0, shape_panel(200.0));
    assert_eq!((a.old_panel, a.new_panel, a.tray), (0.0, 1.0, 0.0));
}

#[test]
fn wheel_scrolls_three_rows_per_notch_and_clamps() {
    for scale in [1.0f32, 1.25, 1.5] {
        let layout = list_layout(20, scale);
        let max = layout.content_height - layout.viewport_height;
        assert!(max > 0);
        let step = (3.0 * ROW_DIP * scale).round() as i32;
        assert_eq!(wheel_scroll(&layout, 0, -120, scale), step.min(max), "scale {scale}");
        assert_eq!(wheel_scroll(&layout, 0, 120, scale), 0, "scale {scale}");
        assert_eq!(wheel_scroll(&layout, max, -240, scale), max, "scale {scale}");
        // Touchpad: nấc nhỏ cuộn ít.
        let small = wheel_scroll(&layout, 0, -12, scale);
        assert!(small > 0 && small < step, "scale {scale}: {small}");
    }
    // Nội dung ngắn: không cuộn.
    let short = list_layout(3, 1.25);
    assert_eq!(wheel_scroll(&short, 0, -120, 1.25), 0);
}

#[test]
fn input_region_covers_drawn_pill_for_any_shape() {
    for scale in [1.0f32, 1.25, 1.5] {
        let layout = list_layout(20, scale);
        let shapes = [shape_idle(), shape_expanded(), rest_shape(&layout, scale)];
        for (i, a) in shapes.iter().enumerate() {
            for b in &shapes[i..] {
                for t in [0.0, 0.25, 0.5, 0.75, 1.0, 1.05] {
                    let s = lerp_shape(*a, *b, t);
                    let (r, _) = input_region(s, scale);
                    let (p, _) = pill_rect(s, scale, false);
                    assert_eq!(r.top, 0);
                    assert!(r.left as f32 <= p.left - 1.0 && r.right as f32 >= p.right + 1.0, "scale {scale} t {t}");
                    assert!(r.bottom as f32 >= p.bottom + 1.0, "scale {scale} t {t}");
                    // Không rộng hơn cửa sổ lớn nhất.
                    let (w, h) = window_size_max(scale);
                    assert!(r.left >= 0 && r.right <= w && r.bottom <= h, "scale {scale} t {t}: {r:?}");
                }
            }
        }
    }
}

#[test]
fn input_region_at_idle_matches_idle_region_closely() {
    for scale in [1.0f32, 1.25, 1.5] {
        let (a, ra) = input_region(shape_idle(), scale);
        let (b, rb) = idle_region(shape_idle(), scale);
        assert!((a.left - b.left).abs() <= 1 && (a.right - b.right).abs() <= 1 && (a.bottom - b.bottom).abs() <= 1);
        assert!((ra - rb).abs() <= 1);
    }
}

#[test]
fn shown_hit_uses_displayed_shape_not_target() {
    let scale = 1.25;
    let layout = list_layout(6, scale);
    let target = rest_shape(&layout, scale);
    let content = panel_content_rect(target, scale);
    // Tâm hàng cuối của bảng khi đã mở hẳn.
    let last = layout.rows[5];
    let (x, y) = (content.left + last.left + 20, content.top + last.top + last.height() / 2);
    assert_eq!(hit_test(x, y, NET, scale, shape_idle(), &[], 4, Some((&layout, 0))), Hit::Panel(WidgetId(6)));
    // Đang giãn từ mở rộng: hình còn thấp, điểm đó nằm ngoài viên thuốc đang vẽ.
    let mid = lerp_shape(shape_expanded(), target, 0.3);
    assert_eq!(hit_test_shown(x, y, NET, mid, scale, &[], 4, Some((&layout, 0))), Hit::Transparent);
    // Đã đủ cao: trúng widget theo bố cục mới nhất.
    assert_eq!(hit_test_shown(x, y, NET, target, scale, &[], 4, Some((&layout, 0))), Hit::Panel(WidgetId(6)));
    // Nội dung chưa hiện hẳn (người gọi truyền None): chỉ là thân bảng.
    assert_eq!(hit_test_shown(x, y, NET, target, scale, &[], 4, None), Hit::PanelBody);
}

#[test]
fn shown_hit_system_icons_only_when_live() {
    let scale = 1.25;
    let slot = sys_icon_slot(2, 4, scale);
    let (x, y) = (slot.left + slot.width() / 2, slot.top + slot.height() / 2);
    let s = shape_expanded();
    assert_eq!(hit_test_shown(x, y, PillState::Expanded, s, scale, &[], 4, None), Hit::System(2));
    assert_eq!(hit_test_shown(x, y, PillState::Expanded, s, scale, &[], 0, None), Hit::Pill);
    // Thu về idle: icon nằm ngoài viên thuốc đang hẹp lại.
    let narrow = lerp_shape(shape_expanded(), shape_idle(), 0.9);
    assert_eq!(hit_test_shown(x, y, PillState::Idle, narrow, scale, &[], 0, None), Hit::Transparent);
}

/// 1b: icon khay chỉ còn trong lưới `TrayGrid` của dashboard; người gọi truyền `tray_ids` rỗng khi lưới đang mờ.
#[test]
fn shown_hit_tray_icons_only_when_live() {
    use windypill_core::panel::layout::{layout_panel_with, tray_grid_cell};
    let scale = 1.0;
    let width = panel_content_rect(shape_dashboard(0.0), scale).width();
    let layout = layout_panel_with(&[Row::TrayGrid], width, scale, 2, 10_000);
    let s = shape_dashboard(layout.viewport_height as f32 / scale);
    let content = panel_content_rect(s, scale);
    let slot = tray_grid_cell(layout.rows[0], 1, scale);
    let (x, y) = (content.left + slot.left + 2, content.top + slot.top + 2);
    let dash = PillState::Panel(PanelKind::Dashboard);
    assert_eq!(hit_test_shown(x, y, dash, s, scale, &[7, 8], 0, Some((&layout, 0))), Hit::TrayIcon(8));
    assert_eq!(hit_test_shown(x, y, dash, s, scale, &[], 0, Some((&layout, 0))), Hit::PanelBody);
}

#[test]
fn shown_hit_scrolled_content() {
    let scale = 1.0;
    let layout = list_layout(20, scale);
    let shape = rest_shape(&layout, scale);
    let content = panel_content_rect(shape, scale);
    let (x, y) = (content.left + 30, content.top + 5);
    let scroll = layout.clamp_scroll(36 * 2);
    assert_eq!(hit_test_shown(x, y, NET, shape, scale, &[], 0, Some((&layout, scroll))), Hit::Panel(WidgetId(3)));
    assert_eq!(hit_test(x, y, NET, scale, shape_idle(), &[], 0, Some((&layout, scroll))), Hit::Panel(WidgetId(3)));
}

/// Đứng yên: cửa sổ nhận chuột chỉ bao viên thuốc (không có lề shadow, không cao tới khung), cửa sổ vẽ cao
/// vừa hình + shadow. Idle dùng vùng idle cũ.
#[test]
fn window_plan_at_rest_is_pill_sized() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (fw, fh) = window_size_max(scale);
        for shape in [shape_idle(), shape_expanded(), shape_panel(100.0), shape_panel(PANEL_MAX_DIP)] {
            let rest = (shape == shape_idle()).then(|| idle_region(shape_idle(), scale));
            let p = window_plan(shape, None, rest, scale, fh);
            let (pill, _) = pill_rect(shape, scale, false);
            assert_eq!(p.input.top, 0, "{scale} {shape:?}");
            assert!(p.input.left as f32 <= pill.left && p.input.right as f32 >= pill.right, "{scale} {shape:?}");
            assert!(p.input.bottom as f32 >= pill.bottom, "{scale} {shape:?}");
            // Không rộng/cao hơn viên thuốc quá 2 px mỗi bên.
            assert!(p.input.width() as f32 <= pill.right - pill.left + 4.0, "{scale} {shape:?} {:?}", p.input);
            assert!(p.input.bottom as f32 <= pill.bottom + 3.0, "{scale} {shape:?} {:?}", p.input);
            assert!(p.input.left >= 0 && p.input.right <= fw, "{scale} {shape:?}");
            assert_eq!(p.visual_h, window_height_for(shape, shape, scale));
            assert!(p.visual_h <= fh);
        }
        let idle = window_plan(shape_idle(), None, Some(idle_region(shape_idle(), scale)), scale, fh);
        let (r, rad) = idle_region(shape_idle(), scale);
        assert_eq!(idle.input, Rect { left: r.left, top: r.top, right: r.right + 1, bottom: r.bottom + 1 });
        assert_eq!(idle.radius, rad);
        // Idle cả khung cửa sổ vẽ chỉ cao viên thuốc + shadow, nhỏ hơn nhiều so với khung lớn nhất.
        assert!(idle.visual_h * 3 < fh, "{scale}");
    }
}

/// Đang đổi hình: cửa sổ vẽ đủ cao cho cả đoạn nảy; vùng idle không dùng khi đang hiệu ứng.
#[test]
fn window_plan_during_animation_holds_overshoot() {
    let scale = 1.25;
    let (_, fh) = window_size_max(scale);
    let from = shape_idle();
    let to = shape_panel(PANEL_MAX_DIP);
    for i in 0..=40 {
        let t = i as f32 / 40.0 * OVERSHOOT_MAX;
        let shape = lerp_shape(from, to, t);
        let p = window_plan(shape, Some((from, to)), Some(idle_region(shape_idle(), scale)), scale, fh);
        let (pill, _) = pill_rect(shape, scale, false);
        let shadow = dip_to_px(SHADOW_MARGIN_DIP, scale) as f32;
        assert!(p.visual_h as f32 >= pill.bottom + shadow - 1.0, "t={t}");
        assert!(p.input.bottom as f32 >= pill.bottom && p.input.bottom as f32 <= pill.bottom + 3.0, "t={t}");
        assert_eq!(p.visual_h, window_height_for(from, to, scale).min(fh));
    }
}

/// Pill đóng rộng thêm vì huy hiệu + đếm ngược + ngày vẫn là pill đóng: hàng 1 không được hé ra.
#[test]
fn a_wide_idle_pill_shows_no_expanded_row() {
    let wide = Shape { w: 285.0, ..shape_idle() };
    let a = windypill_core::island_anim::alphas(PillState::Idle, PillState::Idle, 1.0, wide, wide.w, 1.0);
    assert_eq!(a.row1, 0.0);
}

/// Đóng bảng khi nó mới hiện một phần: độ đậm đi tiếp từ chỗ đang thấy, không nháy lên 100%.
#[test]
fn closing_a_half_opened_panel_continues_from_what_is_visible() {
    let full = windypill_core::island_anim::alphas;
    for p in [0.1, 0.5, 0.7, 1.0] {
        let shown = full(PillState::Idle, VOL, p, shape_panel(200.0), PILL_IDLE_DIP.0, 1.0).new_panel;
        let start = full(VOL, PillState::Idle, 0.0, shape_panel(200.0), PILL_IDLE_DIP.0, shown).old_panel;
        assert!(close(start, shown), "p {p}: {shown} -> {start}");
        let later = full(VOL, NET, 0.2, shape_panel(200.0), PILL_IDLE_DIP.0, shown).old_panel;
        assert!(later <= shown, "p {p}");
    }
}

/// Đồng hồ đổi chỗ (bật tool, có thông báo): đi từ chỗ đang vẽ tới chỗ mới, kể cả khi bị ngắt giữa đường.
#[test]
fn clock_slides_from_where_it_was_drawn() {
    let mut c = ClockSlide::default();
    assert_eq!(c.at(0.0, 1.0), 0.0);
    c.retarget(-29.0);
    assert!(close(c.at(-29.0, 0.0), 0.0));
    let mid = c.at(-29.0, 0.5);
    assert!(close(mid, -14.5));
    c.retarget(10.0);
    assert!(close(c.at(10.0, 0.0), mid));
    assert!(close(c.at(10.0, 1.0), 10.0));
}

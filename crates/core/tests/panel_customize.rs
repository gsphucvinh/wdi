use windypill_core::appearance::{Appearance, PillColor};
use windypill_core::panel::customize::{
    color_id, CustomizeModel, LINE_THICKNESS, LINE_WIDTH, OPACITY, PILL_HEIGHT, PILL_WIDTH, REVERT,
};
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelKind, PanelModel, WidgetId};

fn saved() -> Appearance {
    Appearance { auto_hide: true, ..Appearance::default() }
}

fn slider_ids(rows: &[Row]) -> Vec<WidgetId> {
    rows.iter().filter_map(|r| if let Row::Slider { id, .. } = r { Some(*id) } else { None }).collect()
}

/// Nút "Hoàn tác" ở tiêu đề: có bấm được không.
fn can_revert(m: &CustomizeModel) -> bool {
    m.rows()
        .into_iter()
        .find_map(|r| match r {
            Row::HeaderAction { button, .. } if button.id == REVERT => Some(button.enabled),
            _ => None,
        })
        .unwrap()
}

#[test]
fn rows_follow_spec_order() {
    let m = CustomizeModel::new(saved());
    assert_eq!(m.kind(), PanelKind::Customize);
    let rows = m.rows();
    // Tiêu đề kèm Hoàn tác → màu → độ mờ → viên thuốc (rộng, dày) → vạch (dày, rộng) → mẫu; không có nút "Áp dụng".
    assert!(matches!(&rows[0], Row::HeaderAction { button, .. } if button.label == "Hoàn tác"));
    let seg = rows.iter().position(|r| matches!(r, Row::Segmented { .. })).unwrap();
    assert_eq!(seg, 1);
    let first_slider = rows.iter().position(|r| matches!(r, Row::Slider { .. })).unwrap();
    let sample = rows.iter().position(|r| matches!(r, Row::Sample { .. })).unwrap();
    assert!(seg < first_slider && first_slider < sample);
    assert!(!rows.iter().any(|r| matches!(r, Row::Actions(_))));
    assert_eq!(slider_ids(&rows), vec![OPACITY, windypill_core::panel::customize::BRIGHTNESS, PILL_WIDTH, PILL_HEIGHT, LINE_THICKNESS, LINE_WIDTH]);

    let Row::Segmented { options, selected } = &rows[seg] else { unreachable!() };
    let labels: Vec<&str> = options.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(labels, vec!["Đen", "Than chì", "Xanh đêm", "Tím than", "Rêu", "Kính mờ"]);
    assert_eq!(*selected, Some(0));
    assert!(!can_revert(&m));
}

#[test]
fn slider_values_and_labels_match_appearance() {
    let m = CustomizeModel::new(saved());
    let rows = m.rows();
    let get = |id: WidgetId| {
        rows.iter()
            .find_map(|r| match r {
                Row::Slider { id: i, value, label, .. } if *i == id => Some((*value, label.clone())),
                _ => None,
            })
            .unwrap()
    };
    // Mặc định: 80% trên 50–100, 128 trên 100–200, 26 trên 22–34, 4 px trên 2–8, 128 trên 40–240.
    let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
    let (v, l) = get(OPACITY);
    assert!(close(v, 0.6) && l == "80%");
    let (v, l) = get(PILL_WIDTH);
    assert!(close(v, 0.28) && l == "128");
    let (v, l) = get(PILL_HEIGHT);
    assert!(close(v, 4.0 / 12.0) && l == "26");
    let (v, l) = get(LINE_THICKNESS);
    assert!(close(v, 2.0 / 6.0) && l == "4 px");
    let (v, l) = get(LINE_WIDTH);
    assert!(close(v, 0.44) && l == "128");
    assert!(rows.contains(&Row::Sample { pill_dip: (128.0, 26.0), line: (4, 128.0) }));
}

#[test]
fn slide_previews_clamped_rounded_value() {
    let mut m = CustomizeModel::new(saved());
    let a = m.input(PanelInput::Slide(PILL_WIDTH, 0.5));
    assert_eq!(a, vec![Action::PreviewAppearance(Appearance { pill_width_dip: 150.0, ..saved() })]);
    // Ngoài 0..1 → kẹp về hai đầu khoảng.
    let a = m.input(PanelInput::Slide(OPACITY, 7.0));
    assert_eq!(a, vec![Action::PreviewAppearance(Appearance { opacity: 1.0, pill_width_dip: 150.0, ..saved() })]);
    let a = m.input(PanelInput::Slide(LINE_THICKNESS, -3.0));
    let Action::PreviewAppearance(p) = &a[0] else { panic!("{a:?}") };
    assert_eq!(p.line_thickness_px, 2);
    // Làm tròn tới bước 1: 40 + 0.333·200 = 106.6 → 107.
    let a = m.input(PanelInput::Slide(LINE_WIDTH, 1.0 / 3.0));
    let Action::PreviewAppearance(p) = &a[0] else { panic!("{a:?}") };
    assert_eq!(p.line_width_dip, 107.0);
    let a = m.input(PanelInput::Slide(PILL_HEIGHT, 1.0));
    let Action::PreviewAppearance(p) = &a[0] else { panic!("{a:?}") };
    assert_eq!(p.pill_height_dip, 34.0);
    assert!(p.auto_hide, "auto_hide untouched");
    // Không đổi giá trị / NaN / id lạ / kết thúc kéo: không xem trước lại.
    assert!(m.input(PanelInput::Slide(PILL_HEIGHT, 1.0)).is_empty());
    assert!(m.input(PanelInput::Slide(PILL_HEIGHT, f32::NAN)).is_empty());
    assert!(m.input(PanelInput::Slide(WidgetId(99), 0.5)).is_empty());
    assert!(m.dirty());
}

/// Kéo xong, lăn, chọn màu là lưu ngay; không cần bấm gì thêm.
#[test]
fn every_finished_change_is_saved() {
    let mut m = CustomizeModel::new(saved());
    let moss = Appearance { color: PillColor::Moss, ..saved() };
    assert_eq!(m.input(PanelInput::Click(color_id(PillColor::Moss))), vec![Action::SaveAppearance(moss)]);
    assert!(m.input(PanelInput::Click(color_id(PillColor::Moss))).is_empty());
    let Row::Segmented { selected, .. } = m.rows()[1].clone() else { panic!() };
    assert_eq!(selected, Some(4));

    // Đang kéo chỉ xem trước; thả ra mới lưu, một lần.
    let wide = Appearance { pill_width_dip: 200.0, ..moss };
    assert_eq!(m.input(PanelInput::Slide(PILL_WIDTH, 1.0)), vec![Action::PreviewAppearance(wide)]);
    assert_eq!(m.input(PanelInput::SlideEnd(PILL_WIDTH)), vec![Action::SaveAppearance(wide)]);
    assert!(m.input(PanelInput::SlideEnd(PILL_WIDTH)).is_empty());
    assert!(m.on_close().is_empty());
}

/// Hoàn tác trả về giao diện lúc mở bảng, và lưu luôn.
#[test]
fn revert_returns_to_the_look_at_opening() {
    let mut m = CustomizeModel::new(saved());
    assert!(m.input(PanelInput::Click(REVERT)).is_empty());
    m.input(PanelInput::Click(color_id(PillColor::Navy)));
    m.input(PanelInput::Slide(OPACITY, 0.0));
    m.input(PanelInput::SlideEnd(OPACITY));
    assert!(can_revert(&m));
    assert_eq!(m.input(PanelInput::Click(REVERT)), vec![Action::SaveAppearance(saved())]);
    assert_eq!(m.current(), saved());
    assert!(!can_revert(&m));
}

/// Bảng đóng khi đang kéo dở: giữ điều đang thấy, không trả về cũ.
#[test]
fn closing_mid_drag_keeps_what_is_shown() {
    let mut m = CustomizeModel::new(saved());
    assert!(m.on_close().is_empty());
    m.input(PanelInput::Slide(PILL_WIDTH, 1.0));
    assert_eq!(m.on_close(), vec![Action::SaveAppearance(Appearance { pill_width_dip: 200.0, ..saved() })]);
}

/// Phím tắt: mỗi phím một hàng ngắn, không hàng nào bị cắt.
#[test]
fn shortcuts_are_short_rows() {
    let texts: Vec<String> = CustomizeModel::new(saved())
        .rows()
        .into_iter()
        .filter_map(|r| if let Row::Status { text, .. } = r { Some(text) } else { None })
        .collect();
    assert_eq!(texts, ["Mở · Alt+Space", "Tiện ích · Alt+Shift+Space", "Ẩn, hiện · Alt+`"]);
}

/// Mọi trang (trừ App) đều đưa lên được, kể cả trang cuối.
#[test]
fn last_page_can_move_up() {
    use windypill_core::panel::customize::PAGE_UP_BASE;
    use windypill_core::panel::dashboard::PageKind;
    let mut m = CustomizeModel::new(saved());
    let last = m.prefs().page_order.len() as u32 - 2;
    let a = m.input(PanelInput::Click(WidgetId(PAGE_UP_BASE + last)));
    assert!(matches!(a.first(), Some(Action::SavePrefs(p)) if p.page_order[last as usize] == PageKind::Ai), "{a:?}");
}

#[test]
fn odd_saved_values_are_clamped() {
    let m = CustomizeModel::new(Appearance { opacity: 0.1, pill_width_dip: f32::NAN, ..saved() });
    assert_eq!(m.saved().opacity, 0.5);
    assert_eq!(m.saved().pill_width_dip, 128.0);
    assert!(!m.dirty());
}

#[test]
fn layout_fits_panel_max() {
    use windypill_core::panel::layout::{layout_panel, PANEL_MAX_DIP};
    let rows = CustomizeModel::new(saved()).rows();
    let l = layout_panel(&rows, 360, 1.0);
    // 1d thêm hiện ngày + thứ tự trang: nội dung dài hơn khung thì cuộn bằng con lăn; khung không vượt trần.
    assert!(l.viewport_height as f32 <= PANEL_MAX_DIP, "{} DIP", l.viewport_height);
}

// --- Con lăn trên hàng thanh trượt (Task 8 fix 2) ---

#[test]
fn wheel_steps_slider_one_unit_per_notch_and_clamps() {
    let mut m = CustomizeModel::new(saved());
    let base = m.current();
    // Độ mờ: 1% mỗi nấc.
    let a = m.input(PanelInput::Wheel(OPACITY, 120));
    let want = Appearance { opacity: (base.opacity * 100.0).round() / 100.0 + 0.01, ..base }.clamped();
    match a.as_slice() {
        [Action::SaveAppearance(p)] => assert!((p.opacity - want.opacity).abs() < 1e-4, "{p:?}"),
        other => panic!("{other:?}"),
    }
    // Rộng viên thuốc: 1 DIP mỗi nấc, hai nấc = 2 DIP.
    let w = m.current().pill_width_dip;
    let a = m.input(PanelInput::Wheel(PILL_WIDTH, -240));
    assert!(matches!(a.as_slice(), [Action::SaveAppearance(p)] if p.pill_width_dip == w - 2.0), "{a:?}");
    // Touchpad: delta 30 cộng dồn, nấc thứ tư mới đổi 1 px.
    let t = m.current().line_thickness_px;
    for _ in 0..3 {
        assert!(m.input(PanelInput::Wheel(LINE_THICKNESS, -30)).is_empty());
    }
    let a = m.input(PanelInput::Wheel(LINE_THICKNESS, -30));
    assert!(matches!(a.as_slice(), [Action::SaveAppearance(p)] if p.line_thickness_px == t - 1), "{a:?}");
    // Kẹp: lăn mãi lên không vượt cận trên, ở cận thì không phát lệnh.
    for _ in 0..400 {
        m.input(PanelInput::Wheel(LINE_WIDTH, 120));
    }
    let top = m.current().line_width_dip;
    assert!(m.input(PanelInput::Wheel(LINE_WIDTH, 120)).is_empty());
    assert_eq!(top, Appearance { line_width_dip: 1.0e6, ..base }.clamped().line_width_dip);
    // Widget không phải thanh trượt: bỏ qua.
    assert!(m.input(PanelInput::Wheel(REVERT, 120)).is_empty());
}
#[test]
fn footer_toggle_saves() {
    use windypill_core::panel::customize::FOOTER_TOGGLE;
    let mut m = CustomizeModel::new(saved());
    assert!(m.footer());
    let toggle = |m: &CustomizeModel| {
        m.rows().into_iter().find_map(|r| match r {
            Row::Header { title, toggle: Some((id, on)) } => Some((title, id, on)),
            _ => None,
        })
    };
    assert_eq!(toggle(&m), Some(("Thanh dưới".to_owned(), FOOTER_TOGGLE, true)));
    assert_eq!(m.input(PanelInput::Click(FOOTER_TOGGLE)), vec![Action::SaveFooter(false)]);
    assert_eq!(toggle(&m).map(|t| t.2), Some(false));
    assert_eq!(m.input(PanelInput::Click(FOOTER_TOGGLE)), vec![Action::SaveFooter(true)]);
    // Lưu ngay, không bật nút Hoàn tác.
    assert!(!m.dirty());
    assert!(m.on_close().is_empty());
    assert_eq!(toggle(&CustomizeModel::new(saved()).with_footer(false)).map(|t| t.2), Some(false));
}

#[test]
fn clock_date_toggle_and_page_order_save_prefs() {
    use windypill_core::panel::customize::{CLOCK_DATE_TOGGLE, PAGE_UP_BASE};
    use windypill_core::panel::dashboard::{PageKind, UiPrefs};
    let mut m = CustomizeModel::new(saved());
    let a = m.input(PanelInput::Click(CLOCK_DATE_TOGGLE));
    let Some(Action::SavePrefs(p)) = a.first() else { panic!("{a:?}") };
    assert!(p.clock_date);
    // Mặc định Tiện ích, Nhạc, Thông báo: nút Lên của hàng đầu không làm gì, hàng 2 (Nhạc) lên trước Tiện ích.
    assert!(m.input(PanelInput::Click(WidgetId(PAGE_UP_BASE))).is_empty());
    let a = m.input(PanelInput::Click(WidgetId(PAGE_UP_BASE + 1)));
    let Some(Action::SavePrefs(UiPrefs { page_order, .. })) = a.first() else { panic!("{a:?}") };
    assert_eq!(page_order, &vec![PageKind::Apps, PageKind::Music, PageKind::Tiles, PageKind::Notifs, PageKind::Ai]);
}

/// Hoàn tác khi mới kéo thử (chưa thả tay): vẫn phải đưa island về như cũ.
#[test]
fn revert_after_a_preview_restores_the_island() {
    let saved = Appearance::default();
    let mut m = CustomizeModel::new(saved);
    assert!(matches!(m.input(PanelInput::Slide(PILL_WIDTH, 1.0)).as_slice(), [Action::PreviewAppearance(_)]));
    assert_eq!(m.input(PanelInput::Click(REVERT)), vec![Action::SaveAppearance(saved)]);
    assert!(m.input(PanelInput::Click(REVERT)).is_empty());
}

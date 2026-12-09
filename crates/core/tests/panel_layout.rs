use windypill_core::geometry::{dip_to_px, Rect};
use windypill_core::panel::layout::*;
use windypill_core::panel::widgets::*;
use windypill_core::panel::*;

const S: f32 = 1.25;
/// Bề rộng vùng nội dung (px) truyền vào `layout_panel`; lề ngang đã trừ trước (R8).
const W: i32 = 475;

fn item(id: u32) -> Row {
    Row::Item {
        id: WidgetId(id),
        icon: String::new(),
        title: format!("Mạng {id}"),
        subtitle: None,
        trailing: None,
        selected: false,
        enabled: true,
    }
}

fn items(n: u32) -> Vec<Row> {
    (0..n).map(item).collect()
}

#[test]
fn row_heights_at_125() {
    let rows = vec![
        Row::Header { title: "Âm lượng".into(), toggle: None },
        Row::Slider { id: WidgetId(1), icon: (WidgetId(2), String::new()), value: 0.5, label: "50".into() },
        Row::Separator,
        Row::Link { id: WidgetId(3), icon: String::new(), title: "Cài đặt âm thanh".into() },
    ];
    let l = layout_panel(&rows, W, S);
    let h: Vec<i32> = l.rows.iter().map(|r| r.height()).collect();
    assert_eq!(h, vec![45, 45, 11, 45]);
    assert_eq!(l.content_height, 45 + 45 + 11 + 45);
    assert_eq!(l.viewport_height, l.content_height);
    for w in l.rows.windows(2) {
        assert_eq!(w[0].bottom, w[1].top);
    }
}

#[test]
fn viewport_capped() {
    let l = layout_panel(&items(12), W, S);
    assert_eq!(l.viewport_height, dip_to_px(360.0, S));
    assert!(l.content_height > l.viewport_height);
}

#[test]
fn item_trailing_button_wins() {
    let rows = vec![Row::Item {
        id: WidgetId(10),
        icon: String::new(),
        title: "Tai nghe".into(),
        subtitle: Some("Đã ghép đôi".into()),
        trailing: Some(Button { id: WidgetId(11), label: "Nối".into(), enabled: true }),
        selected: false,
        enabled: true,
    }];
    let l = layout_panel(&rows, W, S);
    let b = l.rect_of(WidgetId(11)).expect("button hot");
    let (bx, by) = ((b.left + b.right) / 2, (b.top + b.bottom) / 2);
    assert_eq!(l.hit(bx, by, 0), Some(WidgetId(11)));
    let r = l.rows[0];
    assert_eq!(l.hit(r.left + 2, (r.top + r.bottom) / 2, 0), Some(WidgetId(10)));
}

#[test]
fn disabled_trailing_button_swallows_click() {
    let rows = vec![Row::Item {
        id: WidgetId(10),
        icon: String::new(),
        title: "Nhà".into(),
        subtitle: Some("Đang nối…".into()),
        trailing: Some(Button { id: WidgetId(11), label: "Nối".into(), enabled: false }),
        selected: false,
        enabled: true,
    }];
    let l = layout_panel(&rows, W, S);
    let b = l.rect_of(WidgetId(11)).expect("disabled button still has a hot");
    let hit = l.hit((b.left + b.right) / 2, (b.top + b.bottom) / 2, 0);
    assert_ne!(hit, Some(WidgetId(10)));
    assert_eq!(hit, Some(WidgetId(11)));
}

#[test]
fn disabled_item_not_hot() {
    let rows = vec![Row::Item {
        id: WidgetId(7),
        icon: String::new(),
        title: "Mạng doanh nghiệp".into(),
        subtitle: None,
        trailing: None,
        selected: false,
        enabled: false,
    }];
    let l = layout_panel(&rows, W, S);
    assert!(l.hots.iter().all(|h| h.id != WidgetId(7)));
    let r = l.rows[0];
    assert_eq!(l.hit(r.left + 2, r.top + 2, 0), None);
}

#[test]
fn hit_respects_scroll() {
    let l = layout_panel(&items(12), W, S);
    let scroll = l.clamp_scroll(i32::MAX);
    assert!(scroll > 0);
    let r = l.rows[9];
    assert_eq!(l.hit(r.left + 2, r.top - scroll + 1, scroll), Some(WidgetId(9)));
    // Không cuộn thì cùng điểm đó là hàng 7 (y = 405 - 90 + 1 = 316, 316 / 45 = 7).
    assert_eq!(scroll, 90);
    assert_eq!(l.hit(r.left + 2, r.top - scroll + 1, 0), Some(WidgetId(7)));
}

#[test]
fn clamp_scroll_after_shrink() {
    let big = layout_panel(&items(12), W, S);
    let old = big.clamp_scroll(i32::MAX);
    assert_eq!(old, big.content_height - big.viewport_height);
    let small = layout_panel(&items(3), W, S);
    assert_eq!(small.clamp_scroll(old), 0);
    assert_eq!(small.clamp_scroll(-5), 0);
}

#[test]
fn slider_math() {
    let track = Rect { left: 100, top: 0, right: 300, bottom: 10 };
    assert_eq!(slider_value_at(track, 50), 0.0);
    assert_eq!(slider_value_at(track, 200), 0.5);
    assert_eq!(slider_value_at(track, 400), 1.0);
    assert_eq!(slider_thumb_x(track, 0.25), 150.0);
}

#[test]
fn rows_span_full_content_width() {
    let l = layout_panel(&items(3), W, S);
    assert!(l.rows.iter().all(|r| r.left == 0 && r.right == W), "{:?}", l.rows);
}

#[test]
fn slider_track_inside_hot() {
    let rows = vec![Row::Slider { id: WidgetId(1), icon: (WidgetId(2), String::new()), value: 0.0, label: "0%".into() }];
    let l = layout_panel(&rows, W, S);
    let hot = l.rect_of(WidgetId(1)).unwrap();
    let track = slider_track(hot, S);
    let inset = dip_to_px(SLIDER_TRACK_INSET_DIP, S);
    assert_eq!((track.left, track.right), (hot.left + inset, hot.right - inset));
    assert_eq!((track.top, track.bottom), (hot.top, hot.bottom));
    // Núm ở 0 và 1 nằm trong vùng nhận chuột; bấm đúng chỗ núm cho lại giá trị đó.
    let v = slider_value_at(track, slider_thumb_x(track, 0.25).round() as i32);
    assert!((v - 0.25).abs() <= 1.0 / track.width() as f32, "{v}");
    assert!(slider_thumb_x(track, 0.0) - dip_to_px(7.0, S) as f32 >= hot.left as f32);
    assert!(slider_thumb_x(track, 1.0) + dip_to_px(7.0, S) as f32 <= hot.right as f32);
    // Rãnh suy biến không đảo chiều.
    let tiny = slider_track(Rect { left: 0, top: 0, right: 6, bottom: 10 }, S);
    assert!(tiny.left <= tiny.right);
}

#[test]
fn segmented_equal_widths() {
    let rows = vec![Row::Segmented {
        options: vec![
            (WidgetId(1), "Tiết kiệm".into()),
            (WidgetId(2), "Cân bằng".into()),
            (WidgetId(3), "Hiệu suất".into()),
        ],
        selected: Some(1),
    }];
    let l = layout_panel(&rows, W, S);
    let r: Vec<Rect> = (1..=3).map(|i| l.rect_of(WidgetId(i)).expect("option hot")).collect();
    let (min, max) = (r.iter().map(|r| r.width()).min().unwrap(), r.iter().map(|r| r.width()).max().unwrap());
    assert!(max - min <= 1, "widths {:?}", r);
    // R8: lề ngang đã trừ ở panel_content_rect; layout_panel không thụt thêm.
    assert_eq!(r[0].left, 0);
    assert_eq!(r[2].right, W);
    assert_eq!(r[0].right, r[1].left);
    assert_eq!(r[1].right, r[2].left);
}

#[test]
fn header_slider_input_hots() {
    let rows = vec![
        Row::Header { title: "Wi-Fi".into(), toggle: Some((WidgetId(1), true)) },
        Row::Slider { id: WidgetId(2), icon: (WidgetId(3), String::new()), value: 0.3, label: "30".into() },
        Row::Input {
            id: WidgetId(4),
            placeholder: "Mật khẩu".into(),
            display: String::new(),
            cursor: 0,
            reveal: WidgetId(5),
            submit: Button { id: WidgetId(6), label: "Nối".into(), enabled: true },
        },
    ];
    let l = layout_panel(&rows, W, S);
    let toggle = l.rect_of(WidgetId(1)).unwrap();
    assert_eq!(toggle.width(), dip_to_px(44.0, S));
    assert_eq!(toggle.right, l.rows[0].right);
    let icon = l.rect_of(WidgetId(3)).unwrap();
    let track = l.rect_of(WidgetId(2)).unwrap();
    assert_eq!(icon.left, l.rows[1].left);
    assert_eq!(icon.width(), dip_to_px(36.0, S));
    assert_eq!(track.left, icon.right);
    assert_eq!(track.right, l.rows[1].right - dip_to_px(44.0, S));
    let submit = l.rect_of(WidgetId(6)).unwrap();
    assert_eq!(submit.width(), dip_to_px(64.0, S));
    let eye = l.rect_of(WidgetId(5)).unwrap();
    let field = l.rect_of(WidgetId(4)).unwrap();
    for (id, r) in [(4, field), (5, eye), (6, submit)] {
        assert_eq!(l.hit((r.left + r.right) / 2, (r.top + r.bottom) / 2, 0), Some(WidgetId(id)));
    }
}

#[test]
fn action_debug_redacts_secrets() {
    let a = Action::WifiConnectNew { ssid: b"Nha".to_vec(), auth: WifiAuth::Wpa2Psk, password: Some("hunter2-secret".into()) };
    let s = format!("{:?}", a);
    assert!(!s.contains("hunter2-secret"), "{s}");
    assert!(s.contains("<redacted>"), "{s}");
    assert_eq!(format!("{:?}", Action::SetVolume(0.5)), "SetVolume(0.5)");
}

#[test]
fn panel_input_debug_redacts_text() {
    let s = format!("{:?}", PanelInput::Paste("hunter2-secret".into()));
    assert!(!s.contains("hunter2"), "{s}");
    let s = format!("{:?}", PanelInput::Char('q'));
    assert!(!s.contains('q'), "{s}");
}

fn btn(id: u32, enabled: bool) -> Button {
    Button { id: WidgetId(id), label: format!("Nút {id}"), enabled }
}

#[test]
fn actions_row_splits_buttons_evenly() {
    let rows = vec![
        Row::Sample { pill_dip: (128.0, 26.0), line: (4, 128.0) },
        Row::Actions(vec![btn(1, true), btn(2, false)]),
    ];
    let l = layout_panel(&rows, W, S);
    assert_eq!(l.rows[0].height(), dip_to_px(SAMPLE_DIP, S));
    let r = l.rows[1];
    assert_eq!(r.height(), 45);
    let a = l.rect_of(WidgetId(1)).unwrap();
    let b = l.rect_of(WidgetId(2)).unwrap();
    let gap = dip_to_px(ACTIONS_GAP_DIP, S);
    let inset = dip_to_px(ACTIONS_INSET_DIP, S);
    assert_eq!((a.left, b.right), (0, W));
    assert_eq!(b.left - a.right, gap);
    assert!((a.width() - b.width()).abs() <= 1);
    assert_eq!((a.top, a.bottom), (r.top + inset, r.bottom - inset));
    // Nút tắt vẫn nuốt cú bấm; hàng mẫu không nhận chuột; khe giữa hai nút không trúng gì.
    let mid_y = (r.top + r.bottom) / 2;
    assert_eq!(l.hit(a.left + 1, mid_y, 0), Some(WidgetId(1)));
    assert_eq!(l.hit(b.right - 1, mid_y, 0), Some(WidgetId(2)));
    assert_eq!(l.hit(a.right + gap / 2, mid_y, 0), None);
    assert_eq!(l.hit(a.left + 1, r.top, 0), None, "inset above the buttons");
    assert_eq!(l.hit(W / 2, l.rows[0].top + 5, 0), None);
}

#[test]
fn action_rects_edge_cases() {
    let r = Rect { left: 10, top: 0, right: 110, bottom: 36 };
    assert!(action_rects(r, 0, 1.0).is_empty());
    let one = action_rects(r, 1, 1.0);
    assert_eq!(one, vec![Rect { left: 10, top: 4, right: 110, bottom: 32 }]);
    let three = action_rects(r, 3, 1.0);
    assert_eq!(three.first().unwrap().left, 10);
    assert_eq!(three.last().unwrap().right, 110);
    for w in three.windows(2) {
        assert_eq!(w[1].left - w[0].right, 8);
    }
}
// --- Con lăn trên hàng thanh trượt (Task 8 fix 2) ---

#[test]
fn slider_row_icon_and_track_map_to_slider_wheel() {
    let rows = vec![
        Row::Slider { id: WidgetId(1), icon: (WidgetId(2), String::new()), value: 0.5, label: "50%".into() },
        item(10),
        Row::Separator,
    ];
    let l = layout_panel(&rows, W, S);
    assert_eq!(l.wheel_target(WidgetId(1)), Some(WidgetId(1)), "track");
    assert_eq!(l.wheel_target(WidgetId(2)), Some(WidgetId(1)), "leading icon");
    // Hàng khác: con lăn cuộn bảng như cũ.
    assert_eq!(l.wheel_target(WidgetId(10)), None);
    // Ô số bên phải không phải hot (rơi vào thân bảng → cuộn).
    let r = l.rows[0];
    assert_eq!(l.hit(r.right - 2, r.top + r.height() / 2, 0), None);
}

/// Đường thật của island: toạ độ cửa sổ → `geometry::hit_test` (theo `scale`) → `wheel_target`, ở 100/125/150/200%
/// và bố cục dựng như island (`layout_panel(.., panel_content_rect(shape_panel(0)).width(), scale)`).
#[test]
fn slider_wheel_hit_at_every_scale() {
    use windypill_core::geometry::{hit_test, panel_content_rect, shape_idle, shape_panel, Hit, PillState};
    use windypill_core::panel::volume::{OutputDevice, VolumeModel, MUTE, SLIDER};
    let outs = vec![OutputDevice { id: "a".into(), name: "Loa".into(), is_default: true }];
    let rows = VolumeModel::new(0.3, false, outs).rows();
    for scale in [1.0f32, 1.25, 1.5, 2.0] {
        let layout = layout_panel(&rows, panel_content_rect(shape_panel(0.0), scale).width(), scale);
        let content = panel_content_rect(shape_panel(layout.viewport_height as f32 / scale), scale);
        let at = |x: i32, y: i32| {
            hit_test(
                content.left + x,
                content.top + y,
                PillState::Panel(PanelKind::Volume),
                scale,
                shape_idle(),
                &[],
                3,
                Some((&layout, 0)),
            )
        };
        let wheel = |h: Hit| match h {
            Hit::Panel(id) => layout.wheel_target(id),
            _ => None,
        };
        let row = layout.rows[0];
        let cy = row.top + row.height() / 2;
        let icon = layout.rect_of(MUTE).unwrap();
        let hot = layout.rect_of(SLIDER).unwrap();
        let track = slider_track(hot, scale);
        let knob = slider_thumb_x(track, 0.3) as i32;
        for (what, x) in [("icon", icon.left + icon.width() / 2), ("track", hot.left + hot.width() / 2), ("knob", knob)] {
            assert_eq!(wheel(at(x, cy)), Some(SLIDER), "{what} at scale {scale}");
        }
        // Hàng loa ra và thân bảng: không phải thanh trượt → island cuộn bảng.
        let item_row = layout.rows[2];
        assert_eq!(wheel(at(item_row.left + 40, item_row.top + item_row.height() / 2)), None, "item at {scale}");
        assert_eq!(wheel(at(row.right - 2, cy)), None, "label at {scale}");
    }
}
// --- Dashboard 1b (Task 4): hàng mới, vùng trang ---

/// Bề rộng vùng nội dung dashboard ở 100%: 540 − 2 × 10 DIP.
const DW: i32 = 520;

fn cell(id: u32) -> AppCell {
    AppCell { id: WidgetId(id), icon: id as u64, name: format!("App {id}"), count: 1, active: false, flashing: false, badge: 0 }
}

fn strip(n: u32, more: Option<(WidgetId, usize)>) -> Row {
    Row::AppStrip { apps: (0..n).map(|i| cell(100 + i)).collect(), more }
}

#[test]
fn app_strip_two_rows_capacity() {
    assert_eq!(app_capacity(540.0 - 2.0 * 10.0 - 14.0), 14);
    assert_eq!(app_capacity(70.0), 2);
}

#[test]
fn app_strip_hit_each_cell() {
    let l = layout_panel(&[strip(13, Some((WidgetId(99), 6)))], DW, 1.0);
    // 14 ô (13 app + `⋯ +N`): 7 mỗi hàng, ô 62 × 64, khe 8 → 2 hàng.
    assert_eq!(l.rows[0].height(), 64 + 8 + 64);
    for i in 0..14u32 {
        let (col, row) = ((i % 7) as i32, (i / 7) as i32);
        let (x, y) = (col * 70 + 31, row * 72 + 32);
        let want = if i == 13 { WidgetId(99) } else { WidgetId(100 + i) };
        assert_eq!(l.hit(x, y, 0), Some(want), "cell {i}");
    }
    // Khe giữa hai ô và giữa hai hàng: không trúng.
    assert_eq!(l.hit(65, 10, 0), None);
    assert_eq!(l.hit(10, 67, 0), None);
    // Một hàng khi ít app.
    let l = layout_panel(&[strip(3, None)], DW, 1.0);
    assert_eq!(l.rows[0].height(), 64);
    assert_eq!(l.hit(3 * 70 + 31, 32, 0), None);
}

#[test]
fn tile_grid_five_columns() {
    let tiles = (0..6u32)
        .map(|i| Tile { id: WidgetId(200 + i), icon: String::new(), title: format!("Ô {i}"), subtitle: "…".into(), live: false })
        .collect();
    let l = layout_panel(&[Row::TileGrid { tiles, plus: Some(WidgetId(299)) }], DW, 1.0);
    // 7 ô → 2 hàng, ô cao 72, khe 8.
    assert_eq!(l.rows[0].height(), 72 + 8 + 72);
    let r: Vec<_> = (0..6u32).map(|i| l.rect_of(WidgetId(200 + i)).unwrap()).collect();
    let plus = l.rect_of(WidgetId(299)).unwrap();
    for i in 1..5 {
        assert_eq!(r[i].top, r[0].top);
        assert_eq!(r[i].left, r[i - 1].right + 8, "gap {i}");
        assert_eq!(r[i].height(), 72);
    }
    // Năm cột vừa vùng trang (trừ cột chấm 14 DIP).
    assert!(r[4].right <= DW - 14 && r[4].right >= DW - 14 - 2);
    assert_eq!((r[5].left, r[5].top), (r[0].left, r[0].bottom + 8));
    assert_eq!((plus.left, plus.top), (r[1].left, r[5].top));
    assert_eq!(l.hit(r[3].left + 5, r[3].top + 5, 0), Some(WidgetId(203)));
}

fn footer() -> Row {
    Row::Footer {
        left: vec![(WidgetId(1), String::new(), "Cài đặt"), (WidgetId(2), String::new(), "App chạy nền"), (WidgetId(3), String::new(), "Nguồn")],
        right: vec![(WidgetId(4), String::new(), "Start")],
    }
}

#[test]
fn footer_hits_left_and_right() {
    let l = layout_panel(&[footer()], DW, 1.0);
    let row = l.rows[0];
    assert_eq!(row.height(), 30);
    let y = row.top + 15;
    let left: Vec<_> = (1..=3).map(|i| l.rect_of(WidgetId(i)).unwrap()).collect();
    assert_eq!(left[0].left, 0);
    assert!(left[0].right <= left[1].left && left[1].right <= left[2].left);
    assert_eq!(l.hit(left[0].left + 3, y, 0), Some(WidgetId(1)));
    assert_eq!(l.hit(left[1].left + 3, y, 0), Some(WidgetId(2)));
    assert_eq!(l.hit(left[2].left + 3, y, 0), Some(WidgetId(3)));
    assert_eq!(l.rect_of(WidgetId(4)).unwrap().right, DW);
    assert_eq!(l.hit(DW - 3, y, 0), Some(WidgetId(4)));
    assert_eq!(l.hit(DW / 2, y, 0), None);
}

#[test]
fn page_area_excludes_footer() {
    let search = Row::Search { id: WidgetId(50), placeholder: "Tìm".into(), display: String::new(), cursor: 0, focused: true };
    let result = Row::Result { id: WidgetId(51), icon: None, title: "Notepad".into(), secondary: "App".into(), selected: true };
    let l = layout_panel(&[search, strip(3, None), result, footer()], DW, 1.0);
    let h: Vec<i32> = l.rows.iter().map(|r| r.height()).collect();
    // Hàng tìm 40 = ô 28 + 2×4 lề + 4 khe dưới (gấp đôi khe trước đây).
    assert_eq!(h, vec![40, 64, 36, 30]);
    assert_eq!(l.page_area(), Rect { left: 0, top: 0, right: DW, bottom: 40 + 64 + 36 });
    assert_eq!(l.page_area().bottom, l.rows[3].top);
    assert_eq!(l.hit(10, 18, 0), Some(WidgetId(50)));
    assert_eq!(l.hit(10, 104 + 18, 0), Some(WidgetId(51)));
    // Cột chấm mép phải vùng trang không thuộc hàng nào.
    assert_eq!(l.hit(DW - 5, 18, 0), None);
    // Không có footer: vùng trang là mọi hàng.
    let l = layout_panel(&[strip(3, None)], DW, 1.0);
    assert_eq!(l.page_area(), Rect { left: 0, top: 0, right: DW, bottom: 64 });
}

#[test]
fn header_action_button_is_small_and_at_right_corner() {
    let btn = Button { id: WidgetId(7), label: "Xoá tất cả".into(), enabled: true };
    let l = layout_panel(&[Row::HeaderAction { title: "Thông báo".into(), button: btn }], DW, 1.0);
    let r = l.rect_of(WidgetId(7)).unwrap();
    assert_eq!(r.width(), 76);
    assert_eq!(r.right, DW - 6);
    assert!(r.height() < l.rows[0].height());
    assert_eq!(l.hit(r.left + 3, l.rows[0].height() / 2, 0), Some(WidgetId(7)));
    assert_eq!(l.hit(10, l.rows[0].height() / 2, 0), None);
}

#[test]
fn footer_pinned_while_page_scrolls() {
    // 20 hàng 36 + footer 30 = 750; khung nhìn 200 → vùng trang 170, footer ghim ở 170..200.
    let mut rows = items(20);
    rows.push(footer());
    let l = layout_panel_with(&rows, DW, 1.0, 0, 200);
    assert_eq!((l.content_height, l.viewport_height), (750, 200));
    assert_eq!(l.page_viewport_height(), 170);
    assert_eq!(l.clamp_scroll(10_000), 750 - 200);
    for scroll in [0, 100, 550] {
        // Footer luôn ở đáy khung nhìn, không cuộn theo trang.
        assert_eq!(l.hit(3, 185, scroll), Some(WidgetId(1)), "settings at scroll {scroll}");
        assert_eq!(l.hit(DW - 3, 185, scroll), Some(WidgetId(4)), "start at scroll {scroll}");
        // Khoảng trống giữa hai nhóm nút của footer: không lọt xuống hàng trang bên dưới.
        assert_eq!(l.hit(DW / 2, 185, scroll), None, "gap at scroll {scroll}");
        // Vùng trang: hàng theo cuộn, không bao giờ trúng nút footer.
        assert_eq!(l.hit(10, 10, scroll), Some(WidgetId((scroll as u32 + 10) / 36)), "page at scroll {scroll}");
        assert_eq!(l.hit(3, 169, scroll), Some(WidgetId((scroll as u32 + 169) / 36)));
    }
    // Vẽ: footer dịch lên đúng chỗ ghim.
    assert_eq!(l.footer_scroll(), 720 - 170);
    // Không có footer: không ghim.
    let l = layout_panel_with(&items(20), DW, 1.0, 0, 200);
    assert_eq!((l.page_viewport_height(), l.footer_scroll()), (200, 0));
}

#[test]
fn footer_pinned_without_overflow_matches_old_layout() {
    // Đủ chỗ: ghim trùng vị trí tự nhiên (khung nhìn = nội dung).
    let l = layout_panel_with(&[strip(3, None), footer()], DW, 1.0, 0, 1000);
    assert_eq!(l.page_viewport_height(), 64);
    assert_eq!(l.footer_scroll(), 0);
    assert_eq!(l.hit(3, 64 + 15, 0), Some(WidgetId(1)));
}

#[test]
fn tray_at_ignores_pinned_footer_zone() {
    let rows = [Row::TrayGrid, footer()];
    let l = layout_panel_with(&rows, DW, 1.0, 40, 100);
    let cell = tray_grid_cell(l.rows[0], 0, 1.0);
    assert_eq!(l.tray_at(cell.left + 2, cell.top + 2, 0, 40, 1.0), Some(0));
    // y = 80 nằm trong vùng footer ghim (70..100): không phải ô khay dù đang cuộn tới đó.
    assert_eq!(l.tray_at(cell.left + 2, 80, 0, 40, 1.0), None);
    assert_eq!(l.tray_at(cell.left + 2, 80, 500, 40, 1.0), None);
}

#[test]
fn tray_grid_height_follows_count() {
    let l = layout_panel_with(&[Row::TrayGrid, footer()], DW, 1.0, 0, 1000);
    let one = l.rows[0].height();
    assert!(one > 0);
    let cols = tray_grid_cols(DW, 1.0);
    let l = layout_panel_with(&[Row::TrayGrid, footer()], DW, 1.0, cols + 1, 1000);
    assert_eq!(l.rows[0].height(), 2 * one);
    // Khay không có hot widget: geometry trả `Hit::TrayIcon`.
    assert_eq!(l.hit(5, 5, 0), None);
    assert_eq!(l.tray_at(tray_grid_cell(l.rows[0], cols, 1.0).left + 2, one + 2, 0, cols + 1, 1.0), Some(cols));
    // Khung nhìn theo trần truyền vào.
    let l = layout_panel_with(&[Row::TrayGrid, footer()], DW, 1.0, 0, 20);
    assert_eq!(l.viewport_height, 20);
    // Trần thấp hơn cả footer: vùng trang 0, không âm.
    assert_eq!(l.page_viewport_height(), 0);
}

#[test]
fn dashboard_notification_rows_leave_the_dots_column_alone() {
    let btn = Button { id: WidgetId(7), label: "Xoá tất cả".into(), enabled: true };
    let mut rows = vec![Row::HeaderAction { title: "Thông báo".into(), button: btn }];
    rows.extend(items(2));
    let l = layout_dashboard(&rows, DW, 1.0, 0, 1000);
    let dots_x = DW - 5;
    for (i, r) in l.rows.iter().enumerate() {
        assert!(r.right <= DW - 14, "row {i} must stop before the dots column");
        assert_eq!(l.hit(dots_x, (r.top + r.bottom) / 2, 0), None, "row {i}");
    }
    let b = l.rect_of(WidgetId(7)).unwrap();
    assert_eq!(l.hit((b.left + b.right) / 2, (b.top + b.bottom) / 2, 0), Some(WidgetId(7)));
}

/// Màn kết quả: ô tìm ghim đỉnh, tiêu đề nhóm, `n` kết quả (id 100..), footer ghim đáy.
fn results(query: &str, n: u32, selected: u32) -> Vec<Row> {
    let mut rows = vec![
        Row::Search { id: WidgetId(1), placeholder: String::new(), display: query.into(), cursor: 0, focused: true },
        Row::Header { title: "App".into(), toggle: None },
    ];
    rows.extend((0..n).map(|i| Row::Result {
        id: WidgetId(100 + i),
        icon: None,
        title: format!("{query} {i}"),
        secondary: String::new(),
        selected: i == selected,
    }));
    rows.push(footer());
    rows
}

fn selected_is_visible(rows: &[Row], l: &PanelLayout, scroll: i32) -> bool {
    let i = rows.iter().position(|r| matches!(r, Row::Result { selected: true, .. })).unwrap();
    l.rows[i].top - scroll >= l.header_bottom().unwrap() && l.rows[i].bottom - scroll <= l.page_viewport_height()
}

#[test]
fn selected_result_is_always_scrolled_into_view() {
    for scale in [1.0, 1.25, 1.5] {
        let lay = |rows: &[Row]| layout_dashboard(rows, 600, scale, 0, dip_to_px(320.0, scale));
        let mut rows = results("a", 20, 0);
        let mut scroll = 0;
        // Đi xuống hết rồi đi lên lại.
        for sel in (1..20).chain((0..19).rev()) {
            let next = results("a", 20, sel);
            scroll = follow_selection((&rows, &lay(&rows)), (&next, &lay(&next)), scroll);
            assert!(selected_is_visible(&next, &lay(&next), scroll), "scale {scale} sel {sel} scroll {scroll}");
            rows = next;
        }
        assert_eq!(scroll, 0, "về dòng đầu thì thấy lại cả tiêu đề nhóm");
    }
}

#[test]
fn typing_starts_at_the_top_but_late_results_keep_the_users_scroll() {
    let lay = |rows: &[Row]| layout_dashboard(rows, 600, 1.0, 0, 320);
    let old = results("a", 20, 0);
    let typed = results("ab", 20, 0);
    assert_eq!(follow_selection((&old, &lay(&old)), (&typed, &lay(&typed)), 150), 0);
    // Người dùng lăn xuống xem; kết quả file về thêm ở cuối: giữ chỗ đang xem.
    let more = results("a", 25, 0);
    assert_eq!(follow_selection((&old, &lay(&old)), (&more, &lay(&more)), 150), 150);
    // Từ trang đang cuộn sang kết quả, và từ kết quả về trang: từ đầu.
    let mut page = vec![Row::Search { id: WidgetId(1), placeholder: String::new(), display: String::new(), cursor: 0, focused: true }];
    page.extend(items(20));
    assert_eq!(follow_selection((&page, &lay(&page)), (&old, &lay(&old)), 200), 0);
    assert_eq!(follow_selection((&old, &lay(&old)), (&page, &lay(&page)), 150), 0);
    // Không phải màn kết quả: chỉ kẹp như cũ.
    assert_eq!(follow_selection((&page, &lay(&page)), (&page, &lay(&page)), 200), 200);
}

use windypill_core::geometry::{dip_to_px, Rect};
use windypill_core::panel::layout::*;
use windypill_core::panel::widgets::*;
use windypill_core::panel::*;

const S: f32 = 1.25;
const W: i32 = 475; // 380 DIP ở 125%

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
    let pad = dip_to_px(PANEL_SIDE_PAD_DIP, S);
    assert_eq!(r[0].left, pad);
    assert_eq!(r[2].right, W - pad);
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
    let b = Action::BtPairRespond { accept: true, pin: Some("918273".into()) };
    let s = format!("{:?}", b);
    assert!(!s.contains("918273"), "{s}");
    assert!(s.contains("accept: true"), "{s}");
    assert!(format!("{:?}", Action::BtPairRespond { accept: false, pin: None }).contains("None"));
    assert_eq!(format!("{:?}", Action::SetVolume(0.5)), "SetVolume(0.5)");
}

#[test]
fn panel_input_debug_redacts_text() {
    let s = format!("{:?}", PanelInput::Paste("hunter2-secret".into()));
    assert!(!s.contains("hunter2"), "{s}");
    let s = format!("{:?}", PanelInput::Char('q'));
    assert!(!s.contains('q'), "{s}");
}

use windypill_core::glyphs::volume_svg;
use windypill_core::panel::volume::{
    output_id, wheel_level, OutputDevice, VolumeModel, MUTE, SETTINGS, SETTINGS_URI, SLIDER, TAG_MASTER, TAG_SWITCH,
};
use windypill_core::panel::widgets::{Row, Tone};
use windypill_core::panel::{Action, PanelInput, PanelKind, PanelModel};

fn speakers() -> Vec<OutputDevice> {
    vec![
        OutputDevice { id: "{realtek}".into(), name: "Loa Realtek".into(), is_default: true },
        OutputDevice { id: "{wh1000}".into(), name: "Tai nghe WH-1000XM4".into(), is_default: false },
    ]
}

fn item(rows: &[Row], title: &str) -> Row {
    rows.iter().find(|r| matches!(r, Row::Item { title: t, .. } if t == title)).cloned().unwrap()
}

#[test]
fn rows_shape() {
    let m = VolumeModel::new(0.62, false, speakers());
    assert_eq!(m.kind(), PanelKind::Volume);
    let rows = m.rows();
    assert_eq!(rows.len(), 6, "{rows:?}");
    match &rows[0] {
        Row::Slider { id, icon, value, label } => {
            assert_eq!(*id, SLIDER);
            assert_eq!(icon.0, MUTE);
            assert_eq!(icon.1, volume_svg(0.62, false));
            assert!((value - 0.62).abs() < 1e-6);
            assert_eq!(label, "62%");
        }
        r => panic!("expected slider, got {r:?}"),
    }
    assert_eq!(rows[1], Row::Header { title: "Loa ra".into(), toggle: None });
    match (&rows[2], &rows[3]) {
        (
            Row::Item { id: a, title: ta, selected: sa, enabled: ea, trailing: None, .. },
            Row::Item { id: b, title: tb, selected: sb, enabled: eb, trailing: None, .. },
        ) => {
            assert_eq!((ta.as_str(), *sa, *ea, *a), ("Loa Realtek", true, true, output_id(0)));
            assert_eq!((tb.as_str(), *sb, *eb, *b), ("Tai nghe WH-1000XM4", false, true, output_id(1)));
        }
        r => panic!("expected two items, got {r:?}"),
    }
    assert_eq!(rows[4], Row::Separator);
    assert!(matches!(&rows[5], Row::Link { id, title, .. } if *id == SETTINGS && title == "Cài đặt âm thanh"));
}

#[test]
fn slide_sets_volume() {
    let mut m = VolumeModel::new(0.62, false, speakers());
    assert_eq!(m.input(PanelInput::Slide(SLIDER, 0.4)), vec![Action::SetVolume(0.4)]);
    assert!(matches!(&m.rows()[0], Row::Slider { label, .. } if label == "40%"), "slider follows the drag");

    let mut m = VolumeModel::new(0.62, true, speakers());
    assert_eq!(m.input(PanelInput::Slide(SLIDER, 0.4)), vec![Action::SetMute(false), Action::SetVolume(0.4)]);
    // Đã bỏ tắt tiếng: lần kéo sau chỉ đặt mức.
    assert_eq!(m.input(PanelInput::Slide(SLIDER, 0.5)), vec![Action::SetVolume(0.5)]);
    // Kẹp ngoài 0..=1, bỏ NaN, không phát lại khi không đổi.
    assert_eq!(m.input(PanelInput::Slide(SLIDER, 1.7)), vec![Action::SetVolume(1.0)]);
    assert_eq!(m.input(PanelInput::Slide(SLIDER, 1.0)), vec![]);
    assert_eq!(m.input(PanelInput::Slide(SLIDER, f32::NAN)), vec![]);
    assert_eq!(m.input(PanelInput::Slide(SLIDER, -3.0)), vec![Action::SetVolume(0.0)]);
}

#[test]
fn mute_icon_toggles() {
    let mut m = VolumeModel::new(0.3, false, speakers());
    assert_eq!(m.input(PanelInput::Click(MUTE)), vec![Action::SetMute(true)]);
    assert!(matches!(&m.rows()[0], Row::Slider { icon, .. } if icon.1 == volume_svg(0.3, true)));
    assert_eq!(m.input(PanelInput::Click(MUTE)), vec![Action::SetMute(false)]);
}

#[test]
fn pick_output() {
    let mut m = VolumeModel::new(0.5, false, speakers());
    assert_eq!(m.input(PanelInput::Click(output_id(1))), vec![Action::SetDefaultOutput("{wh1000}".into())]);
    // Chọn ngay (lạc quan) tới khi danh sách thật về.
    let rows = m.rows();
    assert!(matches!(item(&rows, "Tai nghe WH-1000XM4"), Row::Item { selected: true, .. }));
    assert!(matches!(item(&rows, "Loa Realtek"), Row::Item { selected: false, .. }));
    // Bấm loa đang mặc định: không làm gì.
    assert_eq!(m.input(PanelInput::Click(output_id(1))), vec![]);
    // id lạ (danh sách vừa ngắn lại).
    assert_eq!(m.input(PanelInput::Click(output_id(7))), vec![]);
}

#[test]
fn no_outputs_hides_section() {
    let m = VolumeModel::new(0.5, false, Vec::new());
    let rows = m.rows();
    assert!(!rows.iter().any(|r| matches!(r, Row::Header { .. })), "{rows:?}");
    assert!(!rows.iter().any(|r| matches!(r, Row::Item { .. })));
    assert!(matches!(rows[0], Row::Slider { .. }));
    assert!(matches!(rows.last(), Some(Row::Link { .. })));
}

#[test]
fn settings_link() {
    let mut m = VolumeModel::new(0.5, false, speakers());
    assert_eq!(SETTINGS_URI, "ms-settings:sound");
    assert_eq!(m.input(PanelInput::Click(SETTINGS)), vec![Action::OpenSettings("ms-settings:sound")]);
}

#[test]
fn no_device_shows_status_instead_of_slider() {
    let mut m = VolumeModel::without_master(Vec::new());
    let rows = m.rows();
    assert!(!rows.iter().any(|r| matches!(r, Row::Slider { .. })), "{rows:?}");
    assert!(matches!(&rows[0], Row::Status { tone: Tone::Normal, .. }));
    assert!(matches!(rows.last(), Some(Row::Link { .. })));
    // Không có loa: kéo/bấm tắt tiếng không phát lệnh.
    assert_eq!(m.input(PanelInput::Slide(SLIDER, 0.3)), vec![]);
    assert_eq!(m.input(PanelInput::Click(MUTE)), vec![]);
    // Loa quay lại (callback): thanh trượt hiện lại.
    m.set_master(0.25, false);
    assert!(matches!(&m.rows()[0], Row::Slider { label, .. } if label == "25%"));
}

#[test]
fn posted_updates_master_and_outputs() {
    let mut m = VolumeModel::new(0.5, false, speakers());
    // Phím âm lượng của bàn phím (callback đã chuyển về luồng island).
    assert!(m.posted(TAG_MASTER, Box::new((0.8f32, true))).is_empty());
    assert!(matches!(&m.rows()[0], Row::Slider { label, icon, .. } if label == "80%" && icon.1 == volume_svg(0.8, true)));
    // Giá trị lạ từ hệ thống bị kẹp.
    m.posted(TAG_MASTER, Box::new((1.5f32, false)));
    assert!(matches!(&m.rows()[0], Row::Slider { label, .. } if label == "100%"));
    // Payload sai kiểu / tag lạ: bỏ qua.
    m.posted(TAG_MASTER, Box::new(3u8));
    m.posted(999, Box::new((0.1f32, false)));
    assert!(matches!(&m.rows()[0], Row::Slider { label, .. } if label == "100%"));
}

#[test]
fn switch_failure_hides_section() {
    let mut m = VolumeModel::new(0.5, false, speakers());
    m.input(PanelInput::Click(output_id(1)));
    // Đổi loa thành công: danh sách thật về sau (tải lại), model không làm gì.
    m.posted(TAG_SWITCH, Box::new(Ok::<(), String>(())));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Header { .. })));
    // IPolicyConfig lỗi: ẩn phần chọn loa.
    m.posted(TAG_SWITCH, Box::new(Err::<(), String>("E_NOINTERFACE".into())));
    assert!(!m.rows().iter().any(|r| matches!(r, Row::Header { .. } | Row::Item { .. })));

    let mut m = VolumeModel::new(0.5, false, speakers());
    m.worker_failed(TAG_SWITCH);
    assert!(!m.rows().iter().any(|r| matches!(r, Row::Item { .. })));
    // Tag khác hỏng: không đụng danh sách.
    let mut m = VolumeModel::new(0.5, false, speakers());
    m.worker_failed(12345);
    assert!(m.rows().iter().any(|r| matches!(r, Row::Item { .. })));
}

#[test]
fn set_outputs_replaces_list() {
    let mut m = VolumeModel::new(0.5, false, speakers());
    m.set_outputs(vec![OutputDevice { id: "a".into(), name: "A".into(), is_default: true }]);
    let items = m.rows().iter().filter(|r| matches!(r, Row::Item { .. })).count();
    assert_eq!(items, 1);
}

#[test]
fn wheel_steps_two_percent_per_notch() {
    assert!((wheel_level(0.5, 120) - 0.52).abs() < 1e-6);
    assert!((wheel_level(0.5, -240) - 0.46).abs() < 1e-6);
    assert!((wheel_level(0.99, 120) - 1.0).abs() < 1e-6);
    assert!((wheel_level(0.01, -120) - 0.0).abs() < 1e-6);
    // Touchpad: nửa nấc → 1%.
    assert!((wheel_level(0.5, 60) - 0.51).abs() < 1e-6);
    // Delta nhỏ (touchpad, bánh xe quay tự do) không bị làm tròn mất: 4 × 30 = một nấc.
    let mut level = 0.5;
    for _ in 0..4 {
        let next = wheel_level(level, 30);
        assert!(next > level, "delta 30 must move the level");
        level = next;
    }
    assert!((level - 0.52).abs() < 1e-5, "{level}");
    let mut level = 0.5;
    for _ in 0..3 {
        level = wheel_level(level, -8);
    }
    assert!(level < 0.5);
    // Mức lạ từ hệ thống.
    assert_eq!(wheel_level(f32::NAN, 120), 0.02);
    assert_eq!(wheel_level(3.0, -120), 0.98);
}

// --- Con lăn trên hàng thanh trượt (Task 8 fix 2) ---

#[test]
fn wheel_on_slider_or_icon_steps_volume() {
    let mut m = VolumeModel::new(0.5, false, speakers());
    assert_eq!(m.input(PanelInput::Wheel(SLIDER, 120)), vec![Action::SetVolume(0.52)]);
    let a = m.input(PanelInput::Wheel(MUTE, -240));
    assert!(matches!(a.as_slice(), [Action::SetVolume(v)] if (v - 0.48).abs() < 1e-5), "{a:?}");
    assert!(matches!(&m.rows()[0], Row::Slider { label, .. } if label == "48%"));
    // Touchpad: delta nhỏ vẫn đổi mức (không làm tròn mất).
    let a = m.input(PanelInput::Wheel(SLIDER, 30));
    assert!(matches!(a.as_slice(), [Action::SetVolume(v)] if (v - 0.485).abs() < 1e-5), "{a:?}");
    // Kịch trần: không phát lệnh.
    let mut m = VolumeModel::new(1.0, false, speakers());
    assert_eq!(m.input(PanelInput::Wheel(SLIDER, 120)), vec![]);
    // Widget khác: bỏ qua.
    assert_eq!(m.input(PanelInput::Wheel(SETTINGS, 120)), vec![]);
}

#[test]
fn wheel_up_while_muted_unmutes_like_drag() {
    let mut m = VolumeModel::new(0.5, true, speakers());
    let a = m.input(PanelInput::Wheel(SLIDER, 120));
    assert_eq!(a, vec![Action::SetMute(false), Action::SetVolume(0.52)]);
    assert!(matches!(&m.rows()[0], Row::Slider { icon, .. } if icon.1 == volume_svg(0.52, false)));
    // Lăn xuống khi tắt tiếng: chỉ đổi mức, vẫn tắt tiếng.
    let mut m = VolumeModel::new(0.5, true, speakers());
    let a = m.input(PanelInput::Wheel(MUTE, -120));
    assert!(matches!(a.as_slice(), [Action::SetVolume(v)] if (v - 0.48).abs() < 1e-5), "{a:?}");
    assert!(matches!(&m.rows()[0], Row::Slider { icon, .. } if icon.1 == volume_svg(0.48, true)));
    // Không có loa: không làm gì.
    let mut m = VolumeModel::without_master(Vec::new());
    assert_eq!(m.input(PanelInput::Wheel(SLIDER, 120)), vec![]);
}
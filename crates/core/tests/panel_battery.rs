use windypill_core::panel::battery::{
    format_remaining, BatteryModel, ModeState, PowerInfo, PowerSnapshot, BALANCED, PERFORMANCE, SAVER, SAVER_LINK,
    SETTINGS, SETTINGS_URI, TAG_MODE, TAG_STATE,
};
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelKind, PanelModel, PowerMode};

fn on_battery() -> PowerInfo {
    PowerInfo { percent: 78, on_ac: false, seconds_left: Some(11400), saver_on: false }
}

fn segmented(rows: &[Row]) -> Option<(Vec<String>, Option<usize>)> {
    rows.iter().find_map(|r| match r {
        Row::Segmented { options, selected } => Some((options.iter().map(|o| o.1.clone()).collect(), *selected)),
        _ => None,
    })
}

fn caption(rows: &[Row]) -> String {
    match &rows[0] {
        Row::BigValue { caption, .. } => caption.clone(),
        r => panic!("{r:?}"),
    }
}

fn links(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter_map(|r| match r {
            Row::Link { title, .. } => Some(title.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn guid_round_trip() {
    for m in [PowerMode::Saver, PowerMode::Balanced, PowerMode::Performance] {
        assert_eq!(PowerMode::from_guid(&m.guid().to_lowercase()), Some(m));
        assert_eq!(PowerMode::from_guid(m.guid()), Some(m));
    }
    assert_eq!(PowerMode::Saver.guid(), "961CC777-2547-4F9D-8174-7D86181B8A7A");
    assert_eq!(PowerMode::Balanced.guid(), "00000000-0000-0000-0000-000000000000");
    assert_eq!(PowerMode::Performance.guid(), "DED574B5-45A0-4F42-8737-46345C09C238");
    assert_eq!(PowerMode::from_guid("3af9b8d9-7c97-431d-ad78-34a8bfea439f"), None);
    assert_eq!(PowerMode::from_guid(""), None);
}

#[test]
fn remaining_text() {
    assert_eq!(format_remaining(11400), "còn ~3 giờ 10 phút");
    assert_eq!(format_remaining(2400), "còn ~40 phút");
    assert_eq!(format_remaining(7200), "còn ~2 giờ");
    assert_eq!(format_remaining(10), "còn ~1 phút");
}

#[test]
fn rows_on_battery() {
    let m = BatteryModel::new(on_battery(), ModeState::Mode(PowerMode::Balanced));
    assert_eq!(m.kind(), PanelKind::Battery);
    let rows = m.rows();
    assert_eq!(
        rows[0],
        Row::BigValue { value: "78%".into(), caption: "Đang dùng pin · còn ~3 giờ 10 phút".into() }
    );
    let (labels, selected) = segmented(&rows).expect("mode picker");
    assert_eq!(labels, vec!["Tiết kiệm", "Cân bằng", "Hiệu suất"]);
    assert_eq!(selected, Some(1));
    match &rows[1] {
        Row::Segmented { options, .. } => {
            assert_eq!(options.iter().map(|o| o.0).collect::<Vec<_>>(), vec![SAVER, BALANCED, PERFORMANCE])
        }
        r => panic!("{r:?}"),
    }
    assert_eq!(links(&rows), vec!["Trình tiết kiệm pin: Tắt", "Cài đặt pin"]);
    for (mode, i) in [(PowerMode::Saver, 0), (PowerMode::Performance, 2)] {
        let m = BatteryModel::new(on_battery(), ModeState::Mode(mode));
        assert_eq!(segmented(&m.rows()).unwrap().1, Some(i));
    }
    // Không rõ thời gian còn lại; Trình tiết kiệm pin đang bật.
    let info = PowerInfo { seconds_left: None, saver_on: true, ..on_battery() };
    let rows = BatteryModel::new(info, ModeState::Mode(PowerMode::Saver)).rows();
    assert_eq!(caption(&rows), "Đang dùng pin");
    assert_eq!(links(&rows)[0], "Trình tiết kiệm pin: Bật");
}

#[test]
fn rows_on_ac() {
    let charging = PowerInfo { percent: 64, on_ac: true, seconds_left: None, saver_on: false };
    assert_eq!(caption(&BatteryModel::new(charging, ModeState::Mode(PowerMode::Balanced)).rows()), "Đang sạc");
    let full = PowerInfo { percent: 100, ..charging };
    let rows = BatteryModel::new(full, ModeState::Mode(PowerMode::Balanced)).rows();
    assert_eq!(caption(&rows), "Đã sạc đầy");
    assert!(matches!(&rows[0], Row::BigValue { value, .. } if value == "100%"));
}

#[test]
fn other_scheme_hides_modes() {
    let m = BatteryModel::new(on_battery(), ModeState::OtherScheme("High performance".into()));
    let rows = m.rows();
    assert!(segmented(&rows).is_none(), "{rows:?}");
    assert!(
        rows.iter().any(|r| matches!(r, Row::Status { text, .. } if text.contains("High performance"))),
        "{rows:?}"
    );
    // Không đọc được chế độ (thiếu hàm của powrprof): ẩn phần chọn.
    let rows = BatteryModel::new(on_battery(), ModeState::Unavailable).rows();
    assert!(segmented(&rows).is_none(), "{rows:?}");
    assert_eq!(links(&rows), vec!["Trình tiết kiệm pin: Tắt", "Cài đặt pin"]);
}

#[test]
fn pick_mode() {
    let mut m = BatteryModel::new(on_battery(), ModeState::Mode(PowerMode::Balanced));
    assert_eq!(m.input(PanelInput::Click(PERFORMANCE)), vec![Action::SetPowerMode(PowerMode::Performance)]);
    // Chọn ngay (lạc quan): bấm lại mục đang chọn không phát gì.
    assert_eq!(segmented(&m.rows()).unwrap().1, Some(2));
    assert_eq!(m.input(PanelInput::Click(PERFORMANCE)), vec![]);
    let mut m = BatteryModel::new(on_battery(), ModeState::Mode(PowerMode::Balanced));
    assert_eq!(m.input(PanelInput::Click(BALANCED)), vec![]);
    // Không có phần chọn: bấm id của nó không phát gì.
    let mut m = BatteryModel::new(on_battery(), ModeState::OtherScheme("X".into()));
    assert_eq!(m.input(PanelInput::Click(SAVER)), vec![]);
}

#[test]
fn saver_link_and_settings() {
    let mut m = BatteryModel::new(on_battery(), ModeState::Mode(PowerMode::Balanced));
    assert_eq!(SETTINGS_URI, "ms-settings:batterysaver");
    assert_eq!(m.input(PanelInput::Click(SAVER_LINK)), vec![Action::OpenSettings("ms-settings:batterysaver")]);
    assert_eq!(m.input(PanelInput::Click(SETTINGS)), vec![Action::OpenSettings("ms-settings:batterysaver")]);
}

#[test]
fn posted_mode_shows_what_windows_accepted() {
    let mut m = BatteryModel::new(on_battery(), ModeState::Mode(PowerMode::Balanced));
    m.input(PanelInput::Click(PERFORMANCE));
    // Windows không nhận: đọc lại vẫn là Cân bằng.
    assert_eq!(m.posted(TAG_MODE, Box::new(ModeState::Mode(PowerMode::Balanced))), vec![]);
    assert_eq!(segmented(&m.rows()).unwrap().1, Some(1));
    // Payload sai kiểu: bỏ qua.
    m.posted(TAG_MODE, Box::new(5u8));
    assert_eq!(segmented(&m.rows()).unwrap().1, Some(1));
    // Việc đổi chế độ hỏng: không biết chế độ thật → ẩn phần chọn.
    m.worker_failed(TAG_MODE);
    assert!(segmented(&m.rows()).is_none());
}

#[test]
fn posted_state_follows_plug_and_battery_loss() {
    let mut m = BatteryModel::new(on_battery(), ModeState::Mode(PowerMode::Balanced));
    let plugged = PowerInfo { on_ac: true, seconds_left: None, ..on_battery() };
    m.posted(TAG_STATE, Box::new(PowerSnapshot { info: Some(plugged), mode: ModeState::Mode(PowerMode::Performance) }));
    let rows = m.rows();
    assert_eq!(caption(&rows), "Đang sạc");
    assert_eq!(segmented(&rows).unwrap().1, Some(2));
    // Pin biến mất khi bảng đang mở: dòng trạng thái thay cho số phần trăm, vẫn còn hàng Settings.
    m.posted(TAG_STATE, Box::new(PowerSnapshot { info: None, mode: ModeState::Mode(PowerMode::Balanced) }));
    let rows = m.rows();
    assert!(matches!(&rows[0], Row::Status { .. }), "{rows:?}");
    assert!(segmented(&rows).is_none());
    assert_eq!(links(&rows), vec!["Cài đặt pin"]);
    assert!(!m.holds_open());
    assert_eq!(m.focused_input(), None);
}

#[test]
fn quick_mode_clicks_apply_only_the_last_readback() {
    // T9 M1: Performance rồi Saver nhanh; kết quả đọc lại của lệnh cũ không đè lựa chọn mới.
    let mut m = BatteryModel::new(on_battery(), ModeState::Mode(PowerMode::Balanced));
    assert_eq!(m.input(PanelInput::Click(PERFORMANCE)), vec![Action::SetPowerMode(PowerMode::Performance)]);
    assert_eq!(m.input(PanelInput::Click(SAVER)), vec![Action::SetPowerMode(PowerMode::Saver)]);
    m.posted(TAG_MODE, Box::new(ModeState::Mode(PowerMode::Performance)));
    assert_eq!(segmented(&m.rows()).unwrap().1, Some(0), "older readback ignored");
    m.posted(TAG_MODE, Box::new(ModeState::Mode(PowerMode::Saver)));
    assert_eq!(segmented(&m.rows()).unwrap().1, Some(0));
    // Lệnh cũ hỏng khi lệnh mới còn chờ: không ẩn phần chọn; lệnh cuối hỏng thì ẩn.
    m.input(PanelInput::Click(BALANCED));
    m.input(PanelInput::Click(PERFORMANCE));
    m.worker_failed(TAG_MODE);
    assert_eq!(segmented(&m.rows()).unwrap().1, Some(2));
    m.worker_failed(TAG_MODE);
    assert!(segmented(&m.rows()).is_none());
}

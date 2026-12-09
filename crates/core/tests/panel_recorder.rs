use windypill_core::panel::recorder::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelKind, PanelModel};

#[test]
fn file_names_sort_by_time() {
    assert_eq!(file_name((2026, 12, 8), (9, 5, 7)), "ghi-am-2026-12-08-090507.m4a");
}

#[test]
fn idle_panel_has_no_timer_and_asks_to_start() {
    let mut m = RecorderModel::new(RecState::default(), 5_000);
    assert_eq!(m.deadline(), None);
    assert_eq!(m.input(PanelInput::Click(TOGGLE)), vec![Action::Record(true)]);
}

#[test]
fn recording_counts_up_then_shows_the_saved_file() {
    let mut m = RecorderModel::new(RecState { since: Some(1_000), ..Default::default() }, 63_500);
    assert!(m.rows().iter().any(|r| matches!(r, Row::BigValue { value, .. } if value == "01:02")));
    assert_eq!(m.deadline(), Some(64_000));
    assert_eq!(m.input(PanelInput::Click(TOGGLE)), vec![Action::Record(false)]);
    let done = RecState { saved: Some("C:\\r\\ghi-am.m4a".into()), folder: Some("C:\\r".into()), ..Default::default() };
    m.posted(TAG_STATE, Box::new((done, 70_000_u64)));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Item { title, .. } if title == "ghi-am.m4a")));
    assert_eq!(m.input(PanelInput::Click(REVEAL)), vec![Action::OpenPath { path: "C:\\r\\ghi-am.m4a".into(), reveal: true }, Action::Close]);
}

#[test]
fn screen_panel_closes_itself_before_recording_starts() {
    let mut m = RecorderModel::screen(RecState::default(), 0);
    assert_eq!(m.kind(), PanelKind::ScreenRecorder);
    assert_eq!(m.input(PanelInput::Click(TOGGLE)), vec![Action::RecordScreen(true), Action::Close]);
    let mut running = RecorderModel::screen(RecState { since: Some(0), ..Default::default() }, 1_000);
    assert_eq!(running.input(PanelInput::Click(TOGGLE)), vec![Action::RecordScreen(false)]);
    assert_eq!(video_name((2026, 12, 8), (21, 0, 5)), "man-hinh-2026-12-08-210005.mp4");
}

/// Bắt đầu và lưu chạy ở luồng phụ: trong lúc chờ, nút khoá và nói đang làm gì, bấm thêm không gửi lệnh thứ hai.
#[test]
fn busy_locks_the_button_and_says_why() {
    let button = |m: &RecorderModel| {
        m.rows().into_iter().find_map(|r| if let Row::Actions(b) = r { b.into_iter().next() } else { None }).unwrap()
    };
    for (since, label) in [(None, "Đang bắt đầu…"), (Some(0), "Đang lưu…")] {
        for mut m in [
            RecorderModel::new(RecState { since, busy: true, ..Default::default() }, 1_000),
            RecorderModel::screen(RecState { since, busy: true, ..Default::default() }, 1_000),
        ] {
            let b = button(&m);
            assert_eq!((b.label.as_str(), b.enabled), (label, false));
            assert!(m.input(PanelInput::Click(TOGGLE)).is_empty());
        }
    }
}

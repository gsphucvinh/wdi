//! Chữ trên màn hình: chỉ tên, trạng thái và nút (`docs/superpowers/specs/2026-12-09-gon-chu-hover-design.md`).

use windypill_core::appearance::Appearance;
use windypill_core::module::search::{build_results, FileState, WebEngine};
use windypill_core::module::*;
use windypill_core::panel::battery::{BatteryModel, ModeState, PowerInfo};
use windypill_core::panel::bookmarks::BookmarksModel;
use windypill_core::panel::customize::CustomizeModel;
use windypill_core::panel::dashboard::*;
use windypill_core::panel::recorder::{RecState, RecorderModel};
use windypill_core::panel::resize::ResizeModel;
use windypill_core::panel::timer::TimerModel;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};

const QUIET: [ModuleId; 17] = [
    TIMER, AWAKE, TEXTFX, SCREENSHOT, PICKCOLOR, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC,
    CLIPHIST, SHUTDOWN, SHELF, MEDIADL,
];

#[test]
fn a_tile_shows_a_second_line_only_for_a_real_state() {
    let idle = SysSnapshot { clip: ClipState::Ready, ocr_ready: true, ..SysSnapshot::default() };
    for id in QUIET.into_iter().chain([OCR]) {
        assert_eq!(tile(id, &idle).unwrap().subtitle, "", "{}", title(id));
    }
    let on = SysSnapshot { awake: true, clip: ClipState::NoText, shutdown_at: Some((23, 30)), ..SysSnapshot::default() };
    assert_eq!(tile(AWAKE, &on).unwrap().subtitle, "Bật");
    assert_eq!(tile(TEXTFX, &on).unwrap().subtitle, "Không có chữ");
    assert_eq!(tile(SHUTDOWN, &on).unwrap().subtitle, "Tắt lúc 23:30");
}

fn texts(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .flat_map(|r| match r {
            Row::Header { title, .. } => vec![title.clone()],
            Row::HeaderAction { title, button } => vec![title.clone(), button.label.clone()],
            Row::Status { text, .. } => vec![text.clone()],
            Row::Link { title, .. } => vec![title.clone()],
            Row::Item { title, subtitle, .. } => vec![title.clone(), subtitle.clone().unwrap_or_default()],
            Row::Actions(b) => b.iter().map(|b| b.label.clone()).filter(|l| !l.starts_with("<svg")).collect(),
            Row::BigValue { caption, .. } => vec![caption.clone()],
            Row::Search { placeholder, .. } => vec![placeholder.clone()],
            _ => Vec::new(),
        })
        .collect()
}

fn dashboard() -> DashboardModel {
    DashboardModel::new(SysSnapshot::default(), ModuleLayout::default_core(), Vec::new(), true, false, false)
}

#[test]
fn panels_have_no_instructions_dashes_or_full_stops() {
    let mut seen: Vec<String> = Vec::new();
    let mut d = dashboard();
    for _ in 0..5 {
        seen.extend(texts(&d.rows()));
        d.input(PanelInput::Page(1));
    }
    d.posted(TAG_NOTIFS, Box::new(Some(Vec::<Notif>::new())));
    let at = d.page_of(PageKind::Notifs);
    d.input(PanelInput::Page(at));
    seen.extend(texts(&d.rows()));
    let models: Vec<Box<dyn PanelModel>> = vec![
        Box::new(BookmarksModel::new(Some(String::new()), Some("x".into()))),
        Box::new(BookmarksModel::new(None, None)),
        Box::new(CustomizeModel::new(Appearance::default())),
        Box::new(RecorderModel::new(RecState { saved: Some("a.m4a".into()), ..Default::default() }, 0)),
        Box::new(RecorderModel::screen(RecState::default(), 0)),
        Box::new(ResizeModel::new(Vec::new())),
        Box::new(TimerModel::new(Some(60))),
    ];
    seen.extend(models.iter().flat_map(|m| texts(&m.rows())));
    assert!(seen.len() > 40);
    for t in &seen {
        for bad in ["—", "Chạm", "Nhấn", "Settings", "sắp có", "bấm để", "0x"] {
            assert!(!t.contains(bad), "{bad}: {t}");
        }
        assert!(!t.ends_with('.'), "{t}");
    }
    for want in ["Tìm app, file, web", "Chưa có dấu trang", "Chưa copy ảnh", "Vừa lưu", "Bắt đầu", "Huỷ"] {
        assert!(seen.iter().any(|t| t == want), "{want}: {seen:?}");
    }
}

#[test]
fn blocked_notifications_offer_the_windows_switch() {
    let mut d = dashboard();
    d.input(PanelInput::Page(d.page_of(PageKind::Notifs)));
    d.posted(TAG_NOTIFS, Box::new(None::<Vec<Notif>>));
    let rows = d.rows();
    assert!(texts(&rows).contains(&"Windows đang chặn thông báo".to_owned()));
    assert!(rows.iter().any(|r| matches!(r, Row::Link { id, title, .. } if *id == NOTIF_SETTINGS && title == "Bật trong Cài đặt")));
    assert_eq!(
        d.input(PanelInput::Click(NOTIF_SETTINGS)),
        vec![Action::OpenSettings("ms-settings:privacy-notifications"), Action::Close]
    );
}

#[test]
fn other_power_plan_is_named_without_a_how_to() {
    let info = PowerInfo { percent: 80, on_ac: true, seconds_left: None, saver_on: false };
    let m = BatteryModel::new(info, ModeState::OtherScheme("High performance".into()));
    assert!(texts(&m.rows()).contains(&"Gói nguồn: High performance".to_owned()), "{:?}", texts(&m.rows()));
}

/// Tên lệnh bỏ phần trong ngoặc, nhưng gõ tên cũ hay tiếng Anh vẫn ra.
#[test]
fn commands_have_short_names_but_old_words_still_find_them() {
    let s = SysSnapshot { clip: ClipState::Ready, ocr_ready: true, ..SysSnapshot::default() };
    let all: Vec<CommandSpec> = [OCR, RULER, TIMER, TEXTFX].iter().flat_map(|id| commands(*id, &s)).collect();
    assert!(all.iter().all(|c| !c.title.contains('(') && !c.title.contains('·')), "{all:?}");
    for (typed, title) in [
        ("ocr", "Image to text"),
        ("trich chu", "Image to text"),
        ("ruler", "Thước đo"),
        ("pomodoro", "Hẹn giờ 25 phút"),
        ("uppercase", "Viết hoa clipboard"),
        ("lowercase", "Viết thường clipboard"),
    ] {
        let found: Vec<String> = build_results(typed, &[], &[], &all, &FileState::Done(Vec::new()), WebEngine::Google)
            .into_iter()
            .flat_map(|(_, items)| items.into_iter().map(|i| i.title))
            .collect();
        assert!(found.iter().any(|t| t == title), "{typed}: {found:?}");
    }
}
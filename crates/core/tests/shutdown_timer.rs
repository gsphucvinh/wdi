//! Hẹn tắt máy: phần thuần (đọc số phút, lịch còn hạn) và màn chọn trong dashboard. Không gọi lệnh tắt thật.

use windypill_core::module::{cancel_clears_plan, pending_shutdown, shutdown_minutes, ModuleLayout, SysSnapshot, CORE, SHUTDOWN};
use windypill_core::panel::dashboard::{tile_id, DashboardModel, SHUT_30, SHUT_INPUT, SHUT_SET};
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, EditKey, PanelInput, PanelModel};

#[test]
fn minutes_accept_only_one_to_a_day() {
    assert_eq!(shutdown_minutes("30"), Some(30));
    assert_eq!(shutdown_minutes(" 90 "), Some(90));
    assert_eq!(shutdown_minutes("1440"), Some(1440));
    for bad in ["", "0", "abc", "1441", "99999", "-5", "1.5", "99999999999999999999"] {
        assert_eq!(shutdown_minutes(bad), None, "{bad:?}");
    }
}

#[test]
fn schedule_survives_restart_of_the_app_but_not_of_windows() {
    // at, set_at, now, boot (giây Unix), còn cùng phiên đăng nhập
    assert_eq!(pending_shutdown(2000, 1000, 1500, 500, true), Some(2000));
    assert_eq!(pending_shutdown(2000, 1000, 2000, 500, true), None, "đã tới giờ");
    assert_eq!(pending_shutdown(2000, 1000, 1500, 1200, true), None, "máy khởi động lại sau khi đặt");
    // Tắt máy kiểu Fast Startup không đặt lại đồng hồ khởi động, nhưng người dùng đăng nhập phiên mới.
    assert_eq!(pending_shutdown(2000, 1000, 1500, 500, false), None, "phiên đăng nhập khác");
}

fn model(shutdown_at: Option<(u8, u8)>) -> DashboardModel {
    let snapshot = SysSnapshot { shutdown_at, ..SysSnapshot::default() };
    let mut m = DashboardModel::new(snapshot, ModuleLayout::default_core(), Vec::new(), true, false, false);
    m.input(PanelInput::ShowTools);
    m
}

/// (chỉ số ô, phụ đề) của ô Hẹn tắt máy trên lưới đang hiện.
fn shutdown_tile(m: &DashboardModel) -> (usize, String) {
    let rows = m.rows();
    let titles: Vec<(String, String)> = rows
        .iter()
        .find_map(|r| match r {
            Row::Board { cells, .. } => Some(
                cells
                    .iter()
                    .filter_map(|c| match c {
                        windypill_core::panel::widgets::BoardCell::Tool(t) => Some((t.title.clone(), t.subtitle.clone())),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .expect("có lưới");
    let i = titles.iter().position(|t| t.0 == "Hẹn tắt máy").expect("có ô");
    (i, titles[i].1.clone())
}

#[test]
fn shutdown_is_a_core_module() {
    assert!(CORE.contains(&SHUTDOWN));
}

#[test]
fn tile_opens_choices_and_a_preset_schedules() {
    let mut m = model(None);
    let (i, sub) = shutdown_tile(&m);
    assert_eq!(sub, "");
    assert_eq!(m.input(PanelInput::Click(tile_id(i))), vec![]);
    assert_eq!(m.focused_input(), Some(SHUT_INPUT));
    assert_eq!(m.input(PanelInput::Click(SHUT_30)), vec![Action::ScheduleShutdown(Some(30)), Action::Close]);
}

#[test]
fn typed_minutes_schedule_only_when_valid() {
    let mut m = model(None);
    let (i, _) = shutdown_tile(&m);
    m.input(PanelInput::Click(tile_id(i)));
    for c in "abc".chars() {
        m.input(PanelInput::Char(c));
    }
    assert_eq!(m.input(PanelInput::Click(SHUT_SET)), vec![]);
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)), vec![]);
    let mut m = model(None);
    m.input(PanelInput::Click(tile_id(i)));
    for c in "45".chars() {
        m.input(PanelInput::Char(c));
    }
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)), vec![Action::ScheduleShutdown(Some(45)), Action::Close]);
}

#[test]
fn armed_tile_shows_time_and_a_second_click_cancels() {
    let mut m = model(Some((23, 30)));
    let (i, sub) = shutdown_tile(&m);
    assert_eq!(sub, "Tắt lúc 23:30");
    assert_eq!(m.input(PanelInput::Click(tile_id(i))), vec![Action::ScheduleShutdown(None)]);
    assert_eq!(shutdown_tile(&m).1, "");
}

#[test]
fn a_failed_cancel_keeps_the_saved_plan() {
    assert!(cancel_clears_plan(None), "huỷ được");
    assert!(cancel_clears_plan(Some(1116)), "Windows không có lịch nào");
    assert!(!cancel_clears_plan(Some(5)), "bị từ chối: lịch vẫn còn");
}

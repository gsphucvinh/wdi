use windypill_core::panel::calendar::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};

#[test]
fn weekday_and_month_lengths() {
    // 1/12/2026 là Thứ Ba; 1/1/2000 là Thứ Bảy.
    assert_eq!(weekday(2026, 12, 1), 1);
    assert_eq!(weekday(2000, 1, 1), 5);
    assert_eq!(month_len(2024, 2), 29);
    assert_eq!(month_len(2100, 2), 28);
    assert_eq!(month_len(2000, 2), 29);
    assert_eq!(month_len(2026, 11), 30);
}

#[test]
fn december_2026_grid() {
    let cells = month_cells(2026, 12, (2026, 12, 8));
    assert_eq!(cells.len(), 42);
    // Tuần đầu: Thứ Hai là 30/11, Thứ Ba là 1/12.
    assert_eq!((cells[0].day, cells[0].in_month), (30, false));
    assert_eq!((cells[1].day, cells[1].in_month), (1, true));
    assert_eq!(cells.iter().filter(|c| c.in_month).count(), 31);
    let today: Vec<u8> = cells.iter().filter(|c| c.today).map(|c| c.day).collect();
    assert_eq!(today, vec![8]);
    assert!(cells[5].weekend && cells[6].weekend && !cells[4].weekend);
}

#[test]
fn today_marker_only_in_its_month() {
    assert!(month_cells(2027, 1, (2026, 12, 8)).iter().all(|c| !c.today));
}

#[test]
fn month_arithmetic_wraps_years() {
    assert_eq!(shift_month(2026, 12, 1), (2027, 1));
    assert_eq!(shift_month(2027, 1, -1), (2026, 12));
    assert_eq!(shift_month(2200, 12, 1), (2200, 12));
}

#[test]
fn buttons_page_through_months() {
    let mut m = CalendarModel::new(2026, 12, 8);
    m.input(PanelInput::Click(NEXT));
    assert_eq!(m.shown(), (2027, 1));
    m.input(PanelInput::Click(PREV));
    m.input(PanelInput::Click(PREV));
    assert_eq!(m.shown(), (2026, 11));
    m.input(PanelInput::Click(TODAY));
    assert_eq!(m.shown(), (2026, 12));
    assert!(matches!(m.rows()[1], Row::Calendar(ref d) if d.len() == 42));
    assert_eq!(
        m.input(PanelInput::Click(SETTINGS)),
        vec![Action::OpenSettings("ms-settings:dateandtime"), Action::Close]
    );
}

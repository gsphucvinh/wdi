//! Bảng lịch tháng (ô Đồng hồ): tuần bắt đầu Thứ Hai, luôn sáu tuần để bảng không đổi cao khi lật tháng.

use super::widgets::{Button, CalDay, Row};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::glyphs::gear_svg;

pub const PREV: WidgetId = WidgetId(1);
/// Nút tên tháng: về tháng hiện tại.
pub const TODAY: WidgetId = WidgetId(2);
pub const NEXT: WidgetId = WidgetId(3);
pub const SETTINGS: WidgetId = WidgetId(4);

const CELLS: usize = 42;
const YEAR_MIN: i32 = 1900;
const YEAR_MAX: i32 = 2200;

pub fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// Số ngày của tháng (`month` 1..=12).
pub fn month_len(year: i32, month: u8) -> u8 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 31,
    }
}

/// Thứ của ngày, 0 = Thứ Hai … 6 = Chủ nhật (công thức Sakamoto).
pub fn weekday(year: i32, month: u8, day: u8) -> u8 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let sunday0 = (y + y / 4 - y / 100 + y / 400 + T[usize::from(month.max(1) - 1) % 12] + i32::from(day)).rem_euclid(7);
    ((sunday0 + 6) % 7) as u8
}

/// Tháng liền trước (`delta` = -1) hoặc liền sau (+1).
pub fn shift_month(year: i32, month: u8, delta: i32) -> (i32, u8) {
    let n = (year * 12 + i32::from(month) - 1 + delta).clamp(YEAR_MIN * 12, YEAR_MAX * 12 + 11);
    (n.div_euclid(12), n.rem_euclid(12) as u8 + 1)
}

/// 42 ô của tháng, gồm đuôi tháng trước và đầu tháng sau. `today` = (năm, tháng, ngày).
pub fn month_cells(year: i32, month: u8, today: (i32, u8, u8)) -> Vec<CalDay> {
    let lead = usize::from(weekday(year, month, 1));
    let len = usize::from(month_len(year, month));
    let (py, pm) = shift_month(year, month, -1);
    let prev_len = usize::from(month_len(py, pm));
    (0..CELLS)
        .map(|i| {
            let (day, in_month) = if i < lead {
                (prev_len - lead + i + 1, false)
            } else if i < lead + len {
                (i - lead + 1, true)
            } else {
                (i - lead - len + 1, false)
            };
            let day = day as u8;
            CalDay { day, in_month, today: in_month && today == (year, month, day), weekend: i % 7 >= 5 }
        })
        .collect()
}

pub struct CalendarModel {
    today: (i32, u8, u8),
    year: i32,
    month: u8,
}

impl CalendarModel {
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        Self { today: (year, month, day), year, month }
    }

    pub fn shown(&self) -> (i32, u8) {
        (self.year, self.month)
    }

    fn go(&mut self, delta: i32) {
        (self.year, self.month) = shift_month(self.year, self.month, delta);
    }
}

impl PanelModel for CalendarModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Calendar
    }

    fn rows(&self) -> Vec<Row> {
        let button = |id, label: String| Button { id, label, enabled: true };
        vec![
            Row::Actions(vec![
                button(PREV, "‹".to_owned()),
                button(TODAY, format!("Tháng {}, {}", self.month, self.year)),
                button(NEXT, "›".to_owned()),
            ]),
            Row::Calendar(month_cells(self.year, self.month, self.today)),
            Row::Separator,
            Row::Link { id: SETTINGS, icon: gear_svg(), title: "Cài đặt ngày giờ".to_owned() },
        ]
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Click(PREV) => self.go(-1),
            PanelInput::Click(NEXT) => self.go(1),
            PanelInput::Click(TODAY) => (self.year, self.month) = (self.today.0, self.today.1),
            PanelInput::Click(SETTINGS) => return vec![Action::OpenSettings("ms-settings:dateandtime"), Action::Close],
            _ => {}
        }
        Vec::new()
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }
}

//! Bảng lịch sử màu: nút Lấy màu và các màu gần nhất, mỗi màu ba giá trị bấm được để copy.

use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::screen_tools::Rgb;

pub const PICK: WidgetId = WidgetId(1);
const VALUE_BASE: u32 = 100;

/// Id của giá trị `format` (0 HEX, 1 RGB, 2 HSL) ở màu thứ `row`.
pub fn value_id(row: usize, format: usize) -> WidgetId {
    WidgetId(VALUE_BASE + (row * 3 + format) as u32)
}

pub struct ColorsModel {
    items: Vec<Rgb>,
}

impl ColorsModel {
    pub fn new(items: &[Rgb]) -> Self {
        Self { items: items.to_vec() }
    }

    fn values(c: Rgb) -> [String; 3] {
        [c.hex(), c.rgb(), c.hsl()]
    }
}

impl PanelModel for ColorsModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Colors
    }

    fn rows(&self) -> Vec<Row> {
        let pick = Button { id: PICK, label: "Lấy màu".to_owned(), enabled: true };
        let mut rows = vec![Row::Actions(vec![pick]), Row::Separator];
        if self.items.is_empty() {
            rows.push(Row::Status { text: "Chưa lấy màu nào".to_owned(), tone: Tone::Normal });
        }
        for (i, c) in self.items.iter().enumerate() {
            let [hex, rgb, hsl] = Self::values(*c);
            rows.push(Row::Color {
                swatch: (c.r, c.g, c.b),
                values: [(value_id(i, 0), hex), (value_id(i, 1), rgb), (value_id(i, 2), hsl)],
            });
        }
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        let PanelInput::Click(id) = i else { return Vec::new() };
        if id == PICK {
            return vec![Action::PickColor, Action::Close];
        }
        let Some(n) = id.0.checked_sub(VALUE_BASE).map(|n| n as usize) else { return Vec::new() };
        match self.items.get(n / 3) {
            Some(c) => vec![Action::CopyColor(Self::values(*c)[n % 3].clone())],
            None => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }
}

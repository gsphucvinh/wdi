//! Bảng Hẹn giờ, mở từ số đếm ngược trên pill. App giữ giờ thật và gửi số giây còn lại mỗi giây.

use std::any::Any;

use super::widgets::{Button, Row};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::module::countdown_text;

/// `Option<u32>` = số giây còn lại (`None` = không còn hẹn giờ).
pub const TAG_STATE: u32 = 0x0F80;
pub const CANCEL: WidgetId = WidgetId(1);

pub struct TimerModel {
    left: Option<u32>,
}

impl TimerModel {
    pub fn new(left: Option<u32>) -> Self {
        Self { left }
    }
}

impl PanelModel for TimerModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Timer
    }

    fn rows(&self) -> Vec<Row> {
        let caption = if self.left.is_some() { "còn lại" } else { "đã xong" };
        vec![
            Row::Header { title: "Hẹn giờ".to_owned(), toggle: None },
            Row::BigValue { value: countdown_text(self.left.unwrap_or(0)), caption: caption.to_owned() },
            Row::Actions(vec![Button { id: CANCEL, label: "Huỷ".to_owned(), enabled: self.left.is_some() }]),
        ]
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Click(CANCEL) if self.left.is_some() => vec![Action::SetTimer(None), Action::Close],
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        if tag == TAG_STATE {
            if let Ok(left) = payload.downcast::<Option<u32>>() {
                self.left = *left;
            }
        }
        Vec::new()
    }
}

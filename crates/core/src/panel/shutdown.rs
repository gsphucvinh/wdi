//! Bảng Hẹn tắt máy, mở từ số đếm ngược trên pill. App giữ mốc tắt thật và gửi số giây còn lại mỗi giây.

use std::any::Any;

use super::widgets::{Button, Row};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::module::countdown_text;

/// `Option<u32>` = số giây còn lại (`None` = không còn lịch tắt).
pub const TAG_STATE: u32 = 0x0F90;
pub const CANCEL: WidgetId = WidgetId(1);

pub struct ShutdownModel {
    left: Option<u32>,
    /// Giờ máy sẽ tắt.
    at: (u8, u8),
}

impl ShutdownModel {
    pub fn new(left: Option<u32>, at: (u8, u8)) -> Self {
        Self { left, at }
    }
}

impl PanelModel for ShutdownModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Shutdown
    }

    fn rows(&self) -> Vec<Row> {
        let caption = match self.left {
            Some(_) => format!("còn lại, tắt lúc {:02}:{:02}", self.at.0, self.at.1),
            None => "không còn lịch tắt".to_owned(),
        };
        vec![
            Row::Header { title: "Hẹn tắt máy".to_owned(), toggle: None },
            Row::BigValue { value: countdown_text(self.left.unwrap_or(0)), caption },
            Row::Actions(vec![Button { id: CANCEL, label: "Huỷ hẹn tắt máy".to_owned(), enabled: self.left.is_some() }]),
        ]
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Click(CANCEL) if self.left.is_some() => vec![Action::ScheduleShutdown(None), Action::Close],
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

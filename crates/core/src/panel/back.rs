//! Bọc bảng hệ thống mở từ dashboard: thêm hàng `← Quay lại` ở đầu (bấm → mở lại dashboard), còn lại chuyển
//! nguyên cho bảng bên trong.

use std::any::Any;

use super::widgets::Row;
use super::{Action, EditKey, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::glyphs::back_svg;

/// Hàng `← Quay lại`.
pub const BACK_ID: WidgetId = WidgetId(0xFFFF_FF00);

pub struct WithBack {
    inner: Box<dyn PanelModel>,
}

impl WithBack {
    pub fn new(inner: Box<dyn PanelModel>) -> Self {
        Self { inner }
    }
}

impl PanelModel for WithBack {
    fn kind(&self) -> PanelKind {
        self.inner.kind()
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = self.inner.rows();
        rows.insert(0, Row::Link { id: BACK_ID, icon: back_svg(), title: "Quay lại".to_owned() });
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Click(BACK_ID) => vec![Action::OpenDashboard],
            // Đang gõ (mật khẩu Wi-Fi): Esc lần đầu chỉ đóng ô nhập.
            PanelInput::Key(EditKey::Escape) if self.inner.focused_input().is_none() => vec![Action::OpenDashboard],
            other => self.inner.input(other),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        self.inner.focused_input()
    }

    fn holds_open(&self) -> bool {
        self.inner.holds_open()
    }

    fn arm(&mut self, now: u64) {
        self.inner.arm(now);
    }

    fn deadline(&self) -> Option<u64> {
        self.inner.deadline()
    }

    fn tick(&mut self, now: u64) -> Vec<Action> {
        self.inner.tick(now)
    }

    fn on_close(&mut self) -> Vec<Action> {
        self.inner.on_close()
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        self.inner.posted(tag, payload)
    }

    fn worker_failed(&mut self, tag: u32) -> Vec<Action> {
        self.inner.worker_failed(tag)
    }

    fn drag_paths(&self, id: WidgetId) -> Option<Vec<String>> {
        self.inner.drag_paths(id)
    }
}

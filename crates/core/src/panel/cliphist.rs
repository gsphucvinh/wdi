//! Bảng Lịch sử clipboard: các đoạn chữ gần nhất trong lịch sử Win+V của Windows. WindyPill không tự theo dõi hay
//! lưu clipboard; đọc một lần lúc mở bảng, chữ chỉ nằm trong RAM tới khi bảng đóng và không bao giờ vào log.

use std::any::Any;

use super::widgets::{Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::glyphs::settings_svg;

/// `ClipHistory` đọc xong ở luồng phụ.
pub const TAG_ITEMS: u32 = 0x0F70;
pub const MAX_ITEMS: usize = 8;
pub const SETTINGS: WidgetId = WidgetId(1);
const ITEM_BASE: u32 = 0x100;
const TITLE_CHARS: usize = 60;

use crate::glyphs::TEXT_SVG;

pub fn item_id(i: usize) -> WidgetId {
    WidgetId(ITEM_BASE + i as u32)
}

/// Kết quả đọc lịch sử.
#[derive(Clone, PartialEq, Eq)]
pub enum ClipHistory {
    Items(Vec<String>),
    /// Lịch sử clipboard đang tắt trong Windows.
    Disabled,
    Failed,
}

/// Dòng đầu có chữ, cắt ngắn; kèm số dòng khi nhiều dòng.
fn summary(text: &str) -> (String, Option<String>) {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let mut title: String = first.chars().take(TITLE_CHARS).collect();
    if first.chars().count() > TITLE_CHARS {
        title.push('…');
    }
    let lines = text.lines().count();
    (title, (lines > 1).then(|| format!("{lines} dòng")))
}

#[derive(Default)]
pub struct ClipHistoryModel {
    history: Option<ClipHistory>,
}

impl ClipHistoryModel {
    pub fn new() -> Self {
        Self::default()
    }
}

impl PanelModel for ClipHistoryModel {
    fn kind(&self) -> PanelKind {
        PanelKind::ClipHistory
    }

    fn rows(&self) -> Vec<Row> {
        let status = |text: &str, tone| Row::Status { text: text.to_owned(), tone };
        let mut rows = vec![Row::Header { title: "Lịch sử clipboard".to_owned(), toggle: None }];
        match &self.history {
            None => rows.push(status("Đang đọc…", Tone::Busy)),
            Some(ClipHistory::Failed) => rows.push(status("Windows đang chặn lịch sử clipboard", Tone::Error)),
            Some(ClipHistory::Disabled) => {
                rows.push(status("Lịch sử đang tắt", Tone::Normal));
                rows.push(Row::Link { id: SETTINGS, icon: settings_svg(), title: "Bật trong Cài đặt".to_owned() });
            }
            Some(ClipHistory::Items(items)) if items.is_empty() => rows.push(status("Chưa có đoạn chữ nào", Tone::Normal)),
            Some(ClipHistory::Items(items)) => {
                for (i, text) in items.iter().take(MAX_ITEMS).enumerate() {
                    let (title, subtitle) = summary(text);
                    rows.push(Row::Item {
                        id: item_id(i),
                        icon: TEXT_SVG.to_owned(),
                        title,
                        subtitle,
                        trailing: None,
                        selected: false,
                        enabled: true,
                    });
                }
            }
        }
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        let PanelInput::Click(id) = i else { return Vec::new() };
        match &self.history {
            Some(ClipHistory::Disabled) if id == SETTINGS => {
                vec![Action::OpenSettings("ms-settings:clipboard"), Action::Close]
            }
            Some(ClipHistory::Items(items)) => items
                .iter()
                .take(MAX_ITEMS)
                .enumerate()
                .find(|(n, _)| item_id(*n) == id)
                .map(|(_, text)| vec![Action::CopyClip(text.clone()), Action::Close])
                .unwrap_or_default(),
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
        if tag == TAG_ITEMS {
            if let Ok(history) = payload.downcast::<ClipHistory>() {
                self.history = Some(*history);
            }
        }
        Vec::new()
    }

    fn worker_failed(&mut self, tag: u32) -> Vec<Action> {
        if tag == TAG_ITEMS {
            self.history = Some(ClipHistory::Failed);
        }
        Vec::new()
    }
}

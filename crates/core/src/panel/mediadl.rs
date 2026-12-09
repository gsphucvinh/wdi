//! Bảng Tải media: dán link, chọn Video hoặc Âm thanh, yt-dlp (do người dùng tự đặt cạnh app) chạy ở tiến trình
//! con. App giữ trạng thái tải thật và gửi cho bảng qua `TAG_STATE`.

use std::any::Any;

use super::text_field::{FieldEvent, FieldKind, TextField};
use super::widgets::{Button, Row, Tone};
use super::{Action, EditKey, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::glyphs::FOLDER_SVG;

/// `DlState`: trạng thái lượt tải của app (tiến độ, xong, lỗi).
pub const TAG_STATE: u32 = 0x0FB0;
pub const URL: WidgetId = WidgetId(1);
pub const VIDEO: WidgetId = WidgetId(2);
pub const AUDIO: WidgetId = WidgetId(3);
pub const STOP: WidgetId = WidgetId(4);
pub const SHOW: WidgetId = WidgetId(5);
pub const TOOLS: WidgetId = WidgetId(6);

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum DlState {
    #[default]
    Idle,
    /// Đang tải; phần trăm khi yt-dlp đã báo.
    Running(Option<u8>),
    /// Xong; đường dẫn file khi biết.
    Done(Option<String>),
    Failed,
}

/// Link web thường: `http(s)://`, không khoảng trắng. Chặn mọi thứ có thể bị yt-dlp đọc thành tuỳ chọn.
pub fn is_url(s: &str) -> bool {
    let rest = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty() && !s.chars().any(|c| c.is_whitespace() || c.is_control()))
}

/// Phần trăm (làm tròn xuống) trong dòng tiến độ của yt-dlp, vd. `[download]  45.3% of 10.00MiB`.
pub fn parse_percent(line: &str) -> Option<u8> {
    let first = line.strip_prefix("[download]")?.split_whitespace().next()?;
    let v: f32 = first.strip_suffix('%')?.parse().ok()?;
    (0.0..=100.0).contains(&v).then_some(v as u8)
}

pub struct MediaDlModel {
    /// Có `yt-dlp.exe` để chạy.
    ready: bool,
    tools: String,
    state: DlState,
    field: TextField,
}

impl MediaDlModel {
    /// `tools`: thư mục `tools` cạnh app; `url`: link tự điền (clipboard đang là URL).
    pub fn new(ready: bool, tools: &str, state: DlState, url: Option<String>) -> Self {
        let mut field = TextField::new(FieldKind::Search);
        if let Some(u) = url.filter(|u| is_url(u)) {
            field.apply(&PanelInput::Paste(u));
        }
        Self { ready, tools: tools.to_owned(), state, field }
    }

    fn running(&self) -> bool {
        matches!(self.state, DlState::Running(_))
    }

    fn url(&self) -> String {
        self.field.display(true)
    }

    fn start(&self, audio: bool) -> Vec<Action> {
        let url = self.url();
        if !self.ready || self.running() || !is_url(&url) {
            return Vec::new();
        }
        vec![Action::MediaDownload { url, audio }]
    }
}

impl PanelModel for MediaDlModel {
    fn kind(&self) -> PanelKind {
        PanelKind::MediaDl
    }

    fn rows(&self) -> Vec<Row> {
        let button = |id, label: &str, enabled| Button { id, label: label.to_owned(), enabled };
        let mut rows = vec![Row::Header { title: "Tải media".to_owned(), toggle: None }];
        if !self.ready {
            rows.push(Row::Status { text: "Thiếu yt-dlp.exe".to_owned(), tone: Tone::Error });
            rows.push(Row::Link { id: TOOLS, icon: FOLDER_SVG.to_owned(), title: "Mở thư mục tools".to_owned() });
            return rows;
        }
        rows.push(Row::Search {
            id: URL,
            placeholder: "Dán link".to_owned(),
            display: self.url(),
            cursor: self.field.cursor(),
            focused: true,
        });
        match &self.state {
            DlState::Running(p) => {
                let text = p.map_or_else(|| "Đang tải".to_owned(), |p| format!("Đang tải {p}%"));
                rows.push(Row::Status { text, tone: Tone::Busy });
                rows.push(Row::Actions(vec![button(STOP, "Dừng", true)]));
            }
            state => {
                let ok = is_url(&self.url());
                rows.push(Row::Actions(vec![button(VIDEO, "Video", ok), button(AUDIO, "Âm thanh", ok)]));
                match state {
                    DlState::Done(path) => {
                        rows.push(Row::Status { text: "Đã tải".to_owned(), tone: Tone::Normal });
                        if path.is_some() {
                            rows.push(Row::Link { id: SHOW, icon: FOLDER_SVG.to_owned(), title: "Hiện trong thư mục".to_owned() });
                        }
                    }
                    DlState::Failed => rows.push(Row::Status { text: "Tải lỗi".to_owned(), tone: Tone::Error }),
                    DlState::Idle | DlState::Running(_) => {}
                }
            }
        }
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Click(VIDEO) => self.start(false),
            PanelInput::Click(AUDIO) => self.start(true),
            PanelInput::Click(STOP) if self.running() => vec![Action::MediaCancel],
            PanelInput::Click(SHOW) => match &self.state {
                DlState::Done(Some(p)) => vec![Action::OpenPath { path: p.clone(), reveal: true }, Action::Close],
                _ => Vec::new(),
            },
            PanelInput::Click(TOOLS) if !self.ready => {
                vec![Action::OpenPath { path: self.tools.clone(), reveal: false }, Action::Close]
            }
            PanelInput::Char(_) | PanelInput::Paste(_) | PanelInput::Key(_) if self.ready => {
                // Esc khi ô đã trống: đóng bảng (ô trống thì không còn gì để xoá).
                if i == PanelInput::Key(EditKey::Escape) && self.url().is_empty() {
                    return vec![Action::Close];
                }
                match self.field.apply(&i) {
                    FieldEvent::Submit => self.start(false),
                    FieldEvent::Cancel => {
                        self.field.clear();
                        Vec::new()
                    }
                    FieldEvent::Changed | FieldEvent::Ignored => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        self.ready.then_some(URL)
    }

    /// Đang tải hoặc đang có link: chuột rời bảng không làm bảng thu.
    fn holds_open(&self) -> bool {
        self.running() || !self.url().is_empty()
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        if tag == TAG_STATE {
            if let Ok(state) = payload.downcast::<DlState>() {
                self.state = *state;
            }
        }
        Vec::new()
    }
}

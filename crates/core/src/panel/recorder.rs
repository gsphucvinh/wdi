//! Bảng Ghi âm và Quay màn hình (cùng một model). App giữ việc ghi (chạy tiếp khi bảng đóng); bảng giữ bản chụp và chỉ đặt timer khi đang ghi.

use std::any::Any;

use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::module::countdown_text;

/// `(RecState, u64 now)` app trả về sau `Action::Record` hoặc khi việc ghi tự dừng.
pub const TAG_STATE: u32 = 0x0F40;
pub const TOGGLE: WidgetId = WidgetId(1);
pub const FOLDER: WidgetId = WidgetId(2);
pub const LAST: WidgetId = WidgetId(3);
pub const REVEAL: WidgetId = WidgetId(4);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecState {
    /// Mốc bắt đầu (ms, đồng hồ đơn điệu) khi đang ghi.
    pub since: Option<u64>,
    /// File vừa ghi xong trong lần chạy này.
    pub saved: Option<String>,
    pub error: Option<String>,
    /// Thư mục chứa bản ghi.
    pub folder: Option<String>,
    /// Đang bắt đầu hoặc đang lưu ở luồng phụ: chưa nhận lệnh mới.
    pub busy: bool,
}

/// Tên file video theo giờ máy.
pub fn video_name(date: (u16, u16, u16), time: (u16, u16, u16)) -> String {
    let ((y, mo, d), (h, mi, s)) = (date, time);
    format!("man-hinh-{y:04}-{mo:02}-{d:02}-{h:02}{mi:02}{s:02}.mp4")
}

/// Tên file theo giờ máy: `ghi-am-2026-12-08-194500.m4a`.
pub fn file_name(date: (u16, u16, u16), time: (u16, u16, u16)) -> String {
    let ((y, mo, d), (h, mi, s)) = (date, time);
    format!("ghi-am-{y:04}-{mo:02}-{d:02}-{h:02}{mi:02}{s:02}.m4a")
}

use crate::glyphs::MUSIC_SVG as FILE_SVG;

use crate::glyphs::FOLDER_SVG;

pub struct RecorderModel {
    state: RecState,
    now: u64,
    screen: bool,
}

impl RecorderModel {
    pub fn new(state: RecState, now: u64) -> Self {
        Self { state, now, screen: false }
    }

    /// Bảng Quay màn hình.
    pub fn screen(state: RecState, now: u64) -> Self {
        Self { state, now, screen: true }
    }

    fn elapsed(&self) -> Option<u64> {
        self.state.since.map(|s| self.now.saturating_sub(s))
    }
}

impl PanelModel for RecorderModel {
    fn kind(&self) -> PanelKind {
        if self.screen { PanelKind::ScreenRecorder } else { PanelKind::Recorder }
    }

    fn rows(&self) -> Vec<Row> {
        let secs = self.elapsed().map_or(0, |ms| u32::try_from(ms / 1000).unwrap_or(u32::MAX));
        let recording = self.state.since.is_some();
        let mut rows = vec![
            Row::Header { title: if self.screen { "Quay màn hình" } else { "Ghi âm" }.to_owned(), toggle: None },
            Row::BigValue { value: countdown_text(secs), caption: match (recording, self.screen) {
                (true, false) => "đang ghi",
                (true, true) => "đang quay",
                (false, false) => "micro mặc định",
                (false, true) => "màn hình chính, không tiếng",
            }
            .to_owned() },
            Row::Actions(vec![Button {
                id: TOGGLE,
                label: match (self.state.busy, recording) {
                    (true, true) => "Đang lưu…",
                    (true, false) => "Đang bắt đầu…",
                    (false, true) => "Dừng và lưu",
                    (false, false) => "Bắt đầu",
                }
                .to_owned(),
                enabled: !self.state.busy,
            }]),
        ];
        if let Some(e) = &self.state.error {
            rows.push(Row::Status { text: e.clone(), tone: Tone::Error });
        }
        if let Some(path) = self.state.saved.as_ref().filter(|_| !recording) {
            rows.push(Row::Item {
                id: LAST,
                icon: FILE_SVG.to_owned(),
                title: path.rsplit(['\\', '/']).next().unwrap_or(path).to_owned(),
                subtitle: Some("Vừa lưu".to_owned()),
                trailing: Some(Button { id: REVEAL, label: "Hiện".to_owned(), enabled: true }),
                selected: false,
                enabled: true,
            });
        }
        if self.state.folder.is_some() {
            rows.push(Row::Separator);
            rows.push(Row::Link { id: FOLDER, icon: FOLDER_SVG.to_owned(), title: if self.screen { "Mở thư mục video" } else { "Mở thư mục ghi âm" }.to_owned() });
        }
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        let PanelInput::Click(id) = i else { return Vec::new() };
        let open = |path: &Option<String>, reveal| match path {
            Some(p) => vec![Action::OpenPath { path: p.clone(), reveal }, Action::Close],
            None => Vec::new(),
        };
        match id {
            TOGGLE if self.state.busy => Vec::new(),
            // Bắt đầu quay thì đóng bảng để bảng không lọt vào video.
            TOGGLE if self.screen && self.state.since.is_none() => vec![Action::RecordScreen(true), Action::Close],
            TOGGLE if self.screen => vec![Action::RecordScreen(false)],
            TOGGLE => vec![Action::Record(self.state.since.is_none())],
            LAST => open(&self.state.saved, false),
            REVEAL => open(&self.state.saved, true),
            FOLDER => open(&self.state.folder, false),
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
            if let Ok(state) = payload.downcast::<(RecState, u64)>() {
                (self.state, self.now) = *state;
            }
        }
        Vec::new()
    }

    fn deadline(&self) -> Option<u64> {
        self.elapsed().map(|ms| self.now + 1000 - ms % 1000)
    }

    fn tick(&mut self, now: u64) -> Vec<Action> {
        self.now = now;
        Vec::new()
    }
}

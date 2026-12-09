//! Bảng Tải xuống: các file mới nhất trong thư mục Downloads. Đọc một lần lúc mở bảng, không theo dõi nền.

use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};

/// Số file hiện tối đa.
pub const MAX_FILES: usize = 8;
/// Hàng "Mở thư mục Tải xuống".
pub const FOLDER: WidgetId = WidgetId(1);
const FILE_BASE: u32 = 0x100;
const REVEAL_BASE: u32 = 0x200;

pub fn file_id(i: usize) -> WidgetId {
    WidgetId(FILE_BASE + i as u32)
}

pub fn reveal_id(i: usize) -> WidgetId {
    WidgetId(REVEAL_BASE + i as u32)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub name: String,
    pub path: String,
    pub size: u64,
    /// Tuổi tính bằng giây lúc đọc.
    pub age_secs: u64,
}

/// File đang tải dở hoặc file hệ thống: không hiện.
pub fn is_hidden_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower == "desktop.ini"
        || lower.starts_with("~$")
        || [".crdownload", ".part", ".partial", ".tmp", ".download", ".opdownload"].iter().any(|e| lower.ends_with(e))
}

/// Giữ file hiện được, mới nhất đầu, tối đa `MAX_FILES`.
pub fn newest(mut files: Vec<Download>) -> Vec<Download> {
    files.retain(|f| !is_hidden_name(&f.name));
    files.sort_by(|a, b| a.age_secs.cmp(&b.age_secs).then_with(|| a.name.cmp(&b.name)));
    files.truncate(MAX_FILES);
    files
}

pub fn age_text(secs: u64) -> String {
    match secs {
        0..=59 => "vừa xong".to_owned(),
        60..=3599 => format!("{} phút", secs / 60),
        3600..=86_399 => format!("{} giờ", secs / 3600),
        _ => format!("{} ngày", secs / 86_400),
    }
}

/// `512 B`, `34 KB`, `1,2 MB`, `3,4 GB` (dấu phẩy thập phân).
pub fn size_text(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    let one = |unit: u64, name: &str| format!("{:.1} {name}", bytes as f64 / unit as f64).replace('.', ",");
    if bytes >= GB {
        one(GB, "GB")
    } else if bytes >= MB {
        one(MB, "MB")
    } else if bytes >= KB {
        format!("{} KB", bytes / KB)
    } else {
        format!("{bytes} B")
    }
}

use crate::glyphs::FILE_SVG;

use crate::glyphs::FOLDER_SVG;

pub struct DownloadsModel {
    /// `None` = không tìm / không đọc được thư mục.
    folder: Option<String>,
    files: Vec<Download>,
}

impl DownloadsModel {
    pub fn new(folder: Option<String>, files: Vec<Download>) -> Self {
        Self { folder, files: newest(files) }
    }

    fn open(path: &str, reveal: bool) -> Vec<Action> {
        vec![Action::OpenPath { path: path.to_owned(), reveal }, Action::Close]
    }
}

impl PanelModel for DownloadsModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Downloads
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = vec![Row::Header { title: "Tải xuống".to_owned(), toggle: None }];
        if self.folder.is_none() {
            rows.push(Row::Status { text: "Không đọc được thư mục Tải xuống".to_owned(), tone: Tone::Error });
            return rows;
        }
        if self.files.is_empty() {
            rows.push(Row::Status { text: "Thư mục trống".to_owned(), tone: Tone::Normal });
        }
        rows.extend(self.files.iter().enumerate().map(|(i, f)| Row::Item {
            id: file_id(i),
            icon: FILE_SVG.to_owned(),
            title: f.name.clone(),
            subtitle: Some(format!("{} · {}", age_text(f.age_secs), size_text(f.size))),
            trailing: Some(Button { id: reveal_id(i), label: "Hiện".to_owned(), enabled: true }),
            selected: false,
            enabled: true,
        }));
        rows.push(Row::Separator);
        rows.push(Row::Link { id: FOLDER, icon: FOLDER_SVG.to_owned(), title: "Mở thư mục Tải xuống".to_owned() });
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        let PanelInput::Click(id) = i else { return Vec::new() };
        if id == FOLDER {
            return self.folder.as_deref().map(|p| Self::open(p, false)).unwrap_or_default();
        }
        if let Some(f) = id.0.checked_sub(REVEAL_BASE).and_then(|n| self.files.get(n as usize)) {
            return Self::open(&f.path, true);
        }
        match id.0.checked_sub(FILE_BASE).and_then(|n| self.files.get(n as usize)) {
            Some(f) => Self::open(&f.path, false),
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

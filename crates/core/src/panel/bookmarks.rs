//! Bảng Dấu trang: web, thư mục, file hay mở. Lưu thành văn bản mỗi dòng `Tên | đích` (dòng `#` là ghi chú),
//! sửa tay được. Chỉ nhận `http(s)://`, đường dẫn ổ đĩa và UNC; dòng khác bị bỏ qua, không bao giờ chạy lệnh trần.

use std::any::Any;

use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};

/// Số dấu trang hiện tối đa.
pub const MAX_ITEMS: usize = 8;
/// `Option<String>`: chữ đang có trong clipboard, app trả về sau `Action::BookmarkFromClipboard`.
pub const TAG_CLIPBOARD: u32 = 0x0F20;
/// Hàng "Thêm từ clipboard".
pub const ADD: WidgetId = WidgetId(1);
/// Hàng "Sửa danh sách".
pub const EDIT: WidgetId = WidgetId(2);
const OPEN_BASE: u32 = 0x100;
const DELETE_BASE: u32 = 0x200;

pub fn open_id(i: usize) -> WidgetId {
    WidgetId(OPEN_BASE + i as u32)
}

pub fn delete_id(i: usize) -> WidgetId {
    WidgetId(DELETE_BASE + i as u32)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    pub name: String,
    pub target: String,
    /// Dòng trong văn bản (để xoá đúng dòng, giữ ghi chú).
    pub line: usize,
}

pub fn is_web(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    ["http://", "https://"].iter().any(|p| lower.starts_with(p) && lower.len() > p.len())
}

fn is_path(target: &str) -> bool {
    let b = target.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\') || (b.len() > 2 && target.starts_with("\\\\"))
}

/// Đích mở được từ một dòng chữ (bỏ khoảng trắng và dấu nháy bao ngoài của "Copy as path").
pub fn clean_target(text: &str) -> Option<String> {
    let t = text.trim().trim_matches('"').trim();
    if t.contains(['\r', '\n']) || t.chars().count() > 2000 {
        return None;
    }
    ((is_web(t) && !t.contains(' ')) || is_path(t)).then(|| t.to_owned())
}

/// Tên mặc định: tên miền của web, mục cuối của đường dẫn.
pub fn default_name(target: &str) -> String {
    let name = if is_web(target) {
        let rest = target.split_once("//").map_or(target, |(_, r)| r);
        let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
        host.strip_prefix("www.").unwrap_or(host)
    } else {
        target.trim_end_matches('\\').rsplit('\\').next().unwrap_or(target)
    };
    // `|` là dấu tách của file.
    name.replace('|', " ")
}

pub fn parse(text: &str) -> Vec<Bookmark> {
    text.lines()
        .enumerate()
        .filter_map(|(line, raw)| {
            let raw = raw.trim_start_matches('\u{feff}').trim();
            if raw.is_empty() || raw.starts_with('#') {
                return None;
            }
            // Đường dẫn Windows không chứa `|`; URL có thể chứa nên tách ở dấu đầu tiên có khoảng trắng hai bên.
            let (name, target) = match raw.split_once(" | ") {
                Some((n, t)) => (Some(n.trim()), t),
                None => (None, raw),
            };
            let target = clean_target(target)?;
            let name = name.filter(|n| !n.is_empty()).map_or_else(|| default_name(&target), str::to_owned);
            Some(Bookmark { name, target, line })
        })
        .take(MAX_ITEMS)
        .collect()
}

use crate::glyphs::GLOBE_SVG as WEB_SVG;

use crate::glyphs::FOLDER_SVG as PATH_SVG;

use crate::glyphs::PLUS_SVG as ADD_SVG;

use crate::glyphs::PENCIL_SVG as EDIT_SVG;

pub struct BookmarksModel {
    text: String,
    items: Vec<Bookmark>,
    /// Đường dẫn file danh sách (`None` = không có nơi lưu).
    file: Option<String>,
    /// File có mà đọc không được: không cho thêm / sửa để khỏi ghi đè mất.
    unreadable: bool,
    /// Mục đang chờ bấm Xoá lần hai.
    confirm: Option<usize>,
    error: Option<&'static str>,
}

impl BookmarksModel {
    /// `text` = `None` khi không đọc được file.
    pub fn new(text: Option<String>, file: Option<String>) -> Self {
        let unreadable = text.is_none();
        let text = text.unwrap_or_default();
        let items = parse(&text);
        Self { text, items, file, unreadable, confirm: None, error: None }
    }

    fn set_text(&mut self, text: String) -> Vec<Action> {
        self.items = parse(&text);
        self.text = text.clone();
        vec![Action::SaveBookmarks(text)]
    }

    fn add(&mut self, clipboard: Option<&str>) -> Vec<Action> {
        let Some(target) = clipboard.and_then(clean_target) else {
            self.error = Some("Clipboard không có link hay đường dẫn");
            return Vec::new();
        };
        if self.items.iter().any(|b| b.target == target) {
            self.error = Some("Đã có trong danh sách");
            return Vec::new();
        }
        if self.items.len() >= MAX_ITEMS {
            self.error = Some("Đã đầy, xoá bớt một mục");
            return Vec::new();
        }
        let mut text = self.text.clone();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("{} | {target}\n", default_name(&target)));
        self.set_text(text)
    }

    fn remove(&mut self, i: usize) -> Vec<Action> {
        let Some(line) = self.items.get(i).map(|b| b.line) else { return Vec::new() };
        let text: String = self.text.lines().enumerate().filter(|(n, _)| *n != line).map(|(_, l)| format!("{l}\n")).collect();
        self.set_text(text)
    }
}

impl PanelModel for BookmarksModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Bookmarks
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = vec![Row::Header { title: "Dấu trang".to_owned(), toggle: None }];
        if self.unreadable {
            rows.push(Row::Status { text: "Không đọc được file dấu trang".to_owned(), tone: Tone::Error });
            return rows;
        }
        if self.items.is_empty() {
            rows.push(Row::Status { text: "Chưa có dấu trang".to_owned(), tone: Tone::Normal });
        }
        rows.extend(self.items.iter().enumerate().map(|(i, b)| Row::Item {
            id: open_id(i),
            icon: if is_web(&b.target) { WEB_SVG } else { PATH_SVG }.to_owned(),
            title: b.name.clone(),
            subtitle: Some(b.target.clone()),
            trailing: Some(Button { id: delete_id(i), label: if self.confirm == Some(i) { "Xoá?" } else { "Xoá" }.to_owned(), enabled: true }),
            selected: false,
            enabled: true,
        }));
        if let Some(e) = self.error {
            rows.push(Row::Status { text: e.to_owned(), tone: Tone::Error });
        }
        rows.push(Row::Separator);
        rows.push(Row::Link { id: ADD, icon: ADD_SVG.to_owned(), title: "Thêm từ clipboard".to_owned() });
        if self.file.is_some() {
            rows.push(Row::Link { id: EDIT, icon: EDIT_SVG.to_owned(), title: "Sửa danh sách".to_owned() });
        }
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        let PanelInput::Click(id) = i else { return Vec::new() };
        let confirm = self.confirm.take();
        self.error = None;
        if self.unreadable {
            return Vec::new();
        }
        if id == ADD {
            return vec![Action::BookmarkFromClipboard];
        }
        if id == EDIT {
            // Ghi trước để file chắc chắn tồn tại khi mở.
            return match &self.file {
                Some(f) => vec![Action::SaveBookmarks(self.text.clone()), Action::OpenPath { path: f.clone(), reveal: false }, Action::Close],
                None => Vec::new(),
            };
        }
        if let Some(n) = id.0.checked_sub(DELETE_BASE).map(|n| n as usize).filter(|n| *n < self.items.len()) {
            if confirm == Some(n) {
                return self.remove(n);
            }
            self.confirm = Some(n);
            return Vec::new();
        }
        match id.0.checked_sub(OPEN_BASE).and_then(|n| self.items.get(n as usize)) {
            Some(b) if is_web(&b.target) => vec![Action::OpenUrl(b.target.clone()), Action::Close],
            Some(b) => vec![Action::OpenPath { path: b.target.clone(), reveal: false }, Action::Close],
            None => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        if tag != TAG_CLIPBOARD || self.unreadable {
            return Vec::new();
        }
        match payload.downcast::<Option<String>>() {
            Ok(text) => self.add(text.as_deref()),
            Err(_) => Vec::new(),
        }
    }
}

//! Bảng Chỉnh ảnh: mở ảnh vừa copy / một file vào cửa sổ chỉnh, hoặc thu nhỏ hàng loạt nhiều file (ghi bản mới cạnh
//! file gốc, không bao giờ ghi đè, không phóng to).

use std::any::Any;

use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};

/// `Vec<Result<String, String>>`: mỗi ảnh một kết quả (đường dẫn file mới, hoặc lý do không làm).
pub const TAG_DONE: u32 = 0x0F50;
pub const REFRESH: WidgetId = WidgetId(1);
pub const SHOW: WidgetId = WidgetId(2);
pub const EDIT: WidgetId = WidgetId(3);
pub const PICK: WidgetId = WidgetId(4);
const SIZE_BASE: u32 = 0x100;
/// Số tên file liệt kê.
const SHOWN: usize = 4;
/// Số ký tự của tên file trên nút.
const NAME_ON_BUTTON: usize = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub label: &'static str,
    /// Cạnh dài và cạnh ngắn tối đa (px): ảnh dọc cũng được so cạnh dài với cạnh dài.
    pub long: u32,
    pub short: u32,
    /// Thêm vào tên file mới.
    pub suffix: &'static str,
}

/// Cỡ mặc định của Image Resizer (PowerToys).
pub const SIZES: [Size; 3] = [
    Size { label: "Nhỏ 854", long: 854, short: 480, suffix: "nho" },
    Size { label: "Vừa 1366", long: 1366, short: 768, suffix: "vua" },
    Size { label: "Lớn 1920", long: 1920, short: 1080, suffix: "lon" },
];

pub fn size_id(i: usize) -> WidgetId {
    WidgetId(SIZE_BASE + i as u32)
}

/// Đuôi file đọc được.
pub fn is_image(path: &str) -> bool {
    let ext = path.rsplit(['\\', '/']).next().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase());
    ext.is_some_and(|e| ["jpg", "jpeg", "png", "bmp", "tif", "tiff"].contains(&e.as_str()))
}

/// Cỡ mới giữ tỉ lệ; `None` khi ảnh đã đủ nhỏ (không phóng to).
pub fn fit(w: u32, h: u32, size: Size) -> Option<(u32, u32)> {
    let (long, short) = (w.max(h), w.min(h));
    if short == 0 || (long <= size.long && short <= size.short) {
        return None;
    }
    let scale = (f64::from(size.long) / f64::from(long)).min(f64::from(size.short) / f64::from(short));
    let to = |v: u32| ((f64::from(v) * scale).round() as u32).max(1);
    Some((to(w), to(h)))
}

#[derive(Default)]
pub struct ResizeModel {
    files: Vec<String>,
    /// Cỡ ảnh bitmap đang copy.
    image: Option<(u32, u32)>,
    busy: bool,
    done: Option<Vec<Result<String, String>>>,
}

impl ResizeModel {
    /// `files`: file đang copy trong clipboard (mọi loại; chỉ giữ ảnh).
    pub fn new(files: Vec<String>) -> Self {
        Self { files: files.into_iter().filter(|f| is_image(f)).collect(), ..Self::default() }
    }

    /// `size`: cỡ ảnh đang copy (Snip, Print Screen). File copy trong Explorer được ưu tiên hơn.
    pub fn with_image(mut self, size: Option<(u32, u32)>) -> Self {
        self.image = size;
        self
    }

    fn name(path: &str) -> &str {
        path.rsplit(['\\', '/']).next().unwrap_or(path)
    }
}

use crate::glyphs::FOLDER_SVG;

impl PanelModel for ResizeModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Resize
    }

    fn rows(&self) -> Vec<Row> {
        let note = |text: String, tone| Row::Status { text, tone };
        let button = |id, label: String| Row::Actions(vec![Button { id, label, enabled: !self.busy }]);
        let mut rows = vec![Row::Header { title: "Chỉnh ảnh".to_owned(), toggle: None }];
        if self.files.len() < 2 {
            match (self.files.first(), self.image) {
                (Some(file), _) => {
                    let name = Self::name(file);
                    let short = match name.char_indices().nth(NAME_ON_BUTTON) {
                        Some((cut, _)) => format!("{}…", &name[..cut]),
                        None => name.to_owned(),
                    };
                    rows.push(button(EDIT, format!("Chỉnh {short}")));
                }
                (None, Some((w, h))) => {
                    rows.push(note(format!("Ảnh đang copy: {w}×{h}"), Tone::Normal));
                    rows.push(button(EDIT, "Chỉnh ảnh vừa copy".to_owned()));
                }
                (None, None) => rows.push(note("Chưa copy ảnh".to_owned(), Tone::Normal)),
            }
            rows.push(button(PICK, "Chọn file…".to_owned()));
            return rows;
        }
        rows.push(note(format!("{} ảnh, đổi cỡ hàng loạt", self.files.len()), Tone::Normal));
        rows.extend(self.files.iter().take(SHOWN).map(|f| note(Self::name(f).to_owned(), Tone::Normal)));
        if self.files.len() > SHOWN {
            rows.push(note(format!("… và {} ảnh nữa", self.files.len() - SHOWN), Tone::Normal));
        }
        rows.push(Row::Actions(
            SIZES.iter().enumerate().map(|(i, s)| Button { id: size_id(i), label: s.label.to_owned(), enabled: !self.busy }).collect(),
        ));
        rows.push(button(PICK, "Chọn file…".to_owned()));
        if self.busy {
            rows.push(note("Đang đổi cỡ…".to_owned(), Tone::Busy));
        }
        if let Some(done) = &self.done {
            let made = done.iter().filter(|r| r.is_ok()).count();
            if made > 0 {
                rows.push(note(format!("Đã tạo {made} ảnh"), Tone::Normal));
            }
            if let Some(why) = done.iter().find_map(|r| r.as_ref().err()) {
                rows.push(note(format!("Bỏ qua {}: {why}", done.len() - made), Tone::Error));
            }
            if made > 0 {
                rows.push(Row::Separator);
                rows.push(Row::Link { id: SHOW, icon: FOLDER_SVG.to_owned(), title: "Hiện trong Explorer".to_owned() });
            }
        }
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        let PanelInput::Click(id) = i else { return Vec::new() };
        if id == SHOW {
            let first = self.done.iter().flatten().find_map(|r| r.as_ref().ok());
            return match first {
                Some(p) => vec![Action::OpenPath { path: p.clone(), reveal: true }, Action::Close],
                None => Vec::new(),
            };
        }
        if id == PICK && !self.busy {
            return vec![Action::PickImages, Action::Close];
        }
        if id == EDIT && !self.busy && self.files.len() < 2 {
            let source = self.files.first().cloned();
            if source.is_some() || self.image.is_some() {
                return vec![Action::EditImage(source), Action::Close];
            }
        }
        match id.0.checked_sub(SIZE_BASE).map(|n| n as usize).filter(|n| *n < SIZES.len()) {
            Some(n) if !self.busy && self.files.len() > 1 => {
                self.busy = true;
                self.done = None;
                vec![Action::ResizeImages { files: self.files.clone(), size: SIZES[n] }]
            }
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    /// Đang ghi file thì giữ bảng để thấy kết quả.
    fn holds_open(&self) -> bool {
        self.busy
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        if tag == TAG_DONE {
            if let Ok(done) = payload.downcast::<Vec<Result<String, String>>>() {
                self.busy = false;
                self.done = Some(*done);
            }
        }
        Vec::new()
    }

    fn worker_failed(&mut self, tag: u32) -> Vec<Action> {
        if tag == TAG_DONE {
            self.busy = false;
            self.done = Some(vec![Err("lỗi khi đổi cỡ".to_owned())]);
        }
        Vec::new()
    }
}

//! Kệ file: giữ tạm đường dẫn file để kéo sang app khác sau. Danh sách nằm trong RAM của app (không ghi ra đĩa,
//! không sao chép file); bảng chỉ hiện bản chụp app gửi và báo app khi người dùng bỏ file.

use std::any::Any;

use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::glyphs::FILE_SVG;

/// `Vec<ShelfItem>`: danh sách mới của app (sau khi thả file, bỏ file, hoặc kiểm file còn tồn tại).
pub const TAG_ITEMS: u32 = 0x0FA0;
/// Số file giữ tối đa; đầy thì file cũ nhất bị đẩy ra.
pub const MAX_ITEMS: usize = 12;
pub const CLEAR: WidgetId = WidgetId(1);
const ITEM_BASE: u32 = 0x100;
const REMOVE_BASE: u32 = 0x200;

pub fn item_id(i: usize) -> WidgetId {
    WidgetId(ITEM_BASE + i as u32)
}

pub fn remove_id(i: usize) -> WidgetId {
    WidgetId(REMOVE_BASE + i as u32)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfItem {
    pub path: String,
    /// File còn đó lúc app kiểm (lúc mở bảng).
    pub exists: bool,
}

/// Tên file ở cuối đường dẫn.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).find(|s| !s.is_empty()).unwrap_or(path)
}

/// Đưa `new` lên đầu `list` (file đầu của `new` đứng đầu kệ), bỏ trùng không phân biệt hoa thường, cắt còn `MAX_ITEMS`.
pub fn add_paths(list: &mut Vec<String>, new: impl IntoIterator<Item = String>) {
    let new: Vec<String> = new.into_iter().collect();
    list.retain(|old| !new.iter().any(|n| n.eq_ignore_ascii_case(old)));
    let mut merged: Vec<String> = Vec::with_capacity(new.len() + list.len());
    // Mỗi file thả vào lần lượt "đè lên" kệ, nên file cuối của lượt thả nằm trên cùng.
    for n in new {
        if !merged.iter().any(|m| m.eq_ignore_ascii_case(&n)) {
            merged.insert(0, n);
        }
    }
    merged.append(list);
    merged.truncate(MAX_ITEMS);
    *list = merged;
}

pub struct ShelfModel {
    items: Vec<ShelfItem>,
}

impl ShelfModel {
    pub fn new(items: Vec<ShelfItem>) -> Self {
        Self { items }
    }
}

impl PanelModel for ShelfModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Shelf
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = vec![Row::Header { title: "Kệ file".to_owned(), toggle: None }];
        if self.items.is_empty() {
            rows.push(Row::Status { text: "Kéo file vào đây".to_owned(), tone: Tone::Normal });
            return rows;
        }
        rows.extend(self.items.iter().enumerate().map(|(i, f)| Row::Item {
            id: item_id(i),
            icon: FILE_SVG.to_owned(),
            title: file_name(&f.path).to_owned(),
            subtitle: (!f.exists).then(|| "Đã mất".to_owned()),
            trailing: Some(Button { id: remove_id(i), label: "Bỏ".to_owned(), enabled: true }),
            selected: false,
            enabled: f.exists,
        }));
        rows.push(Row::Separator);
        rows.push(Row::Actions(vec![Button { id: CLEAR, label: "Xoá hết".to_owned(), enabled: true }]));
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Click(CLEAR) if !self.items.is_empty() => {
                self.items.clear();
                vec![Action::ShelfClear]
            }
            PanelInput::Click(id) => {
                if let Some(n) = id.0.checked_sub(REMOVE_BASE).map(|n| n as usize).filter(|n| *n < self.items.len()) {
                    let gone = self.items.remove(n);
                    return vec![Action::ShelfRemove(gone.path)];
                }
                match id.0.checked_sub(ITEM_BASE).and_then(|n| self.items.get(n as usize)) {
                    Some(f) if f.exists => vec![Action::OpenPath { path: f.path.clone(), reveal: false }, Action::Close],
                    _ => Vec::new(),
                }
            }
            PanelInput::Secondary(id) => match id.0.checked_sub(ITEM_BASE).and_then(|n| self.items.get(n as usize)) {
                Some(f) if f.exists => vec![Action::OpenPath { path: f.path.clone(), reveal: true }, Action::Close],
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    /// Đang kéo file ra thì chuột rời bảng: không được thu bảng giữa chừng.
    fn holds_open(&self) -> bool {
        false
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        if tag == TAG_ITEMS {
            if let Ok(items) = payload.downcast::<Vec<ShelfItem>>() {
                self.items = *items;
            }
        }
        Vec::new()
    }

    fn drag_paths(&self, id: WidgetId) -> Option<Vec<String>> {
        let f = id.0.checked_sub(ITEM_BASE).filter(|n| *n < REMOVE_BASE - ITEM_BASE).and_then(|n| self.items.get(n as usize))?;
        f.exists.then(|| vec![f.path.clone()])
    }
}

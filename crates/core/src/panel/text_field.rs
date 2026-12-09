//! Ô nhập một dòng cho mật khẩu Wi-Fi.
//! Nội dung là bí mật: không `Debug` ra chữ, ghi đè `'\0'` trước khi làm rỗng.

use std::fmt;

use super::{EditKey, PanelInput};

/// Mật khẩu WPA: 8–63 ký tự.
const WPA_MIN: usize = 8;
const WPA_MAX: usize = 63;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    WpaPassword,
    /// Ô tìm của dashboard: chữ Unicode bất kỳ (tiếng Việt), không ký tự điều khiển.
    Search,
}

/// Ô tìm dài tối đa (ký tự).
const SEARCH_MAX: usize = 128;

impl FieldKind {
    fn max_len(self) -> usize {
        match self {
            Self::WpaPassword => WPA_MAX,
            Self::Search => SEARCH_MAX,
        }
    }

    fn accepts(self, c: char) -> bool {
        match self {
            // Mật khẩu WPA là ASCII in được (0x20–0x7E); Windows từ chối ký tự khác.
            Self::WpaPassword => matches!(c, ' '..='~'),
            Self::Search => !c.is_control(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEvent {
    /// Nội dung hoặc con trỏ đã đổi: vẽ lại.
    Changed,
    Submit,
    Cancel,
    Ignored,
}

/// Con trỏ tính theo ký tự (0..=len).
pub struct TextField {
    kind: FieldKind,
    buf: Vec<char>,
    cursor: usize,
}

impl TextField {
    pub fn new(kind: FieldKind) -> Self {
        // Cấp sẵn đủ chỗ để bộ đệm không bao giờ cấp lại (bản cũ không còn nằm rải trong bộ nhớ).
        Self { kind, buf: Vec::with_capacity(kind.max_len()), cursor: 0 }
    }

    pub fn apply(&mut self, i: &PanelInput) -> FieldEvent {
        match i {
            PanelInput::Char(c) => self.insert(std::iter::once(*c)),
            PanelInput::Paste(s) => self.insert(s.chars().filter(|c| *c != '\r' && *c != '\n')),
            PanelInput::Key(k) => self.key(*k),
            PanelInput::Click(_)
            | PanelInput::Slide(..)
            | PanelInput::SlideEnd(_)
            | PanelInput::Wheel(..)
            | PanelInput::Secondary(_)
            | PanelInput::Page(_)
            | PanelInput::Hover(_)
            | PanelInput::TileMenuPick(_)
            | PanelInput::GroupMenuPick(_)
            | PanelInput::Drop { .. }
            | PanelInput::ShowTools
            | PanelInput::ShowAi
            | PanelInput::Windows(_)
            | PanelInput::InstalledApps(_)
            | PanelInput::Files { .. } => FieldEvent::Ignored,
        }
    }

    /// Chèn tại con trỏ những ký tự hợp lệ, dừng khi đầy.
    fn insert(&mut self, chars: impl Iterator<Item = char>) -> FieldEvent {
        let mut changed = false;
        for c in chars {
            if self.buf.len() >= self.kind.max_len() {
                break;
            }
            if !self.kind.accepts(c) {
                continue;
            }
            self.buf.insert(self.cursor, c);
            self.cursor += 1;
            changed = true;
        }
        if changed {
            FieldEvent::Changed
        } else {
            FieldEvent::Ignored
        }
    }

    fn key(&mut self, k: EditKey) -> FieldEvent {
        let before = self.cursor;
        match k {
            EditKey::Left => self.cursor = self.cursor.saturating_sub(1),
            EditKey::Right => self.cursor = (self.cursor + 1).min(self.buf.len()),
            EditKey::Home => self.cursor = 0,
            EditKey::End => self.cursor = self.buf.len(),
            EditKey::Backspace => {
                if self.cursor == 0 {
                    return FieldEvent::Ignored;
                }
                self.cursor -= 1;
                self.buf.remove(self.cursor);
                return FieldEvent::Changed;
            }
            EditKey::Delete => {
                if self.cursor >= self.buf.len() {
                    return FieldEvent::Ignored;
                }
                self.buf.remove(self.cursor);
                return FieldEvent::Changed;
            }
            EditKey::Enter => {
                return if self.is_valid() { FieldEvent::Submit } else { FieldEvent::Ignored };
            }
            EditKey::Escape => return FieldEvent::Cancel,
            // Phím của danh sách kết quả, ô nhập một dòng không dùng.
            EditKey::Up | EditKey::Down | EditKey::Tab | EditKey::CtrlEnter => return FieldEvent::Ignored,
        }
        if self.cursor == before {
            FieldEvent::Ignored
        } else {
            FieldEvent::Changed
        }
    }

    /// Chữ để vẽ: che bằng `•` (mỗi ký tự một chấm, nên `cursor()` dùng được cho cả hai).
    pub fn display(&self, reveal: bool) -> String {
        if reveal {
            self.buf.iter().collect()
        } else {
            "•".repeat(self.buf.len())
        }
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn is_valid(&self) -> bool {
        let n = self.buf.len();
        match self.kind {
            FieldKind::WpaPassword => (WPA_MIN..=WPA_MAX).contains(&n),
            FieldKind::Search => n > 0,
        }
    }

    /// Trả nội dung rồi xoá sạch bộ đệm.
    pub fn take(&mut self) -> String {
        // Cấp đủ chỗ một lần: `collect` có thể cấp lại giữa chừng, để lại bản sao chưa xoá trong vùng nhớ đã trả.
        let mut s = String::with_capacity(self.buf.iter().map(|c| c.len_utf8()).sum());
        s.extend(self.buf.iter());
        self.clear();
        s
    }

    /// Ghi đè `'\0'` rồi làm rỗng.
    pub fn clear(&mut self) {
        // Ghi đè cả phần dư sau `len`: `Vec::remove` (Backspace/Delete) dời chữ sang trái nhưng
        // để lại bản cũ của ô cuối ngoài `len`. capacity == max_len nên `resize` không cấp lại.
        let cap = self.buf.capacity();
        self.buf.clear();
        self.buf.resize(cap, '\0');
        // Không cho trình biên dịch bỏ lượt ghi đè vì "không ai đọc lại".
        std::hint::black_box(&mut self.buf);
        self.buf.clear();
        self.cursor = 0;
    }
}

impl Drop for TextField {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Chỉ in loại, độ dài và con trỏ, không bao giờ in nội dung.
impl fmt::Debug for TextField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextField")
            .field("kind", &self.kind)
            .field("len", &self.buf.len())
            .field("cursor", &self.cursor)
            .finish()
    }
}

//! Gợi ý khi rê: một dòng cho mục mà cái tên chưa nói đủ (spec `2026-12-09-gon-chu-hover-design.md`).
//! Không có trong bảng = không có gợi ý. Tra lại từ hàng đang hiện mỗi lần cần, nên `Row` không mang thêm chữ.

use super::layout::{action_rects, header_button_rect, PanelLayout};
use super::widgets::{BoardCell, Row, Tile};
use super::{ai, bookmarks, customize, dashboard, PanelKind, WidgetId};
use crate::geometry::Rect;

/// Rê bao lâu thì hiện (ms).
pub const TIP_MS: u32 = 500;

const TILES: [(&str, &str); 14] = [
    ("Kệ file", "Thả file vào để giữ tạm, kéo ra app khác sau"),
    ("Tải media", "Tải link bằng yt-dlp, chỉ nội dung bạn có quyền tải"),
    ("Hẹn giờ", "Bấm để đếm 25 phút, bấm lại để huỷ"),
    ("Giữ máy thức", "Máy và màn hình không tự tắt"),
    ("Text Transform", "Đổi HOA/thường cho chữ vừa copy"),
    ("Image to text", "Khoanh vùng để lấy chữ · Win+Shift+T"),
    ("Lấy màu", "Copy mã HEX của một điểm · Win+Shift+C"),
    ("Thước đo", "Đo pixel trên màn hình · Win+Shift+M"),
    ("Claude", "Token đã dùng và hạn mức còn lại"),
    ("Dấu trang", "Mở nhanh web, thư mục, file"),
    ("Chỉnh ảnh", "Cắt, xoay, đổi cỡ; ảnh gốc giữ nguyên"),
    ("Quay màn hình", "Chỉ màn hình chính, không có tiếng"),
    ("Clipboard", "Các đoạn chữ trong Win+V"),
    ("Hẹn tắt máy", "Khi đã hẹn, bấm ô để huỷ"),
];

/// Tiêu đề và dòng chữ: so phần đầu, vì có dòng kèm số hoặc tên.
const TEXTS: [(PanelKind, &str, &str); 12] = [
    (PanelKind::Dashboard, "Claude Code · ", "Đọc từ log trên máy, không gửi đi đâu"),
    (PanelKind::Dashboard, "Hiệu chỉnh", "Lấy hai số % ở mục Usage của Claude"),
    (PanelKind::Dashboard, "Theo dự án", "Bấm dự án để xem file nạp đầu phiên"),
    (PanelKind::Dashboard, "Có file trên ", "File dài tốn token ở mọi phiên"),
    (PanelKind::Dashboard, "Nhóm trống", "Kéo một ô thả lên nhóm để thêm"),
    (PanelKind::Dashboard, "Tên nhóm", "Enter để lưu"),
    (PanelKind::Dashboard, "Hẹn tắt máy sau", "Vẫn tắt dù đã thoát WindyPill"),
    (PanelKind::Shutdown, "Hẹn tắt máy", "Vẫn tắt dù đã thoát WindyPill"),
    (PanelKind::Resize, "Chỉnh ảnh", "Luôn tạo file mới, ảnh gốc giữ nguyên"),
    (PanelKind::Battery, "Gói nguồn: ", "Chỉ đổi được chế độ ở gói Balanced"),
    (PanelKind::Customize, "Thanh dưới", "Cài đặt, app nền, nguồn, bàn phím, Start"),
    (PanelKind::Customize, "Thứ tự trang", "Trang App luôn đứng đầu"),
];

/// Nút và ô, gồm mọi nút chỉ có icon.
const WIDGETS: [(PanelKind, WidgetId, &str); 12] = [
    (PanelKind::Dashboard, ai::CALIBRATE, "Nhập % thật để số ước tính sát hơn"),
    (PanelKind::Dashboard, ai::CALIBRATE_INPUT, "Gõ \"- 54\" nếu chỉ chỉnh tuần"),
    (PanelKind::Dashboard, dashboard::MUSIC_PREV, "Bài trước"),
    (PanelKind::Dashboard, dashboard::MUSIC_PLAY, "Phát/Dừng"),
    (PanelKind::Dashboard, dashboard::MUSIC_NEXT, "Bài sau"),
    (PanelKind::Bookmarks, bookmarks::ADD, "Copy link hoặc đường dẫn trước"),
    (PanelKind::Customize, customize::OPACITY, "Độ mờ"),
    (PanelKind::Customize, customize::BRIGHTNESS, "Độ sáng"),
    (PanelKind::Customize, customize::PILL_WIDTH, "Chiều rộng"),
    (PanelKind::Customize, customize::PILL_HEIGHT, "Chiều cao"),
    (PanelKind::Customize, customize::LINE_THICKNESS, "Độ dày vạch"),
    (PanelKind::Customize, customize::LINE_WIDTH, "Chiều rộng vạch"),
];

fn tile_tip(title: &str) -> Option<&'static str> {
    TILES.iter().find(|t| t.0 == title).map(|t| t.1)
}

fn text_tip(kind: PanelKind, text: &str) -> Option<&'static str> {
    TEXTS.iter().find(|t| t.0 == kind && text.starts_with(t.1)).map(|t| t.2)
}

fn widget_tip(kind: PanelKind, id: WidgetId) -> Option<&'static str> {
    WIDGETS.iter().find(|t| t.0 == kind && t.1 == id).map(|t| t.2)
}

/// Mọi gợi ý kèm tên mục của nó (rỗng khi mục chỉ có icon).
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    TILES.into_iter().chain(TEXTS.into_iter().map(|t| (t.1, t.2))).chain(WIDGETS.into_iter().map(|t| ("", t.2)))
}

/// Gợi ý dưới con trỏ và khung của mục đó, cùng toạ độ khung nhìn (đã trừ cuộn) với `at`.
pub struct Tip {
    pub text: &'static str,
    pub rect: Rect,
}

/// `at`: con trỏ tính từ gốc khung nhìn, như `PanelLayout::hit`. Footer tự vẽ tên nút, không qua đây.
pub fn at(kind: PanelKind, rows: &[Row], layout: &PanelLayout, at: (i32, i32), scroll: i32, scale: f32) -> Option<Tip> {
    let (x, y) = at;
    if y < layout.header_bottom().unwrap_or(0) || y >= layout.page_viewport_height() {
        return None;
    }
    let y = y + scroll;
    let (row, r) = rows.iter().zip(&layout.rows).find(|(_, r)| r.contains(x, y))?;
    let r = *r;
    let tile = |mut tiles: Box<dyn Iterator<Item = &Tile> + '_>| {
        tiles.find_map(|t| {
            let c = layout.rect_of(t.id).filter(|c| c.contains(x, y))?;
            Some((tile_tip(&t.title)?, c))
        })
    };
    let (text, rect) = match row {
        Row::Board { cells, .. } => tile(Box::new(cells.iter().filter_map(|c| match c {
            BoardCell::Tool(t) => Some(t),
            BoardCell::Group(_) => None,
        }))),
        Row::TileGrid { tiles, .. } => tile(Box::new(tiles.iter())),
        Row::Header { title, .. } => text_tip(kind, title).map(|t| (t, r)),
        Row::HeaderAction { title, button } => {
            let b = header_button_rect(r, scale);
            if b.contains(x, y) { widget_tip(kind, button.id).map(|t| (t, b)) } else { text_tip(kind, title).map(|t| (t, r)) }
        }
        Row::Status { text, .. } => text_tip(kind, text).map(|t| (t, r)),
        Row::Slider { id, .. } | Row::Link { id, .. } | Row::Search { id, .. } | Row::Input { id, .. } => {
            widget_tip(kind, *id).map(|t| (t, r))
        }
        Row::Actions(buttons) => buttons
            .iter()
            .zip(action_rects(r, buttons.len(), scale))
            .find(|(_, c)| c.contains(x, y))
            .and_then(|(b, c)| Some((widget_tip(kind, b.id)?, c))),
        _ => None,
    }?;
    Some(Tip { text, rect: Rect { top: rect.top - scroll, bottom: rect.bottom - scroll, ..rect } })
}

/// Việc cần làm với timer một lần của gợi ý.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipCmd {
    Keep,
    Arm,
    Cancel,
}

/// Mục đang rê và gợi ý của nó đã tới lúc hiện chưa. Nhớ theo chữ, vì tool đang chạy dựng lại hàng mỗi giây.
#[derive(Default)]
pub struct TipHover {
    over: Option<&'static str>,
    shown: bool,
    /// Vừa bấm / cuộn trên mục này: im tới khi sang mục khác.
    muted: bool,
}

impl TipHover {
    pub fn point(&mut self, text: Option<&'static str>) -> TipCmd {
        if text == self.over {
            return TipCmd::Keep;
        }
        *self = TipHover { over: text, ..Default::default() };
        if text.is_some() { TipCmd::Arm } else { TipCmd::Cancel }
    }

    pub fn elapsed(&mut self) {
        self.shown = self.over.is_some() && !self.muted;
    }

    pub fn dismiss(&mut self) -> TipCmd {
        self.shown = false;
        self.muted = true;
        if self.over.is_some() { TipCmd::Cancel } else { TipCmd::Keep }
    }

    pub fn shown(&self) -> Option<&'static str> {
        self.over.filter(|_| self.shown)
    }
}

/// Chỗ đặt nhãn cỡ `size` cho mục `anchor`: phía trên, thiếu chỗ thì phía dưới, luôn trong `area`.
/// Mục hẹp hơn nhãn thì căn giữa; mục rộng (cả hàng) thì bám mép trái, nơi có chữ.
pub fn place(anchor: Rect, size: (i32, i32), gap: i32, area: Rect) -> Rect {
    let (w, h) = size;
    let left = if anchor.width() > w { anchor.left } else { (anchor.left + anchor.right - w) / 2 };
    let left = left.min(area.right - w).max(area.left);
    let above = anchor.top - gap - h;
    let top = if above >= area.top { above } else { anchor.bottom + gap };
    let top = top.min(area.bottom - h).max(area.top);
    Rect { left, top, right: left + w, bottom: top + h }
}
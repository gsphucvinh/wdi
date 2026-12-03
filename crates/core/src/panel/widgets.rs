//! Các loại hàng của bảng. Mọi icon là chuỗi SVG viewBox 24×24.

use std::fmt;

use super::WidgetId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub id: WidgetId,
    pub label: String,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Busy,
    Error,
}

/// Ô app của dải icon dashboard (trang 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppCell {
    pub id: WidgetId,
    /// Khoá icon app; render tra ảnh trong cache icon của island.
    pub icon: u64,
    pub name: String,
    /// Số cửa sổ của app (hiện số đếm khi > 1).
    pub count: usize,
    /// App đang có cửa sổ foreground (gạch xanh dưới icon).
    pub active: bool,
    /// App đang nháy cần chú ý (chấm cam).
    pub flashing: bool,
    /// Số thông báo Windows chưa xoá của app (huy hiệu đỏ góc dưới phải icon, như taskbar); 0 = không hiện.
    pub badge: usize,
}

/// Ô điều khiển nhanh (trang 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub id: WidgetId,
    pub icon: String,
    pub title: String,
    pub subtitle: String,
}

/// Id giả: chuột phải vùng trống của trang Tiện ích (không có hot, island tự gửi).
pub const BOARD_BG: WidgetId = WidgetId(0xE_0000);

/// Một món trên lưới Tiện ích.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardCell {
    Tool(Tile),
    Group(GroupCell),
}

/// Folder (nhóm) một ô: `icons` là tối đa bốn icon nhỏ bên trong, bấm cả ô để mở.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupCell {
    pub id: WidgetId,
    pub name: String,
    pub icons: Vec<String>,
}

#[derive(Clone, PartialEq)]
pub enum Row {
    /// Lưới trang Tiện ích 5 cột: ô lẻ và folder, mỗi món một ô; `plus` = ô `+` cuối.
    Board { cells: Vec<BoardCell>, plus: Option<WidgetId> },
    /// Tiêu đề bảng, có thể kèm nút gạt (id, đang bật).
    Header { title: String, toggle: Option<(WidgetId, bool)> },
    /// Tiêu đề kèm một nút nhỏ sát phải (ví dụ "Xoá tất cả" của trang Thông báo).
    HeaderAction { title: String, button: Button },
    /// Giá trị lớn (ví dụ phần trăm pin) và chú thích.
    BigValue { value: String, caption: String },
    /// Thanh trượt `value` 0..=1; `icon` là nút bên trái (ví dụ tắt tiếng); `label` là ô số bên phải.
    Slider { id: WidgetId, icon: (WidgetId, String), value: f32, label: String },
    /// Hàng danh sách; `trailing` là nút ở cuối hàng.
    Item {
        id: WidgetId,
        icon: String,
        title: String,
        subtitle: Option<String>,
        trailing: Option<Button>,
        selected: bool,
        enabled: bool,
    },
    /// Nút chọn một trong nhiều mức, chia đều bề ngang.
    Segmented { options: Vec<(WidgetId, String)>, selected: Option<usize> },
    /// Ô nhập một dòng: `display` là chữ đã che (hoặc hiện), `cursor` tính theo ký tự của `display`.
    Input { id: WidgetId, placeholder: String, display: String, cursor: usize, reveal: WidgetId, submit: Button },
    Status { text: String, tone: Tone },
    /// Hàng "Cài đặt …".
    Link { id: WidgetId, icon: String, title: String },
    Separator,
    /// Hàng nút chia đều bề ngang (vd. "Hoàn tác", "Áp dụng").
    Actions(Vec<Button>),
    /// Mẫu xem trước kích thước: viên thuốc idle `pill_dip` (rộng, cao DIP) và vạch thu nhỏ `line`
    /// (dày px vật lý, rộng DIP), vẽ đúng cỡ thật, căn giữa.
    Sample { pill_dip: (f32, f32), line: (u32, f32) },
    /// Ô tìm của dashboard (36 DIP): `display` là chữ đang gõ, `cursor` tính theo ký tự của `display`.
    Search { id: WidgetId, placeholder: String, display: String, cursor: usize, focused: bool },
    /// Dải icon app (ô 62 × 64 DIP, khe 8, tối đa 2 hàng): `apps` đã cắt sẵn theo `layout::app_capacity`;
    /// `more` = ô cuối `⋯ +N` (id, N).
    AppStrip { apps: Vec<AppCell>, more: Option<(WidgetId, usize)> },
    /// Lưới ô điều khiển nhanh 5 cột (ô cao 72 DIP, khe 8); `plus` = ô `+` cuối.
    TileGrid { tiles: Vec<Tile>, plus: Option<WidgetId> },
    /// Một kết quả tìm (36 DIP); `icon` là khoá icon render tra.
    Result { id: WidgetId, icon: Option<u64>, title: String, secondary: String, selected: bool },
    /// Lưới icon khay: render vẽ icon khay hiện có, hit-test trả `Hit::TrayIcon(id)`; số ô do người gọi
    /// truyền vào `layout::layout_panel_with`.
    TrayGrid,
    /// Footer chỉ icon (30 DIP): (id, SVG, tên hiện khi rê); `left` từ trái sang, `right` sát phải.
    Footer { left: Vec<(WidgetId, String, &'static str)>, right: Vec<(WidgetId, String, &'static str)> },
}

/// `Input.display` có thể là mật khẩu đang hiện: không in ra.
impl fmt::Debug for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Header { title, toggle } => {
                f.debug_struct("Header").field("title", title).field("toggle", toggle).finish()
            }
            Self::HeaderAction { title, button } => {
                f.debug_struct("HeaderAction").field("title", title).field("button", button).finish()
            }
            Self::BigValue { value, caption } => {
                f.debug_struct("BigValue").field("value", value).field("caption", caption).finish()
            }
            Self::Slider { id, icon, value, label } => f
                .debug_struct("Slider")
                .field("id", id)
                .field("icon", icon)
                .field("value", value)
                .field("label", label)
                .finish(),
            Self::Item { id, icon, title, subtitle, trailing, selected, enabled } => f
                .debug_struct("Item")
                .field("id", id)
                .field("icon", icon)
                .field("title", title)
                .field("subtitle", subtitle)
                .field("trailing", trailing)
                .field("selected", selected)
                .field("enabled", enabled)
                .finish(),
            Self::Segmented { options, selected } => {
                f.debug_struct("Segmented").field("options", options).field("selected", selected).finish()
            }
            Self::Input { id, placeholder, display: _, cursor, reveal, submit } => f
                .debug_struct("Input")
                .field("id", id)
                .field("placeholder", placeholder)
                .field("display", &"<redacted>")
                .field("cursor", cursor)
                .field("reveal", reveal)
                .field("submit", submit)
                .finish(),
            Self::Status { text, tone } => f.debug_struct("Status").field("text", text).field("tone", tone).finish(),
            Self::Link { id, icon, title } => {
                f.debug_struct("Link").field("id", id).field("icon", icon).field("title", title).finish()
            }
            Self::Separator => f.write_str("Separator"),
            Self::Actions(buttons) => f.debug_tuple("Actions").field(buttons).finish(),
            Self::Sample { pill_dip, line } => {
                f.debug_struct("Sample").field("pill_dip", pill_dip).field("line", line).finish()
            }
            Self::Search { id, placeholder, display, cursor, focused } => f
                .debug_struct("Search")
                .field("id", id)
                .field("placeholder", placeholder)
                .field("display", display)
                .field("cursor", cursor)
                .field("focused", focused)
                .finish(),
            Self::AppStrip { apps, more } => f.debug_struct("AppStrip").field("apps", apps).field("more", more).finish(),
            Self::Board { cells, plus } => f.debug_struct("Board").field("cells", &cells.len()).field("plus", plus).finish(),
            Self::TileGrid { tiles, plus } => f.debug_struct("TileGrid").field("tiles", tiles).field("plus", plus).finish(),
            Self::Result { id, icon, title, secondary, selected } => f
                .debug_struct("Result")
                .field("id", id)
                .field("icon", icon)
                .field("title", title)
                .field("secondary", secondary)
                .field("selected", selected)
                .finish(),
            Self::TrayGrid => f.write_str("TrayGrid"),
            Self::Footer { left, right } => f.debug_struct("Footer").field("left", left).field("right", right).finish(),
        }
    }
}

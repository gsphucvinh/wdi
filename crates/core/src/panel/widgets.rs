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

#[derive(Clone, PartialEq)]
pub enum Row {
    /// Tiêu đề bảng, có thể kèm nút gạt (id, đang bật).
    Header { title: String, toggle: Option<(WidgetId, bool)> },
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
}

/// `Input.display` có thể là mật khẩu đang hiện: không in ra.
impl fmt::Debug for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Header { title, toggle } => {
                f.debug_struct("Header").field("title", title).field("toggle", toggle).finish()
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
        }
    }
}

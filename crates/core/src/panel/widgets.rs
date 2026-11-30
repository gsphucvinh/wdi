//! Các loại hàng của bảng. Mọi icon là chuỗi SVG viewBox 24×24.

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

#[derive(Clone, Debug, PartialEq)]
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
}

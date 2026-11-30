//! Bố cục bảng: hàng xếp dọc từ trên xuống, toạ độ px tính từ gốc vùng nội dung bảng, chưa trừ cuộn.
//! Hàng chiếm bề ngang trừ lề hai bên; vùng nhận chuột (`Hot`) nằm trong hàng.

use super::widgets::{Button, Row};
use super::WidgetId;
use crate::geometry::{dip_to_px, Rect};

pub const PANEL_WIDTH_DIP: f32 = 380.0;
pub const PANEL_MAX_DIP: f32 = 360.0;
pub const ROW_DIP: f32 = 36.0;
pub const BIG_VALUE_DIP: f32 = 48.0;
pub const INPUT_DIP: f32 = 40.0;
pub const STATUS_DIP: f32 = 28.0;
pub const SEPARATOR_DIP: f32 = 9.0;
pub const PANEL_SIDE_PAD_DIP: f32 = 10.0;

/// Nút gạt của `Header`, sát phải.
const TOGGLE_DIP: f32 = 44.0;
/// Nút tắt tiếng bên trái `Slider`.
const SLIDER_ICON_DIP: f32 = 36.0;
/// Ô số bên phải `Slider`.
const SLIDER_LABEL_DIP: f32 = 44.0;
/// Nút cuối hàng `Item` và nút gửi của `Input`.
const BUTTON_DIP: f32 = 64.0;
/// Nút cuối hàng `Item` thụt vào so với mép trên/dưới/phải của hàng.
const BUTTON_INSET_DIP: f32 = 6.0;
/// Nút mắt (hiện/che) nằm trong mép phải ô nhập.
const REVEAL_DIP: f32 = 36.0;
/// Khoảng giữa ô nhập và nút gửi.
const INPUT_GAP_DIP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hot {
    pub id: WidgetId,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelLayout {
    pub rows: Vec<Rect>,
    /// Vùng nhận chuột; khi chồng nhau, vùng đứng trước thắng.
    pub hots: Vec<Hot>,
    pub content_height: i32,
    pub viewport_height: i32,
}

fn row_dip(row: &Row) -> f32 {
    match row {
        Row::BigValue { .. } => BIG_VALUE_DIP,
        Row::Input { .. } => INPUT_DIP,
        Row::Status { .. } => STATUS_DIP,
        Row::Separator => SEPARATOR_DIP,
        Row::Header { .. } | Row::Slider { .. } | Row::Item { .. } | Row::Segmented { .. } | Row::Link { .. } => ROW_DIP,
    }
}

/// Nút tắt vẫn có hot để nuốt cú bấm (không lọt xuống hàng bên dưới); model biết nút tắt và bỏ qua.
fn push_button(hots: &mut Vec<Hot>, b: &Button, rect: Rect) {
    hots.push(Hot { id: b.id, rect });
}

fn row_hots(row: &Row, r: Rect, scale: f32, hots: &mut Vec<Hot>) {
    let px = |dip: f32| dip_to_px(dip, scale);
    match row {
        Row::Header { toggle: Some((id, _)), .. } => {
            hots.push(Hot { id: *id, rect: Rect { left: r.right - px(TOGGLE_DIP), ..r } });
        }
        Row::Slider { id, icon: (icon_id, _), .. } => {
            let icon_right = r.left + px(SLIDER_ICON_DIP);
            hots.push(Hot { id: *icon_id, rect: Rect { right: icon_right, ..r } });
            hots.push(Hot { id: *id, rect: Rect { left: icon_right, right: r.right - px(SLIDER_LABEL_DIP), ..r } });
        }
        Row::Item { id, trailing, enabled: true, .. } => {
            if let Some(b) = trailing {
                let inset = px(BUTTON_INSET_DIP);
                let right = r.right - inset;
                let rect = Rect { left: right - px(BUTTON_DIP), top: r.top + inset, right, bottom: r.bottom - inset };
                push_button(hots, b, rect);
            }
            hots.push(Hot { id: *id, rect: r });
        }
        Row::Segmented { options, .. } => {
            let n = options.len() as i32;
            for (i, (id, _)) in options.iter().enumerate() {
                let i = i as i32;
                let left = r.left + r.width() * i / n;
                let right = r.left + r.width() * (i + 1) / n;
                hots.push(Hot { id: *id, rect: Rect { left, right, ..r } });
            }
        }
        Row::Input { id, reveal, submit, .. } => {
            let submit_left = r.right - px(BUTTON_DIP);
            let field_right = submit_left - px(INPUT_GAP_DIP);
            push_button(hots, submit, Rect { left: submit_left, ..r });
            hots.push(Hot { id: *reveal, rect: Rect { left: field_right - px(REVEAL_DIP), right: field_right, ..r } });
            hots.push(Hot { id: *id, rect: Rect { right: field_right, ..r } });
        }
        Row::Link { id, .. } => hots.push(Hot { id: *id, rect: r }),
        Row::Header { toggle: None, .. }
        | Row::Item { enabled: false, .. }
        | Row::BigValue { .. }
        | Row::Status { .. }
        | Row::Separator => {}
    }
}

/// Chiều cao mỗi hàng làm tròn riêng từ DIP; khung nhìn cao tối đa `PANEL_MAX_DIP`, dài hơn thì cuộn.
pub fn layout_panel(rows: &[Row], width_px: i32, scale: f32) -> PanelLayout {
    let pad = dip_to_px(PANEL_SIDE_PAD_DIP, scale);
    let mut rects = Vec::with_capacity(rows.len());
    let mut hots = Vec::new();
    let mut top = 0;
    for row in rows {
        let r = Rect { left: pad, top, right: width_px - pad, bottom: top + dip_to_px(row_dip(row), scale) };
        row_hots(row, r, scale, &mut hots);
        rects.push(r);
        top = r.bottom;
    }
    PanelLayout {
        rows: rects,
        hots,
        content_height: top,
        viewport_height: top.min(dip_to_px(PANEL_MAX_DIP, scale)),
    }
}

impl PanelLayout {
    /// `x, y` tính từ gốc khung nhìn; điểm ngoài khung nhìn không trúng gì.
    pub fn hit(&self, x: i32, y: i32, scroll: i32) -> Option<WidgetId> {
        if y < 0 || y >= self.viewport_height {
            return None;
        }
        let y = y + scroll;
        self.hots.iter().find(|h| h.rect.contains(x, y)).map(|h| h.id)
    }

    /// Kẹp cuộn vào 0..=(nội dung − khung nhìn); gọi lại sau mỗi lần nội dung đổi.
    pub fn clamp_scroll(&self, scroll: i32) -> i32 {
        scroll.clamp(0, (self.content_height - self.viewport_height).max(0))
    }

    pub fn rect_of(&self, id: WidgetId) -> Option<Rect> {
        self.hots.iter().find(|h| h.id == id).map(|h| h.rect)
    }
}

/// Giá trị 0..=1 của thanh trượt tại cột `x`.
pub fn slider_value_at(track: Rect, x: i32) -> f32 {
    if track.width() <= 0 {
        return 0.0;
    }
    ((x - track.left) as f32 / track.width() as f32).clamp(0.0, 1.0)
}

/// Toạ độ x của núm thanh trượt ứng với `value`.
pub fn slider_thumb_x(track: Rect, value: f32) -> f32 {
    track.left as f32 + value.clamp(0.0, 1.0) * track.width() as f32
}

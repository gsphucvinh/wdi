//! Bố cục bảng: hàng xếp dọc từ trên xuống, toạ độ px tính từ gốc vùng nội dung bảng, chưa trừ cuộn.
//! Hàng chiếm trọn bề ngang vùng nội dung (lề hai bên đã trừ ở `geometry::panel_content_rect`);
//! vùng nhận chuột (`Hot`) nằm trong hàng.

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
pub const TOGGLE_DIP: f32 = 44.0;
/// Nút tắt tiếng bên trái `Slider`.
pub const SLIDER_ICON_DIP: f32 = 36.0;
/// Ô số bên phải `Slider`.
pub const SLIDER_LABEL_DIP: f32 = 44.0;
/// Rãnh thanh trượt thụt vào so với vùng nhận chuột, mỗi bên (đủ cho nửa núm và một khoảng hở).
pub const SLIDER_TRACK_INSET_DIP: f32 = 10.0;
/// Nút cuối hàng `Item` và nút gửi của `Input`.
pub const BUTTON_DIP: f32 = 64.0;
/// Nút cuối hàng `Item` thụt vào so với mép trên/dưới/phải của hàng.
pub const BUTTON_INSET_DIP: f32 = 6.0;
/// Nút mắt (hiện/che) nằm trong mép phải ô nhập.
pub const REVEAL_DIP: f32 = 36.0;
/// Khoảng giữa ô nhập và nút gửi.
pub const INPUT_GAP_DIP: f32 = 8.0;
/// Hàng nút `Actions`: khoảng giữa hai nút, nút thụt trên/dưới so với hàng.
pub const ACTIONS_GAP_DIP: f32 = 8.0;
pub const ACTIONS_INSET_DIP: f32 = 4.0;
/// Hàng mẫu `Sample`: đủ cho viên thuốc cao nhất (34 DIP) + khoảng + vạch dày nhất (8 px).
pub const SAMPLE_DIP: f32 = 52.0;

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
    /// Con lăn: id hot (rãnh thanh trượt hoặc icon bên trái nó) → id thanh trượt nhận `PanelInput::Wheel`.
    pub wheel: Vec<(WidgetId, WidgetId)>,
    pub content_height: i32,
    pub viewport_height: i32,
}

fn row_dip(row: &Row) -> f32 {
    match row {
        Row::BigValue { .. } => BIG_VALUE_DIP,
        Row::Input { .. } => INPUT_DIP,
        Row::Status { .. } => STATUS_DIP,
        Row::Separator => SEPARATOR_DIP,
        Row::Sample { .. } => SAMPLE_DIP,
        Row::Header { .. }
        | Row::Slider { .. }
        | Row::Item { .. }
        | Row::Segmented { .. }
        | Row::Link { .. }
        | Row::Actions(_) => ROW_DIP,
    }
}

/// Ô của từng nút trong hàng `Actions` `r` (px): `n` nút rộng bằng nhau, cách nhau `ACTIONS_GAP_DIP`, thụt
/// trên/dưới `ACTIONS_INSET_DIP`; nút đầu sát trái, nút cuối sát phải. Vẽ và nhận chuột dùng chung.
pub fn action_rects(r: Rect, n: usize, scale: f32) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let n = n as i32;
    let gap = dip_to_px(ACTIONS_GAP_DIP, scale);
    let inset = dip_to_px(ACTIONS_INSET_DIP, scale);
    let room = (r.width() - gap * (n - 1)).max(0);
    (0..n)
        .map(|i| {
            let left = r.left + room * i / n + gap * i;
            let right = r.left + room * (i + 1) / n + gap * i;
            Rect { left, top: r.top + inset, right, bottom: r.bottom - inset }
        })
        .collect()
}

/// Nút tắt vẫn có hot để nuốt cú bấm (không lọt xuống hàng bên dưới); model biết nút tắt và bỏ qua.
fn push_button(hots: &mut Vec<Hot>, b: &Button, rect: Rect) {
    hots.push(Hot { id: b.id, rect });
}

/// Hot của hàng nhận con lăn thay cho cuộn bảng: (id hot, id thanh trượt).
fn row_wheel(row: &Row, wheel: &mut Vec<(WidgetId, WidgetId)>) {
    if let Row::Slider { id, icon: (icon_id, _), .. } = row {
        wheel.push((*id, *id));
        wheel.push((*icon_id, *id));
    }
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
        Row::Actions(buttons) => {
            for (b, rect) in buttons.iter().zip(action_rects(r, buttons.len(), scale)) {
                push_button(hots, b, rect);
            }
        }
        Row::Header { toggle: None, .. }
        | Row::Item { enabled: false, .. }
        | Row::BigValue { .. }
        | Row::Status { .. }
        | Row::Separator
        | Row::Sample { .. } => {}
    }
}

/// `width_px`: bề rộng vùng nội dung (đã trừ lề `PANEL_SIDE_PAD_DIP`, xem `panel_content_rect`);
/// hàng chiếm `0..width_px`, không thụt thêm.
/// Chiều cao mỗi hàng làm tròn riêng từ DIP; khung nhìn cao tối đa `PANEL_MAX_DIP`, dài hơn thì cuộn.
pub fn layout_panel(rows: &[Row], width_px: i32, scale: f32) -> PanelLayout {
    let mut rects = Vec::with_capacity(rows.len());
    let mut hots = Vec::new();
    let mut wheel = Vec::new();
    let mut top = 0;
    for row in rows {
        let r = Rect { left: 0, top, right: width_px, bottom: top + dip_to_px(row_dip(row), scale) };
        row_hots(row, r, scale, &mut hots);
        row_wheel(row, &mut wheel);
        rects.push(r);
        top = r.bottom;
    }
    PanelLayout {
        rows: rects,
        hots,
        wheel,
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

    /// Thanh trượt nhận con lăn khi chuột trúng hot `id` (rãnh/núm hoặc icon bên trái); `None` = cuộn bảng.
    pub fn wheel_target(&self, id: WidgetId) -> Option<WidgetId> {
        self.wheel.iter().find(|(hot, _)| *hot == id).map(|&(_, slider)| slider)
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

/// Rãnh vẽ của thanh trượt trong vùng nhận chuột `hot` (`rect_of` của id thanh trượt): thụt mỗi bên
/// `SLIDER_TRACK_INSET_DIP` để núm ở 0 và 1 không tràn ra ngoài. Bấm/kéo dùng chính rãnh này với
/// `slider_value_at`, nên điểm bấm trùng chỗ núm được vẽ.
pub fn slider_track(hot: Rect, scale: f32) -> Rect {
    let inset = dip_to_px(SLIDER_TRACK_INSET_DIP, scale).min(hot.width() / 2);
    Rect { left: hot.left + inset, right: hot.right - inset, ..hot }
}

/// Toạ độ x của núm thanh trượt ứng với `value`.
pub fn slider_thumb_x(track: Rect, value: f32) -> f32 {
    track.left as f32 + value.clamp(0.0, 1.0) * track.width() as f32
}

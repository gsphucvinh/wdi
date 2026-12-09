//! Logic thuần của hiệu ứng island: độ đậm từng phần nội dung theo trạng thái và tiến độ, cuộn bảng
//! bằng con lăn. Hình viên thuốc nội suy bằng `geometry::lerp_shape`; island chỉ ghép các hàm này.

use crate::geometry::{expanded_w_dip, input_region, window_height_for, PillState, Rect, Shape};
use crate::panel::layout::{PanelLayout, ROW_DIP};

/// Nội dung cũ mờ hẳn ở 40% đầu tiến độ; nội dung mới hiện ra trong 60% cuối.
pub const FADE_SPLIT: f32 = 0.4;
/// Mỗi nấc con lăn (`WHEEL_DELTA` = 120) cuộn bảng 3 hàng 36 DIP.
pub const WHEEL_ROWS: f32 = 3.0;
pub const WHEEL_DELTA: f32 = 120.0;
/// Phần nội dung coi như "đã hiện hẳn" (được nhận chuột) khi độ đậm từ mức này trở lên.
pub const LIVE_ALPHA: f32 = 0.99;

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Độ giãn ngang của hình: 0 = rộng như viên thuốc idle hiện hành (`idle_w` DIP), 1 = rộng như mở rộng/bảng (spring
/// nảy có thể vượt 1).
pub fn widen(shape: Shape, idle_w: f32) -> f32 {
    (shape.w - idle_w) / (expanded_w_dip() - idle_w).max(1.0)
}

/// Đồng hồ trượt khi chỗ của nó đổi (bật tool, có thông báo, hiện ngày) thay vì nhảy. Đơn vị DIP, tính từ tâm pill.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClockSlide {
    /// Chỗ đã vẽ ở khung gần nhất.
    drawn: f32,
    /// Độ lệch so với chỗ đúng lúc hiệu ứng bắt đầu.
    lag: f32,
}

impl ClockSlide {
    /// Một hiệu ứng đổi hình bắt đầu; `natural` là chỗ đúng của đồng hồ theo hình đang vẽ và cấu hình mới.
    pub fn retarget(&mut self, natural: f32) {
        self.lag = self.drawn - natural;
    }

    /// Chỗ vẽ ở tiến độ `p` của hiệu ứng (1 = đứng yên).
    pub fn at(&mut self, natural: f32, p: f32) -> f32 {
        self.drawn = natural + self.lag * (1.0 - p);
        self.drawn
    }
}

/// Độ đậm hàng 1 mở rộng (ngày, icon hệ thống) theo độ giãn: chỉ hiện khi gần giãn xong.
pub fn content_alpha(widen: f32) -> f32 {
    smoothstep(0.55, 0.95, widen)
}

/// Độ đậm của đồng hồ (hàng idle) theo độ nâng của hình: mờ hẳn ở nửa đầu đường từ idle lên vạch, nên khi
/// về idle chỉ hiện ở nửa cuối. Theo hình chứ không theo tiến độ: một lần vào vạch bị huỷ ngay (hình gần như
/// chưa đổi) không làm đồng hồ chớp.
pub fn clock_alpha(shape: Shape) -> f32 {
    1.0 - smoothstep(0.0, 0.5, shape.lift)
}

/// Phần "viên thuốc" của hình (shadow, viền mảnh): 1 ở mọi hình thường, 0 ở vạch (vạch chỉ có nền).
pub fn pill_alpha(shape: Shape) -> f32 {
    (1.0 - shape.lift).clamp(0.0, 1.0)
}

/// Độ đậm từng phần của một khung, 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alphas {
    pub row1: f32,
    pub tray: f32,
    /// Nội dung bảng đang mờ đi (bảng cũ khi đổi/đóng bảng).
    pub old_panel: f32,
    /// Nội dung bảng của trạng thái hiện tại.
    pub new_panel: f32,
}

fn shows_tray(s: PillState) -> bool {
    s == PillState::Expanded
}

fn is_panel(s: PillState) -> bool {
    matches!(s, PillState::Panel(_))
}

/// Độ đậm khi chuyển từ trạng thái `from` sang `to` ở tiến độ `p` (0 → 1, có thể vượt khi nảy),
/// với hình đang vẽ là `shape`. `from == to` là trạng thái đứng yên (hoặc chỉ đổi chiều cao bảng).
///
/// - Hàng 1 theo độ giãn ngang (như hiệu ứng idle ↔ mở rộng cũ): luôn đủ khi rộng 380 DIP.
/// - Hàng khay: idle ↔ mở rộng theo độ giãn; mở rộng ↔ bảng thì mờ đi ở 40% đầu / hiện ra ở 60% cuối.
/// - Bảng: bảng cũ mờ đi ở 40% đầu, bảng mới hiện ra ở 60% cuối; cùng một bảng thì giữ nguyên.
///
/// `idle_w`: bề rộng viên thuốc idle hiện hành (DIP). `shown`: bảng cũ đang đậm bao nhiêu lúc bắt đầu chuyển (dưới 1
/// khi nó chưa kịp hiện hết), để độ đậm đi tiếp từ đó.
pub fn alphas(from: PillState, to: PillState, p: f32, shape: Shape, idle_w: f32, shown: f32) -> Alphas {
    let open = content_alpha(widen(shape, idle_w));
    let fade_out = 1.0 - smoothstep(0.0, FADE_SPLIT, p);
    let fade_in = smoothstep(FADE_SPLIT, 1.0, p);
    let tray = match (shows_tray(from), shows_tray(to)) {
        (true, true) => 1.0,
        (false, false) => 0.0,
        // Thu về idle: hàng khay theo độ giãn như hàng 1.
        (true, false) if to == PillState::Idle => 1.0,
        (true, false) => fade_out,
        (false, true) if from == PillState::Idle => 1.0,
        (false, true) => fade_in,
    };
    let new_panel = match (is_panel(to), from == to) {
        (false, _) => 0.0,
        (true, true) => 1.0,
        (true, false) => fade_in,
    };
    let old_panel = if is_panel(from) && from != to { fade_out * shown } else { 0.0 };
    Alphas { row1: open, tray: tray * open, old_panel, new_panel }
}

/// Vị trí và cỡ hai cửa sổ của island trong toạ độ khung (gốc = góc trên trái của `window_size_max`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowPlan {
    /// Cửa sổ nhận chuột: đúng hình chữ nhật bao viên thuốc (đã gồm cột/hàng mép phải/dưới).
    pub input: Rect,
    /// Bán kính góc (px) của vùng bo trong cửa sổ nhận chuột.
    pub radius: i32,
    /// Chiều cao cửa sổ vẽ (rộng bằng khung, sát mép trên).
    pub visual_h: i32,
}

/// Cỡ hai cửa sổ cho hình đang vẽ `shape`:
/// - `anim = Some((from, to))` khi đang đổi hình: cửa sổ vẽ cao `window_height_for(from, to)` (đủ cho nảy);
///   yên thì `window_height_for(shape, shape)`; không bao giờ cao hơn khung `frame_h`.
/// - cửa sổ nhận chuột theo `input_region(shape)`; `rest_region` (vd. `idle_region` khi idle đứng yên) thay
///   cho nó khi không có hiệu ứng.
pub fn window_plan(
    shape: Shape,
    anim: Option<(Shape, Shape)>,
    rest_region: Option<(Rect, i32)>,
    scale: f32,
    frame_h: i32,
) -> WindowPlan {
    let visual_h = match anim {
        Some((from, to)) => window_height_for(from, to, scale),
        None => window_height_for(shape, shape, scale),
    }
    .min(frame_h);
    let (r, radius) = match (anim, rest_region) {
        (None, Some(rest)) => rest,
        _ => input_region(shape, scale),
    };
    // Vùng gồm cả cột/hàng `right`/`bottom` (như `CreateRoundRectRgn(.., right + 1, bottom + 1)`).
    let input = Rect { left: r.left, top: r.top, right: r.right + 1, bottom: r.bottom + 1 };
    WindowPlan { input, radius, visual_h }
}

/// Độ cuộn mới (px, đã kẹp) sau một lần `WM_MOUSEWHEEL` với `delta` gốc (dương = lăn lên = cuộn lên).
pub fn wheel_scroll(layout: &PanelLayout, scroll: i32, delta: i16, scale: f32) -> i32 {
    let step = WHEEL_ROWS * ROW_DIP * scale;
    let d = -(delta as f32) / WHEEL_DELTA * step;
    layout.clamp_scroll(scroll + d.round() as i32)
}

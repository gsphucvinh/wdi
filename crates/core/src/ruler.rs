//! Logic thuần của Thước đo pixel: từ điểm đang trỏ, lan ra bốn phía tới mép tương phản.

use crate::screen_tools::Rgb;

/// Chênh lệch kênh màu (0..=255) mà vẫn coi là cùng một vùng.
pub const TOLERANCE_DEFAULT: u8 = 30;
pub const TOLERANCE_STEP: u8 = 5;
pub const TOLERANCE_MAX: u8 = 150;
/// Kéo ngắn hơn ngần này (px, cả hai chiều) coi là bấm.
pub const DRAG_MIN_PX: u32 = 4;

/// Đoạn đo qua một điểm: bốn toạ độ là pixel cuối cùng còn trong vùng (tính cả).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

impl Span {
    pub fn width(self) -> u32 {
        self.right.abs_diff(self.left) + 1
    }

    pub fn height(self) -> u32 {
        self.bottom.abs_diff(self.top) + 1
    }
}

fn differs(a: Rgb, b: Rgb, tolerance: u8) -> bool {
    a.r.abs_diff(b.r) > tolerance || a.g.abs_diff(b.g) > tolerance || a.b.abs_diff(b.b) > tolerance
}

/// Đo qua (`x`, `y`): `pixel` trả `None` ngoài ảnh. Mép là pixel đầu tiên khác màu điểm gốc quá `tolerance`.
pub fn edge_span(pixel: impl Fn(i32, i32) -> Option<Rgb>, x: i32, y: i32, tolerance: u8) -> Option<Span> {
    let base = pixel(x, y)?;
    let walk = |dx: i32, dy: i32| {
        let (mut cx, mut cy) = (x, y);
        while pixel(cx + dx, cy + dy).is_some_and(|c| !differs(base, c, tolerance)) {
            cx += dx;
            cy += dy;
        }
        (cx, cy)
    };
    Some(Span { left: walk(-1, 0).0, right: walk(1, 0).0, top: walk(0, -1).1, bottom: walk(0, 1).1 })
}

/// Khung kéo tay từ `a` tới `b` (tính cả hai pixel đầu mút); `None` khi chỉ là bấm.
pub fn drag_size(a: (i32, i32), b: (i32, i32)) -> Option<(u32, u32)> {
    let (dx, dy) = (a.0.abs_diff(b.0), a.1.abs_diff(b.1));
    (dx >= DRAG_MIN_PX || dy >= DRAG_MIN_PX).then(|| (dx + 1, dy + 1))
}

/// Mức dung sai mới sau một nấc con lăn.
pub fn wheel_tolerance(current: u8, up: bool) -> u8 {
    if up {
        current.saturating_add(TOLERANCE_STEP).min(TOLERANCE_MAX)
    } else {
        current.saturating_sub(TOLERANCE_STEP)
    }
}

/// Chữ hiện cạnh con trỏ.
pub fn label(w: u32, h: u32) -> String {
    format!("{w} × {h}")
}

/// Chữ vào clipboard (ASCII, dán được vào công cụ thiết kế).
pub fn clipboard_text(w: u32, h: u32) -> String {
    format!("{w} x {h}")
}

//! Hình học của dải AppBar, viên thuốc và hit-test. Đơn vị: DIP cho hằng số,
//! pixel vật lý cho mọi `Rect` trả về.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillState {
    Idle,
    Expanded,
}

pub const STRIP_HEIGHT_DIP: f32 = 32.0;
pub const PILL_IDLE_DIP: (f32, f32) = (120.0, 32.0);
pub const PILL_IDLE_RADIUS_DIP: f32 = 16.0;
pub const PILL_EXPANDED_DIP: (f32, f32) = (360.0, 84.0);
pub const PILL_EXPANDED_RADIUS_DIP: f32 = 28.0;
pub const WINDOW_MARGIN_DIP: f32 = 16.0;
pub const TRAY_ICON_DIP: f32 = 20.0;
pub const TRAY_ICON_GAP_DIP: f32 = 8.0;
pub const TRAY_ROW_TOP_DIP: f32 = 44.0;

pub fn dip_to_px(dip: f32, scale: f32) -> i32 {
    (dip * scale).round() as i32
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Dải AppBar ở mép trên màn hình.
pub fn appbar_rect(monitor: Rect, scale: f32) -> Rect {
    Rect {
        left: monitor.left,
        top: monitor.top,
        right: monitor.right,
        bottom: monitor.top + dip_to_px(STRIP_HEIGHT_DIP, scale),
    }
}

/// Kích thước cửa sổ island (px): đủ chứa viên thuốc mở rộng + lề.
fn window_size(scale: f32) -> (i32, i32) {
    (
        dip_to_px(PILL_EXPANDED_DIP.0 + 2.0 * WINDOW_MARGIN_DIP, scale),
        dip_to_px(PILL_EXPANDED_DIP.1 + WINDOW_MARGIN_DIP, scale),
    )
}

/// Cửa sổ island (toạ độ màn hình), căn giữa ngang, sát mép trên.
pub fn island_window_rect(monitor: Rect, scale: f32) -> Rect {
    let (w, h) = window_size(scale);
    let left = monitor.left + (monitor.width() - w) / 2;
    Rect { left, top: monitor.top, right: left + w, bottom: monitor.top + h }
}

/// Hình chữ nhật viên thuốc (toạ độ cửa sổ) và bán kính góc (px) tại `progress`
/// (0 = Idle, 1 = Expanded, > 1 khi spring vượt). Kẹp trong cửa sổ.
pub fn pill_clip_at(progress: f32, scale: f32) -> (Rect, f32) {
    let (win_w, win_h) = window_size(scale);
    let w = lerp(PILL_IDLE_DIP.0, PILL_EXPANDED_DIP.0, progress) * scale;
    let h = lerp(PILL_IDLE_DIP.1, PILL_EXPANDED_DIP.1, progress) * scale;
    let radius = lerp(PILL_IDLE_RADIUS_DIP, PILL_EXPANDED_RADIUS_DIP, progress) * scale;
    let left = ((win_w as f32 - w) / 2.0).round() as i32;
    let right = left + w.round() as i32;
    let bottom = h.round() as i32;
    let rect = Rect {
        left: left.clamp(0, win_w),
        top: 0,
        right: right.clamp(0, win_w),
        bottom: bottom.clamp(0, win_h),
    };
    (rect, radius)
}

/// Ô icon khay thứ `index` (toạ độ cửa sổ) trong viên thuốc mở rộng.
pub fn tray_icon_slot(index: usize, scale: f32) -> Rect {
    let x = WINDOW_MARGIN_DIP + 16.0 + index as f32 * (TRAY_ICON_DIP + TRAY_ICON_GAP_DIP);
    Rect {
        left: dip_to_px(x, scale),
        top: dip_to_px(TRAY_ROW_TOP_DIP, scale),
        right: dip_to_px(x + TRAY_ICON_DIP, scale),
        bottom: dip_to_px(TRAY_ROW_TOP_DIP + TRAY_ICON_DIP, scale),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Hit {
    Transparent,
    Pill,
    TrayIcon(usize),
}

/// Điểm có nằm trong hình chữ nhật bo góc không (khớp với vùng `SetWindowRgn`).
fn in_rounded(r: Rect, radius: f32, x: i32, y: i32) -> bool {
    if !r.contains(x, y) {
        return false;
    }
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let rad = radius.min(r.width() as f32 / 2.0).min(r.height() as f32 / 2.0);
    let cx = px.clamp(r.left as f32 + rad, r.right as f32 - rad);
    let cy = py.clamp(r.top as f32 + rad, r.bottom as f32 - rad);
    let (dx, dy) = (px - cx, py - cy);
    dx * dx + dy * dy <= rad * rad
}

/// `x, y` là toạ độ cửa sổ.
pub fn hit_test(x: i32, y: i32, state: PillState, scale: f32, icon_count: usize) -> Hit {
    match state {
        PillState::Idle => {
            let (r, rad) = pill_clip_at(0.0, scale);
            if in_rounded(r, rad, x, y) { Hit::Pill } else { Hit::Transparent }
        }
        PillState::Expanded => {
            if let Some(i) = (0..icon_count).find(|&i| tray_icon_slot(i, scale).contains(x, y)) {
                return Hit::TrayIcon(i);
            }
            let (r, rad) = pill_clip_at(1.0, scale);
            if in_rounded(r, rad, x, y) { Hit::Pill } else { Hit::Transparent }
        }
    }
}

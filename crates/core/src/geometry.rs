//! Hình học của dải AppBar, viên thuốc, nội dung và hit-test. Hằng số tính bằng DIP;
//! mọi toạ độ trả về là pixel vật lý trong cửa sổ island (trừ khi ghi khác).
//!
//! ```text
//!  cửa sổ island (ngang: viên thuốc mở rộng + lề shadow hai bên; dọc: + lề shadow dưới)
//!  ┌───────────────────────────────────────────────┐
//!  │          ╭──────── idle 128×26 ────────╮       │  ← cách mép trên PILL_TOP
//!  │   ╭──────┴─────────────────────────────┴──╮    │
//!  │   │ Thứ 2, 30/11      20:37      🔊 📶 🔋 │    │  hàng 1 = đúng hàng của idle (1b: mở rộng chỉ
//!  │   ╰───────────────────────────────────────╯    │  còn hàng này; icon khay ở dashboard ⌃)
//!  │              (shadow)                          │
//!  └───────────────────────────────────────────────┘
//! ```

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
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Hình chữ nhật số thực (px) dùng để vẽ trong lúc hiệu ứng.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectF {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }
}

use crate::appearance::{Appearance, PILL_HEIGHT_RANGE, PILL_WIDTH_RANGE};
use crate::panel::layout::{PanelLayout, PANEL_MAX_DIP, PANEL_SIDE_PAD_DIP};
use crate::panel::{PanelKind, WidgetId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillState {
    Idle,
    Expanded,
    /// Bảng hệ thống đang mở: hàng 1 giữ nguyên, hàng khay ẩn, nội dung bảng dưới hàng 1.
    Panel(PanelKind),
    /// Tự ẩn: vạch mảnh sát mép trên (`shape_line`), không chữ, không icon.
    Line,
}

pub const PILL_TOP_DIP: f32 = 3.0;
pub const PILL_IDLE_DIP: (f32, f32) = (128.0, 26.0);
/// Viên thuốc mở rộng (rê 300 ms): một hàng, đúng hàng 1 (đồng hồ, ngày, icon hệ thống); không còn hàng khay.
pub const PILL_EXPANDED_DIP: (f32, f32) = (380.0, 26.0);
pub const PILL_IDLE_RADIUS_DIP: f32 = 13.0;
/// Bán kính góc của bảng và dashboard (viên thuốc mở rộng một hàng bo tròn hai đầu).
pub const PILL_EXPANDED_RADIUS_DIP: f32 = 22.0;
/// Dashboard (1b): rộng 540 DIP; bảng hệ thống giữ `PILL_EXPANDED_DIP.0`.
pub const DASHBOARD_WIDTH_DIP: f32 = 540.0;
/// Dashboard cao tối đa 60% chiều cao vùng làm việc của màn hình chứa island.
pub const DASHBOARD_MAX_HEIGHT_PCT: i32 = 60;
/// Lề trong của viên thuốc mở rộng.
pub const CONTENT_PAD_DIP: f32 = 18.0;
/// Icon khay (lưới `Row::TrayGrid` của dashboard): cỡ danh nghĩa; khoảng giữa các icon (cũng là phần nới ra của ô icon hệ thống khi bấm).
pub const TRAY_ICON_DIP: f32 = 20.0;
pub const TRAY_ICON_GAP_DIP: f32 = 10.0;
/// Icon hệ thống (âm lượng, mạng, pin) ở góc phải hàng 1.
pub const SYS_ICON_DIP: f32 = 18.0;
pub const SYS_ICON_GAP_DIP: f32 = 10.0;
/// Shadow chỉ hiện khi mở rộng: độ nhoè (σ), độ lệch xuống.
pub const SHADOW_BLUR_DIP: f32 = 9.0;
pub const SHADOW_OFFSET_DIP: f32 = 4.0;
/// Lề cửa sổ chứa shadow (≈ 3σ + độ lệch).
pub const SHADOW_MARGIN_DIP: f32 = 30.0;
/// Spring vượt tối đa ~4,6%: cửa sổ đủ cho 6%.
pub const OVERSHOOT_MAX: f32 = 1.06;
/// Bảng: khoảng giữa hàng 1 và nội dung, lề dưới nội dung.
pub const PANEL_TOP_GAP_DIP: f32 = 6.0;
pub const PANEL_BOTTOM_PAD_DIP: f32 = 10.0;

/// Chiều cao hàng 1 (DIP) = chiều cao viên thuốc idle đang cấu hình: viên thuốc kéo dài, bảng và dashboard
/// phải cao đúng bằng idle (không nhảy cao khi rê). 0 bit = chưa đặt → `PILL_IDLE_DIP.1`. Island đặt khi giao
/// diện đổi lúc idle/vạch, hoặc khi bảng đóng về idle (không đổi giữa chừng một bảng đang mở).
static ROW_DIP_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn set_row_height_dip(h: f32) {
    let h = h.max(PILL_HEIGHT_RANGE.0).min(PILL_HEIGHT_RANGE.1);
    let h = if h.is_finite() { h } else { PILL_IDLE_DIP.1 };
    ROW_DIP_BITS.store(h.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn row_height_dip() -> f32 {
    match ROW_DIP_BITS.load(std::sync::atomic::Ordering::Relaxed) {
        0 => PILL_IDLE_DIP.1,
        b => f32::from_bits(b),
    }
}

/// Chỗ dư (DIP) trong cửa sổ cho hàng 1 cao nhất cấu hình cho phép so với mặc định.
fn row_slack_dip() -> f32 {
    (PILL_HEIGHT_RANGE.1 - PILL_IDLE_DIP.1).max(0.0)
}

/// Hình viên thuốc (DIP): rộng, cao, bán kính góc, độ nâng.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    /// 0 = mép trên cách mép màn hình `PILL_TOP_DIP` (mọi hình trừ vạch); 1 = sát mép trên (vạch, y = 0).
    pub lift: f32,
}

// --- Huy hiệu thông báo trên viên thuốc idle: [icon app + số | vạch | đồng hồ | đếm ngược] ---

/// Cỡ icon app, khoảng giữa các icon, khoảng trước/sau vạch ngăn, lề trái của vùng huy hiệu (DIP). Lề và bước
/// icon trùng cụm app của hàng 1, nên icon idle trượt theo mép trái vào đúng chỗ trong cụm khi viên thuốc giãn.
pub const BADGE_ICON_DIP: f32 = 16.0;
pub const BADGE_GAP_DIP: f32 = 8.0;
pub const BADGE_DIVIDER_PAD_DIP: f32 = 8.0;
pub const BADGE_LEFT_PAD_DIP: f32 = CONTENT_PAD_DIP;
/// Số app tối đa hiện trên pill.
pub const BADGE_MAX_APPS: usize = 3;

/// Phần rộng thêm (DIP) của viên thuốc idle cho `n` icon huy hiệu: 0 khi không có icon.
pub fn badge_ext_for(n: usize) -> f32 {
    if n == 0 {
        return 0.0;
    }
    let n = n.min(BADGE_MAX_APPS) as f32;
    BADGE_DIVIDER_PAD_DIP * 2.0 + 1.0 + n * BADGE_ICON_DIP + (n - 1.0) * BADGE_GAP_DIP + BADGE_LEFT_PAD_DIP
}

static BADGE_EXT_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static TIMER_EXT_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static CLOCK_WIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Phần rộng thêm (DIP) của viên thuốc khi có đếm ngược Hẹn giờ (biểu tượng + `mm:ss`).
pub const TIMER_EXT_DIP: f32 = 58.0;
/// Nửa rộng chữ giờ (DIP): chỉ giờ / giờ kèm ngày. Đo ước lượng, đủ để tránh đè lên cụm icon app và đếm ngược.
pub const CLOCK_HALF_DIP: f32 = 24.0;
pub const CLOCK_HALF_WIDE_DIP: f32 = 48.0;
/// Phần rộng thêm (DIP) của viên thuốc mở rộng khi đồng hồ kèm ngày.
pub const CLOCK_WIDE_EXTRA_DIP: f32 = 52.0;

/// Island đặt khi có / hết đếm ngược Hẹn giờ.
pub fn set_timer_ext_dip(on: bool) {
    let ext = if on { TIMER_EXT_DIP } else { 0.0 };
    TIMER_EXT_BITS.store(ext.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn timer_ext_dip() -> f32 {
    f32::from_bits(TIMER_EXT_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

/// Island đặt khi chữ giờ kèm ngày (dài hơn).
pub fn set_clock_wide(wide: bool) {
    CLOCK_WIDE.store(wide, std::sync::atomic::Ordering::Relaxed);
}

pub fn clock_wide() -> bool {
    CLOCK_WIDE.load(std::sync::atomic::Ordering::Relaxed)
}

fn clock_half_dip() -> f32 {
    if clock_wide() { CLOCK_HALF_WIDE_DIP } else { CLOCK_HALF_DIP }
}

/// Rộng (DIP) vùng đồng hồ của viên thuốc idle khi có huy hiệu / đếm ngược.
fn clock_area_dip() -> f32 {
    if clock_wide() { PILL_IDLE_DIP.0 } else { BADGE_CLOCK_AREA_DIP }
}

/// Island đặt khi danh sách huy hiệu đổi (`badge_ext_for`); mọi hình idle rộng thêm đúng chừng đó.
pub fn set_badge_ext_dip(ext: f32) {
    let ext = if ext.is_finite() { ext.max(0.0) } else { 0.0 };
    BADGE_EXT_BITS.store(ext.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// Phần rộng thêm của viên thuốc idle: huy hiệu thông báo cộng đếm ngược.
pub fn badge_ext_dip() -> f32 {
    f32::from_bits(BADGE_EXT_BITS.load(std::sync::atomic::Ordering::Relaxed)) + timer_ext_dip()
}

/// Ô icon huy hiệu thứ `index` trong `count` (px) của viên thuốc hình `shape`, từ mép trái sang phải; dọc theo hàng 1.
pub fn badge_slot(index: usize, count: usize, shape: Shape, scale: f32) -> Rect {
    let pill = to_rect(pill_rect(shape, scale, true).0);
    let size = dip_to_px(BADGE_ICON_DIP, scale);
    let pitch = size + dip_to_px(BADGE_GAP_DIP, scale);
    let count = count.min(BADGE_MAX_APPS).max(1);
    let left = pill.left + dip_to_px(BADGE_LEFT_PAD_DIP, scale) + index.min(count - 1) as i32 * pitch;
    let (top, bottom) = row1(scale);
    let top = ((top + bottom) / 2.0 - size as f32 / 2.0).round() as i32;
    Rect { left, top, right: left + size, bottom: top + size }
}

/// Hoành độ (px) của vạch ngăn giữa vùng icon và đồng hồ, trong viên thuốc hình `shape`.
pub fn badge_divider_x(count: usize, shape: Shape, scale: f32) -> i32 {
    let count = count.min(BADGE_MAX_APPS).max(1);
    badge_slot(count - 1, count, shape, scale).right + dip_to_px(BADGE_DIVIDER_PAD_DIP, scale)
}

/// Rộng (DIP) của viên thuốc mở rộng một hàng / bảng hệ thống: 380 cộng phần rộng thêm cho huy hiệu, đếm ngược, ngày;
/// không rộng hơn dashboard (mọi thứ vẫn đủ chỗ ở cỡ đó), để hàng 1 không bao giờ dài hơn bảng đang chứa nó.
pub fn expanded_w_dip() -> f32 {
    let full = PILL_EXPANDED_DIP.0 + badge_ext_dip() + if clock_wide() { CLOCK_WIDE_EXTRA_DIP } else { 0.0 };
    full.min(DASHBOARD_WIDTH_DIP)
}

/// Vùng đồng hồ (DIP) của viên thuốc idle khi có huy hiệu: vừa chữ, không để lề trái quá rộng.
pub const BADGE_CLOCK_AREA_DIP: f32 = 84.0;

/// Viên thuốc idle mặc định (128×26). Island dùng `shape_idle_for(&look)`.
pub fn shape_idle() -> Shape {
    Shape { w: PILL_IDLE_DIP.0, h: PILL_IDLE_DIP.1, radius: PILL_IDLE_RADIUS_DIP, lift: 0.0 }
}

/// Viên thuốc idle theo cấu hình: rộng `pill_width_dip`, cao `pill_height_dip` (đã kẹp), bán kính nửa chiều cao.
/// Chỉ hình Idle đổi theo cấu hình; Expanded/Panel (và hàng 1 của chúng) giữ hằng số.
pub fn shape_idle_for(a: &Appearance) -> Shape {
    let a = a.clamped();
    let ext = badge_ext_dip();
    // Có huy hiệu: vùng đồng hồ co vừa chữ (không quá `BADGE_CLOCK_AREA_DIP`) rồi cộng vùng huy hiệu.
    let w = if ext > 0.0 { a.pill_width_dip.min(clock_area_dip()) + ext } else { a.pill_width_dip };
    Shape { w, h: a.pill_height_dip, radius: a.pill_height_dip / 2.0, lift: 0.0 }
}

/// Hình idle nhỏ nhất cấu hình cho phép: cửa sổ phải đủ cho spring nảy từ hình này (nảy xa nhất).
fn smallest_idle() -> Shape {
    let (w, h) = (PILL_WIDTH_RANGE.0, PILL_HEIGHT_RANGE.0);
    Shape { w, h, radius: h / 2.0, lift: 0.0 }
}

/// Mở rộng một hàng: bo tròn hai đầu (bán kính nửa chiều cao).
pub fn shape_expanded() -> Shape {
    let h = row_height_dip();
    Shape { w: expanded_w_dip(), h, radius: h / 2.0, lift: 0.0 }
}

/// Vạch của trạng thái `Line`: cao `line_thickness_px` pixel vật lý, rộng `line_width_dip`, bán kính = nửa
/// chiều cao, sát mép trên (y = 0), căn giữa ngang như viên thuốc.
pub fn shape_line(a: &Appearance, scale: f32) -> Shape {
    let h = a.line_thickness_px as f32 / scale;
    Shape { w: a.line_width_dip, h, radius: h / 2.0, lift: 1.0 }
}

/// Bảng có vùng nội dung cao `content_dip` (đã kẹp theo `PANEL_MAX_DIP` bởi người gọi).
pub fn shape_panel(content_dip: f32) -> Shape {
    Shape {
        w: expanded_w_dip(),
        h: row_height_dip() + PANEL_TOP_GAP_DIP + content_dip + PANEL_BOTTOM_PAD_DIP,
        radius: PILL_EXPANDED_RADIUS_DIP,
        lift: 0.0,
    }
}

/// Dashboard có vùng nội dung cao `content_dip`: như `shape_panel` nhưng rộng `DASHBOARD_WIDTH_DIP`.
pub fn shape_dashboard(content_dip: f32) -> Shape {
    Shape { w: DASHBOARD_WIDTH_DIP, ..shape_panel(content_dip) }
}

/// Hình của bảng `kind`: dashboard rộng 540 DIP, bảng khác như `shape_panel`.
pub fn shape_for_panel(kind: PanelKind, content_dip: f32) -> Shape {
    match kind {
        PanelKind::Dashboard => shape_dashboard(content_dip),
        PanelKind::Volume
        | PanelKind::Battery
        | PanelKind::Network
        | PanelKind::Bluetooth
        | PanelKind::Brightness
        | PanelKind::Colors
        | PanelKind::Calendar
        | PanelKind::Downloads
        | PanelKind::Bookmarks
        | PanelKind::Stopwatch
        | PanelKind::Timer
        | PanelKind::Shutdown
        | PanelKind::Recorder
        | PanelKind::Resize
        | PanelKind::ScreenRecorder
        | PanelKind::ClipHistory
        | PanelKind::Shelf
        | PanelKind::MediaDl
        | PanelKind::Customize => {
            shape_panel(content_dip)
        }
    }
}

/// Chiều cao tối đa (px) của dashboard trên màn hình có vùng làm việc cao `work_area_h` px (60%).
pub fn dashboard_max_height_px(work_area_h: i32) -> i32 {
    work_area_h.max(0) * DASHBOARD_MAX_HEIGHT_PCT / 100
}

/// Chiều cao tối đa (px) của vùng nội dung dashboard (khung nhìn của `PanelLayout`) để cả dashboard (hàng 1 +
/// khoảng trên + nội dung + lề dưới) không quá 60% vùng làm việc cao `work_area_h` px. Không âm.
pub fn dashboard_content_max_px(work_area_h: i32, scale: f32) -> i32 {
    let chrome = dip_to_px(row_height_dip() + PANEL_TOP_GAP_DIP + PANEL_BOTTOM_PAD_DIP, scale);
    (dashboard_max_height_px(work_area_h) - chrome).max(0)
}

/// Rộng, cao theo `t` (có thể vượt 1 khi spring nảy); bán kính và độ nâng theo `t` kẹp 0..=1 (vạch không
/// bao giờ vượt lên trên mép màn hình).
pub fn lerp_shape(a: Shape, b: Shape, t: f32) -> Shape {
    let k = t.clamp(0.0, 1.0);
    Shape { w: lerp(a.w, b.w, t), h: lerp(a.h, b.h, t), radius: lerp(a.radius, b.radius, k), lift: lerp(a.lift, b.lift, k) }
}

pub fn dip_to_px(dip: f32, scale: f32) -> i32 {
    (dip * scale).round() as i32
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Kích thước cửa sổ island (px): đủ cho spring nảy từ hình idle nhỏ nhất cấu hình cho phép (không phụ thuộc
/// cấu hình hiện hành, để đổi cỡ idle không phải dựng lại cửa sổ). Bề ngang đủ cho hình rộng nhất (dashboard).
pub fn window_size(scale: f32) -> (i32, i32) {
    let idle = smallest_idle();
    let widest = PILL_EXPANDED_DIP.0.max(DASHBOARD_WIDTH_DIP);
    let w = lerp(idle.w, widest, OVERSHOOT_MAX) + 2.0 * SHADOW_MARGIN_DIP;
    let h = PILL_TOP_DIP + lerp(idle.h, PILL_HEIGHT_RANGE.1.max(PILL_EXPANDED_DIP.1), OVERSHOOT_MAX) + SHADOW_MARGIN_DIP;
    // Rộng chẵn: tâm rơi đúng pixel, viên thuốc idle đối xứng và thẳng hàng pixel.
    let w = dip_to_px(w, scale);
    (w + (w & 1), dip_to_px(h, scale))
}

/// Cửa sổ island (toạ độ màn hình), căn giữa ngang, sát mép trên.
pub fn island_window_rect(monitor: Rect, scale: f32) -> Rect {
    let (w, h) = window_size(scale);
    let left = monitor.left + (monitor.width() - w) / 2;
    Rect { left, top: monitor.top, right: left + w, bottom: monitor.top + h }
}

fn center_x(scale: f32) -> f32 {
    window_size(scale).0 as f32 / 2.0
}

/// Chiều cao cửa sổ (px) đủ cho hiệu ứng từ `from` sang `to`, gồm cả spring vượt 6% và lề shadow.
pub fn window_height_for(from: Shape, to: Shape, scale: f32) -> i32 {
    let h = PILL_TOP_DIP + from.h.max(to.h) + (OVERSHOOT_MAX - 1.0) * (to.h - from.h).abs() + SHADOW_MARGIN_DIP;
    dip_to_px(h, scale)
}

/// Cửa sổ lớn nhất cần tới (px): bề ngang như `window_size`, cao đủ cho idle → bảng cao `PANEL_MAX_DIP`.
pub fn window_size_max(scale: f32) -> (i32, i32) {
    (window_size(scale).0, window_height_for(smallest_idle(), shape_panel(PANEL_MAX_DIP + row_slack_dip()), scale))
}

/// Cửa sổ lớn nhất khi có dashboard: như `window_size_max` nhưng đủ cho dashboard có vùng nội dung cao
/// `max_content_px` (`dashboard_content_max_px`) cộng dải thumbnail cao `strip_px` (kể cả khoảng cách) bên
/// dưới. Không bao giờ nhỏ hơn `window_size_max`.
pub fn window_size_for_dashboard(scale: f32, max_content_px: i32, strip_px: i32) -> (i32, i32) {
    let (w, panel_h) = window_size_max(scale);
    let dash = shape_dashboard(max_content_px.max(0) as f32 / scale + row_slack_dip());
    let h = window_height_for(smallest_idle(), dash, scale) + strip_px.max(0);
    (w, h.max(panel_h))
}

/// Viên thuốc hình `shape` (căn giữa ngang, mép trên ở `PILL_TOP_DIP` × (1 − `lift`)) và bán kính góc (px).
/// `snap`: làm tròn mép tới pixel nguyên cho nét (dùng khi đứng yên).
pub fn pill_rect(shape: Shape, scale: f32, snap: bool) -> (RectF, f32) {
    let w = shape.w * scale;
    let h = shape.h * scale;
    let radius = shape.radius * scale;
    let top = dip_to_px(PILL_TOP_DIP, scale) as f32 * (1.0 - shape.lift);
    let cx = center_x(scale);
    let mut r = RectF { left: cx - w / 2.0, top, right: cx + w / 2.0, bottom: top + h };
    if snap {
        r = RectF { left: r.left.round(), top: r.top.round(), right: r.right.round(), bottom: r.bottom.round() };
    }
    (r, radius.min(h / 2.0))
}

/// Viên thuốc tại `progress` (0 = Idle, 1 = Expanded, có thể vượt khi spring nảy) và bán kính góc.
/// Ở đúng 0 hoặc 1, mép được làm tròn tới pixel nguyên cho nét.
pub fn pill_at(progress: f32, scale: f32) -> (RectF, f32) {
    let h = row_height_dip();
    let from = Shape { h, radius: h / 2.0, ..shape_idle() };
    pill_rect(lerp_shape(from, shape_expanded(), progress), scale, progress == 0.0 || progress == 1.0)
}

fn to_rect(r: RectF) -> Rect {
    Rect { left: r.left.round() as i32, top: r.top.round() as i32, right: r.right.round() as i32, bottom: r.bottom.round() as i32 }
}

/// Vùng nhận chuột lúc nghỉ: viên thuốc nới 1 px (để viền khử răng cưa không bị cắt), kéo lên tới mép
/// màn hình (đẩy chuột lên cạnh trên vẫn trúng). `idle`: hình idle hiện hành (`shape_idle_for(&look)`).
/// Trả về hình chữ nhật và bán kính góc (px).
pub fn idle_region(idle: Shape, scale: f32) -> (Rect, i32) {
    let (p, radius) = pill_rect(idle, scale, true);
    let r = to_rect(p);
    (Rect { left: r.left - 1, top: 0, right: r.right + 1, bottom: r.bottom + 1 }, radius.round() as i32 + 1)
}

/// Hit-test của idle đứng yên với hình idle `idle` (vùng `idle_region`).
fn hit_test_idle(x: i32, y: i32, idle: Shape, scale: f32) -> Hit {
    let (r, rad) = idle_region(idle, scale);
    let rf = RectF { left: r.left as f32, top: r.top as f32, right: r.right as f32, bottom: r.bottom as f32 };
    if in_rounded(rf, rad as f32, x, y) { Hit::Pill } else { Hit::Transparent }
}

/// Vùng nhận chuột (toạ độ cửa sổ) khi viên thuốc có hình `shape` (đang hiệu ứng, mở rộng hay bảng):
/// hình bo góc bao trọn viên thuốc đang vẽ (nới 1 px và làm tròn ra ngoài), kéo lên tới mép trên màn hình
/// như `idle_region`. Trả về hình chữ nhật và bán kính góc (px). Lúc nghỉ ở idle dùng `idle_region`.
pub fn input_region(shape: Shape, scale: f32) -> (Rect, i32) {
    let (p, radius) = pill_rect(shape, scale, false);
    let r = Rect {
        left: p.left.floor() as i32 - 1,
        top: 0,
        right: p.right.ceil() as i32 + 1,
        bottom: p.bottom.ceil() as i32 + 1,
    };
    (r, radius.round() as i32 + 1)
}

/// Hàng 1 (đồng hồ, ngày, icon hệ thống): trùng chiều cao viên thuốc idle.
fn row1(scale: f32) -> (f32, f32) {
    let top = dip_to_px(PILL_TOP_DIP, scale) as f32;
    (top, top + dip_to_px(row_height_dip(), scale) as f32)
}

/// Vùng nội dung bảng (px) trong viên thuốc hình `shape`: dưới hàng 1 một khoảng `PANEL_TOP_GAP_DIP`,
/// lề ngang `PANEL_SIDE_PAD_DIP`. Gốc toạ độ của `PanelLayout`.
/// Chiều cao là phần nội dung của `shape` (cao trừ hàng 1, khoảng trên, lề dưới) làm tròn riêng, nên với
/// `shape_panel(layout.viewport_height / scale)` đáy đúng bằng `top + viewport_height`: vùng vẽ và vùng
/// nhận chuột dùng cùng một số (lề dưới có thể lệch 1 px so với `PANEL_BOTTOM_PAD_DIP` do làm tròn).
pub fn panel_content_rect(shape: Shape, scale: f32) -> Rect {
    let pill = to_rect(pill_rect(shape, scale, true).0);
    let side = dip_to_px(PANEL_SIDE_PAD_DIP, scale);
    let top = row1(scale).1 as i32 + dip_to_px(PANEL_TOP_GAP_DIP, scale);
    let content_dip = (shape.h - row_height_dip() - PANEL_TOP_GAP_DIP - PANEL_BOTTOM_PAD_DIP).max(0.0);
    let bottom = top + dip_to_px(content_dip, scale);
    Rect { left: pill.left + side, top, right: pill.right - side, bottom }
}

/// Ô đồng hồ: đúng bằng viên thuốc idle, nên đồng hồ đứng yên khi viên thuốc giãn.
pub fn clock_rect(scale: f32) -> RectF {
    pill_at(0.0, scale).0
}

/// Đồng hồ lệch khỏi tâm viên thuốc (DIP): vùng icon ở bên trái đẩy sang phải, đếm ngược ở bên phải đẩy sang trái.
pub fn clock_dx_dip(badges_ext: f32, timer_ext: f32) -> f32 {
    (badges_ext - timer_ext) / 2.0
}

/// Ô đồng hồ khi viên thuốc có hình `shape` và hình idle hiện hành là `idle`: rộng như `clock_rect`; dọc giữa
/// viên thuốc idle khi ở idle (hoặc nhỏ hơn idle, như vạch), chuyển dần về hàng 1 (`clock_rect`) khi giãn ra
/// rộng như mở rộng. Với idle mặc định đúng bằng `clock_rect`.
pub fn clock_rect_for(idle: Shape, shape: Shape, scale: f32) -> RectF {
    let row = clock_rect(scale);
    let span = expanded_w_dip() - idle.w;
    let t = if span > 0.0 { ((shape.w - idle.w) / span).max(0.0).min(1.0) } else { 1.0 };
    let at_idle = pill_rect(idle, scale, true).0;
    // Ngang: từ độ lệch của viên thuốc idle (`clock_dx_dip`) trượt về đúng tâm viên thuốc khi mở, để số icon hai bên
    // không làm đồng hồ đổi chỗ.
    let badges = f32::from_bits(BADGE_EXT_BITS.load(std::sync::atomic::Ordering::Relaxed));
    let idle_dx = clock_dx_dip(badges, timer_ext_dip()) * scale;
    // Dashboard có thể hẹp hơn viên thuốc mở rộng (nhiều huy hiệu + đếm ngược + giờ kèm ngày): rộng bằng dashboard
    // là đã tới tâm. Idle rộng hơn cả đích (`reach` ≤ 0): đang ở idle thì vẫn theo idle.
    let reach = expanded_w_dip().min(DASHBOARD_WIDTH_DIP) - idle.w;
    let across = if reach > 0.0 {
        ((shape.w - idle.w) / reach).max(0.0).min(1.0)
    } else if shape.w <= idle.w + 0.5 {
        0.0
    } else {
        1.0
    };
    let dx = lerp(idle_dx, 0.0, across);
    RectF { left: row.left + dx, right: row.right + dx, top: lerp(at_idle.top, row.top, t), bottom: lerp(at_idle.bottom, row.bottom, t) }
}

/// Tâm đồng hồ (DIP) so với tâm viên thuốc, theo cấu hình hiện tại.
pub fn clock_offset_dip(idle: Shape, shape: Shape) -> f32 {
    let (at, centre) = (clock_rect_for(idle, shape, 1.0), clock_rect(1.0));
    (at.left + at.right - centre.left - centre.right) / 2.0
}

/// Ô đếm ngược Hẹn giờ: ngay phải chữ giờ (đi theo đồng hồ), cùng chiều cao.
pub fn countdown_rect(idle: Shape, shape: Shape, scale: f32) -> RectF {
    let c = clock_rect_for(idle, shape, scale);
    let cx = (c.left + c.right) / 2.0;
    let left = cx + (clock_half_dip() + 4.0) * scale;
    RectF { left, top: c.top, right: left + (TIMER_EXT_DIP - 4.0) * scale, bottom: c.bottom }
}

// --- Cụm icon app ở trái hàng 1 (viên thuốc mở rộng / bảng / dashboard): mọi app đang mở, cuộn ngang ---

pub const APP_ICON_DIP: f32 = 16.0;
pub const APP_ICON_GAP_DIP: f32 = 8.0;

/// Vùng (px) của cụm icon app: từ lề trái hàng 1 tới sát chữ giờ. Rỗng (rộng ≤ 0) khi không còn chỗ.
pub fn apps_region(idle: Shape, shape: Shape, scale: f32) -> Rect {
    let row_w = row_width_dip(shape.w);
    let pill = to_rect(pill_rect(Shape { w: row_w, ..shape_expanded() }, scale, true).0);
    let left = pill.left + dip_to_px(CONTENT_PAD_DIP, scale);
    let c = clock_rect_for(idle, shape, scale);
    let cx = (c.left + c.right) / 2.0;
    let right = (cx - (clock_half_dip() + 8.0) * scale).round() as i32;
    // Cụm cố định tối đa `APPS_VISIBLE` icon; nhiều hơn thì cuộn ngang (không dãn thêm).
    let five = left + APPS_VISIBLE as i32 * app_pitch(scale) - dip_to_px(APP_ICON_GAP_DIP, scale);
    let (top, bottom) = row1(scale);
    Rect { left, top: top.round() as i32, right: right.min(five).max(left), bottom: bottom.round() as i32 }
}

/// Số icon app hiện cùng lúc trong cụm (còn lại cuộn ngang).
pub const APPS_VISIBLE: usize = 5;

/// Vùng mép (px) hai đầu cụm app: rê con trỏ vào đây thì cụm tự cuộn về phía đó.
pub fn apps_edge_px(scale: f32) -> i32 {
    dip_to_px(APP_ICON_DIP * 1.25, scale)
}

/// Bước (px) giữa hai icon app.
pub fn app_pitch(scale: f32) -> i32 {
    dip_to_px(APP_ICON_DIP + APP_ICON_GAP_DIP, scale)
}

/// Cuộn ngang lớn nhất (px) của `n` icon trong `region` (0 khi vừa).
pub fn apps_max_scroll(n: usize, region: Rect, scale: f32) -> i32 {
    if n == 0 {
        return 0;
    }
    let total = n as i32 * app_pitch(scale) - dip_to_px(APP_ICON_GAP_DIP, scale);
    (total - region.width()).max(0)
}

/// Ô icon app thứ `index` (chưa cắt theo vùng) với độ cuộn `scroll` px.
pub fn app_slot(index: usize, region: Rect, scroll: i32, scale: f32) -> Rect {
    let size = dip_to_px(APP_ICON_DIP, scale);
    let left = region.left + index as i32 * app_pitch(scale) - scroll;
    let top = ((region.top + region.bottom) as f32 / 2.0 - size as f32 / 2.0).round() as i32;
    Rect { left, top, right: left + size, bottom: top + size }
}

/// Ô ngày, sát trái hàng 1 của viên thuốc mở rộng.
pub fn date_rect(scale: f32) -> RectF {
    date_rect_w(scale, expanded_w_dip())
}

/// Rộng (DIP) của hàng 1 khi viên thuốc rộng `shape_w` DIP: không hẹp hơn viên thuốc mở rộng; dashboard (rộng
/// hơn) dãn ô ngày và icon hệ thống sát hai mép.
pub fn row_width_dip(shape_w: f32) -> f32 {
    let floor = f32::from_bits(ROW_FLOOR_BITS.load(std::sync::atomic::Ordering::Relaxed));
    let floor = if floor > 0.0 { floor.min(expanded_w_dip()) } else { expanded_w_dip() };
    if shape_w.is_finite() { shape_w.max(floor) } else { expanded_w_dip() }
}

static ROW_FLOOR_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Viên thuốc đang mở mà hàng 1 rộng thêm: hàng bám mép đang vẽ từ bề rộng cũ `Some(w)` thay vì nhảy sang chỗ cuối.
/// `None` khi hiệu ứng xong.
pub fn set_row_floor_dip(w: Option<f32>) {
    ROW_FLOOR_BITS.store(w.unwrap_or(0.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// Như `date_rect`, viên thuốc rộng `pill_w` DIP (`row_width_dip`).
pub fn date_rect_w(scale: f32, pill_w: f32) -> RectF {
    let (top, bottom) = row1(scale);
    let pill = pill_rect(Shape { w: pill_w, ..shape_expanded() }, scale, true).0;
    let left = pill.left + CONTENT_PAD_DIP * scale;
    RectF { left, top, right: clock_rect(scale).left - 8.0 * scale, bottom }
}

/// Cỡ icon khay (px): cỡ icon gốc của Windows gần nhất với 20 DIP, để icon không bị co giãn.
pub fn tray_icon_px(scale: f32) -> i32 {
    const NATIVE: [i32; 7] = [16, 20, 24, 32, 40, 48, 64];
    let want = TRAY_ICON_DIP * scale;
    *NATIVE.iter().min_by(|a, b| (**a as f32 - want).abs().total_cmp(&(**b as f32 - want).abs())).unwrap()
}

/// Cỡ icon hệ thống (px), số chẵn để tâm rơi đúng pixel.
pub fn sys_icon_px(scale: f32) -> i32 {
    let px = dip_to_px(SYS_ICON_DIP, scale);
    px + (px & 1)
}

/// Ô icon hệ thống thứ `index` trong `count` icon, xếp từ phải sang (icon cuối sát mép phải).
pub fn sys_icon_slot(index: usize, count: usize, scale: f32) -> Rect {
    sys_icon_slot_w(index, count, scale, expanded_w_dip())
}

/// Như `sys_icon_slot`, viên thuốc rộng `pill_w` DIP (`row_width_dip`).
pub fn sys_icon_slot_w(index: usize, count: usize, scale: f32, pill_w: f32) -> Rect {
    let size = sys_icon_px(scale);
    let pitch = size + dip_to_px(SYS_ICON_GAP_DIP, scale);
    let pill = to_rect(pill_rect(Shape { w: pill_w, ..shape_expanded() }, scale, true).0);
    let right_most = pill.right - dip_to_px(CONTENT_PAD_DIP, scale);
    // `count` = 0 không tràn (Phase0 M13): coi như một ô.
    let last = count.saturating_sub(1);
    let from_right = (last - index.min(last)) as i32;
    let right = right_most - from_right * pitch;
    let (top, bottom) = row1(scale);
    let top = ((top + bottom) / 2.0 - size as f32 / 2.0).round() as i32;
    Rect { left: right - size, top, right, bottom: top + size }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Transparent,
    Pill,
    /// Id ổn định (`tray_proto::TrayIconId`) của icon khay trong ô bị trúng (lưới `Row::TrayGrid` của bảng).
    TrayIcon(u64),
    System(usize),
    /// Widget của bảng đang mở (theo `PanelLayout::hit`).
    Panel(WidgetId),
    /// Hàng 1 của bảng / dashboard (đồng hồ, ngày), không trúng icon hệ thống.
    PanelHead,
    /// Trong viên thuốc của bảng, dưới hàng 1, nhưng không trúng icon hay widget nào.
    PanelBody,
}

/// Widget hoặc ô khay của bảng tại `x, y` (toạ độ cửa sổ) trong vùng nội dung `content`.
fn panel_widget_hit(x: i32, y: i32, content: Rect, panel: Option<(&PanelLayout, i32)>, tray_ids: &[u64], scale: f32) -> Option<Hit> {
    let (layout, scroll) = panel?;
    if !content.contains(x, y) {
        return None;
    }
    let (cx, cy) = (x - content.left, y - content.top);
    if let Some(id) = layout.hit(cx, cy, scroll) {
        return Some(Hit::Panel(id));
    }
    layout.tray_at(cx, cy, scroll, tray_ids.len(), scale).map(|i| Hit::TrayIcon(tray_ids[i]))
}

/// Điểm thuộc hàng 1 (theo chiều dọc: trên đáy hàng 1).
fn in_row1(y: i32, scale: f32) -> bool {
    (y as f32) < row1(scale).1
}

/// Điểm (tâm pixel) có nằm trong hình chữ nhật bo góc không.
fn in_rounded(r: RectF, radius: f32, x: i32, y: i32) -> bool {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    if px < r.left || px > r.right || py < r.top || py > r.bottom {
        return false;
    }
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    // Không dùng f32::clamp: khi rad = nửa cạnh, `top + rad` có thể lớn hơn `bottom - rad` vài ulp
    // (sai số làm tròn) và clamp panic → crash trong wndproc (vạch thu nhỏ, hiệu ứng).
    let cx = px.max(r.left + rad).min(r.right - rad);
    let cy = py.max(r.top + rad).min(r.bottom - rad);
    let (dx, dy) = (px - cx, py - cy);
    dx * dx + dy * dy <= rad * rad
}

/// `x, y` là toạ độ cửa sổ. Ô icon hệ thống được nới ra nửa khoảng cách để dễ bấm.
/// `tray_ids`: id icon khay theo thứ tự ô của lưới `Row::TrayGrid` (chỉ ở bảng có lưới khay); ô thứ i trúng →
/// `Hit::TrayIcon(tray_ids[i])`. Trạng thái mở rộng không có hàng khay (1b).
/// `panel`: bố cục bảng đang mở và độ cuộn (px), chỉ dùng ở `PillState::Panel`; hình viên thuốc lấy theo
/// `viewport_height` của bố cục (`None` = bảng chưa có nội dung) và theo loại bảng (`shape_for_panel`).
/// Hàng 1 của bảng (không trúng icon) → `PanelHead`. `idle`: hình idle hiện hành (`shape_idle_for(&look)`),
/// dùng ở `PillState::Idle`.
#[allow(clippy::too_many_arguments)]
pub fn hit_test(
    x: i32,
    y: i32,
    state: PillState,
    scale: f32,
    idle: Shape,
    tray_ids: &[u64],
    sys_count: usize,
    panel: Option<(&PanelLayout, i32)>,
) -> Hit {
    let pad = dip_to_px(TRAY_ICON_GAP_DIP / 2.0, scale);
    let grow = |r: Rect| Rect { left: r.left - pad, top: r.top - pad, right: r.right + pad, bottom: r.bottom + pad };
    let row_w = match state {
        PillState::Panel(kind) => row_width_dip(shape_for_panel(kind, 0.0).w),
        _ => expanded_w_dip(),
    };
    let sys_hit = || (0..sys_count).find(|&i| grow(sys_icon_slot_w(i, sys_count, scale, row_w)).contains(x, y));
    match state {
        PillState::Idle => hit_test_idle(x, y, idle, scale),
        PillState::Expanded => {
            if let Some(i) = sys_hit() {
                return Hit::System(i);
            }
            let (r, rad) = pill_at(1.0, scale);
            if in_rounded(r, rad, x, y) { Hit::Pill } else { Hit::Transparent }
        }
        // Hình vạch theo `Appearance`, không có ở đây: người gọi dùng `hit_test_shown(.., shape_line(..), ..)`.
        PillState::Line => Hit::Transparent,
        PillState::Panel(kind) => {
            if let Some(i) = sys_hit() {
                return Hit::System(i);
            }
            let content_dip = panel.map_or(0.0, |(l, _)| l.viewport_height as f32 / scale);
            let shape = shape_for_panel(kind, content_dip);
            if let Some(hit) = panel_widget_hit(x, y, panel_content_rect(shape, scale), panel, tray_ids, scale) {
                return hit;
            }
            let (r, rad) = pill_rect(shape, scale, true);
            if !in_rounded(r, rad, x, y) {
                Hit::Transparent
            } else if in_row1(y, scale) {
                Hit::PanelHead
            } else {
                Hit::PanelBody
            }
        }
    }
}

/// Hit-test trong lúc hiệu ứng, theo hình đang vẽ `shape` chứ không theo hình đích của `state`.
/// Chỉ phần đã hiện hẳn mới nhận chuột: người gọi truyền `tray_ids` rỗng / `sys_count` 0 / `panel` None
/// cho phần đang mờ. `panel`: bố cục mới nhất và độ cuộn; widget chỉ trúng trong vùng nội dung của `shape`.
/// Ngoài viên thuốc → `Transparent`; trong viên thuốc nhưng không trúng gì → `PanelBody` (ở `Panel`)
/// hoặc `Pill`.
#[allow(clippy::too_many_arguments)]
pub fn hit_test_shown(
    x: i32,
    y: i32,
    state: PillState,
    shape: Shape,
    scale: f32,
    tray_ids: &[u64],
    sys_count: usize,
    panel: Option<(&PanelLayout, i32)>,
) -> Hit {
    if state == PillState::Line {
        // Vạch (cả lúc đang thu/giãn): đúng vùng bo của cửa sổ nhận chuột (`input_region`: nới 1 px, kéo lên
        // mép trên), như `idle_region` của idle.
        let (r, rad) = input_region(shape, scale);
        let rf = RectF { left: r.left as f32, top: r.top as f32, right: r.right as f32, bottom: r.bottom as f32 };
        return if in_rounded(rf, rad as f32, x, y) { Hit::Pill } else { Hit::Transparent };
    }
    let (r, rad) = pill_rect(shape, scale, false);
    if !in_rounded(r, rad, x, y) {
        return Hit::Transparent;
    }
    let pad = dip_to_px(TRAY_ICON_GAP_DIP / 2.0, scale);
    let grow = |r: Rect| Rect { left: r.left - pad, top: r.top - pad, right: r.right + pad, bottom: r.bottom + pad };
    let row_w = row_width_dip(shape.w);
    if let Some(i) = (0..sys_count).find(|&i| grow(sys_icon_slot_w(i, sys_count, scale, row_w)).contains(x, y)) {
        return Hit::System(i);
    }
    if let Some(hit) = panel_widget_hit(x, y, panel_content_rect(shape, scale), panel, tray_ids, scale) {
        return hit;
    }
    match state {
        PillState::Panel(_) if in_row1(y, scale) => Hit::PanelHead,
        PillState::Panel(_) => Hit::PanelBody,
        PillState::Idle | PillState::Expanded | PillState::Line => Hit::Pill,
    }
}

#[cfg(test)]
mod in_rounded_tests {
    use super::{in_rounded, RectF};

    /// Hồi quy: rad = nửa chiều cao với toạ độ lẻ làm `top + rad > bottom - rad` vài ulp → f32::clamp panic.
    #[test]
    fn half_height_radius_with_rounding_error_does_not_panic() {
        let r = RectF { left: 900.3, top: 0.1, right: 1020.7, bottom: 6.9058 };
        let rad = r.height() / 2.0;
        for x in 895..1025 {
            for y in -1..9 {
                let _ = in_rounded(r, rad, x, y);
            }
        }
        // Quét nhiều chiều cao lẻ để chắc chắn gặp trường hợp làm tròn.
        for i in 0..2000 {
            let h = 2.0 + i as f32 * 0.00731;
            let r = RectF { left: 10.0, top: 0.37, right: 90.0, bottom: 0.37 + h };
            let _ = in_rounded(r, 1e9, 50, 1);
        }
    }
}
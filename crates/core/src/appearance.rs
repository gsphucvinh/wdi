//! Cấu hình giao diện (overlay mode): kiểu thuần, giá trị mặc định, kẹp và chuyển đổi
//! sang/từ các DWORD lưu ở `HKCU\Software\WindyPill`. Phần đọc/ghi registry nằm ở platform.

/// Màu nền pill, theo thứ tự chỉ số lưu trong registry (`Color`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillColor {
    Black,
    Graphite,
    Midnight,
    Navy,
    Moss,
    /// Giả kính "giọt kính": nền trong, mép dày và sáng, có bóng cả lúc idle (không làm nhoè nền).
    Glass,
}

impl PillColor {
    pub const ALL: [PillColor; 6] =
        [PillColor::Black, PillColor::Graphite, PillColor::Midnight, PillColor::Navy, PillColor::Moss, PillColor::Glass];

    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            PillColor::Black => (0x00, 0x00, 0x00),
            PillColor::Graphite => (0x2B, 0x2D, 0x31),
            PillColor::Midnight => (0x0F, 0x17, 0x2A),
            PillColor::Navy => (0x1E, 0x1B, 0x4B),
            PillColor::Moss => (0x1F, 0x2D, 0x1F),
            PillColor::Glass => (0x4A, 0x50, 0x5C),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PillColor::Black => "Đen",
            PillColor::Graphite => "Than chì",
            PillColor::Midnight => "Xanh đêm",
            PillColor::Navy => "Tím than",
            PillColor::Moss => "Rêu",
            PillColor::Glass => "Kính mờ",
        }
    }

    pub fn is_glass(self) -> bool {
        self == PillColor::Glass
    }

    /// Chỉ số lưu trong registry (thứ tự khai báo).
    pub fn index(self) -> u32 {
        self as u32
    }

    /// Chỉ số lạ → `Black`.
    pub fn from_index(i: u32) -> Self {
        Self::ALL.get(i as usize).copied().unwrap_or(PillColor::Black)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appearance {
    pub auto_hide: bool,
    pub color: PillColor,
    pub opacity: f32,
    /// Sáng tối của nền: 0,5 là đúng màu theme, 0 gần đen, 1 gần trắng.
    pub brightness: f32,
    pub pill_width_dip: f32,
    pub pill_height_dip: f32,
    pub line_thickness_px: u32,
    pub line_width_dip: f32,
}

pub const OPACITY_RANGE: (f32, f32) = (0.5, 1.0);
pub const BRIGHTNESS_RANGE: (f32, f32) = (0.0, 1.0);

/// Màu "gần trắng" ở độ sáng tối đa, và màu chữ / icon tối trên nền sáng.
const BRIGHTEST: u8 = 244;
pub const DARK_INK: (u8, u8, u8) = (0x1C, 0x1C, 0x1E);

/// Nền viên thuốc (màu, alpha) theo màu, độ đục và độ sáng đã chọn.
pub fn pill_fill(color: PillColor, opacity: f32, brightness: f32) -> ((u8, u8, u8), f32) {
    let (rgb, alpha) = if color.is_glass() {
        glass_fill(opacity)
    } else {
        (color.rgb(), clamp_f32(opacity, Appearance::default().opacity, OPACITY_RANGE))
    };
    let t = (clamp_f32(brightness, 0.5, BRIGHTNESS_RANGE) - 0.5) * 2.0;
    let (to, k) = if t >= 0.0 { (BRIGHTEST, t) } else { (0, -t) };
    let mix = |c: u8| (f32::from(c) + (f32::from(to) - f32::from(c)) * k).round() as u8;
    ((mix(rgb.0), mix(rgb.1), mix(rgb.2)), alpha)
}

/// Phần độ trong của viên thuốc mà bảng mở còn giữ: chữ của cửa sổ phía sau không đọc lẫn với chữ của bảng.
const PANEL_SHOW_THROUGH: f32 = 0.25;

/// Độ đục của nền khi viên thuốc có độ đục `alpha` đang cao dần thành bảng (`open`: 0 = pill, 1 = bảng).
pub fn panel_alpha(alpha: f32, open: f32) -> f32 {
    let open = if open.is_finite() { open.clamp(0.0, 1.0) } else { 0.0 };
    1.0 - (1.0 - alpha) * (1.0 - (1.0 - PANEL_SHOW_THROUGH) * open)
}

/// Độ sáng tương đối (WCAG).
fn luminance((r, g, b): (f32, f32, f32)) -> f32 {
    let lin = |c: f32| {
        let c = c / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// Nền này cần chữ tối (thay vì trắng)? Xét màu thấy được khi phía sau là xám trung tính, chọn màu chữ tương phản hơn.
pub fn dark_ink(rgb: (u8, u8, u8), alpha: f32) -> bool {
    let seen = |c: u8| f32::from(c) * alpha + 128.0 * (1.0 - alpha);
    let back = luminance((seen(rgb.0), seen(rgb.1), seen(rgb.2))) + 0.05;
    let ink = luminance((f32::from(DARK_INK.0), f32::from(DARK_INK.1), f32::from(DARK_INK.2))) + 0.05;
    back / ink > 1.05 / back
}

/// Màu mặt kính, phần của độ đục cấu hình mà mặt kính giữ lại, và độ đen của lớp tối nằm dưới nó.
const GLASS_TINT: (u8, u8, u8) = (112, 122, 140);
const GLASS_TINT_SHARE: f32 = 0.6;
const GLASS_UNDERLAY: f32 = 0.58;

/// Nền của Kính mờ ứng với độ đục `opacity`: mặt kính trong chồng trên lớp tối (cho chữ trắng đọc được trên nền sáng),
/// gộp thành một màu và một alpha.
pub fn glass_fill(opacity: f32) -> ((u8, u8, u8), f32) {
    let tint = clamp_f32(opacity, Appearance::default().opacity, OPACITY_RANGE) * GLASS_TINT_SHARE;
    let alpha = 1.0 - (1.0 - GLASS_UNDERLAY) * (1.0 - tint);
    let mix = |c: u8| (f32::from(c) * tint / alpha).round() as u8;
    ((mix(GLASS_TINT.0), mix(GLASS_TINT.1), mix(GLASS_TINT.2)), alpha)
}
pub const PILL_WIDTH_RANGE: (f32, f32) = (100.0, 200.0);
pub const PILL_HEIGHT_RANGE: (f32, f32) = (22.0, 34.0);
pub const LINE_THICKNESS_RANGE: (u32, u32) = (2, 8);
pub const LINE_WIDTH_RANGE: (f32, f32) = (40.0, 240.0);

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            auto_hide: false,
            color: PillColor::Black,
            opacity: 0.80,
            brightness: 0.5,
            pill_width_dip: 128.0,
            pill_height_dip: 26.0,
            line_thickness_px: 4,
            line_width_dip: 128.0,
        }
    }
}

/// NaN/vô cực → `default`, rồi kẹp vào `[lo, hi]`.
fn clamp_f32(v: f32, default: f32, (lo, hi): (f32, f32)) -> f32 {
    let v = if v.is_finite() { v } else { default };
    v.clamp(lo, hi)
}

/// Các DWORD đúng như lưu trong registry (tên giá trị ghi ở từng trường).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppearanceDwords {
    /// `AutoHide`: 0/1.
    pub auto_hide: u32,
    /// `Color`: chỉ số `PillColor`.
    pub color: u32,
    /// `Opacity`: phần trăm (round(opacity*100)).
    pub opacity_pct: u32,
    /// `Brightness`: phần trăm.
    pub brightness_pct: u32,
    /// `PillWidth`: DIP làm tròn.
    pub pill_width: u32,
    /// `PillHeight`: DIP làm tròn.
    pub pill_height: u32,
    /// `LineThickness`: px.
    pub line_thickness: u32,
    /// `LineWidth`: DIP làm tròn.
    pub line_width: u32,
}

impl Appearance {
    pub fn clamped(self) -> Self {
        let d = Appearance::default();
        Appearance {
            auto_hide: self.auto_hide,
            color: self.color,
            opacity: clamp_f32(self.opacity, d.opacity, OPACITY_RANGE),
            brightness: clamp_f32(self.brightness, d.brightness, BRIGHTNESS_RANGE),
            pill_width_dip: clamp_f32(self.pill_width_dip, d.pill_width_dip, PILL_WIDTH_RANGE),
            pill_height_dip: clamp_f32(self.pill_height_dip, d.pill_height_dip, PILL_HEIGHT_RANGE),
            line_thickness_px: self.line_thickness_px.clamp(LINE_THICKNESS_RANGE.0, LINE_THICKNESS_RANGE.1),
            line_width_dip: clamp_f32(self.line_width_dip, d.line_width_dip, LINE_WIDTH_RANGE),
        }
    }

    /// Dựng từ các DWORD đọc được (`None` = thiếu giá trị → mặc định của trường đó), rồi kẹp.
    #[allow(clippy::too_many_arguments)]
    pub fn from_registry(
        auto_hide: Option<u32>,
        color: Option<u32>,
        opacity_pct: Option<u32>,
        pill_width: Option<u32>,
        pill_height: Option<u32>,
        line_thickness: Option<u32>,
        line_width: Option<u32>,
        brightness_pct: Option<u32>,
    ) -> Self {
        let d = Appearance::default();
        Appearance {
            auto_hide: auto_hide.map_or(d.auto_hide, |v| v != 0),
            color: color.map_or(d.color, PillColor::from_index),
            opacity: opacity_pct.map_or(d.opacity, |v| v as f32 / 100.0),
            brightness: brightness_pct.map_or(d.brightness, |v| v as f32 / 100.0),
            pill_width_dip: pill_width.map_or(d.pill_width_dip, |v| v as f32),
            pill_height_dip: pill_height.map_or(d.pill_height_dip, |v| v as f32),
            line_thickness_px: line_thickness.unwrap_or(d.line_thickness_px),
            line_width_dip: line_width.map_or(d.line_width_dip, |v| v as f32),
        }
        .clamped()
    }

    /// Ngược lại của `from_registry` (kẹp trước khi đổi).
    pub fn to_registry(self) -> AppearanceDwords {
        let a = self.clamped();
        AppearanceDwords {
            auto_hide: a.auto_hide as u32,
            color: a.color.index(),
            opacity_pct: (a.opacity * 100.0).round() as u32,
            brightness_pct: (a.brightness * 100.0).round() as u32,
            pill_width: a.pill_width_dip.round() as u32,
            pill_height: a.pill_height_dip.round() as u32,
            line_thickness: a.line_thickness_px,
            line_width: a.line_width_dip.round() as u32,
        }
    }
}

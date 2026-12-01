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
}

impl PillColor {
    pub const ALL: [PillColor; 5] =
        [PillColor::Black, PillColor::Graphite, PillColor::Midnight, PillColor::Navy, PillColor::Moss];

    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            PillColor::Black => (0x00, 0x00, 0x00),
            PillColor::Graphite => (0x2B, 0x2D, 0x31),
            PillColor::Midnight => (0x0F, 0x17, 0x2A),
            PillColor::Navy => (0x1E, 0x1B, 0x4B),
            PillColor::Moss => (0x1F, 0x2D, 0x1F),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PillColor::Black => "Đen",
            PillColor::Graphite => "Than chì",
            PillColor::Midnight => "Xanh đêm",
            PillColor::Navy => "Tím than",
            PillColor::Moss => "Rêu",
        }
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
    pub pill_width_dip: f32,
    pub pill_height_dip: f32,
    pub line_thickness_px: u32,
    pub line_width_dip: f32,
}

pub const OPACITY_RANGE: (f32, f32) = (0.5, 1.0);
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
    ) -> Self {
        let d = Appearance::default();
        Appearance {
            auto_hide: auto_hide.map_or(d.auto_hide, |v| v != 0),
            color: color.map_or(d.color, PillColor::from_index),
            opacity: opacity_pct.map_or(d.opacity, |v| v as f32 / 100.0),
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
            pill_width: a.pill_width_dip.round() as u32,
            pill_height: a.pill_height_dip.round() as u32,
            line_thickness: a.line_thickness_px,
            line_width: a.line_width_dip.round() as u32,
        }
    }
}

//! Direct3D11 → Direct2D → DirectComposition: một visual, một surface cỡ cửa sổ.
//!
//! Mỗi lần vẽ là một khung trọn vẹn bằng D2D (khử răng cưa): shadow, viên thuốc, viền mảnh, chữ, icon.
//! Chỉ vẽ khi có hiệu ứng hoặc nội dung đổi; lúc nghỉ không có khung nào.
//! Mọi tài nguyên (bitmap icon, tài liệu SVG, shadow) thuộc một `ID2D1DeviceContext5` duy nhất,
//! và surface DComp được gắn làm target của chính context đó trong mỗi khung.

use std::collections::HashMap;
use std::mem::ManuallyDrop;

use windows::core::{w, Error, Interface, Result, HRESULT, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND, POINT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_PIXEL_FORMAT, D2D_RECT_F,
    D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::Common::D2D1_GRADIENT_STOP;
use windows::Win32::Graphics::Direct2D::{
    ID2D1LinearGradientBrush, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1CreateDevice, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1DeviceContext5, ID2D1RenderTarget, ID2D1Image, ID2D1SolidColorBrush,
    ID2D1SvgDocument, CLSID_D2D1Shadow, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_PRIMITIVE_BLEND_COPY, D2D1_PRIMITIVE_BLEND_SOURCE_OVER,
    D2D1_PROPERTY_TYPE_FLOAT, D2D1_PROPERTY_TYPE_VECTOR4, D2D1_ROUNDED_RECT, D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION,
    D2D1_SHADOW_PROP_COLOR, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIDevice3, IDXGISurface, DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DEVICE_REMOVED,
    DXGI_ERROR_DEVICE_RESET, DXGI_ERROR_DRIVER_INTERNAL_ERROR,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeMedianCut,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::HICON;
use windows_numerics::{Matrix3x2, Vector2};
use windypill_core::island_anim::{clock_alpha, pill_alpha};
use windypill_core::appearance::{dark_ink, panel_alpha, DARK_INK};

/// Cao thêm chừng này (DIP) so với viên thuốc mở rộng thì nền bảng đậm đủ mức.
const PANEL_SOLID_RISE_DIP: f32 = 60.0;
use windypill_core::geometry::{
    apps_region, app_slot, badge_divider_x, badge_slot, countdown_rect, BADGE_MAX_APPS, clock_rect_for, dip_to_px, panel_content_rect, pill_rect, row_width_dip, shape_expanded, shape_for_panel,
    sys_icon_slot_w,
    Hit, Rect, RectF, Shape, PILL_EXPANDED_DIP, SHADOW_BLUR_DIP, SHADOW_OFFSET_DIP,
};

use crate::panel_draw::{icon_sources, push_layer, Painter};
pub use crate::panel_draw::PanelFrame;
use crate::thumbs::StripFrame;

/// Một khung cần vẽ.
pub struct Frame<'a> {
    pub scale: f32,
    /// Hình viên thuốc (DIP). Mép làm tròn tới px nguyên (nét) khi hình đúng bằng một hình đứng yên:
    /// `idle`, `shape_expanded()`, hoặc `shape_panel(panel.layout.viewport_height / scale)`.
    pub shape: Shape,
    /// Hình idle hiện hành (`shape_idle_for(&look)`): mốc của shadow (idle không có) và ô đồng hồ.
    pub idle: Shape,
    /// Độ đậm hàng 1 mở rộng (ngày, icon hệ thống) 0..=1. Đồng hồ luôn hiện.
    pub row1_alpha: f32,
    pub clock: &'a str,
    /// Đồng hồ và badge tool vẽ lệch chừng này (px) khi đang trượt tới chỗ mới.
    pub clock_shift: f32,
    pub date: &'a str,
    /// Mã SVG (viewBox 0 0 24 24) của icon hệ thống, trái sang phải.
    pub sys: &'a [String],
    pub hover: Option<Hit>,
    /// Bảng đang mở: vẽ trong `panel_content_rect(shape)`, cắt theo `layout.viewport_height`, dịch `-scroll`.
    /// Icon khay (lưới `Row::TrayGrid`) và chấm trang nằm trong `PanelFrame`; viên thuốc mở rộng không còn hàng khay.
    pub panel: Option<PanelFrame<'a>>,
    /// Nội dung bảng cũ đang mờ đi (đổi bảng), vẽ dưới `panel` trong cùng vùng.
    pub fading: Option<PanelFrame<'a>>,
    /// Trang cũ đang trượt đi khi lật trang (chỉ các hàng vùng trang), vẽ giữa `fading` và `panel`.
    pub flip_old: Option<PanelFrame<'a>>,
    /// Dải thumbnail dưới dashboard (khung tối + chữ; ảnh do DWM vẽ đè).
    pub strip: Option<&'a StripFrame>,
    /// Icon hệ thống của bảng đang mở: tô nền sáng như hover.
    pub active_sys: Option<usize>,
    /// Huy hiệu thông báo ở idle: (khoá icon app, số thông báo), trái sang phải; tối đa `BADGE_MAX_APPS`.
    pub badges: &'a [(u64, usize)],
    /// Icon huy hiệu đang rê chuột: phóng nhẹ.
    pub badge_hover: Option<usize>,
    /// Mọi app đang mở ở cụm trái hàng 1: (khoá icon, số thông báo), độ cuộn ngang (px), icon đang rê.
    pub apps: &'a [(u64, usize)],
    pub apps_scroll: i32,
    pub apps_hover: Option<usize>,
    /// Đếm ngược Hẹn giờ cạnh đồng hồ ("" = không có).
    pub countdown: &'a str,
    /// Tool của `countdown` (icon, màu).
    pub countdown_tool: windypill_core::pill_clock::PillTool,
    /// Dải sáng khi vuốt trên đồng hồ: thời gian đã chạy 0..1.
    pub swipe: Option<f32>,
}

const CLOCK_FONT_DIP: f32 = 13.5;
const DATE_FONT_DIP: f32 = 12.0;
/// Chữ của bảng: thường, phụ (phụ đề, chú thích), giá trị lớn.
const PANEL_FONT_DIP: f32 = 13.0;
const PANEL_SMALL_FONT_DIP: f32 = 12.0;
const PANEL_BIG_FONT_DIP: f32 = 28.0;
/// Dashboard: tên app / dòng phụ của ô (11 DIP) và số đếm (10 DIP đậm vừa).
const TINY_FONT_DIP: f32 = 11.0;
const BADGE_FONT_DIP: f32 = 10.0;
/// Chấm cam app đang nháy `#FF9F0A`; nền hàng đang chọn (nhấn 38%); nền ô điều khiển nhanh (trắng 8%);
/// nền chú thích footer (đen 90%).
const FLASH_ORANGE: (f32, f32, f32) = (1.0, 159.0 / 255.0, 10.0 / 255.0);
const SELECTED_ALPHA: f32 = 0.38;
const TILE_ALPHA: f32 = 0.08;
const TIP_ALPHA: f32 = 0.90;
/// Màu nhấn `#0A84FF`, đỏ lỗi `#FF453A`.
const ACCENT: (f32, f32, f32) = (10.0 / 255.0, 132.0 / 255.0, 1.0);
const ERROR_RED: (f32, f32, f32) = (1.0, 69.0 / 255.0, 58.0 / 255.0);
/// Rãnh thanh trượt / nút gạt tắt / hover của nút; nền nút đang nhấn; nền ô nhập; vạch ngăn.
const TRACK_ALPHA: f32 = 0.22;
const PRESSED_ALPHA: f32 = 0.30;
const FIELD_ALPHA: f32 = 0.10;
const SEPARATOR_ALPHA: f32 = 0.14;
/// Số tài liệu SVG giữ lại (icon hệ thống + icon các hàng bảng); quá thì bỏ cái lâu không dùng nhất.
const SVG_CACHE_MAX: usize = 64;
/// Viền mảnh quanh viên thuốc: đủ để thấy mép trên nền tối, không thành vòng sáng trên nền sáng.
const HAIRLINE_ALPHA: f32 = 0.10;
const SHADOW_ALPHA: f32 = 0.55;
/// Kính mờ, bóng: lớp rộng mềm (lúc idle, lúc mở) và lớp mảnh sát mép (tầm DIP, độ đậm).
const GLASS_IDLE_SHADOW: f32 = 0.24;
const GLASS_OPEN_SHADOW: f32 = 0.40;
const GLASS_CONTACT: (f32, f32) = (4.0, 0.14);
/// Mép kính, từ ngoài vào: nét tối 1 px, viền sáng mảnh, ánh trong (độ sâu DIP, độ sáng sát mép), nét vát bên trong.
const GLASS_OUTLINE: f32 = 0.34;
const GLASS_RIM_DIP: f32 = 1.0;
const GLASS_GLOW: (f32, f32) = (11.0, 0.13);
const GLASS_BEVEL: (f32, f32) = (3.0, 0.22);
/// Hướng ánh sáng trên viền: từ trên xuống, hơi chéo sang phải (15°).
const GLASS_LIGHT: (f32, f32) = (0.259, 0.966);
const DATE_ALPHA: f32 = 0.62;
const HOVER_ALPHA: f32 = 0.14;
/// Bán kính hình gốc của shadow chín mảnh: nhỏ hơn bán kính viên thuốc để vừa cả viên thuốc gần idle.
const SHADOW_SHAPE_RADIUS_DIP: f32 = 12.0;

/// Hình bo góc nới ra `by` px (âm: thu vào) và hạ xuống `drop` px.
fn grown(r: D2D_RECT_F, radius: f32, by: f32, drop: f32) -> D2D1_ROUNDED_RECT {
    let radius = (radius + by).max(0.0);
    D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F { left: r.left - by, top: r.top - by + drop, right: r.right + by, bottom: r.bottom + by + drop },
        radiusX: radius,
        radiusY: radius,
    }
}

/// Không có trong windows-rs 0.62 (d2derr.h).
const D2DERR_RECREATE_TARGET: HRESULT = HRESULT(0x8899_000Cu32 as i32);

/// HRESULT cho biết thiết bị GPU đã mất (driver cập nhật, TDR, đổi GPU, RDP…):
/// phải bỏ cả D3D/D2D/DComp và dựng lại.
pub fn is_device_lost(code: HRESULT) -> bool {
    [
        D2DERR_RECREATE_TARGET,
        DXGI_ERROR_DEVICE_REMOVED,
        DXGI_ERROR_DEVICE_RESET,
        DXGI_ERROR_DEVICE_HUNG,
        DXGI_ERROR_DRIVER_INTERNAL_ERROR,
    ]
    .contains(&code)
}

/// Một cặp `BeginDraw`/`EndDraw` trên context: thoát sớm (lỗi, panic) vẫn `EndDraw` và bỏ target,
/// để lần vẽ sau không gặp D2DERR_WRONG_STATE.
struct Drawing<'a> {
    dc: &'a ID2D1DeviceContext5,
    open: bool,
}

impl<'a> Drawing<'a> {
    /// Gọi sau `SetTarget`.
    fn begin(dc: &'a ID2D1DeviceContext5) -> Self {
        unsafe { dc.BeginDraw() };
        Drawing { dc, open: true }
    }

    fn end(mut self) -> Result<()> {
        self.open = false;
        unsafe {
            let r = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None::<&ID2D1Image>);
            r
        }
    }
}

impl Drop for Drawing<'_> {
    fn drop(&mut self) {
        if self.open {
            unsafe {
                let _ = self.dc.EndDraw(None, None);
                self.dc.SetTarget(None::<&ID2D1Image>);
            }
        }
    }
}

/// Brush hằng của mỗi khung, tạo ngoài BeginDraw và giữ theo context.
pub(crate) struct Brushes {
    /// Nền viên thuốc: màu và độ đục theo cấu hình (`Gfx::set_fill`).
    pub(crate) fill: ID2D1SolidColorBrush,
    pub(crate) hair: ID2D1SolidColorBrush,
    /// Kính mờ: ánh trên mép trên / dưới, và viền bắt sáng hai đầu (đặt hai đầu gradient mỗi khung).
    sheen: ID2D1LinearGradientBrush,
    rim: ID2D1LinearGradientBrush,
    black: ID2D1SolidColorBrush,
    /// Màu chữ / icon / nét của giao diện: trắng trên nền tối, gần đen trên nền sáng.
    pub(crate) white: ID2D1SolidColorBrush,
    /// Trắng thật: chữ trên nền màu (chấm đỏ, nút xanh), ánh của kính.
    pub(crate) light: ID2D1SolidColorBrush,
    /// Chữ phụ trắng 62%.
    pub(crate) dim: ID2D1SolidColorBrush,
    /// Trắng 14%.
    pub(crate) hover: ID2D1SolidColorBrush,
    pub(crate) accent: ID2D1SolidColorBrush,
    pub(crate) error: ID2D1SolidColorBrush,
    /// Vàng cảnh báo (hạn mức AI gần chạm).
    pub(crate) warn: ID2D1SolidColorBrush,
    /// Trắng 22%.
    pub(crate) track: ID2D1SolidColorBrush,
    /// Trắng 30%.
    pub(crate) pressed: ID2D1SolidColorBrush,
    /// Trắng 10%.
    pub(crate) field: ID2D1SolidColorBrush,
    pub(crate) sep: ID2D1SolidColorBrush,
    /// Trắng 8% (nền ô điều khiển nhanh).
    pub(crate) tile: ID2D1SolidColorBrush,
    pub(crate) orange: ID2D1SolidColorBrush,
    /// Badge tool đang chạy: đổi màu theo tool ngay trước khi vẽ.
    pub(crate) badge: ID2D1SolidColorBrush,
    /// Đỏ của huy hiệu thông báo (như taskbar).
    pub(crate) red: ID2D1SolidColorBrush,
    /// Màu nhấn 38% (hàng kết quả đang chọn).
    pub(crate) accent_soft: ID2D1SolidColorBrush,
    pub(crate) tip: ID2D1SolidColorBrush,
}

/// Bộ nhớ đệm theo nội dung chuỗi, giữ tối đa `max` mục; đầy thì bỏ mục lâu không dùng nhất.
struct LruCache<V> {
    map: HashMap<String, (V, u64)>,
    clock: u64,
    max: usize,
}

impl<V: Clone> LruCache<V> {
    fn new(max: usize) -> Self {
        LruCache { map: HashMap::new(), clock: 0, max }
    }

    fn get(&mut self, key: &str) -> Option<V> {
        self.clock += 1;
        let now = self.clock;
        self.map.get_mut(key).map(|e| {
            e.1 = now;
            e.0.clone()
        })
    }

    fn insert(&mut self, key: &str, value: V) {
        if !self.map.contains_key(key) && self.map.len() >= self.max {
            if let Some(old) = self.map.iter().min_by_key(|(_, e)| e.1).map(|(k, _)| k.clone()) {
                self.map.remove(&old);
            }
        }
        self.clock += 1;
        self.map.insert(key.to_owned(), (value, self.clock));
    }
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn rf(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Độ đậm của nội dung mở rộng (ngày, icon) theo hình viên thuốc: chỉ hiện khi gần giãn xong.
pub fn content_alpha(progress: f32) -> f32 {
    smoothstep(0.55, 0.95, progress)
}

fn matrix(sx: f32, sy: f32, dx: f32, dy: f32) -> Matrix3x2 {
    Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: dx, M32: dy }
}

/// Segoe UI Variable chỉ có trên Windows 11; Windows 10 dùng Segoe UI.
fn pick_font(dwrite: &IDWriteFactory) -> PCWSTR {
    unsafe {
        let mut fonts = None;
        if dwrite.GetSystemFontCollection(&mut fonts, false).is_ok() {
            if let Some(fonts) = fonts {
                let (mut index, mut exists) = (0u32, Default::default());
                if fonts.FindFamilyName(w!("Segoe UI Variable Text"), &mut index, &mut exists).is_ok()
                    && exists.as_bool()
                {
                    return w!("Segoe UI Variable Text");
                }
            }
        }
    }
    w!("Segoe UI")
}

/// Shadow của một hình bo góc nhỏ, dựng sẵn, vẽ ra bằng chín mảnh để khớp mọi kích thước viên thuốc.
struct Shadow {
    bitmap: ID2D1Bitmap1,
    /// Lề nhoè quanh hình gốc (px).
    margin: f32,
    /// Cạnh của hình gốc (px).
    shape: f32,
}

pub(crate) struct Fonts {
    scale: f32,
    clock: IDWriteTextFormat,
    date: IDWriteTextFormat,
    /// Bảng: 13 DIP thường, căn trái, cắt "…" khi dài.
    pub(crate) body: IDWriteTextFormat,
    /// 13 DIP đậm vừa (tiêu đề bảng).
    pub(crate) body_bold: IDWriteTextFormat,
    /// 13 DIP căn giữa (nút, nhóm nút chọn, số của thanh trượt).
    pub(crate) center: IDWriteTextFormat,
    /// 12 DIP (phụ đề, chú thích).
    pub(crate) small: IDWriteTextFormat,
    /// 28 DIP đậm vừa (giá trị lớn).
    pub(crate) big: IDWriteTextFormat,
    /// 11 DIP căn giữa (tên app, dòng phụ ô, chú thích footer); `tiny_lead` căn trái (tiêu đề thumbnail).
    pub(crate) tiny: IDWriteTextFormat,
    pub(crate) tiny_lead: IDWriteTextFormat,
    /// 10 DIP đậm vừa căn giữa (số đếm cửa sổ), không cắt chữ.
    pub(crate) badge: IDWriteTextFormat,
}

pub struct Gfx {
    d3d: ID3D11Device,
    d2d: ID2D1Device,
    dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual,
    surface: Option<IDCompositionSurface>,
    dc: ID2D1DeviceContext5,
    dwrite: IDWriteFactory,
    font_family: PCWSTR,
    wic: IWICImagingFactory,
    fonts: Option<Fonts>,
    shadow: Option<(f32, Shadow)>,
    brushes: Option<Brushes>,
    /// Màu nền viên thuốc (alpha thẳng; D2D tự nhân trước khi vẽ lên surface premultiplied).
    fill: D2D1_COLOR_F,
    glass: bool,
    /// Nền sáng: chữ và icon vẽ màu tối.
    dark: bool,
    icons: HashMap<u64, ID2D1Bitmap1>,
    svgs: LruCache<ID2D1SvgDocument>,
}

impl Gfx {
    pub fn new(hwnd: HWND) -> Result<Gfx> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let mut d3d = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                None,
            )?;
            let d3d = d3d.unwrap();
            let dxgi: IDXGIDevice = d3d.cast()?;
            let d2d: ID2D1Device = D2D1CreateDevice(&dxgi, None)?;
            let dc: ID2D1DeviceContext5 = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?.cast()?;
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let target = dcomp.CreateTargetForHwnd(hwnd, true)?;
            let visual = dcomp.CreateVisual()?;
            target.SetRoot(&visual)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let font_family = pick_font(&dwrite);
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            Ok(Gfx {
                d3d,
                d2d,
                dcomp,
                _target: target,
                visual,
                surface: None,
                dc,
                dwrite,
                font_family,
                wic,
                fonts: None,
                shadow: None,
                brushes: None,
                fill: color(0.0, 0.0, 0.0, 1.0),
                glass: false,
                dark: false,
                icons: HashMap::new(),
                svgs: LruCache::new(SVG_CACHE_MAX),
            })
        }
    }

    /// Tạo (lại) surface khi kích thước cửa sổ đổi.
    pub fn resize(&mut self, width: i32, height: i32) -> Result<()> {
        unsafe {
            let surface = self.dcomp.CreateSurface(
                width.max(1) as u32,
                height.max(1) as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            self.visual.SetContent(&surface)?;
            self.surface = Some(surface);
        }
        Ok(())
    }

    pub fn has_surface(&self) -> bool {
        self.surface.is_some()
    }

    /// Lỗi `e` có phải do mất thiết bị (mã lỗi, D3D báo removed, hoặc DComp báo thiết bị hỏng).
    pub fn device_lost(&self, e: &Error) -> bool {
        is_device_lost(e.code())
            || unsafe { self.d3d.GetDeviceRemovedReason() }.is_err()
            || unsafe { self.dcomp.CheckDeviceState() }.map(|ok| !ok.as_bool()).unwrap_or(true)
    }

    /// Trả bộ nhớ tạm của driver sau hiệu ứng (island nghỉ): D2D bỏ tài nguyên nội bộ đã cache,
    /// D3D bỏ trạng thái pipeline, DXGI trả bộ đệm tạm.
    pub fn trim(&self) {
        unsafe {
            self.d2d.ClearResources(0);
            if let Ok(ctx) = self.d3d.GetImmediateContext() {
                ctx.ClearState();
            }
            if let Ok(dxgi) = self.d3d.cast::<IDXGIDevice3>() {
                dxgi.Trim();
            }
        }
    }

    pub fn has_icon(&self, key: u64) -> bool {
        self.icons.contains_key(&key)
    }

    fn brushes(&mut self) -> Result<()> {
        if self.brushes.is_none() {
            let dc = &self.dc;
            let make = |c: D2D1_COLOR_F| unsafe { dc.CreateSolidColorBrush(&c, None) };
            let gradient = |stops: &[(f32, (f32, f32, f32), f32)]| unsafe {
                let rt: &ID2D1RenderTarget = dc;
                let stops: Vec<D2D1_GRADIENT_STOP> = stops
                    .iter()
                    .map(|&(position, c, a)| D2D1_GRADIENT_STOP { position, color: color(c.0, c.1, c.2, a) })
                    .collect();
                let stops = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default(), None, &stops)
            };
            let white = (1.0, 1.0, 1.0);
            let warm = (1.0, 0.886, 0.745);
            let sheen = gradient(&[(0.0, white, 0.20), (0.3, white, 0.0), (0.7, warm, 0.0), (1.0, warm, 0.14)])?;
            let rim = gradient(&[(0.0, white, 0.80), (0.30, white, 0.16), (0.65, white, 0.08), (0.97, white, 0.55)])?;
            let ink = if self.dark {
                (f32::from(DARK_INK.0) / 255.0, f32::from(DARK_INK.1) / 255.0, f32::from(DARK_INK.2) / 255.0)
            } else {
                white
            };
            let ink = |a: f32| color(ink.0, ink.1, ink.2, a);
            // Nhãn nổi: nền ngược với màu chữ.
            let tip = if self.dark { color(1.0, 1.0, 1.0, 0.94) } else { color(0.0, 0.0, 0.0, TIP_ALPHA) };
            self.brushes = Some(Brushes {
                sheen,
                rim,
                light: make(color(1.0, 1.0, 1.0, 1.0))?,
                black: make(color(0.0, 0.0, 0.0, 1.0))?,
                fill: make(self.fill)?,
                hair: make(ink(HAIRLINE_ALPHA))?,
                white: make(ink(1.0))?,
                dim: make(ink(DATE_ALPHA))?,
                hover: make(ink(HOVER_ALPHA))?,
                accent: make(color(ACCENT.0, ACCENT.1, ACCENT.2, 1.0))?,
                error: make(color(ERROR_RED.0, ERROR_RED.1, ERROR_RED.2, 1.0))?,
            warn: make(color(250.0 / 255.0, 178.0 / 255.0, 25.0 / 255.0, 1.0))?,
                track: make(ink(TRACK_ALPHA))?,
                pressed: make(ink(PRESSED_ALPHA))?,
                field: make(ink(FIELD_ALPHA))?,
                sep: make(ink(SEPARATOR_ALPHA))?,
                tile: make(ink(TILE_ALPHA))?,
                orange: make(color(FLASH_ORANGE.0, FLASH_ORANGE.1, FLASH_ORANGE.2, 1.0))?,
                badge: make(color(1.0, 1.0, 1.0, 1.0))?,
                red: make(color(232.0 / 255.0, 17.0 / 255.0, 35.0 / 255.0, 1.0))?,
                accent_soft: make(color(ACCENT.0, ACCENT.1, ACCENT.2, SELECTED_ALPHA))?,
                tip: make(tip)?,
            });
        }
        Ok(())
    }

    /// Nền viên thuốc: `rgb` với độ đục `opacity` (kẹp 0..1; NaN → đục). Chữ/icon không đổi (vẫn đục).
    /// Gọi ngoài khung vẽ; khung kế tiếp dùng màu mới.
    pub fn set_fill(&mut self, rgb: (u8, u8, u8), opacity: f32, glass: bool) {
        self.glass = glass;
        let a = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 1.0 };
        self.fill = color(rgb.0 as f32 / 255.0, rgb.1 as f32 / 255.0, rgb.2 as f32 / 255.0, a);
        let dark = dark_ink(rgb, a);
        if dark != self.dark {
            self.dark = dark;
            // Brush và icon SVG đã dựng theo màu chữ cũ.
            self.brushes = None;
            self.svgs = LruCache::new(SVG_CACHE_MAX);
        }
        if let Some(b) = &self.brushes {
            unsafe { b.fill.SetColor(&self.fill) };
        }
    }

    fn text_format(&self, size: f32, weight: DWRITE_FONT_WEIGHT, align: DWRITE_TEXT_ALIGNMENT) -> Result<IDWriteTextFormat> {
        unsafe {
            let f = self.dwrite.CreateTextFormat(
                self.font_family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            f.SetTextAlignment(align)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            Ok(f)
        }
    }

    /// Chữ dài hơn ô thì cắt và thêm "…".
    fn trimmed(&self, f: IDWriteTextFormat) -> Result<IDWriteTextFormat> {
        unsafe {
            let sign = self.dwrite.CreateEllipsisTrimmingSign(&f)?;
            let opts = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
            f.SetTrimming(&opts, &sign)?;
        }
        Ok(f)
    }

    fn fonts(&mut self, scale: f32) -> Result<&Fonts> {
        if self.fonts.as_ref().map(|f| f.scale) != Some(scale) {
            let clock = self.text_format(CLOCK_FONT_DIP * scale, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)?;
            let date = self.text_format(DATE_FONT_DIP * scale, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?;
            let (normal, semi, lead) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING);
            let body = self.trimmed(self.text_format(PANEL_FONT_DIP * scale, normal, lead)?)?;
            let body_bold = self.trimmed(self.text_format(PANEL_FONT_DIP * scale, semi, lead)?)?;
            let center = self.trimmed(self.text_format(PANEL_FONT_DIP * scale, normal, DWRITE_TEXT_ALIGNMENT_CENTER)?)?;
            let small = self.trimmed(self.text_format(PANEL_SMALL_FONT_DIP * scale, normal, lead)?)?;
            let big = self.text_format(PANEL_BIG_FONT_DIP * scale, semi, lead)?;
            let tiny = self.trimmed(self.text_format(TINY_FONT_DIP * scale, normal, DWRITE_TEXT_ALIGNMENT_CENTER)?)?;
            let tiny_lead = self.trimmed(self.text_format(TINY_FONT_DIP * scale, normal, lead)?)?;
            let badge = self.text_format(BADGE_FONT_DIP * scale, semi, DWRITE_TEXT_ALIGNMENT_CENTER)?;
            self.fonts = Some(Fonts { scale, clock, date, body, body_bold, center, small, big, tiny, tiny_lead, badge });
        }
        Ok(self.fonts.as_ref().unwrap())
    }

    fn bitmap_props(options: windows::Win32::Graphics::Direct2D::D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
        D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: options,
            colorContext: ManuallyDrop::new(None),
        }
    }

    /// Dựng shadow chín mảnh cho `scale` (một lần, ngoài khung vẽ).
    fn build_shadow(&self, scale: f32) -> Result<Shadow> {
        let sigma = SHADOW_BLUR_DIP * scale;
        let margin = (sigma * 3.0).ceil();
        let radius = SHADOW_SHAPE_RADIUS_DIP * scale;
        let shape = (radius * 2.0).ceil() + 2.0;
        let full = (shape + 2.0 * margin) as u32;
        unsafe {
            let dc = &self.dc;
            let target_props = Self::bitmap_props(D2D1_BITMAP_OPTIONS_TARGET);
            let base: &ID2D1DeviceContext = dc;
            let src = base.CreateBitmap(D2D_SIZE_U { width: shape as u32, height: shape as u32 }, None, 0, &target_props)?;
            let out = base.CreateBitmap(D2D_SIZE_U { width: full, height: full }, None, 0, &target_props)?;
            let black = dc.CreateSolidColorBrush(&color(0.0, 0.0, 0.0, 1.0), None)?;

            dc.SetTarget(&src);
            let drawing = Drawing::begin(dc);
            dc.SetTransform(&Matrix3x2::identity());
            dc.Clear(Some(&color(0.0, 0.0, 0.0, 0.0)));
            dc.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: 0.0, top: 0.0, right: shape, bottom: shape },
                    radiusX: radius,
                    radiusY: radius,
                },
                &black,
            );
            drawing.end()?;

            let effect = dc.CreateEffect(&CLSID_D2D1Shadow)?;
            effect.SetInput(0, &src, true);
            effect.SetValue(D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &sigma.to_le_bytes())?;
            let rgba: Vec<u8> = [0.0f32, 0.0, 0.0, 1.0].iter().flat_map(|v| v.to_le_bytes()).collect();
            effect.SetValue(D2D1_SHADOW_PROP_COLOR.0 as u32, D2D1_PROPERTY_TYPE_VECTOR4, &rgba)?;
            let image: ID2D1Image = effect.GetOutput()?;

            dc.SetTarget(&out);
            let drawing = Drawing::begin(dc);
            dc.Clear(Some(&color(0.0, 0.0, 0.0, 0.0)));
            dc.DrawImage(
                &image,
                Some(&Vector2 { X: margin, Y: margin }),
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            drawing.end()?;
            Ok(Shadow { bitmap: out, margin, shape })
        }
    }

    /// Nạp (hoặc dùng lại) bitmap của một icon. `hicon` chỉ cần sống trong lúc gọi.
    pub fn load_icon(&mut self, key: u64, hicon: isize) -> bool {
        if self.icons.contains_key(&key) {
            return true;
        }
        let bmp = unsafe {
            (|| -> Result<ID2D1Bitmap1> {
                let wic_bmp = self.wic.CreateBitmapFromHICON(HICON(hicon as *mut _))?;
                let conv = self.wic.CreateFormatConverter()?;
                conv.Initialize(&wic_bmp, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
                self.dc.CreateBitmapFromWicBitmap(&conv, Some(&Self::bitmap_props(D2D1_BITMAP_OPTIONS_NONE)))
            })()
        };
        match bmp {
            Ok(b) => {
                self.icons.insert(key, b);
                true
            }
            Err(_) => false,
        }
    }

    /// Bỏ bitmap không còn dùng.
    pub fn retain_icons(&mut self, keys: &[u64]) {
        self.icons.retain(|k, _| keys.contains(k));
    }

    /// Tài liệu SVG của `src`, theo nội dung chuỗi: dùng lại nếu đã parse (không parse lại mỗi khung).
    fn svg(&mut self, src: &str) -> Option<ID2D1SvgDocument> {
        if let Some(doc) = self.svgs.get(src) {
            return Some(doc);
        }
        // Icon vẽ nét trắng; nền sáng thì đổi sang màu chữ tối (khoá cache vẫn là chuỗi gốc).
        let inked = if self.dark {
            let (r, g, b) = DARK_INK;
            std::borrow::Cow::Owned(src.replace("#fff\"", &format!("#{r:02X}{g:02X}{b:02X}\"")))
        } else {
            std::borrow::Cow::Borrowed(src)
        };
        let doc = unsafe {
            let stream = SHCreateMemStream(Some(inked.as_bytes()))?;
            self.dc.CreateSvgDocument(&stream, D2D_SIZE_F { width: 24.0, height: 24.0 }).ok()?
        };
        self.svgs.insert(src, doc.clone());
        Some(doc)
    }

    fn draw_shadow(&self, shadow: &Shadow, pill: RectF, dy: f32, opacity: f32) {
        let m = shadow.margin;
        let full = shadow.shape + 2.0 * m;
        // Toạ độ cắt nguồn: ba cột/hàng, cột giữa rộng 2 px quanh tâm (vùng cạnh thẳng của hình gốc).
        let (s0, s1, s2, s3) = (0.0, full / 2.0 - 1.0, full / 2.0 + 1.0, full);
        let out = RectF { left: pill.left - m, top: pill.top - m + dy, right: pill.right + m, bottom: pill.bottom + m + dy };
        unsafe {
            if out.width() < full || out.height() < full {
                self.dc.DrawBitmap(&shadow.bitmap, Some(&rf(out)), opacity, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                return;
            }
            let dx = [out.left, out.left + s1, out.right - (s3 - s2), out.right];
            let dyv = [out.top, out.top + s1, out.bottom - (s3 - s2), out.bottom];
            let sx = [s0, s1, s2, s3];
            for row in 0..3 {
                for col in 0..3 {
                    let dst = D2D_RECT_F { left: dx[col], top: dyv[row], right: dx[col + 1], bottom: dyv[row + 1] };
                    let src = D2D_RECT_F { left: sx[col], top: sx[row], right: sx[col + 1], bottom: sx[row + 1] };
                    self.dc.DrawBitmap(&shadow.bitmap, Some(&dst), opacity, D2D1_INTERPOLATION_MODE_LINEAR, Some(&src), None);
                }
            }
        }
    }

    /// Đồng hồ trên viên thuốc. `ngày|giờ`: ngày mờ, một vạch mờ, rồi giờ; vạch nằm đúng tâm.
    fn draw_clock(&self, f: &Frame, fonts: &Fonts, brushes: &Brushes) {
        let mut rect = clock_rect_for(f.idle, f.shape, f.scale);
        rect.left += f.clock_shift;
        rect.right += f.clock_shift;
        let Some((date, time)) = f.clock.split_once('|') else {
            self.draw_text(f.clock, &fonts.clock, rect, &brushes.white);
            return;
        };
        let (cx, mid) = ((rect.left + rect.right) / 2.0, (rect.top + rect.bottom) / 2.0);
        let part = |from: f32, to: f32| RectF { left: cx + from * f.scale, top: rect.top, right: cx + to * f.scale, bottom: rect.bottom };
        self.draw_text(date, &fonts.date, part(-48.0, -7.0), &brushes.dim);
        self.draw_text(time, &fonts.clock, part(7.0, 48.0), &brushes.white);
        let x = cx.round();
        let line = D2D_RECT_F { left: x, top: mid - 5.5 * f.scale, right: x + 1.0, bottom: mid + 5.5 * f.scale };
        unsafe {
            brushes.dim.SetOpacity(0.55);
            self.dc.FillRectangle(&line, &brushes.dim);
            brushes.dim.SetOpacity(1.0);
        }
    }

    fn draw_text(&self, text: &str, format: &IDWriteTextFormat, rect: RectF, brush: &ID2D1SolidColorBrush) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let rt: &ID2D1RenderTarget = &self.dc;
            rt.DrawText(&wide, format, &rf(rect), brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    /// Vẽ một khung và commit lên compositor.
    pub fn draw(&mut self, f: &Frame) -> Result<()> {
        if self.surface.is_none() {
            return Ok(());
        }
        if self.shadow.as_ref().map(|s| s.0) != Some(f.scale) {
            let s = self.build_shadow(f.scale)?;
            self.shadow = Some((f.scale, s));
        }
        self.fonts(f.scale)?;
        // Mọi thứ có thể lỗi được tạo trước BeginDraw; giữa BeginDraw và EndDraw không có `?`.
        self.brushes()?;
        let sys_docs: Vec<Option<ID2D1SvgDocument>> = f.sys.iter().map(|s| self.svg(s)).collect();
        // Icon của tool đang chạy trong badge cạnh đồng hồ.
        let timer_doc: Option<ID2D1SvgDocument> =
            if f.countdown.is_empty() { None } else { self.svg(&f.countdown_tool.icon_svg()) };
        // Icon SVG của các hàng bảng (cả bảng đang mờ đi), nạp/lấy từ bộ đệm trước BeginDraw.
        let mut panel_docs: HashMap<&str, ID2D1SvgDocument> = HashMap::new();
        for p in f.fading.iter().chain(f.flip_old.iter()).chain(f.panel.iter()) {
            for src in icon_sources(p.rows) {
                if !panel_docs.contains_key(src) {
                    if let Some(doc) = self.svg(src) {
                        panel_docs.insert(src, doc);
                    }
                }
            }
        }

        let surface = self.surface.as_ref().unwrap();
        let fonts = self.fonts.as_ref().unwrap();
        let shadow = &self.shadow.as_ref().unwrap().1;
        let brushes = self.brushes.as_ref().unwrap();
        let glass = self.glass;
        let dc = &self.dc;
        unsafe {
            let mut offset = POINT::default();
            let dxgi: IDXGISurface = surface.BeginDraw(None, &mut offset)?;
            let result = (|| -> Result<()> {
                let target = dc.CreateBitmapFromDxgiSurface(
                    &dxgi,
                    Some(&Self::bitmap_props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)),
                )?;
                dc.SetTarget(&target);
                let drawing = Drawing::begin(dc);
                let base = matrix(1.0, 1.0, offset.x as f32, offset.y as f32);
                dc.SetTransform(&base);
                dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                dc.Clear(Some(&color(0.0, 0.0, 0.0, 0.0)));

                let snap = f.shape == f.idle
                    || f.shape == shape_expanded()
                    || f.shape.lift == 1.0
                    || f.panel.is_some_and(|p| f.shape == shape_for_panel(p.kind, p.layout.viewport_height as f32 / f.scale));
                let (pill, radius) = pill_rect(f.shape, f.scale, snap);
                // Shadow theo bề ngang: idle (cỡ hiện hành) → 0, rộng như mở rộng/bảng → đủ (như progress cũ).
                let widen = (f.shape.w - f.idle.w) / (PILL_EXPANDED_DIP.0 - f.idle.w).max(1.0);
                // Vạch (Line) không có shadow, viền mảnh hay chữ: chỉ nền, mờ dần theo độ nâng.
                let solid = pill_alpha(f.shape);
                let expand = smoothstep(0.0, 1.0, widen) * solid;

                let mut shade = SHADOW_ALPHA * expand;
                if glass {
                    shade = (GLASS_OPEN_SHADOW * expand).max(GLASS_IDLE_SHADOW * solid);
                }
                if shade > 0.005 {
                    self.draw_shadow(shadow, pill, SHADOW_OFFSET_DIP * f.scale, shade);
                }

                let rr = D2D1_ROUNDED_RECT { rect: rf(pill), radiusX: radius, radiusY: radius };
                // Bóng mảnh sát mép của Kính mờ: các vòng 1 px ngay ngoài viên thuốc, lệch xuống 1 DIP, nhạt dần.
                if glass && solid > 0.003 {
                    let area = rf(pill);
                    let reach = GLASS_CONTACT.0 * f.scale;
                    for i in 0..reach as u32 {
                        let fade = 1.0 - i as f32 / reach;
                        let ring = grown(area, radius, i as f32 + 0.5, f.scale);
                        brushes.black.SetOpacity(GLASS_CONTACT.1 * fade * fade * solid);
                        dc.DrawRoundedRectangle(&ring, &brushes.black, 1.0, None);
                    }
                }
                // Nền trong mờ: chép thẳng thay cho pixel shadow bên dưới (mép khử răng cưa nội suy theo độ phủ),
                // để shadow không lộ thành mảng tối dưới viên thuốc; ngoài viên thuốc shadow giữ nguyên.
                // Bảng (cao hơn viên thuốc mở rộng) thì nền đậm dần; pill và vạch giữ đúng độ đục đã chọn.
                let tall = (f.shape.h - shape_expanded().h) / PANEL_SOLID_RISE_DIP;
                brushes.fill.SetColor(&D2D1_COLOR_F { a: panel_alpha(self.fill.a, tall), ..self.fill });
                dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
                dc.FillRoundedRectangle(&rr, &brushes.fill);
                dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
                let inset = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: pill.left + 0.5, top: pill.top + 0.5, right: pill.right - 0.5, bottom: pill.bottom - 0.5 },
                    radiusX: radius - 0.5,
                    radiusY: radius - 0.5,
                };
                if solid > 0.003 {
                    if glass {
                        let area = rf(pill);
                        let (w, h) = (area.right - area.left, area.bottom - area.top);
                        // Ánh trên mép trên, ánh ấm ở mép dưới.
                        brushes.sheen.SetStartPoint(Vector2 { X: 0.0, Y: area.top });
                        brushes.sheen.SetEndPoint(Vector2 { X: 0.0, Y: area.bottom });
                        brushes.sheen.SetOpacity(solid);
                        dc.FillRoundedRectangle(&rr, &brushes.sheen);
                        // Ánh trong: các vòng 1 px lùi dần vào, nhạt dần. Viên thuốc thấp thì nông hơn.
                        let depth = (GLASS_GLOW.0 * f.scale).min(h * 0.35);
                        for i in 0..depth.max(0.0) as u32 {
                            let wide = 1.0 - i as f32 / depth;
                            brushes.light.SetOpacity(GLASS_GLOW.1 * wide * wide * solid);
                            dc.DrawRoundedRectangle(&grown(area, radius, -(i as f32 + 0.5), 0.0), &brushes.light, 1.0, None);
                        }
                        brushes.light.SetOpacity(1.0);
                        // Viền: sáng ở trên và dưới, gần tắt ở giữa.
                        let half = (w * GLASS_LIGHT.0 + h * GLASS_LIGHT.1) / 2.0;
                        let (cx, cy) = (area.left + w / 2.0, area.top + h / 2.0);
                        brushes.rim.SetStartPoint(Vector2 { X: cx - GLASS_LIGHT.0 * half, Y: cy - GLASS_LIGHT.1 * half });
                        brushes.rim.SetEndPoint(Vector2 { X: cx + GLASS_LIGHT.0 * half, Y: cy + GLASS_LIGHT.1 * half });
                        // Nét tối ngoài cùng tách kính khỏi nền sáng.
                        brushes.black.SetOpacity(GLASS_OUTLINE * solid);
                        dc.DrawRoundedRectangle(&grown(area, radius, -0.5, 0.0), &brushes.black, 1.0, None);
                        brushes.black.SetOpacity(1.0);
                        let width = (GLASS_RIM_DIP * f.scale).max(1.0);
                        brushes.rim.SetOpacity(solid);
                        dc.DrawRoundedRectangle(&grown(area, radius, -(1.0 + width / 2.0), 0.0), &brushes.rim, width, None);
                        // Nét vát thứ hai, mờ, cho mép có chiều dày.
                        let bevel = GLASS_BEVEL.0 * f.scale;
                        if h > bevel * 6.0 {
                            brushes.rim.SetOpacity(GLASS_BEVEL.1 * solid);
                            dc.DrawRoundedRectangle(&grown(area, radius, -bevel, 0.0), &brushes.rim, 1.0, None);
                        }
                    } else {
                        brushes.hair.SetOpacity(solid);
                        dc.DrawRoundedRectangle(&inset, &brushes.hair, 1.0, None);
                        brushes.hair.SetOpacity(1.0);
                    }
                }

                // Hiệu ứng vuốt: một dải sáng cam mềm quét một lượt từ trái sang phải trong hàng đồng hồ rồi tắt hẳn.
                if let Some(t) = f.swipe.filter(|t| (0.0..1.0).contains(t)) {
                    let eased = t * t * (3.0 - 2.0 * t);
                    let band = pill.width() * 0.6;
                    let start = pill.left - band + (pill.width() + band) * eased;
                    let envelope = (t / 0.15).min((1.0 - t) / 0.25).clamp(0.0, 1.0);
                    // Dải ghép từ các lát dọc đậm dần vào giữa (mép mềm).
                    const SLICES: usize = 24;
                    for i in 0..SLICES {
                        let k = (std::f32::consts::PI * (i as f32 + 0.5) / SLICES as f32).sin();
                        let clip = D2D_RECT_F {
                            left: (start + band * i as f32 / SLICES as f32).round().max(pill.left),
                            top: pill.top,
                            right: (start + band * (i + 1) as f32 / SLICES as f32).round().min(pill.right),
                            bottom: pill.bottom.min(pill.top + f.idle.h * f.scale),
                        };
                        if clip.right <= clip.left {
                            continue;
                        }
                        dc.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
                        brushes.orange.SetOpacity(0.46 * k * k * envelope);
                        dc.FillRoundedRectangle(&rr, &brushes.orange);
                        dc.PopAxisAlignedClip();
                    }
                    brushes.orange.SetOpacity(1.0);
                }

                // Đồng hồ và badge tool cắt theo viên thuốc đang vẽ (pill chưa kịp rộng thì không lòi ra nền); giữa idle và
                // vạch thì mờ theo độ nâng.
                let clock_a = clock_alpha(f.shape);
                if clock_a > 0.003 {
                    push_layer(dc, rf(pill), clock_a);
                    self.draw_clock(f, fonts, brushes);
                }

                // Tool đang chạy: badge ngay phải chữ giờ (idle, giãn, bảng), nền đặc màu của tool, icon + số màu tương
                // phản với nền đó (đọc được trên mọi theme).
                if !f.countdown.is_empty() && clock_a > 0.003 {
                    let mut rect = countdown_rect(f.idle, f.shape, f.scale);
                    rect.left += f.clock_shift;
                    rect.right += f.clock_shift;
                    let mid = (rect.top + rect.bottom) / 2.0;
                    let h = 16.0 * f.scale;
                    let badge = RectF { left: rect.left, top: mid - h / 2.0, right: rect.right, bottom: mid + h / 2.0 };
                    let pillr = D2D1_ROUNDED_RECT { rect: rf(badge), radiusX: h / 2.0, radiusY: h / 2.0 };
                    let (r, g, b) = f.countdown_tool.rgb();
                    let (r, g, b) = (f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
                    brushes.badge.SetColor(&color(r, g, b, 1.0));
                    dc.FillRoundedRectangle(&pillr, &brushes.badge);
                    let (r, g, b) = f.countdown_tool.ink();
                    brushes.badge.SetColor(&color(f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 1.0));
                    let size = 10.0 * f.scale;
                    if let Some(doc) = &timer_doc {
                        let k = size / 24.0;
                        dc.SetTransform(&(matrix(k, k, badge.left + 6.0 * f.scale, mid - size / 2.0) * base));
                        dc.DrawSvgDocument(doc);
                        dc.SetTransform(&base);
                    }
                    let text = RectF { left: badge.left + (6.0 + 10.0 + 3.0) * f.scale, top: rect.top, right: badge.right, bottom: rect.bottom };
                    self.draw_text(f.countdown, &fonts.date, text, &brushes.badge);
                }
                if clock_a > 0.003 {
                    dc.PopLayer();
                }

                // Huy hiệu thông báo: icon app + số + vạch ngăn, vùng trái viên thuốc idle. Khi giãn, icon đi theo mép
                // trái đang vẽ và mờ dần vào đúng icon đó ở đầu cụm app của hàng 1.
                let badge_a = (1.0 - ((f.shape.w - f.idle.w) / 40.0).max(0.0).min(1.0)) * clock_a;
                let in_idle = badge_a > 0.003 && f.panel.is_none() && f.row1_alpha <= 0.003;
                if !f.badges.is_empty() && in_idle {
                    push_layer(dc, rf(pill), badge_a);
                    let n = f.badges.len().min(BADGE_MAX_APPS);
                    let dx = badge_divider_x(n, f.shape, f.scale) as f32;
                    let (top, bottom) = (pill.top + pill.height() * 0.28, pill.bottom - pill.height() * 0.28);
                    dc.FillRectangle(&D2D_RECT_F { left: dx, top, right: dx + f.scale.round().max(1.0), bottom }, &brushes.sep);
                    for (i, (key, count)) in f.badges.iter().take(n).enumerate() {
                        let slot = badge_slot(i, n, f.shape, f.scale);
                        // Rê chuột: phóng icon ~18% quanh tâm.
                        let grow = if f.badge_hover == Some(i) { slot.width() as f32 * 0.09 } else { 0.0 };
                        let dest = D2D_RECT_F {
                            left: slot.left as f32 - grow,
                            top: slot.top as f32 - grow,
                            right: slot.right as f32 + grow,
                            bottom: slot.bottom as f32 + grow,
                        };
                        if let Some(bmp) = self.icons.get(key) {
                            dc.DrawBitmap(
                                bmp,
                                Some(&dest),
                                1.0,
                                windows::Win32::Graphics::Direct2D::D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                                None,
                                None,
                            );
                        } else {
                            let r = D2D1_ROUNDED_RECT { rect: dest, radiusX: 4.0 * f.scale, radiusY: 4.0 * f.scale };
                            dc.FillRoundedRectangle(&r, &brushes.tile);
                        }
                        // Số thông báo: chấm đỏ góc dưới phải icon (như overlay taskbar).
                        let label = if *count > 9 { "9+".to_owned() } else { count.to_string() };
                        let h = 10.0 * f.scale;
                        let w = if *count > 9 { 14.0 * f.scale } else { h };
                        let (right, bot) = (dest.right + 4.0 * f.scale, dest.bottom + 2.0 * f.scale);
                        let area = D2D_RECT_F { left: right - w, top: bot - h, right, bottom: bot };
                        let pillr = D2D1_ROUNDED_RECT { rect: area, radiusX: h / 2.0, radiusY: h / 2.0 };
                        dc.FillRoundedRectangle(&pillr, &brushes.red);
                        self.draw_text(
                            &label,
                            &fonts.badge,
                            RectF { left: area.left, top: area.top, right: area.right, bottom: area.bottom },
                            &brushes.light,
                        );
                    }
                    dc.PopLayer();
                }

                let hover_brush = &brushes.hover;
                let hover_pad = dip_to_px(5.0, f.scale) as f32;
                let draw_hover = |slot: Rect| {
                    let r = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: slot.left as f32 - hover_pad,
                            top: slot.top as f32 - hover_pad,
                            right: slot.right as f32 + hover_pad,
                            bottom: slot.bottom as f32 + hover_pad,
                        },
                        radiusX: hover_pad * 1.6,
                        radiusY: hover_pad * 1.6,
                    };
                    dc.FillRoundedRectangle(&r, hover_brush);
                };

                if f.row1_alpha > 0.003 {
                    // Hàng 1 mở rộng (ngày, icon hệ thống): cắt theo viên thuốc, mờ theo `row1_alpha`.
                    push_layer(dc, rf(pill), f.row1_alpha.min(1.0));
                    // Hàng 1 bám hai mép viên thuốc đang vẽ (dashboard rộng hơn: ngày/icon dãn sát hai mép).
                    let row_w = row_width_dip(f.shape.w);
                    // Cụm trái: mọi app đang mở (cuộn ngang), icon cắt theo vùng cụm, mờ dần khi bị che một phần;
                    // app có thông báo gắn chấm đỏ kèm số.
                    let region = apps_region(f.idle, f.shape, f.scale);
                    if !f.apps.is_empty() && region.width() > dip_to_px(8.0, f.scale) {
                        let clip = D2D_RECT_F {
                            left: region.left as f32,
                            top: pill.top,
                            right: region.right as f32,
                            bottom: pill.bottom,
                        };
                        push_layer(dc, clip, 1.0);
                        for (i, (key, count)) in f.apps.iter().enumerate() {
                            let slot = app_slot(i, region, f.apps_scroll, f.scale);
                            if slot.right <= region.left || slot.left >= region.right {
                                continue;
                            }
                            let seen = (slot.right.min(region.right) - slot.left.max(region.left)) as f32 / slot.width().max(1) as f32;
                            let grow = if f.apps_hover == Some(i) { slot.width() as f32 * 0.09 } else { 0.0 };
                            let dest = D2D_RECT_F {
                                left: slot.left as f32 - grow,
                                top: slot.top as f32 - grow,
                                right: slot.right as f32 + grow,
                                bottom: slot.bottom as f32 + grow,
                            };
                            if let Some(bmp) = self.icons.get(key) {
                                dc.DrawBitmap(
                                    bmp,
                                    Some(&dest),
                                    seen.max(0.0).min(1.0),
                                    windows::Win32::Graphics::Direct2D::D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                                    None,
                                    None,
                                );
                            } else {
                                let r = D2D1_ROUNDED_RECT { rect: dest, radiusX: 4.0 * f.scale, radiusY: 4.0 * f.scale };
                                dc.FillRoundedRectangle(&r, &brushes.tile);
                            }
                            if *count > 0 && seen > 0.6 {
                                let label = if *count > 9 { "9+".to_owned() } else { count.to_string() };
                                let h = 10.0 * f.scale;
                                let w = if *count > 9 { 14.0 * f.scale } else { h };
                                let (right, bot) = (dest.right + 4.0 * f.scale, dest.bottom + 2.0 * f.scale);
                                let area = D2D_RECT_F { left: right - w, top: bot - h, right, bottom: bot };
                                let pillr = D2D1_ROUNDED_RECT { rect: area, radiusX: h / 2.0, radiusY: h / 2.0 };
                                dc.FillRoundedRectangle(&pillr, &brushes.red);
                                self.draw_text(
                                    &label,
                                    &fonts.badge,
                                    RectF { left: area.left, top: area.top, right: area.right, bottom: area.bottom },
                                    &brushes.light,
                                );
                            }
                        }
                        dc.PopLayer();
                    }
                    for (i, doc) in sys_docs.iter().enumerate() {
                        let slot = sys_icon_slot_w(i, f.sys.len(), f.scale, row_w);
                        if f.hover == Some(Hit::System(i)) || f.active_sys == Some(i) {
                            draw_hover(slot);
                        }
                        if let Some(doc) = doc {
                            let k = slot.width() as f32 / 24.0;
                            dc.SetTransform(&(matrix(k, k, slot.left as f32, slot.top as f32) * base));
                            dc.DrawSvgDocument(doc);
                            dc.SetTransform(&base);
                        }
                    }
                    dc.PopLayer();
                }

                if f.panel.is_some() || f.fading.is_some() || f.flip_old.is_some() {
                    // Nội dung bảng: gốc ở góc trên trái `panel_content_rect`, cắt theo khung nhìn của
                    // bố cục (cùng số với hit-test) và theo hình hiện tại (lúc viên thuốc còn đang giãn).
                    let content = panel_content_rect(f.shape, f.scale);
                    let painter = Painter {
                        dc,
                        dwrite: &self.dwrite,
                        brushes,
                        fonts,
                        svgs: &panel_docs,
                        icons: &self.icons,
                        scale: f.scale,
                    };
                    for p in f.fading.iter().chain(f.flip_old.iter()).chain(f.panel.iter()) {
                        let clip = Rect {
                            bottom: content.bottom.min(content.top + p.layout.viewport_height),
                            ..content
                        };
                        painter.panel(p, clip, (content.left, content.top), &base);
                    }
                    dc.SetTransform(&base);
                }

                if let Some(strip) = f.strip {
                    let painter = Painter {
                        dc,
                        dwrite: &self.dwrite,
                        brushes,
                        fonts,
                        svgs: &panel_docs,
                        icons: &self.icons,
                        scale: f.scale,
                    };
                    painter.strip(strip, &base);
                    dc.SetTransform(&base);
                }
                drawing.end()
            })();
            surface.EndDraw()?;
            result?;
            self.dcomp.Commit()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{is_device_lost, LruCache};
    use windows::core::HRESULT;

    #[test]
    fn svg_cache_keeps_recent_and_evicts_least_recently_used() {
        let mut c = LruCache::new(64);
        for i in 0..64u32 {
            c.insert(&format!("svg{i}"), i);
        }
        assert_eq!(c.map.len(), 64);
        // Dùng lại svg0: mục lâu không dùng nhất giờ là svg1.
        assert_eq!(c.get("svg0"), Some(0));
        c.insert("svg64", 64);
        assert_eq!(c.map.len(), 64);
        assert_eq!(c.get("svg1"), None);
        assert_eq!(c.get("svg0"), Some(0));
        assert_eq!(c.get("svg64"), Some(64));
        // Ghi đè khoá đã có không bỏ mục nào.
        c.insert("svg2", 99);
        assert_eq!(c.map.len(), 64);
        assert_eq!(c.get("svg2"), Some(99));
        assert_eq!(c.get("svg3"), Some(3));
    }

    #[test]
    fn device_lost_codes_are_recognised() {
        for code in [0x8899_000Cu32, 0x887A_0005, 0x887A_0007, 0x887A_0006, 0x887A_0020] {
            assert!(is_device_lost(HRESULT(code as i32)), "{code:#x}");
        }
    }

    #[test]
    fn ordinary_failures_are_not_device_lost() {
        // E_INVALIDARG, E_OUTOFMEMORY, D2DERR_WRONG_STATE, E_FAIL.
        for code in [0x8007_0057u32, 0x8007_000E, 0x8899_0001, 0x8000_4005] {
            assert!(!is_device_lost(HRESULT(code as i32)), "{code:#x}");
        }
    }
}

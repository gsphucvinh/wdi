//! Direct3D11 → Direct2D → DirectComposition: một visual, một surface kích thước cả cửa sổ,
//! một rectangle clip để co giãn viên thuốc bằng animation của compositor.

use windows::core::{w, Interface, Result, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND, POINT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateDevice, ID2D1Bitmap, ID2D1Device, ID2D1DeviceContext, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice2, IDCompositionAnimation, IDCompositionDevice, IDCompositionRectangleClip,
    IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeMedianCut,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::WindowsAndMessaging::HICON;
use windows_numerics::Matrix3x2;
use windypill_core::geometry::Rect;
use windypill_core::spring::CubicSegment;

/// Thứ cần vẽ lên surface (toạ độ cửa sổ, px).
pub struct Scene<'a> {
    pub clock: &'a str,
    pub clock_rect: Rect,
    pub icons: &'a [(Rect, u32)],
    pub font_px: f32,
}

pub struct Gfx {
    _d3d: ID3D11Device,
    dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual,
    surface: Option<IDCompositionSurface>,
    pub clip: IDCompositionRectangleClip,
    dwrite: IDWriteFactory,
    font_family: PCWSTR,
    wic: IWICImagingFactory,
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn rectf(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.left as f32, top: r.top as f32, right: r.right as f32, bottom: r.bottom as f32 }
}

/// Segoe UI Variable chỉ có trên Windows 11; Windows 10 dùng Segoe UI.
fn pick_font(dwrite: &IDWriteFactory) -> PCWSTR {
    unsafe {
        let mut fonts = None;
        if dwrite.GetSystemFontCollection(&mut fonts, false).is_ok() {
            if let Some(fonts) = fonts {
                let (mut index, mut exists) = (0u32, Default::default());
                if fonts.FindFamilyName(w!("Segoe UI Variable Display"), &mut index, &mut exists).is_ok()
                    && exists.as_bool()
                {
                    return w!("Segoe UI Variable Display");
                }
            }
        }
    }
    w!("Segoe UI")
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
            // DComp tạo từ thiết bị D2D thì BeginDraw mới trả được ID2D1DeviceContext.
            let dcomp: IDCompositionDevice = DCompositionCreateDevice2(&d2d)?;
            let target = dcomp.CreateTargetForHwnd(hwnd, true)?;
            let visual = dcomp.CreateVisual()?;
            let clip = dcomp.CreateRectangleClip()?;
            visual.SetClip(&clip)?;
            target.SetRoot(&visual)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let font_family = pick_font(&dwrite);
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            Ok(Gfx { _d3d: d3d, dcomp, _target: target, visual, surface: None, clip, dwrite, font_family, wic })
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

    fn text_format(&self, size: f32) -> Result<IDWriteTextFormat> {
        unsafe {
            let f = self.dwrite.CreateTextFormat(
                self.font_family,
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(f)
        }
    }

    fn icon_bitmap(&self, dc: &ID2D1DeviceContext, hicon: u32) -> Result<ID2D1Bitmap> {
        unsafe {
            let wic_bmp = self.wic.CreateBitmapFromHICON(HICON(hicon as i32 as isize as *mut _))?;
            let conv = self.wic.CreateFormatConverter()?;
            conv.Initialize(
                &wic_bmp,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )?;
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            let rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget = dc;
            rt.CreateBitmapFromWicBitmap(&conv, Some(&props))
        }
    }

    /// Vẽ toàn bộ nội dung một lần: nền đen phủ cả surface (clip quyết định hình dạng),
    /// đồng hồ, hàng icon khay.
    pub fn draw(&self, scene: &Scene) -> Result<()> {
        let Some(surface) = &self.surface else { return Ok(()) };
        unsafe {
            let mut offset = POINT::default();
            let dc: ID2D1DeviceContext = surface.BeginDraw(None, &mut offset)?;
            dc.SetDpi(96.0, 96.0);
            dc.SetTransform(&Matrix3x2::translation(offset.x as f32, offset.y as f32));
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            dc.Clear(Some(&color(0.0, 0.0, 0.0, 1.0)));
            let white = dc.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 1.0), None)?;
            let text: Vec<u16> = scene.clock.encode_utf16().collect();
            let format = self.text_format(scene.font_px)?;
            dc.DrawText(
                &text,
                &format,
                &rectf(scene.clock_rect),
                &white,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            for &(slot, hicon) in scene.icons {
                // Icon hỏng (app đã thoát) thì bỏ qua, không làm hỏng cả khung.
                if let Ok(bmp) = self.icon_bitmap(&dc, hicon) {
                    let rt: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget = &dc;
                    rt.DrawBitmap(&bmp, Some(&rectf(slot)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                }
            }
            // DC của surface DComp do surface quản lý: chỉ gọi surface.EndDraw, không gọi dc.EndDraw.
            surface.EndDraw()?;
        }
        Ok(())
    }

    pub fn animation(&self, segs: &[CubicSegment], end_offset: f64, end_value: f32) -> Result<IDCompositionAnimation> {
        unsafe {
            let a = self.dcomp.CreateAnimation()?;
            for s in segs {
                a.AddCubic(s.begin, s.c0, s.c1, s.c2, s.c3)?;
            }
            a.End(end_offset, end_value)?;
            Ok(a)
        }
    }

    pub fn commit(&self) -> Result<()> {
        unsafe { self.dcomp.Commit() }
    }
}

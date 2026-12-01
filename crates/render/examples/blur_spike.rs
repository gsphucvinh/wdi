//! Spike: can the pill show a blurred view of what is behind it, clipped to its rounded shape?
//!
//! `cargo run -p windypill-render --example blur_spike -- --accent|--accent-rgn|--blurbehind|--composition|--plain [--hold S]`
//!
//! Opens a colourful backdrop window (stripes + text) at the top centre of the primary monitor, then a
//! topmost pill window over it. The pill window is larger than the pill (40 DIP margin each side) so it
//! shows whether the blur covers the window rectangle or only the pill. Both windows close themselves
//! after `--hold` seconds (default 8) through a timer in their own message loop.

use std::env;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::core::{s, w, Interface, Result, BOOL};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateDevice, ID2D1DeviceContext, ID2D1Image, ID2D1RenderTarget, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER,
};
use windows::Win32::Graphics::Dwm::{DwmEnableBlurBehindWindow, DWM_BB_BLURREGION, DWM_BB_ENABLE, DWM_BLURBEHIND};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetMonitorInfoW,
    MonitorFromPoint, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, TextOutW, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTOPRIMARY, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostQuitMessage, RegisterClassW,
    SetTimer, SetWindowPos, ShowWindow, TranslateMessage, HWND_TOPMOST, MA_NOACTIVATE, MSG, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SW_SHOWNOACTIVATE, WM_DESTROY, WM_MOUSEACTIVATE, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::UI::Color;
use windows::UI::Composition::Compositor;
use windows_numerics::{Matrix3x2, Vector2, Vector3};

const PILL_DIP: (f32, f32) = (380.0, 74.0);
const RADIUS_DIP: f32 = 22.0;
const MARGIN_DIP: f32 = 40.0;
const PILL_TOP_DIP: f32 = 30.0;
const BACKDROP_DIP: (f32, f32) = (760.0, 220.0);

static BACKDROP: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Variant {
    Accent,
    AccentRgn,
    BlurBehind,
    Composition,
    Plain,
}

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WinCompAttrData {
    attrib: u32,
    data: *mut c_void,
    size: usize,
}

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

type SetWcaFn = unsafe extern "system" fn(HWND, *mut WinCompAttrData) -> BOOL;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let variant = if has("--accent-rgn") {
        Variant::AccentRgn
    } else if has("--accent") {
        Variant::Accent
    } else if has("--blurbehind") {
        Variant::BlurBehind
    } else if has("--composition") {
        Variant::Composition
    } else if has("--plain") {
        Variant::Plain
    } else {
        eprintln!("--accent | --accent-rgn | --blurbehind | --composition | --plain [--hold S]");
        return Ok(());
    };
    let opt = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    let hold = opt("--hold").and_then(|v| v.parse::<u32>().ok()).unwrap_or(8);
    // Diagnostics: accent GradientColor (hex AABBGGRR), accent state, keep the redirection bitmap,
    // apply the window region after ShowWindow, skip the D2D pill, plain backdrop brush (not host).
    let tint = opt("--tint").and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()).unwrap_or(0xCC00_0000);
    let state = opt("--state").and_then(|v| v.parse::<u32>().ok()).unwrap_or(ACCENT_ENABLE_ACRYLICBLURBEHIND);
    let redirect = has("--redirect");
    let rgn_late = has("--rgn-late");
    let rgn_any = has("--rgn");
    let no_pill = has("--no-pill");
    let plain_backdrop = has("--backdrop-brush");

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut info);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let scale = dx as f32 / 96.0;
        let m = info.rcMonitor;
        let px = |dip: f32| (dip * scale).round() as i32;

        let instance = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(backdrop_proc),
            hInstance: instance.into(),
            lpszClassName: w!("BlurSpikeBackdrop"),
            ..Default::default()
        });
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(pill_proc),
            hInstance: instance.into(),
            lpszClassName: w!("BlurSpikePill"),
            ..Default::default()
        });

        // Colourful backdrop: topmost, never activated.
        let (bw, bh) = (px(BACKDROP_DIP.0), px(BACKDROP_DIP.1));
        let backdrop = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            w!("BlurSpikeBackdrop"),
            w!("blur spike backdrop"),
            WS_POPUP,
            m.left + (m.right - m.left - bw) / 2,
            m.top,
            bw,
            bh,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        BACKDROP.store(backdrop.0 as isize, Ordering::SeqCst);
        let _ = ShowWindow(backdrop, SW_SHOWNOACTIVATE);

        // Pill window: larger than the pill so we can tell window-rect blur from pill-only blur.
        let (pw, ph) = (px(PILL_DIP.0), px(PILL_DIP.1));
        let (ww, wh) = (pw + 2 * px(MARGIN_DIP), ph + 2 * px(MARGIN_DIP));
        let pill = D2D_RECT_F {
            left: px(MARGIN_DIP) as f32,
            top: px(MARGIN_DIP) as f32,
            right: (px(MARGIN_DIP) + pw) as f32,
            bottom: (px(MARGIN_DIP) + ph) as f32,
        };
        let radius = RADIUS_DIP * scale;
        let hwnd = CreateWindowExW(
            if redirect {
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE
            } else {
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP
            },
            w!("BlurSpikePill"),
            w!("blur spike pill"),
            WS_POPUP,
            m.left + (m.right - m.left - ww) / 2,
            m.top + px(PILL_TOP_DIP) - px(MARGIN_DIP),
            ww,
            wh,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        let rgn = || {
            CreateRoundRectRgn(
                pill.left as i32,
                pill.top as i32,
                pill.right as i32 + 1,
                pill.bottom as i32 + 1,
                (radius * 2.0).round() as i32,
                (radius * 2.0).round() as i32,
            )
        };

        match variant {
            Variant::Accent | Variant::AccentRgn => {
                let user32 = GetModuleHandleW(w!("user32.dll"))?;
                let f = GetProcAddress(user32, s!("SetWindowCompositionAttribute")).expect("SetWindowCompositionAttribute");
                let set: SetWcaFn = std::mem::transmute(f);
                let mut policy = AccentPolicy {
                    state,
                    flags: 0,
                    gradient_color: tint,
                    animation_id: 0,
                };
                let mut data = WinCompAttrData {
                    attrib: WCA_ACCENT_POLICY,
                    data: &mut policy as *mut _ as *mut c_void,
                    size: std::mem::size_of::<AccentPolicy>(),
                };
                let ok = set(hwnd, &mut data);
                println!("SetWindowCompositionAttribute -> {}", ok.as_bool());
                if variant == Variant::AccentRgn && !rgn_late {
                    let r = SetWindowRgn(hwnd, Some(rgn()), true);
                    println!("SetWindowRgn -> {r}");
                }
            }
            Variant::BlurBehind => {
                let bb = DWM_BLURBEHIND {
                    dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
                    fEnable: true.into(),
                    hRgnBlur: rgn(),
                    fTransitionOnMaximized: false.into(),
                };
                let r = DwmEnableBlurBehindWindow(hwnd, &bb);
                println!("DwmEnableBlurBehindWindow -> {r:?}");
            }
            _ => {}
        }

        // Keep every compositor object alive for the window's lifetime.
        let _keep: Box<dyn std::any::Any> = if variant == Variant::Composition {
            Box::new(composition(hwnd, pill, radius, plain_backdrop)?)
        } else if no_pill {
            Box::new(())
        } else {
            Box::new(d2d_pill(hwnd, ww, wh, pill, radius, scale)?)
        };

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if (variant == Variant::AccentRgn && rgn_late) || rgn_any {
            let r = SetWindowRgn(hwnd, Some(rgn()), true);
            println!("SetWindowRgn (after show) -> {r}");
        }
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        println!(
            "{variant:?}: scale {scale}, window {ww}x{wh}, pill {pw}x{ph} radius {radius:.1}px, holding {hold}s"
        );
        SetTimer(Some(hwnd), 1, hold * 1000, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

/// D3D11 → D2D → DComp, one surface the size of the window: transparent, plus an antialiased
/// 80% black rounded rect and a "14:05" label.
unsafe fn d2d_pill(hwnd: HWND, ww: i32, wh: i32, pill: D2D_RECT_F, radius: f32, scale: f32) -> Result<impl std::any::Any> {
    let mut d3d = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        Default::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut d3d),
        None,
        None,
    )?;
    let d3d = d3d.unwrap();
    let dxgi: IDXGIDevice = d3d.cast()?;
    let d2d = D2D1CreateDevice(&dxgi, None)?;
    let dc: ID2D1DeviceContext = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
    let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
    let target = dcomp.CreateTargetForHwnd(hwnd, true)?;
    let visual = dcomp.CreateVisual()?;
    target.SetRoot(&visual)?;
    let surface = dcomp.CreateSurface(ww as u32, wh as u32, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
    visual.SetContent(&surface)?;

    let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
    let fmt = dwrite.CreateTextFormat(
        w!("Segoe UI"),
        None,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        13.5 * scale,
        w!(""),
    )?;
    fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
    fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    let black = dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.8 }, None)?;
    let white = dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;

    let mut offset = POINT::default();
    let surf: IDXGISurface = surface.BeginDraw(None, &mut offset)?;
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        colorContext: std::mem::ManuallyDrop::new(None),
    };
    let bmp = dc.CreateBitmapFromDxgiSurface(&surf, Some(&props))?;
    dc.SetTarget(&bmp);
    dc.BeginDraw();
    dc.SetTransform(&Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: offset.x as f32, M32: offset.y as f32 });
    dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    dc.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
    dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: pill, radiusX: radius, radiusY: radius }, &black);
    let text: Vec<u16> = "14:05".encode_utf16().collect();
    let rt: &ID2D1RenderTarget = &dc;
    rt.DrawText(&text, &fmt, &pill, &white, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
    let r = dc.EndDraw(None, None);
    dc.SetTarget(None::<&ID2D1Image>);
    surface.EndDraw()?;
    r?;
    dcomp.Commit()?;
    Ok((d3d, d2d, dc, dcomp, target, visual, surface))
}

/// Windows.UI.Composition desktop interop: host backdrop brush + 80% black, both clipped by an
/// antialiased rounded-rect geometric clip (CompositionRoundedRectangleGeometry needs 1809+).
unsafe fn composition(hwnd: HWND, pill: D2D_RECT_F, radius: f32, plain_backdrop: bool) -> Result<impl std::any::Any> {
    let controller = CreateDispatcherQueueController(DispatcherQueueOptions {
        dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
        threadType: DQTYPE_THREAD_CURRENT,
        apartmentType: DQTAT_COM_STA,
    })?;
    let compositor = Compositor::new()?;
    let interop: ICompositorDesktopInterop = compositor.cast()?;
    let target = interop.CreateDesktopWindowTarget(hwnd, true)?;
    let root = compositor.CreateContainerVisual()?;
    root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
    target.SetRoot(&root)?;

    let size = Vector2 { X: pill.right - pill.left, Y: pill.bottom - pill.top };
    let offset = Vector3 { X: pill.left, Y: pill.top, Z: 0.0 };
    let clip = || -> Result<_> {
        let g = compositor.CreateRoundedRectangleGeometry()?;
        g.SetSize(size)?;
        g.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
        compositor.CreateGeometricClipWithGeometry(&g)
    };

    let blur = compositor.CreateSpriteVisual()?;
    blur.SetSize(size)?;
    blur.SetOffset(offset)?;
    if plain_backdrop {
        blur.SetBrush(&compositor.CreateBackdropBrush()?)?;
    } else {
        blur.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
    }
    blur.SetClip(&clip()?)?;

    let tint = compositor.CreateSpriteVisual()?;
    tint.SetSize(size)?;
    tint.SetOffset(offset)?;
    tint.SetBrush(&compositor.CreateColorBrushWithColor(Color { A: 204, R: 0, G: 0, B: 0 })?)?;
    tint.SetClip(&clip()?)?;

    root.Children()?.InsertAtTop(&blur)?;
    root.Children()?.InsertAtTop(&tint)?;
    Ok((controller, compositor, target, root, blur, tint))
}

fn hue(h: f32) -> COLORREF {
    let h = h.rem_euclid(1.0) * 6.0;
    let x = 1.0 - ((h % 2.0) - 1.0).abs();
    let (r, g, b) = match h as i32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    let c = |v: f32| (v * 255.0) as u32;
    COLORREF(c(r) | (c(g) << 8) | (c(b) << 16))
}

unsafe extern "system" fn backdrop_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let rc = ps.rcPaint;
            // Vertical colour stripes, shifted per band: high-frequency detail a blur must smear.
            let (sw, band) = (14, 24);
            let mut y = 0;
            while y < rc.bottom {
                let mut x = 0;
                while x < rc.right {
                    let i = x / sw + (y / band) * 3;
                    let brush = CreateSolidBrush(hue(i as f32 / 11.0));
                    FillRect(hdc, &RECT { left: x, top: y, right: x + sw, bottom: y + band }, brush);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                    x += sw;
                }
                y += band;
            }
            let font = CreateFontW(
                -64, 0, 0, 0, 900, 0, 0, 0, Default::default(), Default::default(), Default::default(),
                Default::default(), 0, w!("Segoe UI"),
            );
            let old = SelectObject(hdc, HGDIOBJ(font.0));
            SetBkMode(hdc, TRANSPARENT);
            for (i, line) in ["WINDYPILL BLUR SPIKE", "0123456789 ABCDEFGH"].iter().enumerate() {
                let t: Vec<u16> = line.encode_utf16().collect();
                SetTextColor(hdc, COLORREF(if i == 0 { 0x000000 } else { 0xFFFFFF }));
                let _ = TextOutW(hdc, 60 + i as i32 * 90, 30 + i as i32 * 110, &t);
            }
            SelectObject(hdc, old);
            let _ = DeleteObject(HGDIOBJ(font.0));
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn pill_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => {
            let b = BACKDROP.swap(0, Ordering::SeqCst);
            if b != 0 {
                let _ = DestroyWindow(HWND(b as *mut c_void));
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

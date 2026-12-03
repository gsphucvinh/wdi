//! Menu popup vẽ tay (cửa sổ layered + Direct2D) đồng bộ với viên thuốc: nền tối bo góc, hàng sáng khi rê, chữ trắng,
//! mục mờ, dấu tick. Thay `TrackPopupMenuEx` (menu native sáng/tối theo hệ thống, góc vuông).
//!
//! Vòng lặp modal riêng: chuột được capture để bấm ra ngoài thì đóng; phím ↑ ↓ Enter Esc lấy từ message của luồng
//! (island đang là foreground). Message của cửa sổ khác vẫn được dispatch như menu native.

use std::borrow::Cow;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1RenderTarget, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, MonitorFromPoint, ReleaseDC,
    SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Graphics::Direct2D::ID2D1DCRenderTarget;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostQuitMessage, RegisterClassW,
    ShowWindow, UpdateLayeredWindow, MSG, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_CAPTURECHANGED, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windypill_core::log;

/// Một mục của menu: id 0 dành cho "không chọn gì". `text` có thể chứa `\t` tách phần phím tắt căn phải.
#[derive(Clone)]
pub enum MenuItem {
    Separator,
    Text { id: u32, text: Cow<'static, str>, enabled: bool, checked: bool },
}

const ITEM_DIP: f32 = 30.0;
const SEP_DIP: f32 = 9.0;
const PAD_DIP: f32 = 6.0;
const SIDE_DIP: f32 = 6.0;
const CHECK_COL_DIP: f32 = 24.0;
const TEXT_PAD_DIP: f32 = 10.0;
const HINT_GAP_DIP: f32 = 24.0;
const MIN_W_DIP: f32 = 190.0;
const RADIUS_DIP: f32 = 14.0;
const FONT_DIP: f32 = 13.0;
const CLASS: PCWSTR = w!("WindyPillMenu");

fn col(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

struct Row {
    item: MenuItem,
    label: String,
    hint: String,
    top: f32,
    h: f32,
}

struct Layout {
    rows: Vec<Row>,
    w: f32,
    h: f32,
}

fn font_family(dwrite: &IDWriteFactory) -> PCWSTR {
    unsafe {
        let mut fonts = None;
        if dwrite.GetSystemFontCollection(&mut fonts, false).is_ok() {
            if let Some(fonts) = fonts {
                let (mut index, mut exists) = (0u32, Default::default());
                if fonts.FindFamilyName(w!("Segoe UI Variable Text"), &mut index, &mut exists).is_ok() && exists.as_bool() {
                    return w!("Segoe UI Variable Text");
                }
            }
        }
    }
    w!("Segoe UI")
}

fn format(dwrite: &IDWriteFactory, family: PCWSTR, size: f32, trailing: bool) -> Option<IDWriteTextFormat> {
    unsafe {
        let f = dwrite
            .CreateTextFormat(family, None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))
            .ok()?;
        f.SetTextAlignment(if trailing { DWRITE_TEXT_ALIGNMENT_TRAILING } else { DWRITE_TEXT_ALIGNMENT_LEADING }).ok()?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER).ok()?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
        Some(f)
    }
}

fn measure(dwrite: &IDWriteFactory, f: &IDWriteTextFormat, s: &str) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    let wide: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        let Ok(layout) = dwrite.CreateTextLayout(&wide, f, 10_000.0, 1_000.0) else { return 0.0 };
        let mut m = Default::default();
        if layout.GetMetrics(&mut m).is_err() {
            return 0.0;
        }
        m.widthIncludingTrailingWhitespace
    }
}

fn layout(items: &[MenuItem], dwrite: &IDWriteFactory, f: &IDWriteTextFormat, k: f32) -> Layout {
    let mut rows = Vec::new();
    let mut y = PAD_DIP * k;
    let mut widest = 0.0f32;
    for it in items {
        let (label, hint, h) = match it {
            MenuItem::Separator => (String::new(), String::new(), SEP_DIP * k),
            MenuItem::Text { text, .. } => {
                let (l, r) = text.split_once('\t').unwrap_or((text, ""));
                let need = measure(dwrite, f, l) + if r.is_empty() { 0.0 } else { HINT_GAP_DIP * k + measure(dwrite, f, r) };
                widest = widest.max(need);
                (l.to_owned(), r.to_owned(), ITEM_DIP * k)
            }
        };
        rows.push(Row { item: it.clone(), label, hint, top: y, h });
        y += h;
    }
    let w = ((SIDE_DIP * 2.0 + CHECK_COL_DIP + TEXT_PAD_DIP * 2.0) * k + widest).max(MIN_W_DIP * k).ceil();
    Layout { rows, w, h: (y + PAD_DIP * k).ceil() }
}

fn hit(l: &Layout, x: f32, y: f32) -> Option<usize> {
    l.rows.iter().position(|r| {
        matches!(r.item, MenuItem::Text { enabled: true, .. }) && y >= r.top && y < r.top + r.h && x >= 0.0 && x < l.w
    })
}

struct Surface {
    dc: windows::Win32::Graphics::Gdi::HDC,
    bmp: windows::Win32::Graphics::Gdi::HGDIOBJ,
    old: windows::Win32::Graphics::Gdi::HGDIOBJ,
    rt: ID2D1DCRenderTarget,
    w: i32,
    h: i32,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp);
            let _ = DeleteDC(self.dc);
        }
    }
}

fn surface(factory: &ID2D1Factory, w: i32, h: i32) -> Option<Surface> {
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let _ = ReleaseDC(None, screen);
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old = SelectObject(dc, bmp.into());
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 0.0,
            dpiY: 0.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let rt = factory.CreateDCRenderTarget(&props).ok()?;
        rt.BindDC(dc, &RECT { left: 0, top: 0, right: w, bottom: h }).ok()?;
        Some(Surface { dc, bmp: bmp.into(), old, rt, w, h })
    }
}

fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: l, top: t, right: r, bottom: b }
}

/// Vẽ menu vào `s` rồi đẩy lên cửa sổ layered.
#[allow(clippy::too_many_arguments)]
fn paint(
    s: &Surface,
    hwnd: HWND,
    at: POINT,
    l: &Layout,
    hover: Option<usize>,
    left: &IDWriteTextFormat,
    right: &IDWriteTextFormat,
    k: f32,
) -> Option<()> {
    unsafe {
        let rt: ID2D1RenderTarget = s.rt.cast().ok()?;
        let white = rt.CreateSolidColorBrush(&col(1.0, 1.0, 1.0, 1.0), None).ok()?;
        let dim = rt.CreateSolidColorBrush(&col(1.0, 1.0, 1.0, 0.55), None).ok()?;
        let off = rt.CreateSolidColorBrush(&col(1.0, 1.0, 1.0, 0.32), None).ok()?;
        let bg = rt.CreateSolidColorBrush(&col(0.09, 0.09, 0.10, 0.97), None).ok()?;
        let border = rt.CreateSolidColorBrush(&col(1.0, 1.0, 1.0, 0.12), None).ok()?;
        let hl = rt.CreateSolidColorBrush(&col(1.0, 1.0, 1.0, 0.13), None).ok()?;
        let sep = rt.CreateSolidColorBrush(&col(1.0, 1.0, 1.0, 0.14), None).ok()?;
        rt.BeginDraw();
        rt.Clear(Some(&col(0.0, 0.0, 0.0, 0.0)));
        let (w, h) = (s.w as f32, s.h as f32);
        let rad = RADIUS_DIP * k;
        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(0.5, 0.5, w - 0.5, h - 0.5), radiusX: rad, radiusY: rad }, &bg);
        rt.DrawRoundedRectangle(
            &D2D1_ROUNDED_RECT { rect: rect(0.5, 0.5, w - 0.5, h - 0.5), radiusX: rad, radiusY: rad },
            &border,
            1.0,
            None,
        );
        for (i, r) in l.rows.iter().enumerate() {
            match &r.item {
                MenuItem::Separator => {
                    let y = (r.top + r.h / 2.0).round() + 0.5;
                    rt.FillRectangle(&rect(SIDE_DIP * k + 6.0 * k, y - 0.5, w - SIDE_DIP * k - 6.0 * k, y + 0.5), &sep);
                }
                &MenuItem::Text { enabled, checked, .. } => {
                    let area = rect(SIDE_DIP * k, r.top, w - SIDE_DIP * k, r.top + r.h);
                    if hover == Some(i) {
                        let rr = 9.0 * k;
                        rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: area, radiusX: rr, radiusY: rr }, &hl);
                    }
                    let brush = if enabled { &white } else { &off };
                    if checked {
                        let tick: Vec<u16> = "✓".encode_utf16().collect();
                        rt.DrawText(&tick, left, &rect(area.left + 6.0 * k, r.top, area.left + (CHECK_COL_DIP + 4.0) * k, r.top + r.h), brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                    }
                    let tx = area.left + (CHECK_COL_DIP + TEXT_PAD_DIP - 4.0) * k;
                    let label: Vec<u16> = r.label.encode_utf16().collect();
                    rt.DrawText(&label, left, &rect(tx, r.top, area.right, r.top + r.h), brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                    if !r.hint.is_empty() {
                        let hint: Vec<u16> = r.hint.encode_utf16().collect();
                        let hb = if enabled { &dim } else { &off };
                        rt.DrawText(&hint, right, &rect(tx, r.top, area.right - TEXT_PAD_DIP * k, r.top + r.h), hb, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                    }
                }
            }
        }
        rt.EndDraw(None, None).ok()?;
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let (size, src) = (SIZE { cx: s.w, cy: s.h }, POINT { x: 0, y: 0 });
        UpdateLayeredWindow(hwnd, None, Some(&at), Some(&size), Some(s.dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA).ok()?;
        Some(())
    }
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn lo(l: LPARAM) -> i32 {
    (l.0 & 0xFFFF) as i16 as i32
}
fn hi(l: LPARAM) -> i32 {
    ((l.0 >> 16) & 0xFFFF) as i16 as i32
}

/// Hiện menu tại toạ độ màn hình `x, y`, chủ là `owner`; chạy vòng lặp modal tới khi chọn/đóng. Trả id đã chọn
/// (0: không chọn / lỗi). Lỗi dựng đồ hoạ trả `None` để người gọi dùng menu native.
pub fn run(owner: HWND, x: i32, y: i32, items: &[MenuItem]) -> Option<u32> {
    unsafe {
        let dpi = GetDpiForWindow(owner);
        let k = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let family = font_family(&dwrite);
        let left = format(&dwrite, family, FONT_DIP * k, false)?;
        let right = format(&dwrite, family, FONT_DIP * k, true)?;
        let l = layout(items, &dwrite, &left, k);
        let (w, h) = (l.w as i32, l.h as i32);
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let surf = surface(&factory, w, h)?;

        // Đặt trong vùng làm việc của màn hình chứa con trỏ; tràn xuống dưới / sang phải thì lật lên / sang trái.
        let pt = POINT { x, y };
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let wa = mi.rcWork;
        let mut at = POINT { x, y };
        if at.x + w > wa.right {
            at.x = (x - w).max(wa.left);
        }
        if at.y + h > wa.bottom {
            at.y = (y - h).max(wa.top);
        }

        let inst = GetModuleHandleW(None).ok()?;
        let wc = WNDCLASSW { lpfnWndProc: Some(menu_proc), hInstance: inst.into(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&wc); // đăng ký lại báo lỗi "đã tồn tại": bỏ qua
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            w!(""),
            WS_POPUP,
            at.x,
            at.y,
            w,
            h,
            None,
            None,
            Some(inst.into()),
            None,
        )
        .ok()?;

        let mut hover: Option<usize> = None;
        if paint(&surf, hwnd, at, &l, hover, &left, &right, k).is_none() {
            let _ = DestroyWindow(hwnd);
            return None;
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetCapture(hwnd);

        let mut picked: Option<usize> = None;
        let mut done = false;
        let enabled: Vec<usize> =
            l.rows.iter().enumerate().filter(|(_, r)| matches!(r.item, MenuItem::Text { enabled: true, .. })).map(|(i, _)| i).collect();
        let mut msg = MSG::default();
        while !done {
            let r = GetMessageW(&mut msg, None, 0, 0);
            if r.0 <= 0 {
                if msg.message == WM_QUIT {
                    PostQuitMessage(msg.wParam.0 as i32);
                }
                break;
            }
            let (x, y) = (lo(msg.lParam) as f32, hi(msg.lParam) as f32);
            let mut next_hover = hover;
            match msg.message {
                _ if msg.hwnd == hwnd => match msg.message {
                    WM_MOUSEMOVE => next_hover = hit(&l, x, y),
                    WM_LBUTTONUP | WM_RBUTTONUP => {
                        picked = hit(&l, x, y);
                        let inside = x >= 0.0 && y >= 0.0 && x < l.w && y < l.h;
                        // Thả trong menu nhưng không trúng mục bật (đường kẻ, mục mờ): giữ menu mở.
                        done = picked.is_some() || !inside;
                    }
                    WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                        if !(x >= 0.0 && y >= 0.0 && x < l.w && y < l.h) {
                            done = true;
                        }
                    }
                    WM_CAPTURECHANGED => done = true,
                    _ => {}
                },
                WM_KEYDOWN | WM_SYSKEYDOWN => {
                    let vk = msg.wParam.0 as u16;
                    if vk == VK_ESCAPE.0 {
                        done = true;
                    } else if vk == VK_RETURN.0 {
                        picked = hover;
                        done = true;
                    } else if vk == VK_DOWN.0 || vk == VK_UP.0 {
                        let cur = hover.and_then(|h| enabled.iter().position(|&i| i == h));
                        let n = enabled.len();
                        if n > 0 {
                            let idx = match (cur, vk == VK_DOWN.0) {
                                (None, true) => 0,
                                (None, false) => n - 1,
                                (Some(c), true) => (c + 1) % n,
                                (Some(c), false) => (c + n - 1) % n,
                            };
                            next_hover = Some(enabled[idx]);
                        }
                    }
                    // Phím không tới ô nhập / cửa sổ khác trong lúc menu mở.
                    if next_hover != hover {
                        hover = next_hover;
                        let _ = paint(&surf, hwnd, at, &l, hover, &left, &right, k);
                    }
                    continue;
                }
                _ => {
                    let _ = DispatchMessageW(&msg);
                    continue;
                }
            }
            if next_hover != hover {
                hover = next_hover;
                let _ = paint(&surf, hwnd, at, &l, hover, &left, &right, k);
            }
        }
        let _ = ReleaseCapture();
        let _ = DestroyWindow(hwnd);
        let id = picked.and_then(|i| match l.rows[i].item {
            MenuItem::Text { id, .. } => Some(id),
            MenuItem::Separator => None,
        });
        log::line(&format!("custom_menu_closed id={id:?}"));
        Some(id.unwrap_or(0))
    }
}

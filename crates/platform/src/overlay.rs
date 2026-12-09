//! Cửa sổ phủ mọi màn hình bằng ảnh vừa chụp ("đứng hình") để khoanh vùng, lấy màu một điểm hoặc đo pixel.
//! Vòng lặp modal riêng như `custom_menu`; huỷ bằng Esc, chuột phải, mất kích hoạt hoặc mất capture khi đang kéo.
//! Cửa sổ và bitmap chỉ sống trong lúc gọi.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteDC,
    DeleteObject, EndPaint, FillRect, FrameRect, GetDC, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, ReleaseDC, SelectObject,
    SetBkMode, SetStretchBltMode, SetTextColor, StretchBlt, TextOutW, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, COLORONCOLOR, DEFAULT_CHARSET, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, TRANSPARENT, GetTextExtentPoint32W,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RIGHT, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW, IsWindow, LoadCursorW, PostQuitMessage,
    RegisterClassW, SetCursorPos, SetForegroundWindow, ShowWindow, TranslateMessage, IDC_CROSS, MSG, SW_SHOW, WA_INACTIVE,
    WM_ACTIVATE, WM_CAPTURECHANGED, WM_CLOSE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
    WM_RBUTTONUP, WM_MOUSEWHEEL, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windypill_core::log;
use windypill_core::ruler::{self, Span};
use windypill_core::screen_tools::{selection, PxRect, Rgb};

use crate::screen_capture::Frame;
use crate::worker::guard_callback;

const CLASS: PCWSTR = w!("WindyPillOverlay");
/// Số pixel nguồn mỗi cạnh kính lúp (lẻ: pixel đang chọn ở giữa) và cỡ phóng (DIP mỗi pixel).
const LENS_PX: i32 = 11;
const LENS_ZOOM_DIP: f32 = 12.0;
const LABEL_DIP: f32 = 30.0;
const LENS_GAP_DIP: f32 = 24.0;

/// Chỉ một lớp phủ tại một thời điểm.
static OPEN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Region,
    Color,
    Ruler,
}

#[derive(Clone, Copy)]
enum Outcome {
    Cancelled,
    Region(PxRect),
    Color(Rgb),
    Size(u32, u32),
}

/// Bitmap GDI kèm DC đã chọn nó.
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}

impl Surface {
    unsafe fn new(dc: HDC, bmp: HBITMAP) -> Self {
        let old = SelectObject(dc, bmp.into());
        Self { dc, bmp, old }
    }

    /// Bitmap chứa `bgra` (hàng trên trước).
    unsafe fn from_pixels(screen: HDC, w: i32, h: i32, bgra: impl Iterator<Item = u8>) -> Option<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, w as usize * h as usize * 4);
        for (d, s) in dst.iter_mut().zip(bgra) {
            *d = s;
        }
        Some(Self::new(CreateCompatibleDC(Some(screen)), bmp))
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

struct State {
    mode: Mode,
    origin: (i32, i32),
    size: (i32, i32),
    bright: Surface,
    /// Nền tối của chế độ khoanh vùng.
    dim: Option<Surface>,
    back: Surface,
    /// Con trỏ và điểm nhấn, toạ độ trong cửa sổ.
    cursor: (i32, i32),
    anchor: Option<(i32, i32)>,
    outcome: Option<Outcome>,
    /// Chế độ đo: bản sao ảnh để dò mép (rỗng ở chế độ khác) và dung sai chỉnh bằng con lăn.
    pixels: Vec<u8>,
    tolerance: u8,
}

impl State {
    /// Màu pixel của ảnh đứng hình, toạ độ cửa sổ.
    fn pixel(&self, x: i32, y: i32) -> Option<Rgb> {
        if x < 0 || y < 0 || x >= self.size.0 || y >= self.size.1 {
            return None;
        }
        let at = (y as usize * self.size.0 as usize + x as usize) * 4;
        let p = self.pixels.get(at..at + 3)?;
        Some(Rgb { r: p[2], g: p[1], b: p[0] })
    }

    fn span(&self) -> Option<Span> {
        ruler::edge_span(|x, y| self.pixel(x, y), self.cursor.0, self.cursor.1, self.tolerance)
    }
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Sửa trạng thái; bỏ qua khi message lồng nhau đang giữ nó.
fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

fn finish(o: Outcome) {
    with_state(|s| {
        s.outcome.get_or_insert(o);
    });
}

fn point(l: LPARAM) -> (i32, i32) {
    (i32::from(l.0 as u16 as i16), i32::from((l.0 >> 16) as u16 as i16))
}

fn colorref(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16)
}

unsafe fn fill(dc: HDC, r: RECT, c: COLORREF) {
    let brush = CreateSolidBrush(c);
    FillRect(dc, &r, brush);
    let _ = DeleteObject(brush.into());
}

unsafe fn outline(dc: HDC, r: RECT, c: COLORREF) {
    let brush = CreateSolidBrush(c);
    FrameRect(dc, &r, brush);
    let _ = DeleteObject(brush.into());
}

/// (chữ nhật màn hình đang chứa con trỏ theo toạ độ cửa sổ, tỉ lệ DPI của nó).
unsafe fn monitor_at(s: &State) -> (RECT, f32) {
    let p = POINT { x: s.cursor.0 + s.origin.0, y: s.cursor.1 + s.origin.1 };
    let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let r = if GetMonitorInfoW(mon, &mut info).as_bool() {
        let m = info.rcMonitor;
        RECT { left: m.left - s.origin.0, top: m.top - s.origin.1, right: m.right - s.origin.0, bottom: m.bottom - s.origin.1 }
    } else {
        RECT { left: 0, top: 0, right: s.size.0, bottom: s.size.1 }
    };
    let (mut dx, mut dy) = (96u32, 96u32);
    let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    (r, dx as f32 / 96.0)
}

/// Kính lúp, ô màu và mã HEX cạnh con trỏ; lật sang phía còn chỗ trên màn hình đang đứng.
unsafe fn draw_lens(s: &State) {
    let (mon, scale) = monitor_at(s);
    let px = |dip: f32| (dip * scale).round() as i32;
    let zoom = px(LENS_ZOOM_DIP).max(4);
    let side = zoom * LENS_PX;
    let label = px(LABEL_DIP);
    let gap = px(LENS_GAP_DIP);
    let (cx, cy) = s.cursor;
    let x = if cx + gap + side <= mon.right { cx + gap } else { cx - gap - side };
    let y = if cy + gap + side + label <= mon.bottom { cy + gap } else { cy - gap - side - label };
    let dc = s.back.dc;
    fill(dc, RECT { left: x, top: y, right: x + side, bottom: y + side + label }, colorref(24, 24, 26));
    SetStretchBltMode(dc, COLORONCOLOR);
    // Chỉ phóng phần nguồn nằm trong ảnh; phần ngoài mép giữ màu nền.
    let (sx, sy) = (cx - LENS_PX / 2, cy - LENS_PX / 2);
    let (l, t) = (sx.max(0), sy.max(0));
    let (r, b) = ((sx + LENS_PX).min(s.size.0), (sy + LENS_PX).min(s.size.1));
    if r > l && b > t {
        let _ = StretchBlt(dc, x + (l - sx) * zoom, y + (t - sy) * zoom, (r - l) * zoom, (b - t) * zoom, Some(s.bright.dc), l, t, r - l, b - t, SRCCOPY);
    }
    let mid = LENS_PX / 2 * zoom;
    let target = RECT { left: x + mid, top: y + mid, right: x + mid + zoom, bottom: y + mid + zoom };
    outline(dc, target, colorref(0, 0, 0));
    outline(dc, RECT { left: target.left - 1, top: target.top - 1, right: target.right + 1, bottom: target.bottom + 1 }, colorref(255, 255, 255));
    outline(dc, RECT { left: x - 1, top: y - 1, right: x + side + 1, bottom: y + side + label + 1 }, colorref(120, 120, 128));

    let color = windows::Win32::Graphics::Gdi::GetPixel(s.bright.dc, cx, cy);
    let c = Rgb { r: color.0 as u8, g: (color.0 >> 8) as u8, b: (color.0 >> 16) as u8 };
    let chip = label - px(12.0);
    let top = y + side + px(6.0);
    let chip_rect = RECT { left: x + px(8.0), top, right: x + px(8.0) + chip, bottom: top + chip };
    fill(dc, chip_rect, color);
    outline(dc, chip_rect, colorref(120, 120, 128));
    let font = CreateFontW(-px(14.0), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Consolas"));
    let old = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, colorref(255, 255, 255));
    let text: Vec<u16> = c.hex().encode_utf16().collect();
    let _ = TextOutW(dc, chip_rect.right + px(8.0), top + (chip - px(14.0)) / 2, &text);
    SelectObject(dc, old);
    let _ = DeleteObject(font.into());
}

/// Hộp chữ số đo cạnh con trỏ; lật sang phía còn chỗ trên màn hình đang đứng.
unsafe fn draw_size_label(s: &State, text: &str) {
    let (mon, scale) = monitor_at(s);
    let px = |dip: f32| (dip * scale).round() as i32;
    let dc = s.back.dc;
    let font = CreateFontW(-px(14.0), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Consolas"));
    let old = SelectObject(dc, font.into());
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &wide, &mut size);
    let (w, h) = (size.cx + px(16.0), size.cy + px(10.0));
    let (cx, cy) = s.cursor;
    let gap = px(14.0);
    let x = if cx + gap + w <= mon.right { cx + gap } else { cx - gap - w };
    let y = if cy + gap + h <= mon.bottom { cy + gap } else { cy - gap - h };
    let area = RECT { left: x, top: y, right: x + w, bottom: y + h };
    fill(dc, area, colorref(24, 24, 26));
    outline(dc, area, colorref(120, 120, 128));
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, colorref(255, 255, 255));
    let _ = TextOutW(dc, x + px(8.0), y + px(5.0), &wide);
    SelectObject(dc, old);
    let _ = DeleteObject(font.into());
}

/// Đang kéo: khung chữ nhật. Chưa kéo: hai đường qua con trỏ tới mép tương phản, có vạch chặn đầu.
unsafe fn draw_ruler(s: &State) {
    let dc = s.back.dc;
    let line = colorref(255, 64, 64);
    let (cx, cy) = s.cursor;
    if let Some((w, h)) = s.anchor.and_then(|a| ruler::drag_size(a, s.cursor)) {
        let a = s.anchor.unwrap_or(s.cursor);
        outline(dc, RECT { left: a.0.min(cx), top: a.1.min(cy), right: a.0.max(cx) + 1, bottom: a.1.max(cy) + 1 }, line);
        draw_size_label(s, &ruler::label(w, h));
        return;
    }
    let Some(span) = s.span() else { return };
    let cap = 5;
    fill(dc, RECT { left: span.left, top: cy, right: span.right + 1, bottom: cy + 1 }, line);
    fill(dc, RECT { left: cx, top: span.top, right: cx + 1, bottom: span.bottom + 1 }, line);
    for x in [span.left, span.right] {
        fill(dc, RECT { left: x, top: cy - cap, right: x + 1, bottom: cy + cap + 1 }, line);
    }
    for y in [span.top, span.bottom] {
        fill(dc, RECT { left: cx - cap, top: y, right: cx + cap + 1, bottom: y + 1 }, line);
    }
    draw_size_label(s, &format!("{}   ±{}", ruler::label(span.width(), span.height()), s.tolerance));
}

unsafe fn render(s: &State, target: HDC) {
    let (w, h) = s.size;
    let base = s.dim.as_ref().unwrap_or(&s.bright);
    let _ = BitBlt(s.back.dc, 0, 0, w, h, Some(base.dc), 0, 0, SRCCOPY);
    match s.mode {
        Mode::Region => {
            if let Some(a) = s.anchor {
                let (l, t) = (a.0.min(s.cursor.0), a.1.min(s.cursor.1));
                let (r, b) = (a.0.max(s.cursor.0), a.1.max(s.cursor.1));
                let _ = BitBlt(s.back.dc, l, t, r - l, b - t, Some(s.bright.dc), l, t, SRCCOPY);
                outline(s.back.dc, RECT { left: l - 1, top: t - 1, right: r + 1, bottom: b + 1 }, colorref(255, 255, 255));
            }
        }
        Mode::Color => draw_lens(s),
        Mode::Ruler => draw_ruler(s),
    }
    let _ = BitBlt(target, 0, 0, w, h, Some(s.back.dc), 0, 0, SRCCOPY);
}

unsafe fn handle(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let redraw = || {
        let _ = InvalidateRect(Some(hwnd), None, false);
    };
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            with_state(|s| render(s, dc));
            let _ = EndPaint(hwnd, &ps);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => {
            with_state(|s| s.cursor = point(lparam));
            redraw();
        }
        WM_LBUTTONDOWN => {
            let dragging = with_state(|s| {
                s.cursor = point(lparam);
                s.anchor = Some(s.cursor);
                s.mode != Mode::Color
            });
            if dragging == Some(true) {
                SetCapture(hwnd);
            }
            redraw();
        }
        // Chỉ tính khi nút đã được nhấn trên lớp phủ (cú thả của lần bấm ô trên island không tính).
        WM_LBUTTONUP => {
            let done = with_state(|s| {
                let a = s.anchor.take()?;
                let b = point(lparam);
                Some(match s.mode {
                    Mode::Region => match selection((a.0 + s.origin.0, a.1 + s.origin.1), (b.0 + s.origin.0, b.1 + s.origin.1)) {
                        Some(r) => Outcome::Region(r),
                        None => Outcome::Cancelled,
                    },
                    // Kéo: khung đã vẽ. Bấm: số đo tự dò tại điểm bấm.
                    Mode::Ruler => {
                        s.cursor = b;
                        match ruler::drag_size(a, b).or_else(|| s.span().map(|p| (p.width(), p.height()))) {
                            Some((w, h)) => Outcome::Size(w, h),
                            None => Outcome::Cancelled,
                        }
                    }
                    Mode::Color => {
                        let c = unsafe { windows::Win32::Graphics::Gdi::GetPixel(s.bright.dc, b.0, b.1) };
                        match c.0 {
                            u32::MAX => Outcome::Cancelled,
                            v => Outcome::Color(Rgb { r: v as u8, g: (v >> 8) as u8, b: (v >> 16) as u8 }),
                        }
                    }
                })
            })
            .flatten();
            if let Some(o) = done {
                finish(o);
                let _ = ReleaseCapture();
            }
        }
        // Huỷ ở cú thả, để cửa sổ bên dưới không nhận nửa cú bấm phải.
        WM_RBUTTONUP | WM_CLOSE => finish(Outcome::Cancelled),
        WM_CAPTURECHANGED => {
            if with_state(|s| s.anchor.is_some() && s.outcome.is_none()) == Some(true) {
                finish(Outcome::Cancelled);
            }
        }
        WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => finish(Outcome::Cancelled),
        WM_MOUSEWHEEL => {
            let up = (wparam.0 >> 16) as u16 as i16 > 0;
            with_state(|s| s.tolerance = ruler::wheel_tolerance(s.tolerance, up));
            redraw();
        }
        WM_KEYDOWN => {
            let key = wparam.0 as u16;
            if key == VK_ESCAPE.0 {
                finish(Outcome::Cancelled);
            } else if with_state(|s| s.mode != Mode::Region) == Some(true) {
                let (dx, dy) = match key {
                    k if k == VK_LEFT.0 => (-1, 0),
                    k if k == VK_RIGHT.0 => (1, 0),
                    k if k == VK_UP.0 => (0, -1),
                    k if k == VK_DOWN.0 => (0, 1),
                    _ => (0, 0),
                };
                let mut p = POINT::default();
                if (dx, dy) != (0, 0) && GetCursorPos(&mut p).is_ok() {
                    let _ = SetCursorPos(p.x + dx, p.y + dy);
                }
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match guard_callback(|| unsafe { handle(hwnd, msg, wparam, lparam) }) {
        Some(r) => r,
        None => {
            finish(Outcome::Cancelled);
            LRESULT(0)
        }
    }
}

unsafe fn build_state(mode: Mode, frame: &Frame) -> Option<State> {
    let (w, h) = (frame.w as i32, frame.h as i32);
    let screen = GetDC(None);
    let bright = Surface::from_pixels(screen, w, h, frame.bgra.iter().copied());
    let dim = (mode == Mode::Region).then(|| Surface::from_pixels(screen, w, h, frame.bgra.iter().map(|v| v / 2))).flatten();
    let back = Surface::new(CreateCompatibleDC(Some(screen)), CreateCompatibleBitmap(screen, w, h));
    ReleaseDC(None, screen);
    if mode == Mode::Region && dim.is_none() {
        return None;
    }
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    Some(State {
        mode,
        origin: frame.origin,
        size: (w, h),
        bright: bright?,
        dim,
        back,
        cursor: (p.x - frame.origin.0, p.y - frame.origin.1),
        anchor: None,
        outcome: None,
        pixels: if mode == Mode::Ruler { frame.bgra.clone() } else { Vec::new() },
        tolerance: ruler::TOLERANCE_DEFAULT,
    })
}

unsafe fn run_window(mode: Mode, frame: &Frame) -> Outcome {
    let Some(state) = build_state(mode, frame) else {
        log::line("overlay_bitmap_failed");
        return Outcome::Cancelled;
    };
    let instance = GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default();
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: CLASS,
        hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
        ..Default::default()
    };
    // Lần sau lớp đã đăng ký: lỗi bỏ qua.
    RegisterClassW(&class);
    STATE.with(|s| *s.borrow_mut() = Some(state));
    let created = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        CLASS,
        w!(""),
        WS_POPUP,
        frame.origin.0,
        frame.origin.1,
        frame.w as i32,
        frame.h as i32,
        None,
        None,
        Some(instance),
        None,
    );
    let outcome = match created {
        Ok(hwnd) => {
            let previous = GetForegroundWindow();
            let _ = ShowWindow(hwnd, SW_SHOW);
            // Không giành được foreground thì Esc không tới, chuột phải vẫn huỷ được.
            let _ = SetForegroundWindow(hwnd);
            if GetForegroundWindow() != hwnd {
                // Mở bằng phím công cụ (hook): người dùng nhả phím trước lúc này thì quyền foreground đã mất, xin lại.
                crate::keyhook::tap_mask_key();
                let _ = SetForegroundWindow(hwnd);
                windypill_core::log::line(&format!("overlay_foreground_retry ok={}", GetForegroundWindow() == hwnd));
            }
            let _ = SetFocus(Some(hwnd));
            let mut msg = MSG::default();
            let outcome = loop {
                if let Some(o) = with_state(|s| s.outcome).flatten() {
                    break o;
                }
                let got = GetMessageW(&mut msg, None, 0, 0).0;
                if got <= 0 {
                    // WM_QUIT: trả lại cho vòng lặp chính.
                    if got == 0 {
                        PostQuitMessage(msg.wParam.0 as i32);
                    }
                    break Outcome::Cancelled;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            };
            // Trả focus cho app đang làm việc để dán được ngay; app khác đã giành foreground thì thôi.
            if GetForegroundWindow() == hwnd && !previous.is_invalid() && IsWindow(Some(previous)).as_bool() {
                let _ = SetForegroundWindow(previous);
            }
            let _ = DestroyWindow(hwnd);
            outcome
        }
        Err(e) => {
            log::line(&format!("overlay_create_failed {e}"));
            Outcome::Cancelled
        }
    };
    STATE.with(|s| *s.borrow_mut() = None);
    outcome
}

fn run(mode: Mode, frame: &Frame) -> Outcome {
    if OPEN.swap(true, Ordering::SeqCst) {
        return Outcome::Cancelled;
    }
    struct Release;
    impl Drop for Release {
        fn drop(&mut self) {
            OPEN.store(false, Ordering::SeqCst);
        }
    }
    let _release = Release;
    unsafe { run_window(mode, frame) }
}

/// Đang có lớp phủ.
pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

/// Khoanh một vùng (toạ độ màn hình); `None` khi huỷ hoặc đang có lớp phủ khác.
pub fn select_region(frame: &Frame) -> Option<PxRect> {
    match run(Mode::Region, frame) {
        Outcome::Region(r) => Some(r),
        _ => None,
    }
}

/// Bấm một điểm để lấy màu; `None` khi huỷ hoặc đang có lớp phủ khác.
pub fn pick_color(frame: &Frame) -> Option<Rgb> {
    match run(Mode::Color, frame) {
        Outcome::Color(c) => Some(c),
        _ => None,
    }
}

/// Đo kích thước (rộng, cao) bằng pixel: bấm = số tự dò, kéo = khung tay; `None` khi huỷ.
pub fn measure(frame: &Frame) -> Option<(u32, u32)> {
    match run(Mode::Ruler, frame) {
        Outcome::Size(w, h) => Some((w, h)),
        _ => None,
    }
}

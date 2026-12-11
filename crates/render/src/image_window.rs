//! Cửa sổ Chỉnh ảnh (Direct2D trên HWND), chạy trong tiến trình con. Toàn bộ trạng thái và luật nằm ở
//! `windypill_core::image_edit`; file này chỉ vẽ và chuyển chuột / phím vào đó.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use windows::core::{w, Error, Interface, Result, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1DeviceContext, ID2D1DeviceContext5, ID2D1Factory1, ID2D1HwndRenderTarget,
    ID2D1SolidColorBrush, ID2D1SvgDocument, D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_PROPERTIES,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_ELLIPSE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GetMonitorInfoW, GetTextExtentPoint32W,
    InvalidateRect, MonitorFromPoint, ScreenToClient, SelectObject, SetBkMode, SetTextColor, TextOutW, ValidateRect,
    ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, FW_SEMIBOLD, MONITORINFO, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{
    KillTimer, SetTimer, WM_TIMER,
    CreateIconIndirect, CreateWindowExW, DefWindowProcW, SendMessageW, HICON, ICONINFO, ICON_BIG, ICON_SMALL, WM_SETICON, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW,
    LoadCursorW, MessageBoxW, PostQuitMessage, RegisterClassW, SetCursor, SetForegroundWindow, SetWindowPos,
    ShowWindow, TranslateMessage, HTCLIENT, IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_IBEAM, IDC_SIZEALL, IDYES, MB_DEFBUTTON2,
    MB_ICONQUESTION, MB_YESNO, MINMAXINFO, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, WM_CAPTURECHANGED, WM_CHAR, WM_CLOSE,
    WM_DESTROY, WM_DPICHANGED, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_SETCURSOR, WM_SIZE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows_numerics::{Matrix3x2, Vector2};
use windypill_core::annotate::{Coverage, Tool};
use windypill_core::image_edit::{
    buttons, tween, window_icon, Button, Cmd, Editor, Effect, Handles, Key, Mode, Picture, MIN_WIDTH, OPTIONS_H, TOOLBAR_H,
};

/// Việc cần hệ thống làm thay cửa sổ.
pub struct Hooks {
    /// Đưa ảnh vào clipboard.
    pub copy: Box<dyn FnMut(HWND, &Picture) -> bool>,
    /// Ghi file mới; trả tên đầy đủ hoặc lý do hỏng.
    pub save: Box<dyn FnMut(&Picture) -> std::result::Result<String, String>>,
    /// Hỏi một file ảnh để chèn; `None` khi người dùng huỷ.
    pub pick: Box<dyn FnMut() -> Option<std::result::Result<Picture, String>>>,
    /// Ảnh đang copy, để dán vào.
    pub paste: Box<dyn FnMut() -> Option<Picture>>,
}

/// Cỡ mặc định (DIP).
const SIZE: (f32, f32) = (1040.0, 720.0);
const MIN_HEIGHT: f32 = 420.0;
const MARGIN: f32 = 16.0;

#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Button(Cmd),
    /// Kéo trong ảnh: khung cắt, vẽ hoặc kéo ghi chú.
    Canvas,
    Pan,
}

struct Target {
    rt: ID2D1HwndRenderTarget,
    dc: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    /// Bitmap của ảnh và phiên bản nó được nạp.
    image: Option<(u64, ID2D1Bitmap)>,
    icons: HashMap<(usize, bool), ID2D1SvgDocument>,
}

struct State {
    editor: Editor,
    factory: ID2D1Factory1,
    dwrite: IDWriteFactory,
    font: IDWriteTextFormat,
    scale: f32,
    target: Option<Target>,
    grip: Option<Grip>,
    last: (f32, f32),
    space: bool,
    /// Nút đang được rê chuột (để hiện tên nút chỉ có icon).
    hover: Option<Cmd>,
    /// Cách xếp nút đích của lần vẽ trước, và vị trí đã vẽ thật (khác nhau khi đang trượt).
    settled: Vec<Button>,
    shown: Vec<Button>,
    /// Đang trượt từ cách xếp cũ, tính từ lúc nào.
    slide: Option<(Vec<Button>, Instant)>,
    /// Thông báo sau copy / lưu.
    note: String,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static HOOKS: RefCell<Option<Hooks>> = const { RefCell::new(None) };
}

/// `None` khi đang có lời gọi khác giữ trạng thái (message lồng nhau): bỏ qua.
fn with<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn color(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: f32::from(r) / 255.0, g: f32::from(g) / 255.0, b: f32::from(b) / 255.0, a }
}

fn font(dwrite: &IDWriteFactory, scale: f32) -> Result<IDWriteTextFormat> {
    unsafe {
        let f = dwrite.CreateTextFormat(
            w!("Segoe UI"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            12.0 * scale,
            w!("vi-vn"),
        )?;
        f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        Ok(f)
    }
}

fn client(hwnd: HWND) -> (f32, f32) {
    let mut r = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut r) };
    (r.right.max(1) as f32, r.bottom.max(1) as f32)
}

impl State {
    /// Góc trên trái và cỡ của khung vẽ ảnh (px).
    fn canvas(&self, hwnd: HWND) -> ((f32, f32), (f32, f32)) {
        let (w, h) = client(hwnd);
        let top = (TOOLBAR_H + OPTIONS_H + MARGIN) * self.scale;
        let side = MARGIN * self.scale;
        ((side, top), ((w - 2.0 * side).max(1.0), (h - top - side).max(1.0)))
    }

    fn dims(&self) -> (u32, u32) {
        (self.editor.picture().w, self.editor.picture().h)
    }

    fn buttons(&self, hwnd: HWND) -> Vec<Button> {
        buttons(&self.editor, (client(hwnd).0 / self.scale).max(MIN_WIDTH))
    }

    fn button_at(&self, hwnd: HWND, p: (f32, f32)) -> Option<Cmd> {
        let (x, y) = (p.0 / self.scale, p.1 / self.scale);
        self.buttons(hwnd).into_iter().find(|b| b.enabled && x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h).map(|b| b.cmd)
    }

    /// Nút để vẽ lúc này, cùng mép trái / phải của khung cụm đang mở. Đổi công cụ thì trượt trong `SLIDE` giây.
    fn animate(&mut self, hwnd: HWND, to: Vec<Button>) -> (Vec<Button>, Option<(f32, f32)>) {
        let key = |l: &[Button]| (l.iter().find(|b| b.group).map(|b| b.cmd), l.iter().filter(|b| b.group).count());
        if !self.settled.is_empty() && key(&self.settled) != key(&to) {
            self.slide = Some((std::mem::take(&mut self.shown), Instant::now()));
            unsafe { SetTimer(Some(hwnd), SLIDE_TIMER, 15, None) };
        }
        let t = self.slide.as_ref().map_or(1.0, |(_, at)| at.elapsed().as_secs_f32() / SLIDE);
        let out = tween(self.slide.as_ref().map_or(&to, |(from, _)| from), &to, t);
        if t >= 1.0 && self.slide.take().is_some() {
            let _ = unsafe { KillTimer(Some(hwnd), SLIDE_TIMER) };
        }
        self.settled = to;
        self.shown = out.0.clone();
        out
    }

    /// Điểm cửa sổ → điểm ảnh.
    fn to_image(&self, hwnd: HWND, p: (f32, f32)) -> (f32, f32) {
        let (at, size) = self.canvas(hwnd);
        self.editor.view.to_image((p.0 - at.0, p.1 - at.1), size, self.dims())
    }

    fn down(&mut self, hwnd: HWND, p: (f32, f32), middle: bool) {
        self.last = p;
        let in_canvas = p.1 >= (TOOLBAR_H + OPTIONS_H) * self.scale;
        self.grip = if in_canvas && (middle || self.space) {
            Some(Grip::Pan)
        } else if middle {
            None
        } else if !in_canvas {
            self.button_at(hwnd, p).map(Grip::Button)
        } else if self.editor.mode() != Mode::Resize {
            let (_, size) = self.canvas(hwnd);
            let reach = 10.0 * self.scale / self.editor.view.scale(size, self.dims());
            let q = self.to_image(hwnd, p);
            self.editor.set_shift(shift_held());
            self.editor.drag_start(q, reach);
            Some(Grip::Canvas)
        } else {
            None
        };
    }

    fn moved(&mut self, hwnd: HWND, p: (f32, f32)) -> bool {
        let delta = (p.0 - self.last.0, p.1 - self.last.1);
        self.last = p;
        match self.grip {
            Some(Grip::Pan) => self.editor.view.pan_by(delta.0, delta.1),
            Some(Grip::Canvas) => {
                let q = self.to_image(hwnd, p);
                self.editor.set_shift(shift_held());
                self.editor.drag_to(q);
            }
            _ => {
                let over = (p.1 < (TOOLBAR_H + OPTIONS_H) * self.scale).then(|| self.button_at(hwnd, p)).flatten();
                let changed = over != self.hover;
                self.hover = over;
                // Vòng cục tẩy đi theo chuột.
                return changed || self.editor.eraser_radius().is_some();
            }
        }
        true
    }

    fn up(&mut self, hwnd: HWND, p: (f32, f32)) -> Option<Effect> {
        match self.grip.take() {
            Some(Grip::Button(cmd)) if self.button_at(hwnd, p) == Some(cmd) => {
                self.note.clear();
                self.editor.command(cmd)
            }
            Some(Grip::Canvas) => {
                self.editor.drag_end();
                None
            }
            _ => None,
        }
    }

    fn key(&mut self, hwnd: HWND, vk: u16) -> Option<Effect> {
        let ctrl = unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } < 0;
        if vk == VK_SPACE.0 {
            self.space = true;
            return None;
        }
        if vk == VK_SHIFT.0 {
            self.shift_changed(hwnd, true);
            return None;
        }
        self.note.clear();
        if ctrl {
            return match u8::try_from(vk).ok()? {
                b'C' => self.editor.command(Cmd::Copy),
                b'S' => self.editor.command(Cmd::Save),
                b'V' => Some(Effect::PasteImage),
                b'Z' => self.editor.command(Cmd::Undo),
                b'Y' => self.editor.command(Cmd::Redo),
                b'0' => {
                    self.editor.view.reset();
                    None
                }
                _ => None,
            };
        }
        if self.editor.typing() {
            // Đang gõ chữ: phím chữ là chữ (WM_CHAR), không phải phím tắt.
            let key = match vk {
                v if v == VK_RETURN.0 => Key::Enter,
                v if v == VK_ESCAPE.0 => Key::Escape,
                v if v == VK_BACK.0 => Key::Backspace,
                v if v == VK_UP.0 => Key::Up,
                v if v == VK_DOWN.0 => Key::Down,
                _ => return None,
            };
            return self.editor.key(key);
        }
        let key = match vk {
            v if v == VK_RETURN.0 => Key::Enter,
            v if v == VK_DELETE.0 => Key::Delete,
            v if v == VK_UP.0 => Key::Up,
            v if v == VK_DOWN.0 => Key::Down,
            0x56 => return self.editor.command(Cmd::Select),
            0x58 => return self.editor.command(Cmd::Tool(Tool::Eraser)),
            v if v == VK_ESCAPE.0 => Key::Escape,
            v if v == VK_TAB.0 => Key::Tab,
            v if v == VK_BACK.0 => Key::Backspace,
            v @ 0x30..=0x39 => Key::Digit((v - 0x30) as u8),
            v @ 0x60..=0x69 => Key::Digit((v - 0x60) as u8),
            0x43 => return self.editor.command(Cmd::Crop),
            0x52 => return self.editor.command(Cmd::Resize),
            0x50 => return self.editor.command(Cmd::Tool(Tool::Pen)),
            0x41 => return self.editor.command(Cmd::Tool(Tool::Arrow)),
            0x42 => return self.editor.command(Cmd::Tool(Tool::Rect)),
            0x45 => return self.editor.command(Cmd::Tool(Tool::Ellipse)),
            0x48 => return self.editor.command(Cmd::Tool(Tool::Highlight)),
            0x54 => return self.editor.command(Cmd::Tool(Tool::Text)),
            0x4E => return self.editor.command(Cmd::Tool(Tool::Number)),
            0x4D => return self.editor.command(Cmd::Tool(Tool::Blur)),
            _ => return None,
        };
        self.editor.key(key)
    }

    /// Bấm / nhả Shift giữa lúc kéo thì hình đổi ngay, không đợi chuột nhúc nhích.
    fn shift_changed(&mut self, hwnd: HWND, down: bool) {
        self.editor.set_shift(down);
        if self.grip == Some(Grip::Canvas) {
            let q = self.to_image(hwnd, self.last);
            self.editor.drag_to(q);
        }
    }

    fn target(&mut self, hwnd: HWND) -> Result<&mut Target> {
        if self.target.is_none() {
            let (w, h) = client(hwnd);
            unsafe {
                // DPI 96: mọi toạ độ là px, giao diện tự nhân `scale`.
                let props = D2D1_RENDER_TARGET_PROPERTIES { dpiX: 96.0, dpiY: 96.0, ..Default::default() };
                let rt = self.factory.CreateHwndRenderTarget(
                    &props,
                    &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                        hwnd,
                        pixelSize: D2D_SIZE_U { width: w as u32, height: h as u32 },
                        ..Default::default()
                    },
                )?;
                let dc: ID2D1DeviceContext = rt.cast()?;
                let brush = rt.CreateSolidColorBrush(&color(255, 255, 255, 1.0), None)?;
                self.target = Some(Target { rt, dc, brush, image: None, icons: HashMap::new() });
            }
        }
        self.target.as_mut().ok_or_else(Error::empty)
    }

    fn paint(&mut self, hwnd: HWND) -> Result<()> {
        self.editor.prepare();
        let (at, size) = self.canvas(hwnd);
        let dims = self.dims();
        let s = self.scale;
        let view = self.editor.view;
        let to = self.buttons(hwnd);
        let (list, span) = self.animate(hwnd, to);
        let sel = self.editor.selection();
        let outline = self.editor.outline();
        let caret = self.editor.caret();
        let hover = self.hover;
        let reach = 10.0 * s / view.scale(size, dims);
        let handles = self.editor.handles(reach);
        let blur = self.editor.blur_frame();
        let eraser = self.editor.eraser_radius().map(|r| (self.last, r));
        let revision = self.editor.revision();
        let (width, height) = client(hwnd);
        let font = self.font.clone();
        let note = self.note.clone();
        self.target(hwnd)?;
        let (Some(t), editor) = (self.target.as_mut(), &self.editor) else { return Ok(()) };

        if t.image.as_ref().map(|i| i.0) != Some(revision) {
            t.image = None;
            t.image = Some((revision, bitmap(&t.rt, editor.picture())?));
        }
        // Icon của nút (nét trắng, mờ khi không bấm được), phân tích một lần.
        if let Ok(dc5) = t.dc.cast::<ID2D1DeviceContext5>() {
            for b in &list {
                let Some(body) = b.icon else { continue };
                let id = (body.as_ptr() as usize, b.enabled);
                if let std::collections::hash_map::Entry::Vacant(slot) = t.icons.entry(id) {
                    if let Some(doc) = svg(&dc5, body, b.enabled) {
                        slot.insert(doc);
                    }
                }
            }
        }

        let rect = |l: f32, top: f32, r: f32, bottom: f32| D2D_RECT_F { left: l, top, right: r, bottom };
        unsafe {
            let (rt, brush) = (&t.rt, &t.brush);
            let fill = |r: D2D_RECT_F, c: D2D1_COLOR_F| {
                brush.SetColor(&c);
                rt.FillRectangle(&r, brush);
            };
            let round = |r: D2D_RECT_F, radius: f32, c: D2D1_COLOR_F| {
                brush.SetColor(&c);
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, brush);
            };
            let text = |value: &str, r: D2D_RECT_F, c: D2D1_COLOR_F| {
                brush.SetColor(&c);
                let wide: Vec<u16> = value.encode_utf16().collect();
                rt.DrawText(&wide, &font, &r, brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            };

            rt.BeginDraw();
            rt.SetTransform(&Matrix3x2::identity());
            rt.Clear(Some(&color(28, 28, 30, 1.0)));

            if let Some((_, image)) = &t.image {
                let k = view.scale(size, dims);
                let o = view.origin(size, dims);
                let (l, top) = ((at.0 + o.0).round(), (at.1 + o.1).round());
                let dest = rect(l, top, l + dims.0 as f32 * k, top + dims.1 as f32 * k);
                rt.PushAxisAlignedClip(&rect(0.0, (TOOLBAR_H + OPTIONS_H) * s, width, height), D2D1_ANTIALIAS_MODE_ALIASED);
                // Phóng lớn thì giữ điểm ảnh sắc cạnh.
                let mode = if k >= 3.0 { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
                t.dc.DrawBitmap(image, Some(&dest), 1.0, mode, None, None);

                if let Some((sl, st, sr, sb)) = sel {
                    let (a, b) = (l + sl * k, top + st * k);
                    let (c, d) = (l + sr * k, top + sb * k);
                    let shade = color(0, 0, 0, 0.55);
                    fill(rect(dest.left, dest.top, dest.right, b), shade);
                    fill(rect(dest.left, d, dest.right, dest.bottom), shade);
                    fill(rect(dest.left, b, a, d), shade);
                    fill(rect(c, b, dest.right, d), shade);
                    brush.SetColor(&color(255, 255, 255, 1.0));
                    rt.DrawRectangle(&rect(a, b, c, d), brush, s, None);
                    // 8 điểm nắm.
                    let h = 4.0 * s;
                    for (i, x) in [a, (a + c) / 2.0, c].into_iter().enumerate() {
                        for (j, y) in [b, (b + d) / 2.0, d].into_iter().enumerate() {
                            if (i, j) != (1, 1) {
                                fill(rect(x - h, y - h, x + h, y + h), color(255, 255, 255, 1.0));
                            }
                        }
                    }
                }
                // Điểm ảnh → điểm cửa sổ.
                let on = |p: (f32, f32)| Vector2 { X: l + p.0 * k, Y: top + p.1 * k };
                let accent = color(10, 132, 255, 1.0);
                let white = color(255, 255, 255, 1.0);
                // Ghi chú đang chọn / đang gõ: viền nhấn (xoay theo ghi chú).
                if let Some(q) = outline {
                    brush.SetColor(&accent);
                    for i in 0..4 {
                        rt.DrawLine(on(q[i]), on(q[(i + 1) % 4]), brush, 1.5 * s, None);
                    }
                }
                if let Some(Handles { corners, rotate, ends }) = handles {
                    let dot = |at: Vector2, radius: f32| {
                        let e = D2D1_ELLIPSE { point: at, radiusX: radius, radiusY: radius };
                        brush.SetColor(&white);
                        rt.FillEllipse(&e, brush);
                        brush.SetColor(&accent);
                        rt.DrawEllipse(&e, brush, 1.5 * s, None);
                    };
                    if let Some((knob, stem)) = rotate {
                        brush.SetColor(&accent);
                        rt.DrawLine(on(stem), on(knob), brush, 1.5 * s, None);
                        dot(on(knob), 6.0 * s);
                    }
                    for c in corners.into_iter().flatten() {
                        let p = on(c);
                        let h = 4.5 * s;
                        fill(rect(p.X - h, p.Y - h, p.X + h, p.Y + h), accent);
                        fill(rect(p.X - h + 1.5 * s, p.Y - h + 1.5 * s, p.X + h - 1.5 * s, p.Y + h - 1.5 * s), white);
                    }
                    for e in ends.into_iter().flatten() {
                        dot(on(e), 5.5 * s);
                    }
                }
                // Vùng che đang kéo: viền đứt đen trắng, thấy được trên mọi nền.
                if let Some((bl, bt, br, bb)) = blur {
                    let (a, b, c, d) = (l + bl * k, top + bt * k, l + br * k, top + bb * k);
                    brush.SetColor(&color(0, 0, 0, 0.8));
                    rt.DrawRectangle(&rect(a, b, c, d), brush, 1.5 * s, None);
                    let dash = 6.0 * s;
                    let mut x = a;
                    while x < c {
                        let end = (x + dash).min(c);
                        fill(rect(x, b - s, end, b + s), white);
                        fill(rect(x, d - s, end, d + s), white);
                        x += 2.0 * dash;
                    }
                    let mut y = b;
                    while y < d {
                        let end = (y + dash).min(d);
                        fill(rect(a - s, y, a + s, end), white);
                        fill(rect(c - s, y, c + s, end), white);
                        y += 2.0 * dash;
                    }
                }
                if let Some(((mx, my), radius)) = eraser {
                    let ring = |r: f32, c: D2D1_COLOR_F| {
                        brush.SetColor(&c);
                        rt.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: mx, Y: my }, radiusX: r, radiusY: r }, brush, s, None);
                    };
                    ring(radius * k, color(0, 0, 0, 0.8));
                    ring(radius * k + s, white);
                }
                if let Some((cx, ct, ch)) = caret {
                    fill(rect(l + cx * k + 1.0, top + ct * k, l + cx * k + 1.0 + 2.0 * s, top + (ct + ch) * k), color(10, 132, 255, 1.0));
                }
                rt.PopAxisAlignedClip();

                let (pw, ph) = sel.map_or(dims, |(l, t, r, b)| ((r - l).round() as u32, (b - t).round() as u32));
                let status = format!("{pw}×{ph} · {}%", (k * 100.0).round());
                let line = if note.is_empty() { status } else { format!("{note}   ·   {status}") };
                text(&line, rect(0.0, height - MARGIN * s - 2.0 * s, width, height), color(255, 255, 255, 0.6));
            }

            fill(rect(0.0, 0.0, width, (TOOLBAR_H + OPTIONS_H) * s), color(40, 40, 43, 1.0));
            fill(rect(0.0, TOOLBAR_H * s, width, TOOLBAR_H * s + 1.0), color(255, 255, 255, 0.08));
            // Khung ôm công cụ đang bật cùng tuỳ chọn của nó.
            let span = span.filter(|_| list.iter().filter(|b| b.group).count() > 1);
            let band = |l: f32, r: f32| rect(l * s, (TOOLBAR_H + 3.0) * s, r * s, (TOOLBAR_H + OPTIONS_H - 3.0) * s);
            if let Some((l, r)) = span {
                let frame = D2D1_ROUNDED_RECT { rect: band(l, r), radiusX: 11.0 * s, radiusY: 11.0 * s };
                brush.SetColor(&color(10, 132, 255, 0.14));
                rt.FillRoundedRectangle(&frame, brush);
                brush.SetColor(&color(10, 132, 255, 0.60));
                rt.DrawRoundedRectangle(&frame, brush, s, None);
            }
            for (i, b) in list.iter().enumerate() {
                let r = rect(b.x * s, b.y * s, (b.x + b.w) * s, (b.y + b.h) * s);
                // Tuỳ chọn đang trượt ra chỉ hiện phần nằm trong khung.
                let clip = span.filter(|_| b.group && !b.accent);
                if let Some((l, right)) = clip {
                    rt.PushAxisAlignedClip(&band(l, right), D2D1_ANTIALIAS_MODE_ALIASED);
                }
                if b.divider {
                    let x = ((b.x - if b.group { 6.5 } else { 5.0 }) * s).round();
                    fill(rect(x, (b.y + 5.0) * s, x + s.max(1.0), (b.y + b.h - 5.0) * s), color(255, 255, 255, 0.22));
                }
                // Một nền chung cho các nấc liền nhau.
                if b.segment != 0 && (i == 0 || list[i - 1].segment != b.segment) {
                    let end = list[i..].iter().take_while(|n| n.segment == b.segment).last().map_or(r.right, |n| (n.x + n.w) * s);
                    round(rect(r.left, r.top, end, r.bottom), 8.0 * s, color(0, 0, 0, 0.35));
                }
                let big = b.icon.is_some() && b.h >= 40.0;
                // Công cụ chưa bật không có nền, để không lẫn với tuỳ chọn.
                let idle_tool = b.icon.is_some() && b.h < 40.0 && b.w < 40.0;
                let back = if b.swatch.is_some() {
                    None
                } else if b.accent {
                    Some(color(10, 132, 255, 1.0))
                } else if b.segment != 0 {
                    b.active.then(|| color(255, 255, 255, 0.24))
                } else if b.active {
                    Some(color(255, 255, 255, 0.20))
                } else if idle_tool {
                    (hover == Some(b.cmd)).then(|| color(255, 255, 255, 0.12))
                } else {
                    (!big).then(|| color(255, 255, 255, 0.08))
                };
                if let Some(c) = back {
                    if b.segment != 0 {
                        round(rect(r.left + 2.0 * s, r.top + 2.0 * s, r.right - 2.0 * s, r.bottom - 2.0 * s), 6.0 * s, c);
                    } else {
                        round(r, 8.0 * s, c);
                    }
                }
                let ink = color(255, 255, 255, if b.enabled { 0.95 } else { 0.35 });
                if let Some(rgb) = b.swatch {
                    let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
                    let disc = |radius: f32, c: D2D1_COLOR_F| {
                        brush.SetColor(&c);
                        rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: radius, radiusY: radius }, brush);
                    };
                    if b.active {
                        disc(11.0 * s, color(255, 255, 255, 0.9));
                    }
                    disc(8.0 * s, color(128, 128, 128, 0.7));
                    disc(7.0 * s, color((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 1.0));
                    if clip.is_some() {
                        rt.PopAxisAlignedClip();
                    }
                    continue;
                }
                match b.icon {
                    Some(body) if b.h < 40.0 && b.w < 40.0 => {
                        // Công cụ chưa bật: chỉ icon, ở giữa.
                        if let (Some(doc), Ok(dc5)) = (t.icons.get(&(body.as_ptr() as usize, b.enabled)), t.dc.cast::<ID2D1DeviceContext5>()) {
                            let side = 18.0 * s;
                            let k = side / 24.0;
                            rt.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: ((r.left + r.right - side) / 2.0).round(), M32: ((r.top + r.bottom - side) / 2.0).round() });
                            dc5.DrawSvgDocument(doc);
                            rt.SetTransform(&Matrix3x2::identity());
                        }
                    }
                    Some(body) if b.h < 40.0 => {
                        // Nút hàng tuỳ chọn: icon nhỏ bên trái, chữ bên phải.
                        if let (Some(doc), Ok(dc5)) = (t.icons.get(&(body.as_ptr() as usize, b.enabled)), t.dc.cast::<ID2D1DeviceContext5>()) {
                            let side = 16.0 * s;
                            let k = side / 24.0;
                            rt.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: (r.left + 8.0 * s).round(), M32: ((r.top + r.bottom - side) / 2.0).round() });
                            dc5.DrawSvgDocument(doc);
                            rt.SetTransform(&Matrix3x2::identity());
                        }
                        text(&b.label, rect(r.left + 26.0 * s, r.top, r.right - 2.0 * s, r.bottom), ink);
                    }
                    Some(body) => {
                        if let (Some(doc), Ok(dc5)) = (t.icons.get(&(body.as_ptr() as usize, b.enabled)), t.dc.cast::<ID2D1DeviceContext5>()) {
                            let side = 20.0 * s;
                            let k = side / 24.0;
                            let x = (r.left + r.right - side) / 2.0;
                            rt.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x.round(), M32: (r.top + 6.0 * s).round() });
                            dc5.DrawSvgDocument(doc);
                            rt.SetTransform(&Matrix3x2::identity());
                        }
                        text(&b.label, rect(r.left, r.bottom - 20.0 * s, r.right, r.bottom - 2.0 * s), ink);
                    }
                    None => text(&b.label, r, ink),
                }
                if clip.is_some() {
                    rt.PopAxisAlignedClip();
                }
            }
            let named = hover.and_then(|c| list.iter().find(|b| b.cmd == c)).filter(|b| b.icon.is_some() && b.h < 40.0 && b.w < 40.0);
            if let Some(b) = named {
                let tip = match shortcut(b.cmd) {
                    Some(key) => format!("{} ({key})", b.label),
                    None => b.label.clone(),
                };
                let w = (tip.chars().count() as f32 * 7.0 + 16.0) * s;
                let left = ((b.x + b.w / 2.0) * s - w / 2.0).min(width - w - 4.0 * s).max(4.0 * s);
                let top = (b.y + b.h + 6.0) * s;
                let r = rect(left, top, left + w, top + 24.0 * s);
                round(r, 6.0 * s, color(0, 0, 0, 0.92));
                text(&tip, r, color(255, 255, 255, 0.95));
            }
            let ended = rt.EndDraw(None, None);
            if ended.is_err() {
                self.target = None;
            }
            ended
        }
    }
}

/// Bitmap D2D của ảnh (alpha nhân sẵn).
fn bitmap(rt: &ID2D1HwndRenderTarget, p: &Picture) -> Result<ID2D1Bitmap> {
    let mut px = p.px.clone();
    for c in px.chunks_exact_mut(4) {
        let a = u32::from(c[3]);
        if a < 255 {
            for v in &mut c[..3] {
                *v = ((u32::from(*v) * a + 127) / 255) as u8;
            }
        }
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    unsafe { rt.CreateBitmap(D2D_SIZE_U { width: p.w, height: p.h }, Some(px.as_ptr() as *const _), p.w * 4, &props) }
}

fn svg(dc: &ID2D1DeviceContext5, body: &str, enabled: bool) -> Option<ID2D1SvgDocument> {
    let opacity = if enabled { "1" } else { "0.35" };
    let source = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-opacity="{opacity}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    );
    unsafe {
        let stream = SHCreateMemStream(Some(source.as_bytes()))?;
        dc.CreateSvgDocument(&stream, D2D_SIZE_F { width: 24.0, height: 24.0 }).ok()
    }
}

/// Vẽ 	ext cao px điểm ảnh bằng GDI ra mặt nạ độ phủ (chữ trắng trên nền đen, lấy kênh xanh lá).
fn gdi_text(text: &str, px: f32) -> Option<Coverage> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return Some(Coverage { w: 0, h: 0, a: Vec::new() });
    }
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let font = CreateFontW(
            -(px.round() as i32).max(6),
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            u32::from(DEFAULT_PITCH.0),
            w!("Segoe UI"),
        );
        let old = SelectObject(dc, font.into());
        let mut extent = windows::Win32::Foundation::SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &wide, &mut extent);
        const PAD: i32 = 2;
        let (w, h) = ((extent.cx + 2 * PAD).max(1), (extent.cy + 2 * PAD).max(1));
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let made = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let out = match made {
            Ok(bitmap) if !bits.is_null() => {
                let previous = SelectObject(dc, bitmap.into());
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, windows::Win32::Foundation::COLORREF(0x00FF_FFFF));
                let _ = TextOutW(dc, PAD, PAD, &wide);
                let pixels = std::slice::from_raw_parts(bits as *const u8, w as usize * h as usize * 4);
                let a = pixels.chunks_exact(4).map(|p| p[1]).collect();
                SelectObject(dc, previous);
                let _ = DeleteObject(bitmap.into());
                Some(Coverage { w: w as u32, h: h as u32, a })
            }
            _ => None,
        };
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        let _ = DeleteDC(dc);
        out
    }
}

/// `HICON` từ ảnh icon vẽ sẵn, cạnh `side` điểm.
fn make_icon(side: u32) -> Option<HICON> {
    let picture = window_icon(side);
    unsafe {
        let header = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: picture.w as i32,
            biHeight: -(picture.h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let colour = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            let _ = DeleteObject(colour.into());
            return None;
        }
        std::ptr::copy_nonoverlapping(picture.px.as_ptr(), bits as *mut u8, picture.px.len());
        let mask = CreateBitmap(picture.w as i32, picture.h as i32, 1, 1, None);
        let parts = ICONINFO { fIcon: BOOL(1), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: colour };
        let icon = CreateIconIndirect(&parts).ok();
        let _ = DeleteObject(colour.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}

/// Phím tắt của nút công cụ.
fn shortcut(cmd: Cmd) -> Option<char> {
    Some(match cmd {
        Cmd::Select => 'V',
        Cmd::Tool(Tool::Pen) => 'P',
        Cmd::Tool(Tool::Arrow) => 'A',
        Cmd::Tool(Tool::Rect) => 'B',
        Cmd::Tool(Tool::Ellipse) => 'E',
        Cmd::Tool(Tool::Highlight) => 'H',
        Cmd::Tool(Tool::Text) => 'T',
        Cmd::Tool(Tool::Number) => 'N',
        Cmd::Tool(Tool::Blur) => 'M',
        Cmd::Tool(Tool::Eraser) => 'X',
        _ => return None,
    })
}

/// Thời gian cụm tuỳ chọn mở ra (giây) và mã timer vẽ lại trong lúc đó.
const SLIDE: f32 = 0.18;
const SLIDE_TIMER: usize = 1;

fn shift_held() -> bool {
    unsafe { GetKeyState(i32::from(VK_SHIFT.0)) < 0 }
}

fn redraw(hwnd: HWND) {
    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
}

/// Làm `effect`. Không giữ trạng thái khi gọi hộp thoại (nó chạy vòng message riêng).
fn perform(hwnd: HWND, effect: Option<Effect>) {
    match effect {
        None => {}
        Some(Effect::Close) => close(hwnd),
        Some(Effect::Copy) | Some(Effect::Save) => {
            let save = effect == Some(Effect::Save);
            with(|st| {
                let picture = st.editor.picture();
                let done = HOOKS.with(|h| {
                    h.borrow_mut().as_mut().map(|h| {
                        if save {
                            (h.save)(picture).map(|path| format!("Đã lưu {path}"))
                        } else if (h.copy)(hwnd, picture) {
                            Ok("Đã copy ảnh".to_owned())
                        } else {
                            Err("Không copy được ảnh".to_owned())
                        }
                    })
                });
                match done {
                    Some(Ok(note)) => {
                        st.editor.exported();
                        st.note = note;
                    }
                    Some(Err(why)) => st.note = why,
                    None => {}
                }
            });
        }
        Some(Effect::PickImage) | Some(Effect::PasteImage) => {
            // Lấy hook ra khỏi ô chứa: hộp chọn file chạy vòng message riêng.
            let Some(mut hooks) = HOOKS.with(|h| h.borrow_mut().take()) else { return };
            let got = if effect == Some(Effect::PickImage) {
                let _ = unsafe { EnableWindow(hwnd, false) };
                let picked = (hooks.pick)();
                let _ = unsafe { EnableWindow(hwnd, true) };
                let _ = unsafe { SetForegroundWindow(hwnd) };
                picked
            } else {
                Some((hooks.paste)().ok_or_else(|| "Clipboard không có ảnh".to_owned()))
            };
            HOOKS.with(|h| *h.borrow_mut() = Some(hooks));
            with(|st| match got {
                Some(Ok(picture)) => {
                    st.note.clear();
                    st.editor.place_image(picture);
                }
                Some(Err(why)) => st.note = why,
                None => {}
            });
        }
    }
    redraw(hwnd);
}

fn close(hwnd: HWND) {
    let dirty = with(|st| st.editor.dirty()).unwrap_or(false);
    if dirty {
        let answer = unsafe {
            MessageBoxW(Some(hwnd), w!("Ảnh chưa copy hay lưu. Bỏ thay đổi?"), w!("Chỉnh ảnh"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2)
        };
        if answer != IDYES {
            return;
        }
    }
    let _ = unsafe { DestroyWindow(hwnd) };
}

fn point(lparam: LPARAM) -> (f32, f32) {
    (f32::from((lparam.0 & 0xFFFF) as u16 as i16), f32::from(((lparam.0 >> 16) & 0xFFFF) as u16 as i16))
}

unsafe fn handle(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            if let Some(Err(e)) = with(|st| st.paint(hwnd)) {
                windypill_core::log::line(&format!("image_window_paint_failed {e}"));
            }
            let _ = ValidateRect(Some(hwnd), None);
        }
        WM_SIZE => {
            let (w, h) = client(hwnd);
            with(|st| {
                if let Some(t) = &st.target {
                    if t.rt.Resize(&D2D_SIZE_U { width: w as u32, height: h as u32 }).is_err() {
                        st.target = None;
                    }
                }
            });
            redraw(hwnd);
        }
        WM_LBUTTONDOWN | WM_MBUTTONDOWN => {
            SetCapture(hwnd);
            with(|st| st.down(hwnd, point(lparam), msg == WM_MBUTTONDOWN));
            redraw(hwnd);
        }
        WM_MOUSEMOVE => {
            // Chuột rời cửa sổ thì tắt tên nút đang hiện.
            let mut track = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut track);
            if with(|st| st.moved(hwnd, point(lparam))) == Some(true) {
                redraw(hwnd);
            }
        }
        WM_LBUTTONUP | WM_MBUTTONUP => {
            let effect = with(|st| st.up(hwnd, point(lparam))).flatten();
            let _ = ReleaseCapture();
            perform(hwnd, effect);
        }
        WM_CAPTURECHANGED => {
            with(|st| {
                if st.grip.take() == Some(Grip::Canvas) {
                    st.editor.drag_end();
                }
            });
        }
        WM_MOUSEWHEEL => {
            // Toạ độ của lăn chuột là toạ độ màn hình.
            let screen = point(lparam);
            let mut p = POINT { x: screen.0 as i32, y: screen.1 as i32 };
            let _ = ScreenToClient(hwnd, &mut p);
            let notches = f32::from(((wparam.0 >> 16) & 0xFFFF) as u16 as i16) / 120.0;
            with(|st| {
                let (at, size) = st.canvas(hwnd);
                let dims = st.dims();
                st.editor.view.zoom_at((p.x as f32 - at.0, p.y as f32 - at.1), 1.2f32.powf(notches), size, dims);
            });
            redraw(hwnd);
        }
        WM_KEYDOWN => {
            let effect = with(|st| st.key(hwnd, wparam.0 as u16)).flatten();
            perform(hwnd, effect);
        }
        // WM_MOUSELEAVE
        0x02A3 => {
            with(|st| st.hover = None);
            redraw(hwnd);
        }
        WM_TIMER if wparam.0 == SLIDE_TIMER => redraw(hwnd),
        WM_CHAR => {
            if let Some(c) = char::from_u32(wparam.0 as u32) {
                with(|st| st.editor.type_char(c));
                redraw(hwnd);
            }
        }
        WM_KEYUP => {
            if wparam.0 as u16 == VK_SPACE.0 {
                with(|st| st.space = false);
            }
            if wparam.0 as u16 == VK_SHIFT.0 {
                with(|st| st.shift_changed(hwnd, false));
                redraw(hwnd);
            }
        }
        // Nhả Space ở cửa sổ khác thì không có WM_KEYUP.
        WM_KILLFOCUS => {
            with(|st| st.space = false);
        }
        WM_SETCURSOR if (lparam.0 & 0xFFFF) as u32 == HTCLIENT => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(hwnd, &mut p);
            let shape = with(|st| {
                let in_canvas = p.y as f32 >= (TOOLBAR_H + OPTIONS_H) * st.scale;
                match () {
                    _ if st.grip == Some(Grip::Pan) => IDC_SIZEALL,
                    _ if in_canvas && st.space => IDC_SIZEALL,
                    _ if in_canvas && st.editor.mode() == Mode::Note(Tool::Text) => IDC_IBEAM,
                    _ if in_canvas && matches!(st.editor.mode(), Mode::Crop | Mode::Note(_)) => IDC_CROSS,
                    _ if st.button_at(hwnd, (p.x as f32, p.y as f32)).is_some() => IDC_HAND,
                    _ => IDC_ARROW,
                }
            })
            .unwrap_or(IDC_ARROW);
            SetCursor(LoadCursorW(None, shape).ok());
            return LRESULT(1);
        }
        WM_GETMINMAXINFO => {
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
            let info = &mut *(lparam.0 as *mut MINMAXINFO);
            // Cộng phần viền cửa sổ.
            info.ptMinTrackSize = POINT { x: ((MIN_WIDTH + 20.0) * scale) as i32, y: (MIN_HEIGHT * scale) as i32 };
        }
        WM_DPICHANGED => {
            let r = *(lparam.0 as *const RECT);
            let scale = (wparam.0 & 0xFFFF) as f32 / 96.0;
            with(|st| {
                st.scale = scale;
                if let Ok(f) = font(&st.dwrite, scale) {
                    st.font = f;
                }
            });
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_CLOSE => close(hwnd),
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Panic không được xuyên qua ranh giới của hệ thống.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { handle(hwnd, msg, wparam, lparam) }))
        .unwrap_or_else(|_| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) })
}

/// Mở cửa sổ chỉnh `picture` và chạy vòng message tới khi đóng. Tiến trình gọi phải đã đặt DPI per-monitor.
pub fn run(title: &str, picture: Picture, hooks: Hooks) -> Result<()> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        const CLASS: PCWSTR = w!("WindyPillImage");
        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);

        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Err(Error::empty());
        }
        let (mut dpi, mut dpi_y) = (96u32, 96u32);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
        let scale = dpi as f32 / 96.0;
        let work = info.rcWork;
        let w = ((SIZE.0 * scale) as i32).min(work.right - work.left);
        let h = ((SIZE.1 * scale) as i32).min(work.bottom - work.top);

        let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let text = font(&dwrite, scale)?;
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                editor: {
                    let mut editor = Editor::new(picture);
                    editor.set_rasterizer(Box::new(gdi_text));
                    editor
                },
                factory,
                dwrite,
                font: text,
                scale,
                target: None,
                grip: None,
                last: (0.0, 0.0),
                space: false,
                hover: None,
                settled: Vec::new(),
                shown: Vec::new(),
                slide: None,
                note: String::new(),
            })
        });
        HOOKS.with(|c| *c.borrow_mut() = Some(hooks));

        let window = CreateWindowExW(
            Default::default(),
            CLASS,
            &HSTRING::from(title),
            WS_OVERLAPPEDWINDOW,
            work.left + (work.right - work.left - w) / 2,
            work.top + (work.bottom - work.top - h) / 2,
            w,
            h,
            None,
            None,
            Some(instance),
            None,
        )?;
        let dark = BOOL(1);
        let _ = DwmSetWindowAttribute(window, DWMWINDOWATTRIBUTE(20), &dark as *const _ as *const _, 4);
        // Icon sống cùng tiến trình con nên không cần huỷ.
        for (kind, side) in [(ICON_SMALL, 16.0), (ICON_BIG, 32.0)] {
            if let Some(icon) = make_icon((side * scale).round() as u32) {
                SendMessageW(window, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(icon.0 as isize)));
            }
        }
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        STATE.with(|s| *s.borrow_mut() = None);
        HOOKS.with(|c| *c.borrow_mut() = None);
        Ok(())
    }
}

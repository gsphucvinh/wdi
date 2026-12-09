//! Cửa sổ Chỉnh ảnh (Direct2D trên HWND), chạy trong tiến trình con. Toàn bộ trạng thái và luật nằm ở
//! `windypill_core::image_edit`; file này chỉ vẽ và chuyển chuột / phím vào đó.

use std::cell::RefCell;
use std::collections::HashMap;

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
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, InvalidateRect, MonitorFromPoint, ScreenToClient, ValidateRect, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VK_BACK, VK_CONTROL, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW,
    LoadCursorW, MessageBoxW, PostQuitMessage, RegisterClassW, SetCursor, SetForegroundWindow, SetWindowPos,
    ShowWindow, TranslateMessage, HTCLIENT, IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_SIZEALL, IDYES, MB_DEFBUTTON2,
    MB_ICONQUESTION, MB_YESNO, MINMAXINFO, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW, WM_CAPTURECHANGED, WM_CLOSE,
    WM_DESTROY, WM_DPICHANGED, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_SETCURSOR, WM_SIZE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};
use windows_numerics::Matrix3x2;
use windypill_core::image_edit::{
    buttons, Button, Cmd, Editor, Effect, Key, Mode, Picture, MIN_WIDTH, OPTIONS_H, TOOLBAR_H,
};

/// Việc cần hệ thống làm thay cửa sổ.
pub struct Hooks {
    /// Đưa ảnh vào clipboard.
    pub copy: Box<dyn FnMut(HWND, &Picture) -> bool>,
    /// Ghi file mới; trả tên đầy đủ hoặc lý do hỏng.
    pub save: Box<dyn FnMut(&Picture) -> std::result::Result<String, String>>,
}

/// Cỡ mặc định (DIP).
const SIZE: (f32, f32) = (1040.0, 720.0);
const MIN_HEIGHT: f32 = 420.0;
const MARGIN: f32 = 16.0;

#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Button(Cmd),
    Crop,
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
        } else if self.editor.mode() == Mode::Crop {
            let (_, size) = self.canvas(hwnd);
            let reach = 10.0 * self.scale / self.editor.view.scale(size, self.dims());
            let q = self.to_image(hwnd, p);
            self.editor.drag_start(q, reach);
            Some(Grip::Crop)
        } else {
            None
        };
    }

    fn moved(&mut self, hwnd: HWND, p: (f32, f32)) -> bool {
        let delta = (p.0 - self.last.0, p.1 - self.last.1);
        self.last = p;
        match self.grip {
            Some(Grip::Pan) => self.editor.view.pan_by(delta.0, delta.1),
            Some(Grip::Crop) => {
                let q = self.to_image(hwnd, p);
                self.editor.drag_to(q);
            }
            _ => return false,
        }
        true
    }

    fn up(&mut self, hwnd: HWND, p: (f32, f32)) -> Option<Effect> {
        match self.grip.take() {
            Some(Grip::Button(cmd)) if self.button_at(hwnd, p) == Some(cmd) => {
                self.note.clear();
                self.editor.command(cmd)
            }
            Some(Grip::Crop) => {
                self.editor.drag_end();
                None
            }
            _ => None,
        }
    }

    fn key(&mut self, vk: u16) -> Option<Effect> {
        let ctrl = unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } < 0;
        if vk == VK_SPACE.0 {
            self.space = true;
            return None;
        }
        self.note.clear();
        if ctrl {
            return match u8::try_from(vk).ok()? {
                b'C' => self.editor.command(Cmd::Copy),
                b'S' => self.editor.command(Cmd::Save),
                b'Z' => self.editor.command(Cmd::Undo),
                b'Y' => self.editor.command(Cmd::Redo),
                b'0' => {
                    self.editor.view.reset();
                    None
                }
                _ => None,
            };
        }
        let key = match vk {
            v if v == VK_RETURN.0 => Key::Enter,
            v if v == VK_ESCAPE.0 => Key::Escape,
            v if v == VK_TAB.0 => Key::Tab,
            v if v == VK_BACK.0 => Key::Backspace,
            v @ 0x30..=0x39 => Key::Digit((v - 0x30) as u8),
            v @ 0x60..=0x69 => Key::Digit((v - 0x60) as u8),
            0x43 => return self.editor.command(Cmd::Crop),
            0x52 => return self.editor.command(Cmd::Resize),
            _ => return None,
        };
        self.editor.key(key)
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
        let (at, size) = self.canvas(hwnd);
        let dims = self.dims();
        let s = self.scale;
        let view = self.editor.view;
        let list = self.buttons(hwnd);
        let sel = self.editor.selection();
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
                rt.PopAxisAlignedClip();

                let (pw, ph) = sel.map_or(dims, |(l, t, r, b)| ((r - l).round() as u32, (b - t).round() as u32));
                let status = format!("{pw}×{ph} · {}%", (k * 100.0).round());
                let line = if note.is_empty() { status } else { format!("{note}   ·   {status}") };
                text(&line, rect(0.0, height - MARGIN * s - 2.0 * s, width, height), color(255, 255, 255, 0.6));
            }

            fill(rect(0.0, 0.0, width, (TOOLBAR_H + OPTIONS_H) * s), color(40, 40, 43, 1.0));
            fill(rect(0.0, TOOLBAR_H * s, width, TOOLBAR_H * s + 1.0), color(255, 255, 255, 0.08));
            for b in &list {
                let r = rect(b.x * s, b.y * s, (b.x + b.w) * s, (b.y + b.h) * s);
                let back = match (b.accent, b.active, b.icon.is_some()) {
                    (true, _, _) => Some(color(10, 132, 255, 1.0)),
                    (_, true, _) => Some(color(255, 255, 255, 0.20)),
                    (_, _, false) => Some(color(255, 255, 255, 0.08)),
                    _ => None,
                };
                if let Some(c) = back {
                    round(r, 8.0 * s, c);
                }
                let ink = color(255, 255, 255, if b.enabled { 0.95 } else { 0.35 });
                match b.icon {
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
                if st.grip.take() == Some(Grip::Crop) {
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
            let effect = with(|st| st.key(wparam.0 as u16)).flatten();
            perform(hwnd, effect);
        }
        WM_KEYUP => {
            if wparam.0 as u16 == VK_SPACE.0 {
                with(|st| st.space = false);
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
                    _ if in_canvas && st.editor.mode() == Mode::Crop => IDC_CROSS,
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
                editor: Editor::new(picture),
                factory,
                dwrite,
                font: text,
                scale,
                target: None,
                grip: None,
                last: (0.0, 0.0),
                space: false,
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

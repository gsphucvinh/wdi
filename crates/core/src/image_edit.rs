//! Logic của cửa sổ Chỉnh ảnh (thuần): ảnh BGRA và các phép biến đổi, khung cắt, ô đổi cỡ, phóng / kéo ảnh,
//! hoàn tác và danh sách nút. Cửa sổ chỉ vẽ và chuyển chuột / phím vào đây.

use crate::panel::resize::{fit, SIZES};

/// Cạnh lớn nhất (giới hạn bitmap của Direct2D).
pub const MAX_SIDE: u32 = 16_384;
/// Tổng điểm ảnh tối đa (≈ 400 MB BGRA).
pub const MAX_PIXELS: u64 = 100_000_000;
/// Bộ nhớ tối đa cho lịch sử hoàn tác.
const HISTORY_BYTES: usize = 400 << 20;

#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    /// BGRA không nhân sẵn alpha, từ trên xuống.
    pub px: Vec<u8>,
}

pub fn size_allowed(w: u32, h: u32) -> bool {
    w > 0 && h > 0 && w <= MAX_SIDE && h <= MAX_SIDE && u64::from(w) * u64::from(h) <= MAX_PIXELS
}

impl Picture {
    pub fn new(w: u32, h: u32, px: Vec<u8>) -> Option<Self> {
        (size_allowed(w, h) && px.len() == w as usize * h as usize * 4).then_some(Self { w, h, px })
    }

    /// Ảnh mới `w`×`h`, điểm `(x, y)` lấy từ `from(x, y)` của ảnh này.
    fn remap(&self, w: u32, h: u32, from: impl Fn(u32, u32) -> (u32, u32)) -> Self {
        let mut px = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = from(x, y);
                let i = (sy as usize * self.w as usize + sx as usize) * 4;
                px.extend_from_slice(&self.px[i..i + 4]);
            }
        }
        Self { w, h, px }
    }

    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Self {
        let (x, y) = (x.min(self.w - 1), y.min(self.h - 1));
        let (w, h) = (w.max(1).min(self.w - x), h.max(1).min(self.h - y));
        self.remap(w, h, |i, j| (x + i, y + j))
    }

    pub fn rotate_right(&self) -> Self {
        self.remap(self.h, self.w, |x, y| (y, self.h - 1 - x))
    }

    pub fn rotate_left(&self) -> Self {
        self.remap(self.h, self.w, |x, y| (self.w - 1 - y, x))
    }

    pub fn flip_horizontal(&self) -> Self {
        self.remap(self.w, self.h, |x, y| (self.w - 1 - x, y))
    }

    pub fn flip_vertical(&self) -> Self {
        self.remap(self.w, self.h, |x, y| (x, self.h - 1 - y))
    }

    /// Thu nhỏ lấy trung bình theo diện tích, phóng to nội suy tuyến tính; ngang rồi dọc.
    pub fn resized(&self, w: u32, h: u32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        let (sw, sh) = (self.w as usize, self.h as usize);
        let across = weights(self.w, w);
        let mut mid = vec![0f32; w as usize * sh * 4];
        for y in 0..sh {
            for (x, taps) in across.iter().enumerate() {
                for &(s, k) in taps {
                    for c in 0..4 {
                        mid[(y * w as usize + x) * 4 + c] += f32::from(self.px[(y * sw + s) * 4 + c]) * k;
                    }
                }
            }
        }
        let down = weights(self.h, h);
        let mut px = vec![0u8; w as usize * h as usize * 4];
        let mut line = vec![0f32; w as usize * 4];
        for (y, taps) in down.iter().enumerate() {
            line.iter_mut().for_each(|v| *v = 0.0);
            for &(s, k) in taps {
                let row = &mid[s * w as usize * 4..(s + 1) * w as usize * 4];
                line.iter_mut().zip(row).for_each(|(v, m)| *v += m * k);
            }
            let out = &mut px[y * w as usize * 4..(y + 1) * w as usize * 4];
            out.iter_mut().zip(&line).for_each(|(o, v)| *o = v.round().max(0.0).min(255.0) as u8);
        }
        Self { w, h, px }
    }
}

/// Với mỗi điểm đích: các điểm nguồn và trọng số (tổng 1).
fn weights(from: u32, to: u32) -> Vec<Vec<(usize, f32)>> {
    let step = f64::from(from) / f64::from(to);
    let last = from as usize - 1;
    (0..to)
        .map(|i| {
            if step > 1.0 {
                let (a, b) = (f64::from(i) * step, (f64::from(i) + 1.0) * step);
                (a.floor() as usize..(b.ceil() as usize).min(from as usize))
                    .map(|s| (s, ((b.min(s as f64 + 1.0) - a.max(s as f64)) / step) as f32))
                    .collect()
            } else {
                let c = ((f64::from(i) + 0.5) * step - 0.5).max(0.0).min(last as f64);
                let s = c.floor() as usize;
                let t = (c - s as f64) as f32;
                vec![(s, 1.0 - t), ((s + 1).min(last), t)]
            }
        })
        .collect()
}

/// Phóng và vị trí ảnh trong khung vẽ (toạ độ khung).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    /// `None`: vừa khung (không phóng to quá 100%).
    zoom: Option<f32>,
    /// Lệch khỏi giữa khung.
    pan: (f32, f32),
}

impl View {
    fn fit_scale(canvas: (f32, f32), img: (u32, u32)) -> f32 {
        (canvas.0 / img.0 as f32).min(canvas.1 / img.1 as f32).min(1.0).max(0.01)
    }

    pub fn scale(&self, canvas: (f32, f32), img: (u32, u32)) -> f32 {
        self.zoom.unwrap_or_else(|| Self::fit_scale(canvas, img))
    }

    /// Góc trên trái của ảnh trong khung.
    pub fn origin(&self, canvas: (f32, f32), img: (u32, u32)) -> (f32, f32) {
        let s = self.scale(canvas, img);
        ((canvas.0 - img.0 as f32 * s) / 2.0 + self.pan.0, (canvas.1 - img.1 as f32 * s) / 2.0 + self.pan.1)
    }

    pub fn to_image(&self, p: (f32, f32), canvas: (f32, f32), img: (u32, u32)) -> (f32, f32) {
        let (s, o) = (self.scale(canvas, img), self.origin(canvas, img));
        ((p.0 - o.0) / s, (p.1 - o.1) / s)
    }

    /// Phóng `factor` lần, giữ nguyên điểm ảnh đang nằm dưới `p`.
    pub fn zoom_at(&mut self, p: (f32, f32), factor: f32, canvas: (f32, f32), img: (u32, u32)) {
        let anchor = self.to_image(p, canvas, img);
        let min = Self::fit_scale(canvas, img).min(0.1);
        let s = (self.scale(canvas, img) * factor).max(min).min(16.0);
        self.zoom = Some(s);
        let centred = ((canvas.0 - img.0 as f32 * s) / 2.0, (canvas.1 - img.1 as f32 * s) / 2.0);
        self.pan = (p.0 - anchor.0 * s - centred.0, p.1 - anchor.1 * s - centred.1);
    }

    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        self.pan = (self.pan.0 + dx, self.pan.1 + dy);
    }

    pub fn reset(&mut self) {
        *self = View::default();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    View,
    Crop,
    Resize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ratio {
    Free,
    Square,
    /// 4:3 (ảnh dọc: 3:4).
    Classic,
    /// 16:9 (ảnh dọc: 9:16).
    Wide,
}

impl Ratio {
    /// Rộng / cao cho ảnh cỡ `img`.
    fn value(self, img: (u32, u32)) -> Option<f32> {
        let landscape = match self {
            Ratio::Free => return None,
            Ratio::Square => 1.0,
            Ratio::Classic => 4.0 / 3.0,
            Ratio::Wide => 16.0 / 9.0,
        };
        Some(if img.0 >= img.1 { landscape } else { 1.0 / landscape })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Crop,
    Resize,
    RotateLeft,
    RotateRight,
    FlipHorizontal,
    FlipVertical,
    Undo,
    Redo,
    Copy,
    Save,
    Ratio(Ratio),
    ApplyCrop,
    ApplyResize,
    Cancel,
    /// 0 = Rộng, 1 = Cao.
    Field(u8),
    Percent(u32),
    /// Theo `resize::SIZES`.
    Preset(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Backspace,
    Digit(u8),
}

/// Việc cửa sổ phải làm thay logic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Copy,
    Save,
    Close,
}

/// Khung cắt theo toạ độ ảnh: trái, trên, phải, dưới.
pub type Sel = (f32, f32, f32, f32);

#[derive(Clone, Copy)]
enum Drag {
    /// Kéo mép / góc: `x` / `y` = mép đang kéo (-1 trái/trên, 1 phải/dưới, 0 đứng yên).
    Edge { x: i8, y: i8, from: Sel },
    Move { grab: (f32, f32), from: Sel },
    New { anchor: (f32, f32) },
}

pub struct Editor {
    /// Ảnh và số phiên bản của nó.
    current: (Picture, u64),
    undo: Vec<(Picture, u64)>,
    redo: Vec<(Picture, u64)>,
    next: u64,
    /// Phiên bản đã copy / lưu (hoặc lúc mở).
    safe: u64,
    mode: Mode,
    ratio: Ratio,
    sel: Sel,
    drag: Option<Drag>,
    fields: [String; 2],
    focus: usize,
    pub view: View,
}

impl Editor {
    pub fn new(picture: Picture) -> Self {
        Self {
            current: (picture, 0),
            undo: Vec::new(),
            redo: Vec::new(),
            next: 1,
            safe: 0,
            mode: Mode::View,
            ratio: Ratio::Free,
            sel: (0.0, 0.0, 0.0, 0.0),
            drag: None,
            fields: [String::new(), String::new()],
            focus: 0,
            view: View::default(),
        }
    }

    pub fn picture(&self) -> &Picture {
        &self.current.0
    }

    /// Đổi mỗi khi điểm ảnh đổi (cửa sổ nạp lại bitmap).
    pub fn revision(&self) -> u64 {
        self.current.1
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Có thay đổi chưa copy / lưu.
    pub fn dirty(&self) -> bool {
        self.current.1 != self.safe
    }

    /// Cửa sổ đã copy / lưu xong ảnh hiện tại.
    pub fn exported(&mut self) {
        self.safe = self.current.1;
    }

    pub fn selection(&self) -> Option<Sel> {
        (self.mode == Mode::Crop).then_some(self.sel)
    }

    pub fn fields(&self) -> (&str, &str) {
        (&self.fields[0], &self.fields[1])
    }

    pub fn focused_field(&self) -> usize {
        self.focus
    }

    fn dims(&self) -> (u32, u32) {
        (self.current.0.w, self.current.0.h)
    }

    fn push(&mut self, picture: Picture) {
        let old = std::mem::replace(&mut self.current, (picture, self.next));
        self.next += 1;
        self.undo.push(old);
        self.redo.clear();
        let mut bytes: usize = self.undo.iter().map(|(p, _)| p.px.len()).sum();
        while bytes > HISTORY_BYTES && self.undo.len() > 1 {
            bytes -= self.undo.remove(0).0.px.len();
        }
        self.view.reset();
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.drag = None;
        let (w, h) = self.dims();
        match mode {
            Mode::View => {}
            Mode::Crop => {
                self.ratio = Ratio::Free;
                self.sel = (0.0, 0.0, w as f32, h as f32);
                self.view.reset();
            }
            Mode::Resize => {
                self.fields = [w.to_string(), h.to_string()];
                self.focus = 0;
            }
        }
    }

    pub fn command(&mut self, cmd: Cmd) -> Option<Effect> {
        match cmd {
            Cmd::Crop => self.set_mode(if self.mode == Mode::Crop { Mode::View } else { Mode::Crop }),
            Cmd::Resize => self.set_mode(if self.mode == Mode::Resize { Mode::View } else { Mode::Resize }),
            Cmd::Cancel => self.set_mode(Mode::View),
            Cmd::RotateLeft | Cmd::RotateRight | Cmd::FlipHorizontal | Cmd::FlipVertical => {
                self.set_mode(Mode::View);
                let p = &self.current.0;
                let next = match cmd {
                    Cmd::RotateLeft => p.rotate_left(),
                    Cmd::RotateRight => p.rotate_right(),
                    Cmd::FlipHorizontal => p.flip_horizontal(),
                    _ => p.flip_vertical(),
                };
                self.push(next);
            }
            Cmd::Undo => {
                if let Some(previous) = self.undo.pop() {
                    self.redo.push(std::mem::replace(&mut self.current, previous));
                    self.set_mode(Mode::View);
                    self.view.reset();
                }
            }
            Cmd::Redo => {
                if let Some(next) = self.redo.pop() {
                    self.undo.push(std::mem::replace(&mut self.current, next));
                    self.set_mode(Mode::View);
                    self.view.reset();
                }
            }
            Cmd::Copy => return Some(Effect::Copy),
            Cmd::Save => return Some(Effect::Save),
            Cmd::Ratio(r) if self.mode == Mode::Crop => {
                self.ratio = r;
                self.fit_ratio();
            }
            Cmd::ApplyCrop if self.mode == Mode::Crop => self.apply_crop(),
            Cmd::ApplyResize if self.mode == Mode::Resize => self.apply_resize(),
            Cmd::Field(i) if self.mode == Mode::Resize => self.focus = usize::from(i.min(1)),
            Cmd::Percent(p) if self.mode == Mode::Resize => {
                let (w, h) = self.dims();
                let of = |v: u32| ((u64::from(v) * u64::from(p) + 50) / 100).max(1).to_string();
                self.fields = [of(w), of(h)];
            }
            Cmd::Preset(i) if self.mode == Mode::Resize => {
                let (w, h) = self.dims();
                if let Some(size) = SIZES.get(usize::from(i)) {
                    let (nw, nh) = fit(w, h, *size).unwrap_or((w, h));
                    self.fields = [nw.to_string(), nh.to_string()];
                }
            }
            _ => {}
        }
        None
    }

    pub fn key(&mut self, key: Key) -> Option<Effect> {
        match (key, self.mode) {
            (Key::Escape, Mode::View) => return Some(Effect::Close),
            (Key::Escape, _) => self.set_mode(Mode::View),
            (Key::Enter, Mode::Crop) => self.apply_crop(),
            (Key::Enter, Mode::Resize) => self.apply_resize(),
            (Key::Tab, Mode::Resize) => self.focus ^= 1,
            (Key::Backspace, Mode::Resize) => {
                self.fields[self.focus].pop();
                self.follow();
            }
            (Key::Digit(d), Mode::Resize) => {
                if self.fields[self.focus].len() < 5 && !(self.fields[self.focus].is_empty() && d == 0) {
                    self.fields[self.focus].push(char::from(b'0' + d.min(9)));
                    self.follow();
                }
            }
            _ => {}
        }
        None
    }

    /// Ô còn lại theo tỉ lệ ảnh.
    fn follow(&mut self) {
        let (w, h) = self.dims();
        let (own, other) = if self.focus == 0 { (w, h) } else { (h, w) };
        let typed: Option<u64> = self.fields[self.focus].parse().ok();
        self.fields[self.focus ^ 1] = typed.map_or_else(String::new, |v| ((v * u64::from(other) + u64::from(own) / 2) / u64::from(own)).max(1).to_string());
    }

    fn apply_resize(&mut self) {
        let (Ok(w), Ok(h)) = (self.fields[0].parse::<u32>(), self.fields[1].parse::<u32>()) else { return };
        if !size_allowed(w, h) {
            return;
        }
        if (w, h) != self.dims() {
            let next = self.current.0.resized(w, h);
            self.push(next);
        }
        self.set_mode(Mode::View);
    }

    fn apply_crop(&mut self) {
        let (l, t, r, b) = self.sel;
        let (x, y) = (l.round() as u32, t.round() as u32);
        let (w, h) = ((r.round() as u32).saturating_sub(x), (b.round() as u32).saturating_sub(y));
        if w > 0 && h > 0 && (w, h) != self.dims() {
            let next = self.current.0.crop(x, y, w, h);
            self.push(next);
        }
        self.set_mode(Mode::View);
    }

    /// Khung lớn nhất đúng tỉ lệ, giữa khung đang chọn là giữa ảnh.
    fn fit_ratio(&mut self) {
        let (w, h) = self.dims();
        let Some(k) = self.ratio.value((w, h)) else { return };
        let (w, h) = (w as f32, h as f32);
        let (sw, sh) = if w / h > k { (h * k, h) } else { (w, w / k) };
        let (l, t) = (((w - sw) / 2.0).round(), ((h - sh) / 2.0).round());
        self.sel = (l, t, l + sw, t + sh);
    }

    /// Bắt đầu kéo ở điểm ảnh `p`; `reach`: bán kính bắt mép (điểm ảnh).
    pub fn drag_start(&mut self, p: (f32, f32), reach: f32) {
        if self.mode != Mode::Crop {
            return;
        }
        let (l, t, r, b) = self.sel;
        let near = |v: f32, edge: f32| (v - edge).abs() <= reach;
        let within = |v: f32, a: f32, z: f32| v >= a - reach && v <= z + reach;
        let x = if near(p.0, l) && within(p.1, t, b) { -1 } else if near(p.0, r) && within(p.1, t, b) { 1 } else { 0 };
        let y = if near(p.1, t) && within(p.0, l, r) { -1 } else if near(p.1, b) && within(p.0, l, r) { 1 } else { 0 };
        let whole = (l, t, r, b) == (0.0, 0.0, self.current.0.w as f32, self.current.0.h as f32);
        self.drag = Some(if x != 0 || y != 0 {
            Drag::Edge { x, y, from: self.sel }
        } else if p.0 > l && p.0 < r && p.1 > t && p.1 < b && !whole {
            Drag::Move { grab: p, from: self.sel }
        } else {
            Drag::New { anchor: self.inside(p) }
        });
    }

    fn inside(&self, p: (f32, f32)) -> (f32, f32) {
        let (w, h) = self.dims();
        (p.0.max(0.0).min(w as f32), p.1.max(0.0).min(h as f32))
    }

    pub fn drag_to(&mut self, p: (f32, f32)) {
        let Some(drag) = self.drag else { return };
        let (w, h) = (self.current.0.w as f32, self.current.0.h as f32);
        let q = self.inside(p);
        match drag {
            Drag::Move { grab, from } => {
                let (sw, sh) = (from.2 - from.0, from.3 - from.1);
                let l = (from.0 + p.0 - grab.0).round().max(0.0).min(w - sw);
                let t = (from.1 + p.1 - grab.1).round().max(0.0).min(h - sh);
                self.sel = (l, t, l + sw, t + sh);
            }
            Drag::New { anchor } => self.span(anchor, q),
            Drag::Edge { x, y, from } => {
                // Góc: neo góc đối diện. Mép: chỉ một chiều đổi.
                let anchor = (if x < 0 { from.2 } else { from.0 }, if y < 0 { from.3 } else { from.1 });
                let far = (if x == 0 { from.2 } else { q.0 }, if y == 0 { from.3 } else { q.1 });
                match self.ratio.value(self.dims()) {
                    Some(k) if x == 0 => {
                        // Kéo mép trên / dưới: bề ngang theo tỉ lệ, giữ giữa.
                        let mid = (from.0 + from.2) / 2.0;
                        let tall = (far.1 - anchor.1).abs().min(2.0 * mid.min(w - mid) / k);
                        let top = if far.1 < anchor.1 { anchor.1 - tall } else { anchor.1 };
                        self.sel = (mid - tall * k / 2.0, top, mid + tall * k / 2.0, top + tall);
                    }
                    Some(k) if y == 0 => {
                        let mid = (from.1 + from.3) / 2.0;
                        let wide = (far.0 - anchor.0).abs().min(2.0 * mid.min(h - mid) * k);
                        let left = if far.0 < anchor.0 { anchor.0 - wide } else { anchor.0 };
                        self.sel = (left, mid - wide / k / 2.0, left + wide, mid + wide / k / 2.0);
                    }
                    _ => self.span(anchor, far),
                }
            }
        }
    }

    /// Khung từ `anchor` tới `to`, theo tỉ lệ đang chọn và không ra khỏi ảnh.
    fn span(&mut self, anchor: (f32, f32), to: (f32, f32)) {
        let (w, h) = (self.current.0.w as f32, self.current.0.h as f32);
        let (mut dx, mut dy) = (to.0 - anchor.0, to.1 - anchor.1);
        if let Some(k) = self.ratio.value(self.dims()) {
            let (sx, sy) = (if dx < 0.0 { -1.0 } else { 1.0 }, if dy < 0.0 { -1.0 } else { 1.0 });
            let room_x = if sx < 0.0 { anchor.0 } else { w - anchor.0 };
            let room_y = if sy < 0.0 { anchor.1 } else { h - anchor.1 };
            let wide = dx.abs().max(dy.abs() * k).min(room_x).min(room_y * k);
            dx = sx * wide;
            dy = sy * wide / k;
        }
        let (x, y) = (anchor.0 + dx, anchor.1 + dy);
        self.sel = (anchor.0.min(x), anchor.1.min(y), anchor.0.max(x), anchor.1.max(y));
    }

    pub fn drag_end(&mut self) {
        if matches!(self.drag.take(), Some(Drag::New { .. })) && (self.sel.2 - self.sel.0 < 1.0 || self.sel.3 - self.sel.1 < 1.0) {
            // Bấm một cái không kéo: về cả ảnh.
            let (w, h) = self.dims();
            self.sel = (0.0, 0.0, w as f32, h as f32);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

/// Cao (DIP) của hàng công cụ và hàng tuỳ chọn; ảnh nằm dưới hai hàng.
pub const TOOLBAR_H: f32 = 58.0;
pub const OPTIONS_H: f32 = 44.0;
/// Bề ngang nhỏ nhất của cửa sổ (DIP) mà mọi nút vẫn vừa.
pub const MIN_WIDTH: f32 = 780.0;

#[derive(Clone, Debug)]
pub struct Button {
    pub cmd: Cmd,
    pub label: String,
    /// Thân SVG Lucide (nút trên hàng công cụ).
    pub icon: Option<&'static str>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub enabled: bool,
    pub active: bool,
    /// Nút hành động chính (tô màu nhấn).
    pub accent: bool,
}

const ICON_CROP: &str = r#"<path d="M6 2v14a2 2 0 0 0 2 2h14"/><path d="M18 22V8a2 2 0 0 0-2-2H2"/>"#;
const ICON_SCALE: &str = r#"<path d="M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M14 15H9v-5"/><path d="M16 3h5v5"/><path d="M21 3 9 15"/>"#;
const ICON_LEFT: &str = r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#;
const ICON_RIGHT: &str = r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>"#;
const ICON_FLIP_H: &str = r#"<path d="M10 12H8"/><path d="M16 12h-2"/><path d="M22 12h-2"/><path d="M4 12H2"/><path d="M7.298 20.288A1 1 0 0 0 8 22h8a1 1 0 0 0 .703-1.712l-3.991-3.99a1 1 0 0 0-1.424-.001z"/><path d="M7.298 3.712A1 1 0 0 1 8 2h8a1 1 0 0 1 .703 1.712l-3.991 3.99a1 1 0 0 1-1.424.001z"/>"#;
const ICON_FLIP_V: &str = r#"<path d="M12 14v2"/><path d="M12 20v2"/><path d="M12 2v2"/><path d="M12 8v2"/><path d="M20.288 16.703A1 1 0 0 0 22 16V8a1 1 0 0 0-1.712-.703l-3.99 3.991a1 1 0 0 0-.001 1.424z"/><path d="M3.712 16.703A1 1 0 0 1 2 16V8a1 1 0 0 1 1.712-.703l3.99 3.991a1 1 0 0 1 .001 1.424z"/>"#;
const ICON_UNDO: &str = r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11"/>"#;
const ICON_REDO: &str = r#"<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5A5.5 5.5 0 0 0 4 14.5 5.5 5.5 0 0 0 9.5 20H13"/>"#;
const ICON_COPY: &str = r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#;
const ICON_SAVE: &str = r#"<path d="M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7"/><path d="M7 3v4a1 1 0 0 0 1 1h7"/>"#;

/// Mọi nút của cửa sổ rộng `width` DIP: hàng công cụ, rồi hàng tuỳ chọn theo chế độ.
pub fn buttons(e: &Editor, width: f32) -> Vec<Button> {
    const TOOL_W: f32 = 68.0;
    const GAP: f32 = 4.0;
    let tool = |cmd, label: &str, icon, x: f32, enabled, active, accent| Button {
        cmd,
        label: label.to_owned(),
        icon: Some(icon),
        x,
        y: 5.0,
        w: TOOL_W,
        h: TOOLBAR_H - 10.0,
        enabled,
        active,
        accent,
    };
    let left: [(Cmd, &str, &'static str, bool, bool); 8] = [
        (Cmd::Crop, "Cắt", ICON_CROP, true, e.mode == Mode::Crop),
        (Cmd::Resize, "Đổi cỡ", ICON_SCALE, true, e.mode == Mode::Resize),
        (Cmd::RotateLeft, "Xoay trái", ICON_LEFT, true, false),
        (Cmd::RotateRight, "Xoay phải", ICON_RIGHT, true, false),
        (Cmd::FlipHorizontal, "Lật ngang", ICON_FLIP_H, true, false),
        (Cmd::FlipVertical, "Lật dọc", ICON_FLIP_V, true, false),
        (Cmd::Undo, "Hoàn tác", ICON_UNDO, e.can_undo(), false),
        (Cmd::Redo, "Làm lại", ICON_REDO, e.can_redo(), false),
    ];
    let mut out: Vec<Button> = left
        .iter()
        .enumerate()
        .map(|(i, &(cmd, label, icon, enabled, active))| tool(cmd, label, icon, 8.0 + i as f32 * (TOOL_W + GAP), enabled, active, false))
        .collect();
    let save_x = width - 8.0 - TOOL_W;
    out.push(tool(Cmd::Copy, "Copy", ICON_COPY, save_x - GAP - TOOL_W, true, false, false));
    out.push(tool(Cmd::Save, "Lưu", ICON_SAVE, save_x, true, false, true));

    let options: Vec<(Cmd, String, f32, bool, bool)> = match e.mode {
        Mode::View => Vec::new(),
        Mode::Crop => {
            let ratio = |r, label: &str, w| (Cmd::Ratio(r), label.to_owned(), w, e.ratio == r, false);
            vec![
                ratio(Ratio::Free, "Tự do", 64.0),
                ratio(Ratio::Square, "1:1", 48.0),
                ratio(Ratio::Classic, "4:3", 48.0),
                ratio(Ratio::Wide, "16:9", 52.0),
                (Cmd::ApplyCrop, "Cắt (Enter)".to_owned(), 100.0, false, true),
                (Cmd::Cancel, "Huỷ (Esc)".to_owned(), 88.0, false, false),
            ]
        }
        Mode::Resize => {
            let field = |i: u8, name: &str| (Cmd::Field(i), format!("{name} {}", e.fields[usize::from(i)]), 92.0, e.focus == usize::from(i), false);
            let plain = |cmd, label: &str, w| (cmd, label.to_owned(), w, false, false);
            vec![
                field(0, "Rộng"),
                field(1, "Cao"),
                plain(Cmd::Percent(25), "25%", 44.0),
                plain(Cmd::Percent(50), "50%", 44.0),
                plain(Cmd::Percent(75), "75%", 44.0),
                plain(Cmd::Preset(0), "854", 44.0),
                plain(Cmd::Preset(1), "1366", 48.0),
                plain(Cmd::Preset(2), "1920", 48.0),
                (Cmd::ApplyResize, "Áp dụng".to_owned(), 76.0, false, true),
                plain(Cmd::Cancel, "Huỷ", 48.0),
            ]
        }
    };
    let mut x = 8.0;
    for (cmd, label, w, active, accent) in options {
        out.push(Button { cmd, label, icon: None, x, y: TOOLBAR_H + 7.0, w, h: OPTIONS_H - 14.0, enabled: true, active, accent });
        x += w + 6.0;
    }
    out
}

/// Tên file mới cạnh file gốc: `ten-sua.ext`, thêm số nếu đã có.
pub fn copy_name(stem: &str, ext: &str, exists: impl Fn(&str) -> bool) -> Option<String> {
    std::iter::once(format!("{stem}-sua.{ext}"))
        .chain((2..1000).map(|n| format!("{stem}-sua {n}.{ext}")))
        .find(|name| !exists(name))
}

/// Tên (không đuôi) cho ảnh lấy từ clipboard.
pub fn clip_stem(date: (u16, u16, u16), time: (u16, u16, u16)) -> String {
    format!("Anh {:04}-{:02}-{:02} {:02}.{:02}.{:02}", date.0, date.1, date.2, time.0, time.1, time.2)
}

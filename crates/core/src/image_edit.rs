//! Logic của cửa sổ Chỉnh ảnh (thuần): ảnh BGRA và các phép biến đổi, khung cắt, ô đổi cỡ, phóng / kéo ảnh,
//! hoàn tác và danh sách nút. Cửa sổ chỉ vẽ và chuyển chuột / phím vào đây.

use std::rc::Rc;

use crate::annotate::{compose, dist_to_segment, next_number, number_radius, unit, Coverage, Hole, Note, Rasterizer, Shape, Tool, PALETTE};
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
    /// Chọn / dời / đổi cỡ / xoay ghi chú đã đặt.
    View,
    Crop,
    Resize,
    /// Đang dùng một công cụ ghi chú.
    Note(Tool),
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
    /// Công cụ chọn.
    Select,
    /// Bật / tắt một công cụ ghi chú.
    Tool(Tool),
    /// Chỉ số trong `PALETTE`.
    Color(u8),
    /// Cỡ theo px (nét, chữ hoặc tẩy, tuỳ đang làm gì).
    Size(u16),
    /// Tăng (1) hoặc giảm (-1) cỡ một nấc.
    SizeStep(i8),
    /// Bấm vào ô cỡ để gõ số.
    SizeField,
    /// Tẩy cả hình (`true`) hay theo nét.
    EraseWhole(bool),
    ClearAll,
    /// Độ mờ ảnh chèn, mỗi nấc 10%.
    Opacity(i8),
    /// Chèn ảnh từ file.
    Insert,
    /// Xoá ghi chú đang chọn.
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Up,
    Down,
    Digit(u8),
}

/// Việc cửa sổ phải làm thay logic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Copy,
    Save,
    Close,
    /// Hỏi file ảnh rồi gọi `place_image`.
    PickImage,
    /// Lấy ảnh trong clipboard rồi gọi `place_image`.
    PasteImage,
}

/// Khung cắt theo toạ độ ảnh: trái, trên, phải, dưới.
pub type Sel = (f32, f32, f32, f32);

/// Cỡ đang chỉnh là cỡ của thứ gì.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeKind {
    Stroke,
    Text,
    Eraser,
}

impl SizeKind {
    pub fn limits(self) -> (u16, u16) {
        match self {
            SizeKind::Stroke => (1, 100),
            SizeKind::Text => (8, 300),
            SizeKind::Eraser => (4, 200),
        }
    }

    /// Các mức bấm nhanh.
    pub fn presets(self) -> [u16; 5] {
        match self {
            SizeKind::Stroke => [1, 3, 6, 12, 24],
            SizeKind::Text => [12, 18, 24, 36, 56],
            SizeKind::Eraser => [10, 20, 40, 70, 100],
        }
    }
}

/// Núm kéo của ghi chú đang chọn, theo toạ độ ảnh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handles {
    /// Bốn góc đổi cỡ: trên trái, trên phải, dưới phải, dưới trái.
    pub corners: Option<[(f32, f32); 4]>,
    /// Núm xoay và điểm trên cạnh trên mà nó gắn vào.
    pub rotate: Option<((f32, f32), (f32, f32))>,
    /// Hai đầu của mũi tên / vệt tô sáng.
    pub ends: Option<[(f32, f32); 2]>,
}

const CORNERS: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];

#[derive(Clone)]
enum Drag {
    /// Kéo mép / góc: `x` / `y` = mép đang kéo (-1 trái/trên, 1 phải/dưới, 0 đứng yên).
    Edge { x: i8, y: i8, from: Sel },
    Move { grab: (f32, f32), from: Sel },
    New { anchor: (f32, f32) },
    /// Đang vẽ ghi chú thứ `idx`, bắt đầu ở `start`.
    Draw { idx: usize, start: (f32, f32) },
    /// Đang dời ghi chú `idx` từ bản gốc `from`.
    Shift { grab: (f32, f32), idx: usize, from: Note },
    /// Đang kéo góc; `grab` theo hệ chưa xoay của ghi chú.
    Corner { idx: usize, side: (f32, f32), grab: (f32, f32), from: Note },
    /// Đang kéo một đầu đoạn thẳng.
    End { idx: usize, which: usize, from: Note },
    Spin { idx: usize, from: Note },
    Erase { last: (f32, f32), reach: f32 },
}

/// Một trạng thái của ảnh: ảnh gốc (dùng chung giữa các bước hoàn tác) và ghi chú đang đặt trên đó.
#[derive(Clone)]
struct Snap {
    base: Rc<Picture>,
    notes: Vec<Note>,
    rev: u64,
}

pub struct Editor {
    current: Snap,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    next: u64,
    /// Phiên bản đã copy / lưu (hoặc lúc mở).
    safe: u64,
    /// Ảnh gốc đã vẽ ghi chú (`None` khi chưa có ghi chú).
    composed: Option<Picture>,
    /// Ghi chú vừa đổi, chưa vẽ lại vào `composed`.
    stale: bool,
    /// Đổi mỗi khi điểm ảnh nhìn thấy đổi.
    shown: u64,
    /// Trạng thái trước thao tác ghi chú đang làm.
    before: Option<Snap>,
    selected: Option<usize>,
    /// Ghi chú chữ đang gõ.
    typing: Option<usize>,
    color: u8,
    stroke: u16,
    text_size: u16,
    eraser: u16,
    erase_whole: bool,
    /// Đang giữ Shift: vuông / tròn / thẳng bước 45 độ.
    shift: bool,
    /// Số đang gõ vào ô cỡ.
    entry: Option<String>,
    raster: Option<Rasterizer>,
    mode: Mode,
    ratio: Ratio,
    sel: Sel,
    drag: Option<Drag>,
    fields: [String; 2],
    focus: usize,
    pub view: View,
}

fn cover_of(raster: &Option<Rasterizer>, text: &str, px: f32) -> Rc<Coverage> {
    Rc::new(raster.as_ref().and_then(|r| r(text, px)).unwrap_or(Coverage { w: 0, h: 0, a: Vec::new() }))
}

/// Đưa `p` về hướng gần nhất trong các bước 45 độ quanh `a`.
fn snap45(a: (f32, f32), p: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (p.0 - a.0, p.1 - a.1);
    let len = dx.hypot(dy);
    let step = std::f32::consts::FRAC_PI_4;
    let angle = (dy.atan2(dx) / step).round() * step;
    (a.0 + len * angle.cos(), a.1 + len * angle.sin())
}

/// Góc thứ hai để khung từ `a` thành vuông.
fn square(a: (f32, f32), p: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (p.0 - a.0, p.1 - a.1);
    let side = dx.abs().max(dy.abs());
    (a.0 + side * dx.signum(), a.1 + side * dy.signum())
}

fn handles_of(note: &Note, reach: f32) -> Handles {
    if let Some((a, b)) = note.ends() {
        return Handles { corners: None, rotate: None, ends: Some([note.to_world(a), note.to_world(b)]) };
    }
    let (l, t, r, b) = note.outline();
    let corners = [(l, t), (r, t), (r, b), (l, b)].map(|p| note.to_world(p));
    let mid = (l + r) / 2.0;
    Handles { corners: Some(corners), rotate: Some((note.to_world((mid, t - reach * 2.5)), note.to_world((mid, t)))), ends: None }
}

impl Editor {
    pub fn new(picture: Picture) -> Self {
        let u = unit(picture.w, picture.h);
        Self {
            current: Snap { base: Rc::new(picture), notes: Vec::new(), rev: 0 },
            undo: Vec::new(),
            redo: Vec::new(),
            next: 1,
            safe: 0,
            composed: None,
            stale: false,
            shown: 0,
            before: None,
            selected: None,
            typing: None,
            color: 0,
            stroke: (4.0 * u).round().min(100.0) as u16,
            text_size: (28.0 * u).round().min(300.0) as u16,
            eraser: (24.0 * u).round().min(200.0) as u16,
            erase_whole: true,
            shift: false,
            entry: None,
            raster: None,
            mode: Mode::View,
            ratio: Ratio::Free,
            sel: (0.0, 0.0, 0.0, 0.0),
            drag: None,
            fields: [String::new(), String::new()],
            focus: 0,
            view: View::default(),
        }
    }

    /// Cách vẽ chữ ra mặt nạ (cần font thật nên do cửa sổ đưa vào).
    pub fn set_rasterizer(&mut self, raster: Rasterizer) {
        self.raster = Some(raster);
    }

    /// Ảnh đang xem: ảnh gốc cùng ghi chú. Gọi `prepare` trước nếu vừa kéo / gõ.
    pub fn picture(&self) -> &Picture {
        self.composed.as_ref().unwrap_or(&self.current.base)
    }

    /// Đổi mỗi khi điểm ảnh nhìn thấy đổi (cửa sổ nạp lại bitmap).
    pub fn revision(&self) -> u64 {
        self.shown
    }

    /// Vẽ ghi chú vào ảnh nếu có thay đổi chưa vẽ.
    pub fn prepare(&mut self) {
        if self.stale {
            self.stale = false;
            self.composed = (!self.current.notes.is_empty()).then(|| compose(&self.current.base, &self.current.notes));
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Có thay đổi chưa copy / lưu.
    pub fn dirty(&self) -> bool {
        self.current.rev != self.safe
    }

    /// Cửa sổ đã copy / lưu xong ảnh hiện tại.
    pub fn exported(&mut self) {
        self.safe = self.current.rev;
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

    pub fn color(&self) -> u8 {
        self.color
    }

    pub fn notes(&self) -> &[Note] {
        &self.current.notes
    }

    /// Đang gõ chữ vào một ghi chú (phím chữ không còn là phím tắt).
    pub fn typing(&self) -> bool {
        self.typing.is_some()
    }

    pub fn has_selection(&self) -> bool {
        self.selected.is_some()
    }

    pub fn set_shift(&mut self, down: bool) {
        self.shift = down;
    }

    /// Bốn góc của ghi chú đang chọn / đang gõ (đã xoay).
    pub fn outline(&self) -> Option<[(f32, f32); 4]> {
        let note = self.current.notes.get(self.typing.or(self.selected)?)?;
        let (l, t, r, b) = note.outline();
        Some([(l, t), (r, t), (r, b), (l, b)].map(|p| note.to_world(p)))
    }

    /// Núm kéo của ghi chú đang chọn; `reach` như ở `drag_start`.
    pub fn handles(&self, reach: f32) -> Option<Handles> {
        if self.mode != Mode::View || self.typing.is_some() {
            return None;
        }
        self.current.notes.get(self.selected?).map(|n| handles_of(n, reach))
    }

    /// Vùng che đang kéo ra (để vẽ khung cho thấy phạm vi).
    pub fn blur_frame(&self) -> Option<Sel> {
        let Some(Drag::Draw { idx, .. }) = self.drag else { return None };
        let note = self.current.notes.get(idx)?;
        matches!(note.shape, Shape::Blur(..)).then(|| note.frame())
    }

    /// Bán kính cục tẩy (px ảnh) khi đang tẩy theo nét.
    pub fn eraser_radius(&self) -> Option<f32> {
        (self.mode == Mode::Note(Tool::Eraser) && !self.erase_whole).then(|| f32::from(self.eraser) / 2.0)
    }

    /// Con trỏ gõ chữ: (x, trên, cao) theo toạ độ ảnh.
    pub fn caret(&self) -> Option<(f32, f32, f32)> {
        let note = self.current.notes.get(self.typing?)?;
        let Shape::Text { at, cover, .. } = &note.shape else { return None };
        let h = if cover.h > 0 { cover.h as f32 } else { f32::from(note.size) * 1.3 };
        Some((at.0 + cover.w as f32, at.1, h))
    }

    fn dims(&self) -> (u32, u32) {
        (self.current.base.w, self.current.base.h)
    }

    fn history_bytes(&self) -> usize {
        let mut last: Option<*const Picture> = None;
        let mut sum = 0;
        for s in &self.undo {
            let p = Rc::as_ptr(&s.base);
            if last != Some(p) {
                sum += s.base.px.len();
                last = Some(p);
            }
        }
        sum
    }

    /// Ghi `before` vào lịch sử hoàn tác; trạng thái hiện tại thành phiên bản mới.
    fn remember(&mut self, before: Snap) {
        self.undo.push(before);
        self.redo.clear();
        self.current.rev = self.next;
        self.next += 1;
        while self.history_bytes() > HISTORY_BYTES && self.undo.len() > 1 {
            self.undo.remove(0);
        }
    }

    /// Đổi ảnh gốc (cắt, đổi cỡ, xoay, lật): ghi chú đã đặt được vẽ luôn vào ảnh.
    fn push(&mut self, picture: Picture) {
        let before = self.current.clone();
        self.current = Snap { base: Rc::new(picture), notes: Vec::new(), rev: 0 };
        self.remember(before);
        self.before = None;
        self.selected = None;
        self.typing = None;
        self.composed = None;
        self.stale = false;
        self.shown += 1;
        self.view.reset();
    }

    fn refresh(&mut self) {
        self.stale = true;
        self.shown += 1;
    }

    /// Bắt đầu một thao tác ghi chú: nhớ trạng thái trước nó.
    fn begin(&mut self) {
        if self.before.is_none() {
            self.before = Some(self.current.clone());
        }
    }

    /// Kết thúc thao tác ghi chú: thành một bước hoàn tác nếu có đổi. Còn đang gõ hay đang kéo thì chưa.
    fn finish(&mut self) {
        if self.typing.is_some() || self.drag.is_some() {
            return;
        }
        if let Some(before) = self.before.take() {
            if before.notes != self.current.notes {
                self.remember(before);
            }
        }
    }

    /// Chốt dòng chữ đang gõ (bỏ nếu rỗng) và thao tác đang dở.
    fn settle(&mut self) {
        self.drag = None;
        if let Some(i) = self.typing.take() {
            if self.current.notes.get(i).is_some_and(Note::is_empty) {
                self.current.notes.remove(i);
                self.refresh();
            }
        }
        self.finish();
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.drag = None;
        self.selected = None;
        let (w, h) = self.dims();
        match mode {
            Mode::View | Mode::Note(_) => {}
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

    /// Ghi chú mà màu / cỡ đang đổi sẽ áp vào: dòng đang gõ, hình đang vẽ, hoặc ghi chú đang chọn.
    fn target(&self) -> Option<usize> {
        let drawing = match self.drag {
            Some(Drag::Draw { idx, .. }) => Some(idx),
            _ => None,
        };
        self.typing.or(drawing).or(self.selected).filter(|&i| i < self.current.notes.len())
    }

    /// Ô cỡ đang chỉnh thứ gì; `None` khi không có gì để chỉnh cỡ.
    pub fn size_kind(&self) -> Option<SizeKind> {
        if !matches!(self.mode, Mode::View | Mode::Note(_)) {
            return None;
        }
        if let Some(i) = self.target() {
            return match self.current.notes[i].shape {
                Shape::Text { .. } | Shape::Number { .. } => Some(SizeKind::Text),
                Shape::Blur(..) | Shape::Image { .. } => None,
                _ => Some(SizeKind::Stroke),
            };
        }
        match self.mode {
            Mode::Note(Tool::Text | Tool::Number) => Some(SizeKind::Text),
            Mode::Note(Tool::Eraser) => (!self.erase_whole).then_some(SizeKind::Eraser),
            Mode::Note(Tool::Blur) => None,
            _ => Some(SizeKind::Stroke),
        }
    }

    /// Cỡ đang hiện trong ô (px).
    pub fn size(&self) -> Option<u16> {
        let kind = self.size_kind()?;
        if let Some(i) = self.target() {
            return Some(self.current.notes[i].size);
        }
        Some(match kind {
            SizeKind::Stroke => self.stroke,
            SizeKind::Text => self.text_size,
            SizeKind::Eraser => self.eraser,
        })
    }

    fn set_size(&mut self, value: u16) {
        let Some(kind) = self.size_kind() else { return };
        let (min, max) = kind.limits();
        let value = value.max(min).min(max);
        match kind {
            SizeKind::Stroke => self.stroke = value,
            SizeKind::Text => self.text_size = value,
            SizeKind::Eraser => self.eraser = value,
        }
        if let Some(t) = self.target() {
            self.begin();
            self.current.notes[t].size = value;
            self.restyle(t);
            self.refresh();
            self.finish();
        }
    }

    fn step_size(&mut self, direction: i8) {
        let Some(now) = self.size() else { return };
        let step = match now {
            0..=9 => 1,
            10..=39 => 2,
            _ => 4,
        };
        self.set_size(if direction > 0 { now.saturating_add(step) } else { now.saturating_sub(step) });
    }

    /// Áp số đang gõ trong ô cỡ (nếu có).
    fn apply_entry(&mut self) {
        if let Some(v) = self.entry.take().and_then(|t| t.parse::<u16>().ok()) {
            self.set_size(v);
        }
    }

    /// Vẽ lại mặt nạ chữ / số của ghi chú `i` (sau khi đổi chữ hoặc cỡ).
    fn restyle(&mut self, i: usize) {
        let Some(note) = self.current.notes.get(i) else { return };
        let size = note.size;
        let new = match &note.shape {
            Shape::Text { text, .. } => Some(cover_of(&self.raster, text, f32::from(size))),
            Shape::Number { n, .. } => Some(cover_of(&self.raster, &n.to_string(), number_radius(size) * 1.3)),
            _ => None,
        };
        if let (Some(new), Some(note)) = (new, self.current.notes.get_mut(i)) {
            if let Shape::Text { cover, .. } | Shape::Number { cover, .. } = &mut note.shape {
                *cover = new;
            }
        }
    }

    fn delete_selected(&mut self) {
        if let Some(i) = self.selected.take() {
            if i < self.current.notes.len() {
                self.begin();
                self.current.notes.remove(i);
                self.refresh();
                self.finish();
            }
        }
    }

    /// Đặt một ảnh (logo, watermark) vào giữa, thu lại cho không quá 40% ảnh, và chọn sẵn nó.
    pub fn place_image(&mut self, img: Picture) {
        self.settle();
        self.set_mode(Mode::View);
        let (w, h) = (self.current.base.w as f32, self.current.base.h as f32);
        let k = (0.4 * w / img.w as f32).min(0.4 * h / img.h as f32).min(1.0);
        let (iw, ih) = ((img.w as f32 * k).max(1.0), (img.h as f32 * k).max(1.0));
        let a = (((w - iw) / 2.0).round(), ((h - ih) / 2.0).round());
        self.begin();
        let shape = Shape::Image { a, b: (a.0 + iw, a.1 + ih), img: Rc::new(img), opacity: 100 };
        self.current.notes.push(Note::new(shape, 0, 1));
        self.selected = Some(self.current.notes.len() - 1);
        self.refresh();
        self.finish();
        self.prepare();
    }

    /// Độ mờ của ảnh chèn đang chọn.
    pub fn opacity(&self) -> Option<u8> {
        match self.current.notes.get(self.selected?)?.shape {
            Shape::Image { opacity, .. } => Some(opacity),
            _ => None,
        }
    }

    /// Gõ một ký tự vào dòng chữ đang soạn.
    pub fn type_char(&mut self, c: char) {
        let Some(i) = self.typing else { return };
        if c.is_control() {
            return;
        }
        if let Some(Shape::Text { text, .. }) = self.current.notes.get_mut(i).map(|n| &mut n.shape) {
            if text.chars().count() < 200 {
                text.push(c);
            }
        }
        self.restyle(i);
        self.refresh();
    }

    fn restore(&mut self, snap: Snap, to_redo: bool) {
        let dims = self.dims();
        let old = std::mem::replace(&mut self.current, snap);
        if to_redo {
            self.redo.push(old);
        } else {
            self.undo.push(old);
        }
        if !matches!(self.mode, Mode::Note(_)) {
            self.set_mode(Mode::View);
        }
        self.drag = None;
        self.selected = None;
        self.before = None;
        self.refresh();
        if dims != self.dims() {
            self.view.reset();
        }
    }

    pub fn command(&mut self, cmd: Cmd) -> Option<Effect> {
        if cmd != Cmd::SizeField {
            self.entry = None;
        }
        // Màu và cỡ đổi được giữa lúc gõ chữ hay đang kéo; mọi lệnh khác chốt thao tác đang dở trước.
        if !matches!(cmd, Cmd::Color(_) | Cmd::Size(_) | Cmd::SizeStep(_) | Cmd::SizeField) {
            self.settle();
        }
        let effect = self.run(cmd);
        self.prepare();
        effect
    }

    fn run(&mut self, cmd: Cmd) -> Option<Effect> {
        match cmd {
            Cmd::Crop => self.set_mode(if self.mode == Mode::Crop { Mode::View } else { Mode::Crop }),
            Cmd::Resize => self.set_mode(if self.mode == Mode::Resize { Mode::View } else { Mode::Resize }),
            Cmd::Cancel => self.set_mode(Mode::View),
            Cmd::Select => {
                if self.mode != Mode::View {
                    self.set_mode(Mode::View);
                }
            }
            Cmd::Tool(tool) => self.set_mode(if self.mode == Mode::Note(tool) { Mode::View } else { Mode::Note(tool) }),
            Cmd::Color(i) => {
                self.color = i.min(PALETTE.len() as u8 - 1);
                if let Some(t) = self.target() {
                    self.begin();
                    self.current.notes[t].color = self.color;
                    self.refresh();
                    self.finish();
                }
            }
            Cmd::Size(v) => self.set_size(v),
            Cmd::SizeStep(d) => self.step_size(d),
            Cmd::SizeField => {
                if self.size_kind().is_some() {
                    self.entry = Some(String::new());
                }
            }
            Cmd::EraseWhole(whole) => self.erase_whole = whole,
            Cmd::ClearAll => {
                if !self.current.notes.is_empty() {
                    self.begin();
                    self.current.notes.clear();
                    self.selected = None;
                    self.refresh();
                    self.finish();
                }
            }
            Cmd::Opacity(d) => {
                if let (Some(i), Some(now)) = (self.selected, self.opacity()) {
                    let next = (i16::from(now) + i16::from(d) * 10).max(10).min(100) as u8;
                    self.begin();
                    if let Shape::Image { opacity, .. } = &mut self.current.notes[i].shape {
                        *opacity = next;
                    }
                    self.refresh();
                    self.finish();
                }
            }
            Cmd::Insert => return Some(Effect::PickImage),
            Cmd::Delete => self.delete_selected(),
            Cmd::RotateLeft | Cmd::RotateRight | Cmd::FlipHorizontal | Cmd::FlipVertical => {
                self.set_mode(Mode::View);
                self.prepare();
                let p = self.picture();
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
                    self.restore(previous, true);
                }
            }
            Cmd::Redo => {
                if let Some(next) = self.redo.pop() {
                    self.restore(next, false);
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
        if self.entry.is_some() {
            match key {
                Key::Digit(d) => {
                    if let Some(t) = &mut self.entry {
                        if t.len() < 3 {
                            t.push(char::from(b'0' + d.min(9)));
                        }
                    }
                    return None;
                }
                Key::Backspace => {
                    if let Some(t) = &mut self.entry {
                        t.pop();
                    }
                    return None;
                }
                Key::Enter => {
                    self.apply_entry();
                    self.prepare();
                    return None;
                }
                Key::Escape => {
                    self.entry = None;
                    return None;
                }
                _ => self.apply_entry(),
            }
        }
        if matches!(key, Key::Up | Key::Down) {
            self.step_size(if key == Key::Up { 1 } else { -1 });
            self.prepare();
            return None;
        }
        if let Some(i) = self.typing {
            // Đang gõ chữ: chỉ Enter / Esc (chốt) và Backspace là phím điều khiển.
            match key {
                Key::Enter | Key::Escape => self.settle(),
                Key::Backspace => {
                    if let Some(Shape::Text { text, .. }) = self.current.notes.get_mut(i).map(|n| &mut n.shape) {
                        text.pop();
                    }
                    self.restyle(i);
                    self.refresh();
                }
                _ => {}
            }
            self.prepare();
            return None;
        }
        match (key, self.mode) {
            (Key::Escape, Mode::View) if self.selected.is_some() => self.selected = None,
            (Key::Escape, Mode::View) => return Some(Effect::Close),
            (Key::Escape, _) => {
                self.settle();
                self.set_mode(Mode::View);
            }
            (Key::Delete, Mode::View) => self.delete_selected(),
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
        self.prepare();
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
            self.prepare();
            let next = self.picture().resized(w, h);
            self.push(next);
        }
        self.set_mode(Mode::View);
    }

    fn apply_crop(&mut self) {
        let (l, t, r, b) = self.sel;
        let (x, y) = (l.round() as u32, t.round() as u32);
        let (w, h) = ((r.round() as u32).saturating_sub(x), (b.round() as u32).saturating_sub(y));
        if w > 0 && h > 0 && (w, h) != self.dims() {
            self.prepare();
            let next = self.picture().crop(x, y, w, h);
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

    /// Bắt đầu kéo ở điểm ảnh `p`; `reach`: bán kính bắt mép / núm / ghi chú (điểm ảnh).
    pub fn drag_start(&mut self, p: (f32, f32), reach: f32) {
        self.apply_entry();
        match self.mode {
            Mode::Crop => self.crop_start(p, reach),
            Mode::View => self.select_start(p, reach),
            Mode::Note(Tool::Eraser) => {
                self.settle();
                self.begin();
                self.drag = Some(Drag::Erase { last: p, reach });
                self.erase(p, p, reach);
            }
            Mode::Note(tool) => self.note_start(tool, p),
            Mode::Resize => {}
        }
    }

    fn select_start(&mut self, p: (f32, f32), reach: f32) {
        let near = |q: (f32, f32)| (q.0 - p.0).hypot(q.1 - p.1) <= reach;
        // Núm của ghi chú đang chọn được ưu tiên hơn ghi chú nằm dưới con trỏ.
        if let Some(idx) = self.selected.filter(|&i| i < self.current.notes.len()) {
            let note = self.current.notes[idx].clone();
            let h = handles_of(&note, reach);
            let drag = if let Some(ends) = h.ends {
                ends.iter().position(|&e| near(e)).map(|which| Drag::End { idx, which, from: note.straightened() })
            } else if h.rotate.is_some_and(|(knob, _)| near(knob)) {
                Some(Drag::Spin { idx, from: note.clone() })
            } else {
                h.corners.and_then(|c| c.iter().position(|&q| near(q))).map(|i| Drag::Corner { idx, side: CORNERS[i], grab: note.to_local(p), from: note.clone() })
            };
            if drag.is_some() {
                self.begin();
                self.drag = drag;
                return;
            }
        }
        match self.current.notes.iter().rposition(|n| n.hit(p, reach)) {
            Some(i) => {
                self.selected = Some(i);
                self.begin();
                self.drag = Some(Drag::Shift { grab: p, idx: i, from: self.current.notes[i].clone() });
            }
            None => self.selected = None,
        }
    }

    /// Tẩy dọc đoạn `a`–`b`.
    fn erase(&mut self, a: (f32, f32), b: (f32, f32), reach: f32) {
        let mut changed = false;
        if self.erase_whole {
            let steps = ((b.0 - a.0).hypot(b.1 - a.1) / reach.max(1.0)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f32 / steps as f32;
                let q = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                if let Some(i) = self.current.notes.iter().rposition(|n| n.hit(q, reach)) {
                    self.current.notes.remove(i);
                    changed = true;
                }
            }
        } else {
            let r = f32::from(self.eraser) / 2.0;
            let (l, t, rr, bb) = (a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r);
            // Nhãn số không tẩy dở được: chạm là bỏ cả nhãn, số đó được dùng lại.
            let before = self.current.notes.len();
            self.current.notes.retain(|n| !(matches!(n.shape, Shape::Number { .. }) && dist_to_segment(n.centre(), a, b) <= r + number_radius(n.size)));
            changed |= self.current.notes.len() != before;
            for note in self.current.notes.iter_mut().filter(|n| !matches!(n.shape, Shape::Number { .. })) {
                let n = note.bounds();
                if n.0 <= rr && n.2 >= l && n.1 <= bb && n.3 >= t {
                    let hole = Hole { a: note.to_local(a), b: note.to_local(b), r };
                    note.holes.push(hole);
                    changed = true;
                }
            }
        }
        if changed {
            self.refresh();
        }
    }

    fn note_start(&mut self, tool: Tool, p: (f32, f32)) {
        self.settle();
        let p = self.inside(p);
        let size = if matches!(tool, Tool::Text | Tool::Number) { self.text_size } else { self.stroke };
        let shape = match tool {
            Tool::Pen => Shape::Pen(vec![p]),
            Tool::Arrow => Shape::Arrow(p, p),
            Tool::Rect => Shape::Rect(p, p),
            Tool::Ellipse => Shape::Ellipse(p, p),
            Tool::Highlight => Shape::Highlight(p, p),
            Tool::Blur => Shape::Blur(p, p),
            Tool::Text => Shape::Text { at: p, text: String::new(), cover: cover_of(&self.raster, "", 1.0) },
            Tool::Number => {
                let n = next_number(&self.current.notes);
                Shape::Number { at: p, n, cover: cover_of(&self.raster, &n.to_string(), number_radius(size) * 1.3) }
            }
            Tool::Eraser => return,
        };
        self.begin();
        self.current.notes.push(Note::new(shape, self.color, size));
        let idx = self.current.notes.len() - 1;
        if tool == Tool::Text {
            self.typing = Some(idx);
        }
        self.drag = Some(Drag::Draw { idx, start: p });
        self.refresh();
    }

    fn crop_start(&mut self, p: (f32, f32), reach: f32) {
        let (l, t, r, b) = self.sel;
        let near = |v: f32, edge: f32| (v - edge).abs() <= reach;
        let within = |v: f32, a: f32, z: f32| v >= a - reach && v <= z + reach;
        let x = if near(p.0, l) && within(p.1, t, b) { -1 } else if near(p.0, r) && within(p.1, t, b) { 1 } else { 0 };
        let y = if near(p.1, t) && within(p.0, l, r) { -1 } else if near(p.1, b) && within(p.0, l, r) { 1 } else { 0 };
        let whole = (l, t, r, b) == (0.0, 0.0, self.current.base.w as f32, self.current.base.h as f32);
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

    /// Thay ghi chú `idx` trong lúc kéo.
    fn put(&mut self, idx: usize, note: Note) {
        if let Some(slot) = self.current.notes.get_mut(idx) {
            *slot = note;
            self.refresh();
        }
    }

    pub fn drag_to(&mut self, p: (f32, f32)) {
        let Some(drag) = self.drag.clone() else { return };
        let (w, h) = (self.current.base.w as f32, self.current.base.h as f32);
        let q = self.inside(p);
        let shift = self.shift;
        match drag {
            Drag::Draw { idx, start } => {
                let Some(note) = self.current.notes.get_mut(idx) else { return };
                match &mut note.shape {
                    Shape::Pen(points) => {
                        if shift {
                            *points = vec![start, snap45(start, q)];
                        } else if points.last().is_none_or(|l| (l.0 - q.0).hypot(l.1 - q.1) >= 1.5) {
                            points.push(q);
                        }
                    }
                    Shape::Arrow(_, b) | Shape::Highlight(_, b) => *b = if shift { snap45(start, q) } else { q },
                    Shape::Rect(_, b) | Shape::Ellipse(_, b) | Shape::Blur(_, b) => *b = if shift { square(start, q) } else { q },
                    Shape::Text { at, .. } | Shape::Number { at, .. } => *at = q,
                    Shape::Image { .. } => {}
                }
                self.refresh();
            }
            Drag::Shift { grab, idx, from } => self.put(idx, from.shifted(p.0 - grab.0, p.1 - grab.1)),
            Drag::Corner { idx, side, grab, from } => {
                let local = from.to_local(p);
                let next = from.resized(side.0, side.1, (local.0 - grab.0, local.1 - grab.1), shift);
                self.put(idx, next);
                self.restyle(idx);
            }
            Drag::End { idx, which, from } => {
                let Some((a, b)) = from.ends() else { return };
                let other = if which == 0 { b } else { a };
                let moved = if shift { snap45(other, p) } else { p };
                let (a, b) = if which == 0 { (moved, b) } else { (a, moved) };
                let mut next = from.clone();
                if let Shape::Arrow(x, y) | Shape::Highlight(x, y) = &mut next.shape {
                    *x = a;
                    *y = b;
                }
                self.put(idx, next);
            }
            Drag::Spin { idx, from } => {
                let c = from.centre();
                let mut angle = (p.1 - c.1).atan2(p.0 - c.0) + std::f32::consts::FRAC_PI_2;
                let step = 15f32.to_radians();
                if shift {
                    angle = (angle / step).round() * step;
                }
                if angle.sin().abs() < 3f32.to_radians() && angle.cos() > 0.0 {
                    // Gần thẳng đứng thì hít về đúng 0.
                    angle = 0.0;
                }
                let mut next = from.clone();
                next.angle = angle;
                self.put(idx, next);
            }
            Drag::Erase { last, reach } => {
                self.drag = Some(Drag::Erase { last: p, reach });
                self.erase(last, p, reach);
            }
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
        let (w, h) = (self.current.base.w as f32, self.current.base.h as f32);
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
        match self.drag.take() {
            Some(Drag::New { .. }) if self.sel.2 - self.sel.0 < 1.0 || self.sel.3 - self.sel.1 < 1.0 => {
                // Bấm một cái không kéo: về cả ảnh.
                let (w, h) = self.dims();
                self.sel = (0.0, 0.0, w as f32, h as f32);
            }
            Some(Drag::Draw { idx, .. }) => {
                // Bấm một cái không kéo thì không đặt gì (chữ đang gõ thì giữ).
                if self.typing.is_none() && self.current.notes.get(idx).is_some_and(Note::is_empty) {
                    self.current.notes.remove(idx);
                    self.refresh();
                }
            }
            _ => {}
        }
        self.finish();
        self.prepare();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

/// Cao (DIP) của hàng công cụ và hàng ghi chú; ảnh nằm dưới.
pub const TOOLBAR_H: f32 = 58.0;
pub const OPTIONS_H: f32 = 44.0;
/// Bề ngang nhỏ nhất của cửa sổ (DIP) mà mọi nút vẫn vừa.
pub const MIN_WIDTH: f32 = 960.0;
/// Nút công cụ chưa bật chỉ có icon (rê chuột thì hiện tên).
pub const ICON_BUTTON_W: f32 = 30.0;

#[derive(Clone, Debug)]
pub struct Button {
    pub cmd: Cmd,
    pub label: String,
    /// Thân SVG Lucide.
    pub icon: Option<&'static str>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub enabled: bool,
    pub active: bool,
    /// Nút hành động chính (tô màu nhấn).
    pub accent: bool,
    /// Nút chọn màu: màu RGB của nó (không có chữ).
    pub swatch: Option<u32>,
    /// Thuộc cụm đang mở: công cụ đang bật (nút đầu tiên của cụm) và tuỳ chọn của nó.
    pub group: bool,
    /// Các nút liền nhau cùng số (khác 0) chung một nền, như một ô nhiều nấc.
    pub segment: u8,
    /// Vạch ngăn phía trước nút.
    pub divider: bool,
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
const ICON_SELECT: &str = r#"<path d="M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z"/>"#;
const ICON_PEN: &str = r#"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>"#;
const ICON_ARROW: &str = r#"<path d="M7 7h10v10"/><path d="M7 17 17 7"/>"#;
const ICON_RECT: &str = r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"#;
const ICON_ELLIPSE: &str = r#"<circle cx="12" cy="12" r="10"/>"#;
const ICON_HIGHLIGHT: &str = r#"<path d="m9 11-6 6v3h9l3-3"/><path d="m22 12-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4"/>"#;
const ICON_TEXT: &str = r#"<path d="M12 4v16"/><path d="M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2"/><path d="M9 20h6"/>"#;
const ICON_NUMBER: &str = r#"<circle cx="12" cy="12" r="10"/><path d="m10 9 2-1.5V16"/>"#;
const ICON_BLUR: &str = r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18"/><path d="M3 15h18"/><path d="M9 3v18"/><path d="M15 3v18"/>"#;
const ICON_ERASER: &str = r#"<path d="M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21"/><path d="m5.082 11.09 8.828 8.828"/>"#;
const ICON_IMAGE: &str = r#"<path d="M16 5h6"/><path d="M19 2v6"/><path d="M21 11.5V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h7.5"/><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/><circle cx="9" cy="9" r="2"/>"#;

/// Một nút của hàng tuỳ chọn; `gap` là khoảng trống thêm phía trước.
struct Opt {
    cmd: Cmd,
    label: String,
    w: f32,
    active: bool,
    accent: bool,
    icon: Option<&'static str>,
    swatch: Option<u32>,
    gap: f32,
    group: bool,
    segment: u8,
    divider: bool,
}

fn opt(cmd: Cmd, label: &str, w: f32) -> Opt {
    Opt { cmd, label: label.to_owned(), w, active: false, accent: false, icon: None, swatch: None, gap: 0.0, group: false, segment: 0, divider: false }
}

/// Khoảng cách giữa hai nút là 4; `JOIN` kéo sát lại cho các nấc cùng một ô, `SPLIT` chừa chỗ cho vạch ngăn.
const JOIN: f32 = -4.0;
const SPLIT: f32 = 9.0;

/// Hàng ghi chú: các công cụ; công cụ đang bật cùng tuỳ chọn của nó thành một cụm mở ngang tại chỗ.
fn tool_row(e: &Editor) -> Vec<Opt> {
    let tools: [(Cmd, &str, &'static str, f32); 10] = [
        (Cmd::Select, "Chọn", ICON_SELECT, 62.0),
        (Cmd::Tool(Tool::Pen), "Bút", ICON_PEN, 54.0),
        (Cmd::Tool(Tool::Arrow), "Mũi tên", ICON_ARROW, 78.0),
        (Cmd::Tool(Tool::Rect), "Khung", ICON_RECT, 68.0),
        (Cmd::Tool(Tool::Ellipse), "Elip", ICON_ELLIPSE, 58.0),
        (Cmd::Tool(Tool::Highlight), "Tô sáng", ICON_HIGHLIGHT, 78.0),
        (Cmd::Tool(Tool::Text), "Chữ", ICON_TEXT, 54.0),
        (Cmd::Tool(Tool::Number), "Số", ICON_NUMBER, 50.0),
        (Cmd::Tool(Tool::Blur), "Che", ICON_BLUR, 54.0),
        (Cmd::Tool(Tool::Eraser), "Tẩy", ICON_ERASER, 54.0),
    ];
    let mut row: Vec<Opt> = Vec::new();
    // Khoảng trống thêm trước nút kế tiếp: cụm đang mở đứng tách khỏi các công cụ khác.
    let mut gap = 0.0;
    for (cmd, label, icon, wide) in tools {
        let active = match cmd {
            Cmd::Tool(t) => e.mode == Mode::Note(t),
            _ => e.mode == Mode::View,
        };
        if active && !row.is_empty() {
            gap = 6.0;
        }
        row.push(Opt { icon: Some(icon), active, accent: active, group: active, gap, ..opt(cmd, label, if active { wide } else { ICON_BUTTON_W }) });
        gap = 0.0;
        if active {
            row.extend(details(e).into_iter().map(|o| Opt { group: true, ..o }));
            gap = 8.0;
        }
    }
    row.push(Opt { icon: Some(ICON_IMAGE), gap: gap + 6.0, divider: true, ..opt(Cmd::Insert, "Chèn ảnh", ICON_BUTTON_W) });
    row
}

/// Tuỳ chọn của công cụ đang bật, hoặc của ghi chú đang chọn: màu · cỡ · xoá, mỗi nhóm cách nhau một vạch.
fn details(e: &Editor) -> Vec<Opt> {
    if e.mode == Mode::View && e.selected.is_none() {
        return Vec::new();
    }
    let mut row = Vec::new();
    let target = e.target().map(|i| &e.current.notes[i]);
    let erasing = e.mode == Mode::Note(Tool::Eraser);
    if erasing {
        row.push(Opt { gap: SPLIT, divider: true, segment: 3, active: e.erase_whole, ..opt(Cmd::EraseWhole(true), "Cả hình", 62.0) });
        row.push(Opt { gap: JOIN, segment: 3, active: !e.erase_whole, ..opt(Cmd::EraseWhole(false), "Theo nét", 68.0) });
    } else if let Some(opacity) = e.opacity() {
        row.push(Opt { gap: SPLIT, divider: true, segment: 4, ..opt(Cmd::Opacity(-1), "Mờ hơn", 60.0) });
        row.push(Opt { gap: JOIN, segment: 4, ..opt(Cmd::Opacity(0), &format!("{opacity}%"), 46.0) });
        row.push(Opt { gap: JOIN, segment: 4, ..opt(Cmd::Opacity(1), "Rõ hơn", 60.0) });
    } else if e.mode != Mode::Note(Tool::Blur) && !target.is_some_and(|n| matches!(n.shape, Shape::Blur(..))) {
        let current = target.map_or(e.color, |n| n.color);
        for (i, rgb) in PALETTE.iter().enumerate() {
            let first = i == 0;
            row.push(Opt { swatch: Some(*rgb), gap: if first { SPLIT } else { -3.0 }, divider: first, active: usize::from(current) == i, ..opt(Cmd::Color(i as u8), "", 22.0) });
        }
    }
    if let (Some(kind), Some(size)) = (e.size_kind(), e.size()) {
        let label = e.entry.as_ref().map_or_else(|| format!("{size} px"), |t| format!("{t}| px"));
        row.push(Opt { gap: SPLIT, divider: true, segment: 1, ..opt(Cmd::SizeStep(-1), "−", 20.0) });
        row.push(Opt { gap: JOIN, segment: 1, active: e.entry.is_some(), ..opt(Cmd::SizeField, &label, 50.0) });
        row.push(Opt { gap: JOIN, segment: 1, ..opt(Cmd::SizeStep(1), "+", 20.0) });
        for (i, preset) in kind.presets().into_iter().enumerate() {
            row.push(Opt { gap: if i == 0 { 2.0 } else { JOIN }, segment: 2, active: size == preset, ..opt(Cmd::Size(preset), &format!("{preset}px"), 36.0) });
        }
    }
    if erasing {
        row.push(Opt { gap: SPLIT, divider: true, ..opt(Cmd::ClearAll, "Xoá hết", 60.0) });
    } else if e.selected.is_some() {
        row.push(Opt { gap: SPLIT, divider: true, ..opt(Cmd::Delete, "Xoá", 38.0) });
    }
    row
}
/// Mọi nút của cửa sổ rộng `width` DIP: hàng công cụ, rồi hàng ghi chú / tuỳ chọn theo chế độ.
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
        swatch: None,
        group: false,
        segment: 0,
        divider: false,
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

    let row: Vec<Opt> = match e.mode {
        Mode::View | Mode::Note(_) => tool_row(e),
        Mode::Crop => {
            let ratio = |r, label: &str, w| Opt { active: e.ratio == r, ..opt(Cmd::Ratio(r), label, w) };
            vec![
                ratio(Ratio::Free, "Tự do", 64.0),
                ratio(Ratio::Square, "1:1", 48.0),
                ratio(Ratio::Classic, "4:3", 48.0),
                ratio(Ratio::Wide, "16:9", 52.0),
                Opt { accent: true, ..opt(Cmd::ApplyCrop, "Cắt (Enter)", 100.0) },
                opt(Cmd::Cancel, "Huỷ (Esc)", 88.0),
            ]
        }
        Mode::Resize => {
            let field = |i: u8, name: &str| Opt { active: e.focus == usize::from(i), ..opt(Cmd::Field(i), &format!("{name} {}", e.fields[usize::from(i)]), 92.0) };
            vec![
                field(0, "Rộng"),
                field(1, "Cao"),
                opt(Cmd::Percent(25), "25%", 44.0),
                opt(Cmd::Percent(50), "50%", 44.0),
                opt(Cmd::Percent(75), "75%", 44.0),
                opt(Cmd::Preset(0), "854", 44.0),
                opt(Cmd::Preset(1), "1366", 48.0),
                opt(Cmd::Preset(2), "1920", 48.0),
                Opt { accent: true, ..opt(Cmd::ApplyResize, "Áp dụng", 76.0) },
                opt(Cmd::Cancel, "Huỷ", 48.0),
            ]
        }
    };
    let mut x = 8.0;
    for o in row {
        x += o.gap;
        out.push(Button {
            cmd: o.cmd,
            label: o.label,
            icon: o.icon,
            x,
            y: TOOLBAR_H + 7.0,
            w: o.w,
            h: 30.0,
            enabled: true,
            active: o.active,
            accent: o.accent,
            swatch: o.swatch,
            group: o.group,
            segment: o.segment,
            divider: o.divider,
        });
        x += o.w + 4.0;
    }
    out
}
/// Khung hình chuyển động giữa hai cách xếp nút (`t` 0..1): công cụ trượt tới chỗ mới, cụm đang mở nở ra từ
/// công cụ của nó. Trả thêm mép trái / phải của khung cụm; nút trong cụm nằm ngoài mép phải thì chưa hiện.
pub fn tween(from: &[Button], to: &[Button], t: f32) -> (Vec<Button>, Option<(f32, f32)>) {
    const PAD: f32 = 4.0;
    let rest = 1.0 - t.max(0.0).min(1.0);
    let e = 1.0 - rest * rest * rest;
    let mix = |a: f32, b: f32| a + (b - a) * e;
    let old = |cmd: Cmd| from.iter().find(|b| b.cmd == cmd);
    let mut out: Vec<Button> = to
        .iter()
        .map(|b| {
            let mut b = b.clone();
            if let Some(a) = old(b.cmd) {
                b.x = mix(a.x, b.x);
                b.w = mix(a.w, b.w);
            }
            b
        })
        .collect();
    let Some(at) = to.iter().position(|b| b.group) else { return (out, None) };
    let end = |list: &[Button]| list.iter().filter(|b| b.group).map(|b| b.x + b.w).fold(0.0, f32::max);
    let (head, now) = (&to[at], out[at].clone());
    let full = end(to) - (head.x + head.w);
    // Cụm đã mở sẵn trên cùng công cụ (vd. vừa chọn thêm ghi chú) thì nở tiếp từ bề rộng cũ.
    let was = match from.iter().find(|b| b.group) {
        Some(a) if a.cmd == head.cmd => end(from) - (a.x + a.w),
        _ => 0.0,
    };
    let right = now.x + now.w;
    for (b, target) in out.iter_mut().zip(to).skip(at + 1) {
        if target.group {
            b.x = right + (target.x - (head.x + head.w));
            b.w = target.w;
        }
    }
    (out, Some((now.x - PAD, right + mix(was, full) + PAD)))
}

/// Icon cửa sổ Chỉnh ảnh: khung cắt trắng (như ô trên dashboard) trên nền xanh bo góc.
pub fn window_icon(side: u32) -> Picture {
    let s = side.max(16);
    let radius = s as f32 * 0.22;
    let mut px = Vec::with_capacity((s * s * 4) as usize);
    for y in 0..s {
        for x in 0..s {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (radius - fx).max(fx - (s as f32 - radius)).max(0.0);
            let dy = (radius - fy).max(fy - (s as f32 - radius)).max(0.0);
            let a = (radius + 0.5 - dx.hypot(dy)).max(0.0).min(1.0);
            px.extend_from_slice(&[0xFF, 0x84, 0x0A, (a * 255.0) as u8]);
        }
    }
    let base = Picture { w: s, h: s, px };
    // Lưới 24×24 của Lucide, chừa lề.
    let k = s as f32 * 0.72 / 24.0;
    let off = s as f32 * 0.14;
    let at = |x: f32, y: f32| (off + x * k, off + y * k);
    let stroke = ((2.2 * k).round() as u16).max(2);
    let lines = [[at(6.0, 2.0), at(6.0, 16.0), at(8.0, 18.0), at(22.0, 18.0)], [at(18.0, 22.0), at(18.0, 8.0), at(16.0, 6.0), at(2.0, 6.0)]];
    let notes: Vec<Note> = lines.iter().map(|l| Note::new(Shape::Pen(l.to_vec()), 4, stroke)).collect();
    compose(&base, &notes)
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

//! Ghi chú trên ảnh (thuần): bút, mũi tên, khung, tô sáng, chữ, số thứ tự, che, ảnh chèn. Mỗi ghi chú là một
//! vật riêng (chọn, dời, đổi cỡ, xoay, tẩy được) và chỉ được vẽ vào điểm ảnh khi xuất; `compose` làm việc đó
//! bằng CPU để ảnh copy / lưu giống hệt ảnh đang xem. Chữ do cửa sổ vẽ ra mặt nạ độ phủ (`Coverage`) vì cần
//! font thật.
//!
//! Toạ độ: hình được giữ trong hệ "chưa xoay"; `angle` xoay nó quanh tâm khung của nó khi vẽ.

use std::rc::Rc;

use crate::image_edit::Picture;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Arrow,
    Rect,
    Ellipse,
    Highlight,
    Text,
    Number,
    Blur,
    Eraser,
}

/// 6 màu cố định (RGB).
pub const PALETTE: [u32; 6] = [0xFF3B30, 0xFFD60A, 0x30D158, 0x0A84FF, 0xFFFFFF, 0x000000];

pub type Pt = (f32, f32);
/// Trái, trên, phải, dưới.
pub type Frame = (f32, f32, f32, f32);

/// Mặt nạ độ phủ của một dòng chữ (0..255 mỗi điểm), từ trên xuống.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coverage {
    pub w: u32,
    pub h: u32,
    pub a: Vec<u8>,
}

/// Vẽ `text` cao `px` điểm ảnh ra mặt nạ.
pub type Rasterizer = Box<dyn Fn(&str, f32) -> Option<Coverage>>;

#[derive(Clone, PartialEq)]
pub enum Shape {
    Pen(Vec<Pt>),
    Arrow(Pt, Pt),
    Rect(Pt, Pt),
    Ellipse(Pt, Pt),
    Highlight(Pt, Pt),
    /// `at` = góc trên trái.
    Text { at: Pt, text: String, cover: Rc<Coverage> },
    /// `at` = tâm vòng tròn.
    Number { at: Pt, n: u32, cover: Rc<Coverage> },
    Blur(Pt, Pt),
    /// Ảnh chèn (logo, watermark); `opacity` 10..=100 phần trăm.
    Image { a: Pt, b: Pt, img: Rc<Picture>, opacity: u8 },
}

/// Một vệt tẩy: đoạn thẳng bán kính `r`, trong hệ chưa xoay của ghi chú.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub a: Pt,
    pub b: Pt,
    pub r: f32,
}

#[derive(Clone, PartialEq)]
pub struct Note {
    pub shape: Shape,
    /// Chỉ số trong `PALETTE`.
    pub color: u8,
    /// Điểm ảnh: độ dày nét, hoặc cỡ chữ (chữ và số).
    pub size: u16,
    /// Radian, theo chiều kim đồng hồ trên màn hình.
    pub angle: f32,
    /// Phần đã tẩy.
    pub holes: Vec<Hole>,
}

/// Hệ số theo cỡ ảnh: ảnh lớn thì cỡ mặc định lớn theo, để nhìn vẫn rõ khi ảnh thu vừa cửa sổ.
pub fn unit(w: u32, h: u32) -> f32 {
    (w.max(h) as f32 / 1000.0).max(1.0)
}

pub fn number_radius(size: u16) -> f32 {
    f32::from(size) * 0.65
}

fn highlight_px(size: u16) -> f32 {
    f32::from(size) * 4.0 + 4.0
}

fn rgb(index: u8) -> (u8, u8, u8) {
    let c = PALETTE[usize::from(index).min(PALETTE.len() - 1)];
    ((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Mực dễ đọc trên nền màu `index` (đen trên màu sáng, trắng trên màu tối).
pub fn ink_on(index: u8) -> u8 {
    let (r, g, b) = rgb(index);
    let luma = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    if luma > 150.0 {
        5
    } else {
        4
    }
}

pub fn dist_to_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 <= f32::EPSILON { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).max(0.0).min(1.0) };
    let (cx, cy) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}

fn ordered(a: Pt, b: Pt) -> (Pt, Pt) {
    ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
}

pub fn rotate_about(p: Pt, centre: Pt, angle: f32) -> Pt {
    if angle == 0.0 {
        return p;
    }
    let (s, c) = angle.sin_cos();
    let (x, y) = (p.0 - centre.0, p.1 - centre.1);
    (centre.0 + x * c - y * s, centre.1 + x * s + y * c)
}

fn bounds_of(points: impl IntoIterator<Item = Pt>) -> Frame {
    let mut it = points.into_iter();
    let first = it.next().unwrap_or((0.0, 0.0));
    it.fold((first.0, first.1, first.0, first.1), |f, p| (f.0.min(p.0), f.1.min(p.1), f.2.max(p.0), f.3.max(p.1)))
}

fn corners(f: Frame) -> [Pt; 4] {
    [(f.0, f.1), (f.2, f.1), (f.2, f.3), (f.0, f.3)]
}

fn centre_of(f: Frame) -> Pt {
    ((f.0 + f.2) / 2.0, (f.1 + f.3) / 2.0)
}

impl Shape {
    fn map(&self, m: impl Fn(Pt) -> Pt) -> Shape {
        match self {
            Shape::Pen(points) => Shape::Pen(points.iter().map(|p| m(*p)).collect()),
            Shape::Arrow(a, b) => Shape::Arrow(m(*a), m(*b)),
            Shape::Rect(a, b) => Shape::Rect(m(*a), m(*b)),
            Shape::Ellipse(a, b) => Shape::Ellipse(m(*a), m(*b)),
            Shape::Highlight(a, b) => Shape::Highlight(m(*a), m(*b)),
            Shape::Text { at, text, cover } => Shape::Text { at: m(*at), text: text.clone(), cover: cover.clone() },
            Shape::Number { at, n, cover } => Shape::Number { at: m(*at), n: *n, cover: cover.clone() },
            Shape::Blur(a, b) => Shape::Blur(m(*a), m(*b)),
            Shape::Image { a, b, img, opacity } => Shape::Image { a: m(*a), b: m(*b), img: img.clone(), opacity: *opacity },
        }
    }
}

impl Note {
    pub fn new(shape: Shape, color: u8, size: u16) -> Self {
        Self { shape, color, size, angle: 0.0, holes: Vec::new() }
    }

    /// Đoạn thẳng có hai đầu kéo được (mũi tên, tô sáng).
    pub fn ends(&self) -> Option<(Pt, Pt)> {
        match self.shape {
            Shape::Arrow(a, b) | Shape::Highlight(a, b) => Some((a, b)),
            _ => None,
        }
    }

    /// Khung hình học (chưa tính độ dày nét), hệ chưa xoay.
    pub fn frame(&self) -> Frame {
        match &self.shape {
            Shape::Pen(points) => bounds_of(points.iter().copied()),
            Shape::Arrow(a, b) | Shape::Rect(a, b) | Shape::Ellipse(a, b) | Shape::Highlight(a, b) | Shape::Blur(a, b) | Shape::Image { a, b, .. } => {
                bounds_of([*a, *b])
            }
            Shape::Text { at, cover, .. } => (at.0, at.1, at.0 + cover.w as f32, at.1 + cover.h as f32),
            Shape::Number { at, .. } => {
                let r = number_radius(self.size);
                (at.0 - r, at.1 - r, at.0 + r, at.1 + r)
            }
        }
    }

    /// Độ dày nét thò ra ngoài khung hình học.
    pub fn pad(&self) -> f32 {
        match self.shape {
            Shape::Pen(_) | Shape::Arrow(..) | Shape::Rect(..) | Shape::Ellipse(..) => f32::from(self.size) / 2.0,
            Shape::Highlight(..) => highlight_px(self.size) / 2.0,
            _ => 0.0,
        }
    }

    pub fn centre(&self) -> Pt {
        centre_of(self.frame())
    }

    pub fn to_world(&self, p: Pt) -> Pt {
        rotate_about(p, self.centre(), self.angle)
    }

    pub fn to_local(&self, p: Pt) -> Pt {
        rotate_about(p, self.centre(), -self.angle)
    }

    /// Khung ngoài (đã tính độ dày nét), hệ chưa xoay.
    pub fn outline(&self) -> Frame {
        let (f, p) = (self.frame(), self.pad());
        (f.0 - p, f.1 - p, f.2 + p, f.3 + p)
    }

    /// Khung thẳng đứng bao cả ghi chú sau khi xoay, hệ ảnh.
    pub fn bounds(&self) -> Frame {
        // Đầu mũi tên xoè rộng hơn thân.
        let extra = if matches!(self.shape, Shape::Arrow(..)) { arrow_head(self.size) } else { 0.0 };
        let o = self.outline();
        let o = (o.0 - extra, o.1 - extra, o.2 + extra, o.3 + extra);
        bounds_of(corners(o).map(|p| self.to_world(p)))
    }

    /// Điểm `p` (hệ ảnh) có trúng ghi chú không; `reach` là độ rộng bắt thêm.
    pub fn hit(&self, p: Pt, reach: f32) -> bool {
        let q = self.to_local(p);
        if self.holes.iter().any(|h| dist_to_segment(q, h.a, h.b) <= h.r) {
            return false;
        }
        let near = |a: Pt, b: Pt, half: f32| dist_to_segment(q, a, b) <= half + reach;
        let half = self.pad();
        let (l, t, r, b) = self.outline();
        let in_box = q.0 >= l - reach && q.0 <= r + reach && q.1 >= t - reach && q.1 <= b + reach;
        match &self.shape {
            Shape::Pen(points) => match points.as_slice() {
                [] => false,
                [only] => near(*only, *only, half),
                many => many.windows(2).any(|w| near(w[0], w[1], half)),
            },
            Shape::Arrow(a, b) | Shape::Highlight(a, b) => near(*a, *b, half),
            _ => in_box,
        }
    }

    pub fn shifted(&self, dx: f32, dy: f32) -> Note {
        let m = |p: Pt| (p.0 + dx, p.1 + dy);
        Note {
            shape: self.shape.map(m),
            color: self.color,
            size: self.size,
            angle: self.angle,
            holes: self.holes.iter().map(|h| Hole { a: m(h.a), b: m(h.b), r: h.r }).collect(),
        }
    }

    /// Bỏ góc xoay bằng cách xoay thẳng các điểm (chỉ cho đoạn thẳng, để kéo hai đầu).
    pub fn straightened(&self) -> Note {
        let m = |p: Pt| self.to_world(p);
        Note {
            shape: self.shape.map(m),
            color: self.color,
            size: self.size,
            angle: 0.0,
            holes: self.holes.iter().map(|h| Hole { a: m(h.a), b: m(h.b), r: h.r }).collect(),
        }
    }

    /// Kéo góc (`sx`, `sy` = -1 trái/trên, 1 phải/dưới) đi `delta` (hệ chưa xoay); góc đối diện đứng yên.
    /// Chữ, số, ảnh luôn giữ tỉ lệ. Mặt nạ chữ do người gọi vẽ lại theo `size` mới.
    pub fn resized(&self, sx: f32, sy: f32, delta: Pt, keep_ratio: bool) -> Note {
        let f = self.frame();
        let (ow, oh) = (f.2 - f.0, f.3 - f.1);
        let anchor = (if sx > 0.0 { f.0 } else { f.2 }, if sy > 0.0 { f.1 } else { f.3 });
        let mut w = (ow + delta.0 * sx).max(4.0);
        let mut h = (oh + delta.1 * sy).max(4.0);
        let locked = keep_ratio || matches!(self.shape, Shape::Text { .. } | Shape::Number { .. } | Shape::Image { .. });
        // Nét thẳng tắp có một chiều bằng 0: chiều đó không phóng.
        let (flat_x, flat_y) = (ow < 0.5, oh < 0.5);
        if locked && !flat_x && !flat_y {
            let k = (w / ow).max(h / oh);
            w = ow * k;
            h = oh * k;
        }
        let kx = if flat_x { 1.0 } else { w / ow };
        let ky = if flat_y { 1.0 } else { h / oh };
        let m = |p: Pt| (anchor.0 + (p.0 - anchor.0) * kx, anchor.1 + (p.1 - anchor.1) * ky);
        let k = (kx * ky).max(0.0).sqrt();
        let mut out = Note {
            shape: self.shape.map(m),
            color: self.color,
            size: self.size,
            angle: self.angle,
            holes: self.holes.iter().map(|x| Hole { a: m(x.a), b: m(x.b), r: x.r * k }).collect(),
        };
        let scaled = |size: u16| (f32::from(size) * kx).round().max(8.0).min(600.0) as u16;
        let top_left = {
            let (p, q) = (m((f.0, f.1)), m((f.2, f.3)));
            ordered(p, q).0
        };
        match &mut out.shape {
            Shape::Text { at, .. } => {
                *at = top_left;
                out.size = scaled(self.size);
            }
            Shape::Number { at, .. } => {
                *at = centre_of(bounds_of([m((f.0, f.1)), m((f.2, f.3))]));
                out.size = scaled(self.size);
            }
            _ => {}
        }
        // Góc đối diện phải đứng yên trên màn hình dù tâm xoay đã đổi.
        let new_centre = centre_of(bounds_of([m((f.0, f.1)), m((f.2, f.3))]));
        let world = rotate_about(new_centre, self.centre(), self.angle);
        out.shifted(world.0 - new_centre.0, world.1 - new_centre.1)
    }

    /// Ghi chú kéo ra quá nhỏ (bấm một cái không kéo) thì bỏ.
    pub fn is_empty(&self) -> bool {
        match &self.shape {
            Shape::Arrow(a, b) | Shape::Rect(a, b) | Shape::Ellipse(a, b) | Shape::Highlight(a, b) | Shape::Blur(a, b) => {
                (a.0 - b.0).abs() < 2.0 && (a.1 - b.1).abs() < 2.0
            }
            Shape::Text { text, .. } => text.is_empty(),
            _ => false,
        }
    }
}

/// Số thứ tự nhỏ nhất chưa dùng (1, 2, 3…).
pub fn next_number(notes: &[Note]) -> u32 {
    let used: Vec<u32> = notes.iter().filter_map(|n| if let Shape::Number { n, .. } = n.shape { Some(n) } else { None }).collect();
    (1..).find(|n| !used.contains(n)).unwrap_or(1)
}

fn over(px: &mut [u8], i: usize, c: (u8, u8, u8), a: f32) {
    if a <= 0.0 {
        return;
    }
    let a = a.min(1.0);
    let da = f32::from(px[i + 3]) / 255.0;
    let out = a + da * (1.0 - a);
    if out <= 0.0 {
        return;
    }
    let mix = |src: u8, dst: u8| ((f32::from(src) * a + f32::from(dst) * da * (1.0 - a)) / out + 0.5) as u8;
    px[i] = mix(c.2, px[i]);
    px[i + 1] = mix(c.1, px[i + 1]);
    px[i + 2] = mix(c.0, px[i + 2]);
    px[i + 3] = (out * 255.0 + 0.5) as u8;
}

/// Vùng điểm ảnh (x0, y0, x1, y1) phủ khung `f` nới `pad`, cắt theo ảnh.
fn region(pic: &Picture, f: Frame, pad: f32) -> (u32, u32, u32, u32) {
    let x0 = (f.0 - pad - 1.0).floor().max(0.0) as u32;
    let y0 = (f.1 - pad - 1.0).floor().max(0.0) as u32;
    let x1 = ((f.2 + pad + 1.0).ceil().max(0.0) as u32).min(pic.w);
    let y1 = ((f.3 + pad + 1.0).ceil().max(0.0) as u32).min(pic.h);
    (x0.min(x1), y0.min(y1), x1, y1)
}

fn line(pic: &mut Picture, a: Pt, b: Pt, r: f32, c: (u8, u8, u8), alpha: f32) {
    let (x0, y0, x1, y1) = region(pic, bounds_of([a, b]), r);
    for y in y0..y1 {
        for x in x0..x1 {
            let k = (r + 0.5 - dist_to_segment((x as f32 + 0.5, y as f32 + 0.5), a, b)).max(0.0).min(1.0);
            if k > 0.0 {
                over(&mut pic.px, (y * pic.w + x) as usize * 4, c, alpha * k);
            }
        }
    }
}

fn disc(pic: &mut Picture, centre: Pt, r: f32, c: (u8, u8, u8)) {
    line(pic, centre, centre, r, c, 1.0);
}

/// Duyệt mọi điểm ảnh nằm trong khung `f` đã xoay của `note`; `put` nhận (chỉ số byte, điểm trong hệ chưa xoay).
fn each_rotated(pic: &mut Picture, note: &Note, f: Frame, mut put: impl FnMut(&mut [u8], usize, Pt)) {
    let world = bounds_of(corners(f).map(|p| note.to_world(p)));
    let (x0, y0, x1, y1) = region(pic, world, 1.0);
    let width = pic.w;
    for y in y0..y1 {
        for x in x0..x1 {
            let q = note.to_local((x as f32 + 0.5, y as f32 + 0.5));
            put(&mut pic.px, (y * width + x) as usize * 4, q);
        }
    }
}

/// Độ phủ nội suy tại `(x, y)` của mặt nạ; ngoài mặt nạ là 0.
fn sample_cover(cover: &Coverage, x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let get = |i: i64, j: i64| -> f32 {
        if i < 0 || j < 0 || i >= i64::from(cover.w) || j >= i64::from(cover.h) {
            0.0
        } else {
            f32::from(cover.a[(j as u32 * cover.w + i as u32) as usize])
        }
    };
    let (i, j) = (x0 as i64, y0 as i64);
    let top = get(i, j) * (1.0 - fx) + get(i + 1, j) * fx;
    let bottom = get(i, j + 1) * (1.0 - fx) + get(i + 1, j + 1) * fx;
    (top * (1.0 - fy) + bottom * fy) / 255.0
}

/// Vẽ mặt nạ chữ có góc trên trái `at` (hệ chưa xoay).
fn glyphs(pic: &mut Picture, note: &Note, at: Pt, cover: &Coverage, c: (u8, u8, u8)) {
    if cover.w == 0 || cover.h == 0 {
        return;
    }
    // Không xoay thì đặt đúng điểm ảnh để chữ nét.
    let at = if note.angle == 0.0 { (at.0.round(), at.1.round()) } else { at };
    let f = (at.0, at.1, at.0 + cover.w as f32, at.1 + cover.h as f32);
    each_rotated(pic, note, f, |px, i, q| {
        let k = sample_cover(cover, q.0 - at.0 - 0.5, q.1 - at.1 - 0.5);
        if k > 0.0 {
            over(px, i, c, k);
        }
    });
}

/// Vẽ ảnh chèn vào khung `f`; thu nhỏ nhiều thì lấy nhiều mẫu mỗi điểm cho đỡ răng cưa.
fn picture(pic: &mut Picture, note: &Note, f: Frame, img: &Picture, opacity: u8) {
    let (w, h) = (f.2 - f.0, f.3 - f.1);
    if w < 1.0 || h < 1.0 {
        return;
    }
    let (kx, ky) = (img.w as f32 / w, img.h as f32 / h);
    let n = (kx.max(ky).ceil() as u32).max(1).min(4);
    let fade = f32::from(opacity.min(100)) / 100.0;
    each_rotated(pic, note, f, |px, i, q| {
        let mut sum = [0.0f32; 4];
        for sj in 0..n {
            for si in 0..n {
                let off = |s: u32| (s as f32 + 0.5) / n as f32 - 0.5;
                let (x, y) = (q.0 + off(si) - f.0, q.1 + off(sj) - f.1);
                if x < 0.0 || y < 0.0 || x >= w || y >= h {
                    continue;
                }
                let sx = ((x * kx) as u32).min(img.w - 1);
                let sy = ((y * ky) as u32).min(img.h - 1);
                let k = (sy * img.w + sx) as usize * 4;
                let a = f32::from(img.px[k + 3]) / 255.0;
                for ch in 0..3 {
                    sum[ch] += f32::from(img.px[k + ch]) * a;
                }
                sum[3] += a;
            }
        }
        if sum[3] > 0.0 {
            let c = ((sum[2] / sum[3] + 0.5) as u8, (sum[1] / sum[3] + 0.5) as u8, (sum[0] / sum[3] + 0.5) as u8);
            over(px, i, c, sum[3] / (n * n) as f32 * fade);
        }
    });
}

/// Làm vỡ hạt vùng trong khung `f` (đã xoay theo ghi chú).
fn pixelate(pic: &mut Picture, note: &Note, f: Frame) {
    let (w, h) = (f.2 - f.0, f.3 - f.1);
    if w < 1.0 || h < 1.0 {
        return;
    }
    let block = (pic.w.max(pic.h) / 120).max(8) as f32;
    let cols = (w / block).ceil() as usize;
    let rows = (h / block).ceil() as usize;
    let inside = |q: Pt| q.0 >= f.0 && q.1 >= f.1 && q.0 < f.2 && q.1 < f.3;
    let cell = |q: Pt| ((q.1 - f.1) / block) as usize * cols + ((q.0 - f.0) / block) as usize;
    let mut sums = vec![[0u64; 5]; cols * rows];
    each_rotated(pic, note, f, |px, i, q| {
        if inside(q) {
            if let Some(s) = sums.get_mut(cell(q)) {
                for k in 0..4 {
                    s[k] += u64::from(px[i + k]);
                }
                s[4] += 1;
            }
        }
    });
    each_rotated(pic, note, f, |px, i, q| {
        if inside(q) {
            if let Some(s) = sums.get(cell(q)).filter(|s| s[4] > 0) {
                for k in 0..4 {
                    px[i + k] = (s[k] / s[4]) as u8;
                }
            }
        }
    });
}

fn arrow_head(size: u16) -> f32 {
    (f32::from(size) * 3.5).max(10.0)
}

fn paint_shape(pic: &mut Picture, note: &Note) {
    let c = rgb(note.color);
    let r = f32::from(note.size) / 2.0;
    let w = |p: Pt| note.to_world(p);
    match &note.shape {
        Shape::Pen(points) => match points.as_slice() {
            [] => {}
            [only] => disc(pic, w(*only), r, c),
            many => many.windows(2).for_each(|s| line(pic, w(s[0]), w(s[1]), r, c, 1.0)),
        },
        Shape::Arrow(a, b) => {
            let (a, b) = (w(*a), w(*b));
            line(pic, a, b, r, c, 1.0);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len > 1.0 {
                let head = arrow_head(note.size).min(len * 0.6 + 4.0);
                let (ux, uy) = (dx / len, dy / len);
                for turn in [0.5f32, -0.5] {
                    let (s, k) = turn.sin_cos();
                    let (hx, hy) = (-(ux * k - uy * s), -(ux * s + uy * k));
                    line(pic, b, (b.0 + hx * head, b.1 + hy * head), r, c, 1.0);
                }
            }
        }
        Shape::Rect(..) => {
            let q = corners(note.frame()).map(w);
            for i in 0..4 {
                line(pic, q[i], q[(i + 1) % 4], r, c, 1.0);
            }
        }
        Shape::Ellipse(..) => {
            let f = note.frame();
            let (cx, cy) = centre_of(f);
            let (rx, ry) = ((f.2 - f.0) / 2.0, (f.3 - f.1) / 2.0);
            let steps = (((rx + ry) * 0.9) as usize).max(48).min(720);
            let at = |i: usize| {
                let t = i as f32 / steps as f32 * std::f32::consts::TAU;
                w((cx + rx * t.cos(), cy + ry * t.sin()))
            };
            for i in 0..steps {
                line(pic, at(i), at(i + 1), r, c, 1.0);
            }
        }
        Shape::Highlight(a, b) => line(pic, w(*a), w(*b), highlight_px(note.size) / 2.0, c, 0.4),
        Shape::Text { at, cover, .. } => glyphs(pic, note, *at, cover, c),
        Shape::Number { at, cover, .. } => {
            disc(pic, w(*at), number_radius(note.size), c);
            let corner = (at.0 - cover.w as f32 / 2.0, at.1 - cover.h as f32 / 2.0);
            glyphs(pic, note, corner, cover, rgb(ink_on(note.color)));
        }
        Shape::Blur(..) => pixelate(pic, note, note.frame()),
        Shape::Image { img, opacity, .. } => picture(pic, note, note.frame(), img, *opacity),
    }
}

/// Vẽ một ghi chú; phần đã tẩy được trả lại như trước khi vẽ nó.
fn draw(pic: &mut Picture, note: &Note) {
    if note.holes.is_empty() {
        paint_shape(pic, note);
        return;
    }
    let (x0, y0, x1, y1) = region(pic, note.bounds(), 2.0);
    let (rw, rh) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let stride = pic.w as usize * 4;
    let mut saved = Vec::with_capacity(rw * rh * 4);
    for y in y0..y1 {
        let start = y as usize * stride + x0 as usize * 4;
        saved.extend_from_slice(&pic.px[start..start + rw * 4]);
    }
    paint_shape(pic, note);
    // Độ tẩy của từng điểm trong vùng; mỗi vệt chỉ duyệt khung của nó.
    let mut gone = vec![0.0f32; rw * rh];
    for hole in &note.holes {
        let (a, b) = (note.to_world(hole.a), note.to_world(hole.b));
        let (hx0, hy0, hx1, hy1) = region(pic, bounds_of([a, b]), hole.r);
        for y in hy0.max(y0)..hy1.min(y1) {
            for x in hx0.max(x0)..hx1.min(x1) {
                let k = (hole.r + 0.5 - dist_to_segment((x as f32 + 0.5, y as f32 + 0.5), a, b)).max(0.0).min(1.0);
                let slot = &mut gone[(y - y0) as usize * rw + (x - x0) as usize];
                *slot = slot.max(k);
            }
        }
    }
    for (j, row) in gone.chunks(rw.max(1)).enumerate() {
        for (i, &k) in row.iter().enumerate() {
            if k > 0.0 {
                let at = (y0 as usize + j) * stride + (x0 as usize + i) * 4;
                let old = (j * rw + i) * 4;
                for ch in 0..4 {
                    pic.px[at + ch] = (f32::from(pic.px[at + ch]) * (1.0 - k) + f32::from(saved[old + ch]) * k + 0.5) as u8;
                }
            }
        }
    }
}

/// Ảnh gốc cùng mọi ghi chú vẽ lên, theo thứ tự đặt.
pub fn compose(base: &Picture, notes: &[Note]) -> Picture {
    let mut out = base.clone();
    for note in notes {
        draw(&mut out, note);
    }
    out
}

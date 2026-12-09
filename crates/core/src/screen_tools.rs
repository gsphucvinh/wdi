//! Logic thuần của Lấy màu và Trích chữ: định dạng màu, lịch sử màu, vùng chọn, tiền xử lý ảnh cho OCR
//! và khung dữ liệu gửi qua pipe tới tiến trình con.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Đúng kiểu PowerToys đang cài: 6 chữ số chữ thường, không `#`.
    pub fn hex(self) -> String {
        format!("{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn rgb(self) -> String {
        format!("rgb({}, {}, {})", self.r, self.g, self.b)
    }

    pub fn hsl(self) -> String {
        let [r, g, b] = [self.r, self.g, self.b].map(|v| f32::from(v) / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let (d, l) = (max - min, (max + min) / 2.0);
        let (h, s) = if d == 0.0 {
            (0.0, 0.0)
        } else {
            let h = if max == r {
                ((g - b) / d).rem_euclid(6.0)
            } else if max == g {
                (b - r) / d + 2.0
            } else {
                (r - g) / d + 4.0
            };
            (h * 60.0, d / (1.0 - (2.0 * l - 1.0).abs()))
        };
        format!("hsl({}, {}%, {}%)", h.round() as u32 % 360, (s * 100.0).round() as u32, (l * 100.0).round() as u32)
    }
}

pub const HISTORY_MAX: usize = 10;

/// Các màu vừa lấy, mới nhất đầu; chỉ ở RAM.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColorHistory(Vec<Rgb>);

impl ColorHistory {
    pub fn push(&mut self, c: Rgb) {
        self.0.retain(|x| *x != c);
        self.0.insert(0, c);
        self.0.truncate(HISTORY_MAX);
    }

    pub fn items(&self) -> &[Rgb] {
        &self.0
    }
}

/// Vùng pixel theo toạ độ màn hình ảo (có thể âm).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Cạnh nhỏ nhất của khung chọn; nhỏ hơn coi như bấm nhầm.
const MIN_SELECTION: u32 = 8;

/// Khung giữa điểm nhấn và điểm thả (kéo theo hướng nào cũng được).
pub fn selection(a: (i32, i32), b: (i32, i32)) -> Option<PxRect> {
    let (w, h) = (a.0.abs_diff(b.0), a.1.abs_diff(b.1));
    (w >= MIN_SELECTION && h >= MIN_SELECTION).then(|| PxRect { x: a.0.min(b.0), y: a.1.min(b.1), w, h })
}

/// Ảnh xám 8 bit, hàng liền nhau.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gray {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// Trọng số Catmull-Rom cho bốn điểm quanh vị trí lẻ `t` (0..1).
fn catmull_rom(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        0.5 * (-t3 + 2.0 * t2 - t),
        0.5 * (3.0 * t3 - 5.0 * t2 + 2.0),
        0.5 * (-3.0 * t3 + 4.0 * t2 + t),
        0.5 * (t3 - t2),
    ]
}

/// Phóng đôi một chiều: `n` mẫu thành `2n`, mẫu ngoài mép lặp mép.
fn double(n: usize, get: impl Fn(usize) -> f32, mut put: impl FnMut(usize, f32)) {
    let (early, late) = (catmull_rom(0.75), catmull_rom(0.25));
    for i in 0..2 * n {
        // Tâm mẫu ra `i` nằm ở `i/2 - 0.25` của ảnh vào.
        let (base, w) = if i % 2 == 0 { (i as isize / 2 - 1, &early) } else { (i as isize / 2, &late) };
        let v = w.iter().enumerate().map(|(k, w)| w * get((base - 1 + k as isize).max(0).min(n as isize - 1) as usize)).sum();
        put(i, v);
    }
}

/// Chuyển xám, đảo màu nếu nền tối, phóng ×2: bài thử cho thấy chữ nền tối đọc kém nếu không đảo.
pub fn prepare_for_ocr(bgra: &[u8], w: u32, h: u32) -> Gray {
    let (wu, hu) = (w as usize, h as usize);
    let mut gray: Vec<f32> = bgra
        .chunks_exact(4)
        .take(wu * hu)
        .map(|p| f32::from(((u32::from(p[2]) * 77 + u32::from(p[1]) * 150 + u32::from(p[0]) * 29) >> 8) as u8))
        .collect();
    gray.resize(wu * hu, 0.0);
    if !gray.is_empty() && gray.iter().sum::<f32>() / (gray.len() as f32) < 128.0 {
        gray.iter_mut().for_each(|v| *v = 255.0 - *v);
    }
    let mut wide = vec![0.0f32; 2 * wu * hu];
    for y in 0..hu {
        double(wu, |x| gray[y * wu + x], |x, v| wide[y * 2 * wu + x] = v);
    }
    let mut px = vec![0u8; 4 * wu * hu];
    for x in 0..2 * wu {
        double(hu, |y| wide[y * 2 * wu + x], |y, v| px[y * 2 * wu + x] = v.round().max(0.0).min(255.0) as u8);
    }
    Gray { w: 2 * w, h: 2 * h, px }
}

/// Giới hạn ảnh gửi tới tiến trình con.
const MAX_PIXELS: u64 = 64_000_000;

/// Khung pipe: `w` và `h` (u32 little-endian) rồi `w*h` byte xám.
pub fn encode_request(img: &Gray) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + img.px.len());
    out.extend_from_slice(&img.w.to_le_bytes());
    out.extend_from_slice(&img.h.to_le_bytes());
    out.extend_from_slice(&img.px);
    out
}

pub fn decode_request(bytes: &[u8]) -> Option<Gray> {
    let w = u32::from_le_bytes(bytes.get(0..4)?.try_into().ok()?);
    let h = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
    let n = u64::from(w) * u64::from(h);
    let px = &bytes[8..];
    (n > 0 && n <= MAX_PIXELS && px.len() as u64 == n).then(|| Gray { w, h, px: px.to_vec() })
}

/// Chữ đọc được, bỏ dòng trống và ký tự ngắt trang, xuống dòng kiểu Windows; `None` khi không có gì.
pub fn clean_text(raw: &str) -> Option<String> {
    let lines: Vec<&str> = raw.lines().map(|l| l.trim_end_matches(|c: char| c.is_whitespace() || c == '\x0c')).filter(|l| !l.is_empty()).collect();
    (!lines.is_empty()).then(|| lines.join("\r\n"))
}

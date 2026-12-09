//! Mô hình chung cho trang AI: mỗi nhà cung cấp trả về một `AiSnapshot`, trang chỉ vẽ nó và không biết gì về
//! nhà cung cấp. Mục không có dữ liệu thì để trống, trang tự ẩn. Thêm AI mới = viết một bộ đọc ở `platform`.

/// Từ mức này (phần trăm) hạn mức tô vàng / đỏ; từ `CHIP_PCT` thì pill hiện chip cảnh báo.
pub const WARN_PCT: u32 = 70;
pub const CRITICAL_PCT: u32 = 90;
pub const CHIP_PCT: u32 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Normal,
    Warn,
    Critical,
}

/// Một hạn mức theo cửa sổ thời gian.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    pub label: String,
    /// Token mới đã dùng trong cửa sổ.
    pub used: u64,
    /// Phần trăm hạn mức đã dùng; `None` = chưa biết mức trần. Nhà cung cấp tự tính (token không cùng trọng số).
    pub share: Option<u32>,
    /// Giây Unix cửa sổ hiện tại hết; `None` = không có cửa sổ đang mở.
    pub resets_at: Option<u64>,
    /// Mức trần / giờ reset là suy ra, không phải nhà cung cấp báo.
    pub estimated: bool,
    /// Đã bị chặn tới `resets_at`.
    pub blocked: bool,
}

impl Limit {
    pub fn pct(&self) -> Option<u32> {
        if self.blocked {
            return Some(100);
        }
        self.share
    }

    pub fn level(&self) -> Level {
        match self.pct() {
            Some(p) if p >= CRITICAL_PCT => Level::Critical,
            Some(p) if p >= WARN_PCT => Level::Warn,
            _ => Level::Normal,
        }
    }
}

/// Phần của một model hay dự án; `path` rỗng = không bấm được.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    pub name: String,
    pub path: String,
    pub tokens: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiSnapshot {
    pub provider: String,
    /// Giây Unix lúc đọc, và lệch giờ máy so với UTC (giây).
    pub read_at: u64,
    pub utc_offset: i64,
    pub limits: Vec<Limit>,
    /// Token từng giờ của hôm nay (24 mục).
    pub hours: Vec<u64>,
    /// (nhãn `dd/mm`, token) từng ngày, cũ nhất trước, hôm nay cuối.
    pub days: Vec<(String, u64)>,
    pub models: Vec<Share>,
    pub projects: Vec<Share>,
    /// (giá trị, chú thích).
    pub stats: Vec<(String, String)>,
}

/// Cảnh báo cho chip trên pill: hết hiệu lực lúc `until`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alert {
    pub pct: u32,
    pub until: u64,
}

impl AiSnapshot {
    /// Hạn mức căng nhất đang từ `CHIP_PCT` trở lên.
    pub fn alert(&self) -> Option<Alert> {
        self.limits
            .iter()
            .filter_map(|l| Some(Alert { pct: l.pct()?, until: l.resets_at.filter(|r| *r > self.read_at)? }))
            .filter(|a| a.pct >= CHIP_PCT)
            .max_by_key(|a| a.pct)
    }
}

/// `950`, `12,3k`, `4,5 tr`, `1,2 tỷ`.
pub fn short(n: u64) -> String {
    let one = |unit: f64, suffix: &str| format!("{:.1}{suffix}", n as f64 / unit).replace('.', ",");
    if n >= 1_000_000_000 {
        one(1e9, " tỷ")
    } else if n >= 1_000_000 {
        one(1e6, " tr")
    } else if n >= 1000 {
        one(1e3, "k")
    } else {
        n.to_string()
    }
}

/// `HH:MM` giờ máy của mốc Unix `at`.
pub fn clock(at: u64, utc_offset: i64) -> String {
    let s = (at as i64 + utc_offset).rem_euclid(86_400);
    format!("{:02}:{:02}", s / 3600, s / 60 % 60)
}

/// `dd/mm` của ngày thứ `days` kể từ 1970-01-01 (thuật toán civil_from_days của Howard Hinnant).
pub fn day_label(days: i64) -> String {
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{d:02}/{m:02}")
}

/// Thời gian còn lại: `38p`, `1g38p`, `3 ngày`.
pub fn left_text(secs: u64) -> String {
    let m = secs.div_ceil(60);
    if m >= 48 * 60 {
        format!("{} ngày", m / (24 * 60))
    } else if m >= 60 {
        format!("{}g{:02}p", m / 60, m % 60)
    } else {
        format!("{m}p")
    }
}

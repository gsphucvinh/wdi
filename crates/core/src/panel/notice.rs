//! Hạn giờ và thông báo lỗi tự tắt dùng chung cho các bảng (Ruling C1): dòng lỗi đỏ kèm đếm ngược
//! `"<lỗi> · 3"` → `"· 2"` → `"· 1"` rồi biến mất.
//! Thời gian là đồng hồ mili giây đơn điệu do app đưa vào, nên model test được không cần thời gian thật: hạn mới tạo
//! chưa có mốc; app gọi `PanelModel::arm(now)` sau mỗi lần model đổi (gắn mốc cho hạn chưa có), đặt một timer một
//! lần tới `PanelModel::deadline()` và gọi `PanelModel::tick(now)` khi tới. Không còn hạn nào → không timer.

/// Số giây đếm ngược của thông báo lỗi.
pub const COUNTDOWN_SECS: u8 = 3;
/// Một nhịp đếm ngược.
pub const STEP_MS: u64 = 1000;

/// Hạn một lần: `after` mili giây kể từ lúc được gắn mốc (`arm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deadline {
    after: u64,
    at: Option<u64>,
}

impl Deadline {
    pub fn after(ms: u64) -> Self {
        Self { after: ms, at: None }
    }

    /// Gắn mốc `now + after` nếu chưa có (hạn đã có mốc giữ nguyên: gọi lại không kéo dài hạn).
    pub fn arm(&mut self, now: u64) {
        if self.at.is_none() {
            self.at = Some(now.saturating_add(self.after));
        }
    }

    /// Mốc hết hạn (`None` = chưa gắn).
    pub fn at(&self) -> Option<u64> {
        self.at
    }

    pub fn passed(&self, now: u64) -> bool {
        self.at.is_some_and(|t| now >= t)
    }
}

/// Lỗi hiện dưới một hàng (`key`: SSID, id thiết bị…) với đếm ngược.
#[derive(Clone, Debug)]
pub struct Notice<K> {
    key: K,
    text: &'static str,
    left: u8,
    next: Deadline,
}

impl<K> Notice<K> {
    pub fn new(key: K, text: &'static str) -> Self {
        Self { key, text, left: COUNTDOWN_SECS, next: Deadline::after(STEP_MS) }
    }

    pub fn key(&self) -> &K {
        &self.key
    }

    /// Chữ lỗi (không số đếm).
    pub fn text(&self) -> &'static str {
        self.text
    }

    /// Chữ hiện trên dòng lỗi: `"<lỗi> · <giây còn lại>"`.
    pub fn label(&self) -> String {
        format!("{} · {}", self.text, self.left)
    }

    pub fn arm(&mut self, now: u64) {
        self.next.arm(now);
    }

    /// Lúc cần `tick` kế tiếp (`None` = chưa gắn mốc).
    pub fn deadline(&self) -> Option<u64> {
        self.next.at()
    }

    /// Đếm tới `now`. `false` = đã hết giờ (bên gọi bỏ thông báo). Timer trễ: đếm bù mọi nhịp đã qua.
    pub fn tick(&mut self, now: u64) -> bool {
        while self.next.passed(now) {
            let Some(at) = self.next.at() else { break };
            if self.left <= 1 {
                return false;
            }
            self.left -= 1;
            self.next = Deadline { after: STEP_MS, at: Some(at.saturating_add(STEP_MS)) };
        }
        true
    }
}

/// Hạn sớm nhất trong hai hạn (bỏ qua `None`).
pub fn earliest(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, None) => x,
        (None, y) => y,
    }
}

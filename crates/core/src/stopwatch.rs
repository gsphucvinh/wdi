//! Bấm giờ: trạng thái thuần, thời điểm (ms, đồng hồ đơn điệu) do người gọi đưa vào.

/// Số vòng giữ lại tối đa.
pub const MAX_LAPS: usize = 99;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopwatchCmd {
    /// Bắt đầu / tạm dừng / chạy tiếp.
    Toggle,
    Lap,
    Reset,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stopwatch {
    /// Mốc bắt đầu đoạn đang chạy; `None` khi dừng.
    since: Option<u64>,
    /// Tổng các đoạn đã chạy xong.
    banked: u64,
    /// Tổng thời gian lúc bấm mỗi vòng, cũ nhất đầu.
    laps: Vec<u64>,
}

impl Stopwatch {
    pub fn running(&self) -> bool {
        self.since.is_some()
    }

    pub fn elapsed(&self, now: u64) -> u64 {
        self.banked + self.since.map_or(0, |s| now.saturating_sub(s))
    }

    pub fn apply(&mut self, cmd: StopwatchCmd, now: u64) {
        match cmd {
            StopwatchCmd::Toggle => match self.since {
                Some(_) => {
                    self.banked = self.elapsed(now);
                    self.since = None;
                }
                None => self.since = Some(now),
            },
            StopwatchCmd::Lap => {
                if self.running() && self.laps.len() < MAX_LAPS {
                    self.laps.push(self.elapsed(now));
                }
            }
            StopwatchCmd::Reset => *self = Self::default(),
        }
    }

    /// Các vòng mới nhất đầu: (số thứ tự, thời gian riêng của vòng, tổng).
    pub fn laps(&self) -> impl Iterator<Item = (usize, u64, u64)> + '_ {
        (0..self.laps.len()).rev().map(move |i| {
            let before = i.checked_sub(1).map_or(0, |p| self.laps[p]);
            (i + 1, self.laps[i] - before, self.laps[i])
        })
    }
}

/// `00:12,3`, `1:02:05,0`.
pub fn precise(ms: u64) -> String {
    let secs = u32::try_from(ms / 1000).unwrap_or(u32::MAX);
    format!("{},{}", crate::module::countdown_text(secs), ms % 1000 / 100)
}

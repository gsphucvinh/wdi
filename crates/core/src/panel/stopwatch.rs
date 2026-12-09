//! Bảng Bấm giờ. Trạng thái thật nằm ở app (chạy tiếp khi bảng đóng); bảng giữ bản chụp và chỉ đặt timer 1 giây
//! khi đang chạy.

use std::any::Any;

use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::module::countdown_text;
use crate::stopwatch::{precise, Stopwatch, StopwatchCmd};

/// `(Stopwatch, u64 now)` app trả về sau `Action::Stopwatch`.
pub const TAG_STATE: u32 = 0x0F30;
pub const TOGGLE: WidgetId = WidgetId(1);
pub const LAP: WidgetId = WidgetId(2);
pub const RESET: WidgetId = WidgetId(3);
/// Số vòng hiện.
const SHOWN_LAPS: usize = 5;

pub struct StopwatchModel {
    watch: Stopwatch,
    now: u64,
}

impl StopwatchModel {
    pub fn new(watch: Stopwatch, now: u64) -> Self {
        Self { watch, now }
    }
}

impl PanelModel for StopwatchModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Stopwatch
    }

    fn rows(&self) -> Vec<Row> {
        let elapsed = self.watch.elapsed(self.now);
        let running = self.watch.running();
        let (go, caption) = match (running, elapsed) {
            (true, _) => ("Tạm dừng", "đang chạy"),
            (false, 0) => ("Bắt đầu", "sẵn sàng"),
            (false, _) => ("Chạy tiếp", "tạm dừng"),
        };
        let button = |id, label: &str, enabled| Button { id, label: label.to_owned(), enabled };
        // Dừng thì hiện cả phần mười giây; đang chạy chỉ cập nhật mỗi giây.
        let value = if running { countdown_text(u32::try_from(elapsed / 1000).unwrap_or(u32::MAX)) } else { precise(elapsed) };
        let mut rows = vec![
            Row::Header { title: "Bấm giờ".to_owned(), toggle: None },
            Row::BigValue { value, caption: caption.to_owned() },
            Row::Actions(vec![button(TOGGLE, go, true), button(LAP, "Vòng", running), button(RESET, "Đặt lại", elapsed > 0)]),
        ];
        let laps: Vec<Row> = self
            .watch
            .laps()
            .take(SHOWN_LAPS)
            .map(|(n, lap, total)| Row::Status { text: format!("Vòng {n} · {} (tổng {})", precise(lap), precise(total)), tone: Tone::Normal })
            .collect();
        if !laps.is_empty() {
            rows.push(Row::Separator);
            rows.extend(laps);
        }
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        let cmd = match i {
            PanelInput::Click(TOGGLE) => StopwatchCmd::Toggle,
            PanelInput::Click(LAP) if self.watch.running() => StopwatchCmd::Lap,
            PanelInput::Click(RESET) => StopwatchCmd::Reset,
            _ => return Vec::new(),
        };
        vec![Action::Stopwatch(cmd)]
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        if tag == TAG_STATE {
            if let Ok(state) = payload.downcast::<(Stopwatch, u64)>() {
                (self.watch, self.now) = *state;
            }
        }
        Vec::new()
    }

    /// Mốc giây kế tiếp của số đang hiện.
    fn deadline(&self) -> Option<u64> {
        self.watch.running().then(|| self.now + 1000 - self.watch.elapsed(self.now) % 1000)
    }

    fn tick(&mut self, now: u64) -> Vec<Action> {
        self.now = now;
        Vec::new()
    }
}

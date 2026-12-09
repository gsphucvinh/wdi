//! Tool đang chạy hiện trên pill cạnh đồng hồ: mỗi tool một icon, một màu, một bảng để bấm vào.

use crate::module::{countdown_text, MEDIADL_SVG, CLAUDE_SVG, RECORDER_SVG, SCREENREC_SVG, SHUTDOWN_SVG, STOPWATCH_SVG, TIMER_SVG};
use crate::panel::PanelKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillTool {
    ScreenRecorder,
    Recorder,
    Shutdown,
    Timer,
    Stopwatch,
    /// Đang tải media (chip phần trăm).
    Download,
    /// Hạn mức AI sắp hết (chip phần trăm).
    Ai,
}

/// Số trên badge: dưới một giờ `mm:ss`, từ một giờ `1g05p`, từ mười giờ `10g` (badge không đủ chỗ cho `h:mm:ss`).
pub fn badge_text(secs: u32) -> String {
    match secs / 3600 {
        0 => countdown_text(secs),
        h @ 1..=9 => format!("{h}g{:02}p", secs / 60 % 60),
        h => format!("{h}g"),
    }
}

impl PillTool {
    /// Tool được hiện khi có nhiều cái cùng chạy: đang quay / ghi (người dùng phải luôn thấy), sắp tắt máy, hẹn giờ,
    /// bấm giờ.
    pub fn pick(screen: bool, audio: bool, shutdown: bool, timer: bool, watch: bool) -> Option<Self> {
        [(screen, Self::ScreenRecorder), (audio, Self::Recorder), (shutdown, Self::Shutdown), (timer, Self::Timer), (watch, Self::Stopwatch)]
            .into_iter()
            .find_map(|(on, tool)| on.then_some(tool))
    }

    /// Bảng mở ra khi bấm vào số trên pill.
    pub fn panel(self) -> PanelKind {
        match self {
            Self::ScreenRecorder => PanelKind::ScreenRecorder,
            Self::Recorder => PanelKind::Recorder,
            Self::Shutdown => PanelKind::Shutdown,
            Self::Timer => PanelKind::Timer,
            Self::Stopwatch => PanelKind::Stopwatch,
            Self::Download => PanelKind::MediaDl,
            Self::Ai => PanelKind::Dashboard,
        }
    }

    /// Màu nền đặc của badge: đỏ, hồng, tím, cam, xanh lá.
    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::ScreenRecorder => (0xD7, 0x26, 0x1F),
            Self::Recorder => (0xFF, 0x6B, 0xB0),
            Self::Shutdown => (0x8E, 0x3F, 0xD6),
            Self::Timer => (0xFF, 0x9F, 0x0A),
            Self::Stopwatch => (0x30, 0xD1, 0x58),
            Self::Download => (0x0A, 0x84, 0xFF),
            Self::Ai => (0xFA, 0xB2, 0x19),
        }
    }

    /// Màu chữ và icon trên nền đó (badge đọc được trên mọi theme).
    pub fn ink(self) -> (u8, u8, u8) {
        match self {
            Self::ScreenRecorder | Self::Shutdown | Self::Download => (0xFF, 0xFF, 0xFF),
            Self::Recorder | Self::Timer | Self::Stopwatch | Self::Ai => (0x1C, 0x1C, 0x1E),
        }
    }

    /// Icon của ô tool, tô màu chữ của badge.
    pub fn icon_svg(self) -> String {
        let svg = match self {
            Self::ScreenRecorder => SCREENREC_SVG,
            Self::Recorder => RECORDER_SVG,
            Self::Shutdown => SHUTDOWN_SVG,
            Self::Timer => TIMER_SVG,
            Self::Stopwatch => STOPWATCH_SVG,
            Self::Download => MEDIADL_SVG,
            Self::Ai => CLAUDE_SVG,
        };
        let (r, g, b) = self.ink();
        svg.replace("#fff", &format!("#{r:02X}{g:02X}{b:02X}"))
    }
}

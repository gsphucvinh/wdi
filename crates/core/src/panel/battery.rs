//! Bảng pin: phần trăm lớn + trạng thái sạc / thời gian còn lại, chọn nhanh chế độ hiệu năng (overlay của gói
//! Balanced), trạng thái Trình tiết kiệm pin (chỉ dẫn tới Settings: Windows không có API công khai để bật/tắt),
//! hàng Settings. Trạng thái đến từ lớp hệ thống (đọc lúc mở, thông báo nguồn khi bảng mở).

use std::any::Any;

use super::widgets::{Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, PowerMode, WidgetId};
use crate::glyphs::{leaf_svg, settings_svg};

pub const SAVER: WidgetId = WidgetId(1);
pub const BALANCED: WidgetId = WidgetId(2);
pub const PERFORMANCE: WidgetId = WidgetId(3);
/// Hàng "Trình tiết kiệm pin: Bật/Tắt" (mở Settings).
pub const SAVER_LINK: WidgetId = WidgetId(4);
pub const SETTINGS: WidgetId = WidgetId(5);
pub const SETTINGS_URI: &str = "ms-settings:batterysaver";

/// Kết quả gửi về bảng pin (`post_to`/`run_in_background`).
/// `TAG_STATE`: `PowerSnapshot` mới (thông báo nguồn: cắm/rút sạc, phần trăm, tiết kiệm pin, đổi gói).
pub const TAG_STATE: u32 = 0x0901;
/// `TAG_MODE`: `ModeState` đọc lại sau lệnh `SetPowerMode` (điều Windows đã nhận).
pub const TAG_MODE: u32 = 0x0902;

const MODES: [(WidgetId, PowerMode, &str); 3] = [
    (SAVER, PowerMode::Saver, "Tiết kiệm"),
    (BALANCED, PowerMode::Balanced, "Cân bằng"),
    (PERFORMANCE, PowerMode::Performance, "Hiệu suất"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerInfo {
    /// 0..=100.
    pub percent: u8,
    pub on_ac: bool,
    /// `None` = Windows chưa ước lượng được (hoặc đang cắm sạc).
    pub seconds_left: Option<u32>,
    /// Trình tiết kiệm pin đang bật.
    pub saver_on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModeState {
    Mode(PowerMode),
    /// Gói nguồn đang dùng không phải Balanced (overlay không có tác dụng): tên gói.
    OtherScheme(String),
    /// Không đọc được chế độ (thiếu hàm trong powrprof.dll, lỗi, overlay lạ).
    Unavailable,
}

/// Trạng thái nguồn đọc cùng lúc; `info: None` = không thấy pin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerSnapshot {
    pub info: Option<PowerInfo>,
    pub mode: ModeState,
}

/// "còn ~3 giờ 10 phút", "còn ~40 phút", "còn ~2 giờ"; làm tròn tới phút gần nhất, ít nhất 1 phút.
pub fn format_remaining(seconds: u32) -> String {
    let minutes = ((seconds as u64 + 30) / 60).max(1);
    let (h, m) = (minutes / 60, minutes % 60);
    match (h, m) {
        (0, m) => format!("còn ~{m} phút"),
        (h, 0) => format!("còn ~{h} giờ"),
        (h, m) => format!("còn ~{h} giờ {m} phút"),
    }
}

pub struct BatteryModel {
    info: Option<PowerInfo>,
    mode: ModeState,
    /// Số lệnh `SetPowerMode` chưa có kết quả đọc lại (T9 M1). Chỉ kết quả của lệnh cuối còn chờ được áp: hai lần
    /// bấm nhanh thì kết quả cũ (về sớm hay muộn) không đè lựa chọn mới.
    mode_pending: u32,
}

impl BatteryModel {
    pub fn new(info: PowerInfo, mode: ModeState) -> Self {
        Self { info: Some(info), mode, mode_pending: 0 }
    }

    /// Không đọc được pin (bảng mở đúng lúc pin bị tháo / dịch vụ nguồn lỗi): dòng trạng thái + Settings.
    pub fn without_battery(mode: ModeState) -> Self {
        Self { info: None, mode, mode_pending: 0 }
    }

    /// Một lệnh đổi chế độ xong (đọc lại hoặc hỏng): `true` khi không còn lệnh nào chờ (kết quả này là mới nhất).
    fn mode_settled(&mut self) -> bool {
        self.mode_pending = self.mode_pending.saturating_sub(1);
        self.mode_pending == 0
    }

    pub fn set_snapshot(&mut self, s: PowerSnapshot) {
        self.info = s.info;
        self.mode = s.mode;
    }

    fn caption(info: &PowerInfo) -> String {
        match (info.on_ac, info.seconds_left) {
            (true, _) if info.percent >= 100 => "Đã sạc đầy".to_owned(),
            (true, _) => "Đang sạc".to_owned(),
            (false, Some(s)) => format!("Đang dùng pin · {}", format_remaining(s)),
            (false, None) => "Đang dùng pin".to_owned(),
        }
    }

    fn pick(&mut self, mode: PowerMode) -> Vec<Action> {
        // Chỉ khi phần chọn đang hiện (gói Balanced, đọc được chế độ).
        let ModeState::Mode(current) = self.mode else { return Vec::new() };
        if self.info.is_none() || current == mode {
            return Vec::new();
        }
        // Chọn ngay (lạc quan); kết quả đọc lại (`TAG_MODE`) sửa nếu Windows không nhận.
        self.mode = ModeState::Mode(mode);
        self.mode_pending += 1;
        vec![Action::SetPowerMode(mode)]
    }
}

impl PanelModel for BatteryModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Battery
    }

    /// Phần trăm + chú thích, chọn chế độ (hoặc dòng tên gói khác), "Trình tiết kiệm pin", vạch ngăn, "Cài đặt pin".
    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::with_capacity(5);
        let Some(info) = self.info else {
            rows.push(Row::Status { text: "Không tìm thấy pin".to_owned(), tone: Tone::Normal });
            rows.push(Row::Separator);
            rows.push(Row::Link { id: SETTINGS, icon: settings_svg(), title: "Cài đặt pin".to_owned() });
            return rows;
        };
        rows.push(Row::BigValue { value: format!("{}%", info.percent.min(100)), caption: Self::caption(&info) });
        match &self.mode {
            ModeState::Mode(m) => rows.push(Row::Segmented {
                options: MODES.iter().map(|(id, _, label)| (*id, (*label).to_owned())).collect(),
                selected: MODES.iter().position(|(_, mode, _)| mode == m),
            }),
            ModeState::OtherScheme(name) => rows.push(Row::Status {
                text: format!("Gói nguồn: {name} — đổi chế độ trong Settings"),
                tone: Tone::Normal,
            }),
            ModeState::Unavailable => {}
        }
        let saver = if info.saver_on { "Bật" } else { "Tắt" };
        rows.push(Row::Link { id: SAVER_LINK, icon: leaf_svg(), title: format!("Trình tiết kiệm pin: {saver}") });
        rows.push(Row::Separator);
        rows.push(Row::Link { id: SETTINGS, icon: settings_svg(), title: "Cài đặt pin".to_owned() });
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Click(SAVER_LINK) if self.info.is_some() => vec![Action::OpenSettings(SETTINGS_URI)],
            PanelInput::Click(SETTINGS) => vec![Action::OpenSettings(SETTINGS_URI)],
            PanelInput::Click(id) => match MODES.iter().find(|(mid, _, _)| *mid == id) {
                Some(&(_, mode, _)) => self.pick(mode),
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        match tag {
            TAG_STATE => {
                if let Ok(s) = payload.downcast::<PowerSnapshot>() {
                    self.set_snapshot(*s);
                }
            }
            TAG_MODE => {
                if let Ok(m) = payload.downcast::<ModeState>() {
                    if self.mode_settled() {
                        self.mode = *m;
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }

    /// Lệnh đổi chế độ hỏng (panic): không biết Windows đang ở chế độ nào → ẩn phần chọn (trừ khi còn lệnh mới hơn
    /// đang chờ: kết quả của nó quyết định).
    fn worker_failed(&mut self, tag: u32) -> Vec<Action> {
        if tag == TAG_MODE && self.mode_settled() {
            self.mode = ModeState::Unavailable;
        }
        Vec::new()
    }
}

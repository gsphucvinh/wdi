//! Năm module lõi: ô trang Điều khiển nhanh (icon, tên, dòng phụ) và lệnh cho tìm kiếm, cùng phép so khớp
//! không dấu dùng chung cho tìm kiếm đa năng.

use super::registry::{
    ModuleId, AUDIO_IN, AUDIO_OUT, AWAKE, BATTERY, BLUETOOTH, BRIGHTNESS, CLOCK, MEDIA, MIC, SCREENSHOT, TEXTFX, TIMER, VOLUME,
    WIFI,
};
use crate::glyphs::{battery_svg, bluetooth_svg, volume_svg, wifi_svg, BtGlyph};
use crate::panel::volume::OutputDevice;
use crate::panel::PowerMode;

/// Dòng phụ chưa đọc xong.
const PENDING: &str = "…";

/// Trạng thái hệ thống mà ô và lệnh cần. `None` = chưa đọc được.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SysSnapshot {
    pub wifi_radio: Option<bool>,
    /// Tên mạng đang nối (`None` = không nối).
    pub ssid: Option<String>,
    /// Máy có adapter Bluetooth.
    pub bt_present: bool,
    pub bt_radio: Option<bool>,
    /// Thiết bị âm thanh Bluetooth đang nối.
    pub bt_device: Option<String>,
    /// (phần trăm, tắt tiếng).
    pub volume: Option<(u8, bool)>,
    /// (phần trăm, đang sạc); `None` = máy không có pin.
    pub battery: Option<(u8, bool)>,
    pub power_mode: Option<PowerMode>,
    /// (thứ 0=CN..6, ngày, tháng).
    pub date: (u8, u8, u8),
    /// Bài đang phát; `None` = không có app nhạc.
    pub media: Option<MediaInfo>,
    /// Hẹn giờ đang chạy; `None` = không có.
    pub timer: Option<TimerInfo>,
    /// Micro mặc định: Some(true) = đang tắt; None = chưa đọc / không có micro.
    pub mic_muted: Option<bool>,
    /// Đang giữ máy thức (trạng thái của chính WindyPill).
    pub awake: bool,
    /// Clipboard có chữ để đổi kiểu chữ không (ô Text Transform).
    pub clip: ClipState,
    /// Loa ra / micro đang hoạt động (đánh dấu cái mặc định); `None` = chưa đọc.
    pub outputs: Option<Vec<OutputDevice>>,
    pub inputs: Option<Vec<OutputDevice>>,
    /// Độ sáng màn hình laptop.
    pub brightness: Brightness,
}

/// Độ sáng màn hình laptop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brightness {
    /// Chưa đọc.
    #[default]
    Pending,
    /// Màn hình không chỉnh được từ máy.
    Unsupported,
    /// Phần trăm 0..=100.
    Level(u8),
}

/// Trạng thái ô Text Transform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClipState {
    /// Clipboard có chữ, chưa chuyển.
    #[default]
    Ready,
    /// Vừa chuyển xong.
    Done,
    /// Clipboard không có chữ (ảnh, tệp, trống).
    NoText,
}

/// Bài của phiên nhạc hiện tại (SMTC).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

/// Lệnh điều khiển nhạc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Prev,
}

/// Hẹn giờ đang chạy: tổng số phút và giờ xong (giờ, phút cục bộ; `None` khi mới đặt, chưa biết).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimerInfo {
    pub minutes: u32,
    pub ends_at: Option<(u8, u8)>,
    /// Số giây còn lại (app cập nhật mỗi giây khi đang chạy); None = chưa biết.
    pub remaining_secs: Option<u32>,
}

/// mm:ss (hoặc h:mm:ss từ 1 giờ) của số giây còn lại.
pub fn countdown_text(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

/// Số phút của hẹn giờ bấm ô (không chọn): kiểu Pomodoro ngắn.
pub const TIMER_DEFAULT_MIN: u32 = 25;

/// Phần đọc ở luồng phụ khi dashboard mở. `apply` ghi đè toàn bộ các trường này (kết quả đọc là đầy đủ:
/// `ssid: None` nghĩa là không nối).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnapshotFill {
    pub media: Option<MediaInfo>,
    pub wifi_radio: Option<bool>,
    pub ssid: Option<String>,
    pub bt_radio: Option<bool>,
    pub bt_device: Option<String>,
    pub volume: Option<(u8, bool)>,
    pub power_mode: Option<PowerMode>,
    pub mic_muted: Option<bool>,
    pub outputs: Vec<OutputDevice>,
    pub inputs: Vec<OutputDevice>,
    pub brightness: Option<u8>,
}

impl SysSnapshot {
    pub fn apply(&mut self, f: SnapshotFill) {
        self.wifi_radio = f.wifi_radio;
        self.ssid = f.ssid;
        self.bt_radio = f.bt_radio;
        self.bt_device = f.bt_device;
        self.volume = f.volume;
        self.power_mode = f.power_mode;
        self.media = f.media;
        self.mic_muted = f.mic_muted;
        self.outputs = Some(f.outputs);
        self.inputs = Some(f.inputs);
        self.brightness = f.brightness.map_or(Brightness::Unsupported, Brightness::Level);
    }
}

/// Một ô trên trang Điều khiển nhanh. `icon` là SVG.
#[derive(Clone, Debug, PartialEq)]
pub struct TileSpec {
    pub module: ModuleId,
    pub icon: String,
    pub title: String,
    pub subtitle: String,
}

/// Lệnh chạy được từ tìm kiếm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Mở bảng (hoặc trang Settings) của module.
    Open(ModuleId),
    WifiRadio(bool),
    BtRadio(bool),
    Mute(bool),
    Power(PowerMode),
    Media(MediaCmd),
    /// Đặt hẹn giờ `n` phút; `None` = huỷ.
    Timer(Option<u32>),
    /// Tắt (	rue) / bật (alse) tiếng micro.
    MicMute(bool),
    /// Bật (	rue) / tắt giữ máy thức.
    Awake(bool),
    /// Đổi kiểu chữ của clipboard (chỉ còn chữ thuần).
    Text(TextCase),
    /// Chọn loa ra / micro thứ `n` trong snapshot làm mặc định.
    Output(u8),
    Input(u8),
}

/// Kiểu chữ của Text Transform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextCase {
    /// `ABC`
    Upper,
    /// `abc`
    Lower,
    /// `Abc Abc`: viết hoa chữ cái đầu mỗi từ.
    Title,
    /// `Abc. Abc`: chỉ viết hoa chữ đầu mỗi câu, giữ nguyên phần còn lại.
    Sentence,
}

impl TextCase {
    /// Đổi kiểu chữ (Unicode: `ă ơ ư` thành `Ă Ơ Ư`).
    pub fn apply(self, s: &str) -> String {
        match self {
            TextCase::Upper => s.to_uppercase(),
            TextCase::Lower => s.to_lowercase(),
            TextCase::Sentence => {
                let mut out = String::with_capacity(s.len());
                // `start`: chữ cái kế tiếp mở đầu một câu; `term`: vừa gặp . ! ? … (câu mới bắt đầu sau khoảng trắng).
                let (mut start, mut term) = (true, false);
                for c in s.chars() {
                    if c == '\n' {
                        (start, term) = (true, false);
                        out.push(c);
                    } else if c.is_whitespace() {
                        start |= term;
                        out.push(c);
                    } else if matches!(c, '.' | '!' | '?' | '…') {
                        term = true;
                        out.push(c);
                    } else {
                        if start && c.is_alphabetic() {
                            out.extend(c.to_uppercase());
                        } else {
                            out.push(c);
                        }
                        if c.is_alphanumeric() {
                            start = false;
                        }
                        term = false;
                    }
                }
                out
            }
            TextCase::Title => {
                let mut out = String::with_capacity(s.len());
                let mut start = true;
                for c in s.chars() {
                    if c.is_alphanumeric() || c == '\'' || c == '’' {
                        if start && c.is_alphabetic() {
                            out.extend(c.to_uppercase());
                        } else {
                            out.extend(c.to_lowercase());
                        }
                        start = false;
                    } else {
                        out.push(c);
                        start = true;
                    }
                }
                out
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommandSpec {
    pub cmd: Cmd,
    pub title: String,
    /// Tên module (dòng phụ của hàng lệnh, cũng dùng để khớp).
    pub module_title: &'static str,
}

/// Tên hiển thị của module.
pub fn title(id: ModuleId) -> &'static str {
    match id {
        WIFI => "Wi-Fi",
        BLUETOOTH => "Bluetooth",
        VOLUME => "Âm lượng",
        BATTERY => "Pin",
        CLOCK => "Đồng hồ",
        MEDIA => "Nhạc",
        TIMER => "Hẹn giờ",
        MIC => "Micro",
        AWAKE => "Giữ máy thức",
        TEXTFX => "Text Transform",
        SCREENSHOT => "Chụp màn hình",
        BRIGHTNESS => "Độ sáng",
        AUDIO_OUT => "Audio out",
        AUDIO_IN => "Audio in",
        ModuleId(other) => other,
    }
}

const CLOCK_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/></svg>"##;

const NOTE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V5l11-2v13"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="17.5" cy="16" r="2.5"/></svg>"##;

pub const TIMER_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3h12M6 21h12M7 3c0 5 5 6 5 9s-5 4-5 9M17 3c0 5-5 6-5 9s5 4 5 9"/></svg>"##;

const MIC_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/></svg>"##;

const MIC_OFF_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21M3 3l18 18"/></svg>"##;

const AWAKE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M7 17h10a4 4 0 0 0 .5-8 5.5 5.5 0 0 0-10.7 1A3.6 3.6 0 0 0 7 17z"/></svg>"##;


/// Text Transform: chữ "Aa".
const TEXT_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 18L8 6l5 12M4.8 14h6.4"/><path d="M15 18v-6.5a2.5 2.5 0 0 1 5 0V18M15 15h5"/></svg>"##;

/// Vừa đổi xong: dấu tích.
const TEXT_DONE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>"##;

/// Clipboard không có chữ: "Aa" mờ.
const TEXT_OFF_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" opacity="0.4"><path d="M3 18L8 6l5 12M4.8 14h6.4"/><path d="M15 18v-6.5a2.5 2.5 0 0 1 5 0V18M15 15h5"/></svg>"##;
const SHOT_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16"/><circle cx="12" cy="12" r="3.2"/></svg>"##;

pub const SUN_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2.5V5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3L7 7M17 17l1.7 1.7M18.7 5.3L17 7M7 17l-1.7 1.7"/></svg>"##;

const HEADPHONE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 18v-6a8 8 0 0 1 16 0v6"/><rect x="4" y="14" width="4" height="6" rx="1.5"/><rect x="16" y="14" width="4" height="6" rx="1.5"/></svg>"##;

/// Ô đầu vào: micro kèm mũi tên đổi (phân biệt với ô tắt/bật Micro).
const MIC_SWAP_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="3" width="6" height="11" rx="3"/><path d="M2.5 11a5.5 5.5 0 0 0 11 0M8 16.5V21M15 8h6l-2-2M21 13h-6l2 2"/></svg>"##;

/// Làm mờ icon (ô không bấm được).
fn dim(svg: &str) -> String {
    svg.replacen("<svg ", "<svg opacity=\"0.4\" ", 1)
}

/// Ô loa ra / micro: tên thiết bị mặc định; mờ khi không có thiết bị.
fn device_tile(icon: &str, list: &Option<Vec<OutputDevice>>) -> (String, String) {
    let Some(list) = list else { return (icon.to_owned(), PENDING.to_owned()) };
    let name = list.iter().find(|d| d.is_default).or_else(|| list.first()).map(|d| d.name.clone());
    let icon = if list.is_empty() { dim(icon) } else { icon.to_owned() };
    (icon, name.unwrap_or_else(|| "Không có thiết bị".to_owned()))
}

const WEEKDAYS:[&str; 7] = ["Chủ nhật", "Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy"];

/// Ô của module; `None` khi máy không có phần cứng (Bluetooth không adapter, Pin không pin) hoặc id lạ.
pub fn tile(id: ModuleId, s: &SysSnapshot) -> Option<TileSpec> {
    let (icon, subtitle) = match id {
        WIFI => {
            let sub = match (s.wifi_radio, &s.ssid) {
                (None, _) => PENDING.to_owned(),
                (Some(false), _) => "Tắt".to_owned(),
                (Some(true), Some(ssid)) => ssid.clone(),
                (Some(true), None) => "Chưa kết nối".to_owned(),
            };
            (wifi_svg(3, false), sub)
        }
        BLUETOOTH => {
            if !s.bt_present {
                return None;
            }
            let (glyph, sub) = match (s.bt_radio, &s.bt_device) {
                (Some(false), _) => (BtGlyph::Off, "Tắt".to_owned()),
                (_, Some(dev)) => (BtGlyph::Connected, dev.clone()),
                (Some(true), None) => (BtGlyph::On, "Bật".to_owned()),
                (None, None) => (BtGlyph::On, PENDING.to_owned()),
            };
            (bluetooth_svg(glyph), sub)
        }
        VOLUME => match s.volume {
            None => (volume_svg(1.0, false), PENDING.to_owned()),
            Some((v, true)) => (volume_svg(f32::from(v) / 100.0, true), "Tắt tiếng".to_owned()),
            Some((v, false)) => (volume_svg(f32::from(v) / 100.0, false), format!("{v}%")),
        },
        BATTERY => {
            let (pct, charging) = s.battery?;
            let sub = if charging { format!("{pct}% · Đang sạc") } else { format!("{pct}%") };
            (battery_svg(pct, charging), sub)
        }
        CLOCK => {
            let (wd, day, month) = s.date;
            let sub = match WEEKDAYS.get(usize::from(wd)) {
                Some(name) if day > 0 => format!("{name}, {day}/{month}"),
                _ => PENDING.to_owned(),
            };
            (CLOCK_SVG.to_owned(), sub)
        }
        MEDIA => {
            let sub = match &s.media {
                None => "Không có nhạc".to_owned(),
                Some(m) if m.artist.is_empty() => m.title.clone(),
                Some(m) => format!("{} · {}", m.title, m.artist),
            };
            (NOTE_SVG.to_owned(), sub)
        }
        TIMER => {
            let sub = match s.timer {
                None => format!("Chạm để đặt {TIMER_DEFAULT_MIN} phút"),
                Some(TimerInfo { remaining_secs: Some(s), .. }) => format!("Còn {}", countdown_text(s)),
                Some(TimerInfo { ends_at: Some((h, m)), .. }) => format!("Xong lúc {h:02}:{m:02}"),
                Some(TimerInfo { minutes, .. }) => format!("Đã đặt {minutes} phút"),
            };
            (TIMER_SVG.to_owned(), sub)
        }
        MIC => match s.mic_muted {
            None => return None,
            Some(true) => (MIC_OFF_SVG.to_owned(), "Đã tắt".to_owned()),
            Some(false) => (MIC_SVG.to_owned(), "Đang bật".to_owned()),
        },
        AWAKE => {
            let sub = if s.awake { "Đang giữ thức" } else { "Chạm để giữ thức" };
            (AWAKE_SVG.to_owned(), sub.to_owned())
        }
        TEXTFX => match s.clip {
            ClipState::Ready => (TEXT_SVG.to_owned(), "Clipboard".to_owned()),
            ClipState::Done => (TEXT_DONE_SVG.to_owned(), "Đã xong".to_owned()),
            ClipState::NoText => (TEXT_OFF_SVG.to_owned(), "Clipboard trống".to_owned()),
        },
        SCREENSHOT => (SHOT_SVG.to_owned(), "Chọn vùng".to_owned()),
        BRIGHTNESS => match s.brightness {
            Brightness::Pending => (SUN_SVG.to_owned(), PENDING.to_owned()),
            Brightness::Unsupported => (dim(SUN_SVG), "Không chỉnh được".to_owned()),
            Brightness::Level(v) => (SUN_SVG.to_owned(), format!("{v}%")),
        },
        AUDIO_OUT => device_tile(HEADPHONE_SVG, &s.outputs),
        AUDIO_IN => device_tile(MIC_SWAP_SVG, &s.inputs),
        _ => return None,
    };
    Some(TileSpec { module: id, icon, title: title(id).to_owned(), subtitle })
}

/// Lệnh của module theo trạng thái hiện tại: luôn có `Mở <tên>` (khi module có ô), rồi các lệnh hợp trạng thái.
/// Bật/tắt chưa rõ trạng thái thì không đưa ra; chế độ pin chưa rõ thì đưa cả ba.
pub fn commands(id: ModuleId, s: &SysSnapshot) -> Vec<CommandSpec> {
    if tile(id, s).is_none() {
        return Vec::new();
    }
    let module_title = title(id);
    let spec = |cmd: Cmd, t: &str| CommandSpec { cmd, title: t.to_owned(), module_title };
    let open = match id {
        SCREENSHOT => module_title.to_owned(),
        _ => format!("Mở {module_title}"),
    };
    let mut out = vec![CommandSpec { cmd: Cmd::Open(id), title: open, module_title }];
    match id {
        WIFI => match s.wifi_radio {
            Some(true) => out.push(spec(Cmd::WifiRadio(false), "Tắt Wi-Fi")),
            Some(false) => out.push(spec(Cmd::WifiRadio(true), "Bật Wi-Fi")),
            None => {}
        },
        BLUETOOTH => match s.bt_radio {
            Some(true) => out.push(spec(Cmd::BtRadio(false), "Tắt Bluetooth")),
            Some(false) => out.push(spec(Cmd::BtRadio(true), "Bật Bluetooth")),
            None => {}
        },
        VOLUME => match s.volume {
            Some((_, false)) => out.push(spec(Cmd::Mute(true), "Tắt tiếng")),
            Some((_, true)) => out.push(spec(Cmd::Mute(false), "Bật tiếng")),
            None => {}
        },
        BATTERY => {
            for (mode, t) in [
                (PowerMode::Saver, "Chế độ pin: Tiết kiệm"),
                (PowerMode::Balanced, "Chế độ pin: Cân bằng"),
                (PowerMode::Performance, "Chế độ pin: Hiệu năng cao"),
            ] {
                if s.power_mode != Some(mode) {
                    out.push(spec(Cmd::Power(mode), t));
                }
            }
        }
        MEDIA => {
            if let Some(m) = &s.media {
                out.push(spec(Cmd::Media(MediaCmd::PlayPause), if m.playing { "Nhạc: Dừng" } else { "Nhạc: Phát" }));
                out.push(spec(Cmd::Media(MediaCmd::Next), "Nhạc: Bài sau"));
                out.push(spec(Cmd::Media(MediaCmd::Prev), "Nhạc: Bài trước"));
            }
        }
        TIMER => {
            if s.timer.is_some() {
                out.push(spec(Cmd::Timer(None), "Huỷ hẹn giờ"));
            }
            for (n, t) in [(5, "Hẹn giờ 5 phút"), (10, "Hẹn giờ 10 phút"), (25, "Hẹn giờ 25 phút (Pomodoro)"), (60, "Hẹn giờ 1 giờ")] {
                out.push(spec(Cmd::Timer(Some(n)), t));
            }
        }
        MIC => match s.mic_muted {
            Some(false) => out.push(spec(Cmd::MicMute(true), "Tắt micro")),
            Some(true) => out.push(spec(Cmd::MicMute(false), "Bật micro")),
            None => {}
        },
        AWAKE => out.push(if s.awake { spec(Cmd::Awake(false), "Tắt giữ máy thức") } else { spec(Cmd::Awake(true), "Giữ máy thức") }),
        TEXTFX => {
            out.push(spec(Cmd::Text(TextCase::Upper), "Viết hoa clipboard (UPPERCASE)"));
            out.push(spec(Cmd::Text(TextCase::Lower), "Viết thường clipboard (lowercase)"));
            out.push(spec(Cmd::Text(TextCase::Title), "Viết hoa chữ đầu mỗi từ trong clipboard (Capitalize)"));
            out.push(spec(Cmd::Text(TextCase::Sentence), "Viết hoa chữ đầu câu trong clipboard"));
        }
        AUDIO_OUT | AUDIO_IN => {
            let (list, what, cmd): (_, _, fn(u8) -> Cmd) =
                if id == AUDIO_OUT { (&s.outputs, "loa", Cmd::Output) } else { (&s.inputs, "micro", Cmd::Input) };
            for (i, d) in list.iter().flatten().enumerate().take(usize::from(u8::MAX)) {
                if !d.is_default {
                    out.push(spec(cmd(i as u8), &format!("Đổi {what}: {}", d.name)));
                }
            }
        }
        _ => {}
    }
    out
}

/// Chữ cái gốc của một ký tự thường (bỏ dấu tiếng Việt, `đ` → `d`).
fn base(c: char) -> char {
    const GROUPS: [(&str, char); 7] = [
        ("àáảãạăằắẳẵặâầấẩẫậ", 'a'),
        ("èéẻẽẹêềếểễệ", 'e'),
        ("ìíỉĩị", 'i'),
        ("òóỏõọôồốổỗộơờớởỡợ", 'o'),
        ("ùúủũụưừứửữự", 'u'),
        ("ỳýỷỹỵ", 'y'),
        ("đ", 'd'),
    ];
    GROUPS.iter().find(|(set, _)| set.contains(c)).map_or(c, |(_, b)| *b)
}

/// Dạng so khớp: chữ thường, bỏ dấu tiếng Việt (cả dạng dựng sẵn lẫn dấu tổ hợp U+0300–U+036F), bỏ `-` và
/// khoảng trắng.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| *c != '-' && !c.is_whitespace() && !('\u{0300}'..='\u{036F}').contains(c))
        .map(base)
        .collect()
}

/// Hạng khớp: 0 khớp đầu tên, 1 chứa trong tên, 2 chứa trong chữ phụ (từ khoá, tên app…); `None` không khớp
/// (kể cả khi chuỗi tìm rỗng). `query_folded` đã qua `fold`.
pub fn rank(query_folded: &str, title: &str, secondary: &str) -> Option<u8> {
    if query_folded.is_empty() {
        return None;
    }
    let t = fold(title);
    if t.starts_with(query_folded) {
        Some(0)
    } else if t.contains(query_folded) {
        Some(1)
    } else if fold(secondary).contains(query_folded) {
        Some(2)
    } else {
        None
    }
}

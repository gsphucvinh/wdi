//! Năm module lõi: ô trang Điều khiển nhanh (icon, tên, dòng phụ) và lệnh cho tìm kiếm, cùng phép so khớp
//! không dấu dùng chung cho tìm kiếm đa năng.

use super::registry::{
    ModuleId, AUDIO_IN, AUDIO_OUT, AWAKE, BATTERY, BLUETOOTH, BRIGHTNESS, CLOCK, MEDIA, MIC, SCREENSHOT, SHUTDOWN, TEXTFX, TIMER, VOLUME,
    WIFI, OCR, PICKCOLOR, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL,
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
    /// Đủ file OCR cạnh exe (ô Trích chữ).
    pub ocr_ready: bool,
    /// Giờ (giờ, phút cục bộ) máy sẽ tắt theo lịch đã hẹn; `None` = không hẹn.
    pub shutdown_at: Option<(u8, u8)>,
    /// Đang bấm giờ / ghi âm / quay màn hình (trạng thái của chính WindyPill).
    pub stopwatch_on: bool,
    pub recording: bool,
    pub screen_recording: bool,
    /// Số file đang nằm trên Kệ file.
    pub shelf_count: usize,
    /// Đang tải media.
    pub mediadl_on: bool,
}

/// Tool này đang chạy ngầm không.
pub fn is_running(id: ModuleId, s: &SysSnapshot) -> bool {
    match id {
        TIMER => s.timer.is_some(),
        SHUTDOWN => s.shutdown_at.is_some(),
        STOPWATCH => s.stopwatch_on,
        RECORDER => s.recording,
        SCREENREC => s.screen_recording,
        MEDIADL => s.mediadl_on,
        AWAKE => s.awake,
        _ => false,
    }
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
    /// Clipboard không có chữ (ảnh, tệp, trống).
    NoText,
}

/// Bài của phiên nhạc hiện tại (SMTC).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Khoá ảnh bìa trong cache icon của island; `None` = phiên không có ảnh.
    pub art: Option<u64>,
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

/// Số phút gõ vào ô hẹn tắt máy: số nguyên 1..=1440 (tối đa một ngày), bỏ khoảng trắng hai đầu.
pub fn shutdown_minutes(text: &str) -> Option<u32> {
    text.trim().parse::<u32>().ok().filter(|m| (1..=24 * 60).contains(m))
}

/// Lịch tắt đã lưu còn hiệu lực không (giây Unix): chưa tới giờ `at`, và máy chưa khởi động lại từ lúc đặt
/// `set_at` (`boot` = lúc khởi động). Tắt máy kiểu Fast Startup giữ nguyên đồng hồ khởi động, nên còn cần
/// `same_logon`: vẫn đúng phiên đăng nhập lúc đặt.
pub fn pending_shutdown(at: u64, set_at: u64, now: u64, boot: u64, same_logon: bool) -> Option<u64> {
    (same_logon && at > now && set_at >= boot).then_some(at)
}

/// Sau khi huỷ, có xoá lịch đã lưu không: chỉ khi Windows huỷ được (`None`) hoặc báo không có lịch nào
/// (1116 `ERROR_NO_SHUTDOWN_IN_PROGRESS`). Lỗi khác thì máy vẫn sẽ tắt, ô phải còn báo.
pub fn cancel_clears_plan(win32_error: Option<u32>) -> bool {
    matches!(win32_error, None | Some(1116))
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
    /// Tắt (`true`) / bật (`false`) tiếng micro.
    MicMute(bool),
    /// Bật (`true`) / tắt giữ máy thức.
    Awake(bool),
    /// Đổi kiểu chữ của clipboard (chỉ còn chữ thuần).
    Text(TextCase),
    /// Chọn loa ra / micro thứ `n` trong snapshot làm mặc định.
    Output(u8),
    Input(u8),
    /// Lấy màu trên màn hình.
    PickColor,
    /// Hẹn tắt máy sau `n` phút; `None` = huỷ lịch.
    Shutdown(Option<u32>),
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
    /// Từ khác để tìm ra lệnh (tên cũ, tiếng Anh), không hiện.
    pub keywords: &'static str,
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
        OCR => "Image to text",
        PICKCOLOR => "Lấy màu",
        SHUTDOWN => "Hẹn tắt máy",
        RULER => "Thước đo",
        DOWNLOADS => "Tải xuống",
        CLAUDE => "Claude",
        BOOKMARKS => "Dấu trang",
        STOPWATCH => "Bấm giờ",
        RECORDER => "Ghi âm",
        RESIZE => "Chỉnh ảnh",
        SCREENREC => "Quay màn hình",
        CLIPHIST => "Clipboard",
        SHELF => "Kệ file",
        MEDIADL => "Tải media",
        ModuleId(other) => other,
    }
}

/// Icon Lucide 1.89.0 (ISC, xem `THIRD-PARTY-NOTICES.md`): chỉ chép phần thân, nét 1.8 như các glyph khác.
macro_rules! lucide {
    ($body:literal) => {
        concat!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"##, $body, "</svg>")
    };
}

/// Như `lucide!` nhưng mờ (ô không bấm được).
macro_rules! lucide_dim {
    ($body:literal) => {
        concat!(r##"<svg opacity="0.4" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"##, $body, "</svg>")
    };
}

const CLOCK_SVG: &str = lucide!(r##"<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>"##);

const NOTE_SVG: &str = lucide!(r##"<path d="M21 16V3a1 1 0 0 0-1.28-.96l-10 2.917a1 1 0 0 0-.72.96V19"/><circle cx="18" cy="16" r="3"/><circle cx="6" cy="19" r="3"/>"##);

pub const TIMER_SVG: &str = lucide!(r##"<path d="M5 22h14"/><path d="M5 2h14"/><path d="M17 22v-4.172a2 2 0 0 0-.586-1.414L12 12l-4.414 4.414A2 2 0 0 0 7 17.828V22"/><path d="M7 2v4.172a2 2 0 0 0 .586 1.414L12 12l4.414-4.414A2 2 0 0 0 17 6.172V2"/>"##);

const MIC_SVG: &str = lucide!(r##"<path d="M12 19v3"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><rect x="9" y="2" width="6" height="13" rx="3"/>"##);

const MIC_OFF_SVG: &str = lucide!(r##"<path d="M12 19v3"/><path d="M15 9.34V5a3 3 0 0 0-5.68-1.33"/><path d="M16.95 16.95A7 7 0 0 1 5 12v-2"/><path d="M18.89 13.23A7 7 0 0 0 19 12v-2"/><path d="m2 2 20 20"/><path d="M9 9v3a3 3 0 0 0 5.12 2.12"/>"##);

const AWAKE_SVG: &str = lucide!(r##"<path d="M10 2v2"/><path d="M14 2v2"/><path d="M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1"/><path d="M6 2v2"/>"##);


/// Text Transform: chữ "Aa".
const TEXT_SVG: &str = lucide!(r##"<path d="m2 16 4.039-9.69a.5.5 0 0 1 .923 0L11 16"/><path d="M22 9v7"/><path d="M3.304 13h6.392"/><circle cx="18.5" cy="12.5" r="3.5"/>"##);

/// Clipboard không có chữ: "Aa" mờ.
const TEXT_OFF_SVG: &str = lucide_dim!(r##"<path d="m2 16 4.039-9.69a.5.5 0 0 1 .923 0L11 16"/><path d="M22 9v7"/><path d="M3.304 13h6.392"/><circle cx="18.5" cy="12.5" r="3.5"/>"##);
const SHOT_SVG: &str = lucide!(r##"<path d="M13.997 4a2 2 0 0 1 1.76 1.05l.486.9A2 2 0 0 0 18.003 7H20a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1.997a2 2 0 0 0 1.759-1.048l.489-.904A2 2 0 0 1 10.004 4z"/><circle cx="12" cy="13" r="3"/>"##);

pub const SUN_SVG: &str = lucide!(r##"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"##);

const HEADPHONE_SVG: &str = lucide!(r##"<path d="M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3"/>"##);

/// Ô đầu vào: micro cầm tay (phân biệt với ô tắt/bật Micro).
const MIC_SWAP_SVG: &str = lucide!(r##"<path d="m11 7.601-5.994 8.19a1 1 0 0 0 .1 1.298l.817.818a1 1 0 0 0 1.314.087L15.09 12"/><path d="M16.5 21.174C15.5 20.5 14.372 20 13 20c-2.058 0-3.928 2.356-6 2s-2.775-3.369-1.5-4.5"/><circle cx="16" cy="7" r="5"/>"##);

/// Trích chữ: khung quét quanh các dòng chữ.
const OCR_SVG: &str = lucide!(r##"<path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/><path d="M7 8h8"/><path d="M7 12h10"/><path d="M7 16h6"/>"##);

/// Lấy màu: ống hút.
const PICK_SVG: &str = lucide!(r##"<path d="m12 9-8.414 8.414A2 2 0 0 0 3 18.828v1.344a2 2 0 0 1-.586 1.414A2 2 0 0 1 3.828 21h1.344a2 2 0 0 0 1.414-.586L15 12"/><path d="m18 9 .4.4a1 1 0 1 1-3 3l-3.8-3.8a1 1 0 1 1 3-3l.4.4 3.4-3.4a1 1 0 1 1 3 3z"/><path d="m2 22 .414-.414"/>"##);

/// Hẹn tắt máy: biểu tượng nguồn.
pub(crate) const SHUTDOWN_SVG: &str = lucide!(r##"<path d="M12 2v10"/><path d="M18.4 6.6a9 9 0 1 1-12.77.04"/>"##);

/// Thước đo: thước kẻ chéo có vạch.
const RULER_SVG: &str = lucide!(r##"<path d="M21.3 15.3a2.4 2.4 0 0 1 0 3.4l-2.6 2.6a2.4 2.4 0 0 1-3.4 0L2.7 8.7a2.41 2.41 0 0 1 0-3.4l2.6-2.6a2.41 2.41 0 0 1 3.4 0Z"/><path d="m14.5 12.5 2-2"/><path d="m11.5 9.5 2-2"/><path d="m8.5 6.5 2-2"/><path d="m17.5 15.5 2-2"/>"##);

/// Tải xuống: mũi tên xuống khay.
const DOWNLOAD_SVG: &str = lucide!(r##"<path d="M12 15V3"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/>"##);

/// Claude: tia lấp lánh.
pub(crate) const CLAUDE_SVG: &str = lucide!(r##"<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z"/><path d="M20 2v4"/><path d="M22 4h-4"/><circle cx="4" cy="20" r="2"/>"##);

/// Dấu trang: dải đánh dấu.
const BOOKMARK_SVG: &str = lucide!(r##"<path d="M17 3a2 2 0 0 1 2 2v15a1 1 0 0 1-1.496.868l-4.512-2.578a2 2 0 0 0-1.984 0l-4.512 2.578A1 1 0 0 1 5 20V5a2 2 0 0 1 2-2z"/>"##);

/// Bấm giờ: đồng hồ bấm tay.
pub(crate) const STOPWATCH_SVG: &str = lucide!(r##"<line x1="10" x2="14" y1="2" y2="2"/><line x1="12" x2="15" y1="14" y2="11"/><circle cx="12" cy="14" r="8"/>"##);

/// Ghi âm: sóng âm.
pub(crate) const RECORDER_SVG: &str = lucide!(r##"<path d="M2 10v3"/><path d="M6 6v11"/><path d="M10 3v18"/><path d="M14 8v7"/><path d="M18 5v13"/><path d="M22 10v3"/>"##);

/// Chỉnh ảnh: khung cắt.
const RESIZE_SVG: &str = lucide!(r##"<path d="M6 2v14a2 2 0 0 0 2 2h14"/><path d="M18 22V8a2 2 0 0 0-2-2H2"/>"##);

pub(crate) const SCREENREC_SVG: &str = lucide!(r##"<path d="m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5"/><rect x="2" y="6" width="14" height="12" rx="2"/>"##);


const SHELF_SVG: &str = lucide!(r##"<polyline points="22 12 16 12 14 15 10 15 8 12 2 12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"##);
pub(crate) const MEDIADL_SVG: &str = lucide!(r##"<circle cx="12" cy="12" r="10"/><path d="M12 8v8"/><path d="m8 12 4 4 4-4"/>"##);
const CLIPHIST_SVG: &str = lucide!(r##"<rect width="8" height="4" x="8" y="2" rx="1" ry="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><path d="M12 11h4"/><path d="M12 16h4"/><path d="M8 11h.01"/><path d="M8 16h.01"/>"##);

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
                None => String::new(),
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
            let sub = if s.awake { "Bật" } else { "" };
            (AWAKE_SVG.to_owned(), sub.to_owned())
        }
        TEXTFX => match s.clip {
            ClipState::Ready => (TEXT_SVG.to_owned(), String::new()),
            ClipState::NoText => (TEXT_OFF_SVG.to_owned(), "Không có chữ".to_owned()),
        },
        SCREENSHOT => (SHOT_SVG.to_owned(), String::new()),
        BRIGHTNESS => match s.brightness {
            Brightness::Pending => (SUN_SVG.to_owned(), PENDING.to_owned()),
            Brightness::Unsupported => (dim(SUN_SVG), "Không chỉnh được".to_owned()),
            Brightness::Level(v) => (SUN_SVG.to_owned(), format!("{v}%")),
        },
        AUDIO_OUT => device_tile(HEADPHONE_SVG, &s.outputs),
        AUDIO_IN => device_tile(MIC_SWAP_SVG, &s.inputs),
        OCR if s.ocr_ready => (OCR_SVG.to_owned(), String::new()),
        OCR => (dim(OCR_SVG), "Thiếu bộ OCR".to_owned()),
        PICKCOLOR => (PICK_SVG.to_owned(), String::new()),
        RULER => (RULER_SVG.to_owned(), String::new()),
        DOWNLOADS => (DOWNLOAD_SVG.to_owned(), String::new()),
        CLAUDE => (CLAUDE_SVG.to_owned(), String::new()),
        BOOKMARKS => (BOOKMARK_SVG.to_owned(), String::new()),
        STOPWATCH => (STOPWATCH_SVG.to_owned(), String::new()),
        RECORDER => (RECORDER_SVG.to_owned(), String::new()),
        RESIZE => (RESIZE_SVG.to_owned(), String::new()),
        SCREENREC => (SCREENREC_SVG.to_owned(), String::new()),
        CLIPHIST => (CLIPHIST_SVG.to_owned(), String::new()),
        SHELF => (SHELF_SVG.to_owned(), if s.shelf_count > 0 { format!("{} file", s.shelf_count) } else { String::new() }),
        MEDIADL => (MEDIADL_SVG.to_owned(), if s.mediadl_on { "Đang tải".to_owned() } else { String::new() }),
        SHUTDOWN => {
            let sub = match s.shutdown_at {
                Some((h, m)) => format!("Tắt lúc {h:02}:{m:02}"),
                None => String::new(),
            };
            (SHUTDOWN_SVG.to_owned(), sub)
        }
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
    let also = |cmd: Cmd, t: &str, keywords| CommandSpec { cmd, title: t.to_owned(), module_title, keywords };
    let spec = |cmd: Cmd, t: &str| also(cmd, t, "");
    let (open, keywords) = match id {
        SCREENSHOT => (module_title.to_owned(), "screenshot"),
        OCR => (module_title.to_owned(), "ocr, trích chữ, đọc chữ"),
        PICKCOLOR => ("Lịch sử màu".to_owned(), ""),
        RULER => (module_title.to_owned(), "ruler, đo pixel"),
        _ => (format!("Mở {module_title}"), ""),
    };
    let mut out = vec![also(Cmd::Open(id), &open, keywords)];
    match id {
        PICKCOLOR => out.push(spec(Cmd::PickColor, "Lấy màu")),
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
                (PowerMode::Performance, "Chế độ pin: Hiệu suất"),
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
            for (n, t, k) in
                [(5, "Hẹn giờ 5 phút", ""), (10, "Hẹn giờ 10 phút", ""), (25, "Hẹn giờ 25 phút", "pomodoro"), (60, "Hẹn giờ 1 giờ", "")]
            {
                out.push(also(Cmd::Timer(Some(n)), t, k));
            }
        }
        SHUTDOWN => {
            if s.shutdown_at.is_some() {
                out.push(spec(Cmd::Shutdown(None), "Huỷ hẹn tắt máy"));
            }
            for (n, t) in [(30, "Hẹn tắt máy sau 30 phút"), (60, "Hẹn tắt máy sau 1 giờ")] {
                out.push(spec(Cmd::Shutdown(Some(n)), t));
            }
        }
        MIC => match s.mic_muted {
            Some(false) => out.push(spec(Cmd::MicMute(true), "Tắt micro")),
            Some(true) => out.push(spec(Cmd::MicMute(false), "Bật micro")),
            None => {}
        },
        AWAKE => out.push(if s.awake { spec(Cmd::Awake(false), "Tắt giữ máy thức") } else { spec(Cmd::Awake(true), "Giữ máy thức") }),
        TEXTFX => {
            out.push(also(Cmd::Text(TextCase::Upper), "Viết hoa clipboard", "uppercase"));
            out.push(also(Cmd::Text(TextCase::Lower), "Viết thường clipboard", "lowercase"));
            out.push(also(Cmd::Text(TextCase::Title), "Viết hoa chữ đầu mỗi từ", "capitalize, clipboard"));
            out.push(also(Cmd::Text(TextCase::Sentence), "Viết hoa chữ đầu câu", "sentence, clipboard"));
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

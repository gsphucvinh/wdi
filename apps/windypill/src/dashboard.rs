//! Dashboard (1b) phía app: dữ liệu ban đầu và việc nền của dashboard (đọc trạng thái, chạy lệnh nhanh) cùng sổ icon
//! app (icon nạp cho `Island::set_app_icons`). Logic model nằm ở `windypill_core::panel::dashboard`.

use std::collections::{HashMap, HashSet};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;
use windows::Win32::UI::WindowsAndMessaging::HICON;
use windypill_core::app_list::AppEntry;
use windypill_core::module::search::InstalledApp;
use windypill_core::module::{ClipState, Cmd, SnapshotFill, SysSnapshot, TimerInfo};
use windypill_core::panel::battery::ModeState;
use windypill_core::panel::bluetooth::{BtDevice, BtKind};
use windypill_core::panel::dashboard::icon_key;
use windypill_core::panel::widgets::Row;
use windypill_platform::radios::{radio_state, set_radio, RadioKind};
use windypill_platform::{audio, bluetooth as btsys, power, sysstatus, wlan, AppIcons};
use windypill_render::IconImage;

use crate::log::log_line;

/// Phần trạng thái đọc rẻ, đồng bộ ở luồng giao diện lúc mở dashboard: pin và ngày. Phần còn lại (radio, mạng,
/// thiết bị, âm lượng, chế độ pin) hiện `…` tới khi `read_fill` về.
pub fn initial_snapshot(bt_present: bool, timer: Option<TimerInfo>) -> SysSnapshot {
    let t = unsafe { GetLocalTime() };
    SysSnapshot {
        bt_present,
        timer,
        clip: if windypill_platform::plain_text::has_text() { ClipState::Ready } else { ClipState::NoText },
        awake: windypill_platform::awake::is_on(),
        ocr_ready: windypill_platform::ocr::available(),
        battery: sysstatus::battery(),
        date: (t.wDayOfWeek as u8, t.wDay as u8, t.wMonth as u8),
        ..SysSnapshot::default()
    }
}

/// Phần trăm 0..=100 của mức âm lượng 0..=1 (không `f32::clamp`).
pub fn percent(level: f32) -> u8 {
    (level * 100.0).round().max(0.0).min(100.0) as u8
}

/// Tên thiết bị Bluetooth đang nối cho dòng phụ của ô: ưu tiên thiết bị âm thanh (spec), không có thì thiết bị đầu
/// tiên đang nối.
pub fn pick_bt_device(devices: &[BtDevice]) -> Option<String> {
    let connected = || devices.iter().filter(|d| d.connected);
    connected().find(|d| d.kind == BtKind::Audio).or_else(|| connected().next()).map(|d| d.name.clone())
}

/// Đọc phần trạng thái còn thiếu (chặn: WinRT, WLAN, Core Audio) — chỉ gọi ở luồng phụ.
pub fn read_fill() -> SnapshotFill {
    let bt_radio = radio_state(RadioKind::Bluetooth);
    let bt_device = if bt_radio == Some(true) { pick_bt_device(&btsys::paired_devices()) } else { None };
    SnapshotFill {
        media: windypill_platform::media::read(),
        wifi_radio: radio_state(RadioKind::Wifi),
        ssid: wlan::current_ssid(),
        bt_radio,
        bt_device,
        volume: audio::master().map(|(level, muted)| (percent(level), muted)),
        mic_muted: audio::mic_muted(),
        // Không đổi được thiết bị mặc định (`IPolicyConfig`): ô hiện "Không có thiết bị".
        outputs: if audio::can_switch_output() { audio::outputs() } else { Vec::new() },
        inputs: if audio::can_switch_output() { audio::inputs() } else { Vec::new() },
        brightness: windypill_platform::brightness::read(),
        power_mode: match power::power_mode() {
            ModeState::Mode(m) => Some(m),
            _ => None,
        },
    }
}

/// Chạy lệnh nhanh của tìm kiếm (chặn): `true` khi hệ thống nhận. `Cmd::Open` không phải lệnh nhanh.
pub fn run_quick(cmd: Cmd) -> bool {
    let r = match cmd {
        Cmd::WifiRadio(on) => set_radio(RadioKind::Wifi, on),
        Cmd::BtRadio(on) => set_radio(RadioKind::Bluetooth, on),
        Cmd::Mute(m) => audio::set_mute(m),
        Cmd::Power(mode) => power::set_power_mode(mode),
        // Nhạc và hẹn giờ chạy qua `Action::Media` / `Action::SetTimer`, không qua đường lệnh nhanh.
        Cmd::Open(_) | Cmd::Media(_) | Cmd::Timer(_) | Cmd::MicMute(_) | Cmd::Awake(_) | Cmd::Text(_) | Cmd::Output(_) | Cmd::Input(_) | Cmd::PickColor | Cmd::Shutdown(_) => {
            return false
        }
    };
    match r {
        Ok(()) => true,
        Err(e) => {
            log_line(&format!("quick_failed {cmd:?} {e}"));
            false
        }
    }
}

/// Khoá icon mà các hàng đang cần (ô app, hàng kết quả).
pub fn wanted_icons(rows: &[Row]) -> Vec<u64> {
    let mut keys = Vec::new();
    for r in rows {
        match r {
            Row::AppStrip { apps, .. } => keys.extend(apps.iter().map(|a| a.icon)),
            // Khoá giữ chỗ (tệp, thư mục) không có bitmap để nạp: bộ vẽ dùng SVG mặc định.
            Row::Result { icon: Some(k), .. } if *k > windypill_core::panel::dashboard::ICON_PLACEHOLDER_MAX => keys.push(*k),
            Row::Track { art: Some(k), .. } => keys.push(*k),
            _ => {}
        }
    }
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// Nguồn của `search_sources::icon_for`: đường dẫn exe dùng nguyên, AUMID / mã mở app → `shell:AppsFolder\…`.
pub fn icon_source(key_or_launch: &str) -> String {
    if key_or_launch.contains(":\\") || key_or_launch.starts_with("\\\\") || key_or_launch.starts_with("shell:") {
        key_or_launch.to_owned()
    } else {
        format!("shell:AppsFolder\\{key_or_launch}")
    }
}

/// Nguồn giả của ảnh bìa: lớp app đọc từ SMTC thay vì từ shell.
pub const ART_SOURCE: &str = "media-art:";

/// Việc cần làm sau `IconBook::plan`.
#[derive(Default)]
pub struct IconPlan {
    /// Tập icon mới cho `Island::set_app_icons` (`None` = không đổi so với lần gửi trước).
    pub images: Option<Vec<IconImage>>,
    /// (khoá, nguồn) cần nạp ở luồng phụ (`icon_for` chặn).
    pub load: Vec<(u64, String)>,
}

/// Sổ icon của dashboard: icon exe của app đang mở (đọc đồng bộ, như icon khay), icon nạp ở luồng phụ cho app đã cài
/// và app không có icon exe riêng (vd. File Explorer). Chỉ sống khi dashboard mở (`clear` khi đóng).
pub struct IconBook {
    open: AppIcons,
    px: i32,
    /// Icon nạp ở luồng phụ (sở hữu, `DestroyIcon` khi `clear`).
    loaded: HashMap<u64, isize>,
    /// Khoá → nguồn cho icon nạp ở luồng phụ (app đã cài theo `InstalledApps`).
    sources: HashMap<u64, String>,
    pending: HashSet<u64>,
    /// Khoá nạp thất bại (không có icon): không thử lại tới khi dashboard đóng.
    failed: HashSet<u64>,
    /// Khoá đã đã gửi cho island lần gần nhất.
    sent: Vec<u64>,
}

impl IconBook {
    pub fn new() -> Self {
        Self {
            open: AppIcons::default(),
            px: 0,
            loaded: HashMap::new(),
            sources: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            sent: Vec::new(),
        }
    }

    /// Danh sách app đã cài vừa về: nhớ nguồn icon của từng app theo khoá.
    pub fn note_installed(&mut self, apps: &[InstalledApp]) {
        for a in apps {
            self.sources.insert(icon_key(&a.launch), icon_source(&a.launch));
        }
    }

    /// Ảnh bìa bài đang phát có khoá riêng theo bài, nạp ở luồng phụ như icon app đã cài.
    pub fn note_art(&mut self, rows: &[Row]) {
        for r in rows {
            if let Row::Track { art: Some(k), .. } = r {
                self.sources.insert(*k, ART_SOURCE.to_owned());
            }
        }
    }

    /// Island dựng lại đồ hoạ (mất GPU) hay đổi DPI: gửi lại mọi icon.
    pub fn forget_sent(&mut self) {
        self.sent.clear();
    }

    /// Đổi cỡ icon (DPI): bỏ icon exe cỡ cũ.
    fn set_px(&mut self, px: i32) {
        if px != self.px {
            self.px = px;
            self.sent.clear();
        }
    }

    /// Tính việc cho tập khoá `wanted` (từ `wanted_icons`). `px` = cỡ icon app (44 DIP theo DPI).
    pub fn plan(&mut self, wanted: &[u64], apps: &[AppEntry], px: i32) -> IconPlan {
        self.set_px(px);
        let mut images = Vec::new();
        let mut keys = Vec::new();
        let mut load = Vec::new();
        let by_key: HashMap<u64, &AppEntry> = apps.iter().map(|a| (icon_key(&a.app_key), a)).collect();
        for &key in wanted {
            if let Some(&h) = self.loaded.get(&key) {
                images.push(IconImage { id: 0, key, hicon: h });
                keys.push(key);
                continue;
            }
            let from_exe = by_key.get(&key).and_then(|a| {
                let wid = a.windows.first()?.wid;
                self.open.for_window(HWND(wid as *mut _), px)
            });
            if let Some((_, hicon)) = from_exe {
                images.push(IconImage { id: 0, key, hicon });
                keys.push(key);
                continue;
            }
            // Không có icon exe (app vỏ như File Explorer) hoặc app đã cài: nạp ở luồng phụ.
            let source = by_key.get(&key).map(|a| icon_source(&a.app_key)).or_else(|| self.sources.get(&key).cloned());
            if let Some(src) = source {
                if !self.failed.contains(&key) && self.pending.insert(key) {
                    load.push((key, src));
                }
            }
        }
        // Chủ icon exe: chỉ cửa sổ còn trong danh sách (bỏ cache của app đã đóng hết cửa sổ).
        let owners: Vec<isize> = apps.iter().flat_map(|a| a.windows.iter().map(|w| w.wid)).collect();
        self.open.retain_owners(&owners, px);
        let images = (keys != self.sent).then(|| {
            self.sent = keys;
            images
        });
        IconPlan { images, load }
    }

    /// Icon nạp xong ở luồng phụ (`None` = không có). Trả `true` khi có icon mới cần gửi cho island.
    pub fn loaded(&mut self, key: u64, hicon: Option<isize>) -> bool {
        self.pending.remove(&key);
        if hicon.is_none() {
            self.failed.insert(key);
        }
        match hicon {
            Some(h) => {
                if let Some(old) = self.loaded.insert(key, h) {
                    destroy(old);
                }
                true
            }
            None => false,
        }
    }

    /// Dashboard đóng: bỏ mọi thứ (HICON, cache icon exe, danh sách nguồn).
    pub fn clear(&mut self) {
        for (_, h) in self.loaded.drain() {
            destroy(h);
        }
        self.open.retain_owners(&[], self.px);
        self.sources.clear();
        self.pending.clear();
        self.failed.clear();
        self.sent.clear();
    }

    /// Còn giữ gì không (để app biết có cần `set_app_icons(&[])`).
    pub fn is_idle(&self) -> bool {
        self.loaded.is_empty() && self.sent.is_empty() && self.sources.is_empty() && self.pending.is_empty() && self.failed.is_empty()
    }
}

fn destroy(h: isize) {
    unsafe {
        let _ = DestroyIcon(HICON(h as *mut _));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(name: &str, kind: BtKind, connected: bool) -> BtDevice {
        BtDevice { id: name.to_owned(), name: name.to_owned(), kind, connected }
    }

    #[test]
    fn failed_icon_load_is_not_retried_until_clear() {
        let mut b = IconBook::new();
        let app = InstalledApp { name: "A".into(), launch: "a!b".into() };
        b.note_installed(std::slice::from_ref(&app));
        let key = icon_key("a!b");
        assert_eq!(b.plan(&[key], &[], 44).load.len(), 1);
        assert!(b.plan(&[key], &[], 44).load.is_empty(), "load in flight");
        b.loaded(key, None);
        assert!(b.plan(&[key], &[], 44).load.is_empty(), "failed: no new thread");
        b.clear();
        b.note_installed(std::slice::from_ref(&app));
        assert_eq!(b.plan(&[key], &[], 44).load.len(), 1, "retry after the dashboard reopens");
    }

    #[test]
    fn percent_rounds_and_stays_in_range() {
        assert_eq!(percent(0.0), 0);
        assert_eq!(percent(0.654), 65);
        assert_eq!(percent(1.0), 100);
        assert_eq!(percent(1.7), 100);
        assert_eq!(percent(-0.2), 0);
    }

    #[test]
    fn bt_device_prefers_connected_audio() {
        let list = [
            dev("Chuot", BtKind::Input, true),
            dev("Loa cu", BtKind::Audio, false),
            dev("Tai nghe", BtKind::Audio, true),
        ];
        assert_eq!(pick_bt_device(&list).as_deref(), Some("Tai nghe"));
        assert_eq!(pick_bt_device(&list[..2]).as_deref(), Some("Chuot"), "no audio connected: first connected");
        assert_eq!(pick_bt_device(&list[1..2]), None);
        assert_eq!(pick_bt_device(&[]), None);
    }

    #[test]
    fn icon_source_keeps_paths_and_wraps_ids() {
        assert_eq!(icon_source("C:\\Windows\\explorer.exe"), "C:\\Windows\\explorer.exe");
        assert_eq!(icon_source("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App");
        assert_eq!(icon_source("shell:AppsFolder\\x"), "shell:AppsFolder\\x");
    }

    #[test]
    fn wanted_icons_collects_strip_and_results() {
        use windypill_core::panel::widgets::AppCell;
        use windypill_core::panel::WidgetId;
        let cell = |i, icon| AppCell { id: WidgetId(i), icon, name: String::new(), count: 1, active: false, flashing: false, badge: 0 };
        let rows = vec![
            Row::AppStrip { apps: vec![cell(1, 9), cell(2, 3)], more: None },
            Row::Result { id: WidgetId(5), icon: Some(3), title: String::new(), secondary: String::new(), selected: false },
            Row::Result { id: WidgetId(6), icon: None, title: String::new(), secondary: String::new(), selected: false },
        ];
        assert_eq!(wanted_icons(&rows), vec![3, 9]);
    }
}

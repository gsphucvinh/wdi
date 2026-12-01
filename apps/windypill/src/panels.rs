//! Bộ điều khiển bảng: nối model (logic thuần ở core) ↔ island ↔ lớp hệ thống.
//! Mỗi lần chỉ một bảng; model và mọi tài nguyên của bảng chỉ sống khi bảng mở.

use std::any::Any;
use std::collections::VecDeque;

use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windypill_core::geometry::PillState;
use windypill_core::glyphs::settings_svg;
use windypill_core::panel::widgets::{Row, Tone};
use windypill_core::panel::battery::{self, BatteryModel};
use windypill_core::panel::bluetooth::{self as bt, BluetoothModel, PairOutcome};
use windypill_core::panel::volume::{self, VolumeModel};
use windypill_core::panel::wifi::{self, classify_reason, merge_networks, ConnectOutcome, WifiModel, WifiUpdate};
use windypill_core::panel::{Action, EditKey, PanelInput, PanelKind, PanelModel, WidgetId};
use windypill_platform::bluetooth::{self as btsys, Discovery, DiscoveryEvent, Pairing};
use windypill_platform::radios::{self, RadioKind};
use windypill_platform::secret::wipe;
use windypill_platform::wlan::{WlanEvent, WlanSession};
use windypill_platform::{audio, post_to, power, run_in_background, sysstatus, WorkerPanicked};
use windypill_render::Island;

use crate::log::log_line;

/// Phần island mà `Panels` dùng (tách ra để test không cần cửa sổ thật).
pub trait PanelView {
    fn state(&self) -> PillState;
    fn open_panel(&mut self, kind: PanelKind, rows: Vec<Row>);
    fn set_panel_rows(&mut self, rows: Vec<Row>);
    fn close_panel(&mut self, to: PillState);
    fn set_keyboard_focus(&mut self, on: bool);
    fn set_hold_open(&mut self, hold: bool);
    fn has_keyboard_focus(&self) -> bool;
}

impl PanelView for Island {
    fn state(&self) -> PillState {
        Island::state(self)
    }
    fn open_panel(&mut self, kind: PanelKind, rows: Vec<Row>) {
        Island::open_panel(self, kind, rows)
    }
    fn set_panel_rows(&mut self, rows: Vec<Row>) {
        Island::set_panel_rows(self, rows)
    }
    fn close_panel(&mut self, to: PillState) {
        Island::close_panel(self, to)
    }
    fn set_keyboard_focus(&mut self, on: bool) {
        Island::set_keyboard_focus(self, on)
    }
    fn set_hold_open(&mut self, hold: bool) {
        Island::set_hold_open(self, hold)
    }
    fn has_keyboard_focus(&self) -> bool {
        Island::has_keyboard_focus(self)
    }
}

/// Bảng của icon hệ thống (mở bằng `Panels::toggle`). Tuỳ chỉnh nhanh không thuộc đây: nó cần giao diện đã lưu
/// và mở bằng `Panels::toggle_with`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SysPanel {
    Volume,
    Battery,
    Network,
    Bluetooth,
}

impl SysPanel {
    pub fn kind(self) -> PanelKind {
        match self {
            SysPanel::Volume => PanelKind::Volume,
            SysPanel::Battery => PanelKind::Battery,
            SysPanel::Network => PanelKind::Network,
            SysPanel::Bluetooth => PanelKind::Bluetooth,
        }
    }

    /// Trang Settings của bảng (hàng "Cài đặt …").
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn settings_uri(self) -> &'static str {
        match self {
            SysPanel::Volume => "ms-settings:sound",
            SysPanel::Battery => "ms-settings:batterysaver",
            SysPanel::Network => "ms-settings:network-wifi",
            SysPanel::Bluetooth => "ms-settings:bluetooth",
        }
    }

    /// Tiêu đề bảng và chữ của hàng Settings.
    #[cfg_attr(not(test), allow(dead_code))]
    fn titles(self) -> (&'static str, &'static str) {
        match self {
            SysPanel::Volume => ("Âm lượng", "Cài đặt âm thanh"),
            SysPanel::Battery => ("Pin", "Cài đặt pin"),
            SysPanel::Network => ("Wi-Fi", "Cài đặt Wi-Fi"),
            SysPanel::Bluetooth => ("Bluetooth", "Cài đặt Bluetooth"),
        }
    }
}

/// Model tạm (Task 7): tiêu đề, "Đang làm", hàng Settings. Cả bốn bảng đã có model thật (Task 8–14); chỉ test
/// còn dùng nó làm bảng giả.
#[cfg_attr(not(test), allow(dead_code))]
struct PlaceholderModel {
    panel: SysPanel,
}

#[cfg_attr(not(test), allow(dead_code))]
const PLACEHOLDER_LINK: WidgetId = WidgetId(1);

impl PanelModel for PlaceholderModel {
    fn kind(&self) -> PanelKind {
        self.panel.kind()
    }

    fn rows(&self) -> Vec<Row> {
        let (title, settings) = self.panel.titles();
        vec![
            Row::Header { title: title.to_owned(), toggle: None },
            Row::Status { text: "Đang làm".to_owned(), tone: Tone::Normal },
            Row::Link { id: PLACEHOLDER_LINK, icon: settings_svg(), title: settings.to_owned() },
        ]
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            // Như flyout của Windows: mở Settings thì bảng đóng.
            PanelInput::Click(PLACEHOLDER_LINK) => vec![Action::OpenSettings(self.panel.settings_uri()), Action::Close],
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }
}

/// Bảng vừa dựng: model và tài nguyên sống cùng bảng (vd. đăng ký theo dõi âm lượng), drop khi bảng đóng.
pub struct Opened {
    pub model: Box<dyn PanelModel>,
    pub keep: Option<Box<dyn Any>>,
}

impl Opened {
    pub fn model(model: Box<dyn PanelModel>) -> Self {
        Self { model, keep: None }
    }
}

/// Dựng bảng của icon hệ thống (đọc trạng thái, đăng ký theo dõi). Gọi lúc mở và lúc tải lại (`Reload`).
/// Tham số thứ hai là thế hệ của model sắp dựng: mọi tag mà bảng này `post_to` phải qua `stamp(tag, gen)`, để kết
/// quả muộn của một lần mở cũ không tới model mới.
pub type OpenFn = Box<dyn FnMut(SysPanel, u32) -> Opened>;

/// Gắn thế hệ `gen` (16 bit thấp) vào 16 bit cao của `tag`; tag gốc của bảng phải < 0x10000.
pub fn stamp(tag: u32, gen: u32) -> u32 {
    ((gen & 0xFFFF) << 16) | (tag & 0xFFFF)
}

/// (thế hệ, tag gốc).
fn split(tag: u32) -> (u32, u32) {
    (tag >> 16, tag & 0xFFFF)
}

/// Payload `post_to`: dựng lại bảng hệ thống `.0` nếu nó đang mở (đọc lại trạng thái, đăng ký lại theo dõi),
/// vd. khi loa mặc định đổi hay thiết bị âm thanh được cắm/rút.
pub struct Reload(pub SysPanel);

/// Tag (gốc) của `Reload` từ theo dõi thiết bị âm thanh.
pub const TAG_AUDIO_DEVICES: u32 = 0x0803;

/// Tài nguyên của bảng âm lượng đang mở: hai đăng ký theo dõi; `level` cũng giữ `IAudioEndpointVolume` của loa
/// mặc định để kéo thanh trượt không dựng lại chuỗi COM mỗi lần chuột di.
pub struct VolumeKeep {
    pub level: Option<audio::VolumeWatch>,
    /// Chỉ giữ để Drop huỷ đăng ký.
    #[allow(dead_code)]
    pub devices: Option<audio::DeviceWatch>,
}

#[cfg_attr(not(test), allow(dead_code))]
fn placeholder(panel: SysPanel) -> Opened {
    Opened::model(Box::new(PlaceholderModel { panel }))
}

/// Bảng âm lượng: đọc mức + loa ra (Core Audio trong tiến trình, vài ms), đăng ký theo dõi mức (phím âm lượng)
/// và thiết bị (cắm/rút, đổi loa) — callback chạy ở luồng hệ thống, chỉ `post_to` về island.
fn open_volume(hwnd: isize, gen: u32) -> Opened {
    let t = std::time::Instant::now();
    // Không tạo được IPolicyConfig: ẩn phần chọn loa (đã ghi log một lần).
    let outputs = if audio::can_switch_output() { audio::outputs() } else { Vec::new() };
    let n = outputs.len();
    let master = audio::master();
    let model = match master {
        Some((level, muted)) => VolumeModel::new(level, muted, outputs),
        None => VolumeModel::without_master(outputs),
    };
    let master_tag = stamp(volume::TAG_MASTER, gen);
    let level = match master {
        Some(_) => audio::watch_master(Box::new(move |level, muted| post_to(hwnd, master_tag, (level, muted))))
            .map_err(|e| log_line(&format!("volume_watch_failed {e}")))
            .ok(),
        None => None,
    };
    let devices_tag = stamp(TAG_AUDIO_DEVICES, gen);
    let devices = audio::watch_devices(Box::new(move || post_to(hwnd, devices_tag, Reload(SysPanel::Volume))))
        .map_err(|e| log_line(&format!("audio_device_watch_failed {e}")))
        .ok();
    log_line(&format!(
        "volume_open gen={gen} ms={} outputs={n} master={} watch={}/{}",
        t.elapsed().as_millis(),
        master.is_some(),
        level.is_some(),
        devices.is_some()
    ));
    Opened { model: Box::new(model), keep: Some(Box::new(VolumeKeep { level, devices })) }
}

/// Bảng pin: đọc pin + chế độ (vài lời gọi dịch vụ nguồn, đồng bộ như bảng âm lượng để bảng không đổi chiều cao
/// ngay sau khi mở), đăng ký thông báo nguồn (cắm/rút sạc, phần trăm, tiết kiệm pin, đổi gói) — callback ở luồng
/// hệ thống chỉ `post_to` trạng thái mới (`TAG_STATE`) về island. `keep` = `PowerWatch` (Drop huỷ đăng ký).
fn open_battery(hwnd: isize, gen: u32) -> Opened {
    let t = std::time::Instant::now();
    let snap = power::snapshot();
    let model = match snap.info {
        Some(info) => BatteryModel::new(info, snap.mode.clone()),
        None => BatteryModel::without_battery(snap.mode.clone()),
    };
    let tag = stamp(battery::TAG_STATE, gen);
    let mode = format!("{:?}", snap.mode);
    let watch = power::watch(snap, Box::new(move |s| post_to(hwnd, tag, s)))
        .map_err(|e| log_line(&format!("power_watch_failed {e}")))
        .ok();
    log_line(&format!("battery_open gen={gen} ms={} mode={mode} watch={}", t.elapsed().as_millis(), watch.is_some()));
    Opened { model: Box::new(model), keep: watch.map(|w| Box::new(w) as Box<dyn Any>) }
}

/// Tài nguyên của bảng Wi-Fi đang mở: phiên WLAN (handle + đăng ký thông báo ACM, Drop huỷ cả hai) và cửa sổ
/// island nhận kết quả việc nền (đọc/đặt radio).
pub struct WifiKeep {
    pub session: WlanSession,
    hwnd: isize,
}

/// Bảng Wi-Fi: mở phiên WLAN (thông báo → `post_to(TAG_WLAN, WlanEvent)`), hiện ngay kết quả quét cũ của Windows,
/// yêu cầu quét mới, đọc radio ở luồng phụ (`TAG_RADIO`; WinRT chặn). Không có giao diện Wi-Fi / dịch vụ WLAN lỗi
/// → dòng "Không tìm thấy bộ Wi-Fi". Các hàm WLAN ở đây trả về ngay (đo ~1–2 ms), nên chạy ở luồng chính.
fn open_wifi(hwnd: isize, gen: u32) -> Opened {
    let t = std::time::Instant::now();
    let mut model = WifiModel::new();
    let wlan_tag = stamp(wifi::TAG_WLAN, gen);
    let session = WlanSession::open(Box::new(move |ev| post_to(hwnd, wlan_tag, ev))).unwrap_or_else(|e| {
        log_line(&format!("wlan_open_failed {:#x}", e.code().0));
        None
    });
    let Some(session) = session else {
        model.set_radio(None);
        log_line(&format!("wifi_open gen={gen} ms={} adapter=false", t.elapsed().as_millis()));
        return Opened::model(Box::new(model));
    };
    let networks = merge_networks(session.networks());
    let n = networks.len();
    model.set_networks(networks);
    // Radio tắt: quét lỗi, danh sách rỗng; radio đọc xong sẽ hiện "Wi-Fi đang tắt".
    match session.scan() {
        Ok(()) => model.set_scanning(true),
        Err(e) => log_line(&format!("wlan_scan_failed {:#x}", e.code().0)),
    }
    run_in_background(hwnd, stamp(wifi::TAG_RADIO, gen), || WifiUpdate::Radio(radios::radio_state(RadioKind::Wifi)));
    log_line(&format!("wifi_open gen={gen} ms={} networks={n}", t.elapsed().as_millis()));
    Opened { model: Box::new(model), keep: Some(Box::new(WifiKeep { session, hwnd })) }
}

/// Tag (gốc) của `BtStarted` khi luồng phụ dựng xong `Discovery` / `Pairing` (ngoài dải tag của model, 0x0D01–0x0D07).
pub const TAG_BT_DISCOVERY: u32 = 0x0D10;
pub const TAG_BT_PAIRING: u32 = 0x0D11;

/// Đối tượng Bluetooth dựng ở luồng phụ (MTA; lời gọi WinRT chặn), đưa về để giữ trong `BtKeep`. Lượt ghép đôi
/// mang số lượt (`attempt`), không phải id thiết bị: ghép lại cùng thiết bị không nhầm với lượt cũ đã huỷ.
pub enum BtStarted {
    Discovery(std::result::Result<Discovery, u32>),
    Pairing(u32, std::result::Result<Pairing, u32>),
}

/// Lời hỏi / kết quả của một lượt ghép đôi (callback của Windows, tag `bt::TAG_PROMPT` / `bt::TAG_PAIR_RESULT`).
/// Panels chỉ chuyển cho model khi `attempt` là lượt hiện tại.
pub struct BtPairEvent {
    pub attempt: u32,
    pub id: String,
    pub ev: BtPairEv,
}

pub enum BtPairEv {
    Prompt(bt::PairPrompt),
    Done(PairOutcome),
}

/// Tài nguyên của bảng Bluetooth đang mở: phiên tìm thiết bị và lượt ghép đôi đang dở. Drop (mọi đường đóng bảng):
/// `Discovery` dừng tìm, `Pairing` từ chối lời hỏi đang chờ và huỷ lượt ghép.
pub struct BtKeep {
    hwnd: isize,
    /// `false` chỉ trong test: không chạy việc nền thật (tìm / ghép đôi).
    live: bool,
    /// Model đang ở màn thêm thiết bị (chờ `Discovery` từ luồng phụ).
    want_discovery: bool,
    discovery: Option<Discovery>,
    /// Số cho lượt ghép đôi kế tiếp.
    next_attempt: u32,
    /// Lượt ghép đôi model đang chờ (số lượt, id thiết bị); `Pairing` của lượt này có thể chưa về từ luồng phụ.
    attempt: Option<(u32, String)>,
    pairing: Option<Pairing>,
}

impl BtKeep {
    fn new(hwnd: isize) -> Self {
        Self { hwnd, live: true, want_discovery: false, discovery: None, next_attempt: 0, attempt: None, pairing: None }
    }

    /// Chạy việc WinRT của bảng ở luồng phụ (test: không chạy, chỉ theo dõi trạng thái).
    fn spawn<T: Send + 'static>(&self, tag: u32, job: impl FnOnce() -> T + Send + 'static) {
        if self.live {
            run_in_background(self.hwnd, tag, job);
        }
    }

    fn is_current(&self, attempt: u32) -> bool {
        self.attempt.as_ref().is_some_and(|a| a.0 == attempt)
    }

    /// Thôi lượt ghép đôi hiện tại (drop `Pairing` = huỷ nếu chưa xong).
    fn end_pairing(&mut self) {
        self.attempt = None;
        self.pairing = None;
    }
}

/// Bảng Bluetooth: model `new(true)` (Ruling spike BT 2: Kết nối / Ngắt kết nối tai nghe bằng KS one-shot trên mọi
/// filter); radio và danh sách đã ghép đôi đọc ở luồng phụ (WinRT chặn), bảng hiện "Đang đọc Bluetooth…" tới khi
/// kết quả về.
fn open_bluetooth(hwnd: isize, gen: u32) -> Opened {
    run_in_background(hwnd, stamp(bt::TAG_RADIO, gen), || radios::radio_state(RadioKind::Bluetooth));
    run_in_background(hwnd, stamp(bt::TAG_PAIRED, gen), btsys::paired_devices);
    log_line(&format!("bluetooth_open gen={gen}"));
    let keep = BtKeep::new(hwnd);
    Opened { model: Box::new(BluetoothModel::new(true)), keep: Some(Box::new(keep)) }
}

/// Dựng bảng thật cho app (cửa sổ island `hwnd` nhận kết quả theo dõi).
pub fn system_opener(hwnd: isize) -> OpenFn {
    Box::new(move |panel, gen| match panel {
        SysPanel::Volume => open_volume(hwnd, gen),
        SysPanel::Battery => open_battery(hwnd, gen),
        SysPanel::Network => open_wifi(hwnd, gen),
        SysPanel::Bluetooth => open_bluetooth(hwnd, gen),
    })
}

/// Trả RAM đã dùng cho bảng về hệ thống (trang nào cần lại sẽ được nạp lại khi dùng).
pub fn trim_working_set() {
    if let Err(e) = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) } {
        log_line(&format!("trim_working_set_failed {e}"));
    }
}

pub struct Panels {
    model: Option<Box<dyn PanelModel>>,
    /// Tài nguyên sống cùng bảng đang mở (đăng ký theo dõi…), drop ngay sau model.
    keep: Option<Box<dyn Any>>,
    /// Bảng hệ thống đang mở (để tải lại); `None` với bảng mở bằng `toggle_with`.
    sys: Option<SysPanel>,
    /// Thế hệ của model đang mở (16 bit, tăng mỗi lần dựng model): kết quả gắn thế hệ khác bị bỏ.
    gen: u32,
    open: OpenFn,
    open_uri: fn(&str),
    /// Bảng vừa đóng: trả RAM khi hiệu ứng đóng chạy xong (vòng lặp chính hỏi `take_trim_pending`).
    trim_pending: bool,
    /// Lệnh của model dành cho app (giao diện, âm lượng), app lấy bằng `take_actions` sau mỗi event.
    actions: Vec<Action>,
}

impl Panels {
    pub fn new(open: OpenFn) -> Self {
        Self::with(open, sysstatus::open_settings)
    }

    fn with(open: OpenFn, open_uri: fn(&str)) -> Self {
        Self { model: None, keep: None, sys: None, gen: 0, open, open_uri, trim_pending: false, actions: Vec::new() }
    }

    pub fn open_kind(&self) -> Option<PanelKind> {
        self.model.as_ref().map(|m| m.kind())
    }

    /// `tag` gốc gắn thế hệ của model đang mở (cho việc nền app chạy thay bảng, vd. đổi loa).
    pub fn tag(&self, tag: u32) -> u32 {
        stamp(tag, self.gen)
    }

    /// `tag` (đã gắn thế hệ) thuộc model đang mở.
    pub fn is_current(&self, tag: u32) -> bool {
        self.model.is_some() && split(tag).0 == self.gen
    }

    /// Tài nguyên của bảng đang mở, nếu đúng kiểu `T`.
    pub fn keep<T: 'static>(&self) -> Option<&T> {
        self.keep.as_ref().and_then(|k| k.downcast_ref::<T>())
    }

    fn keep_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.keep.as_mut().and_then(|k| k.downcast_mut::<T>())
    }

    /// Bảng Wi-Fi đang mở: sóng (0..=100) của mạng đang nối, đọc lại từ phiên WLAN; `None` khi không nối hay bảng
    /// khác đang mở.
    pub fn wifi_connected_signal(&self) -> Option<u8> {
        let k = self.keep::<WifiKeep>()?;
        k.session.networks().iter().filter(|n| n.connected).map(|n| n.signal).max()
    }

    /// Bảng Wi-Fi (có phiên WLAN) đang mở.
    pub fn wifi_open(&self) -> bool {
        self.keep::<WifiKeep>().is_some()
    }

    /// Thế hệ cho model sắp dựng.
    fn next_gen(&mut self) -> u32 {
        self.gen = (self.gen + 1) & 0xFFFF;
        self.gen
    }

    /// Lệnh đang chờ app làm (theo thứ tự phát).
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    /// Bấm icon hệ thống: mở bảng `panel`; đang mở đúng bảng đó thì về mở rộng; đang mở bảng khác thì đổi.
    pub fn toggle(&mut self, panel: SysPanel, view: &mut impl PanelView) {
        if self.open_kind() == Some(panel.kind()) {
            self.toggle_close(view);
            return;
        }
        // Bảng cũ (và đăng ký theo dõi của nó) bỏ trước khi dựng bảng mới.
        self.drop_model();
        let gen = self.next_gen();
        let opened = (self.open)(panel, gen);
        self.show(opened, Some(panel), view);
    }

    /// Như `toggle`, model mới dựng bằng `make` (bảng cần dữ liệu của app, vd. Tuỳ chỉnh nhanh cần giao diện đã lưu).
    pub fn toggle_with(
        &mut self,
        kind: PanelKind,
        make: impl FnOnce() -> Box<dyn PanelModel>,
        view: &mut impl PanelView,
    ) {
        if self.open_kind() == Some(kind) {
            self.toggle_close(view);
            return;
        }
        self.drop_model();
        self.next_gen();
        self.show(Opened::model(make()), None, view);
    }

    fn toggle_close(&mut self, view: &mut impl PanelView) {
        if let Some(kind) = self.open_kind() {
            log_line(&format!("panel_toggle_close {kind:?}"));
        }
        self.close(view, PillState::Expanded);
    }

    /// Đổi bảng: island tự thôi nhận phím/giữ mở của bảng cũ.
    fn show(&mut self, opened: Opened, sys: Option<SysPanel>, view: &mut impl PanelView) {
        let kind = opened.model.kind();
        log_line(&format!("panel_open {kind:?}"));
        // Mở lại trước khi hiệu ứng đóng xong: không trả RAM khi bảng đang mở.
        self.trim_pending = false;
        view.open_panel(kind, opened.model.rows());
        self.model = Some(opened.model);
        self.keep = opened.keep;
        self.sys = sys;
        self.sync(view);
    }

    /// Thao tác trên widget của bảng đang mở.
    pub fn input(&mut self, i: PanelInput, view: &mut impl PanelView) {
        let Some(model) = self.model.as_mut() else { return };
        if i == PanelInput::Key(EditKey::Escape) {
            // Phím chỉ tới khi island đang nhận phím (Ruling R10): Esc đóng bảng như Alt+F4.
            log_line("panel_escape_close");
            self.close(view, PillState::Idle);
            return;
        }
        let actions = model.input(i);
        self.run(actions, view);
    }

    /// Kết quả việc nền (`run_in_background` / `post_to`) cho bảng đang mở, `tag` đã gắn thế hệ (`stamp`): thế hệ
    /// khác (bảng đã đóng/mở lại/tải lại) bị bỏ. `Reload` dựng lại bảng hệ thống, `WorkerPanicked` báo model việc
    /// hỏng, còn lại đưa model theo tag gốc.
    pub fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>, view: &mut impl PanelView) {
        let (gen, tag) = split(tag);
        if self.model.is_none() {
            log_line(&format!("panel_posted_dropped tag={tag:#x} (no panel)"));
            return;
        }
        if gen != self.gen {
            log_line(&format!("panel_posted_stale tag={tag:#x} gen={gen} current={}", self.gen));
            return;
        }
        if let Some(Reload(target)) = payload.downcast_ref::<Reload>() {
            let target = *target;
            self.reload(target, view);
            return;
        }
        if let Some(ev) = payload.downcast_ref::<WlanEvent>() {
            let updates = self.wlan_updates(ev);
            let actions = self.feed_wifi(updates);
            self.run(actions, view);
            return;
        }
        let payload = match payload.downcast::<BtStarted>() {
            Ok(s) => {
                let actions = self.bt_started(*s);
                self.run(actions, view);
                return;
            }
            Err(p) => p,
        };
        let payload = match payload.downcast::<BtPairEvent>() {
            Ok(e) => {
                let actions = self.bt_pair_event(*e);
                self.run(actions, view);
                return;
            }
            Err(p) => p,
        };
        if payload.is::<WorkerPanicked>() && matches!(tag, TAG_BT_PAIRING | TAG_BT_DISCOVERY) {
            // Luồng dựng không chạy được (job tự bắt panic, nên chỉ còn lỗi tạo luồng): báo như dựng lỗi.
            log_line(&format!("panel_posted_worker_panicked tag={tag}"));
            let actions = self.bt_start_failed(tag == TAG_BT_PAIRING, None, 0);
            self.run(actions, view);
            return;
        }
        let Some(model) = self.model.as_mut() else { return };
        let actions = if payload.is::<WorkerPanicked>() {
            log_line(&format!("panel_posted_worker_panicked tag={tag}"));
            model.worker_failed(tag)
        } else {
            model.posted(tag, payload)
        };
        self.run(actions, view);
    }

    /// `Discovery` / `Pairing` dựng xong ở luồng phụ: giữ nếu model vẫn cần, không thì drop ngay (dừng tìm / huỷ
    /// lượt ghép). Dựng lỗi → báo model.
    fn bt_started(&mut self, s: BtStarted) -> Vec<Action> {
        let Some(k) = self.keep_mut::<BtKeep>() else {
            log_line("bt_started_no_panel");
            return Vec::new();
        };
        match s {
            BtStarted::Discovery(Ok(d)) => {
                log_line(&format!("bt_discovery_started kept={}", k.want_discovery));
                if k.want_discovery {
                    k.discovery = Some(d);
                }
                Vec::new()
            }
            BtStarted::Discovery(Err(code)) => {
                log_line(&format!("bt_discovery_failed {code:#x}"));
                self.bt_start_failed(false, None, code)
            }
            BtStarted::Pairing(attempt, Ok(p)) => {
                let wanted = k.is_current(attempt);
                log_line(&format!("bt_pairing_started attempt={attempt} kept={wanted}"));
                if wanted {
                    k.pairing = Some(p);
                }
                Vec::new()
            }
            BtStarted::Pairing(attempt, Err(code)) => {
                log_line(&format!("bt_pairing_start_failed attempt={attempt} {code:#x}"));
                self.bt_start_failed(true, Some(attempt), code)
            }
        }
    }

    /// Dựng `Discovery` (`pairing == false`) hoặc `Pairing` lỗi. Chỉ báo model khi nó vẫn chờ (màn thêm thiết bị /
    /// đúng lượt ghép; `attempt == None` = lượt hiện tại): tìm lỗi → dòng lỗi, thôi giữ bảng; ghép lỗi → kết quả thất
    /// bại.
    fn bt_start_failed(&mut self, pairing: bool, attempt: Option<u32>, code: u32) -> Vec<Action> {
        let Some(k) = self.keep_mut::<BtKeep>() else { return Vec::new() };
        let failed: Option<(u32, Option<Box<dyn Any + Send>>)> = if pairing {
            let current = k.attempt.take_if(|a| attempt.is_none_or(|n| n == a.0));
            match current {
                Some((_, id)) => {
                    k.pairing = None;
                    let o = PairOutcome::Failed(format!("start {code:#x}"));
                    Some((bt::TAG_PAIR_RESULT, Some(Box::new((id, o)))))
                }
                None => None,
            }
        } else if std::mem::take(&mut k.want_discovery) {
            Some((bt::TAG_FOUND, None))
        } else {
            None
        };
        let Some(model) = self.model.as_mut() else { return Vec::new() };
        match failed {
            Some((tag, Some(payload))) => model.posted(tag, payload),
            Some((tag, None)) => model.worker_failed(tag),
            None => Vec::new(),
        }
    }

    /// Lời hỏi / kết quả của một lượt ghép đôi: lượt cũ (đã huỷ, đã thay) bị bỏ. Kết quả bỏ lượt ghép đã xong; ghép
    /// được thì đọc lại danh sách đã ghép đôi (tên, loại, trạng thái nối thật) ở luồng phụ.
    fn bt_pair_event(&mut self, e: BtPairEvent) -> Vec<Action> {
        let paired_tag = self.tag(bt::TAG_PAIRED);
        let Some(k) = self.keep_mut::<BtKeep>() else { return Vec::new() };
        if !k.is_current(e.attempt) {
            log_line(&format!("bt_pair_event_stale attempt={}", e.attempt));
            return Vec::new();
        }
        let (tag, payload): (u32, Box<dyn Any + Send>) = match e.ev {
            BtPairEv::Prompt(p) => (bt::TAG_PROMPT, Box::new((e.id, p))),
            BtPairEv::Done(o) => {
                log_line(&format!("bt_pair_result attempt={} paired={}", e.attempt, o == PairOutcome::Paired));
                k.end_pairing();
                if o == PairOutcome::Paired {
                    k.spawn(paired_tag, btsys::paired_devices);
                }
                (bt::TAG_PAIR_RESULT, Box::new((e.id, o)))
            }
        };
        self.model.as_mut().map_or_else(Vec::new, |m| m.posted(tag, payload))
    }

    /// Lệnh Bluetooth của model: việc WinRT chặn chạy ở luồng phụ, kết quả về model qua `posted` (tag gắn thế hệ).
    /// PIN chỉ đưa cho Windows rồi ghi đè 0.
    fn bt_action(&mut self, a: Action) {
        let tag = |t| stamp(t, self.gen);
        let (radio_tag, op_tag, disc_tag, pair_tag) =
            (tag(bt::TAG_RADIO), tag(bt::TAG_OP), tag(TAG_BT_DISCOVERY), tag(TAG_BT_PAIRING));
        let (found_tag, lost_tag, prompt_tag, result_tag) =
            (tag(bt::TAG_FOUND), tag(bt::TAG_LOST), tag(bt::TAG_PROMPT), tag(bt::TAG_PAIR_RESULT));
        let paired_tag = tag(bt::TAG_PAIRED);
        let Some(k) = self.keep_mut::<BtKeep>() else {
            log_line("bt_action_no_panel");
            if let Action::BtPairRespond { pin: Some(mut p), .. } = a {
                wipe(&mut p);
            }
            return;
        };
        let hwnd = k.hwnd;
        match a {
            Action::BtSetRadio(on) => {
                log_line(&format!("bt_set_radio {on}"));
                k.spawn(radio_tag, move || {
                    if let Err(e) = radios::set_radio(RadioKind::Bluetooth, on) {
                        windypill_core::log::line(&format!("bt_set_radio_failed {:#x}", e.code().0));
                    }
                    radios::radio_state(RadioKind::Bluetooth)
                });
            }
            a @ (Action::BtConnect(_) | Action::BtDisconnect(_)) => {
                let (id, connect) = match a {
                    Action::BtConnect(id) => (id, true),
                    Action::BtDisconnect(id) => (id, false),
                    _ => return,
                };
                // KS one-shot trên mọi filter âm thanh của thiết bị rồi chờ ConnectionStatus (Ruling spike BT 2);
                // chặn tới ~10 s nên chạy ở luồng phụ, kết quả `(id, được)` về `TAG_OP`.
                log_line(&format!("bt_audio connect={connect}"));
                k.spawn(op_tag, move || {
                    let t = std::time::Instant::now();
                    let r = if connect { btsys::connect_audio(&id) } else { btsys::disconnect_audio(&id) };
                    match &r {
                        Ok(()) => windypill_core::log::line(&format!(
                            "bt_audio_ok connect={connect} ms={}",
                            t.elapsed().as_millis()
                        )),
                        Err(e) => {
                            windypill_core::log::line(&format!("bt_audio_failed connect={connect} {:#x}", e.code().0))
                        }
                    }
                    (id, r.is_ok())
                });
            }
            Action::BtForget(id) => {
                // UnpairAsync (WinRT, chặn): luồng phụ; kết quả về `TAG_OP` như nối/ngắt.
                log_line("bt_forget");
                k.spawn(op_tag, move || {
                    let r = btsys::forget(&id);
                    match &r {
                        Ok(()) => windypill_core::log::line("bt_forget_ok"),
                        Err(e) => windypill_core::log::line(&format!("bt_forget_failed {:#x}", e.code().0)),
                    }
                    (id, r.is_ok())
                });
            }
            Action::BtRefreshPaired => {
                // Sau nối / ngắt / quên: trạng thái thật (WinRT) đọc lại một lần ở luồng phụ, không timer.
                log_line("bt_refresh_paired");
                k.spawn(paired_tag, btsys::paired_devices);
            }
            Action::BtStartDiscovery => {
                k.want_discovery = true;
                if k.discovery.is_some() {
                    return;
                }
                log_line("bt_discovery_start");
                k.spawn(disc_tag, move || {
                    let on = move |ev| match ev {
                        DiscoveryEvent::Found(d) => post_to(hwnd, found_tag, d),
                        DiscoveryEvent::Lost(id) => post_to(hwnd, lost_tag, id),
                    };
                    BtStarted::Discovery(btsys::start_discovery(Box::new(on)).map_err(|e| e.code().0 as u32))
                });
            }
            Action::BtStopDiscovery => {
                log_line("bt_discovery_stop");
                k.want_discovery = false;
                k.discovery = None;
            }
            Action::BtPair(id) => {
                // Lượt cũ (nếu còn) huỷ trước; lượt mới mang số riêng.
                k.end_pairing();
                let attempt = k.next_attempt;
                k.next_attempt = k.next_attempt.wrapping_add(1);
                k.attempt = Some((attempt, id.clone()));
                log_line(&format!("bt_pair_start attempt={attempt}"));
                k.spawn(pair_tag, move || {
                    let pid = id.clone();
                    let on_prompt = move |p| {
                        post_to(hwnd, prompt_tag, BtPairEvent { attempt, id: pid.clone(), ev: BtPairEv::Prompt(p) })
                    };
                    let rid = id.clone();
                    let on_done =
                        move |o| post_to(hwnd, result_tag, BtPairEvent { attempt, id: rid, ev: BtPairEv::Done(o) });
                    // Bắt panic ngay trong job: lỗi luôn mang số lượt (WorkerPanicked thì không).
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        Pairing::start(&id, Box::new(on_prompt), Box::new(on_done)).map_err(|e| e.code().0 as u32)
                    }))
                    .unwrap_or(Err(0xDEAD));
                    BtStarted::Pairing(attempt, r)
                });
            }
            Action::BtPairRespond { accept, mut pin } => {
                log_line(&format!("bt_pair_respond accept={accept} pin={}", pin.is_some()));
                match k.pairing.as_ref() {
                    Some(p) => p.respond(accept, pin.as_deref()),
                    None => log_line("bt_pair_respond_no_pairing"),
                }
                if let Some(p) = pin.as_mut() {
                    wipe(p);
                }
                if !accept {
                    // `Pairing` chưa về thì lượt này cũng thôi: khi về, nó bị drop (huỷ).
                    k.end_pairing();
                }
            }
            other => log_line(&format!("bt_action_unexpected {other:?}")),
        }
    }

    /// Dựng lại bảng hệ thống `panel` tại chỗ (không đóng/mở lại hiệu ứng), chỉ khi nó đúng là bảng đang mở.
    fn reload(&mut self, panel: SysPanel, view: &mut impl PanelView) {
        if self.sys != Some(panel) || view.state() != PillState::Panel(panel.kind()) {
            log_line(&format!("panel_reload_skipped {panel:?} open={:?}", self.sys));
            return;
        }
        log_line(&format!("panel_reload {panel:?}"));
        self.drop_model();
        let gen = self.next_gen();
        let opened = (self.open)(panel, gen);
        view.set_panel_rows(opened.model.rows());
        self.model = Some(opened.model);
        self.keep = opened.keep;
        self.sys = Some(panel);
        self.sync(view);
    }

    /// Thông báo WLAN của bảng Wi-Fi đang mở → cập nhật cho model (đọc lại danh sách khi cần). Nối thất bại (mọi
    /// mã — Windows báo sai mật khẩu khi nối tay bằng 0x2800B "network not available", không phải mã MSMSEC) mà
    /// model nhận là của lượt đang chờ: model phát `WifiDropCreated` → xoá profile do chính phiên vừa tạo, để mạng
    /// lại là "chưa lưu" và không bị Windows tự nối bằng khoá sai; nối được: giữ nó. Sau mỗi thông báo kết thúc (nối xong/lỗi, ngắt, quét xong/lỗi) đọc lại trạng thái giao diện cho lưới
    /// an toàn của model. Log chỉ mã lỗi, không SSID.
    fn wlan_updates(&self, ev: &WlanEvent) -> Vec<WifiUpdate> {
        let Some(k) = self.keep::<WifiKeep>() else {
            log_line("wifi_event_no_session");
            return Vec::new();
        };
        let list = || WifiUpdate::Networks(merge_networks(k.session.networks()));
        let link = || WifiUpdate::Link(k.session.link_state());
        match ev {
            WlanEvent::ScanDone => vec![WifiUpdate::Scanning(false), list(), link()],
            WlanEvent::ScanFailed => {
                log_line("wifi_scan_failed");
                vec![WifiUpdate::Scanning(false), link()]
            }
            WlanEvent::Started { ssid } => {
                log_line("wifi_connection_started");
                vec![WifiUpdate::Started(ssid.clone())]
            }
            WlanEvent::Connected { ssid } => {
                log_line("wifi_connected");
                k.session.keep_created(ssid);
                vec![WifiUpdate::Connect(ssid.clone(), ConnectOutcome::Connected), list(), link()]
            }
            WlanEvent::ConnectFailed { ssid, reason } => {
                let o = classify_reason(*reason);
                log_line(&format!("wifi_connect_failed reason={reason:#x} wrong_password={}", o == ConnectOutcome::WrongPassword));
                // Profile vừa tạo chỉ bị xoá khi model nhận thất bại này là của lượt đang chờ (`WifiDropCreated`):
                // kết quả "đã huỷ" muộn của lượt trước không được xoá profile của lượt mới.
                vec![WifiUpdate::Connect(ssid.clone(), o), list(), link()]
            }
            WlanEvent::Disconnected => {
                log_line("wifi_disconnected");
                vec![WifiUpdate::Disconnected, list(), link()]
            }
        }
    }

    /// Đưa cập nhật Wi-Fi cho model đang mở; trả lệnh model phát ra (vd. quét khi radio vừa bật).
    fn feed_wifi(&mut self, updates: Vec<WifiUpdate>) -> Vec<Action> {
        let Some(model) = self.model.as_mut() else { return Vec::new() };
        updates.into_iter().flat_map(|u| model.posted(wifi::TAG_UPDATE, Box::new(u))).collect()
    }

    /// Lệnh Wi-Fi của model, làm trên phiên WLAN của bảng (trả về ngay) hoặc ở luồng phụ (radio, WinRT chặn).
    /// Lỗi tức thì thành cập nhật cho model. Mật khẩu ghi đè 0 sau khi đưa cho Windows.
    fn wifi_action(&self, a: Action) -> Vec<WifiUpdate> {
        let Some(k) = self.keep::<WifiKeep>() else {
            // Debug của Action che mật khẩu; SSID không in.
            log_line("wifi_action_no_session");
            #[cfg(test)]
            tests::WIFI_ACTIONS.with(|v| v.borrow_mut().push(format!("{a:?}")));
            if let Action::WifiConnectNew { password: Some(mut p), .. } = a {
                wipe(&mut p);
            }
            return Vec::new();
        };
        let code = |e: &windows::core::Error| e.code().0 as u32;
        match a {
            Action::WifiSetRadio(on) => {
                log_line(&format!("wifi_set_radio {on}"));
                run_in_background(k.hwnd, self.tag(wifi::TAG_RADIO), move || {
                    if let Err(e) = radios::set_radio(RadioKind::Wifi, on) {
                        windypill_core::log::line(&format!("wifi_set_radio_failed {:#x}", e.code().0));
                    }
                    WifiUpdate::Radio(radios::radio_state(RadioKind::Wifi))
                });
                Vec::new()
            }
            Action::WifiScan => match k.session.scan() {
                Ok(()) => Vec::new(),
                Err(e) => {
                    log_line(&format!("wlan_scan_failed {:#x}", code(&e)));
                    vec![WifiUpdate::Scanning(false)]
                }
            },
            Action::WifiConnectSaved { profile } => match k.session.connect_profile(&profile) {
                Ok(()) => {
                    log_line("wifi_connect_saved");
                    Vec::new()
                }
                Err(e) => {
                    log_line(&format!("wifi_connect_saved_failed {:#x}", code(&e)));
                    vec![WifiUpdate::RequestFailed(code(&e))]
                }
            },
            Action::WifiConnectNew { ssid, auth, mut password } => {
                let t = std::time::Instant::now();
                let r = k.session.connect_new(&ssid, auth, password.as_deref());
                if let Some(p) = password.as_mut() {
                    wipe(p);
                }
                match r {
                    Ok(()) => {
                        log_line(&format!("wifi_connect_new {auth:?} ms={}", t.elapsed().as_millis()));
                        Vec::new()
                    }
                    Err(e) => {
                        log_line(&format!("wifi_connect_new_failed {auth:?} {:#x}", code(&e)));
                        // WlanSetProfile đã tạo profile mà WlanConnect lỗi: xoá ngay (lần sau `existed` sẽ là true
                        // và profile khoá sai không còn được theo dõi).
                        k.session.forget_created(&ssid);
                        vec![WifiUpdate::RequestFailed(code(&e))]
                    }
                }
            }
            Action::WifiDropCreated { ssid } => {
                k.session.forget_created(&ssid);
                // Đọc lại sau khi xoá: mạng hiện là "chưa lưu" ngay.
                vec![WifiUpdate::Networks(merge_networks(k.session.networks()))]
            }
            Action::WifiDisconnect => {
                if let Err(e) = k.session.disconnect() {
                    log_line(&format!("wifi_disconnect_failed {:#x}", code(&e)));
                }
                Vec::new()
            }
            Action::WifiForget { profile } => {
                match k.session.forget(&profile) {
                    Ok(()) => log_line("wifi_forget"),
                    Err(e) => log_line(&format!("wifi_forget_failed {:#x}", code(&e))),
                }
                // Đọc lại cả khi lỗi: sửa trạng thái lạc quan của model.
                vec![WifiUpdate::Networks(merge_networks(k.session.networks()))]
            }
            Action::WifiCancel { ssid } => {
                if let Err(e) = k.session.disconnect() {
                    log_line(&format!("wifi_cancel_disconnect_failed {:#x}", code(&e)));
                }
                k.session.forget_created(&ssid);
                log_line("wifi_cancel");
                vec![WifiUpdate::Networks(merge_networks(k.session.networks()))]
            }
            other => {
                log_line(&format!("wifi_action_unexpected {other:?}"));
                Vec::new()
            }
        }
    }

    /// Làm lệnh của model rồi vẽ lại hàng (trừ khi bảng đóng). Lệnh Wi-Fi có thể sinh cập nhật cho model, và model
    /// có thể phát thêm lệnh: làm theo hàng đợi.
    fn run(&mut self, actions: Vec<Action>, view: &mut impl PanelView) {
        let mut close = false;
        let mut queue: VecDeque<Action> = actions.into();
        while let Some(a) = queue.pop_front() {
            match a {
                a @ (Action::WifiSetRadio(_)
                | Action::WifiScan
                | Action::WifiConnectSaved { .. }
                | Action::WifiConnectNew { .. }
                | Action::WifiDisconnect
                | Action::WifiForget { .. }
                | Action::WifiCancel { .. }
                | Action::WifiDropCreated { .. }) => {
                    let updates = self.wifi_action(a);
                    queue.extend(self.feed_wifi(updates));
                }
                a @ (Action::BtSetRadio(_)
                | Action::BtConnect(_)
                | Action::BtDisconnect(_)
                | Action::BtForget(_)
                | Action::BtRefreshPaired
                | Action::BtStartDiscovery
                | Action::BtStopDiscovery
                | Action::BtPair(_)
                | Action::BtPairRespond { .. }) => self.bt_action(a),
                Action::OpenSettings(uri) => {
                    log_line(&format!("panel_open_settings {uri}"));
                    (self.open_uri)(uri);
                    // Như flyout của Windows: Settings mở ra thì bảng đóng.
                    close = true;
                }
                Action::Close => close = true,
                a @ (Action::PreviewAppearance(_)
                | Action::SaveAppearance(_)
                | Action::SetVolume(_)
                | Action::SetMute(_)
                | Action::SetDefaultOutput(_)
                | Action::SetPowerMode(_)) => self.actions.push(a),
            }
        }
        if close {
            self.close(view, PillState::Idle);
            return;
        }
        let Some(model) = self.model.as_ref() else { return };
        view.set_panel_rows(model.rows());
        self.sync(view);
    }

    /// Island tự đóng bảng (rời chuột, mất kích hoạt, Alt+F4, ẩn, toàn màn hình → vạch).
    pub fn closed(&mut self, view: &impl PanelView) {
        let Some(kind) = self.open_kind() else { return };
        if view.state() == PillState::Panel(kind) {
            // Phòng thủ: báo đóng do chính lệnh của app gây ra (vd. set_fullscreen) xếp sau một cú bấm icon đã
            // nằm sẵn trong hàng; cú bấm đó mở bảng mới trước khi báo đóng cũ được xử lý.
            log_line(&format!("panel_closed_stale {kind:?}"));
            return;
        }
        log_line(&format!("panel_closed_by_island {kind:?}"));
        self.release();
    }

    /// Island thôi nhận phím. Nếu do Windows từ chối kích hoạt, island đã xoá mọi giữ mở (kể cả đang ghép đôi):
    /// đặt lại theo model — trừ giữ mở vì ô nhập, vì ô nhập không còn nhận phím.
    pub fn on_keyboard_focus(&mut self, on: bool, view: &mut impl PanelView) {
        if on {
            return;
        }
        let Some(model) = self.model.as_ref() else { return };
        if view.state() == PillState::Panel(model.kind()) {
            view.set_hold_open(hold(model.as_ref(), view));
        }
    }

    pub fn take_trim_pending(&mut self) -> bool {
        std::mem::take(&mut self.trim_pending)
    }

    fn close(&mut self, view: &mut impl PanelView, to: PillState) {
        view.close_panel(to);
        self.release();
    }

    /// Drop model và tài nguyên của bảng; trả RAM sau hiệu ứng đóng.
    fn release(&mut self) {
        if self.drop_model() {
            self.trim_pending = true;
        }
    }

    /// Bỏ model (nếu có) sau khi lấy lệnh dọn dẹp của nó (`on_close`, vd. trả giao diện đã lưu), rồi bỏ tài nguyên
    /// của bảng (huỷ đăng ký theo dõi).
    fn drop_model(&mut self) -> bool {
        let Some(mut model) = self.model.take() else { return false };
        for a in model.on_close() {
            match a {
                a @ (Action::PreviewAppearance(_) | Action::SaveAppearance(_)) => self.actions.push(a),
                other => log_line(&format!("panel_on_close_unhandled {other:?}")),
            }
        }
        drop(model);
        self.keep = None;
        self.sys = None;
        true
    }

    fn sync(&self, view: &mut impl PanelView) {
        let Some(model) = self.model.as_ref() else { return };
        view.set_keyboard_focus(model.focused_input().is_some());
        view.set_hold_open(hold(model.as_ref(), view));
    }
}

/// Giữ bảng mở theo model, nhưng ô nhập có focus mà island không nhận phím (Windows từ chối kích hoạt) thì
/// không giữ: rời chuột vẫn đóng như mọi bảng (Ruling Task 6 M1). Đang ghép đôi Bluetooth thì giữ cả khi ô PIN có
/// focus mà Windows từ chối kích hoạt (`holds_open_without_focus`, Ruling M7).
fn hold(model: &dyn PanelModel, view: &impl PanelView) -> bool {
    model.holds_open_without_focus()
        || (model.holds_open() && (model.focused_input().is_none() || view.has_keyboard_focus()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use windypill_core::appearance::{Appearance, PillColor};
    use windypill_core::panel::customize::{self, CustomizeModel};

    #[derive(Debug, Clone, PartialEq)]
    enum Call {
        Open(PanelKind, usize),
        Rows(usize),
        Close(PillState),
        Focus(bool),
        Hold(bool),
    }

    struct FakeView {
        state: PillState,
        calls: Vec<Call>,
        /// Như island: đang nhận phím, đang giữ mở; `refuse` = Windows từ chối kích hoạt.
        focus: bool,
        hold: bool,
        refuse: bool,
    }

    impl FakeView {
        fn new() -> Self {
            Self { state: PillState::Expanded, calls: Vec::new(), focus: false, hold: false, refuse: false }
        }
        fn take(&mut self) -> Vec<Call> {
            std::mem::take(&mut self.calls)
        }
        /// Chuột rời bảng hết 0,8 s: island đóng nếu không giữ mở (báo `Closed`).
        fn leave_elapsed(&mut self) -> bool {
            if matches!(self.state, PillState::Panel(_)) && !self.hold {
                self.state = PillState::Idle;
                return true;
            }
            false
        }
    }

    impl PanelView for FakeView {
        fn state(&self) -> PillState {
            self.state
        }
        fn open_panel(&mut self, kind: PanelKind, rows: Vec<Row>) {
            self.state = PillState::Panel(kind);
            self.calls.push(Call::Open(kind, rows.len()));
        }
        fn set_panel_rows(&mut self, rows: Vec<Row>) {
            self.calls.push(Call::Rows(rows.len()));
        }
        fn close_panel(&mut self, to: PillState) {
            self.state = to;
            self.calls.push(Call::Close(to));
        }
        fn set_keyboard_focus(&mut self, on: bool) {
            self.calls.push(Call::Focus(on));
            if on && self.refuse {
                // Island: thôi nhận phím và xoá giữ mở.
                self.focus = false;
                self.hold = false;
            } else {
                self.focus = on;
            }
        }
        fn set_hold_open(&mut self, hold: bool) {
            self.calls.push(Call::Hold(hold));
            self.hold = hold;
        }
        fn has_keyboard_focus(&self) -> bool {
            self.focus
        }
    }

    thread_local! {
        static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn record_uri(uri: &str) {
        OPENED.with(|o| o.borrow_mut().push(uri.to_owned()));
    }

    fn panels() -> Panels {
        Panels::with(Box::new(|p, _| placeholder(p)), record_uri)
    }

    fn hold_panels() -> Panels {
        Panels::with(Box::new(|p, _| Opened::model(hold_model(p))), record_uri)
    }

    /// Model giả: click 9 bật/tắt ô nhập (focus + giữ mở), click 8 bật/tắt ghép đôi (giữ mở, không ô nhập).
    struct HoldModel {
        kind: PanelKind,
        typing: bool,
        pairing: bool,
    }
    impl PanelModel for HoldModel {
        fn kind(&self) -> PanelKind {
            self.kind
        }
        fn rows(&self) -> Vec<Row> {
            vec![Row::Separator]
        }
        fn input(&mut self, i: PanelInput) -> Vec<Action> {
            if i == PanelInput::Click(WidgetId(9)) {
                self.typing = !self.typing;
            }
            if i == PanelInput::Click(WidgetId(8)) {
                self.pairing = !self.pairing;
            }
            vec![Action::WifiConnectNew { ssid: b"x".to_vec(), auth: auth(), password: Some("secret".into()) }]
        }
        fn focused_input(&self) -> Option<WidgetId> {
            self.typing.then_some(WidgetId(9))
        }
        fn holds_open(&self) -> bool {
            self.typing || self.pairing
        }
    }
    fn auth() -> windypill_core::panel::WifiAuth {
        windypill_core::panel::WifiAuth::Wpa2Psk
    }
    fn hold_model(panel: SysPanel) -> Box<dyn PanelModel> {
        Box::new(HoldModel { kind: panel.kind(), typing: false, pairing: false })
    }

    #[test]
    fn toggle_opens_switches_and_closes_to_expanded() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        assert_eq!(v.take(), vec![Call::Open(PanelKind::Volume, 3), Call::Focus(false), Call::Hold(false)]);
        p.toggle(SysPanel::Network, &mut v);
        assert_eq!(v.take(), vec![Call::Open(PanelKind::Network, 3), Call::Focus(false), Call::Hold(false)]);
        assert_eq!(p.open_kind(), Some(PanelKind::Network));
        assert!(!p.take_trim_pending(), "switching panels is not a close");
        p.toggle(SysPanel::Network, &mut v);
        assert_eq!(v.take(), vec![Call::Close(PillState::Expanded)]);
        assert_eq!(p.open_kind(), None);
        assert!(p.take_trim_pending());
        assert!(!p.take_trim_pending());
    }

    #[test]
    fn settings_link_opens_uri_and_closes() {
        OPENED.with(|o| o.borrow_mut().clear());
        for kind in [SysPanel::Volume, SysPanel::Battery, SysPanel::Network, SysPanel::Bluetooth] {
            let (mut p, mut v) = (panels(), FakeView::new());
            p.toggle(kind, &mut v);
            v.take();
            p.input(PanelInput::Click(PLACEHOLDER_LINK), &mut v);
            assert_eq!(v.take(), vec![Call::Close(PillState::Idle)]);
            assert_eq!(p.open_kind(), None);
        }
        let opened = OPENED.with(|o| o.borrow().clone());
        assert_eq!(
            opened,
            vec!["ms-settings:sound", "ms-settings:batterysaver", "ms-settings:network-wifi", "ms-settings:bluetooth"]
        );
    }

    #[test]
    fn other_input_refreshes_rows_and_syncs() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Battery, &mut v);
        v.take();
        p.input(PanelInput::Click(WidgetId(99)), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(3), Call::Focus(false), Call::Hold(false)]);
    }

    #[test]
    fn escape_closes_to_idle() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        v.take();
        p.input(PanelInput::Key(EditKey::Escape), &mut v);
        assert_eq!(v.take(), vec![Call::Close(PillState::Idle)]);
        assert_eq!(p.open_kind(), None);
        assert!(p.take_trim_pending());
    }

    #[test]
    fn island_close_drops_model_unless_stale() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        // Báo đóng cũ tới sau khi bảng này đã mở lại: giữ model.
        p.closed(&v);
        assert_eq!(p.open_kind(), Some(PanelKind::Volume));
        // Island đã đóng (rời chuột / toàn màn hình → vạch).
        v.state = PillState::Line;
        p.closed(&v);
        assert_eq!(p.open_kind(), None);
        assert!(p.take_trim_pending());
        // Không có bảng: không làm gì.
        p.closed(&v);
        assert!(!p.take_trim_pending());
    }

    #[test]
    fn input_without_panel_is_ignored() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.input(PanelInput::Click(PLACEHOLDER_LINK), &mut v);
        p.posted(1, Box::new(5u8), &mut v);
        assert!(v.take().is_empty());
    }

    #[test]
    fn focus_and_hold_follow_model() {
        let mut p = hold_panels();
        let mut v = FakeView::new();
        p.toggle(SysPanel::Network, &mut v);
        v.take();
        p.input(PanelInput::Click(WidgetId(9)), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(1), Call::Focus(true), Call::Hold(true)]);
        assert!(!v.leave_elapsed(), "typing with focus holds the panel open");
        p.on_keyboard_focus(true, &mut v);
        assert!(v.take().is_empty());
        // Bảng không còn trên island (đã đóng, báo đóng chưa tới): không đụng island.
        v.state = PillState::Idle;
        p.on_keyboard_focus(false, &mut v);
        assert!(v.take().is_empty());
    }

    #[test]
    fn refused_focus_releases_typing_hold_so_leave_closes() {
        let mut p = hold_panels();
        let mut v = FakeView::new();
        v.refuse = true;
        p.toggle(SysPanel::Network, &mut v);
        v.take();
        p.input(PanelInput::Click(WidgetId(9)), &mut v);
        // Windows từ chối: ô nhập không nhận phím → không giữ mở.
        assert_eq!(v.take(), vec![Call::Rows(1), Call::Focus(true), Call::Hold(false)]);
        // Island báo focus=false sau đó: vẫn không giữ.
        p.on_keyboard_focus(false, &mut v);
        assert_eq!(v.take(), vec![Call::Hold(false)]);
        // Rời chuột: island đóng, báo về Panels.
        assert!(v.leave_elapsed());
        p.closed(&v);
        assert_eq!(p.open_kind(), None);
        assert!(p.take_trim_pending());
    }

    #[test]
    fn refused_focus_keeps_pairing_hold() {
        let mut p = hold_panels();
        let mut v = FakeView::new();
        v.refuse = true;
        p.toggle(SysPanel::Bluetooth, &mut v);
        p.input(PanelInput::Click(WidgetId(8)), &mut v);
        v.take();
        // Đang ghép đôi và ô PIN có focus nhưng Windows từ chối kích hoạt → không giữ (ô không nhận phím);
        // ô PIN thôi focus, chỉ còn ghép đôi → giữ.
        p.input(PanelInput::Click(WidgetId(9)), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(1), Call::Focus(true), Call::Hold(false)]);
        p.input(PanelInput::Click(WidgetId(9)), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(1), Call::Focus(false), Call::Hold(true)]);
        // Island xoá hold (vd. từ chối kích hoạt lần trước) rồi báo focus=false: ghép đôi được giữ lại.
        v.hold = false;
        p.on_keyboard_focus(false, &mut v);
        assert_eq!(v.take(), vec![Call::Hold(true)]);
        assert!(!v.leave_elapsed());
    }

    fn customize(p: &mut Panels, v: &mut FakeView, saved: Appearance) {
        p.toggle_with(PanelKind::Customize, move || Box::new(CustomizeModel::new(saved)), v);
    }

    #[test]
    fn customize_preview_and_apply_reach_app() {
        let (mut p, mut v) = (panels(), FakeView::new());
        let saved = Appearance::default();
        customize(&mut p, &mut v, saved);
        assert_eq!(p.open_kind(), Some(PanelKind::Customize));
        assert!(p.take_actions().is_empty());
        p.input(PanelInput::Slide(customize::PILL_WIDTH, 1.0), &mut v);
        let wide = Appearance { pill_width_dip: 200.0, ..saved };
        assert_eq!(p.take_actions(), vec![Action::PreviewAppearance(wide)]);
        p.input(PanelInput::Click(customize::APPLY), &mut v);
        assert_eq!(p.take_actions(), vec![Action::SaveAppearance(wide)]);
        assert_eq!(p.open_kind(), Some(PanelKind::Customize), "apply keeps the panel open");
        // Đã áp dụng: đóng không trả về gì.
        p.toggle_with(PanelKind::Customize, || unreachable!(), &mut v);
        assert_eq!(v.take().last(), Some(&Call::Close(PillState::Expanded)));
        assert!(p.take_actions().is_empty());
    }

    #[test]
    fn customize_closed_unapplied_returns_saved_on_every_path() {
        let saved = Appearance { color: PillColor::Moss, ..Appearance::default() };
        let preview = |p: &mut Panels, v: &mut FakeView| {
            p.input(PanelInput::Slide(customize::OPACITY, 0.0), v);
            assert_eq!(p.take_actions().len(), 1);
        };
        let back = vec![Action::PreviewAppearance(saved)];

        // Rời chuột 800 ms: island đóng và báo.
        let (mut p, mut v) = (panels(), FakeView::new());
        customize(&mut p, &mut v, saved);
        preview(&mut p, &mut v);
        assert!(v.leave_elapsed());
        p.closed(&v);
        assert_eq!(p.take_actions(), back);
        assert!(p.take_trim_pending());

        // Đổi sang bảng hệ thống.
        let (mut p, mut v) = (panels(), FakeView::new());
        customize(&mut p, &mut v, saved);
        preview(&mut p, &mut v);
        p.toggle(SysPanel::Volume, &mut v);
        assert_eq!(p.take_actions(), back);
        assert_eq!(p.open_kind(), Some(PanelKind::Volume));

        // Esc.
        let (mut p, mut v) = (panels(), FakeView::new());
        customize(&mut p, &mut v, saved);
        preview(&mut p, &mut v);
        p.input(PanelInput::Key(EditKey::Escape), &mut v);
        assert_eq!(p.take_actions(), back);

        // Hoàn tác: xem trước lại giá trị đã lưu, bảng vẫn mở.
        let (mut p, mut v) = (panels(), FakeView::new());
        customize(&mut p, &mut v, saved);
        preview(&mut p, &mut v);
        p.input(PanelInput::Click(customize::REVERT), &mut v);
        assert_eq!(p.take_actions(), back);
        p.closed(&v);
        assert!(p.take_actions().is_empty(), "stale close report: panel still shown");
    }

    /// Tài nguyên giả của bảng: đếm số lần được dựng và bị drop (như huỷ đăng ký theo dõi).
    struct Keep(Rc<Cell<i32>>);
    impl Drop for Keep {
        fn drop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }

    use std::cell::Cell;
    use std::rc::Rc;
    use windypill_core::panel::volume::{output_id, OutputDevice, MUTE, SETTINGS, SLIDER, TAG_MASTER, TAG_SWITCH};

    /// Panels với bảng âm lượng giả: mỗi lần dựng tăng `alive`, model đọc mức `level`.
    fn volume_panels(alive: Rc<Cell<i32>>, level: Rc<Cell<f32>>) -> Panels {
        Panels::with(
            Box::new(move |panel, _gen| {
                if panel != SysPanel::Volume {
                    return placeholder(panel);
                }
                alive.set(alive.get() + 1);
                let outs = vec![
                    OutputDevice { id: "a".into(), name: "Loa".into(), is_default: true },
                    OutputDevice { id: "b".into(), name: "Tai nghe".into(), is_default: false },
                ];
                Opened {
                    model: Box::new(VolumeModel::new(level.get(), false, outs)),
                    keep: Some(Box::new(Keep(alive.clone()))),
                }
            }),
            record_uri,
        )
    }

    fn slider_label(p: &Panels) -> String {
        let rows = p.model.as_ref().unwrap().rows();
        match &rows[0] {
            Row::Slider { label, .. } => label.clone(),
            r => panic!("{r:?}"),
        }
    }

    #[test]
    fn volume_actions_reach_app_and_rows_refresh() {
        let (alive, level) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0.5)));
        let (mut p, mut v) = (volume_panels(alive.clone(), level), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        assert_eq!(alive.get(), 1, "watch registered while open");
        v.take();
        p.input(PanelInput::Slide(SLIDER, 0.3), &mut v);
        p.input(PanelInput::Click(MUTE), &mut v);
        p.input(PanelInput::Click(output_id(1)), &mut v);
        assert_eq!(
            p.take_actions(),
            vec![Action::SetVolume(0.3), Action::SetMute(true), Action::SetDefaultOutput("b".into())]
        );
        assert_eq!(v.take().iter().filter(|c| matches!(c, Call::Rows(_))).count(), 3);
        // Đóng bảng: tài nguyên (đăng ký theo dõi) bị drop.
        p.toggle(SysPanel::Volume, &mut v);
        assert_eq!(alive.get(), 0);
    }

    #[test]
    fn wheel_on_volume_slider_reaches_app() {
        let (alive, level) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0.5)));
        let (mut p, mut v) = (volume_panels(alive, level), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        v.take();
        p.input(PanelInput::Wheel(MUTE, 120), &mut v);
        assert_eq!(p.take_actions(), vec![Action::SetVolume(0.52)]);
        assert_eq!(slider_label(&p), "52%");
        assert_eq!(v.take().first(), Some(&Call::Rows(6)));
    }

    #[test]
    fn volume_settings_link_opens_and_closes() {
        OPENED.with(|o| o.borrow_mut().clear());
        let (alive, level) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0.5)));
        let (mut p, mut v) = (volume_panels(alive.clone(), level), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        v.take();
        p.input(PanelInput::Click(SETTINGS), &mut v);
        assert_eq!(v.take(), vec![Call::Close(PillState::Idle)]);
        assert_eq!(OPENED.with(|o| o.borrow().clone()), vec!["ms-settings:sound"]);
        assert_eq!(alive.get(), 0);
    }

    #[test]
    fn posted_master_reaches_model_and_redraws() {
        let (alive, level) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0.5)));
        let (mut p, mut v) = (volume_panels(alive, level), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        v.take();
        p.posted(p.tag(TAG_MASTER), Box::new((0.8f32, false)), &mut v);
        assert_eq!(slider_label(&p), "80%");
        assert_eq!(v.take(), vec![Call::Rows(6), Call::Focus(false), Call::Hold(false)]);
        assert!(p.take_actions().is_empty());
    }

    #[test]
    fn worker_panicked_reaches_model() {
        let (alive, level) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0.5)));
        let (mut p, mut v) = (volume_panels(alive, level), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        v.take();
        p.posted(p.tag(TAG_SWITCH), Box::new(WorkerPanicked), &mut v);
        // Đổi loa hỏng: phần chọn loa ẩn (Slider, Separator, Link).
        assert_eq!(v.take().first(), Some(&Call::Rows(3)));
    }

    #[test]
    fn reload_rebuilds_open_system_panel_in_place() {
        let (alive, level) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0.5)));
        let (mut p, mut v) = (volume_panels(alive.clone(), level.clone()), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        v.take();
        level.set(0.2);
        p.posted(p.tag(TAG_AUDIO_DEVICES), Box::new(Reload(SysPanel::Volume)), &mut v);
        assert_eq!(alive.get(), 1, "old watch dropped, new one registered");
        assert_eq!(slider_label(&p), "20%");
        assert_eq!(v.take(), vec![Call::Rows(6), Call::Focus(false), Call::Hold(false)]);
        assert!(!p.take_trim_pending());
        // Bảng đã đóng trên island (báo đóng chưa tới): không dựng lại.
        v.state = PillState::Idle;
        p.posted(p.tag(TAG_AUDIO_DEVICES), Box::new(Reload(SysPanel::Volume)), &mut v);
        assert!(v.take().is_empty());
        // Bảng Tuỳ chỉnh (không phải bảng hệ thống): Reload không làm gì.
        let mut v = FakeView::new();
        customize(&mut p, &mut v, Appearance::default());
        assert_eq!(alive.get(), 0);
        v.take();
        p.posted(p.tag(TAG_AUDIO_DEVICES), Box::new(Reload(SysPanel::Volume)), &mut v);
        assert!(v.take().is_empty());
        assert_eq!(p.open_kind(), Some(PanelKind::Customize));
    }

    /// Bảng hệ thống đếm số lần dựng theo loại.
    fn counting_panels(opens: Rc<RefCell<Vec<(SysPanel, u32)>>>) -> Panels {
        Panels::with(
            Box::new(move |panel, gen| {
                opens.borrow_mut().push((panel, gen));
                if panel == SysPanel::Volume {
                    Opened::model(Box::new(VolumeModel::new(0.5, false, vec![
                        OutputDevice { id: "a".into(), name: "Loa".into(), is_default: true },
                        OutputDevice { id: "b".into(), name: "Tai nghe".into(), is_default: false },
                    ])))
                } else {
                    placeholder(panel)
                }
            }),
            record_uri,
        )
    }

    #[test]
    fn reload_for_volume_does_not_rebuild_network() {
        let opens = Rc::new(RefCell::new(Vec::new()));
        let (mut p, mut v) = (counting_panels(opens.clone()), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        // Theo dõi thiết bị của bảng âm lượng báo đổi; trước khi kết quả tới, người dùng bấm icon mạng.
        let queued = p.tag(TAG_AUDIO_DEVICES);
        p.toggle(SysPanel::Network, &mut v);
        v.take();
        p.posted(queued, Box::new(Reload(SysPanel::Volume)), &mut v);
        assert!(v.take().is_empty());
        assert_eq!(opens.borrow().len(), 2, "network not rebuilt: {:?}", opens.borrow());
        // Kể cả khi thế hệ trùng (vd. tag gắn sau khi đổi bảng): đúng bảng mới dựng lại.
        p.posted(p.tag(TAG_AUDIO_DEVICES), Box::new(Reload(SysPanel::Volume)), &mut v);
        assert!(v.take().is_empty());
        assert_eq!(opens.borrow().len(), 2);
        assert_eq!(p.open_kind(), Some(PanelKind::Network));
    }

    fn item_count(p: &Panels) -> usize {
        p.model.as_ref().unwrap().rows().iter().filter(|r| matches!(r, Row::Item { .. })).count()
    }

    #[test]
    fn stale_results_do_not_reach_reopened_or_reloaded_model() {
        let opens = Rc::new(RefCell::new(Vec::new()));
        let (mut p, mut v) = (counting_panels(opens.clone()), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        let old_switch = p.tag(TAG_SWITCH);
        let old_master = p.tag(TAG_MASTER);
        // Đóng rồi mở lại trước khi lệnh đổi loa (chậm) trả lỗi.
        p.toggle(SysPanel::Volume, &mut v);
        p.toggle(SysPanel::Volume, &mut v);
        v.take();
        p.posted(old_switch, Box::new(Err::<(), String>("busy".into())), &mut v);
        p.posted(old_switch, Box::new(WorkerPanicked), &mut v);
        assert_eq!(item_count(&p), 2, "stale switch failure must not hide the outputs");
        p.posted(old_master, Box::new((0.9f32, false)), &mut v);
        assert_eq!(slider_label(&p), "50%");
        assert!(v.take().is_empty());
        assert!(!p.is_current(old_master));
        // Tải lại cũng đổi thế hệ: mức của loa cũ xếp trước Reload bị bỏ.
        let before_reload = p.tag(TAG_MASTER);
        p.posted(p.tag(TAG_AUDIO_DEVICES), Box::new(Reload(SysPanel::Volume)), &mut v);
        p.posted(before_reload, Box::new((0.9f32, false)), &mut v);
        assert_eq!(slider_label(&p), "50%");
        // Kết quả của thế hệ hiện tại vẫn tới.
        p.posted(p.tag(TAG_MASTER), Box::new((0.9f32, false)), &mut v);
        assert_eq!(slider_label(&p), "90%");
        let gens: Vec<u32> = opens.borrow().iter().map(|o| o.1).collect();
        assert_eq!(gens.len(), 3);
        assert!(gens.windows(2).all(|w| w[0] != w[1]), "{gens:?}");
    }

    #[test]
    fn stamp_round_trips() {
        assert_eq!(split(stamp(TAG_SWITCH, 7)), (7, TAG_SWITCH));
        assert_eq!(split(stamp(TAG_MASTER, 0x1_0005)), (5, TAG_MASTER));
    }

    #[test]
    fn switching_panels_drops_volume_watch_first() {
        let (alive, level) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0.5)));
        let (mut p, mut v) = (volume_panels(alive.clone(), level), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        p.toggle(SysPanel::Network, &mut v);
        assert_eq!(alive.get(), 0);
        p.toggle(SysPanel::Volume, &mut v);
        assert_eq!(alive.get(), 1);
        // Island tự đóng (rời chuột).
        assert!(v.leave_elapsed());
        p.closed(&v);
        assert_eq!(alive.get(), 0);
    }

    fn battery_panels(alive: Rc<Cell<i32>>) -> Panels {
        use windypill_core::panel::battery::{ModeState, PowerInfo};
        use windypill_core::panel::PowerMode;
        Panels::with(
            Box::new(move |panel, _gen| {
                if panel != SysPanel::Battery {
                    return placeholder(panel);
                }
                alive.set(alive.get() + 1);
                let info = PowerInfo { percent: 78, on_ac: false, seconds_left: Some(11400), saver_on: false };
                Opened {
                    model: Box::new(BatteryModel::new(info, ModeState::Mode(PowerMode::Balanced))),
                    keep: Some(Box::new(Keep(alive.clone()))),
                }
            }),
            record_uri,
        )
    }

    #[test]
    fn battery_mode_reaches_app_and_readback_redraws() {
        use windypill_core::panel::battery::{ModeState, PowerSnapshot, PERFORMANCE, SAVER_LINK, TAG_MODE, TAG_STATE};
        use windypill_core::panel::PowerMode;
        let alive = Rc::new(Cell::new(0));
        let (mut p, mut v) = (battery_panels(alive.clone()), FakeView::new());
        p.toggle(SysPanel::Battery, &mut v);
        assert_eq!(alive.get(), 1, "power watch registered while open");
        assert_eq!(v.take(), vec![Call::Open(PanelKind::Battery, 5), Call::Focus(false), Call::Hold(false)]);
        p.input(PanelInput::Click(PERFORMANCE), &mut v);
        assert_eq!(p.take_actions(), vec![Action::SetPowerMode(PowerMode::Performance)]);
        // Đọc lại sau khi đặt: Windows giữ gói khác → phần chọn thay bằng dòng tên gói (số hàng giữ nguyên).
        v.take();
        p.posted(p.tag(TAG_MODE), Box::new(ModeState::OtherScheme("High performance".into())), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(5), Call::Focus(false), Call::Hold(false)]);
        // Không đọc được chế độ: phần chọn ẩn.
        p.posted(p.tag(TAG_STATE), Box::new(PowerSnapshot { info: None, mode: ModeState::Unavailable }), &mut v);
        assert_eq!(v.take().first(), Some(&Call::Rows(3)));
        assert!(p.take_actions().is_empty());
        // Đóng: bỏ đăng ký theo dõi nguồn.
        p.toggle(SysPanel::Battery, &mut v);
        assert_eq!(alive.get(), 0);
        // Hàng Trình tiết kiệm pin mở Settings và đóng bảng.
        OPENED.with(|o| o.borrow_mut().clear());
        p.toggle(SysPanel::Battery, &mut v);
        v.take();
        p.input(PanelInput::Click(SAVER_LINK), &mut v);
        assert_eq!(v.take(), vec![Call::Close(PillState::Idle)]);
        assert_eq!(OPENED.with(|o| o.borrow().clone()), vec!["ms-settings:batterysaver"]);
        assert_eq!(alive.get(), 0);
    }

    /// Bảng Wi-Fi giả (không phiên WLAN): A đã lưu, C mới WPA2, E doanh nghiệp.
    fn wifi_panels() -> Panels {
        use windypill_core::panel::wifi::Network;
        use windypill_core::panel::WifiAuth;
        let n = |s: &str, auth, profile: Option<&str>| Network {
            ssid: s.as_bytes().to_vec(),
            name: s.into(),
            signal: 80,
            auth,
            connected: false,
            profile: profile.map(Into::into),
        };
        Panels::with(
            Box::new(move |panel, _gen| {
                if panel != SysPanel::Network {
                    return placeholder(panel);
                }
                let mut m = WifiModel::new();
                m.set_radio(Some(true));
                m.set_networks(vec![
                    n("A", WifiAuth::Wpa2Psk, Some("A")),
                    n("C", WifiAuth::Wpa2Psk, None),
                    n("E", WifiAuth::Enterprise, None),
                ]);
                Opened::model(Box::new(m))
            }),
            record_uri,
        )
    }

    #[test]
    fn wifi_password_entry_focuses_holds_and_submits() {
        use windypill_core::panel::wifi::net_id;
        let (mut p, mut v) = (wifi_panels(), FakeView::new());
        p.toggle(SysPanel::Network, &mut v);
        assert_eq!(v.take(), vec![Call::Open(PanelKind::Network, 6), Call::Focus(false), Call::Hold(false)]);
        // Bấm hàng: chỉ mở dải nút [Kết nối], chưa nhận phím.
        p.input(PanelInput::Click(net_id(1)), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(7), Call::Focus(false), Call::Hold(false)]);
        p.input(PanelInput::Click(wifi::CONNECT), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(7), Call::Focus(true), Call::Hold(true)]);
        assert!(!v.leave_elapsed(), "typing a password holds the panel open");
        for c in "12345678".chars() {
            p.input(PanelInput::Char(c), &mut v);
        }
        v.take();
        p.input(PanelInput::Key(EditKey::Enter), &mut v);
        // Lệnh nối làm trong Panels (không có phiên → bỏ), không chuyển cho app; ô nhập đóng, "Đang kết nối…" + [Huỷ].
        assert!(p.take_actions().is_empty());
        assert_eq!(v.take(), vec![Call::Rows(8), Call::Focus(false), Call::Hold(false)]);
        // Huỷ (không có phiên → chỉ log): về trạng thái thường, dải nút của C hiện lại.
        p.input(PanelInput::Click(wifi::CANCEL), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(7), Call::Focus(false), Call::Hold(false)]);
    }

    thread_local! {
        /// Lệnh Wi-Fi tới Panels khi không có phiên WLAN (Debug, mật khẩu đã che).
        pub(super) static WIFI_ACTIONS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn wifi_actions() -> Vec<String> {
        WIFI_ACTIONS.with(|v| std::mem::take(&mut *v.borrow_mut()))
    }

    /// Huỷ → Kết nối lại ngay → kết quả "đã huỷ" của lượt cũ tới: không xoá profile của lượt mới. Lượt mới bắt đầu
    /// rồi thất bại thật: xoá đúng một lần.
    #[test]
    fn wifi_late_cancelled_result_keeps_new_profile() {
        use windypill_core::panel::wifi::{net_id, ConnectOutcome, TAG_UPDATE};
        let (mut p, mut v) = (wifi_panels(), FakeView::new());
        p.toggle(SysPanel::Network, &mut v);
        p.input(PanelInput::Click(net_id(1)), &mut v);
        p.input(PanelInput::Click(wifi::CONNECT), &mut v);
        for c in "12345678".chars() {
            p.input(PanelInput::Char(c), &mut v);
        }
        p.input(PanelInput::Key(EditKey::Enter), &mut v);
        p.input(PanelInput::Click(wifi::CANCEL), &mut v);
        p.input(PanelInput::Click(wifi::CONNECT), &mut v);
        for c in "12345678".chars() {
            p.input(PanelInput::Char(c), &mut v);
        }
        p.input(PanelInput::Key(EditKey::Enter), &mut v);
        wifi_actions();
        let tag = p.tag(TAG_UPDATE);
        p.posted(tag, Box::new(WifiUpdate::Connect(b"C".to_vec(), ConnectOutcome::Failed(0x38001))), &mut v);
        assert!(wifi_actions().is_empty(), "stale cancelled result: nothing deleted");
        p.posted(tag, Box::new(WifiUpdate::Started(b"C".to_vec())), &mut v);
        p.posted(tag, Box::new(WifiUpdate::Connect(b"C".to_vec(), ConnectOutcome::Failed(0x2800B))), &mut v);
        let acts = wifi_actions();
        assert_eq!(acts.len(), 1, "{acts:?}");
        assert!(acts[0].starts_with("WifiDropCreated"), "{acts:?}");
    }

    #[test]
    fn wifi_forget_without_session_is_harmless() {
        use windypill_core::panel::wifi::net_id;
        let (mut p, mut v) = (wifi_panels(), FakeView::new());
        p.toggle(SysPanel::Network, &mut v);
        p.input(PanelInput::Click(net_id(0)), &mut v);
        v.take();
        p.input(PanelInput::Click(wifi::FORGET), &mut v);
        // A thành "chưa lưu": dải chỉ còn [Kết nối].
        assert_eq!(v.take(), vec![Call::Rows(7), Call::Focus(false), Call::Hold(false)]);
        assert!(p.take_actions().is_empty());
    }

    #[test]
    fn wifi_enterprise_opens_settings_and_closes() {
        use windypill_core::panel::wifi::net_id;
        OPENED.with(|o| o.borrow_mut().clear());
        let (mut p, mut v) = (wifi_panels(), FakeView::new());
        p.toggle(SysPanel::Network, &mut v);
        v.take();
        p.input(PanelInput::Click(net_id(2)), &mut v);
        assert_eq!(v.take().first(), Some(&Call::Rows(7)), "row click opens the strip only");
        p.input(PanelInput::Click(wifi::OPEN_SETTINGS), &mut v);
        assert_eq!(v.take(), vec![Call::Close(PillState::Idle)]);
        assert_eq!(OPENED.with(|o| o.borrow().clone()), vec!["ms-settings:network-wifi"]);
    }

    #[test]
    fn wifi_radio_readback_and_failure_reach_model() {
        use windypill_core::panel::wifi::TAG_RADIO;
        let (mut p, mut v) = (wifi_panels(), FakeView::new());
        p.toggle(SysPanel::Network, &mut v);
        v.take();
        // Radio tắt: Header, "Wi-Fi đang tắt", vạch ngăn, Settings.
        p.posted(p.tag(TAG_RADIO), Box::new(WifiUpdate::Radio(Some(false))), &mut v);
        assert_eq!(v.take().first(), Some(&Call::Rows(4)));
        // Bật lại (Windows xác nhận): model phát quét — không có phiên thì bỏ, không panic.
        p.posted(p.tag(TAG_RADIO), Box::new(WifiUpdate::Radio(Some(true))), &mut v);
        assert_eq!(v.take().first(), Some(&Call::Rows(4)));
        p.posted(p.tag(TAG_RADIO), Box::new(WorkerPanicked), &mut v);
        assert_eq!(v.take().first(), Some(&Call::Rows(4)));
        assert!(p.take_actions().is_empty());
    }

    #[test]
    fn wlan_event_without_session_is_harmless() {
        let (mut p, mut v) = (wifi_panels(), FakeView::new());
        p.toggle(SysPanel::Network, &mut v);
        v.take();
        let tag = p.tag(wifi::TAG_WLAN);
        p.posted(tag, Box::new(WlanEvent::ConnectFailed { ssid: b"C".to_vec(), reason: 0x48014 }), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(6), Call::Focus(false), Call::Hold(false)]);
        assert!(!p.wifi_open());
        assert_eq!(p.wifi_connected_signal(), None);
        // Thế hệ cũ (bảng đã đóng/mở lại): bỏ.
        p.toggle(SysPanel::Network, &mut v);
        p.toggle(SysPanel::Network, &mut v);
        v.take();
        p.posted(tag, Box::new(WlanEvent::ScanDone), &mut v);
        assert!(v.take().is_empty());
    }

    /// Bảng Bluetooth giả: model thật (`new(true)` như app), radio bật, một tai nghe và một bàn phím; `BtKeep` với
    /// `live: false` nên lệnh Bt* chỉ được theo dõi (không tìm / ghép đôi / nối / quên thật).
    fn bt_panels() -> Panels {
        use windypill_core::panel::bluetooth::{BtDevice, BtKind};
        Panels::with(
            Box::new(|panel, _gen| {
                if panel != SysPanel::Bluetooth {
                    return placeholder(panel);
                }
                let mut m = BluetoothModel::new(true);
                m.set_radio(Some(true));
                m.set_paired(vec![
                    BtDevice { id: "h".into(), name: "Tai nghe".into(), kind: BtKind::Audio, connected: false },
                    BtDevice { id: "k".into(), name: "Bàn phím".into(), kind: BtKind::Input, connected: false },
                ]);
                Opened { model: Box::new(m), keep: Some(Box::new(BtKeep { live: false, ..BtKeep::new(0) })) }
            }),
            record_uri,
        )
    }

    fn pair_event(attempt: u32, ev: BtPairEv) -> Box<BtPairEvent> {
        Box::new(BtPairEvent { attempt, id: "p".into(), ev })
    }

    fn rows_of(p: &Panels) -> Vec<Row> {
        p.model.as_ref().unwrap().rows()
    }

    fn has_status(p: &Panels, text: &str) -> bool {
        rows_of(p).iter().any(|r| matches!(r, Row::Status { text: t, .. } if t.contains(text)))
    }

    #[test]
    fn bluetooth_discovery_failure_releases_hold() {
        // Dựng lỗi.
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        p.toggle(SysPanel::Bluetooth, &mut v);
        p.input(PanelInput::Click(bt::ADD), &mut v);
        assert_eq!(v.calls.last(), Some(&Call::Hold(true)));
        assert!(p.keep::<BtKeep>().unwrap().want_discovery);
        v.take();
        p.posted(p.tag(TAG_BT_DISCOVERY), Box::new(BtStarted::Discovery(Err(0x8007_001F))), &mut v);
        assert_eq!(v.take()[1..], [Call::Focus(false), Call::Hold(false)]);
        assert!(has_status(&p, "Không tìm được thiết bị"));
        assert!(!has_status(&p, "Đang tìm"));
        assert!(!p.keep::<BtKeep>().unwrap().want_discovery);
        assert!(v.leave_elapsed(), "panel closes on mouse leave");

        // Luồng dựng không chạy được (WorkerPanicked).
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        p.toggle(SysPanel::Bluetooth, &mut v);
        p.input(PanelInput::Click(bt::ADD), &mut v);
        v.take();
        p.posted(p.tag(TAG_BT_DISCOVERY), Box::new(WorkerPanicked), &mut v);
        assert_eq!(v.take().last(), Some(&Call::Hold(false)));
        assert!(has_status(&p, "Không tìm được thiết bị"));

        // Lỗi tới sau khi đã Quay lại: không đổi gì.
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        p.toggle(SysPanel::Bluetooth, &mut v);
        p.input(PanelInput::Click(bt::ADD), &mut v);
        p.input(PanelInput::Click(bt::BACK), &mut v);
        p.posted(p.tag(TAG_BT_DISCOVERY), Box::new(BtStarted::Discovery(Err(1))), &mut v);
        assert!(!has_status(&p, "Không tìm được"));
    }

    #[test]
    fn bluetooth_stale_pair_attempt_is_ignored() {
        use windypill_core::panel::bluetooth::{PairPrompt, FOUND_BASE};
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        bt_pairing_with_pin(&mut p, &mut v);
        // Huỷ lượt 0 (Pairing chưa về), ghép lại cùng thiết bị: lượt 1.
        p.input(PanelInput::Click(bt::CANCEL), &mut v);
        assert!(p.keep::<BtKeep>().unwrap().attempt.is_none());
        p.input(PanelInput::Click(WidgetId(FOUND_BASE)), &mut v);
        assert_eq!(p.keep::<BtKeep>().unwrap().attempt, Some((1, "p".to_owned())));
        // Kết quả / lỗi dựng muộn của lượt 0: bỏ, lượt 1 vẫn chạy.
        p.posted(p.tag(bt::TAG_PAIR_RESULT), pair_event(0, BtPairEv::Done(PairOutcome::Failed("canceled".into()))), &mut v);
        p.posted(p.tag(TAG_BT_PAIRING), Box::new(BtStarted::Pairing(0, Err(5))), &mut v);
        p.posted(p.tag(bt::TAG_PROMPT), pair_event(0, BtPairEv::Prompt(PairPrompt::ConfirmOnly)), &mut v);
        assert!(p.model.as_ref().unwrap().holds_open_without_focus(), "attempt 1 still pairing");
        assert!(!has_status(&p, "Không ghép đôi"));
        assert!(!has_status(&p, "Ghép đôi với"), "stale prompt not shown");
        assert!(p.keep::<BtKeep>().unwrap().attempt.is_some());
        // Lượt 1: hỏi rồi ghép được → về danh sách, hết lượt.
        p.posted(p.tag(bt::TAG_PROMPT), pair_event(1, BtPairEv::Prompt(PairPrompt::ConfirmOnly)), &mut v);
        assert!(has_status(&p, "Ghép đôi với Phone"));
        p.posted(p.tag(bt::TAG_PAIR_RESULT), pair_event(1, BtPairEv::Done(PairOutcome::Paired)), &mut v);
        assert!(!p.model.as_ref().unwrap().holds_open());
        assert!(p.keep::<BtKeep>().unwrap().attempt.is_none());
        assert!(rows_of(&p).iter().any(|r| matches!(r, Row::Item { title, .. } if title == "Phone")));
    }

    /// Mở màn thêm thiết bị, tìm thấy "Phone", bấm ghép đôi, Windows hỏi PIN.
    fn bt_pairing_with_pin(p: &mut Panels, v: &mut FakeView) {
        use windypill_core::panel::bluetooth::{BtDevice, BtKind, PairPrompt, FOUND_BASE};
        p.toggle(SysPanel::Bluetooth, v);
        p.input(PanelInput::Click(bt::ADD), v);
        let phone = BtDevice { id: "p".into(), name: "Phone".into(), kind: BtKind::Phone, connected: false };
        p.posted(p.tag(bt::TAG_FOUND), Box::new(phone), v);
        p.input(PanelInput::Click(WidgetId(FOUND_BASE)), v);
        p.posted(p.tag(bt::TAG_PROMPT), pair_event(0, BtPairEv::Prompt(PairPrompt::ProvidePin)), v);
    }

    #[test]
    fn bluetooth_pairing_holds_even_when_focus_refused() {
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        v.refuse = true;
        bt_pairing_with_pin(&mut p, &mut v);
        // Ô PIN xin focus, Windows từ chối: island xoá giữ mở; Panels đặt lại vì đang ghép đôi (Ruling M7).
        assert_eq!(v.calls.last(), Some(&Call::Hold(true)), "{:?}", v.calls);
        v.hold = false;
        p.on_keyboard_focus(false, &mut v);
        assert_eq!(v.calls.last(), Some(&Call::Hold(true)));
        assert!(!v.leave_elapsed(), "panel stays while pairing");
        assert_eq!(p.open_kind(), Some(PanelKind::Bluetooth));
    }

    #[test]
    fn bluetooth_radio_lost_while_pairing_releases_hold() {
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        bt_pairing_with_pin(&mut p, &mut v);
        v.take();
        // Mất adapter: model huỷ ghép đôi + dừng tìm (qua `posted`, lệnh dọn dẹp tới Panels), hết giữ bảng.
        p.posted(p.tag(bt::TAG_RADIO), Box::new(None::<bool>), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(3), Call::Focus(false), Call::Hold(false)]);
        assert!(v.leave_elapsed());
        p.closed(&v);
        assert_eq!(p.open_kind(), None);
    }

    #[test]
    fn bluetooth_pair_worker_panic_ends_pairing() {
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        bt_pairing_with_pin(&mut p, &mut v);
        v.take();
        p.posted(p.tag(TAG_BT_PAIRING), Box::new(WorkerPanicked), &mut v);
        let calls = v.take();
        // Vẫn ở màn thêm thiết bị (giữ bảng vì đang tìm), ô PIN đóng.
        assert_eq!(&calls[1..], &[Call::Focus(false), Call::Hold(true)]);
        let rows = p.model.as_ref().unwrap().rows();
        assert!(rows.iter().any(|r| matches!(r, Row::Status { text, .. } if text.contains("Phone"))), "{rows:?}");
        assert!(!rows.iter().any(|r| matches!(r, Row::Input { .. })));
    }

    /// Nhãn các nút của dải nút đang hiện.
    fn bt_strip(p: &Panels) -> Vec<String> {
        rows_of(p)
            .iter()
            .filter_map(|r| match r {
                Row::Actions(b) => Some(b.iter().map(|b| b.label.clone()).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    #[test]
    fn bluetooth_connect_then_refresh() {
        use windypill_core::panel::bluetooth::{BtDevice, BtKind, CONNECT, PAIRED_BASE};
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        p.toggle(SysPanel::Bluetooth, &mut v);
        p.input(PanelInput::Click(WidgetId(PAIRED_BASE)), &mut v);
        assert_eq!(bt_strip(&p), vec!["Kết nối".to_owned(), "Quên thiết bị".to_owned()]);
        p.input(PanelInput::Click(CONNECT), &mut v);
        assert!(has_status(&p, "Đang kết nối…"));
        assert!(bt_strip(&p).is_empty());
        // Kết quả của bảng cũ (thế hệ khác) bị bỏ.
        p.posted(stamp(bt::TAG_OP, p.gen.wrapping_sub(1) & 0xFFFF), Box::new(("h".to_owned(), true)), &mut v);
        assert!(has_status(&p, "Đang kết nối…"));
        // Kết quả đúng: hết bận, "Đã kết nối" ngay; đọc lại danh sách (không chạy thật vì live=false).
        p.posted(p.tag(bt::TAG_OP), Box::new(("h".to_owned(), true)), &mut v);
        assert!(!has_status(&p, "Đang"));
        assert!(rows_of(&p).iter().any(|r| matches!(r, Row::Item { title, subtitle: Some(s), .. } if title == "Tai nghe" && s == "Đã kết nối")));
        // Danh sách đọc lại về.
        let fresh = vec![BtDevice { id: "h".into(), name: "Tai nghe".into(), kind: BtKind::Audio, connected: true }];
        p.posted(p.tag(bt::TAG_PAIRED), Box::new(fresh), &mut v);
        assert!(!rows_of(&p).iter().any(|r| matches!(r, Row::Item { title, .. } if title == "Bàn phím")));
        // Việc nối panic ở luồng phụ: lỗi đỏ, hết bận.
        p.input(PanelInput::Click(WidgetId(PAIRED_BASE)), &mut v);
        p.input(PanelInput::Click(bt::DISCONNECT), &mut v);
        assert!(has_status(&p, "Đang ngắt kết nối…"));
        p.posted(p.tag(bt::TAG_OP), Box::new(WorkerPanicked), &mut v);
        assert!(has_status(&p, "Không ngắt kết nối được"));
        assert_eq!(bt_strip(&p), vec!["Ngắt kết nối".to_owned(), "Quên thiết bị".to_owned()]);
    }

    #[test]
    fn bluetooth_forget_and_settings() {
        use windypill_core::panel::bluetooth::{FORGET, OPEN_SETTINGS, PAIRED_BASE};
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        p.toggle(SysPanel::Bluetooth, &mut v);
        p.input(PanelInput::Click(WidgetId(PAIRED_BASE + 1)), &mut v);
        assert_eq!(bt_strip(&p), vec!["Quên thiết bị".to_owned(), "Cài đặt Bluetooth".to_owned()]);
        p.input(PanelInput::Click(FORGET), &mut v);
        assert!(has_status(&p, "Đang quên thiết bị…"));
        p.posted(p.tag(bt::TAG_OP), Box::new(("k".to_owned(), false)), &mut v);
        assert!(has_status(&p, "Không quên được thiết bị"));
        p.input(PanelInput::Click(FORGET), &mut v);
        p.posted(p.tag(bt::TAG_OP), Box::new(("k".to_owned(), true)), &mut v);
        assert!(!rows_of(&p).iter().any(|r| matches!(r, Row::Item { title, .. } if title == "Bàn phím")));
        assert_eq!(p.open_kind(), Some(PanelKind::Bluetooth));

        // "Cài đặt Bluetooth" trong dải: mở Settings, bảng đóng.
        OPENED.with(|o| o.borrow_mut().clear());
        let (mut p, mut v) = (bt_panels(), FakeView::new());
        p.toggle(SysPanel::Bluetooth, &mut v);
        p.input(PanelInput::Click(WidgetId(PAIRED_BASE + 1)), &mut v);
        v.take();
        p.input(PanelInput::Click(OPEN_SETTINGS), &mut v);
        assert_eq!(v.take(), vec![Call::Close(PillState::Idle)]);
        assert_eq!(OPENED.with(|o| o.borrow().clone()), vec!["ms-settings:bluetooth"]);
    }

    #[test]
    fn reopen_before_close_animation_cancels_trim() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        p.toggle(SysPanel::Volume, &mut v);
        p.toggle(SysPanel::Volume, &mut v);
        assert!(!p.take_trim_pending(), "a panel is open again: no trim");
    }
}

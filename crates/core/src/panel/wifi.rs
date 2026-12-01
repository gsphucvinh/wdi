//! Bảng Wi-Fi: nút gạt radio, danh sách mạng (đang nối, đã lưu, rồi theo sóng), nối mạng đã lưu / mạng mở / mạng mới
//! có mật khẩu (ô nhập mở ngay dưới mạng), ngắt kết nối, trạng thái và lỗi ngay trong bảng, hàng Settings.
//! Danh sách và kết quả nối đến từ lớp hệ thống (WLAN, chỉ khi bảng mở); model không biết gì về `windows`.

use std::any::Any;

use super::text_field::{FieldEvent, FieldKind, TextField};
use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId, WifiAuth};
use crate::glyphs::{settings_svg, wifi_svg};

/// Nút gạt bật/tắt Wi-Fi trên Header.
pub const TOGGLE: WidgetId = WidgetId(1);
pub const SETTINGS: WidgetId = WidgetId(2);
/// Nút "Ngắt" cuối hàng mạng đang nối.
pub const DISCONNECT: WidgetId = WidgetId(3);
/// Ô mật khẩu, nút mắt hiện/ẩn, nút "Nối".
pub const INPUT: WidgetId = WidgetId(4);
pub const REVEAL: WidgetId = WidgetId(5);
pub const SUBMIT: WidgetId = WidgetId(6);
/// Mạng thứ `i` (theo thứ tự đang hiện) là `WidgetId(NET_BASE + i)`.
pub const NET_BASE: u32 = 100;
pub const SETTINGS_URI: &str = "ms-settings:network-wifi";

/// Kết quả gửi về bảng Wi-Fi (`post_to`/`run_in_background`). Payload của `TAG_UPDATE` và `TAG_RADIO`: `WifiUpdate`.
/// `TAG_UPDATE`: lớp app đọc lại danh sách / chuyển thông báo WLAN thành `WifiUpdate`.
pub const TAG_UPDATE: u32 = 0x0A01;
/// `TAG_RADIO`: `WifiUpdate::Radio` đọc ở luồng phụ (lúc mở, và sau lệnh `WifiSetRadio`).
pub const TAG_RADIO: u32 = 0x0A02;
/// `TAG_WLAN`: thông báo thô của WLAN (kiểu của lớp hệ thống); lớp app đổi thành `WifiUpdate`, model không nhận.
pub const TAG_WLAN: u32 = 0x0A03;

pub fn net_id(i: usize) -> WidgetId {
    WidgetId(NET_BASE + i as u32)
}

/// Một mục của `WlanGetAvailableNetworkList` (mỗi BSSID/profile có thể thành một mục).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawNetwork {
    pub ssid: Vec<u8>,
    /// 0..=100.
    pub signal: u8,
    pub auth: WifiAuth,
    pub connected: bool,
    /// Tên profile đã lưu (nếu có).
    pub profile: Option<String>,
}

/// Một mạng đã gộp theo SSID; `name` là SSID đọc lossy UTF-8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub ssid: Vec<u8>,
    pub name: String,
    pub signal: u8,
    pub auth: WifiAuth,
    pub connected: bool,
    pub profile: Option<String>,
}

/// Gộp các mục cùng SSID (giữ sóng mạnh nhất; đang nối / profile lấy từ mục nào có), bỏ mạng ẩn (SSID rỗng);
/// thứ tự: đang nối, đã lưu, rồi sóng giảm dần (cùng hạng giữ thứ tự Windows liệt kê).
pub fn merge_networks(raw: Vec<RawNetwork>) -> Vec<Network> {
    let mut out: Vec<Network> = Vec::with_capacity(raw.len());
    for r in raw {
        if r.ssid.is_empty() {
            continue;
        }
        let signal = r.signal.min(100);
        match out.iter_mut().find(|n| n.ssid == r.ssid) {
            Some(n) => {
                n.signal = n.signal.max(signal);
                n.connected |= r.connected;
                if n.profile.is_none() {
                    n.profile = r.profile;
                }
            }
            None => out.push(Network {
                name: String::from_utf8_lossy(&r.ssid).into_owned(),
                ssid: r.ssid,
                signal,
                auth: r.auth,
                connected: r.connected,
                profile: r.profile,
            }),
        }
    }
    out.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then(b.profile.is_some().cmp(&a.profile.is_some()))
            .then(b.signal.cmp(&a.signal))
    });
    out
}

/// Số vạch sóng 1–3 của chất lượng 0..=100 (như icon mạng trên island).
pub fn signal_bars(signal: u8) -> u8 {
    match signal {
        q if q >= 67 => 3,
        q if q >= 34 => 2,
        _ => 1,
    }
}

/// Escape XML; ký tự XML 1.0 không cho phép (điều khiển < 0x20, U+FFFE/U+FFFF) thành `?` (SSID thật nằm ở `<hex>`).
fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * XML_ESCAPE_MAX);
    xml_escape_into(&mut out, s);
    out
}

/// Mỗi byte vào thành tối đa 6 byte ra (`&quot;`, `&apos;`).
const XML_ESCAPE_MAX: usize = 6;

/// Như `xml_escape`, ghi thẳng vào `out` (không chuỗi trung gian: dùng cho mật khẩu).
fn xml_escape_into(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => out.push('?'),
            c => out.push(c),
        }
    }
}

/// Tên profile Windows lưu cho mạng mới (giá trị `<name>` của `profile_xml` sau khi bỏ escape): SSID đọc lossy,
/// ký tự XML không cho phép thành `?`. Dùng để nối / xoá đúng profile vừa tạo.
pub fn profile_name(ssid: &[u8]) -> String {
    String::from_utf8_lossy(ssid)
        .chars()
        .map(|c| if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' { '?' } else { c })
        .collect()
}

/// Profile WLAN (XML) cho mạng mới: tên profile = tên mạng, SSID bằng `<hex>`, tự nối (`auto`).
/// WPA2-PSK / WPA3-SAE cần mật khẩu (`None` → `None`); mạng mở bỏ qua mật khẩu; doanh nghiệp / khác → `None`
/// (nối trong Settings). Chuỗi trả về chứa mật khẩu: bên gọi xoá sau khi đưa cho Windows. Mật khẩu chỉ được escape
/// thẳng vào chuỗi kết quả, cấp đủ chỗ từ đầu (không chuỗi trung gian, không cấp lại để lại bản sao).
pub fn profile_xml(ssid: &[u8], auth: WifiAuth, password: Option<&str>) -> Option<String> {
    if ssid.is_empty() || ssid.len() > 32 {
        return None;
    }
    let (authentication, encryption, key) = match auth {
        WifiAuth::Open => ("open", "none", None),
        WifiAuth::Wpa2Psk => ("WPA2PSK", "AES", Some(password?)),
        WifiAuth::Wpa3Sae => ("WPA3SAE", "AES", Some(password?)),
        WifiAuth::Enterprise | WifiAuth::Other => return None,
    };
    let name = xml_escape(&profile_name(ssid));
    let hex: String = ssid.iter().map(|b| format!("{b:02X}")).collect();
    const HEAD: &str = r#"<?xml version="1.0"?><WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1">"#;
    const KEY_OPEN: &str =
        "<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>";
    const KEY_CLOSE: &str = "</keyMaterial></sharedKey>";
    let pieces: [&str; 14] = [
        HEAD,
        "<name>",
        "</name><SSIDConfig><SSID><hex>",
        "</hex><name>",
        "</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode>",
        "<MSM><security><authEncryption><authentication>",
        authentication,
        "</authentication><encryption>",
        encryption,
        "</encryption><useOneX>false</useOneX></authEncryption>",
        KEY_OPEN,
        KEY_CLOSE,
        "</security></MSM>",
        "</WLANProfile>",
    ];
    let cap = pieces.iter().map(|p| p.len()).sum::<usize>()
        + 2 * name.len()
        + hex.len()
        + key.map_or(0, |k| k.len() * XML_ESCAPE_MAX);
    let mut out = String::with_capacity(cap);
    out.push_str(HEAD);
    out.push_str("<name>");
    out.push_str(&name);
    out.push_str("</name><SSIDConfig><SSID><hex>");
    out.push_str(&hex);
    out.push_str("</hex><name>");
    out.push_str(&name);
    out.push_str(pieces[4]);
    out.push_str(pieces[5]);
    out.push_str(authentication);
    out.push_str(pieces[7]);
    out.push_str(encryption);
    out.push_str(pieces[9]);
    if let Some(k) = key {
        out.push_str(KEY_OPEN);
        xml_escape_into(&mut out, k);
        out.push_str(KEY_CLOSE);
    }
    out.push_str("</security></MSM></WLANProfile>");
    // Đủ chỗ từ đầu: bộ đệm không bị cấp lại (không bản sao mật khẩu nào bị bỏ lại chưa xoá).
    debug_assert_eq!(out.capacity(), cap);
    Some(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectOutcome {
    Connected,
    WrongPassword,
    /// Mã lý do WLAN (`WLAN_REASON_CODE`).
    Failed(u32),
}

/// `WLAN_REASON_CODE_MSMSEC_CONNECT_BASE` (0x48000) ..= `WLAN_REASON_CODE_MSMSEC_END` (0x4FFFF): lỗi bảo mật khi nối.
const MSMSEC_CONNECT: std::ops::RangeInclusive<u32> = 0x48000..=0x4FFFF;

/// Mã lý do của thông báo nối xong: 0 = nối được; dải bảo mật khi nối = sai mật khẩu; còn lại = lỗi kèm mã.
pub fn classify_reason(code: u32) -> ConnectOutcome {
    match code {
        0 => ConnectOutcome::Connected,
        c if MSMSEC_CONNECT.contains(&c) => ConnectOutcome::WrongPassword,
        c => ConnectOutcome::Failed(c),
    }
}

/// Cập nhật cho model từ lớp hệ thống (`posted` với `TAG_UPDATE` / `TAG_RADIO`).
#[derive(Clone, Debug, PartialEq)]
pub enum WifiUpdate {
    /// Radio Wi-Fi đọc được: `Some(bật)`; `None` = không đọc được (ẩn nút gạt, vẫn hiện danh sách).
    Radio(Option<bool>),
    Networks(Vec<Network>),
    Scanning(bool),
    Connect(Vec<u8>, ConnectOutcome),
    Disconnected,
    /// Lệnh nối bị Windows từ chối ngay (WlanSetProfile / WlanConnect lỗi), kèm mã lỗi.
    RequestFailed(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Radio {
    /// Chưa đọc xong / không đọc được: hiện danh sách, không nút gạt.
    Unknown,
    /// Không có bộ Wi-Fi.
    Missing,
    Off,
    On,
}

pub struct WifiModel {
    radio: Radio,
    networks: Vec<Network>,
    scanning: bool,
    /// Đã bật radio bằng nút gạt: quét khi Windows xác nhận đã bật.
    scan_on_radio: bool,
    /// SSID đang nối (bỏ qua mọi thao tác nối khác tới khi có kết quả).
    connecting: Option<Vec<u8>>,
    /// SSID có ô mật khẩu đang mở.
    entry: Option<Vec<u8>>,
    field: TextField,
    reveal: bool,
    /// Lỗi hiện dưới mạng: (SSID, chữ).
    error: Option<(Vec<u8>, &'static str)>,
}

impl Default for WifiModel {
    fn default() -> Self {
        Self::new()
    }
}

impl WifiModel {
    pub fn new() -> Self {
        Self {
            radio: Radio::Unknown,
            networks: Vec::new(),
            scanning: false,
            scan_on_radio: false,
            connecting: None,
            entry: None,
            field: TextField::new(FieldKind::WpaPassword),
            reveal: false,
            error: None,
        }
    }

    /// `None` = không có bộ Wi-Fi (bảng chỉ còn dòng trạng thái và Settings).
    pub fn set_radio(&mut self, on: Option<bool>) {
        self.radio = match on {
            None => Radio::Missing,
            Some(true) => Radio::On,
            Some(false) => Radio::Off,
        };
        if self.radio != Radio::On {
            self.scan_on_radio = false;
            self.clear_activity();
            self.networks.clear();
            self.scanning = false;
        }
    }

    pub fn set_networks(&mut self, v: Vec<Network>) {
        self.networks = v;
        // Mạng biến mất: bỏ ô nhập / lỗi của nó (ô nhập không còn hàng để bám).
        if self.entry.as_ref().is_some_and(|s| self.find(s).is_none()) {
            self.close_entry();
        }
        if self.error.as_ref().is_some_and(|(s, _)| self.find(s).is_none()) {
            self.error = None;
        }
    }

    pub fn set_scanning(&mut self, on: bool) {
        self.scanning = on;
    }

    /// Kết quả nối của `ssid`. Thất bại chỉ tính khi đúng là mạng bảng đang nối (Windows tự nối mạng khác thì bỏ).
    pub fn connect_result(&mut self, ssid: &[u8], o: ConnectOutcome) {
        match o {
            ConnectOutcome::Connected => {
                if self.connecting.as_deref() == Some(ssid) {
                    self.connecting = None;
                }
                if self.error.as_ref().is_some_and(|(s, _)| s == ssid) {
                    self.error = None;
                }
                if self.entry.as_deref() == Some(ssid) {
                    self.close_entry();
                }
                for n in &mut self.networks {
                    n.connected = n.ssid == ssid;
                }
            }
            ConnectOutcome::WrongPassword | ConnectOutcome::Failed(_) => {
                if self.connecting.as_deref() != Some(ssid) {
                    return;
                }
                self.connecting = None;
                let wrong = o == ConnectOutcome::WrongPassword;
                self.error = Some((ssid.to_vec(), if wrong { "Sai mật khẩu" } else { "Không nối được" }));
                let psk = self.find(ssid).is_some_and(|n| matches!(n.auth, WifiAuth::Wpa2Psk | WifiAuth::Wpa3Sae));
                if wrong && psk {
                    self.open_entry(ssid.to_vec());
                }
            }
        }
    }

    pub fn disconnected(&mut self) {
        for n in &mut self.networks {
            n.connected = false;
        }
    }

    fn find(&self, ssid: &[u8]) -> Option<&Network> {
        self.networks.iter().find(|n| n.ssid == ssid)
    }

    /// Radio cho phép thao tác với danh sách (bật, hoặc chưa biết nhưng đang có danh sách).
    fn usable(&self) -> bool {
        matches!(self.radio, Radio::On | Radio::Unknown)
    }

    fn clear_activity(&mut self) {
        self.connecting = None;
        self.error = None;
        self.close_entry();
    }

    fn open_entry(&mut self, ssid: Vec<u8>) {
        self.field.clear();
        self.reveal = false;
        self.entry = Some(ssid);
    }

    fn close_entry(&mut self) {
        self.field.clear();
        self.reveal = false;
        self.entry = None;
    }

    fn toggle_radio(&mut self) -> Vec<Action> {
        let on = match self.radio {
            Radio::On => false,
            Radio::Off => true,
            Radio::Unknown | Radio::Missing => return Vec::new(),
        };
        // Lạc quan: đổi ngay; kết quả đọc lại (`TAG_RADIO`) sửa nếu Windows không nhận.
        self.set_radio(Some(on));
        if on {
            self.scan_on_radio = true;
            self.scanning = true;
        }
        vec![Action::WifiSetRadio(on)]
    }

    /// Radio đọc lại (lúc mở, sau lệnh bật/tắt). Vừa từ tắt sang bật: quét.
    fn radio_readback(&mut self, on: Option<bool>) -> Vec<Action> {
        let Some(on) = on else {
            if self.radio != Radio::Missing {
                self.radio = Radio::Unknown;
            }
            self.scan_on_radio = false;
            return Vec::new();
        };
        let was = self.radio;
        let pending = self.scan_on_radio;
        self.set_radio(Some(on));
        if on && (was == Radio::Off || pending) {
            self.scanning = true;
            return vec![Action::WifiScan];
        }
        Vec::new()
    }

    fn click_network(&mut self, i: usize) -> Vec<Action> {
        if !self.usable() || self.connecting.is_some() {
            return Vec::new();
        }
        let Some(n) = self.networks.get(i) else { return Vec::new() };
        if n.connected {
            return Vec::new();
        }
        let (ssid, auth, profile) = (n.ssid.clone(), n.auth, n.profile.clone());
        self.error = None;
        if let Some(profile) = profile {
            self.close_entry();
            self.connecting = Some(ssid);
            return vec![Action::WifiConnectSaved { profile }];
        }
        match auth {
            WifiAuth::Open => {
                self.close_entry();
                self.connecting = Some(ssid.clone());
                vec![Action::WifiConnectNew { ssid, auth, password: None }]
            }
            WifiAuth::Wpa2Psk | WifiAuth::Wpa3Sae => {
                if self.entry.as_ref() == Some(&ssid) {
                    self.close_entry();
                } else {
                    self.open_entry(ssid);
                }
                Vec::new()
            }
            WifiAuth::Enterprise | WifiAuth::Other => vec![Action::OpenSettings(SETTINGS_URI)],
        }
    }

    fn submit(&mut self) -> Vec<Action> {
        let Some(ssid) = self.entry.clone() else { return Vec::new() };
        if self.connecting.is_some() || !self.field.is_valid() {
            return Vec::new();
        }
        let Some(auth) = self.find(&ssid).map(|n| n.auth) else { return Vec::new() };
        let password = self.field.take();
        self.close_entry();
        self.error = None;
        self.connecting = Some(ssid.clone());
        vec![Action::WifiConnectNew { ssid, auth, password: Some(password) }]
    }

    fn apply(&mut self, u: WifiUpdate) -> Vec<Action> {
        match u {
            WifiUpdate::Radio(on) => return self.radio_readback(on),
            WifiUpdate::Networks(v) => self.set_networks(v),
            WifiUpdate::Scanning(on) => self.set_scanning(on),
            WifiUpdate::Connect(ssid, o) => self.connect_result(&ssid, o),
            WifiUpdate::Disconnected => self.disconnected(),
            WifiUpdate::RequestFailed(_) => {
                if let Some(ssid) = self.connecting.take() {
                    self.error = Some((ssid, "Không nối được"));
                }
            }
        }
        Vec::new()
    }

    fn network_rows(&self, rows: &mut Vec<Row>) {
        // Mạng đang nối không còn trong danh sách: vẫn báo bận (mọi cú bấm nối đang bị bỏ qua).
        if self.connecting.as_ref().is_some_and(|s| self.find(s).is_none()) {
            rows.push(Row::Status { text: "Đang nối…".to_owned(), tone: Tone::Busy });
        }
        if self.networks.is_empty() {
            let (text, tone) =
                if self.scanning { ("Đang tìm mạng…", Tone::Busy) } else { ("Không thấy mạng nào", Tone::Normal) };
            rows.push(Row::Status { text: text.to_owned(), tone });
            return;
        }
        for (i, n) in self.networks.iter().enumerate() {
            let (subtitle, trailing) = if n.connected {
                (
                    Some("Đã kết nối".to_owned()),
                    Some(Button { id: DISCONNECT, label: "Ngắt".to_owned(), enabled: true }),
                )
            } else if n.profile.is_none() && matches!(n.auth, WifiAuth::Enterprise | WifiAuth::Other) {
                (Some("Nối trong Settings".to_owned()), None)
            } else {
                (None, None)
            };
            rows.push(Row::Item {
                id: net_id(i),
                icon: wifi_svg(signal_bars(n.signal), n.auth != WifiAuth::Open),
                title: n.name.clone(),
                subtitle,
                trailing,
                selected: false,
                enabled: true,
            });
            if self.entry.as_ref() == Some(&n.ssid) {
                rows.push(Row::Input {
                    id: INPUT,
                    placeholder: "Mật khẩu".to_owned(),
                    display: self.field.display(self.reveal),
                    cursor: self.field.cursor(),
                    reveal: REVEAL,
                    submit: Button { id: SUBMIT, label: "Nối".to_owned(), enabled: self.field.is_valid() },
                });
            }
            if self.connecting.as_ref() == Some(&n.ssid) {
                rows.push(Row::Status { text: "Đang nối…".to_owned(), tone: Tone::Busy });
            } else if let Some((_, text)) = self.error.as_ref().filter(|(s, _)| *s == n.ssid) {
                rows.push(Row::Status { text: (*text).to_owned(), tone: Tone::Error });
            }
        }
    }
}

fn settings_link() -> Row {
    Row::Link { id: SETTINGS, icon: settings_svg(), title: "Cài đặt mạng".to_owned() }
}

impl PanelModel for WifiModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Network
    }

    /// Header (nút gạt khi biết radio), danh sách / dòng trạng thái, vạch ngăn, "Cài đặt mạng".
    /// Không có bộ Wi-Fi: chỉ dòng trạng thái và "Cài đặt mạng".
    fn rows(&self) -> Vec<Row> {
        if self.radio == Radio::Missing {
            return vec![
                Row::Status { text: "Không tìm thấy bộ Wi-Fi".to_owned(), tone: Tone::Normal },
                settings_link(),
            ];
        }
        let mut rows = Vec::with_capacity(self.networks.len() + 6);
        let toggle = match self.radio {
            Radio::On => Some((TOGGLE, true)),
            Radio::Off => Some((TOGGLE, false)),
            Radio::Unknown | Radio::Missing => None,
        };
        rows.push(Row::Header { title: "Wi-Fi".to_owned(), toggle });
        if self.radio == Radio::Off {
            rows.push(Row::Status { text: "Wi-Fi đang tắt".to_owned(), tone: Tone::Normal });
        } else {
            self.network_rows(&mut rows);
        }
        rows.push(Row::Separator);
        rows.push(settings_link());
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        if self.radio == Radio::Missing {
            return match i {
                PanelInput::Click(SETTINGS) => vec![Action::OpenSettings(SETTINGS_URI)],
                _ => Vec::new(),
            };
        }
        match i {
            PanelInput::Click(SETTINGS) => vec![Action::OpenSettings(SETTINGS_URI)],
            PanelInput::Click(TOGGLE) => self.toggle_radio(),
            PanelInput::Click(DISCONNECT) => {
                if self.usable() && self.networks.iter().any(|n| n.connected) {
                    vec![Action::WifiDisconnect]
                } else {
                    Vec::new()
                }
            }
            PanelInput::Click(REVEAL) => {
                if self.entry.is_some() {
                    self.reveal = !self.reveal;
                }
                Vec::new()
            }
            PanelInput::Click(SUBMIT) => self.submit(),
            PanelInput::Click(WidgetId(id)) if id >= NET_BASE => self.click_network((id - NET_BASE) as usize),
            PanelInput::Char(_) | PanelInput::Paste(_) | PanelInput::Key(_) if self.entry.is_some() => {
                match self.field.apply(&i) {
                    FieldEvent::Submit => self.submit(),
                    FieldEvent::Cancel => {
                        self.close_entry();
                        Vec::new()
                    }
                    FieldEvent::Changed | FieldEvent::Ignored => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        self.entry.as_ref().map(|_| INPUT)
    }

    /// Đang gõ mật khẩu: rời chuột không đóng bảng.
    fn holds_open(&self) -> bool {
        self.entry.is_some()
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        if tag != TAG_UPDATE && tag != TAG_RADIO {
            return Vec::new();
        }
        match payload.downcast::<WifiUpdate>() {
            Ok(u) => self.apply(*u),
            Err(_) => Vec::new(),
        }
    }

    /// Đọc/đặt radio hỏng: không biết trạng thái → ẩn nút gạt.
    fn worker_failed(&mut self, tag: u32) -> Vec<Action> {
        if tag == TAG_RADIO {
            self.radio_readback(None);
        }
        Vec::new()
    }
}

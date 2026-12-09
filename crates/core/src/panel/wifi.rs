//! Bảng Wi-Fi: nút gạt radio, danh sách mạng (đang nối, đã lưu, rồi theo sóng). Bấm một mạng mở dải nút ngay dưới
//! nó (Kết nối / Ngắt kết nối / Quên / Mở Cài đặt theo trạng thái); mạng mới có khoá mở ô mật khẩu; đang kết nối thì
//! có [Huỷ]. Trạng thái và lỗi ngay trong bảng, hàng Settings.
//! Lượt nối có hạn 20 s (Ruling C3); lỗi đếm ngược 3 s rồi tự tắt, trả dải nút / ô mật khẩu (Ruling C1, `notice`).
//! Danh sách và kết quả nối đến từ lớp hệ thống (WLAN, chỉ khi bảng mở); model không biết gì về `windows`.

use std::any::Any;

use super::notice::{earliest, Deadline, Notice};
use super::text_field::{FieldEvent, FieldKind, TextField};
use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId, WifiAuth};
use crate::glyphs::{settings_svg, wifi_svg};

/// Nút gạt bật/tắt Wi-Fi trên Header.
pub const TOGGLE: WidgetId = WidgetId(1);
pub const SETTINGS: WidgetId = WidgetId(2);
/// Dải nút: "Ngắt kết nối" (mạng đang nối).
pub const DISCONNECT: WidgetId = WidgetId(3);
/// Ô mật khẩu, nút mắt hiện/ẩn, nút "Kết nối" của ô.
pub const INPUT: WidgetId = WidgetId(4);
pub const REVEAL: WidgetId = WidgetId(5);
pub const SUBMIT: WidgetId = WidgetId(6);
/// Dải nút: "Kết nối", "Quên", "Huỷ" (lượt đang nối), "Mở Cài đặt" (doanh nghiệp).
pub const CONNECT: WidgetId = WidgetId(7);
pub const FORGET: WidgetId = WidgetId(8);
pub const CANCEL: WidgetId = WidgetId(9);
pub const OPEN_SETTINGS: WidgetId = WidgetId(10);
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
/// `TAG_INTERNET`: `WifiUpdate::Internet` đọc ở luồng phụ (lúc mở, khi Windows báo mạng đổi, sau khi nối được).
pub const TAG_INTERNET: u32 = 0x0A04;
/// Hạn một lượt nối, tính từ lúc gửi lệnh nối (Ruling C3).
pub const CONNECT_TIMEOUT_MS: u64 = 20_000;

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
/// `WLAN_REASON_CODE_PRE_SECURITY_FAILURE` (0x38004) ..= `WLAN_REASON_CODE_SECURITY_TIMEOUT` (0x38007): MSM thất bại ở
/// pha bảo mật (trước / lúc bắt đầu / trong / hết giờ).
const MSM_SECURITY: std::ops::RangeInclusive<u32> = 0x38004..=0x38007;
/// Nhóm khoá / 4-way handshake (Ruling C5 — "chắc là khoá sai"): `KEY_SUCCESS_TIMEOUT` (0x48005, bắt tay không xong),
/// `KEY_FORMAT` (0x48012), `PSK_MISMATCH_SUSPECTED` (0x48014, Windows tự kết luận; nhật ký 11004 của Bill).
const KEY_FAILURES: [u32; 3] = [0x48005, 0x48012, 0x48014];

/// Mã lý do của thông báo nối xong: 0 = nối được; nhóm khoá = sai mật khẩu; còn lại = lỗi kèm mã.
pub fn classify_reason(code: u32) -> ConnectOutcome {
    match code {
        0 => ConnectOutcome::Connected,
        c if KEY_FAILURES.contains(&c) => ConnectOutcome::WrongPassword,
        c => ConnectOutcome::Failed(c),
    }
}

/// Mã thuộc pha xác thực (dải MSMSEC khi nối, hoặc MSM thất bại ở pha bảo mật).
pub fn auth_phase(code: u32) -> bool {
    MSMSEC_CONNECT.contains(&code) || MSM_SECURITY.contains(&code)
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
    /// Windows bắt đầu một lượt nối tới SSID này (`connection_start`).
    Started(Vec<u8>),
    /// Trạng thái giao diện Wi-Fi đọc lại sau một thông báo (lưới an toàn cho "Đang kết nối…").
    Link(LinkState),
    /// Một lần thử của lượt nối tới SSID này hỏng ở pha bảo mật (thông báo MSM / `connection_attempt_fail`), kèm mã
    /// lý do; Windows có thể còn thử tiếp (C4: ~18 s với khoá sai).
    AuthFailed(Vec<u8>, u32),
    /// Windows bắt đầu liên kết với SSID này (MSM `associating`): một lần thử mới của lượt đang chạy.
    Associating(Vec<u8>),
    /// Kết nối Wi-Fi có Internet không: `Some(true)` có, `Some(false)` đã nối mà không có (chỉ mạng cục bộ / bị chặn),
    /// `None` = chưa biết / không nối.
    Internet(Option<bool>),
}

/// Trạng thái giao diện Wi-Fi (`WlanQueryInterface(interface_state)`, cộng SSID khi đã nối).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkState {
    /// Đang dò / liên kết / xác thực / ngắt.
    Busy,
    /// Không nối, không đang nối.
    Idle,
    Connected(Vec<u8>),
}

/// Hết giờ lượt nối tới `target` (review M1): ngắt chỉ khi giao diện còn bận với nó — đang dò / liên kết / xác thực
/// (`Busy`; lúc này không đọc được SSID, coi là lượt đích; `Busy` cũng gồm đang ngắt / đọc lỗi, ngắt thêm vô hại),
/// hoặc đã nối đúng `target`. Rảnh, hoặc Windows đã bỏ lượt đích và nối lại mạng cũ: không ngắt.
pub fn timeout_disconnects(link: &LinkState, target: &[u8]) -> bool {
    match link {
        LinkState::Busy => true,
        LinkState::Connected(s) => s == target,
        LinkState::Idle => false,
    }
}

/// `WLAN_REASON_CODE_NETWORK_NOT_AVAILABLE` (0x2800B): Windows kết thúc lượt nối tay bằng profile sai mật khẩu bằng mã
/// này (sau ~18 s thử khoá), không phải mã MSMSEC — thấy trong nhật ký WLAN-AutoConfig (sự kiện 8002) của Bill.
pub const REASON_NETWORK_NOT_AVAILABLE: u32 = 0x2800B;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Radio {
    /// Chưa đọc xong / không đọc được: hiện danh sách, không nút gạt.
    Unknown,
    /// Không có bộ Wi-Fi.
    Missing,
    Off,
    On,
}

/// Loại lượt nối: quyết định chữ báo lỗi và có mở lại ô mật khẩu không.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AttemptKind {
    /// Profile đã lưu.
    Saved,
    /// Mạng mở chưa lưu (profile mới, không khoá).
    NewOpen,
    /// Mạng có khoá chưa lưu (profile mới với mật khẩu vừa gõ).
    NewSecured,
}

/// Lượt nối bảng đang chờ.
#[derive(Clone, Debug)]
struct Attempt {
    ssid: Vec<u8>,
    kind: AttemptKind,
    /// Đã thấy `connection_start` cho SSID này sau khi bấm nối.
    started: bool,
    /// Ngay trước đó vừa huỷ một lượt tới cùng SSID: thất bại tới trước `started` có thể là "đã huỷ" của lượt cũ.
    after_cancel: bool,
    /// Đã thấy MSM `associating` của SSID này sau `started`. Lượt sau huỷ chỉ tính `AuthFailed` khi có cờ này (review
    /// M2): thông báo ngắt muộn của lượt vừa dừng có thể tới sau `connection_start` của lượt mới, nhưng luôn trước khi
    /// lượt mới tự liên kết.
    associating: bool,
    /// Đã thấy một lần thử hỏng ở pha xác thực (`AuthFailed`).
    auth_failed: bool,
    /// Hạn của lượt (Ruling C3), gắn mốc ở lần `arm` đầu sau khi gửi lệnh nối.
    timeout: Deadline,
}

/// Lỗi đang đếm ngược dưới một mạng (khoá = SSID); hết giờ (hoặc người dùng thao tác) thì dải nút hiện lại, mạng mới
/// có khoá thì ô mật khẩu mở lại (`reopen_entry`).
struct WifiError {
    notice: Notice<Vec<u8>>,
    reopen_entry: bool,
}

pub struct WifiModel {
    radio: Radio,
    networks: Vec<Network>,
    scanning: bool,
    /// Đã bật radio bằng nút gạt: quét khi Windows xác nhận đã bật.
    scan_on_radio: bool,
    /// Lượt nối đang chờ (bỏ qua mọi thao tác nối khác tới khi có kết quả hoặc Huỷ).
    connecting: Option<Attempt>,
    /// SSID vừa bị Huỷ (kết quả muộn của lượt đó có thể còn tới).
    cancelled: Option<Vec<u8>>,
    /// SSID có dải nút đang mở (một hàng một lúc).
    expanded: Option<Vec<u8>>,
    /// Mạng vừa bấm "Quên" lần một (nút đang hỏi lại).
    forget_asked: Option<Vec<u8>>,
    /// SSID có ô mật khẩu đang mở.
    entry: Option<Vec<u8>>,
    /// Lệnh phát ra trong lúc xử lý một cập nhật (trả về từ `posted`).
    out: Vec<Action>,
    field: TextField,
    reveal: bool,
    /// Lỗi hiện dưới mạng (đếm ngược); trong lúc đếm, dải nút / ô mật khẩu của mạng đó ẩn.
    error: Option<WifiError>,
    /// Mạng đang nối có Internet không (`WifiUpdate::Internet`).
    internet: Option<bool>,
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
            cancelled: None,
            expanded: None,
            forget_asked: None,
            entry: None,
            out: Vec::new(),
            field: TextField::new(FieldKind::WpaPassword),
            reveal: false,
            error: None,
            internet: None,
        }
    }

    /// Mạng đang hiện lỗi.
    fn error_on(&self, ssid: &[u8]) -> bool {
        self.error.as_ref().is_some_and(|e| e.notice.key() == ssid)
    }

    /// Hiện lỗi dưới mạng `ssid` (hàng của nó mở, ô mật khẩu đóng tới khi lỗi tắt).
    fn show_error(&mut self, ssid: Vec<u8>, text: &'static str, reopen_entry: bool) {
        if self.entry.is_some() {
            self.close_entry();
        }
        if self.find(&ssid).is_some() {
            self.expanded = Some(ssid.clone());
        }
        self.error = Some(WifiError { notice: Notice::new(ssid, text), reopen_entry });
    }

    /// Lỗi tắt (hết đếm, hoặc người dùng thao tác): dải nút của mạng hiện lại; mạng mới có khoá thì mở lại ô mật
    /// khẩu (rỗng) nếu mạng vẫn còn và không có lượt nối nào.
    fn end_error(&mut self) {
        let Some(e) = self.error.take() else { return };
        let ssid = e.notice.key().clone();
        if e.reopen_entry && self.connecting.is_none() && self.find(&ssid).is_some() {
            self.expanded = Some(ssid.clone());
            self.open_entry(ssid);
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
            // Lượt nối mạng mới đang chờ bị radio cắt ngang: xoá profile phiên vừa tạo (review I1), kẻo Windows tự
            // nối lại bằng khoá chưa kiểm chứng. Lệnh vào `out` (người gọi lấy ra).
            if let Some(a) = self.connecting.as_ref().filter(|a| a.kind != AttemptKind::Saved) {
                self.out.push(Action::WifiDropCreated { ssid: a.ssid.clone() });
            }
            self.clear_activity();
            self.networks.clear();
            self.scanning = false;
        }
    }

    pub fn set_networks(&mut self, v: Vec<Network>) {
        self.networks = v;
        // Mạng biến mất: bỏ ô nhập / dải nút / lỗi của nó (không còn hàng để bám).
        if self.entry.as_ref().is_some_and(|s| self.find(s).is_none()) {
            self.close_entry();
        }
        if self.expanded.as_ref().is_some_and(|s| self.find(s).is_none()) {
            self.expanded = None;
        }
        if self.error.as_ref().is_some_and(|e| self.find(e.notice.key()).is_none()) {
            self.error = None;
        }
    }

    pub fn set_scanning(&mut self, on: bool) {
        self.scanning = on;
    }

    /// Kết quả nối (`connection_complete`) của `ssid`. Nối được: luôn cập nhật dấu "Đã kết nối". Thất bại chỉ tính
    /// cho lượt bảng đang chờ: đúng SSID (hoặc SSID rỗng khi lượt đã bắt đầu), và không phải kết quả muộn của lượt
    /// vừa Huỷ (sau Huỷ, chỉ tính khi đã thấy lượt mới bắt đầu).
    pub fn connect_result(&mut self, ssid: &[u8], o: ConnectOutcome) {
        match o {
            ConnectOutcome::Connected => {
                if self.connecting.as_ref().is_some_and(|a| a.ssid == ssid) {
                    self.connecting = None;
                    if self.expanded.as_deref() == Some(ssid) {
                        self.expanded = None;
                    }
                }
                if self.error_on(ssid) {
                    self.error = None;
                }
                if self.entry.as_deref() == Some(ssid) {
                    self.close_entry();
                }
                // Mạng mới nối: Windows chưa biết có Internet không (vài giây) → "Đã kết nối" tới khi có tin.
                if !self.find(ssid).is_some_and(|n| n.connected) {
                    self.internet = None;
                }
                for n in &mut self.networks {
                    n.connected = n.ssid == ssid;
                }
            }
            ConnectOutcome::WrongPassword | ConnectOutcome::Failed(_) => {
                let Some(a) = self.connecting.as_ref() else { return };
                let ours = a.ssid == ssid || (ssid.is_empty() && a.started);
                if !ours || (a.after_cancel && !a.started) {
                    return;
                }
                self.fail(o);
            }
        }
    }

    /// Chữ lỗi của lượt `a` (Ruling C5): chỉ mạng mới có khoá mới có thể là "Sai mật khẩu" — khi lý do thuộc nhóm
    /// khoá hoặc lượt đã hỏng ở pha xác thực; mạng mới có khoá hỏng vì lý do khác / hết giờ: "kiểm tra mật khẩu".
    /// Mạng đã lưu (khoá từng dùng được) và mạng mở: "Không kết nối được".
    fn failure_text(a: &Attempt, o: ConnectOutcome) -> &'static str {
        match a.kind {
            AttemptKind::NewSecured if o == ConnectOutcome::WrongPassword || a.auth_failed => "Sai mật khẩu",
            AttemptKind::NewSecured => "Không kết nối được, kiểm tra mật khẩu",
            AttemptKind::Saved | AttemptKind::NewOpen => "Không kết nối được",
        }
    }

    /// Lượt nối đang chờ thất bại (Windows đã kết thúc nó): báo lỗi đếm ngược dưới mạng; hết đếm thì dải nút (Kết nối
    /// / Quên) hiện lại, mạng mới có khoá thì ô mật khẩu mở lại (profile vừa tạo đã bị lớp app xoá: mạng lại là
    /// "chưa lưu").
    fn fail(&mut self, o: ConnectOutcome) {
        let Some(a) = self.connecting.take() else { return };
        if a.kind != AttemptKind::Saved {
            // Profile phiên vừa tạo cho lượt này vô dụng (khoá sai / không nối được): lớp app xoá, theo SSID của lượt
            // (thông báo lỗi có thể không mang SSID).
            self.out.push(Action::WifiDropCreated { ssid: a.ssid.clone() });
        }
        let text = Self::failure_text(&a, o);
        self.show_error(a.ssid, text, a.kind == AttemptKind::NewSecured);
    }

    /// Bảng tự dừng lượt nối Windows còn đang thử (hết giờ, hoặc khoá sai chắc chắn): như Huỷ (ngắt + xoá profile
    /// vừa tạo: `WifiCancel`; kết quả muộn của lượt bị bỏ), rồi báo lỗi như `fail`.
    /// `timed_out`: hết giờ → `WifiTimedOut` (chỉ ngắt nếu giao diện còn bận với mạng đích, review M1); dừng vì khoá
    /// sai → `WifiCancel` (Windows chắc chắn đang thử mạng đích: ngắt luôn).
    fn stop(&mut self, o: ConnectOutcome, timed_out: bool) {
        let Some(a) = self.connecting.take() else { return };
        self.cancelled = Some(a.ssid.clone());
        let ssid = a.ssid.clone();
        self.out.push(if timed_out { Action::WifiTimedOut { ssid } } else { Action::WifiCancel { ssid } });
        let text = Self::failure_text(&a, o);
        self.show_error(a.ssid, text, a.kind == AttemptKind::NewSecured);
    }

    /// Một lần thử của lượt đang chờ hỏng ở pha xác thực (C4). Chỉ tính khi lượt đã bắt đầu và đúng SSID. Mạng mới có
    /// khoá mà lý do thuộc nhóm khoá: dừng ngay ("Sai mật khẩu") thay vì chờ Windows thử ~18 s. Mạng đã lưu: chỉ ghi
    /// nhận, chờ kết quả / hết giờ (khoá từng dùng được, không kết luận theo một lần thử). Lượt ngay sau Huỷ / dừng
    /// cùng SSID: chỉ tính sau MSM `associating` của chính nó (review M2).
    fn auth_failed(&mut self, ssid: &[u8], reason: u32) {
        if !auth_phase(reason) {
            return;
        }
        let Some(a) = self.connecting.as_mut() else { return };
        if !a.started || (a.after_cancel && !a.associating) || !(a.ssid == ssid || ssid.is_empty()) {
            return;
        }
        a.auth_failed = true;
        if a.kind == AttemptKind::NewSecured && classify_reason(reason) == ConnectOutcome::WrongPassword {
            self.stop(ConnectOutcome::WrongPassword, false);
        }
    }

    /// Windows liên kết với `ssid` (MSM `associating`): một lần thử của lượt đang chạy (chỉ sau `started`).
    fn associating(&mut self, ssid: &[u8]) {
        if let Some(a) = self.connecting.as_mut().filter(|a| a.started && a.ssid == ssid) {
            a.associating = true;
        }
    }

    /// Windows bắt đầu một lượt nối tới `ssid`.
    fn started(&mut self, ssid: &[u8]) {
        if let Some(a) = self.connecting.as_mut().filter(|a| a.ssid == ssid) {
            a.started = true;
        }
        if self.cancelled.as_deref() == Some(ssid) {
            self.cancelled = None;
        }
    }

    /// Lưới an toàn: giao diện đọc lại sau một thông báo WLAN. Chỉ khi lượt đã bắt đầu (trước đó, "rảnh" có thể là
    /// lúc Windows chưa nhận lệnh): không còn đang nối → thất bại; đã nối đúng mạng chờ → nối được.
    fn link(&mut self, l: LinkState) {
        let Some(a) = self.connecting.as_ref().filter(|a| a.started) else { return };
        match l {
            LinkState::Idle => self.fail(ConnectOutcome::Failed(0)),
            LinkState::Connected(s) if s == a.ssid => self.connect_result(&s, ConnectOutcome::Connected),
            LinkState::Connected(_) | LinkState::Busy => {}
        }
    }

    pub fn disconnected(&mut self) {
        self.internet = None;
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
        self.expanded = None;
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
        self.out.clear();
        self.set_radio(Some(on));
        if on {
            self.scan_on_radio = true;
            self.scanning = true;
        }
        let mut v = std::mem::take(&mut self.out);
        v.push(Action::WifiSetRadio(on));
        v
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
        let mut v = std::mem::take(&mut self.out);
        if on && (was == Radio::Off || pending) {
            self.scanning = true;
            v.push(Action::WifiScan);
        }
        v
    }

    /// Bấm hàng mạng: mở dải nút của nó (một hàng một lúc), bấm lại thì đóng. Không bao giờ nối ngay. Ô mật khẩu
    /// của hàng khác (hoặc của chính hàng khi đóng) cũng đóng.
    fn click_network(&mut self, i: usize) -> Vec<Action> {
        if !self.usable() {
            return Vec::new();
        }
        let Some(ssid) = self.networks.get(i).map(|n| n.ssid.clone()) else { return Vec::new() };
        if self.entry.is_some() {
            self.close_entry();
        }
        self.expanded = if self.expanded.as_ref() == Some(&ssid) { None } else { Some(ssid) };
        Vec::new()
    }

    /// Mạng có dải nút đang mở.
    fn expanded_net(&self) -> Option<&Network> {
        self.expanded.as_ref().and_then(|s| self.find(s))
    }

    fn begin(&mut self, ssid: Vec<u8>, kind: AttemptKind) {
        self.error = None;
        let after_cancel = self.cancelled.as_ref() == Some(&ssid);
        let timeout = Deadline::after(CONNECT_TIMEOUT_MS);
        self.connecting = Some(Attempt {
            ssid,
            kind,
            started: false,
            after_cancel,
            associating: false,
            auth_failed: false,
            timeout,
        });
    }

    /// "Kết nối" trong dải nút: đã lưu → nối bằng profile; mở → nối thẳng; có khoá chưa lưu → mở ô mật khẩu.
    fn connect_expanded(&mut self) -> Vec<Action> {
        if !self.usable() || self.connecting.is_some() {
            return Vec::new();
        }
        let Some(n) = self.expanded_net() else { return Vec::new() };
        if n.connected {
            return Vec::new();
        }
        let (ssid, auth, profile) = (n.ssid.clone(), n.auth, n.profile.clone());
        if let Some(profile) = profile {
            self.begin(ssid, AttemptKind::Saved);
            return vec![Action::WifiConnectSaved { profile }];
        }
        match auth {
            WifiAuth::Open => {
                self.begin(ssid.clone(), AttemptKind::NewOpen);
                vec![Action::WifiConnectNew { ssid, auth, password: None }]
            }
            WifiAuth::Wpa2Psk | WifiAuth::Wpa3Sae => {
                self.error = None;
                self.open_entry(ssid);
                Vec::new()
            }
            WifiAuth::Enterprise | WifiAuth::Other => Vec::new(),
        }
    }

    /// "Quên": lần một hỏi lại ("Quên?"), lần hai xoá profile (lớp app đọc lại danh sách). Lạc quan: mạng hiện như chưa
    /// lưu ngay.
    fn forget_expanded(&mut self, asked: Option<Vec<u8>>) -> Vec<Action> {
        if !self.usable() {
            return Vec::new();
        }
        let Some(ssid) = self.expanded.clone() else { return Vec::new() };
        if self.connecting.as_ref().is_some_and(|a| a.ssid == ssid) {
            return Vec::new();
        }
        let Some(n) = self.networks.iter_mut().find(|n| n.ssid == ssid && n.profile.is_some()) else { return Vec::new() };
        if asked.as_ref() != Some(&ssid) {
            self.forget_asked = Some(ssid);
            return Vec::new();
        }
        let Some(profile) = n.profile.take() else { return Vec::new() };
        n.connected = false;
        if self.error_on(&ssid) {
            self.error = None;
        }
        vec![Action::WifiForget { profile }]
    }

    /// "Huỷ" lượt nối đang chạy: về trạng thái thường (không báo lỗi); kết quả muộn của lượt này bị bỏ.
    fn cancel(&mut self) -> Vec<Action> {
        let Some(a) = self.connecting.take() else { return Vec::new() };
        self.cancelled = Some(a.ssid.clone());
        vec![Action::WifiCancel { ssid: a.ssid }]
    }

    fn open_settings_expanded(&self) -> Vec<Action> {
        match self.expanded_net() {
            Some(n) if n.profile.is_none() && matches!(n.auth, WifiAuth::Enterprise | WifiAuth::Other) => {
                vec![Action::OpenSettings(SETTINGS_URI)]
            }
            _ => Vec::new(),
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
        self.begin(ssid.clone(), AttemptKind::NewSecured);
        vec![Action::WifiConnectNew { ssid, auth, password: Some(password) }]
    }

    /// Dải nút của mạng `n` (không đang nối nó). Nút Kết nối khoá khi bảng đang nối mạng khác.
    fn strip_for(&self, n: &Network) -> Vec<Button> {
        let button = |id, label: &str, enabled| Button { id, label: label.to_owned(), enabled };
        let idle = self.connecting.is_none();
        let mut v = Vec::with_capacity(2);
        if n.connected {
            v.push(button(DISCONNECT, "Ngắt kết nối", true));
        } else if n.profile.is_some() || matches!(n.auth, WifiAuth::Open | WifiAuth::Wpa2Psk | WifiAuth::Wpa3Sae) {
            v.push(button(CONNECT, "Kết nối", idle));
        } else {
            v.push(button(OPEN_SETTINGS, "Mở Cài đặt", true));
        }
        if n.profile.is_some() {
            let asked = self.forget_asked.as_ref() == Some(&n.ssid);
            v.push(button(FORGET, if asked { "Quên?" } else { "Quên" }, true));
        }
        v
    }

    fn apply(&mut self, u: WifiUpdate) -> Vec<Action> {
        // Chỉ lệnh của cập nhật này (gọi thẳng `connect_result` ngoài `posted` không để lại lệnh cũ).
        self.out.clear();
        match u {
            WifiUpdate::Radio(on) => return self.radio_readback(on),
            WifiUpdate::Networks(v) => self.set_networks(v),
            WifiUpdate::Scanning(on) => self.set_scanning(on),
            WifiUpdate::Connect(ssid, o) => self.connect_result(&ssid, o),
            WifiUpdate::Disconnected => self.disconnected(),
            WifiUpdate::RequestFailed(_) => self.fail(ConnectOutcome::Failed(0)),
            WifiUpdate::Started(ssid) => self.started(&ssid),
            WifiUpdate::Link(l) => self.link(l),
            WifiUpdate::AuthFailed(ssid, reason) => self.auth_failed(&ssid, reason),
            WifiUpdate::Associating(ssid) => self.associating(&ssid),
            WifiUpdate::Internet(v) => self.internet = v,
        }
        std::mem::take(&mut self.out)
    }

    fn busy_rows(rows: &mut Vec<Row>) {
        rows.push(Row::Status { text: "Đang kết nối…".to_owned(), tone: Tone::Busy });
        rows.push(Row::Actions(vec![Button { id: CANCEL, label: "Huỷ".to_owned(), enabled: true }]));
    }

    fn network_rows(&self, rows: &mut Vec<Row>) {
        // Mạng đang nối không còn trong danh sách: vẫn báo bận, vẫn Huỷ được.
        if self.connecting.as_ref().is_some_and(|a| self.find(&a.ssid).is_none()) {
            Self::busy_rows(rows);
        }
        if self.networks.is_empty() {
            let (text, tone) =
                if self.scanning { ("Đang tìm mạng…", Tone::Busy) } else { ("Không thấy mạng nào", Tone::Normal) };
            rows.push(Row::Status { text: text.to_owned(), tone });
            return;
        }
        // Dưới mỗi mạng: ô mật khẩu (nếu mở), rồi "Đang kết nối…" + [Huỷ] khi đang nối nó; không thì lỗi đang đếm
        // (thay dải nút), hoặc dải nút (nếu hàng đang mở và không có ô mật khẩu — ô có nút "Kết nối" riêng).
        for (i, n) in self.networks.iter().enumerate() {
            let subtitle = if n.connected {
                Some(match self.internet {
                    Some(false) => "Đã kết nối · Không có Internet".to_owned(),
                    _ => "Đã kết nối".to_owned(),
                })
            } else if n.profile.is_none() && matches!(n.auth, WifiAuth::Enterprise | WifiAuth::Other) {
                Some("Kết nối trong Cài đặt".to_owned())
            } else {
                None
            };
            let expanded = self.expanded.as_ref() == Some(&n.ssid);
            let entry = self.entry.as_ref() == Some(&n.ssid);
            rows.push(Row::Item {
                id: net_id(i),
                icon: wifi_svg(signal_bars(n.signal), n.auth != WifiAuth::Open),
                title: n.name.clone(),
                subtitle,
                trailing: None,
                selected: expanded,
                enabled: true,
            });
            if entry {
                rows.push(Row::Input {
                    id: INPUT,
                    placeholder: "Mật khẩu".to_owned(),
                    display: self.field.display(self.reveal),
                    cursor: self.field.cursor(),
                    reveal: REVEAL,
                    submit: Button { id: SUBMIT, label: "Kết nối".to_owned(), enabled: self.field.is_valid() },
                });
            }
            if self.connecting.as_ref().is_some_and(|a| a.ssid == n.ssid) {
                Self::busy_rows(rows);
                continue;
            }
            if let Some(e) = self.error.as_ref().filter(|e| *e.notice.key() == n.ssid) {
                rows.push(Row::Status { text: e.notice.label(), tone: Tone::Error });
                continue;
            }
            if expanded && !entry {
                rows.push(Row::Actions(self.strip_for(n)));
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
        // Thao tác mới của người dùng tắt lỗi ngay (Ruling C1): dải nút / ô mật khẩu của mạng đó trở lại. Bấm chính
        // hàng đang lỗi chỉ tắt lỗi (không đóng hàng).
        if let Some(ssid) = self.error.as_ref().map(|e| e.notice.key().clone()) {
            self.end_error();
            let row = self.networks.iter().position(|n| n.ssid == ssid);
            if matches!(i, PanelInput::Click(id) if row.is_some_and(|r| id == net_id(r))) {
                return Vec::new();
            }
        }
        // Bấm hay gõ gì khác là thôi hỏi quên mạng.
        let asked = self.forget_asked.take();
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
            PanelInput::Click(CONNECT) => self.connect_expanded(),
            PanelInput::Click(FORGET) => self.forget_expanded(asked),
            PanelInput::Click(CANCEL) => self.cancel(),
            PanelInput::Click(OPEN_SETTINGS) => self.open_settings_expanded(),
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

    /// Đang gõ mật khẩu, hoặc đang chờ lượt nối mạng mới (review I1; tối đa `CONNECT_TIMEOUT_MS`): rời chuột không
    /// đóng bảng. Esc / bấm ra ngoài / bấm icon vẫn đóng (`on_close` huỷ lượt).
    fn holds_open(&self) -> bool {
        self.entry.is_some() || self.connecting.as_ref().is_some_and(|a| a.kind != AttemptKind::Saved)
    }

    /// Bảng đóng giữa lượt nối mạng mới: huỷ lượt (ngắt + xoá profile phiên vừa tạo), kẻo profile chưa kiểm chứng
    /// (có thể khoá sai) còn lại với `connectionMode=auto` (review I1). Lượt mạng đã lưu: để Windows nối tiếp.
    fn on_close(&mut self) -> Vec<Action> {
        match self.connecting.take() {
            Some(a) if a.kind != AttemptKind::Saved => vec![Action::WifiCancel { ssid: a.ssid }],
            other => {
                self.connecting = other;
                Vec::new()
            }
        }
    }

    /// Gắn mốc cho hạn lượt nối (lúc gửi lệnh nối) và đếm ngược lỗi.
    fn arm(&mut self, now: u64) {
        if let Some(a) = self.connecting.as_mut() {
            a.timeout.arm(now);
        }
        if let Some(e) = self.error.as_mut() {
            e.notice.arm(now);
        }
    }

    fn deadline(&self) -> Option<u64> {
        earliest(
            self.connecting.as_ref().and_then(|a| a.timeout.at()),
            self.error.as_ref().and_then(|e| e.notice.deadline()),
        )
    }

    /// Hết hạn lượt nối (Ruling C3): dừng như Huỷ và báo lỗi. Đếm ngược lỗi; hết đếm thì trả dải nút / ô mật khẩu.
    fn tick(&mut self, now: u64) -> Vec<Action> {
        self.out.clear();
        if self.error.as_mut().is_some_and(|e| !e.notice.tick(now)) {
            self.end_error();
        }
        if self.connecting.as_ref().is_some_and(|a| a.timeout.passed(now)) {
            crate::log::line("wifi_connect_timeout");
            self.stop(ConnectOutcome::Failed(0), true);
        }
        std::mem::take(&mut self.out)
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        if tag != TAG_UPDATE && tag != TAG_RADIO && tag != TAG_INTERNET {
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

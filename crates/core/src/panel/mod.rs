//! Bảng hệ thống (âm lượng, pin, mạng, Bluetooth) mở ra từ island: kiểu chung cho mọi bảng.
//! Model của bảng là logic thuần: dựng `Row` từ trạng thái hệ thống, đổi thao tác thành `Action`.

pub mod battery;
pub mod bluetooth;
pub mod customize;
pub mod layout;
pub mod notice;
pub mod text_field;
pub mod thumbs;
pub mod volume;
pub mod widgets;
pub mod wifi;

use std::any::Any;
use std::fmt;

use crate::appearance::Appearance;
use widgets::Row;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PanelKind {
    Volume,
    Battery,
    Network,
    Bluetooth,
    /// Bảng Tuỳ chỉnh nhanh (mở từ menu chuột phải).
    Customize,
    /// Dashboard nhiều trang (1b): rộng `geometry::DASHBOARD_WIDTH_DIP`, mở bằng bấm viên thuốc hoặc Alt+Space.
    Dashboard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WidgetId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKey {
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
    Enter,
    Escape,
}

/// Thao tác trên widget. `Slide` mang giá trị 0..=1.
#[derive(Clone, PartialEq)]
pub enum PanelInput {
    Click(WidgetId),
    Slide(WidgetId, f32),
    SlideEnd(WidgetId),
    /// Con lăn trên hàng thanh trượt (rãnh, núm hoặc icon bên trái): id thanh trượt và `delta` (120 mỗi nấc,
    /// dương = lăn lên). Ưu tiên hơn cuộn bảng.
    Wheel(WidgetId, i16),
    Char(char),
    Key(EditKey),
    Paste(String),
}

/// Ký tự gõ và chữ dán có thể là mật khẩu: không in ra.
impl fmt::Debug for PanelInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Click(id) => f.debug_tuple("Click").field(id).finish(),
            Self::Slide(id, v) => f.debug_tuple("Slide").field(id).field(v).finish(),
            Self::SlideEnd(id) => f.debug_tuple("SlideEnd").field(id).finish(),
            Self::Wheel(id, d) => f.debug_tuple("Wheel").field(id).field(d).finish(),
            Self::Char(_) => f.write_str("Char(<redacted>)"),
            Self::Key(k) => f.debug_tuple("Key").field(k).finish(),
            Self::Paste(_) => f.write_str("Paste(<redacted>)"),
        }
    }
}

/// Chế độ hiệu năng (overlay của gói nguồn Balanced, như thanh trượt pin của Windows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerMode {
    Saver,
    Balanced,
    Performance,
}

impl PowerMode {
    /// GUID overlay (`PowerSetActiveOverlayScheme`), chữ hoa.
    pub const fn guid(self) -> &'static str {
        match self {
            PowerMode::Saver => "961CC777-2547-4F9D-8174-7D86181B8A7A",
            PowerMode::Balanced => "00000000-0000-0000-0000-000000000000",
            PowerMode::Performance => "DED574B5-45A0-4F42-8737-46345C09C238",
        }
    }

    /// Chế độ của GUID overlay (không phân biệt hoa thường); GUID lạ → `None`.
    pub fn from_guid(s: &str) -> Option<PowerMode> {
        [PowerMode::Saver, PowerMode::Balanced, PowerMode::Performance]
            .into_iter()
            .find(|m| m.guid().eq_ignore_ascii_case(s.trim()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiAuth {
    Open,
    Wpa2Psk,
    Wpa3Sae,
    Enterprise,
    Other,
}

#[derive(Clone, PartialEq)]
pub enum Action {
    OpenSettings(&'static str),
    SetVolume(f32),
    SetMute(bool),
    SetDefaultOutput(String),
    SetPowerMode(PowerMode),
    WifiSetRadio(bool),
    WifiScan,
    WifiConnectSaved { profile: String },
    WifiConnectNew { ssid: Vec<u8>, auth: WifiAuth, password: Option<String> },
    WifiDisconnect,
    /// Quên mạng: xoá profile `profile` (đang nối thì Windows tự ngắt), rồi đọc lại danh sách.
    WifiForget { profile: String },
    /// Huỷ lượt nối đang chạy tới `ssid`: ngắt, và xoá profile nếu chính phiên vừa tạo cho mạng đó.
    WifiCancel { ssid: Vec<u8> },
    /// Lượt nối tới `ssid` hết giờ (Ruling C3): chỉ ngắt khi giao diện còn bận với mạng đó
    /// (`wifi::timeout_disconnects`), luôn xoá profile phiên vừa tạo cho nó.
    WifiTimedOut { ssid: Vec<u8> },
    /// Lượt nối mạng mới tới `ssid` thất bại (model đã nhận là của lượt đang chờ): xoá profile phiên vừa tạo cho nó.
    WifiDropCreated { ssid: Vec<u8> },
    BtSetRadio(bool),
    BtConnect(String),
    BtDisconnect(String),
    /// Quên (bỏ ghép đôi) thiết bị `id`; kết quả về `bluetooth::TAG_OP` như nối/ngắt.
    BtForget(String),
    /// Đọc lại danh sách đã ghép đôi (sau khi nối / ngắt / quên xong).
    BtRefreshPaired,
    /// Xem trước giao diện trên island (chưa lưu).
    PreviewAppearance(Appearance),
    /// Lưu giao diện vào `HKCU\Software\WindyPill` và áp cho island.
    SaveAppearance(Appearance),
    Close,
}

/// `Some("<redacted>")` thay cho mật khẩu thật.
fn redacted(secret: &Option<String>) -> Option<&'static str> {
    secret.as_ref().map(|_| "<redacted>")
}

/// Log ghi `{:?}` của `Action`: mật khẩu Wi-Fi không bao giờ được in ra.
impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OpenSettings(uri) => f.debug_tuple("OpenSettings").field(uri).finish(),
            Self::SetVolume(v) => f.debug_tuple("SetVolume").field(v).finish(),
            Self::SetMute(m) => f.debug_tuple("SetMute").field(m).finish(),
            Self::SetDefaultOutput(id) => f.debug_tuple("SetDefaultOutput").field(id).finish(),
            Self::SetPowerMode(m) => f.debug_tuple("SetPowerMode").field(m).finish(),
            Self::WifiSetRadio(on) => f.debug_tuple("WifiSetRadio").field(on).finish(),
            Self::WifiScan => f.write_str("WifiScan"),
            Self::WifiConnectSaved { profile } => f.debug_struct("WifiConnectSaved").field("profile", profile).finish(),
            Self::WifiConnectNew { ssid, auth, password } => f
                .debug_struct("WifiConnectNew")
                .field("ssid", ssid)
                .field("auth", auth)
                .field("password", &redacted(password))
                .finish(),
            Self::WifiDisconnect => f.write_str("WifiDisconnect"),
            Self::WifiForget { profile } => f.debug_struct("WifiForget").field("profile", profile).finish(),
            Self::WifiCancel { ssid } => f.debug_struct("WifiCancel").field("ssid", ssid).finish(),
            Self::WifiTimedOut { ssid } => f.debug_struct("WifiTimedOut").field("ssid", ssid).finish(),
            Self::WifiDropCreated { ssid } => f.debug_struct("WifiDropCreated").field("ssid", ssid).finish(),
            Self::BtSetRadio(on) => f.debug_tuple("BtSetRadio").field(on).finish(),
            Self::BtConnect(id) => f.debug_tuple("BtConnect").field(id).finish(),
            Self::BtDisconnect(id) => f.debug_tuple("BtDisconnect").field(id).finish(),
            Self::BtForget(id) => f.debug_tuple("BtForget").field(id).finish(),
            Self::BtRefreshPaired => f.write_str("BtRefreshPaired"),
            Self::PreviewAppearance(a) => f.debug_tuple("PreviewAppearance").field(a).finish(),
            Self::SaveAppearance(a) => f.debug_tuple("SaveAppearance").field(a).finish(),
            Self::Close => f.write_str("Close"),
        }
    }
}

/// Một bảng: dựng hàng từ trạng thái, nhận thao tác, trả lệnh cho lớp hệ thống.
pub trait PanelModel {
    fn kind(&self) -> PanelKind;
    fn rows(&self) -> Vec<Row>;
    fn input(&mut self, i: PanelInput) -> Vec<Action>;
    /// Ô nhập đang nhận phím (nếu có).
    fn focused_input(&self) -> Option<WidgetId>;
    /// Không đóng bảng khi chuột rời đi (đang nhập).
    fn holds_open(&self) -> bool;
    /// Gắn mốc `now` (mili giây, đồng hồ đơn điệu của app) cho các hạn vừa đặt (đếm ngược lỗi, timeout nối —
    /// `notice`). App gọi sau mỗi lần model đổi. Mặc định không có hạn.
    fn arm(&mut self, _now: u64) {}
    /// Hạn sớm nhất model cần `tick` (đã gắn mốc). `None` = không cần timer (lúc nghỉ: 0 timer, Ruling C0).
    fn deadline(&self) -> Option<u64> {
        None
    }
    /// Đã tới (hoặc qua) một hạn: đếm ngược / hết giờ; trả lệnh cho lớp hệ thống.
    fn tick(&mut self, _now: u64) -> Vec<Action> {
        Vec::new()
    }
    /// Bảng sắp đóng (mọi đường: bấm lại, đổi bảng, rời chuột, Esc, ẩn…): lệnh dọn dẹp cuối cùng
    /// (vd. Tuỳ chỉnh nhanh trả giao diện đã lưu khi chưa áp dụng). Mặc định không có.
    fn on_close(&mut self) -> Vec<Action> {
        Vec::new()
    }
    /// Kết quả việc nền hay callback hệ thống (đã chuyển về luồng island) gửi cho bảng đang mở, theo `tag`.
    /// Payload sai kiểu hay tag lạ: bỏ qua. Mặc định bỏ qua tất cả.
    fn posted(&mut self, _tag: u32, _payload: Box<dyn Any + Send>) -> Vec<Action> {
        Vec::new()
    }
    /// Việc nền `tag` panic hoặc không chạy được (thay cho kết quả). Mặc định bỏ qua.
    fn worker_failed(&mut self, _tag: u32) -> Vec<Action> {
        Vec::new()
    }
}

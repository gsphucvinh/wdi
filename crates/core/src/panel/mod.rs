//! Bảng hệ thống (âm lượng, pin, mạng, Bluetooth) mở ra từ island: kiểu chung cho mọi bảng.
//! Model của bảng là logic thuần: dựng `Row` từ trạng thái hệ thống, đổi thao tác thành `Action`.

pub mod back;
pub mod battery;
pub mod bluetooth;
pub mod brightness;
pub mod customize;
pub mod dashboard;
pub mod layout;
pub mod notice;
pub mod text_field;
pub mod thumbs;
pub mod volume;
pub mod widgets;
pub mod wifi;

use std::any::Any;
use std::fmt;

use crate::app_list::{AppEntry, SwitchCmd, Wid};
use crate::appearance::Appearance;
use crate::module::search::{FileHit, InstalledApp};
use crate::module::{Cmd, GroupCmd, ModuleId, ModuleLayout, TileCmd, ToolBoard};
use widgets::Row;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PanelKind {
    Volume,
    Battery,
    Network,
    Bluetooth,
    /// Độ sáng màn hình laptop (mở từ dashboard).
    Brightness,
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
    Up,
    Down,
    /// Đổi công cụ web (Google ↔ YouTube) của ô tìm dashboard.
    Tab,
    /// Ctrl+Enter: mở thư mục chứa file đang chọn.
    CtrlEnter,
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
    /// Bấm phải widget (ô điều khiển nhanh, icon app).
    Secondary(WidgetId),
    /// Lật trang dashboard theo `delta` (-1 trước, +1 sau; con lăn một nấc một trang, bấm chấm = chênh lệch).
    Page(i8),
    /// Chuột đứng yên 400 ms trên widget (app tự đặt timer) hoặc rời đi (`None`).
    Hover(Option<WidgetId>),
    /// Lệnh được chọn trong menu chuột phải của ô.
    TileMenuPick(TileCmd),
    /// Lệnh được chọn trong menu chuột phải của khối nhóm (hoặc "Nhóm mới" ở vùng trống).
    GroupMenuPick(GroupCmd),
    /// Kéo món `src` rồi thả vào `to` (trang Tiện ích).
    Drop { src: WidgetId, to: layout::DropSpot },
    /// Nhảy thẳng tới trang Tiện ích (Alt+Shift+Space, vuốt trên đồng hồ).
    ShowTools,
    /// Danh sách app đang mở đổi.
    Windows(Vec<AppEntry>),
    /// Danh sách app đã cài vừa đọc xong (luồng phụ).
    InstalledApps(Vec<InstalledApp>),
    /// Kết quả file của lượt tìm `seq` (`None` = Windows Search tắt hoặc lỗi).
    Files { seq: u32, result: Option<Vec<FileHit>> },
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
            Self::Secondary(id) => f.debug_tuple("Secondary").field(id).finish(),
            Self::Page(d) => f.debug_tuple("Page").field(d).finish(),
            Self::Hover(id) => f.debug_tuple("Hover").field(id).finish(),
            Self::TileMenuPick(c) => f.debug_tuple("TileMenuPick").field(c).finish(),
            Self::GroupMenuPick(c) => f.debug_tuple("GroupMenuPick").field(c).finish(),
            Self::Drop { src, to } => f.debug_struct("Drop").field("src", src).field("to", to).finish(),
            Self::ShowTools => f.write_str("ShowTools"),
            // Tiêu đề cửa sổ, tên app và đường dẫn file là riêng tư: chỉ in số lượng.
            Self::Windows(a) => f.debug_tuple("Windows").field(&a.len()).finish(),
            Self::InstalledApps(a) => f.debug_tuple("InstalledApps").field(&a.len()).finish(),
            Self::Files { seq, result } => {
                f.debug_struct("Files").field("seq", seq).field("hits", &result.as_ref().map(Vec::len)).finish()
            }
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
    /// Đặt độ sáng màn hình (phần trăm).
    SetBrightness(u8),
    /// Đặt thiết bị âm thanh `id` (loa ra hoặc micro) làm mặc định rồi đọc lại trạng thái cho dashboard.
    SwitchDevice(String),
    /// Mở công cụ chụp của Windows, island không lọt vào ảnh.
    Screenshot,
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
    /// Đọc danh sách app đã cài ở luồng phụ; kết quả về `dashboard::TAG_APPS` (hoặc `PanelInput::InstalledApps`).
    LoadApps,
    /// Hỏi chỉ mục Windows Search về `query` (app tự chờ 150 ms ngừng gõ); kết quả mang lại `seq`.
    SearchFiles { seq: u32, query: String },
    /// Mở app đã cài (`shell:AppsFolder\<launch>`).
    Launch(String),
    /// Mở file / thư mục; `reveal` = mở thư mục chứa và chọn file.
    OpenPath { path: String, reveal: bool },
    /// Mở URL bằng trình duyệt mặc định (hoặc `search-ms:` trong Explorer).
    OpenUrl(String),
    /// Chuyển sang một bảng hệ thống (bảng mở từ dashboard có hàng `← Dashboard`, xem `back::WithBack`).
    OpenPanel(PanelKind),
    /// Mở lại dashboard (từ hàng `← Dashboard`).
    OpenDashboard,
    /// Hiện menu chuột phải của ô; `groups`: tên các nhóm, `member`: nhóm đang chứa ô.
    TileMenu { module: ModuleId, groups: Vec<String>, member: Option<u8> },
    /// Menu chuột phải của folder (`Đổi tên` · `Giải tán nhóm`).
    GroupMenu,
    /// Menu chuột phải vùng trống của trang Tiện ích (`Nhóm mới`).
    BoardMenu,
    /// Lưu lưới Tiện ích (thứ tự, nhóm).
    SaveBoard(ToolBoard),
    /// Hiện menu chuột phải của app (`Mở cửa sổ mới` · `Đóng tất cả cửa sổ`).
    AppMenu { app_key: String },
    /// Lưu thứ tự và mức module (`HKCU\Software\WindyPill\Modules`).
    SaveModules(ModuleLayout),
    /// Chạy lệnh nhanh ở luồng phụ; kết quả về `dashboard::TAG_QUICK`.
    Quick(Cmd),
    /// Đưa cửa sổ lên trước / thu nhỏ.
    Switch(SwitchCmd),
    /// Hiện dải thumbnail cho các cửa sổ này (thứ tự = thứ tự thumbnail).
    ShowThumbs(Vec<Wid>),
    HideThumbs,
    /// Gửi `WM_CLOSE` tới cửa sổ.
    CloseWindow(Wid),
    /// Hiện menu nguồn (`Khoá` · `Ngủ` · `Đăng xuất` · `Khởi động lại` · `Tắt máy`).
    PowerMenu,
    /// Mở Start của Windows (gửi phím Win).
    OpenStart,
    /// Chuyển ngôn ngữ bàn phím (gửi Win+Space).
    SwitchLanguage,
    /// Đọc thông báo Windows (việc nền; kết quả `dashboard::TAG_NOTIFS`).
    LoadNotifications,
    /// Xoá một thông báo Windows theo id.
    DismissNotification(u32),
    /// Mở bảng Tuỳ chỉnh nhanh.
    OpenCustomize,
    /// Lưu bật/tắt footer (`HKCU\Software\WindyPill\Footer`).
    SaveFooter(bool),
    /// Lưu bảng đếm lượt mở app (văn bản `Usage::serialize`) vào `%LOCALAPPDATA%\WindyPill\usage.txt`.
    SaveUsage(String),
    /// Lệnh nhạc tới phiên SMTC hiện tại (việc nền).
    Media(crate::module::MediaCmd),
    /// Đặt hẹn giờ `n` phút (`None` = huỷ); lớp app giữ timer một lần.
    SetTimer(Option<u32>),
    /// Tắt (	rue) / bật (alse) tiếng micro mặc định.
    SetMic(bool),
    /// Bật/tắt giữ máy thức.
    SetAwake(bool),
    /// Đổi kiểu chữ của clipboard (Text Transform); app báo TAG_TEXT_EMPTY nếu clipboard không có chữ.
    TransformClipboard(crate::module::TextCase),
    /// Đọc lại phần trạng thái hệ thống ở luồng phụ (kết quả dashboard::TAG_FILL).
    ReadFill,
    /// Lưu tuỳ chọn hiện ngày và thứ tự trang (HKCU\Software\WindyPill).
    SavePrefs(dashboard::UiPrefs),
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
            Self::SetBrightness(p) => f.debug_tuple("SetBrightness").field(p).finish(),
            Self::SwitchDevice(id) => f.debug_tuple("SwitchDevice").field(id).finish(),
            Self::Screenshot => f.write_str("Screenshot"),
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
            Self::LoadApps => f.write_str("LoadApps"),
            // Chữ tìm, đường dẫn file và URL là riêng tư: không in ra.
            Self::SearchFiles { seq, .. } => {
                f.debug_struct("SearchFiles").field("seq", seq).field("query", &"<redacted>").finish()
            }
            Self::Launch(l) => f.debug_tuple("Launch").field(l).finish(),
            Self::OpenPath { reveal, .. } => {
                f.debug_struct("OpenPath").field("path", &"<redacted>").field("reveal", reveal).finish()
            }
            Self::OpenUrl(_) => f.write_str("OpenUrl(<redacted>)"),
            Self::OpenPanel(k) => f.debug_tuple("OpenPanel").field(k).finish(),
            Self::OpenDashboard => f.write_str("OpenDashboard"),
            Self::TileMenu { module, .. } => f.debug_struct("TileMenu").field("module", module).finish(),
            Self::GroupMenu => f.write_str("GroupMenu"),
            Self::BoardMenu => f.write_str("BoardMenu"),
            // Tên nhóm do người dùng gõ: chỉ in số món.
            Self::SaveBoard(b) => f.debug_tuple("SaveBoard").field(&b.items().len()).finish(),
            Self::AppMenu { app_key } => f.debug_struct("AppMenu").field("app_key", app_key).finish(),
            Self::SaveModules(l) => f.debug_tuple("SaveModules").field(l).finish(),
            Self::Quick(c) => f.debug_tuple("Quick").field(c).finish(),
            Self::Switch(c) => f.debug_tuple("Switch").field(c).finish(),
            Self::ShowThumbs(w) => f.debug_tuple("ShowThumbs").field(w).finish(),
            Self::HideThumbs => f.write_str("HideThumbs"),
            Self::CloseWindow(w) => f.debug_tuple("CloseWindow").field(w).finish(),
            Self::PowerMenu => f.write_str("PowerMenu"),
            Self::OpenStart => f.write_str("OpenStart"),
            Self::SwitchLanguage => f.write_str("SwitchLanguage"),
            Self::LoadNotifications => f.write_str("LoadNotifications"),
            Self::DismissNotification(id) => f.debug_tuple("DismissNotification").field(id).finish(),
            Self::OpenCustomize => f.write_str("OpenCustomize"),
            Self::SaveFooter(on) => f.debug_tuple("SaveFooter").field(on).finish(),
            Self::SaveUsage(_) => f.write_str("SaveUsage(<redacted>)"),
            Self::Media(c) => f.debug_tuple("Media").field(c).finish(),
            Self::SetTimer(n) => f.debug_tuple("SetTimer").field(n).finish(),
            Self::SetMic(m) => f.debug_tuple("SetMic").field(m).finish(),
            Self::SetAwake(a) => f.debug_tuple("SetAwake").field(a).finish(),
            Self::TransformClipboard(c) => f.debug_tuple("TransformClipboard").field(c).finish(),
            Self::ReadFill => f.write_str("ReadFill"),
            Self::SavePrefs(p) => f.debug_tuple("SavePrefs").field(p).finish(),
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
    /// Bảng nhiều trang: (trang hiện tại từ 0, tổng số trang) để render vẽ cột chấm và lật trang. Mặc định
    /// không phân trang. App đưa cho `Island::set_page` (gọi trước `set_panel_rows`).
    fn page_dots(&self) -> Option<(usize, usize)> {
        None
    }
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

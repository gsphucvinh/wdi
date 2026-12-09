//! Bảng hệ thống (âm lượng, pin, mạng, Bluetooth) mở ra từ island: kiểu chung cho mọi bảng.
//! Model của bảng là logic thuần: dựng `Row` từ trạng thái hệ thống, đổi thao tác thành `Action`.

pub mod ai;
pub mod back;
pub mod battery;
pub mod bluetooth;
pub mod bookmarks;
pub mod calendar;
pub mod cliphist;
pub mod downloads;
pub mod brightness;
pub mod colors;
pub mod customize;
pub mod dashboard;
pub mod layout;
pub mod mediadl;
pub mod notice;
pub mod shelf;
pub mod stopwatch;
pub mod recorder;
pub mod resize;
pub mod shutdown;
pub mod text_field;
pub mod timer;
pub mod tips;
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
    /// Bảng lịch sử màu của công cụ Lấy màu (mở từ dashboard).
    Colors,
    /// Lịch tháng (mở từ ô Đồng hồ).
    Calendar,
    /// File mới nhất trong thư mục Tải xuống (mở từ ô Tải xuống).
    Downloads,
    /// Web / thư mục / file hay mở (mở từ ô Dấu trang).
    Bookmarks,
    /// Bấm giờ (mở từ ô Bấm giờ).
    Stopwatch,
    /// Hẹn giờ đang chạy (mở từ số đếm ngược trên pill).
    Timer,
    /// Ghi âm (mở từ ô Ghi âm).
    Recorder,
    /// Đếm ngược tắt máy (mở từ số trên pill).
    Shutdown,
    /// Chỉnh ảnh / thu nhỏ hàng loạt (mở từ ô Chỉnh ảnh).
    Resize,
    /// Quay màn hình (mở từ ô Quay màn hình).
    ScreenRecorder,
    /// Lịch sử Win+V (chỉ chữ).
    ClipHistory,
    /// Kệ file: giữ tạm file để kéo sang app khác (mở từ ô Kệ file).
    Shelf,
    /// Tải video / âm thanh từ link bằng yt-dlp (mở từ ô Tải media hoặc chip trên pill).
    MediaDl,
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
    /// Nhảy thẳng tới trang AI (bấm chip cảnh báo trên pill).
    ShowAi,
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
            Self::ShowAi => f.write_str("ShowAi"),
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
    /// Mức / tắt tiếng của một app trên loa mặc định (`app` = đường dẫn exe chữ thường).
    SetAppVolume { app: String, level: f32 },
    SetAppMute { app: String, muted: bool },
    /// Đặt độ sáng màn hình (phần trăm).
    SetBrightness(u8),
    /// Đặt thiết bị âm thanh `id` (loa ra hoặc micro) làm mặc định rồi đọc lại trạng thái cho dashboard.
    SwitchDevice(String),
    /// Mở công cụ chụp của Windows, island không lọt vào ảnh.
    Screenshot,
    /// Đứng hình màn hình, khoanh vùng rồi đọc chữ vào clipboard.
    Ocr,
    /// Đứng hình màn hình, bấm một điểm để copy mã màu.
    PickColor,
    /// Đứng hình màn hình, đo kích thước bằng pixel và copy.
    Ruler,
    /// Copy một giá trị màu từ bảng lịch sử.
    CopyColor(String),
    /// Copy kết quả máy tính của ô tìm.
    CopyResult(String),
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
    /// Ghi lại file dấu trang.
    SaveBookmarks(String),
    /// Đọc chữ trong clipboard để thêm dấu trang (trả về bảng qua `bookmarks::TAG_CLIPBOARD`).
    BookmarkFromClipboard,
    /// Đọc số liệu AI ở luồng phụ (trả về dashboard qua `ai::TAG_AI`).
    LoadAi,
    /// Hiệu chỉnh hạn mức theo phần trăm thật (5 giờ, tuần), rồi trả số liệu mới qua `ai::TAG_AI`.
    CalibrateAi(Option<u32>, Option<u32>),
    /// Đọc cấu trúc context của dự án ở đường dẫn này (trả về dashboard qua `ai::TAG_CONTEXT`).
    LoadClaudeContext(String),
    /// Bắt đầu (`true`) / dừng ghi âm.
    Record(bool),
    /// Bắt đầu / dừng quay màn hình.
    RecordScreen(bool),
    /// Đưa lại một đoạn trong lịch sử vào clipboard (nội dung riêng tư: không log).
    CopyClip(String),
    /// Thu nhỏ các ảnh (kết quả về bảng qua `resize::TAG_DONE`).
    ResizeImages { files: Vec<String>, size: resize::Size },
    /// Mở cửa sổ chỉnh ảnh: file này, hoặc (`None`) ảnh đang copy.
    EditImage(Option<String>),
    /// Mở hộp chọn file ảnh.
    PickImages,
    /// Điều khiển bấm giờ (app giữ trạng thái, trả về qua `stopwatch::TAG_STATE`).
    Stopwatch(crate::stopwatch::StopwatchCmd),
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
    /// Cuộn danh sách của bảng đang mở bằng phím: 1 = xuống, -1 = lên (một nấc con lăn).
    ScrollPanel(i8),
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
    /// Hẹn tắt máy sau `n` phút; `None` = huỷ lịch.
    ScheduleShutdown(Option<u32>),
    /// Tắt (`true`) / bật (`false`) tiếng micro mặc định.
    SetMic(bool),
    /// Bật/tắt giữ máy thức.
    SetAwake(bool),
    /// Text Transform: app đọc chữ clipboard, đổi kiểu và mở cửa sổ soạn chữ (clipboard giữ nguyên).
    TransformClipboard(crate::module::TextCase),
    /// Đọc lại phần trạng thái hệ thống ở luồng phụ (kết quả dashboard::TAG_FILL).
    ReadFill,
    /// Lưu tuỳ chọn hiện ngày và thứ tự trang (HKCU\Software\WindyPill).
    SavePrefs(dashboard::UiPrefs),
    /// Bỏ một file khỏi Kệ file (app giữ danh sách thật).
    ShelfRemove(String),
    /// Xoá hết Kệ file.
    ShelfClear,
    /// Tải link bằng yt-dlp: `audio` = chỉ âm thanh.
    MediaDownload { url: String, audio: bool },
    /// Dừng lượt tải media đang chạy.
    MediaCancel,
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
            // Đường dẫn exe có tên người dùng: không in ra.
            Self::SetAppVolume { level, .. } => f.debug_struct("SetAppVolume").field("level", level).finish(),
            Self::SetAppMute { muted, .. } => f.debug_struct("SetAppMute").field("muted", muted).finish(),
            Self::SetBrightness(p) => f.debug_tuple("SetBrightness").field(p).finish(),
            Self::SwitchDevice(id) => f.debug_tuple("SwitchDevice").field(id).finish(),
            Self::Screenshot => f.write_str("Screenshot"),
            Self::Ocr => f.write_str("Ocr"),
            Self::PickColor => f.write_str("PickColor"),
            Self::Ruler => f.write_str("Ruler"),
            Self::CopyColor(v) => f.debug_tuple("CopyColor").field(v).finish(),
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
            Self::SaveBookmarks(_) => f.write_str("SaveBookmarks(<redacted>)"),
            Self::BookmarkFromClipboard => f.write_str("BookmarkFromClipboard"),
            Self::LoadAi => f.write_str("LoadAi"),
            Self::CalibrateAi(a, b) => f.debug_tuple("CalibrateAi").field(a).field(b).finish(),
            Self::LoadClaudeContext(_) => f.write_str("LoadClaudeContext(<redacted>)"),
            Self::Record(on) => f.debug_tuple("Record").field(on).finish(),
            Self::RecordScreen(on) => f.debug_tuple("RecordScreen").field(on).finish(),
            Self::CopyClip(_) => f.write_str("CopyClip(<redacted>)"),
            Self::ResizeImages { files, size } => {
                f.debug_struct("ResizeImages").field("files", &files.len()).field("size", size).finish()
            }
            Self::EditImage(_) => f.write_str("EditImage(<redacted>)"),
            Self::PickImages => f.write_str("PickImages"),
            Self::CopyResult(_) => f.write_str("CopyResult(<redacted>)"),
            Self::Stopwatch(c) => f.debug_tuple("Stopwatch").field(c).finish(),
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
            Self::ScrollPanel(d) => f.debug_tuple("ScrollPanel").field(d).finish(),
            Self::OpenCustomize => f.write_str("OpenCustomize"),
            Self::SaveFooter(on) => f.debug_tuple("SaveFooter").field(on).finish(),
            Self::SaveUsage(_) => f.write_str("SaveUsage(<redacted>)"),
            Self::Media(c) => f.debug_tuple("Media").field(c).finish(),
            Self::SetTimer(n) => f.debug_tuple("SetTimer").field(n).finish(),
            Self::ScheduleShutdown(n) => f.debug_tuple("ScheduleShutdown").field(n).finish(),
            Self::SetMic(m) => f.debug_tuple("SetMic").field(m).finish(),
            Self::SetAwake(a) => f.debug_tuple("SetAwake").field(a).finish(),
            Self::TransformClipboard(c) => f.debug_tuple("TransformClipboard").field(c).finish(),
            Self::ReadFill => f.write_str("ReadFill"),
            Self::SavePrefs(p) => f.debug_tuple("SavePrefs").field(p).finish(),
            // Đường dẫn file và link là riêng tư.
            Self::ShelfRemove(_) => f.write_str("ShelfRemove(<redacted>)"),
            Self::ShelfClear => f.write_str("ShelfClear"),
            Self::MediaDownload { audio, .. } => {
                f.debug_struct("MediaDownload").field("url", &"<redacted>").field("audio", audio).finish()
            }
            Self::MediaCancel => f.write_str("MediaCancel"),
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
    /// Chỗ đang xem, để quay lại đúng chỗ sau khi vào một bảng khác. Chỉ dashboard có.
    fn place(&self) -> Option<dashboard::Place> {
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
    /// Kéo widget `id` ra khỏi bảng thả vào app khác: các file mang theo (`None` = widget không kéo ra được).
    fn drag_paths(&self, _id: WidgetId) -> Option<Vec<String>> {
        None
    }
}

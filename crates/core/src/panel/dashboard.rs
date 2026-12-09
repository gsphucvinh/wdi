//! Dashboard nhiều trang (1b): trang 1 App (ô tìm + dải icon app, tìm kiếm đa năng), trang 2 Điều khiển nhanh
//! (lưới ô module), footer chỉ icon. Model thuần: dựng `Row`, đổi thao tác thành `Action`; việc hệ thống (chuyển
//! cửa sổ, thumbnail, đọc file, chạy lệnh) do lớp app làm theo `Action`.
//!
//! Màn hình: `Page` (trang `page()`), `Results` (đang tìm, thay dải icon), `MoreApps` (danh sách `⋯ +N`), `Tray`
//! (lưới icon khay của ⌃), `AddTiles` (ô `+`: ghim lại ô đã bỏ). Màn phụ có hàng `←` (`PAGE_BACK`).

use std::any::Any;

use super::bookmarks::{is_web, Bookmark};
use super::ai::{self, AiState};
use crate::ai::AiSnapshot;
use crate::claude_context::Context;
use super::layout::{app_capacity, DropSpot, PAGE_DOTS_DIP, PANEL_SIDE_PAD_DIP};
use super::notice::{earliest, Notice};
use super::text_field::{FieldEvent, FieldKind, TextField};
use super::widgets::{AppCell, BoardCell, Button, GroupCell, Row, Tile, Tone, BOARD_BG};
use super::{Action, EditKey, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::app_list::{AppEntry, SwitchCmd, Wid};
use crate::geometry::DASHBOARD_WIDTH_DIP;
use crate::usage::Usage;
use crate::glyphs::{back_svg, bell_svg, chevron_up_svg, gear_svg, lang_svg, next_svg, pause_svg, play_svg, power_svg, prev_svg, start_svg};
use crate::module::search::{
    build_results_with_usage, web_url, FileHit, FileState, Group, InstalledApp, SearchItem, Target, WebEngine,
};
use crate::module::{
    commands, fold, is_running, tile, title, ClipState, Cmd, CommandSpec, MediaCmd, TextCase, ModuleId, ModuleLayout, SnapshotFill, SysSnapshot,
    BoardDrop, BoardItem, BoardKey, GroupCmd, ToolBoard, ToolGroup, TileCmd, TileSpec, TimerInfo, Brightness, AUDIO_IN, AUDIO_OUT, BATTERY, BLUETOOTH, BRIGHTNESS, SCREENSHOT, OCR, PICKCOLOR, SHUTDOWN, shutdown_minutes, AWAKE, CLOCK, MEDIA, MIC, TEXTFX, TIMER, TIMER_DEFAULT_MIN, VOLUME, WIFI, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL,
};

/// `TAG_FILL`: `SnapshotFill` đọc ở luồng phụ khi dashboard mở.
pub const TAG_FILL: u32 = 0x0F01;
/// `TAG_QUICK`: `Result<(), String>` của lệnh nhanh (`Action::Quick`).
pub const TAG_QUICK: u32 = 0x0F02;
/// `TAG_APPS`: `Vec<InstalledApp>` (kết quả `Action::LoadApps`; cũng nhận qua `PanelInput::InstalledApps`).
pub const TAG_APPS: u32 = 0x0F03;
/// `TAG_FILES`: `(u32, Option<Vec<FileHit>>)` = (`seq`, kết quả) của `Action::SearchFiles` (cũng nhận qua
/// `PanelInput::Files`).
pub const TAG_FILES: u32 = 0x0F04;

/// `TAG_NOTIFS`: `Option<Vec<Notif>>` (kết quả `Action::LoadNotifications`; `None` = Windows không cho đọc).
pub const TAG_NOTIFS: u32 = 0x0F05;

/// Số trang: App, Điều khiển nhanh, Nhạc, Thông báo, AI.
pub const PAGES: i8 = 5;

/// Loại trang của dashboard. Thứ tự hiện do người dùng chọn (`DashboardModel::with_page_order`); App luôn đứng đầu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    Apps,
    Tiles,
    Music,
    Notifs,
    Ai,
}

impl PageKind {
    /// Thứ tự mặc định.
    pub const DEFAULT_ORDER: [PageKind; 5] = [PageKind::Apps, PageKind::Tiles, PageKind::Music, PageKind::Notifs, PageKind::Ai];

    pub fn title(self) -> &'static str {
        match self {
            PageKind::Apps => "App",
            PageKind::Tiles => "Tiện ích",
            PageKind::Music => "Nhạc",
            PageKind::Notifs => "Thông báo",
            PageKind::Ai => "AI",
        }
    }

    /// Khoá lưu (registry).
    pub fn key(self) -> &'static str {
        match self {
            PageKind::Apps => "apps",
            PageKind::Tiles => "tiles",
            PageKind::Music => "music",
            PageKind::Notifs => "notifs",
            PageKind::Ai => "ai",
        }
    }

    pub fn from_key(s: &str) -> Option<PageKind> {
        Self::DEFAULT_ORDER.into_iter().find(|k| k.key() == s.trim())
    }
}

/// Thứ tự trang hợp lệ: App đứng đầu, mỗi trang đúng một lần; trang thiếu thêm cuối theo thứ tự mặc định, trang
/// trùng / lạ bỏ.
pub fn normalize_page_order(order: &[PageKind]) -> Vec<PageKind> {
    let mut out = vec![PageKind::Apps];
    for k in order.iter().copied().chain(PageKind::DEFAULT_ORDER) {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// Tuỳ chọn giao diện lưu riêng (ngoài `Appearance`): hiện ngày cạnh giờ và thứ tự trang dashboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiPrefs {
    /// Đồng hồ hiện cả ngày (`T5 03/12 · 14:05`) thay vì chỉ giờ.
    pub clock_date: bool,
    /// Thứ tự trang (đã chuẩn hoá: App đứng đầu).
    pub page_order: Vec<PageKind>,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self { clock_date: false, page_order: PageKind::DEFAULT_ORDER.to_vec() }
    }
}

/// Chuỗi lưu `tiles,music,notifs` → thứ tự đầy đủ (kể cả khi chuỗi rỗng / hỏng).
pub fn parse_page_order(s: &str) -> Vec<PageKind> {
    let parsed: Vec<PageKind> = s.split(',').filter_map(PageKind::from_key).collect();
    normalize_page_order(&parsed)
}

/// Ngược lại của `parse_page_order` (không gồm App).
pub fn serialize_page_order(order: &[PageKind]) -> String {
    normalize_page_order(order).iter().skip(1).map(|k| k.key()).collect::<Vec<_>>().join(",")
}
/// Hàng thông báo thứ `i` (bấm → mở app của thông báo và xoá thông báo đó khỏi Windows).
pub const NOTIF_BASE: u32 = 0x7_0000;
/// Nút `Xoá` cuối hàng thông báo thứ `i` (chỉ xoá).
pub const NOTIF_DEL_BASE: u32 = 0x8_0000;
/// Nút `Xoá tất cả` của trang Thông báo.
pub const NOTIF_CLEAR: WidgetId = WidgetId(0x20);
/// Windows chặn đọc thông báo: mở đúng trang cho phép.
pub const NOTIF_SETTINGS: WidgetId = WidgetId(0x2F);
/// Nút Trước / Phát-Dừng / Sau của trang Nhạc.
pub const MUSIC_PREV: WidgetId = WidgetId(0x21);
pub const MUSIC_PLAY: WidgetId = WidgetId(0x22);
pub const MUSIC_NEXT: WidgetId = WidgetId(0x23);
/// Hàng tên bài của trang Nhạc (bấm: phát/dừng).
pub const MUSIC_TRACK: WidgetId = WidgetId(0x24);
/// Ba nút kiểu chữ của màn Text Transform.
pub const TF_UPPER: WidgetId = WidgetId(0x25);
pub const TF_LOWER: WidgetId = WidgetId(0x26);
pub const TF_TITLE: WidgetId = WidgetId(0x27);
pub const TF_SENTENCE: WidgetId = WidgetId(0x28);
/// Màn Hẹn tắt máy: bốn mốc có sẵn, ô gõ số phút, nút Đặt.
pub const SHUT_15: WidgetId = WidgetId(0x29);
pub const SHUT_30: WidgetId = WidgetId(0x2A);
pub const SHUT_60: WidgetId = WidgetId(0x2B);
pub const SHUT_120: WidgetId = WidgetId(0x2C);
pub const SHUT_SET: WidgetId = WidgetId(0x2D);
pub const SHUT_INPUT: WidgetId = WidgetId(0x2E);
/// `TAG_TIMER`: `Option<u32>` = số giây còn lại của hẹn giờ (`None` = không chạy), app gửi mỗi giây khi đang chạy.
pub const TAG_TIMER: u32 = 0x0F06;
/// Số thông báo hiện tối đa.
pub const NOTIF_MAX: usize = 30;

/// Một thông báo Windows (toast) đang nằm trong trung tâm thông báo.
fn notif_matches(n: &Notif, app_key: &str, name_folded: &str) -> bool {
    (!n.aumid.is_empty() && n.aumid.eq_ignore_ascii_case(app_key)) || (!name_folded.is_empty() && fold(&n.app) == name_folded)
}

/// Số thông báo chưa xoá của app: cùng AUMID với `app_key`, hoặc cùng tên hiển thị (app Win32 không có AUMID
/// trùng khoá).
pub fn badge_count(notifs: &[Notif], app_key: &str, app_name: &str) -> usize {
    let name = fold(app_name);
    notifs.iter().filter(|n| notif_matches(n, app_key, &name)).count()
}

/// Id mọi thông báo chưa xoá của app (cùng cách khớp như `badge_count`).
pub fn app_notif_ids(notifs: &[Notif], app_key: &str, app_name: &str) -> Vec<u32> {
    let name = fold(app_name);
    notifs.iter().filter(|n| notif_matches(n, app_key, &name)).map(|n| n.id).collect()
}

/// App đang mở có thông báo, thứ tự theo thông báo mới nhất (`notifs` mới nhất trước): (chỉ số trong `apps`, số).
pub fn badge_apps(notifs: &[Notif], apps: &[(String, String)]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize, usize)> = apps
        .iter()
        .enumerate()
        .filter_map(|(i, (key, name))| {
            let folded = fold(name);
            let first = notifs.iter().position(|n| notif_matches(n, key, &folded))?;
            let count = notifs.iter().filter(|n| notif_matches(n, key, &folded)).count();
            Some((first, i, count))
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, i, c)| (i, c)).collect()
}

/// Thứ tự cụm app trái của hàng 1 (chỉ số trong `apps`, là khoá app): app có huy hiệu đứng đầu theo thứ tự trên
/// viên thuốc idle (`badge_keys`), app còn lại giữ thứ tự cũ.
pub fn cluster_order(apps: &[String], badge_keys: &[String]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..apps.len()).collect();
    order.sort_by_key(|&i| badge_keys.iter().position(|k| *k == apps[i]).unwrap_or(badge_keys.len()));
    order
}

/// Đổi icon thứ i của cụm trên hàng 1 (xếp theo `shown`, khoá app) sang chỉ số của app đó trong `apps`. Widget khác giữ
/// nguyên; app không còn thì trỏ ra ngoài danh sách.
pub fn cluster_to_list(id: WidgetId, shown: &[String], apps: &[AppEntry]) -> WidgetId {
    let Some(i) = cluster_index(id) else { return id };
    let at = shown.get(i).and_then(|k| apps.iter().position(|a| a.app_key == *k));
    cluster_id(at.unwrap_or(apps.len()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notif {
    /// Id của Windows (`UserNotification::Id`), để xoá.
    pub id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
    /// AppUserModelId của app gửi thông báo (để mở app); rỗng nếu không biết.
    pub aumid: String,
    /// Giờ:phút (cục bộ) hoặc ngày/tháng nếu không phải hôm nay; đã định dạng sẵn.
    pub time: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum NotifState {
    /// Đang đọc, chưa có gì để hiện.
    Loading,
    Ready(Vec<Notif>),
    /// Windows không cho đọc (chưa cấp quyền hoặc lỗi).
    Unavailable,
}

pub const SEARCH: WidgetId = WidgetId(1);
/// Ô `⋯ +N` cuối dải app.
pub const MORE: WidgetId = WidgetId(2);
/// Ô `+` cuối lưới ô điều khiển nhanh.
pub const PLUS: WidgetId = WidgetId(3);
/// Hàng `←` của màn phụ (danh sách `⋯`, khay, ghim lại ô).
pub const PAGE_BACK: WidgetId = WidgetId(4);
pub const FOOT_SETTINGS: WidgetId = WidgetId(0x10);
pub const FOOT_TRAY: WidgetId = WidgetId(0x11);
pub const FOOT_POWER: WidgetId = WidgetId(0x12);
pub const FOOT_START: WidgetId = WidgetId(0x13);
pub const FOOT_LANG: WidgetId = WidgetId(0x14);

/// Dải id: ô app thứ `i` (theo thứ tự `AppEntry`; cũng là hàng của danh sách `⋯`).
pub const APP_BASE: u32 = 0x1_0000;
/// Ô điều khiển nhanh thứ `i` (theo thứ tự đang hiện).
pub const TILE_BASE: u32 = 0x2_0000;
/// Hàng kết quả tìm thứ `i` (theo thứ tự phẳng, kể cả hàng `Đang tìm…`).
pub const RESULT_BASE: u32 = 0x3_0000;
/// Hàng thứ `i` của danh sách ghim lại ô.
pub const ADD_BASE: u32 = 0x4_0000;
/// Thumbnail thứ `i` của dải thumbnail đang hiện (bấm → đưa cửa sổ lên).
pub const THUMB_BASE: u32 = 0x5_0000;
/// Nút `×` của thumbnail thứ `i` (bấm → đóng cửa sổ).
pub const THUMB_CLOSE_BASE: u32 = 0x6_0000;
/// Icon app thứ `i` của cụm trái hàng 1 trên pill (rê → dải thumbnail như ô app của dashboard; đi cùng thứ tự `AppEntry`).
pub const CLUSTER_BASE: u32 = 0x9_0000;
/// Hàng thiết bị thứ `i` của màn chọn thiết bị âm thanh.
pub const DEVICE_BASE: u32 = 0xA_0000;

/// Folder (nhóm) thứ `n`.
pub const GROUP_BASE: u32 = 0xB_0000;
/// Ô gõ tên nhóm.
pub const GROUP_NAME: WidgetId = WidgetId(0xC_0000);

pub fn group_id(n: usize) -> WidgetId {
    WidgetId(GROUP_BASE + n as u32)
}

pub fn device_row_id(i: usize) -> WidgetId {
    WidgetId(DEVICE_BASE + i as u32)
}
const RANGE: u32 = 0x1_0000;

pub fn app_id(i: usize) -> WidgetId {
    WidgetId(APP_BASE + i as u32)
}

pub fn tile_id(i: usize) -> WidgetId {
    WidgetId(TILE_BASE + i as u32)
}

pub fn result_id(i: usize) -> WidgetId {
    WidgetId(RESULT_BASE + i as u32)
}

pub fn add_id(i: usize) -> WidgetId {
    WidgetId(ADD_BASE + i as u32)
}

pub fn thumb_id(i: usize) -> WidgetId {
    WidgetId(THUMB_BASE + i as u32)
}

pub fn thumb_close_id(i: usize) -> WidgetId {
    WidgetId(THUMB_CLOSE_BASE + i as u32)
}

pub fn cluster_id(i: usize) -> WidgetId {
    WidgetId(CLUSTER_BASE + i as u32)
}

/// Chỉ số icon app của cụm trái pill nếu `id` là `cluster_id`.
pub fn cluster_index(id: WidgetId) -> Option<usize> {
    index_in(id, CLUSTER_BASE)
}

/// Chỉ số cửa sổ nếu `id` là thumbnail (`false`) hoặc nút `×` (`true`) của dải thumbnail.
pub fn thumb_index(id: WidgetId) -> Option<(usize, bool)> {
    index_in(id, THUMB_BASE).map(|i| (i, false)).or_else(|| index_in(id, THUMB_CLOSE_BASE).map(|i| (i, true)))
}

fn index_in(id: WidgetId, base: u32) -> Option<usize> {
    (id.0 >= base && id.0 - base < RANGE).then(|| (id.0 - base) as usize)
}

/// Khoá giữ chỗ của `Row::Result::icon`: không có bitmap, bộ vẽ dùng icon SVG mặc định theo loại (tệp, thư mục).
/// Khoá icon app là FNV-1a 64 bit nên không đụng các số nhỏ này.
pub const ICON_FILE: u64 = 1;
pub const ICON_FOLDER: u64 = 2;
/// Số lớn nhất của khoá giữ chỗ (khoá `<=` số này không nạp bitmap).
pub const ICON_PLACEHOLDER_MAX: u64 = 2;

/// Khoá icon (`AppCell::icon`, `Row::Result::icon`) của một app: FNV-1a 64 bit trên khoá app (`app_key`, hoặc
/// parsing name `shell:AppsFolder` cho app đã cài).
pub fn icon_key(key: &str) -> u64 {
    key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Bề rộng (DIP) lưới app: rộng dashboard trừ hai lề và cột chấm trang.
fn strip_width_dip() -> f32 {
    DASHBOARD_WIDTH_DIP - 2.0 * PANEL_SIDE_PAD_DIP - PAGE_DOTS_DIP
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Một trong hai trang (xem `DashboardModel::page`).
    Page,
    Results,
    MoreApps,
    Tray,
    AddTiles,
    /// Text Transform: ba nút kiểu chữ.
    TextFx,
    /// Chọn thiết bị âm thanh mặc định: `true` = micro (Audio in), `false` = loa (Audio out).
    Devices(bool),
    /// Bên trong nhóm tiện ích thứ `n`.
    Group(u8),
    /// Gõ tên nhóm thứ `n`.
    GroupName(u8),
    /// Chọn thời gian hẹn tắt máy.
    Shutdown,
    /// Context nạp đầu phiên của một dự án (từ trang AI).
    AiContext,
    /// Gõ phần trăm thật để hiệu chỉnh hạn mức AI.
    AiCalibrate,
}

/// Chỗ đang xem trên dashboard: trang, và nhóm tiện ích nếu đang ở trong một nhóm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub page: PageKind,
    pub group: Option<u8>,
}

impl Place {
    /// Lệnh đọc dữ liệu của trang này khi mở thẳng vào nó.
    pub fn load(self) -> Option<Action> {
        match self.page {
            PageKind::Notifs => Some(Action::LoadNotifications),
            PageKind::Ai => Some(Action::LoadAi),
            _ => None,
        }
    }
}

pub struct DashboardModel {
    snapshot: SysSnapshot,
    layout: ModuleLayout,
    apps: Vec<AppEntry>,
    footer: bool,
    screen: Screen,
    page: i8,
    focused: bool,
    field: TextField,
    installed: Vec<InstalledApp>,
    apps_requested: bool,
    files: FileState,
    /// Số lượt tìm file: mỗi lần chữ tìm đổi tăng một; kết quả mang `seq` khác bị bỏ.
    seq: u32,
    engine: WebEngine,
    /// Chỉ số (trong danh sách phẳng) của hàng đang chọn.
    selected: usize,
    /// Đã dùng ↑/↓ cho chữ tìm hiện tại: kết quả về muộn không lấy mất hàng đang chọn.
    moved: bool,
    /// App đang hiện dải thumbnail và các cửa sổ của nó (theo thứ tự thumbnail).
    thumbs: Option<(String, Vec<Wid>)>,
    /// Ô đang mở menu chuột phải.
    menu_target: Option<ModuleId>,
    /// Thứ tự ô lẻ và nhóm trên trang Tiện ích.
    board: ToolBoard,
    /// Khối nhóm đang mở menu chuột phải.
    menu_group: Option<usize>,
    name_field: TextField,
    quick_running: bool,
    quick_notice: Option<Notice<()>>,
    hotkey_notice: Option<Notice<()>>,
    notifs: NotifState,
    ai: AiState,
    /// Cột biểu đồ đang rê chuột ở trang AI.
    ai_hover: Option<WidgetId>,
    /// Dự án đang xem context: đường dẫn, và kết quả khi đã đọc xong.
    ai_context: Option<(String, Option<Context>)>,
    /// Thứ tự trang (phần tử 0 luôn là App).
    order: Vec<PageKind>,
    /// Lượt mở app qua ô tìm: cùng hạng khớp thì app hay mở xếp trước.
    usage: Usage,
    /// Dấu trang đã lưu lúc mở dashboard.
    bookmarks: Vec<Bookmark>,
    /// Đã bấm "Xoá tất cả" lần một: nút đang hỏi lại.
    clear_asked: bool,
}

impl DashboardModel {
    /// `focus_search`: mở bằng Alt+Space (ô tìm có focus); `hotkey_failed`: Alt+Space bị app khác giữ (hiện lỗi
    /// đếm ngược). Luôn mở ở trang 1.
    pub fn new(
        snapshot: SysSnapshot,
        layout: ModuleLayout,
        apps: Vec<AppEntry>,
        footer: bool,
        focus_search: bool,
        hotkey_failed: bool,
    ) -> Self {
        let mut board = ToolBoard::default();
        board.sync(&layout.pinned());
        Self {
            snapshot,
            board,
            layout,
            apps,
            footer,
            screen: Screen::Page,
            page: 0,
            focused: focus_search,
            field: TextField::new(FieldKind::Search),
            installed: Vec::new(),
            apps_requested: false,
            files: FileState::Pending,
            seq: 0,
            engine: WebEngine::Google,
            selected: 0,
            moved: false,
            thumbs: None,
            menu_target: None,
            menu_group: None,
            name_field: TextField::new(FieldKind::Search),
            quick_running: false,
            quick_notice: None,
            hotkey_notice: hotkey_failed.then(|| Notice::new((), "Alt+Space đang bị app khác dùng")),
            notifs: NotifState::Loading,
            ai: AiState::Loading,
            ai_hover: None,
            ai_context: None,
            order: PageKind::DEFAULT_ORDER.to_vec(),
            usage: Usage::new(),
            bookmarks: Vec::new(),
            clear_asked: false,
        }
    }

    /// Thứ tự trang người dùng chọn (đã lưu).
    pub fn with_page_order(mut self, order: &[PageKind]) -> Self {
        self.order = normalize_page_order(order);
        self
    }

    /// Loại của trang hiện tại.
    pub fn page_kind(&self) -> PageKind {
        self.order.get(usize::try_from(self.page).unwrap_or(0)).copied().unwrap_or(PageKind::Apps)
    }

    /// Chỉ số trang của `kind`.
    pub fn page_of(&self, kind: PageKind) -> i8 {
        self.order.iter().position(|k| *k == kind).map_or(0, |i| i as i8)
    }

    /// Lưới Tiện ích đã lưu (khớp lại với danh sách ô đang ghim).
    pub fn with_board(mut self, mut board: ToolBoard) -> Self {
        board.sync(&self.layout.pinned());
        self.board = board;
        self
    }

    /// Gắn dấu trang đã lưu để ô tìm thấy chúng.
    pub fn with_bookmarks(mut self, bookmarks: Vec<Bookmark>) -> Self {
        self.bookmarks = bookmarks;
        self
    }

    /// Dấu trang khớp chữ gõ (tên, hoặc đích khi gõ từ 3 ký tự), tối đa 3.
    fn bookmark_hits(&self) -> Vec<SearchItem> {
        let q = fold(&self.field.display(true));
        if q.is_empty() {
            return Vec::new();
        }
        let long = q.chars().count() >= 3;
        self.bookmarks
            .iter()
            .filter(|b| fold(&b.name).contains(&q) || (long && fold(&b.target).contains(&q)))
            .take(3)
            .map(|b| {
                let target = if is_web(&b.target) {
                    Target::Url(b.target.clone())
                } else {
                    // Chỉ để chọn icon: đoạn cuối không có dấu chấm coi là thư mục.
                    let is_dir = !b.target.rsplit('\\').next().unwrap_or_default().contains('.');
                    Target::File { path: b.target.clone(), is_dir }
                };
                SearchItem { target, title: b.name.clone(), secondary: b.target.clone() }
            })
            .collect()
    }

    /// Gắn bảng đếm lượt mở đã lưu (đọc ở lớp app).
    pub fn with_usage(mut self, usage: Usage) -> Self {
        self.usage = usage;
        self
    }

    /// Tính một lượt mở cho `key` rồi trả lệnh lưu.
    fn note_use(&mut self, key: &str) -> Option<Action> {
        if key.is_empty() {
            return None;
        }
        self.usage.bump(key);
        Some(Action::SaveUsage(self.usage.serialize()))
    }

    /// Mở thẳng màn App chạy nền (lưới icon khay): mục App chạy nền của menu chuột phải island khi footer tắt.
    /// Bấm ← hay Esc về trang 1.
    pub fn start_on_tray(mut self) -> Self {
        self.screen = Screen::Tray;
        self.focused = false;
        self
    }

    /// Mở ngay chỗ đã rời đi (gọi sau `with_page_order` và `with_board`). Nhóm không còn thì về trang của nó.
    pub fn start_at(mut self, at: Place) -> Self {
        self.page = self.page_of(at.page);
        if let Some(n) = at.group.filter(|n| self.board.group(usize::from(*n)).is_some()) {
            self.screen = Screen::Group(n);
        }
        self
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Trang hiện tại (0 = App, 1 = Điều khiển nhanh); app vẽ cột chấm và đổi `PanelInput::Page` theo chênh lệch.
    pub fn page(&self) -> i8 {
        self.page
    }

    /// Chữ trong ô tìm.
    pub fn query(&self) -> String {
        self.field.display(true)
    }

    pub fn engine(&self) -> WebEngine {
        self.engine
    }

    /// Danh sách app đang mở (theo thứ tự dải icon; id ô = `app_id(chỉ số)`).
    pub fn apps(&self) -> &[AppEntry] {
        &self.apps
    }

    // ---- hình dạng ----

    fn search_visible(&self) -> bool {
        match self.screen {
            Screen::Page => true,
            Screen::Results => true,
            _ => false,
        }
    }

    /// Số ô app hiện trong dải (ô cuối nhường cho `⋯ +N` khi tràn).
    fn shown_apps(&self) -> usize {
        let cap = app_capacity(strip_width_dip());
        if self.apps.len() <= cap {
            self.apps.len()
        } else {
            cap.saturating_sub(1)
        }
    }

    fn app_cell(&self, i: usize) -> AppCell {
        let a = &self.apps[i];
        AppCell {
            id: app_id(i),
            icon: icon_key(&a.app_key),
            name: a.app_name.clone(),
            count: a.windows.len(),
            active: a.active,
            flashing: a.flashing,
            badge: self.badge_for(&a.app_key, &a.app_name),
        }
    }

    /// Số thông báo chưa xoá của app (xem `badge_count`).
    fn badge_for(&self, app_key: &str, app_name: &str) -> usize {
        match &self.notifs {
            NotifState::Ready(list) => badge_count(list, app_key, app_name),
            _ => 0,
        }
    }

    /// Tiện ích bấm được trên màn hiện tại, theo thứ tự `tile_id`: ô lẻ trên lưới hoặc ô trong folder đang mở.
    fn shown_tools(&self) -> Vec<TileSpec> {
        let spec = |id: &ModuleId| tile(*id, &self.snapshot);
        match self.screen {
            Screen::Group(n) => {
                self.board.group(usize::from(n)).map(|g| g.tiles.iter().filter_map(spec).collect()).unwrap_or_default()
            }
            Screen::Page if self.page_kind() == PageKind::Tiles => self
                .board
                .items()
                .iter()
                .filter_map(|item| match item {
                    BoardItem::Tool(id) => spec(id),
                    BoardItem::Group(_) => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn widget_tile(&self, i: usize, t: TileSpec) -> Tile {
        let live = is_running(t.module, &self.snapshot);
        Tile { id: tile_id(i), icon: t.icon, title: t.title, subtitle: t.subtitle, live }
    }

    fn board_cells(&self) -> Vec<BoardCell> {
        let spec = |id: &ModuleId| tile(*id, &self.snapshot);
        let mut cells = Vec::new();
        let (mut next, mut n) = (0, 0);
        for item in self.board.items() {
            match item {
                BoardItem::Tool(id) => {
                    if let Some(t) = spec(id) {
                        cells.push(BoardCell::Tool(self.widget_tile(next, t)));
                        next += 1;
                    }
                }
                BoardItem::Group(g) => {
                    cells.push(BoardCell::Group(self.group_cell(g, n)));
                    n += 1;
                }
            }
        }
        cells
    }

    fn group_cell(&self, g: &ToolGroup, n: usize) -> GroupCell {
        let icons = g.tiles.iter().filter_map(|id| tile(*id, &self.snapshot)).take(4).map(|t| t.icon).collect();
        let live = g.tiles.iter().any(|id| is_running(*id, &self.snapshot));
        GroupCell { id: group_id(n), name: g.name.clone(), icons, live }
    }

    /// Làm `f` trên lưới; đổi được thì lưu.
    fn change_board(&mut self, f: impl FnOnce(&mut ToolBoard) -> bool) -> Vec<Action> {
        if !f(&mut self.board) {
            return Vec::new();
        }
        vec![Action::SaveBoard(self.board.clone())]
    }

    /// Nhóm mới chứa `tools`, mở ngay ô gõ tên (Esc giữ tên mặc định).
    fn create_group(&mut self, tools: &[ModuleId]) -> Vec<Action> {
        let n = self.board.new_group(tools);
        let mut out = vec![Action::SaveBoard(self.board.clone())];
        out.extend(self.name_group(n, ""));
        out
    }

    fn group_cmd(&mut self, cmd: GroupCmd) -> Vec<Action> {
        if cmd == GroupCmd::New {
            return self.create_group(&[]);
        }
        let Some(n) = self.menu_group.take() else { return Vec::new() };
        let Some(name) = self.board.group(n).map(|g| g.name.clone()) else { return Vec::new() };
        match cmd {
            GroupCmd::New => Vec::new(),
            GroupCmd::Delete => self.change_board(|b| b.dissolve(n)),
            GroupCmd::Rename => self.name_group(n, &name),
        }
    }

    /// Mở màn gõ tên nhóm `n` với chữ có sẵn.
    fn name_group(&mut self, n: usize, name: &str) -> Vec<Action> {
        self.name_field = TextField::new(FieldKind::Search);
        if !name.is_empty() {
            let _ = self.name_field.apply(&PanelInput::Paste(name.to_owned()));
        }
        let mut out = Vec::new();
        self.set_screen(Screen::GroupName(n as u8), &mut out);
        out
    }

    /// Enter ở màn gõ tên: đổi tên (rỗng thì giữ tên đang có) rồi về trang ô.
    fn commit_name(&mut self, n: u8) -> Vec<Action> {
        let name = self.name_field.display(true);
        let mut out = self.change_board(|b| b.rename(usize::from(n), &name));
        self.goto_page(&mut out);
        out
    }

    /// Thả sau khi kéo trên trang Tiện ích hoặc trong nhóm đang mở.
    fn drop_item(&mut self, src: WidgetId, to: DropSpot) -> Vec<Action> {
        let shown: Vec<ModuleId> = self.shown_tools().iter().map(|t| t.module).collect();
        let key = |id: WidgetId| match index_in(id, TILE_BASE) {
            Some(i) => shown.get(i).copied().map(BoardKey::Tool),
            None => index_in(id, GROUP_BASE).map(BoardKey::Group),
        };
        let Some(source) = key(src) else { return Vec::new() };
        let to = match to {
            DropSpot::Onto(id) => key(id).map(BoardDrop::Onto),
            DropSpot::Before(id) => key(id).map(BoardDrop::Before),
            DropSpot::After(id) => key(id).map(BoardDrop::After),
            DropSpot::End => Some(BoardDrop::End),
            DropSpot::Out => Some(BoardDrop::Out),
        };
        let Some(to) = to else { return Vec::new() };
        match self.board.drop_item(source, to) {
            None => Vec::new(),
            Some(created) => {
                let mut out = vec![Action::SaveBoard(self.board.clone())];
                if let Some(n) = created {
                    out.extend(self.name_group(n, ""));
                }
                out
            }
        }
    }

    fn show_tools(&mut self) -> Vec<Action> {
        let mut out = Vec::new();
        self.field.clear();
        self.set_screen(Screen::Page, &mut out);
        self.page = self.page_of(PageKind::Tiles);
        out
    }

    /// Module bị bỏ ghim mà máy có ô cho (ghim lại được).
    fn addable(&self) -> Vec<TileSpec> {
        self.layout.hidden().into_iter().filter_map(|id| tile(id, &self.snapshot)).collect()
    }

    fn search_row(&self) -> Row {
        Row::Search {
            id: SEARCH,
            placeholder: "Tìm app, file, web".to_owned(),
            display: self.field.display(true),
            cursor: self.field.cursor(),
            focused: self.focused,
        }
    }

    fn back_row() -> Row {
        Row::Link { id: PAGE_BACK, icon: back_svg(), title: "Quay lại".to_owned() }
    }

    fn footer_row(&self) -> Row {
        Row::Footer {
            left: vec![
                (FOOT_SETTINGS, gear_svg(), "Cài đặt"),
                (FOOT_TRAY, chevron_up_svg(), "App chạy nền"),
                (FOOT_POWER, power_svg(), "Nguồn"),
                (FOOT_LANG, lang_svg(), "Ngôn ngữ bàn phím"),
            ],
            right: vec![(FOOT_START, start_svg(), "Start")],
        }
    }

    fn status(&self) -> Option<Row> {
        let row = |text: String, tone| Some(Row::Status { text, tone });
        if self.quick_running {
            return row("Đang thực hiện…".to_owned(), Tone::Busy);
        }
        if let Some(n) = &self.quick_notice {
            return row(n.label(), Tone::Error);
        }
        self.hotkey_notice.as_ref().and_then(|n| row(n.label(), Tone::Error))
    }

    // ---- tìm kiếm ----

    fn query_trimmed(&self) -> String {
        self.field.display(true).trim().to_owned()
    }

    fn results(&self) -> Vec<(Group, Vec<SearchItem>)> {
        let windows: Vec<(isize, String, String)> = self
            .apps
            .iter()
            .flat_map(|a| a.windows.iter().map(move |w| (w.wid, w.title.clone(), a.app_name.clone())))
            .collect();
        let cmds: Vec<CommandSpec> = self
            .layout
            .pinned()
            .into_iter()
            .chain(self.layout.hidden())
            .flat_map(|id| commands(id, &self.snapshot))
            .collect();
        let mut out = build_results_with_usage(
            &self.field.display(true),
            &windows,
            &self.installed,
            &cmds,
            &self.files,
            self.engine,
            &self.usage,
        );
        let saved = self.bookmark_hits();
        if !saved.is_empty() {
            let at = out.iter().take_while(|(g, _)| matches!(g, Group::Calc | Group::Windows | Group::Apps)).count();
            out.insert(at, (Group::Bookmarks, saved));
        }
        out
    }

    fn flat(&self) -> Vec<SearchItem> {
        self.results().into_iter().flat_map(|(_, items)| items).collect()
    }

    fn first_selectable(items: &[SearchItem]) -> usize {
        items.iter().position(SearchItem::selectable).unwrap_or(0)
    }

    fn selected_target(&self) -> Option<Target> {
        self.flat().get(self.selected).filter(|i| i.selectable()).map(|i| i.target.clone())
    }

    /// Kết quả đổi mà chữ không đổi (file/app về, snapshot đổi, cửa sổ đổi): giữ hàng đang chọn nếu còn, không thì
    /// về hàng đầu.
    /// Người dùng chưa dùng ↑/↓ thì luôn là hàng đầu có kết quả (spec: "hàng đầu tiên có kết quả được chọn sẵn").
    fn keep_selection(&mut self, prev: Option<Target>) {
        let flat = self.flat();
        let kept = prev.filter(|_| self.moved).and_then(|t| flat.iter().position(|i| i.target == t));
        self.selected = kept.unwrap_or_else(|| Self::first_selectable(&flat));
    }

    fn step_selection(&mut self, down: bool) {
        let flat = self.flat();
        let ids: Vec<usize> = flat.iter().enumerate().filter(|(_, i)| i.selectable()).map(|(n, _)| n).collect();
        let next = match (ids.iter().position(|&n| n == self.selected), down) {
            (Some(p), true) => ids.get(p + 1).copied(),
            (Some(p), false) => p.checked_sub(1).map(|q| ids[q]),
            (None, _) => ids.first().copied(),
        };
        if let Some(n) = next {
            self.selected = n;
            self.moved = true;
        }
    }

    /// Icon (khoá) cho hàng kết quả: cửa sổ → icon app của nó; app đã cài → khoá theo parsing name.
    fn result_icon(&self, t: &Target) -> Option<u64> {
        match t {
            Target::Window(w) => self
                .apps
                .iter()
                .find(|a| a.windows.iter().any(|x| x.wid == *w))
                .map(|a| icon_key(&a.app_key)),
            Target::App(launch) => Some(icon_key(launch)),
            // Không có icon riêng của file/thư mục: icon SVG mặc định theo loại (khoá giữ chỗ, xem `ICON_FILE`).
            Target::File { is_dir: true, .. } => Some(ICON_FOLDER),
            Target::File { is_dir: false, .. } => Some(ICON_FILE),
            _ => None,
        }
    }

    /// Chữ tìm vừa đổi: sang `Results` (hoặc về trang khi hết chữ), chọn hàng đầu, hỏi file lượt mới.
    fn on_query_changed(&mut self) -> Vec<Action> {
        self.seq = self.seq.wrapping_add(1);
        let q = self.query_trimmed();
        let mut out = Vec::new();
        // Đổi màn (sang/ra khỏi Results): dải thumbnail không được trôi trên kết quả.
        self.hide_thumbs(&mut out);
        if fold(&q).is_empty() {
            self.screen = Screen::Page;
            self.files = FileState::Pending;
        } else {
            self.screen = Screen::Results;
            if !self.apps_requested {
                self.apps_requested = true;
                out.push(Action::LoadApps);
            }
            self.files = FileState::Pending;
            out.push(Action::SearchFiles { seq: self.seq, query: q });
        }
        self.moved = false;
        self.selected = Self::first_selectable(&self.flat());
        out
    }

    fn edit(&mut self, i: &PanelInput) -> Vec<Action> {
        if matches!(self.screen, Screen::GroupName(_) | Screen::Shutdown | Screen::AiCalibrate) {
            let _ = self.name_field.apply(i);
            return Vec::new();
        }
        if !self.search_visible() {
            return Vec::new();
        }
        let before = self.field.display(true);
        match self.field.apply(i) {
            FieldEvent::Changed if self.field.display(true) != before => self.on_query_changed(),
            _ => Vec::new(),
        }
    }

    fn activate(&mut self, target: Target, reveal: bool) -> Vec<Action> {
        match target {
            Target::Window(w) => {
                let name = self.apps.iter().find(|a| a.windows.iter().any(|x| x.wid == w)).map(|a| a.app_name.clone());
                let mut out = name.and_then(|n| self.note_use(&n)).into_iter().collect::<Vec<_>>();
                out.extend([Action::Switch(SwitchCmd::Activate(w)), Action::Close]);
                out
            }
            Target::App(launch) => {
                let mut out = self.note_use(&launch).into_iter().collect::<Vec<_>>();
                out.extend([Action::Launch(launch), Action::Close]);
                out
            }
            Target::Setting(uri) => vec![Action::OpenSettings(uri), Action::Close],
            Target::Command(cmd) => self.run_command(cmd),
            Target::File { path, .. } => vec![Action::OpenPath { path, reveal }, Action::Close],
            Target::FilesFallback => {
                let q = self.query_trimmed().replace('%', "%25").replace('&', "%26").replace('#', "%23");
                vec![Action::OpenUrl(format!("search-ms:query={q}")), Action::Close]
            }
            Target::Web(engine) => vec![Action::OpenUrl(web_url(engine, &self.query_trimmed())), Action::Close],
            Target::Calc(value) => vec![Action::CopyResult(value), Action::Close],
            Target::Url(url) => vec![Action::OpenUrl(url), Action::Close],
            Target::Pending => Vec::new(),
        }
    }

    fn run_command(&mut self, cmd: Cmd) -> Vec<Action> {
        match cmd {
            Cmd::Open(id) => self.open_module(id),
            Cmd::Media(c) => {
                let mut out = self.media_cmd(c);
                out.push(Action::Close);
                out
            }
            Cmd::MicMute(m) => {
                let mut out = self.mic_cmd(m);
                out.push(Action::Close);
                out
            }
            Cmd::Awake(a) => {
                let mut out = self.awake_cmd(a);
                out.push(Action::Close);
                out
            }
            // Lệnh tìm luôn tới app (không theo bản chụp lúc mở): app đọc clipboard và tự báo khi không có chữ.
            Cmd::Text(c) => vec![Action::TransformClipboard(c), Action::Close],
            Cmd::Output(i) => {
                let mut out = self.pick_device(false, usize::from(i));
                out.push(Action::Close);
                out
            }
            Cmd::Input(i) => {
                let mut out = self.pick_device(true, usize::from(i));
                out.push(Action::Close);
                out
            }
            Cmd::PickColor => vec![Action::PickColor, Action::Close],
            Cmd::Shutdown(n) => {
                let mut out = self.shutdown_cmd(n);
                out.push(Action::Close);
                out
            }
            Cmd::Timer(n) => {
                let mut out = self.timer_cmd(n);
                out.push(Action::Close);
                out
            }
            other => {
                if self.quick_running {
                    return Vec::new();
                }
                self.quick_running = true;
                self.quick_notice = None;
                vec![Action::Quick(other)]
            }
        }
    }

    /// Mở bảng hệ thống (hoặc trang Settings) của module.
    fn open_module(&mut self, id: ModuleId) -> Vec<Action> {
        match id {
            WIFI => vec![Action::OpenPanel(PanelKind::Network)],
            BLUETOOTH => vec![Action::OpenPanel(PanelKind::Bluetooth)],
            VOLUME => vec![Action::OpenPanel(PanelKind::Volume)],
            BATTERY => vec![Action::OpenPanel(PanelKind::Battery)],
            // Lịch tháng; trong đó có đường sang Settings ngày giờ.
            CLOCK => vec![Action::OpenPanel(PanelKind::Calendar)],
            // Chạm ô: phát/dừng nhạc; bật hẹn giờ mặc định hoặc huỷ nếu đang chạy. Dashboard giữ nguyên.
            MEDIA => self.media_cmd(MediaCmd::PlayPause),
            TIMER => {
                let next = if self.snapshot.timer.is_some() { None } else { Some(TIMER_DEFAULT_MIN) };
                self.timer_cmd(next)
            }
            MIC => match self.snapshot.mic_muted {
                Some(m) => self.mic_cmd(!m),
                None => Vec::new(),
            },
            AWAKE => self.awake_cmd(!self.snapshot.awake),
            // Thu dashboard trước rồi mới mở công cụ chụp.
            SCREENSHOT => vec![Action::Screenshot, Action::Close],
            OCR if self.snapshot.ocr_ready => vec![Action::Ocr, Action::Close],
            PICKCOLOR => vec![Action::OpenPanel(PanelKind::Colors)],
            RULER => vec![Action::Ruler, Action::Close],
            DOWNLOADS => vec![Action::OpenPanel(PanelKind::Downloads)],
            CLAUDE => self.show_ai(),
            BOOKMARKS => vec![Action::OpenPanel(PanelKind::Bookmarks)],
            STOPWATCH => vec![Action::OpenPanel(PanelKind::Stopwatch)],
            RECORDER => vec![Action::OpenPanel(PanelKind::Recorder)],
            RESIZE => vec![Action::OpenPanel(PanelKind::Resize)],
            SCREENREC => vec![Action::OpenPanel(PanelKind::ScreenRecorder)],
            CLIPHIST => vec![Action::OpenPanel(PanelKind::ClipHistory)],
            SHELF => vec![Action::OpenPanel(PanelKind::Shelf)],
            MEDIADL => vec![Action::OpenPanel(PanelKind::MediaDl)],
            // Đang hẹn: chạm là huỷ ngay. Chưa hẹn: mở màn chọn giờ.
            SHUTDOWN if self.snapshot.shutdown_at.is_some() => self.shutdown_cmd(None),
            SHUTDOWN => {
                self.name_field = TextField::new(FieldKind::Search);
                let mut out = Vec::new();
                self.set_screen(Screen::Shutdown, &mut out);
                out
            }
            BRIGHTNESS => match self.snapshot.brightness {
                Brightness::Level(_) => vec![Action::OpenPanel(PanelKind::Brightness)],
                Brightness::Pending | Brightness::Unsupported => Vec::new(),
            },
            // Chạm ô: mở danh sách thiết bị để chọn (chưa đọc xong thì chờ).
            AUDIO_OUT | AUDIO_IN => {
                let input = id == AUDIO_IN;
                let read = if input { self.snapshot.inputs.is_some() } else { self.snapshot.outputs.is_some() };
                let mut out = Vec::new();
                if read {
                    self.set_screen(Screen::Devices(input), &mut out);
                }
                out
            }
            // Mở màn ba nút kiểu chữ (clipboard trống thì nút mờ kèm dòng báo).
            TEXTFX => {
                let mut out = Vec::new();
                self.set_screen(Screen::TextFx, &mut out);
                out
            }
            _ => Vec::new(),
        }
    }

    /// Đặt thiết bị thứ `i` làm mặc định; ô đổi tên ngay (lạc quan), app đọc lại sau khi Windows nhận.
    /// Chọn lại cái đang dùng thì không làm gì.
    fn pick_device(&mut self, input: bool, i: usize) -> Vec<Action> {
        let list = if input { &mut self.snapshot.inputs } else { &mut self.snapshot.outputs };
        let Some(list) = list.as_mut().filter(|l| l.get(i).is_some_and(|d| !d.is_default)) else { return Vec::new() };
        for (j, d) in list.iter_mut().enumerate() {
            d.is_default = j == i;
        }
        vec![Action::SwitchDevice(list[i].id.clone())]
    }

    /// Đổi kiểu chữ của clipboard (app mở cửa sổ soạn chữ). Clipboard không có chữ thì không làm gì.
    fn transform_cmd(&mut self, c: TextCase) -> Vec<Action> {
        if self.snapshot.clip == ClipState::NoText {
            return Vec::new();
        }
        vec![Action::TransformClipboard(c)]
    }

    /// Đặt (`Some(phút)`) hoặc huỷ lịch tắt máy. Huỷ thì ô đổi ngay; giờ tắt do app báo sau khi Windows nhận lịch.
    fn shutdown_cmd(&mut self, minutes: Option<u32>) -> Vec<Action> {
        if minutes.is_none() {
            self.snapshot.shutdown_at = None;
        }
        vec![Action::ScheduleShutdown(minutes)]
    }

    /// Nút Đặt / Enter ở màn hẹn tắt máy: chữ không phải 1..=1440 thì không làm gì.
    fn commit_shutdown(&mut self) -> Vec<Action> {
        let Some(m) = shutdown_minutes(&self.name_field.display(true)) else { return Vec::new() };
        let mut out = self.shutdown_cmd(Some(m));
        out.push(Action::Close);
        out
    }

    /// Lưu phần trăm đã gõ rồi về trang AI; chưa gõ được số hợp lệ thì ở lại.
    fn commit_calibration(&mut self) -> Vec<Action> {
        let (five, week) = ai::parse_percents(&self.name_field.display(true));
        if five.is_none() && week.is_none() {
            return Vec::new();
        }
        let mut out = Vec::new();
        self.goto_page(&mut out);
        out.push(Action::CalibrateAi(five, week));
        out
    }

    /// Bật/tắt giữ máy thức; ô đổi ngay.
    fn awake_cmd(&mut self, on: bool) -> Vec<Action> {
        self.snapshot.awake = on;
        vec![Action::SetAwake(on)]
    }

    /// Tắt/bật micro; ô đổi ngay (lạc quan).
    fn mic_cmd(&mut self, muted: bool) -> Vec<Action> {
        self.snapshot.mic_muted = Some(muted);
        vec![Action::SetMic(muted)]
    }

    /// Lệnh nhạc; phát/dừng cập nhật ô ngay (lạc quan). Không có app nhạc thì không làm gì.
    fn media_cmd(&mut self, c: MediaCmd) -> Vec<Action> {
        let Some(m) = self.snapshot.media.as_mut() else { return Vec::new() };
        if c == MediaCmd::PlayPause {
            m.playing = !m.playing;
        }
        vec![Action::Media(c)]
    }

    /// Đặt (`Some(phút)`) hoặc huỷ hẹn giờ; ô đổi ngay, giờ xong thật do lớp app báo lại khi mở lần sau.
    fn timer_cmd(&mut self, minutes: Option<u32>) -> Vec<Action> {
        self.snapshot.timer = minutes.map(|m| TimerInfo { minutes: m, ends_at: None, remaining_secs: Some(m * 60) });
        vec![Action::SetTimer(minutes)]
    }

    fn quick_done(&mut self, ok: bool) -> Vec<Action> {
        if !self.quick_running {
            return Vec::new();
        }
        self.quick_running = false;
        if ok {
            vec![Action::Close]
        } else {
            self.quick_notice = Some(Notice::new((), "Không thực hiện được"));
            Vec::new()
        }
    }

    fn apps_loaded(&mut self, apps: Vec<InstalledApp>) -> Vec<Action> {
        let prev = self.selected_target();
        self.installed = apps;
        self.keep_selection(prev);
        Vec::new()
    }

    fn files_loaded(&mut self, seq: u32, result: Option<Vec<FileHit>>) -> Vec<Action> {
        // Kết quả của chữ cũ (đã gõ tiếp, đóng rồi mở lại): bỏ, không để danh sách nhảy dưới tay.
        if seq != self.seq || self.screen != Screen::Results {
            return Vec::new();
        }
        let prev = self.selected_target();
        self.files = match result {
            Some(hits) => FileState::Done(hits),
            None => FileState::Failed,
        };
        self.keep_selection(prev);
        Vec::new()
    }

    // ---- app, thumbnail ----

    fn hide_thumbs(&mut self, out: &mut Vec<Action>) {
        if self.thumbs.take().is_some() {
            out.push(Action::HideThumbs);
        }
    }

    /// Như `AppList::click`: một cửa sổ đang foreground → thu nhỏ; còn lại → đưa cửa sổ dùng gần nhất lên.
    fn app_click(&self, i: usize) -> Vec<Action> {
        let Some(app) = self.apps.get(i) else { return Vec::new() };
        let Some(first) = app.windows.first().map(|w| w.wid) else { return Vec::new() };
        let cmd = if app.windows.len() == 1 && app.active {
            SwitchCmd::Minimize(first)
        } else {
            SwitchCmd::Activate(first)
        };
        vec![Action::Switch(cmd), Action::Close]
    }

    fn hover(&mut self, id: Option<WidgetId>) -> Vec<Action> {
        let mut out = Vec::new();
        self.ai_hover = id;
        let Some(id) = id else {
            self.hide_thumbs(&mut out);
            return out;
        };
        // Rê từ icon xuống dải thumbnail (hoặc nút ×): giữ dải.
        if index_in(id, THUMB_BASE).is_some() || index_in(id, THUMB_CLOSE_BASE).is_some() {
            return out;
        }
        let shown = match index_in(id, APP_BASE) {
            Some(i) if self.screen == Screen::Page && self.page_kind() == PageKind::Apps && i < self.shown_apps() => self.apps.get(i),
            // Icon app ở cụm trái hàng 1 (có ở mọi trang / màn).
            _ => index_in(id, CLUSTER_BASE).and_then(|i| self.apps.get(i)),
        };
        match shown {
            Some(app) if !app.windows.is_empty() => {
                if self.thumbs.as_ref().is_some_and(|(k, _)| *k == app.app_key) {
                    return out;
                }
                let wids: Vec<Wid> = app.windows.iter().map(|w| w.wid).collect();
                self.thumbs = Some((app.app_key.clone(), wids.clone()));
                out.push(Action::ShowThumbs(wids));
            }
            _ => self.hide_thumbs(&mut out),
        }
        out
    }

    fn windows_changed(&mut self, apps: Vec<AppEntry>) -> Vec<Action> {
        let prev = self.selected_target();
        self.apps = apps;
        let mut out = Vec::new();
        if let Some((key, old)) = self.thumbs.clone() {
            match self.apps.iter().find(|a| a.app_key == key).filter(|a| !a.windows.is_empty()) {
                None => self.hide_thumbs(&mut out),
                Some(a) => {
                    let wids: Vec<Wid> = a.windows.iter().map(|w| w.wid).collect();
                    if wids != old {
                        self.thumbs = Some((key, wids.clone()));
                        out.push(Action::ShowThumbs(wids));
                    }
                }
            }
        }
        if self.screen == Screen::MoreApps && self.apps.len() <= self.shown_apps() {
            self.set_screen(Screen::Page, &mut out);
        }
        if self.screen == Screen::Results {
            self.keep_selection(prev);
        }
        out
    }

    // ---- ô ----

    fn tile_menu(&mut self, i: usize) -> Vec<Action> {
        let Some(module) = self.shown_tools().get(i).map(|t| t.module) else { return Vec::new() };
        self.menu_target = Some(module);
        vec![Action::TileMenu { module, groups: self.board.names(), member: self.board.group_of(module).map(|g| g as u8) }]
    }

    fn tile_cmd(&mut self, cmd: TileCmd) -> Vec<Action> {
        let Some(id) = self.menu_target.take() else { return Vec::new() };
        if !self.shown_tools().iter().any(|t| t.module == id) {
            return Vec::new();
        }
        match cmd {
            TileCmd::Group(g) => self.change_board(|b| b.move_into(id, usize::from(g))),
            TileCmd::Ungroup => self.change_board(|b| b.take_out(id)),
            TileCmd::NewGroup => self.create_group(&[id]),
            TileCmd::Unpin => {
                self.layout.unpin(id);
                self.board.sync(&self.layout.pinned());
                vec![Action::SaveModules(self.layout.clone()), Action::SaveBoard(self.board.clone())]
            }
        }
    }

    /// Nhảy tới trang AI và đọc lại số liệu.
    fn show_ai(&mut self) -> Vec<Action> {
        let mut out = Vec::new();
        self.set_screen(Screen::Page, &mut out);
        self.page = self.page_of(PageKind::Ai);
        out.push(Action::LoadAi);
        out
    }

    fn page_to(&mut self, delta: i8) -> Vec<Action> {
        if self.screen != Screen::Page {
            return Vec::new();
        }
        // Vòng tròn: lăn quá trang cuối về trang đầu và ngược lại.
        let next = (i16::from(self.page) + i16::from(delta)).rem_euclid(self.order.len() as i16) as i8;
        if next == self.page {
            return Vec::new();
        }
        let mut out = Vec::new();
        self.hide_thumbs(&mut out);
        self.clear_asked = false;
        self.page = next;
        match self.page_kind() {
            // Đọc lại mỗi lần vào trang (danh sách cũ vẫn hiện trong lúc chờ).
            PageKind::Notifs => out.push(Action::LoadNotifications),
            // Bài đang phát có thể đã đổi từ lúc mở dashboard.
            PageKind::Music => out.push(Action::ReadFill),
            PageKind::Ai => out.push(Action::LoadAi),
            _ => {}
        }
        out
    }

    /// Mọi đường đổi màn đi qua đây: huỷ dải thumbnail rồi đặt màn.
    fn set_screen(&mut self, screen: Screen, out: &mut Vec<Action>) {
        self.hide_thumbs(out);
        self.screen = screen;
    }

    /// Về trang từ màn phụ. Ô tìm còn chữ (vào khay từ kết quả) thì về lại kết quả, hỏi file lượt mới.
    fn goto_page(&mut self, out: &mut Vec<Action>) {
        self.set_screen(Screen::Page, out);
        if !fold(&self.query_trimmed()).is_empty() {
            out.extend(self.on_query_changed());
        }
    }

    fn click(&mut self, id: WidgetId) -> Vec<Action> {
        let mut out = Vec::new();
        // Bấm chỗ khác là thôi hỏi "Xoá tất cả".
        let asked = std::mem::take(&mut self.clear_asked);
        match id {
            SEARCH if self.search_visible() => self.focused = true,
            MORE if self.screen == Screen::Page && self.page_kind() == PageKind::Apps && self.apps.len() > self.shown_apps() => {
                self.set_screen(Screen::MoreApps, &mut out);
            }
            _ if index_in(id, GROUP_BASE).is_some() => {
                let n = index_in(id, GROUP_BASE).unwrap_or(0);
                if self.screen == Screen::Page && self.page_kind() == PageKind::Tiles && self.board.group(n).is_some() {
                    self.set_screen(Screen::Group(n as u8), &mut out);
                }
            }
            PLUS if self.screen == Screen::Page && self.page_kind() == PageKind::Tiles && !self.addable().is_empty() => {
                self.set_screen(Screen::AddTiles, &mut out);
            }
            PAGE_BACK if self.screen != Screen::Page => self.goto_page(&mut out),
            _ if self.screen == Screen::Page && self.page_kind() == PageKind::Ai && ai::clicked_project(&self.ai, id).is_some() => {
                if let Some(path) = ai::clicked_project(&self.ai, id) {
                    self.set_screen(Screen::AiContext, &mut out);
                    self.ai_context = Some((path.clone(), None));
                    out.push(Action::LoadClaudeContext(path));
                }
            }
            _ if self.screen == Screen::AiContext && ai::clicked_file(self.ai_context.as_ref().and_then(|c| c.1.as_ref()), id).is_some() => {
                out.extend(ai::clicked_file(self.ai_context.as_ref().and_then(|c| c.1.as_ref()), id).unwrap_or_default());
            }
            FOOT_SETTINGS if self.footer => out.push(Action::OpenCustomize),
            FOOT_TRAY if self.footer => {
                self.set_screen(Screen::Tray, &mut out);
            }
            FOOT_POWER if self.footer => out.push(Action::PowerMenu),
            FOOT_START if self.footer => out.push(Action::OpenStart),
            FOOT_LANG if self.footer => out.push(Action::SwitchLanguage),
            MUSIC_PREV | MUSIC_PLAY | MUSIC_NEXT | MUSIC_TRACK if self.screen == Screen::Page && self.page_kind() == PageKind::Music => {
                let cmd = match id {
                    MUSIC_PREV => MediaCmd::Prev,
                    MUSIC_NEXT => MediaCmd::Next,
                    _ => MediaCmd::PlayPause,
                };
                out.extend(self.media_cmd(cmd));
            }
            _ if index_in(id, DEVICE_BASE).is_some() => {
                let (Screen::Devices(input), Some(i)) = (self.screen, index_in(id, DEVICE_BASE)) else { return Vec::new() };
                // Chọn xong về trang ô: ô hiện tên mới.
                out = self.pick_device(input, i);
                out.extend(self.input(PanelInput::Click(PAGE_BACK)));
            }
            SHUT_15 | SHUT_30 | SHUT_60 | SHUT_120 if self.screen == Screen::Shutdown => {
                let m = match id {
                    SHUT_15 => 15,
                    SHUT_30 => 30,
                    SHUT_60 => 60,
                    _ => 120,
                };
                out = self.shutdown_cmd(Some(m));
                out.push(Action::Close);
            }
            SHUT_SET if self.screen == Screen::Shutdown => out = self.commit_shutdown(),
            ai::CALIBRATE if self.screen == Screen::Page && self.page_kind() == PageKind::Ai => {
                self.name_field = TextField::new(FieldKind::Search);
                self.set_screen(Screen::AiCalibrate, &mut out);
            }
            ai::CALIBRATE_SAVE if self.screen == Screen::AiCalibrate => out = self.commit_calibration(),
            TF_UPPER | TF_LOWER | TF_TITLE | TF_SENTENCE if self.screen == Screen::TextFx => {
                let case = match id {
                    TF_UPPER => TextCase::Upper,
                    TF_LOWER => TextCase::Lower,
                    TF_SENTENCE => TextCase::Sentence,
                    _ => TextCase::Title,
                };
                out.extend(self.transform_cmd(case));
                // Thu dashboard để thấy cửa sổ soạn chữ; clipboard trống thì ở lại với dòng báo.
                if !out.is_empty() {
                    out.push(Action::Close);
                }
            }
            NOTIF_SETTINGS if self.page_kind() == PageKind::Notifs && self.notifs == NotifState::Unavailable => {
                out = vec![Action::OpenSettings("ms-settings:privacy-notifications"), Action::Close];
            }
            NOTIF_CLEAR if self.screen == Screen::Page && self.page_kind() == PageKind::Notifs => {
                if !asked {
                    self.clear_asked = matches!(&self.notifs, NotifState::Ready(list) if !list.is_empty());
                } else if let NotifState::Ready(list) = &mut self.notifs {
                    out.extend(list.drain(..).map(|n| Action::DismissNotification(n.id)));
                }
            }
            _ => return self.click_indexed(id),
        }
        out
    }

    fn click_indexed(&mut self, id: WidgetId) -> Vec<Action> {
        if let Some(i) = index_in(id, APP_BASE) {
            return match self.screen {
                Screen::Page if self.page_kind() == PageKind::Apps && i < self.shown_apps() => self.app_click(i),
                Screen::MoreApps if i >= self.shown_apps() => self.app_click(i),
                _ => Vec::new(),
            };
        }
        if let Some(i) = index_in(id, TILE_BASE) {
            return match self.shown_tools().get(i) {
                Some(spec) => self.open_module(spec.module),
                None => Vec::new(),
            };
        }
        if let Some(i) = index_in(id, RESULT_BASE) {
            if self.screen != Screen::Results {
                return Vec::new();
            }
            let flat = self.flat();
            return match flat.get(i).filter(|it| it.selectable()) {
                Some(item) => {
                    self.selected = i;
                    self.moved = true;
                    self.activate(item.target.clone(), false)
                }
                None => Vec::new(),
            };
        }
        let notif_index = index_in(id, NOTIF_BASE).map(|i| (i, true)).or_else(|| index_in(id, NOTIF_DEL_BASE).map(|i| (i, false)));
        if let Some((i, open)) = notif_index {
            // Bấm hàng: mở app của thông báo (hoặc chuyển tới cửa sổ của nó) rồi xoá; không biết mở gì thì giữ nguyên.
            // Bấm nút `Xoá`: chỉ xoá (khỏi Windows và khỏi danh sách).
            if self.screen != Screen::Page || self.page_kind() != PageKind::Notifs {
                return Vec::new();
            }
            let NotifState::Ready(list) = &mut self.notifs else { return Vec::new() };
            let Some(n) = list.get(i) else { return Vec::new() };
            let goto = if !n.aumid.is_empty() {
                Some(Action::Launch(n.aumid.clone()))
            } else {
                let app = self.apps.iter().find(|a| notif_matches(n, &a.app_key, &fold(&a.app_name)));
                app.and_then(|a| a.windows.first()).map(|w| Action::Switch(SwitchCmd::Activate(w.wid)))
            };
            if open && goto.is_none() {
                return Vec::new();
            }
            let mut out = vec![Action::DismissNotification(list.remove(i).id)];
            if open {
                out.extend(goto);
                out.push(Action::Close);
            }
            return out;
        }
        if let Some(i) = index_in(id, ADD_BASE) {
            if self.screen != Screen::AddTiles {
                return Vec::new();
            }
            let Some(spec) = self.addable().get(i).cloned() else { return Vec::new() };
            self.layout.pin(spec.module);
            self.board.sync(&self.layout.pinned());
            let mut out = Vec::new();
            self.set_screen(Screen::Page, &mut out);
            out.push(Action::SaveModules(self.layout.clone()));
            out.push(Action::SaveBoard(self.board.clone()));
            return out;
        }
        let thumb = |base: u32| index_in(id, base).and_then(|i| self.thumbs.as_ref()?.1.get(i).copied());
        if let Some(wid) = thumb(THUMB_BASE) {
            return vec![Action::Switch(SwitchCmd::Activate(wid)), Action::Close];
        }
        if let Some(wid) = thumb(THUMB_CLOSE_BASE) {
            return vec![Action::CloseWindow(wid)];
        }
        Vec::new()
    }

    fn secondary(&mut self, id: WidgetId) -> Vec<Action> {
        // Chuột phải icon ngôn ngữ: mở Settings ngôn ngữ & vùng.
        if id == FOOT_LANG && self.footer {
            return vec![Action::OpenSettings("ms-settings:regionlanguage")];
        }
        let tools_page = self.screen == Screen::Page && self.page_kind() == PageKind::Tiles;
        if id == BOARD_BG {
            return if tools_page { vec![Action::BoardMenu] } else { Vec::new() };
        }
        if let Some(n) = index_in(id, GROUP_BASE) {
            if !tools_page || self.board.group(n).is_none() {
                return Vec::new();
            }
            self.menu_group = Some(n);
            return vec![Action::GroupMenu];
        }
        if let Some(i) = index_in(id, TILE_BASE) {
            return self.tile_menu(i);
        }
        if let Some(i) = index_in(id, APP_BASE) {
            let in_view = match self.screen {
                Screen::Page => self.page_kind() == PageKind::Apps && i < self.shown_apps(),
                Screen::MoreApps => i >= self.shown_apps(),
                _ => false,
            };
            if in_view {
                if let Some(a) = self.apps.get(i) {
                    return vec![Action::AppMenu { app_key: a.app_key.clone() }];
                }
            }
        }
        Vec::new()
    }

    fn escape(&mut self) -> Vec<Action> {
        if !self.field.display(true).is_empty() {
            self.field.clear();
            return self.on_query_changed();
        }
        if self.screen != Screen::Page {
            let mut out = Vec::new();
            self.goto_page(&mut out);
            return out;
        }
        vec![Action::Close]
    }

    fn key(&mut self, k: EditKey) -> Vec<Action> {
        match k {
            EditKey::Escape => self.escape(),
            EditKey::Enter | EditKey::CtrlEnter => {
                if let Screen::GroupName(n) = self.screen {
                    return self.commit_name(n);
                }
                if self.screen == Screen::Shutdown {
                    return self.commit_shutdown();
                }
                if self.screen == Screen::AiCalibrate {
                    return self.commit_calibration();
                }
                if self.screen != Screen::Results || self.quick_running {
                    return Vec::new();
                }
                match self.flat().get(self.selected).filter(|i| i.selectable()) {
                    Some(item) => self.activate(item.target.clone(), k == EditKey::CtrlEnter),
                    None => Vec::new(),
                }
            }
            EditKey::Up | EditKey::Down => match self.screen {
                Screen::Results => {
                    self.step_selection(k == EditKey::Down);
                    Vec::new()
                }
                // Trang không có hàng để chọn: lên = trang trước, xuống = trang sau.
                Screen::Page if !matches!(self.page_kind(), PageKind::Notifs | PageKind::Ai) => self.page_to(if k == EditKey::Down { 1 } else { -1 }),
                // Danh sách dài (thông báo, app thừa, ô ghim lại, thiết bị): cuộn, không lật trang.
                Screen::Page | Screen::MoreApps | Screen::AddTiles | Screen::Devices(_) | Screen::AiContext => {
                    vec![Action::ScrollPanel(if k == EditKey::Down { 1 } else { -1 })]
                }
                _ => Vec::new(),
            },
            EditKey::Tab => {
                if self.screen == Screen::Results {
                    self.engine = match self.engine {
                        WebEngine::Google => WebEngine::YouTube,
                        WebEngine::YouTube => WebEngine::Google,
                    };
                }
                Vec::new()
            }
            // Ô tìm đang có chữ: di con trỏ. Ô trống: ←/→ lật trang.
            EditKey::Left | EditKey::Right if self.screen == Screen::Page && self.field.display(true).is_empty() => {
                self.page_to(if k == EditKey::Right { 1 } else { -1 })
            }
            EditKey::Left | EditKey::Right | EditKey::Home | EditKey::End | EditKey::Backspace | EditKey::Delete => {
                self.edit(&PanelInput::Key(k))
            }
        }
    }

    // ---- hàng ----

    fn page_rows(&self) -> Vec<Row> {
        if self.page_kind() == PageKind::Apps {
            let shown = self.shown_apps();
            let more = (self.apps.len() > shown).then(|| (MORE, self.apps.len() - shown));
            vec![self.search_row(), Row::AppStrip { apps: (0..shown).map(|i| self.app_cell(i)).collect(), more }]
        } else if self.page_kind() == PageKind::Music {
            self.music_rows()
        } else if self.page_kind() == PageKind::Ai {
            let mut rows = vec![self.search_row()];
            rows.extend(ai::page_rows(&self.ai, self.ai_hover));
            rows
        } else if self.page_kind() == PageKind::Notifs {
            let mut rows = vec![self.search_row(), Row::Header { title: "Thông báo".to_owned(), toggle: None }];
            match &self.notifs {
                NotifState::Loading => rows.push(Row::Status { text: "Đang đọc thông báo…".to_owned(), tone: Tone::Busy }),
                NotifState::Unavailable => {
                    rows.push(Row::Status { text: "Windows đang chặn thông báo".to_owned(), tone: Tone::Normal });
                    rows.push(Row::Link { id: NOTIF_SETTINGS, icon: gear_svg(), title: "Bật trong Cài đặt".to_owned() });
                }
                NotifState::Ready(list) if list.is_empty() => {
                    rows.push(Row::Status { text: "Không có thông báo".to_owned(), tone: Tone::Normal })
                }
                NotifState::Ready(list) => {
                    // "Xoá tất cả" nhỏ, ở góc tiêu đề (xa hàng thông báo, tránh bấm nhầm).
                    rows[1] = Row::HeaderAction {
                        title: "Thông báo".to_owned(),
                        button: Button { id: NOTIF_CLEAR, label: if self.clear_asked { "Xoá?" } else { "Xoá tất cả" }.to_owned(), enabled: true },
                    };
                    for (i, n) in list.iter().enumerate() {
                        let text = match (n.title.is_empty(), n.body.is_empty()) {
                            (false, false) => format!("{}: {}", n.title, n.body),
                            (false, true) => n.title.clone(),
                            _ => n.body.clone(),
                        };
                        rows.push(Row::Item {
                            id: WidgetId(NOTIF_BASE + i as u32),
                            icon: bell_svg(),
                            title: text,
                            subtitle: Some(format!("{} · {}", n.app, n.time)),
                            trailing: Some(Button { id: WidgetId(NOTIF_DEL_BASE + i as u32), label: "Xoá".to_owned(), enabled: true }),
                            selected: false,
                            enabled: true,
                        });
                    }
                }
            }
            rows
        } else {
            // Thanh tìm có ở mọi trang (không lật theo trang).
            let plus = (!self.addable().is_empty()).then_some(PLUS);
            vec![self.search_row(), Row::Board { cells: self.board_cells(), plus }]
        }
    }

    /// Trang Nhạc: tên bài + nút Trước / Phát-Dừng / Sau (SMTC). Không có app nhạc: một dòng báo.
    fn music_rows(&self) -> Vec<Row> {
        let mut rows = vec![self.search_row(), Row::Header { title: "Nhạc".to_owned(), toggle: None }];
        match &self.snapshot.media {
            None => rows.push(Row::Status { text: "Không có nhạc đang phát".to_owned(), tone: Tone::Normal }),
            Some(m) => {
                let icon = tile(MEDIA, &self.snapshot).map(|t| t.icon).unwrap_or_default();
                rows.push(Row::Track {
                    id: MUSIC_TRACK,
                    icon,
                    art: m.art,
                    title: if m.title.is_empty() { "Không rõ tên bài".to_owned() } else { m.title.clone() },
                    subtitle: m.artist.clone(),
                });
                // Nút là icon (nhãn là chuỗi SVG, render nhận ra qua `<svg`): không chữ.
                rows.push(Row::Actions(vec![
                    Button { id: MUSIC_PREV, label: prev_svg(), enabled: true },
                    Button { id: MUSIC_PLAY, label: if m.playing { pause_svg() } else { play_svg() }, enabled: true },
                    Button { id: MUSIC_NEXT, label: next_svg(), enabled: true },
                ]));
            }
        }
        rows
    }

    fn result_rows(&self) -> Vec<Row> {
        let mut rows = vec![self.search_row()];
        let mut n = 0;
        for (group, items) in self.results() {
            rows.push(Row::Header { title: group_title(group).to_owned(), toggle: None });
            for item in items {
                rows.push(Row::Result {
                    id: result_id(n),
                    icon: self.result_icon(&item.target),
                    title: item.title,
                    secondary: item.secondary,
                    selected: n == self.selected && item.target != Target::Pending,
                });
                n += 1;
            }
        }
        rows
    }
}

fn group_title(g: Group) -> &'static str {
    match g {
        Group::Calc => "Máy tính",
        Group::Windows => "Cửa sổ đang mở",
        Group::Apps => "App",
        Group::Bookmarks => "Dấu trang",
        Group::Address => "Địa chỉ web",
        Group::Settings => "Cài đặt",
        Group::Commands => "Lệnh",
        Group::Files => "File",
        Group::Web => "Web",
    }
}

fn tick_notice(slot: &mut Option<Notice<()>>, now: u64) {
    if let Some(n) = slot {
        if !n.tick(now) {
            *slot = None;
        }
    }
}

impl PanelModel for DashboardModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Dashboard
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = match self.screen {
            Screen::Page => self.page_rows(),
            Screen::Results => self.result_rows(),
            Screen::MoreApps => {
                let mut rows = vec![Self::back_row()];
                for (i, a) in self.apps.iter().enumerate().skip(self.shown_apps()) {
                    rows.push(Row::Result {
                        id: app_id(i),
                        icon: Some(icon_key(&a.app_key)),
                        title: a.app_name.clone(),
                        secondary: a.windows.first().map(|w| w.title.clone()).unwrap_or_default(),
                        selected: false,
                    });
                }
                rows
            }
            Screen::Tray => vec![Self::back_row(), Row::TrayGrid],
            Screen::AiContext => {
                let mut rows = vec![Self::back_row()];
                if let Some((path, context)) = &self.ai_context {
                    rows.extend(ai::context_rows(path, context.as_ref()));
                }
                rows
            }
            Screen::Devices(input) => {
                let (list, name) =
                    if input { (&self.snapshot.inputs, "Audio in") } else { (&self.snapshot.outputs, "Audio out") };
                let list = list.as_deref().unwrap_or_default();
                let mut rows = vec![Self::back_row(), Row::Header { title: name.to_owned(), toggle: None }];
                if list.is_empty() {
                    rows.push(Row::Status { text: "Không có thiết bị".to_owned(), tone: Tone::Normal });
                }
                rows.extend(list.iter().enumerate().map(|(i, d)| Row::Item {
                    id: device_row_id(i),
                    // Không icon: renderer vẽ nút tròn chọn một.
                    icon: String::new(),
                    title: d.name.clone(),
                    subtitle: None,
                    trailing: None,
                    selected: d.is_default,
                    enabled: true,
                }));
                rows
            }
            Screen::Group(n) => {
                let name = self.board.group(usize::from(n)).map(|g| g.name.clone()).unwrap_or_default();
                let tiles: Vec<Tile> = self.shown_tools().into_iter().enumerate().map(|(i, t)| self.widget_tile(i, t)).collect();
                let mut rows = vec![Self::back_row(), Row::Header { title: name, toggle: None }];
                if tiles.is_empty() {
                    rows.push(Row::Status { text: "Nhóm trống".to_owned(), tone: Tone::Normal });
                } else {
                    rows.push(Row::TileGrid { tiles, plus: None });
                }
                rows
            }
            Screen::GroupName(n) => vec![
                Self::back_row(),
                Row::Header { title: "Tên nhóm".to_owned(), toggle: None },
                Row::Search {
                    id: GROUP_NAME,
                    placeholder: self.board.group(usize::from(n)).map(|g| g.name.clone()).unwrap_or_default(),
                    display: self.name_field.display(true),
                    cursor: self.name_field.cursor(),
                    focused: true,
                },
            ],
            Screen::AiCalibrate => {
                let mut rows = vec![Self::back_row()];
                rows.extend(ai::calibrate_rows(Row::Search {
                    id: ai::CALIBRATE_INPUT,
                    placeholder: "% 5 giờ và % tuần, ví dụ 16 54".to_owned(),
                    display: self.name_field.display(true),
                    cursor: self.name_field.cursor(),
                    focused: true,
                }));
                rows
            }
            Screen::Shutdown => {
                let button = |id, label: &str| Button { id, label: label.to_owned(), enabled: true };
                vec![
                    Self::back_row(),
                    Row::Header { title: "Hẹn tắt máy sau".to_owned(), toggle: None },
                    Row::Actions(vec![button(SHUT_15, "15 phút"), button(SHUT_30, "30 phút"), button(SHUT_60, "1 giờ"), button(SHUT_120, "2 giờ")]),
                    Row::Search {
                        id: SHUT_INPUT,
                        placeholder: "Số phút khác (1–1440)".to_owned(),
                        display: self.name_field.display(true),
                        cursor: self.name_field.cursor(),
                        focused: true,
                    },
                    Row::Actions(vec![button(SHUT_SET, "Đặt")]),
                ]
            }
            Screen::TextFx => {
                let empty = self.snapshot.clip == ClipState::NoText;
                let mut rows = vec![Self::back_row(), Row::Header { title: "Text Transform".to_owned(), toggle: None }];
                if empty {
                    rows.push(Row::Status { text: "Clipboard không có chữ".to_owned(), tone: Tone::Error });
                }
                rows.push(Row::Actions(vec![
                    Button { id: TF_UPPER, label: "ABC".to_owned(), enabled: !empty },
                    Button { id: TF_LOWER, label: "abc".to_owned(), enabled: !empty },
                    Button { id: TF_TITLE, label: "Abc Abc".to_owned(), enabled: !empty },
                    Button { id: TF_SENTENCE, label: "Abc.".to_owned(), enabled: !empty },
                ]));
                rows
            }
            Screen::AddTiles => {
                let mut rows = vec![Self::back_row()];
                for (i, t) in self.addable().into_iter().enumerate() {
                    rows.push(Row::Item {
                        id: add_id(i),
                        icon: t.icon,
                        title: title(t.module).to_owned(),
                        subtitle: None,
                        trailing: None,
                        selected: false,
                        enabled: true,
                    });
                }
                rows
            }
        };
        if let Some(status) = self.status() {
            rows.insert(usize::from(self.search_visible()), status);
        }
        if self.footer {
            rows.push(self.footer_row());
        }
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Click(id) => self.click(id),
            PanelInput::Secondary(id) => self.secondary(id),
            PanelInput::Page(d) => self.page_to(d),
            PanelInput::Hover(id) => self.hover(id),
            PanelInput::TileMenuPick(cmd) => self.tile_cmd(cmd),
            PanelInput::GroupMenuPick(cmd) => self.group_cmd(cmd),
            PanelInput::Drop { src, to } => self.drop_item(src, to),
            PanelInput::ShowTools => self.show_tools(),
            PanelInput::ShowAi => self.show_ai(),
            PanelInput::Windows(apps) => self.windows_changed(apps),
            PanelInput::InstalledApps(apps) => self.apps_loaded(apps),
            PanelInput::Files { seq, result } => self.files_loaded(seq, result),
            PanelInput::Key(k) => self.key(k),
            i @ (PanelInput::Char(_) | PanelInput::Paste(_)) => self.edit(&i),
            PanelInput::Slide(..) | PanelInput::SlideEnd(_) | PanelInput::Wheel(..) => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        if matches!(self.screen, Screen::GroupName(_)) {
            return Some(GROUP_NAME);
        }
        if self.screen == Screen::Shutdown {
            return Some(SHUT_INPUT);
        }
        if self.screen == Screen::AiCalibrate {
            return Some(ai::CALIBRATE_INPUT);
        }
        (self.focused && self.search_visible()).then_some(SEARCH)
    }

    fn place(&self) -> Option<Place> {
        let group = if let Screen::Group(n) = self.screen { Some(n) } else { None };
        Some(Place { page: self.page_kind(), group })
    }

    fn page_dots(&self) -> Option<(usize, usize)> {
        Some((usize::try_from(self.page).unwrap_or(0), self.order.len()))
    }

    fn holds_open(&self) -> bool {
        !self.field.display(true).is_empty()
            || self.quick_running
            || self.thumbs.is_some()
            || matches!(self.screen, Screen::GroupName(_) | Screen::Shutdown | Screen::AiCalibrate)
    }

    fn arm(&mut self, now: u64) {
        for n in [&mut self.quick_notice, &mut self.hotkey_notice].into_iter().flatten() {
            n.arm(now);
        }
    }

    fn deadline(&self) -> Option<u64> {
        earliest(
            self.quick_notice.as_ref().and_then(Notice::deadline),
            self.hotkey_notice.as_ref().and_then(Notice::deadline),
        )
    }

    fn tick(&mut self, now: u64) -> Vec<Action> {
        tick_notice(&mut self.quick_notice, now);
        tick_notice(&mut self.hotkey_notice, now);
        Vec::new()
    }

    /// Dashboard đóng: huỷ dải thumbnail (nếu app chưa tự huỷ).
    fn on_close(&mut self) -> Vec<Action> {
        let mut out = Vec::new();
        self.hide_thumbs(&mut out);
        out
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        match tag {
            TAG_FILL => match payload.downcast::<SnapshotFill>() {
                Ok(fill) => {
                    let prev = self.selected_target();
                    self.snapshot.apply(*fill);
                    if self.screen == Screen::Results {
                        self.keep_selection(prev);
                    }
                    Vec::new()
                }
                Err(_) => Vec::new(),
            },
            TAG_QUICK => match payload.downcast::<Result<(), String>>() {
                Ok(r) => self.quick_done(r.is_ok()),
                Err(_) => Vec::new(),
            },
            TAG_APPS => match payload.downcast::<Vec<InstalledApp>>() {
                Ok(apps) => self.apps_loaded(*apps),
                Err(_) => Vec::new(),
            },
            TAG_NOTIFS => match payload.downcast::<Option<Vec<Notif>>>() {
                Ok(r) => {
                    // Danh sách vừa đổi: hỏi lại từ đầu, không xoá thứ chưa thấy.
                    self.clear_asked = false;
                    self.notifs = match *r {
                        Some(mut list) => {
                            list.truncate(NOTIF_MAX);
                            NotifState::Ready(list)
                        }
                        None => NotifState::Unavailable,
                    };
                    Vec::new()
                }
                Err(_) => Vec::new(),
            },
            ai::TAG_AI => {
                if let Ok(r) = payload.downcast::<Option<AiSnapshot>>() {
                    self.ai = r.map_or(AiState::Missing, |s| AiState::Ready(Box::new(s)));
                }
                Vec::new()
            }
            ai::TAG_CONTEXT => {
                // Kết quả của dự án đã rời đi thì bỏ.
                if let (Ok(c), Some((path, slot))) = (payload.downcast::<Context>(), self.ai_context.as_mut()) {
                    if c.project == *path {
                        *slot = Some(*c);
                    }
                }
                Vec::new()
            }
            TAG_TIMER => match payload.downcast::<Option<u32>>() {
                Ok(r) => {
                    if let Some(t) = self.snapshot.timer.as_mut() {
                        t.remaining_secs = *r;
                    }
                    if r.is_none() {
                        self.snapshot.timer = None;
                    }
                    Vec::new()
                }
                Err(_) => Vec::new(),
            },
            TAG_FILES => match payload.downcast::<(u32, Option<Vec<FileHit>>)>() {
                Ok(p) => self.files_loaded(p.0, p.1),
                Err(_) => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Việc nền hỏng: lệnh nhanh → lỗi; file → hàng Explorer; còn lại bỏ qua (dòng phụ giữ `…`, không có app đã
    /// cài).
    fn worker_failed(&mut self, tag: u32) -> Vec<Action> {
        match tag {
            TAG_QUICK => self.quick_done(false),
            ai::TAG_AI => {
                self.ai = AiState::Missing;
                Vec::new()
            }
            TAG_NOTIFS => {
                self.notifs = NotifState::Unavailable;
                Vec::new()
            }
            TAG_FILES if self.screen == Screen::Results && matches!(self.files, FileState::Pending) => {
                let prev = self.selected_target();
                self.files = FileState::Failed;
                self.keep_selection(prev);
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}

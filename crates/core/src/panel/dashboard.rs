//! Dashboard nhiều trang (1b): trang 1 App (ô tìm + dải icon app, tìm kiếm đa năng), trang 2 Điều khiển nhanh
//! (lưới ô module), footer chỉ icon. Model thuần: dựng `Row`, đổi thao tác thành `Action`; việc hệ thống (chuyển
//! cửa sổ, thumbnail, đọc file, chạy lệnh) do lớp app làm theo `Action`.
//!
//! Màn hình: `Page` (trang `page()`), `Results` (đang tìm, thay dải icon), `MoreApps` (danh sách `⋯ +N`), `Tray`
//! (lưới icon khay của ⌃), `AddTiles` (ô `+`: ghim lại ô đã bỏ). Màn phụ có hàng `←` (`PAGE_BACK`).

use std::any::Any;

use super::layout::{app_capacity, PAGE_DOTS_DIP, PANEL_SIDE_PAD_DIP};
use super::notice::{earliest, Deadline, Notice};
use super::text_field::{FieldEvent, FieldKind, TextField};
use super::widgets::{AppCell, Button, Row, Tile, Tone};
use super::{Action, EditKey, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::app_list::{AppEntry, SwitchCmd, Wid};
use crate::geometry::DASHBOARD_WIDTH_DIP;
use crate::usage::Usage;
use crate::glyphs::{back_svg, bell_svg, chevron_up_svg, gear_svg, lang_svg, next_svg, pause_svg, play_svg, power_svg, prev_svg, start_svg};
use crate::module::search::{
    build_results_with_usage, web_url, FileHit, FileState, Group, InstalledApp, SearchItem, Target, WebEngine,
};
use crate::module::{
    commands, fold, tile, title, ClipState, Cmd, CommandSpec, MediaCmd, ModuleId, ModuleLayout, SnapshotFill, SysSnapshot,
    TileCmd, TileSpec, TimerInfo, BATTERY, BLUETOOTH, AWAKE, CLOCK, MEDIA, MIC, PIN, PLAIN, TIMER, TIMER_DEFAULT_MIN, VOLUME, WIFI,
};

/// `TAG_FILL`: `SnapshotFill` đọc ở luồng phụ khi dashboard mở.
pub const TAG_FILL: u32 = 0x0F01;
/// `TAG_QUICK`: `Result<(), String>` của lệnh nhanh (`Action::Quick`).
pub const TAG_QUICK: u32 = 0x0F02;
/// `TAG_PIN_FAIL`: Windows từ chối ghim cửa sổ (payload không dùng).
pub const TAG_PIN_FAIL: u32 = 0x0F03;
/// Thời gian ô hiện trạng thái tạm ("Đã xong", "Không ghim được").
const FLASH_MS: u64 = 1500;
/// `TAG_APPS`: `Vec<InstalledApp>` (kết quả `Action::LoadApps`; cũng nhận qua `PanelInput::InstalledApps`).
pub const TAG_APPS: u32 = 0x0F03;
/// `TAG_FILES`: `(u32, Option<Vec<FileHit>>)` = (`seq`, kết quả) của `Action::SearchFiles` (cũng nhận qua
/// `PanelInput::Files`).
pub const TAG_FILES: u32 = 0x0F04;

/// `TAG_NOTIFS`: `Option<Vec<Notif>>` (kết quả `Action::LoadNotifications`; `None` = Windows không cho đọc).
pub const TAG_NOTIFS: u32 = 0x0F05;

/// Số trang: App, Điều khiển nhanh, Nhạc, Thông báo.
pub const PAGES: i8 = 4;

/// Loại trang của dashboard. Thứ tự hiện do người dùng chọn (`DashboardModel::with_page_order`); App luôn đứng đầu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    Apps,
    Tiles,
    Music,
    Notifs,
}

impl PageKind {
    /// Thứ tự mặc định.
    pub const DEFAULT_ORDER: [PageKind; 4] = [PageKind::Apps, PageKind::Tiles, PageKind::Music, PageKind::Notifs];

    pub fn title(self) -> &'static str {
        match self {
            PageKind::Apps => "App",
            PageKind::Tiles => "Tiện ích",
            PageKind::Music => "Nhạc",
            PageKind::Notifs => "Thông báo",
        }
    }

    /// Khoá lưu (registry).
    pub fn key(self) -> &'static str {
        match self {
            PageKind::Apps => "apps",
            PageKind::Tiles => "tiles",
            PageKind::Music => "music",
            PageKind::Notifs => "notifs",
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
/// Nút Trước / Phát-Dừng / Sau của trang Nhạc.
pub const MUSIC_PREV: WidgetId = WidgetId(0x21);
pub const MUSIC_PLAY: WidgetId = WidgetId(0x22);
pub const MUSIC_NEXT: WidgetId = WidgetId(0x23);
/// Hàng tên bài của trang Nhạc (bấm: phát/dừng).
pub const MUSIC_TRACK: WidgetId = WidgetId(0x24);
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
}

const SETTINGS_CLOCK: &str = "ms-settings:dateandtime";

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
    quick_running: bool,
    quick_notice: Option<Notice<()>>,
    hotkey_notice: Option<Notice<()>>,
    /// Hạn 1,5 s: ô Chữ thuần "Đã xong" tự về sẵn sàng; ô Ghim bỏ báo "Không ghim được".
    plain_done: Option<Deadline>,
    pin_fail: Option<Deadline>,
    notifs: NotifState,
    /// Thứ tự trang (phần tử 0 luôn là App).
    order: Vec<PageKind>,
    /// Lượt mở app qua ô tìm: cùng hạng khớp thì app hay mở xếp trước.
    usage: Usage,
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
        Self {
            snapshot,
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
            quick_running: false,
            quick_notice: None,
            hotkey_notice: hotkey_failed.then(|| Notice::new((), "Alt+Space đang bị app khác dùng")),
            plain_done: None,
            pin_fail: None,
            notifs: NotifState::Loading,
            order: PageKind::DEFAULT_ORDER.to_vec(),
            usage: Usage::new(),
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

    fn tiles(&self) -> Vec<TileSpec> {
        self.layout.pinned().into_iter().filter_map(|id| tile(id, &self.snapshot)).collect()
    }

    /// Module bị bỏ ghim mà máy có ô cho (ghim lại được).
    fn addable(&self) -> Vec<TileSpec> {
        self.layout.hidden().into_iter().filter_map(|id| tile(id, &self.snapshot)).collect()
    }

    fn search_row(&self) -> Row {
        Row::Search {
            id: SEARCH,
            placeholder: "Tìm app, cài đặt, file hoặc web…".to_owned(),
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
        build_results_with_usage(
            &self.field.display(true),
            &windows,
            &self.installed,
            &cmds,
            &self.files,
            self.engine,
            &self.usage,
        )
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
            Cmd::Pin(on) => {
                let mut out = self.pin_cmd(on);
                out.push(Action::Close);
                out
            }
            Cmd::PlainText => {
                let mut out = self.plain_cmd();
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
            // Cùng một đường cho ô và lệnh tìm: mở Settings rồi đóng dashboard.
            CLOCK => vec![Action::OpenSettings(SETTINGS_CLOCK), Action::Close],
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
            PIN => match self.snapshot.pin.as_ref().map(|p| p.on) {
                Some(on) => self.pin_cmd(!on),
                None => Vec::new(),
            },
            PLAIN => self.plain_cmd(),
            _ => Vec::new(),
        }
    }

    /// Ghim/bỏ ghim cửa sổ đích; ô đổi ngay. Không có cửa sổ đích thì không làm gì.
    fn pin_cmd(&mut self, on: bool) -> Vec<Action> {
        let Some(p) = self.snapshot.pin.as_mut() else { return Vec::new() };
        p.on = on;
        p.failed = false;
        self.pin_fail = None;
        vec![Action::SetPin(on)]
    }

    /// Chuyển clipboard thành chữ thuần; clipboard không có chữ thì không làm gì.
    fn plain_cmd(&mut self) -> Vec<Action> {
        if self.snapshot.plain == ClipState::NoText {
            return Vec::new();
        }
        self.snapshot.plain = ClipState::Done;
        self.plain_done = Some(Deadline::after(FLASH_MS));
        vec![Action::PlainClipboard]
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
            _ => None,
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
        let tiles = self.tiles();
        let Some(spec) = tiles.get(i) else { return Vec::new() };
        self.menu_target = Some(spec.module);
        vec![Action::TileMenu { module: spec.module, left: i > 0, right: i + 1 < tiles.len() }]
    }

    fn tile_cmd(&mut self, cmd: TileCmd) -> Vec<Action> {
        let Some(id) = self.menu_target.take() else { return Vec::new() };
        let visible: Vec<ModuleId> = self.tiles().iter().map(|t| t.module).collect();
        let Some(pos) = visible.iter().position(|m| *m == id) else { return Vec::new() };
        let changed = match cmd {
            TileCmd::Unpin => {
                self.layout.unpin(id);
                true
            }
            // Đổi chỗ qua cả ô ẩn (máy không có phần cứng) cho tới khi vượt ô đang hiện liền kề.
            TileCmd::MoveLeft => match pos.checked_sub(1).map(|p| visible[p]) {
                Some(n) => self.move_past(id, n, true),
                None => false,
            },
            TileCmd::MoveRight => match visible.get(pos + 1).copied() {
                Some(n) => self.move_past(id, n, false),
                None => false,
            },
        };
        if changed {
            vec![Action::SaveModules(self.layout.clone())]
        } else {
            Vec::new()
        }
    }

    fn move_past(&mut self, id: ModuleId, neighbour: ModuleId, left: bool) -> bool {
        let pos = |l: &ModuleLayout, m: ModuleId| l.pinned().iter().position(|x| *x == m);
        let mut moved = false;
        loop {
            let (Some(a), Some(b)) = (pos(&self.layout, id), pos(&self.layout, neighbour)) else { break };
            if (left && a < b) || (!left && a > b) {
                break;
            }
            let step = if left { self.layout.move_left(id) } else { self.layout.move_right(id) };
            if !step {
                break;
            }
            moved = true;
        }
        moved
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
        self.page = next;
        match self.page_kind() {
            // Đọc lại mỗi lần vào trang (danh sách cũ vẫn hiện trong lúc chờ).
            PageKind::Notifs => out.push(Action::LoadNotifications),
            // Bài đang phát có thể đã đổi từ lúc mở dashboard.
            PageKind::Music => out.push(Action::ReadFill),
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
        match id {
            SEARCH if self.search_visible() => self.focused = true,
            MORE if self.screen == Screen::Page && self.page_kind() == PageKind::Apps && self.apps.len() > self.shown_apps() => {
                self.set_screen(Screen::MoreApps, &mut out);
            }
            PLUS if self.screen == Screen::Page && self.page_kind() == PageKind::Tiles && !self.addable().is_empty() => {
                self.set_screen(Screen::AddTiles, &mut out);
            }
            PAGE_BACK if self.screen != Screen::Page => self.goto_page(&mut out),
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
            NOTIF_CLEAR if self.screen == Screen::Page && self.page_kind() == PageKind::Notifs => {
                if let NotifState::Ready(list) = &mut self.notifs {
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
            if self.screen == Screen::Page && self.page_kind() == PageKind::Tiles {
                return match self.tiles().get(i) {
                    Some(spec) => self.open_module(spec.module),
                    None => Vec::new(),
                };
            }
            return Vec::new();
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
            // Bấm hàng: mở app của thông báo rồi xoá nó; bấm nút `Xoá`: chỉ xoá (khỏi Windows và khỏi danh sách).
            if self.screen == Screen::Page && self.page_kind() == PageKind::Notifs {
                if let NotifState::Ready(list) = &mut self.notifs {
                    if i < list.len() {
                        let n = list.remove(i);
                        let mut out = vec![Action::DismissNotification(n.id)];
                        if open && !n.aumid.is_empty() {
                            out.push(Action::Launch(n.aumid));
                            out.push(Action::Close);
                        }
                        return out;
                    }
                }
            }
            return Vec::new();
        }
        if let Some(i) = index_in(id, ADD_BASE) {
            if self.screen != Screen::AddTiles {
                return Vec::new();
            }
            let Some(spec) = self.addable().get(i).cloned() else { return Vec::new() };
            self.layout.pin(spec.module);
            let mut out = Vec::new();
            self.set_screen(Screen::Page, &mut out);
            out.push(Action::SaveModules(self.layout.clone()));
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
        if let Some(i) = index_in(id, TILE_BASE) {
            if self.screen == Screen::Page && self.page_kind() == PageKind::Tiles {
                return self.tile_menu(i);
            }
            return Vec::new();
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
                // Trang không có hàng để chọn: lên = trang trước, xuống = trang sau. Danh sách thông báo không lật
                // (hàng dài cuộn bằng con lăn).
                Screen::Page if self.page_kind() != PageKind::Notifs => self.page_to(if k == EditKey::Down { 1 } else { -1 }),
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
        } else if self.page_kind() == PageKind::Notifs {
            let mut rows = vec![self.search_row(), Row::Header { title: "Thông báo".to_owned(), toggle: None }];
            match &self.notifs {
                NotifState::Loading => rows.push(Row::Status { text: "Đang đọc thông báo…".to_owned(), tone: Tone::Busy }),
                NotifState::Unavailable => rows.push(Row::Status {
                    text: "Windows không cho đọc thông báo. Bật ở Settings › Quyền riêng tư › Thông báo.".to_owned(),
                    tone: Tone::Error,
                }),
                NotifState::Ready(list) if list.is_empty() => {
                    rows.push(Row::Status { text: "Không có thông báo.".to_owned(), tone: Tone::Normal })
                }
                NotifState::Ready(list) => {
                    // "Xoá tất cả" nhỏ, ở góc tiêu đề (xa hàng thông báo, tránh bấm nhầm).
                    rows[1] = Row::HeaderAction {
                        title: "Thông báo".to_owned(),
                        button: Button { id: NOTIF_CLEAR, label: "Xoá tất cả".to_owned(), enabled: true },
                    };
                    for (i, n) in list.iter().enumerate() {
                        let text = match (n.title.is_empty(), n.body.is_empty()) {
                            (false, false) => format!("{} — {}", n.title, n.body),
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
            let tiles: Vec<Tile> = self
                .tiles()
                .into_iter()
                .enumerate()
                .map(|(i, t)| Tile { id: tile_id(i), icon: t.icon, title: t.title, subtitle: t.subtitle })
                .collect();
            // Thanh tìm có ở mọi trang (không lật theo trang).
            vec![self.search_row(), Row::TileGrid { tiles, plus: (!self.addable().is_empty()).then_some(PLUS) }]
        }
    }

    /// Trang Nhạc: tên bài + nút Trước / Phát-Dừng / Sau (SMTC). Không có app nhạc: một dòng báo.
    fn music_rows(&self) -> Vec<Row> {
        let mut rows = vec![self.search_row(), Row::Header { title: "Nhạc".to_owned(), toggle: None }];
        match &self.snapshot.media {
            None => rows.push(Row::Status { text: "Không có nhạc đang phát.".to_owned(), tone: Tone::Normal }),
            Some(m) => {
                let icon = tile(MEDIA, &self.snapshot).map(|t| t.icon).unwrap_or_default();
                rows.push(Row::Item {
                    id: MUSIC_TRACK,
                    icon,
                    title: if m.title.is_empty() { "Không rõ tên bài".to_owned() } else { m.title.clone() },
                    subtitle: (!m.artist.is_empty()).then(|| m.artist.clone()),
                    trailing: None,
                    selected: false,
                    enabled: true,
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
        Group::Windows => "Cửa sổ đang mở",
        Group::Apps => "App",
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
            PanelInput::Windows(apps) => self.windows_changed(apps),
            PanelInput::InstalledApps(apps) => self.apps_loaded(apps),
            PanelInput::Files { seq, result } => self.files_loaded(seq, result),
            PanelInput::Key(k) => self.key(k),
            i @ (PanelInput::Char(_) | PanelInput::Paste(_)) => self.edit(&i),
            PanelInput::Slide(..) | PanelInput::SlideEnd(_) | PanelInput::Wheel(..) => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        (self.focused && self.search_visible()).then_some(SEARCH)
    }

    fn page_dots(&self) -> Option<(usize, usize)> {
        Some((usize::try_from(self.page).unwrap_or(0), self.order.len()))
    }

    fn holds_open(&self) -> bool {
        !self.field.display(true).is_empty() || self.quick_running || self.thumbs.is_some()
    }

    fn arm(&mut self, now: u64) {
        for n in [&mut self.quick_notice, &mut self.hotkey_notice].into_iter().flatten() {
            n.arm(now);
        }
        for d in [&mut self.plain_done, &mut self.pin_fail].into_iter().flatten() {
            d.arm(now);
        }
    }

    fn deadline(&self) -> Option<u64> {
        let flash = earliest(self.plain_done.and_then(|d| d.at()), self.pin_fail.and_then(|d| d.at()));
        earliest(
            earliest(
                self.quick_notice.as_ref().and_then(Notice::deadline),
                self.hotkey_notice.as_ref().and_then(Notice::deadline),
            ),
            flash,
        )
    }

    fn tick(&mut self, now: u64) -> Vec<Action> {
        tick_notice(&mut self.quick_notice, now);
        tick_notice(&mut self.hotkey_notice, now);
        if self.plain_done.is_some_and(|d| d.passed(now)) {
            self.plain_done = None;
            if self.snapshot.plain == ClipState::Done {
                self.snapshot.plain = ClipState::Ready;
            }
        }
        if self.pin_fail.is_some_and(|d| d.passed(now)) {
            self.pin_fail = None;
            if let Some(p) = self.snapshot.pin.as_mut() {
                p.failed = false;
            }
        }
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
            // Windows từ chối ghim/bỏ ghim (cửa sổ quyền cao hơn…): trả ô về trạng thái cũ và báo 1,5 s.
            TAG_PIN_FAIL => {
                if let Some(p) = self.snapshot.pin.as_mut() {
                    p.on = !p.on;
                    p.failed = true;
                    self.pin_fail = Some(Deadline::after(FLASH_MS));
                }
                Vec::new()
            }
            TAG_APPS => match payload.downcast::<Vec<InstalledApp>>() {
                Ok(apps) => self.apps_loaded(*apps),
                Err(_) => Vec::new(),
            },
            TAG_NOTIFS => match payload.downcast::<Option<Vec<Notif>>>() {
                Ok(r) => {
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

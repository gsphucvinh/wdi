#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dashboard;
mod edit;
mod log;
mod monitor;
mod panels;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use log::log_line;
use monitor::{primary_monitor, primary_work_area};
use panels::{now_ms, system_opener, trim_working_set, Panels, Reload, SysPanel, VolumeKeep};
use windows::core::{w, Result};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, FILETIME, HANDLE, HWND, LPARAM, LRESULT, WAIT_FAILED, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcess, GetProcessTimes, OpenEventW, OpenMutexW, ResetEvent, SetEvent,
    WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE, SYNCHRONIZATION_SYNCHRONIZE,
};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetCursorPos, IsIconic, IsWindow, KillTimer, MsgWaitForMultipleObjectsEx, PeekMessageW,
    PostQuitMessage, RegisterWindowMessageW, SetTimer, TranslateMessage, MSG, MWMO_INPUTAVAILABLE,
    PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PM_REMOVE, QS_ALLINPUT, WM_APP, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_ENDSESSION, WM_HOTKEY, WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_QUIT, WM_SETTINGCHANGE, WM_TIMECHANGE, WM_TIMER,
};
use windows::Win32::Foundation::POINT;
use windypill_core::pill_clock::PillTool;
use windypill_core::app_list::{AppList, SwitchCmd, Wid, WinEvent, WinInfo};
use windypill_core::appearance::Appearance;
use windypill_core::context_menu::{MenuCmd, MenuState};
use windypill_core::module::search::InstalledApp;
use windypill_core::module::ModuleLayout;
use windypill_core::panel::colors::ColorsModel;
use windypill_core::panel::dashboard::{self as dash, icon_key, DashboardModel};
use windypill_core::screen_tools::{prepare_for_ocr, ColorHistory};
use windypill_platform::ocr::{self, OcrError};
use windypill_platform::screen_capture::{capture_virtual_screen, Frame};
use windypill_core::editor_text::to_lf;
use windypill_platform::{editor, overlay, plain_text};
use windypill_core::panel::WidgetId;
use windypill_platform::search_sources::{icon_for, installed_apps, launch_app, open_path, open_url, search_files};
use windypill_platform::windows_watch::{self, WindowWatch};
use windypill_platform::{
    load_footer, load_modules, load_prefs, save_prefs, open_start, register_dashboard_hotkey, run_power, save_footer, save_modules, switch_language,
    show_app_menu, show_board_menu, show_power_menu, show_tile_menu, unregister_dashboard_hotkey, AppMenuCmd, AUTOHIDE_HOTKEY_ID, DASHBOARD_HOTKEY_ID, HIDE_HOTKEY_ID, OCR_HOTKEY_ID, PICK_HOTKEY_ID, RULER_HOTKEY_ID, WAKE_HOTKEY_ID,
};
use windypill_core::geometry::{tray_icon_px, Hit, Rect};
use windypill_core::glyphs::{battery_svg, bluetooth_svg, network_svg, volume_svg, BtGlyph, Net};
use windypill_core::panel::battery::{self, PowerSnapshot};
use windypill_core::panel::bluetooth as bt;
use windypill_platform::radios::{radio_state, RadioKind};
use windypill_platform::{bluetooth as btsys, net, WorkerPanicked};
use windypill_core::panel::calendar::CalendarModel;
use windypill_core::panel::bookmarks::BookmarksModel;
use windypill_core::panel::stopwatch::StopwatchModel;
use windypill_core::panel::recorder::{RecState, RecorderModel};
use windypill_platform::recorder;
use windypill_platform::screen_recorder;
use windypill_core::panel::resize::ResizeModel;
use windypill_core::stopwatch::Stopwatch;
use windypill_platform::bookmarks_file;
use windypill_core::panel::customize::CustomizeModel;
use windypill_core::panel::downloads::DownloadsModel;
use windypill_core::panel::volume::{self, wheel_level};
use windypill_core::panel::wifi::{self, signal_bars, WifiUpdate};
use windypill_platform::wlan::WlanEvent;
use windypill_core::panel::{Action, PanelInput, PanelKind};
use windypill_core::ruler;
use windypill_core::taskbar_guard::{restore_persisted, TaskbarGuard};
use windypill_core::tray_proto::MouseButton;
use windypill_platform::{
    decode_appbar_notify, install_crash_restore, restore_taskbar_for_session_end, sysstatus, watch_taskbar_shows, AppBar,
    load_appearance, open_task_manager, owner_pid, save_appearance, show_island_menu, watch_tray_menu, AppBarNotify, AppIcons,
    ChordHook, RegistryStateStore, TrayEntry, TrayHost, TrayMenuWatch, Win32TaskbarOps,
};
use windypill_platform::{audio, discard_posted, post_to, power, run_in_background, take_posted, WM_WORKER};

type Guard = TaskbarGuard<Win32TaskbarOps, RegistryStateStore>;

/// Chờ phiên bản đang chạy thoát sau khi báo Quit (nó tự khôi phục trước).
const RESTORE_WAIT_MS: u32 = 5000;
use windypill_render::{IconImage, Island};

const WM_APPBAR: u32 = WM_APP + 1;
// WM_APP + 2: WM_WORKER (kết quả việc nền, windypill_platform::worker).
/// Luồng hook bàn phím post (chord ` + Space đã bỏ; giữ để dùng lại nếu cần).
const WM_APP_HOTKEY: u32 = WM_APP + 3;
const CLOCK_TIMER: usize = 100;
const PANIC_TIMER: usize = 101;
const REBROADCAST_TIMER: usize = 102;
const REBROADCAST_AFTER_MS: u32 = 2000;
/// Timer một lần tới hạn của bảng đang mở (đếm ngược lỗi, hạn nối Wi-Fi; Ruling C0/C1/C3): chỉ đặt khi model có
/// hạn, KillTimer khi hết hạn / bảng đóng.
const PANEL_TIMER: usize = 103;
/// Timer một lần: rê icon app (và rời đi) 400 ms mới báo cho dashboard; chỉ đặt khi dashboard mở.
const HOVER_TIMER: usize = 104;
const HOVER_MS: u32 = 400;
/// Timer một lần: ngừng gõ 150 ms thì hỏi chỉ mục file; đặt lại mỗi lần gõ, chỉ khi dashboard mở.
const FILES_TIMER: usize = 105;
const FILES_MS: u32 = 150;
/// Timer một lần: toast hiện thì chờ 1,2 s (Windows kịp ghi thông báo) rồi đọc lại huy hiệu; không có toast thì
/// không timer.
const TOAST_TIMER: usize = 106;
const TOAST_MS: u32 = 1200;
/// Timer một lần của module Hẹn giờ: tới hạn thì kêu bíp rồi xoá; huỷ thì KillTimer.
const USER_TIMER: usize = 107;
/// Timer 1 giây của đếm ngược Hẹn giờ: chỉ đặt khi hẹn giờ đang chạy, KillTimer khi xong / huỷ.
const COUNTDOWN_TIMER: usize = 108;
/// Hai lượt liệt kê lại cửa sổ cách nhau tối thiểu (cửa sổ không đọc được `win_info` không được kéo liệt kê mãi).
const RESEED_MIN_MS: u128 = 2000;

/// Việc cần làm, xếp hàng từ WndProc/callback rồi xử lý trong vòng lặp chính
/// (không gọi lồng vào Island/TrayHost từ bên trong WndProc của chúng).
enum Ev {
    TrayChanged,
    Hit(Hit, MouseButton, i16, i16),
    TaskbarCreated,
    TaskbarShown,
    /// Cửa sổ toast vừa hiện: hẹn đọc lại huy hiệu.
    ToastShown,
    /// Hết hạn chờ sau toast: đọc lại huy hiệu một lần.
    ToastTick,
    /// Win+`: bật / tắt tự động ẩn.
    AutoHideKey,
    /// Alt+Shift+Space (`WM_HOTKEY`): trang Tiện ích.
    ToolsKey,
    /// Win+Shift+T (`WM_HOTKEY`): Trích chữ.
    OcrKey,
    /// Win+Shift+C (`WM_HOTKEY`): Lấy màu.
    PickKey,
    RulerKey,
    /// Vuốt sang phải trên đồng hồ của viên thuốc.
    ClockSwipe,
    /// Bấm vào số của tool đang chạy trên pill.
    PillToolClick,
    /// Kéo một dòng của Kệ file ra khỏi island.
    FileDrag(WidgetId),
    /// Máy thức dậy từ ngủ: hiện lại island đang bị người dùng ẩn.
    Resume,
    Rebroadcast,
    AppBar(AppBarNotify),
    Hotkey,
    Expanding,
    DisplayChanged,
    ClockTick,
    /// Island bắt đầu/thôi nhận phím (ô nhập của bảng).
    KeyboardFocus(bool),
    /// Chuột phải lên thân viên thuốc: mở menu island tại toạ độ màn hình.
    ContextMenu(i32, i32),
    /// Menu của app khay (sau chuột phải chuyển cho nó) đã đóng, hoặc foreground đã sang app khác.
    TrayMenuEnded,
    /// Thao tác trên widget của bảng đang mở.
    Panel(PanelInput),
    /// Kết quả việc nền (`WM_WORKER`): tag và giá trị.
    Posted(u32, Box<dyn Any + Send>),
    /// Island tự đóng bảng.
    PanelClosed,
    /// Timer hạn của bảng tới (`PANEL_TIMER`).
    PanelTick,
    /// Con lăn ngoài vùng nội dung bảng (trên icon âm lượng: đổi mức).
    Wheel(Hit, i16),
    /// Alt+Space (`WM_HOTKEY`): mở dashboard với ô tìm có focus, hoặc đóng.
    DashboardKey,
    /// Ctrl+Alt+Space (`WM_HOTKEY`): hiện lại pill đang tự ẩn.
    WakeKey,
    /// Sự kiện danh sách cửa sổ (shell hook đã giải mã).
    WindowEvent(WinEvent),
    /// Widget bảng dưới con trỏ đổi (thô, chưa qua timer 400 ms).
    ThumbHover(Option<WidgetId>),
    /// Island tự bỏ dải thumbnail (đổi DPI / màn hình, mọi cửa sổ đích đã đóng).
    ThumbsGone,
    HoverTick,
    FilesTick,
    /// Hẹn giờ của người dùng đã hết.
    TimerDone,
    /// Một giây của đếm ngược Hẹn giờ.
    CountdownTick,
    TestPanic,
}

thread_local! {
    static EVENTS: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    /// Bỏ qua TaskbarCreated do chính mình phát (SendNotifyMessage tới cửa sổ cùng luồng chạy đồng bộ).
    static SUPPRESS_TASKBAR_CREATED: Cell<bool> = const { Cell::new(false) };
}

fn push(ev: Ev) {
    EVENTS.with(|q| q.borrow_mut().push_back(ev));
}

fn pop() -> Option<Ev> {
    EVENTS.with(|q| q.borrow_mut().pop_front())
}

/// Giờ "20:37", ngày "Thứ 2, 30/11" và số ms tới phút kế tiếp.
fn clock_text_and_ms_to_next_minute(with_date: bool) -> (String, String, u32) {
    let t = unsafe { GetLocalTime() };
    let ms_into_minute = t.wSecond as u32 * 1000 + t.wMilliseconds as u32;
    let weekday = match t.wDayOfWeek {
        0 => "Chủ nhật".to_owned(),
        d => format!("Thứ {}", d + 1),
    };
    (
        if with_date {
            // `|`: island vẽ ngày mờ, vạch ngăn, rồi giờ.
            format!("{:02}/{:02}|{:02}:{:02}", t.wDay, t.wMonth, t.wHour, t.wMinute)
        } else {
            format!("{:02}:{:02}", t.wHour, t.wMinute)
        },
        format!("{weekday}, {}/{}", t.wDay, t.wMonth),
        60_000 - ms_into_minute + 5,
    )
}

/// Rect AppBar cao 0 ở mép trên: không trừ work area (island nổi trên màn hình), nhưng vẫn
/// đăng ký để Explorer báo `ABN_FULLSCREENAPP`. Vị trí cửa sổ island không phụ thuộc rect này.
fn floating_appbar_rect(monitor: Rect) -> Rect {
    Rect { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.top }
}

fn log_work_area(when: &str) {
    let w = primary_work_area();
    log_line(&format!("work_area {when} left={} top={} right={} bottom={}", w.left, w.top, w.right, w.bottom));
}

/// Icon hệ thống đang hiện, theo thứ tự trái sang phải.
#[derive(Clone, Copy, Debug)]
enum SysItem {
    /// Chỉ khi có adapter (dò một lần lúc khởi động) và đã đọc được trạng thái lần đầu.
    Bluetooth,
    Network,
    Volume,
    Battery,
}

impl SysItem {
    fn panel(self) -> SysPanel {
        match self {
            SysItem::Bluetooth => SysPanel::Bluetooth,
            SysItem::Network => SysPanel::Network,
            SysItem::Volume => SysPanel::Volume,
            SysItem::Battery => SysPanel::Battery,
        }
    }
}

/// Mili giây từ lúc tiến trình được tạo (gồm cả thời gian nạp exe).
fn ms_since_process_creation() -> u64 {
    unsafe {
        let (mut created, mut exited, mut kernel, mut user) = Default::default();
        if GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user).is_err() {
            return 0;
        }
        let now: FILETIME = GetSystemTimeAsFileTime();
        let as_u64 = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        as_u64(now).saturating_sub(as_u64(created)) / 10_000
    }
}

struct App {
    island: Island,
    appbar: Option<AppBar>,
    tray: TrayHost,
    monitor: Rect,
    scale: f32,
    /// Người dùng bật island (phím tắt); toàn màn hình chỉ ẩn tạm.
    user_visible: bool,
    fullscreen: bool,
    /// Island đang nhận phím (ô nhập có focus).
    text_focus: bool,
    /// Hook bàn phím đang chuyển phím vào ô mật khẩu Wi-Fi.
    capturing: bool,
    logged_icon_count: usize,
    reshown_count: u32,
    chord: Option<ChordHook>,
    app_icons: AppIcons,
    sys_items: Vec<SysItem>,
    /// SVG đang hiện của từng icon hệ thống (cùng thứ tự `sys_items`).
    sys_svgs: Vec<String>,
    /// Mức/tắt tiếng đã biết gần nhất (vẽ icon âm lượng mà không đọc lại hệ thống).
    volume: Option<(f32, bool)>,
    /// Giao diện đã lưu (đọc lúc khởi động; menu đổi `auto_hide`, Tuỳ chỉnh nhanh đổi phần còn lại).
    /// Cả hai nơi ghi registry đều ghi đúng giá trị này, nên không đè nhau; xem trước không đổi nó.
    look: Appearance,
    /// Đang theo dõi menu của app khay vừa được chuyển chuột phải.
    tray_menu_watch: Option<TrayMenuWatch>,
    /// Bảng hệ thống đang mở (model + tài nguyên).
    panels: Panels,
    /// Có adapter Bluetooth (luồng phụ dò lúc khởi động).
    bt_present: bool,
    /// Trạng thái icon Bluetooth đọc gần nhất: (radio, có thiết bị đang nối). `None` = chưa đọc (icon chưa hiện).
    bt_state: Option<(Option<bool>, bool)>,
    /// Đang có một lượt đọc trạng thái Bluetooth ở luồng phụ.
    bt_reading: bool,
    /// Trạng thái đổi trong lúc đang đọc (vd. bảng vừa tắt radio): kết quả đang chờ có thể cũ, đọc lại khi nó về.
    bt_dirty: bool,
    /// Wi-Fi đang nối có Internet không (đọc ở luồng phụ khi island giãn, và từ bảng Wi-Fi): `Some(false)` → icon mạng
    /// có chấm than (Ruling C5).
    wifi_internet: WifiInternet,
    /// Mốc `PANEL_TIMER` đang đặt (ms, `now_ms`); `None` = không có timer.
    panel_timer: Option<u64>,
    /// Danh sách app đang mở, sống suốt phiên (mọi `WinEvent` áp vào đây dù dashboard đóng).
    list: AppList,
    watch: Option<Rc<WindowWatch>>,
    /// Đang có một lượt liệt kê cửa sổ ở luồng phụ; `seeded_once`: đã có Seed đầu; `reseed_again`: có yêu cầu mới
    /// trong lúc đang chạy; `last_seed`: mốc lượt gần nhất (chặn liệt kê dồn dập).
    seeding: bool,
    seeded_once: bool,
    reseed_again: bool,
    last_seed: Option<std::time::Instant>,
    /// Danh sách đổi, chưa gửi cho dashboard (gộp nhiều sự kiện một lần).
    windows_dirty: bool,
    /// Đã đăng ký được Alt+Space chưa (mỗi lần mở dashboard thử lại nếu chưa).
    hotkey_ok: bool,
    /// Mức module và footer đã lưu (đọc lúc khởi động; dashboard / Tuỳ chỉnh nhanh ghi).
    modules: ModuleLayout,
    footer: bool,
    /// Dashboard đang mở ở lần xử lý event trước (để dọn khi nó đóng, mọi đường).
    dash_active: bool,
    /// Rê: mục tiêu đang đếm 400 ms (`Some(None)` = rời đi), và mục tiêu model đã nhận gần nhất.
    hover_pending: Option<Option<WidgetId>>,
    hover_sent: Option<WidgetId>,
    /// Cửa sổ của dải thumbnail đang hiện từ icon app trên pill (khi dashboard không mở).
    pill_thumbs: Vec<Wid>,
    /// Cụm tiện ích (đã lưu).
    board: windypill_core::module::ToolBoard,
    /// Island đang bị loại khỏi ảnh chụp (ô Chụp màn hình), từ lúc nào.
    capture_hidden: Option<std::time::Instant>,
    /// Lượt tìm file chờ hết 150 ms.
    files_pending: Option<(u32, String)>,
    /// Icon app của dashboard.
    icons: dashboard::IconBook,
    /// Thông báo Windows đọc gần nhất (nguồn huy hiệu trên pill và ô app), mốc đọc, app đang hiện huy hiệu (khoá app).
    notifs: Vec<windypill_core::panel::dashboard::Notif>,
    badge_read_at: Option<std::time::Instant>,
    badge_keys: Vec<String>,
    /// Đang chờ `TOAST_TIMER` (đã hẹn đọc huy hiệu sau toast).
    toast_pending: bool,
    /// Hẹn giờ của người dùng (module Hẹn giờ): số phút đã đặt và giờ xong (giờ, phút cục bộ). Một `USER_TIMER`
    /// một lần; không đặt thì không timer.
    user_timer: Option<windypill_core::module::TimerInfo>,
    /// Cửa sổ app dùng gần nhất (đích của ô Ghim cửa sổ); island nhận focus không xoá nó.
    /// Hiện ngày cạnh giờ và thứ tự trang dashboard (đọc lúc khởi động; Tuỳ chỉnh nhanh ghi).
    prefs: windypill_core::panel::dashboard::UiPrefs,
    /// Mốc giờ xong của Hẹn giờ đang chạy (nguồn của đếm ngược).
    user_deadline: Option<std::time::Instant>,
    /// Mốc máy sẽ tắt (giây Unix) theo lịch WindyPill đã đặt.
    shutdown_at: Option<u64>,
    /// Bấm giờ; chạy tiếp khi bảng đóng.
    stopwatch: Stopwatch,
    /// Ghi âm: việc thu chạy ở `windypill_platform::recorder`; đây là bản chụp cho bảng và pill.
    rec: RecState,
    /// Quay màn hình, cùng kiểu bản chụp.
    screen_rec: RecState,
    /// Khoá app của cụm icon ở trái hàng 1 (cùng thứ tự `Island::set_apps`).
    cluster_keys: Vec<String>,
    /// Màu đã lấy (chỉ trong RAM).
    colors: ColorHistory,
    /// Đang có một lượt trích chữ ở luồng phụ: lời gọi mới bị bỏ qua.
    ocr_busy: bool,
    ai_alert: Option<windypill_core::ai::Alert>,
    /// Kệ file: đường dẫn đang giữ, mới nhất đầu (chỉ trong RAM).
    shelf: Vec<String>,
    /// Lượt tải media gần nhất.
    media: windypill_core::panel::mediadl::DlState,
}

/// Tag của việc nền thuộc app (không gắn thế hệ bảng; bảng chỉ dùng 0x08xx–0x0Dxx).
const TAG_BT_PRESENT: u32 = 0x0E01;
const TAG_BT_STATE: u32 = 0x0E02;
const TAG_NET_INTERNET: u32 = 0x0E03;
/// Kết quả liệt kê cửa sổ: `Vec<WinInfo>`.
const TAG_SEED: u32 = 0x0E04;
/// Icon nạp xong ở luồng phụ: `(khoá, Option<HICON>)`.
const TAG_ICON: u32 = 0x0E05;
/// Việc mở app / file / URL / cửa sổ mới / nguồn xong: `(tên việc, thành công)`.
const TAG_DONE: u32 = 0x0E06;
/// Chữ đọc được: `Result<Option<String>, OcrError>`.
const TAG_OCR: u32 = 0x0E08;
/// Thông báo Windows cho huy hiệu trên pill: `Option<Vec<Notif>>`.
const TAG_BADGE: u32 = 0x0E07;
/// File người dùng chọn trong hộp thoại của tiến trình con: `Vec<String>`.
const TAG_PICKED: u32 = 0x0E09;
/// Cảnh báo hạn mức AI cho chip trên pill: `Option<Alert>` từ luồng theo dõi log.
const TAG_AI_ALERT: u32 = 0x0E0A;
/// `RecDone`: ghi âm / quay màn hình vừa bắt đầu hoặc vừa lưu xong.
const TAG_REC: u32 = 0x0E0B;
const TAG_SCREEN_REC: u32 = 0x0E0C;
/// File thả lên island (OLE): `Vec<String>`.
const TAG_SHELF_DROP: u32 = 0x0E0D;
/// Tiến độ và kết quả tải media: `DlEvent`.
const TAG_MEDIADL: u32 = 0x0E0E;

/// "Có Internet không" của Wi-Fi cho icon mạng (review M3). Lúc island giãn mà bảng Wi-Fi không mở, giá trị cũ bị bỏ
/// (không vẽ chấm than cũ tới khi lượt đọc mới về). Lượt đọc lúc giãn không gắn thế hệ bảng: mỗi lượt có số thứ tự,
/// kết quả chỉ nhận khi vẫn là lượt mới nhất — lượt giãn sau hoặc tin của bảng Wi-Fi (mới hơn) làm nó cũ.
#[derive(Default)]
struct WifiInternet {
    value: Option<bool>,
    seq: u32,
}

impl WifiInternet {
    /// Island giãn: trả số thứ tự cho lượt đọc mới; bảng Wi-Fi không mở thì bỏ giá trị cũ.
    fn expanding(&mut self, wifi_panel_open: bool) -> u32 {
        if !wifi_panel_open {
            self.value = None;
        }
        self.seq = self.seq.wrapping_add(1);
        self.seq
    }

    /// Kết quả lượt đọc lúc giãn số `seq` còn dùng được (chưa có lượt / tin nào mới hơn).
    fn current(&self, seq: u32) -> bool {
        seq == self.seq
    }

    /// Tin của bảng Wi-Fi tới: mới hơn mọi lượt đọc lúc giãn đang chạy.
    fn panel_reading(&mut self) {
        self.seq = self.seq.wrapping_add(1);
    }
}

/// Icon mạng: Wi-Fi đã nối mà Windows báo không có Internet → có chấm than.
fn net_glyph(net: Net, internet: Option<bool>) -> Net {
    match (net, internet) {
        (Net::Wifi(b), Some(false)) => Net::WifiNoInternet(b),
        (n, _) => n,
    }
}

fn bt_glyph((radio, connected): (Option<bool>, bool)) -> BtGlyph {
    match radio {
        Some(true) if connected => BtGlyph::Connected,
        Some(true) => BtGlyph::On,
        _ => BtGlyph::Off,
    }
}

impl App {
    fn register_appbar(&mut self) {
        self.appbar = None;
        match AppBar::register(self.island.hwnd(), WM_APPBAR) {
            Ok(bar) => self.appbar = Some(bar),
            Err(e) => log_line(&format!("appbar_register_failed {e}")),
        }
        self.place_appbar();
    }

    fn place_appbar(&mut self) {
        if let Some(bar) = &mut self.appbar {
            if let Err(e) = bar.set_rect(floating_appbar_rect(self.monitor)) {
                log_line(&format!("appbar_set_rect_failed {e}"));
            }
        }
    }

    fn update_clock(&mut self) {
        let (clock, date, next_ms) = clock_text_and_ms_to_next_minute(self.prefs.clock_date);
        self.island.set_clock(&clock, &date);
        unsafe { SetTimer(Some(self.island.hwnd()), CLOCK_TIMER, next_ms, None) };
    }

    /// Icon khay: icon exe của app (đúng cỡ, nét); app vỏ thì dùng icon khay gốc.
    /// Icon do Explorer giữ (âm lượng, mạng, nguồn…) bỏ qua: island tự vẽ chúng ở hàng trên.
    /// Island nhận cặp (id ổn định, ảnh) nên click luôn về đúng icon, kể cả khi có ảnh nạp lỗi.
    fn refresh_tray(&mut self) {
        let px = tray_icon_px(self.scale);
        let entries = self.tray.snapshot();
        let owner_of = |i: &TrayEntry| HWND(i.icon.data.owner_hwnd as i32 as isize as *mut _);
        let mut images: Vec<IconImage> = Vec::with_capacity(entries.len());
        for e in entries.iter() {
            if self.app_icons.exe_name(owner_of(e)).as_deref() == Some("explorer.exe") {
                continue;
            }
            images.push(match self.app_icons.for_window(owner_of(e), px) {
                Some((key, hicon)) => IconImage { id: e.icon.id, key, hicon },
                // App vỏ: bản sao HICON của khay; khoá theo (id, generation), không theo giá trị handle.
                None => IconImage {
                    id: e.icon.id,
                    key: (1u64 << 63) | ((e.icon.id & 0x7FFF_FFFF) << 32) | e.icon.generation as u64,
                    hicon: e.hicon,
                },
            });
        }
        self.island.set_tray_icons(&images);
        let owners: Vec<isize> = entries.iter().map(|e| e.icon.data.owner_hwnd as i32 as isize).collect();
        self.app_icons.retain_owners(&owners, px);
    }

    /// Đọc trạng thái mạng, âm lượng, pin và vẽ lại icon hệ thống.
    fn refresh_system(&mut self) {
        let mut items = Vec::with_capacity(4);
        let mut svgs = Vec::with_capacity(4);
        // Bluetooth đứng đầu; trạng thái là lần đọc gần nhất ở luồng phụ (`read_bt_state` cập nhật khi về).
        if let Some(s) = self.bt_state.filter(|_| self.bt_present) {
            items.push(SysItem::Bluetooth);
            svgs.push(bluetooth_svg(bt_glyph(s)));
        }
        items.push(SysItem::Network);
        svgs.push(network_svg(net_glyph(sysstatus::network(), self.wifi_internet.value)));
        self.volume = audio::master();
        if let Some((level, muted)) = self.volume {
            items.push(SysItem::Volume);
            svgs.push(volume_svg(level, muted));
        }
        if let Some((pct, charging)) = sysstatus::battery() {
            items.push(SysItem::Battery);
            svgs.push(battery_svg(pct, charging));
        }
        self.island.set_system_kinds(items.iter().map(|s| Some(s.panel().kind())).collect());
        self.sys_items = items;
        self.sys_svgs = svgs.clone();
        self.island.set_system_icons(svgs);
    }

    /// Đọc radio Bluetooth + có thiết bị đang nối ở luồng phụ (WinRT chặn); kết quả về `TAG_BT_STATE`.
    /// Không có adapter thì thôi; đang đọc thì đánh dấu để đọc lại khi lượt đang chạy về (nó có thể đã cũ).
    fn read_bt_state(&mut self) {
        if !self.bt_present {
            return;
        }
        if self.bt_reading {
            self.bt_dirty = true;
            return;
        }
        self.bt_reading = true;
        run_in_background(self.island.hwnd().0 as isize, TAG_BT_STATE, || {
            let radio = radio_state(RadioKind::Bluetooth);
            let connected = radio == Some(true) && btsys::paired_devices().iter().any(|d| d.connected);
            (radio, connected)
        });
    }

    /// Trạng thái Bluetooth mới: vẽ lại icon; lần đầu (icon chưa có) thì dựng lại hàng icon để nó hiện.
    fn set_bt_state(&mut self, s: (Option<bool>, bool)) {
        let first = self.bt_state.is_none();
        self.bt_state = Some(s);
        if first {
            log_line(&format!("bt_icon_shown glyph={:?}", bt_glyph(s)));
            self.refresh_system();
            return;
        }
        let Some(i) = self.sys_items.iter().position(|s| matches!(s, SysItem::Bluetooth)) else { return };
        if let Some(svg) = self.sys_svgs.get_mut(i) {
            *svg = bluetooth_svg(bt_glyph(s));
            self.island.set_system_icons(self.sys_svgs.clone());
        }
    }

    /// Vẽ lại icon âm lượng theo mức mới (island bỏ qua nếu hình không đổi).
    fn set_volume_icon(&mut self, level: f32, muted: bool) {
        self.volume = Some((level, muted));
        let Some(i) = self.sys_items.iter().position(|s| matches!(s, SysItem::Volume)) else { return };
        if let Some(svg) = self.sys_svgs.get_mut(i) {
            *svg = volume_svg(level, muted);
            self.island.set_system_icons(self.sys_svgs.clone());
        }
    }

    /// Vẽ lại icon pin theo trạng thái mới (thông báo nguồn khi bảng pin mở); không có pin thì giữ icon cũ
    /// (lần giãn sau `refresh_system` sẽ bỏ nó).
    fn set_battery_icon(&mut self, percent: u8, on_ac: bool) {
        let Some(i) = self.sys_items.iter().position(|s| matches!(s, SysItem::Battery)) else { return };
        if let Some(svg) = self.sys_svgs.get_mut(i) {
            *svg = battery_svg(percent, on_ac);
            self.island.set_system_icons(self.sys_svgs.clone());
        }
    }

    /// Vẽ lại icon mạng sau khi bảng Wi-Fi thấy nối/ngắt: mạng dây vẫn ưu tiên; không thì sóng của mạng Wi-Fi đang
    /// nối (đọc từ phiên WLAN của bảng, không chờ DHCP có gateway), không có thì mất mạng.
    fn refresh_network_icon(&mut self) {
        let net = match (sysstatus::network(), self.panels.wifi_connected_signal()) {
            (Net::Ethernet, _) => Net::Ethernet,
            (_, Some(signal)) => Net::Wifi(signal_bars(signal)),
            (_, None) => Net::Offline,
        };
        let Some(i) = self.sys_items.iter().position(|s| matches!(s, SysItem::Network)) else { return };
        if let Some(svg) = self.sys_svgs.get_mut(i) {
            *svg = network_svg(net_glyph(net, self.wifi_internet.value));
            self.island.set_system_icons(self.sys_svgs.clone());
        }
    }

    /// Có Internet không (Wi-Fi) đổi: vẽ lại icon mạng (chỉ khi đổi).
    fn set_wifi_internet(&mut self, v: Option<bool>) {
        if self.wifi_internet.value == v {
            return;
        }
        log_line(&format!("wifi_internet {v:?}"));
        self.wifi_internet.value = v;
        if self.panels.wifi_open() {
            self.refresh_network_icon();
        } else if let Some(i) = self.sys_items.iter().position(|s| matches!(s, SysItem::Network)) {
            if let Some(svg) = self.sys_svgs.get_mut(i) {
                *svg = network_svg(net_glyph(sysstatus::network(), v));
                self.island.set_system_icons(self.sys_svgs.clone());
            }
        }
    }

    /// Timer một lần tới hạn sớm nhất của bảng đang mở; không còn hạn (lúc nghỉ, bảng đóng) → KillTimer.
    fn sync_panel_timer(&mut self) {
        let want = self.panels.deadline();
        if want == self.panel_timer {
            return;
        }
        let hwnd = self.island.hwnd();
        match want {
            Some(at) => {
                // Mốc đã qua: timer tối thiểu của Windows (~10 ms). Không clamp với cận tính ra.
                let ms = at.saturating_sub(now_ms()).min(u32::MAX as u64) as u32;
                unsafe { SetTimer(Some(hwnd), PANEL_TIMER, ms, None) };
            }
            None => unsafe {
                let _ = KillTimer(Some(hwnd), PANEL_TIMER);
            },
        }
        self.panel_timer = want;
    }

    /// Con lăn trên icon âm lượng: ±2% mỗi nấc; lăn lên khi đang tắt tiếng thì bật tiếng (như kéo thanh trượt).
    /// Đọc mức thật (không theo dõi khi bảng đóng: phím âm lượng có thể đã đổi nó).
    fn wheel_volume(&mut self, delta: i16) {
        let Some((level, mut muted)) = self.read_master() else { return };
        let mut next = wheel_level(level, delta);
        if muted && delta > 0 {
            match self.write_mute(false) {
                Ok(()) => muted = false,
                Err(e) => log_line(&format!("volume_unmute_failed {e}")),
            }
        }
        if next != level {
            if let Err(e) = self.write_master(next) {
                log_line(&format!("volume_set_failed {e}"));
                // Mức giữ nguyên, nhưng bật tiếng (nếu vừa thành công) vẫn phải hiện.
                next = level;
            }
        }
        self.set_volume_icon(next, muted);
        // Lệnh của chính mình không qua callback theo dõi: đưa thẳng cho bảng âm lượng nếu đang mở.
        if self.panels.open_kind() == Some(PanelKind::Volume) {
            let tag = self.panels.tag(volume::TAG_MASTER);
            self.panels.posted(tag, Box::new((next, muted)), &mut self.island);
        }
    }

    /// Endpoint đã giữ của bảng âm lượng đang mở (không dựng lại chuỗi COM mỗi lần kéo).
    fn volume_watch(&self) -> Option<&audio::VolumeWatch> {
        self.panels.keep::<VolumeKeep>().and_then(|k| k.level.as_ref())
    }

    fn read_master(&self) -> Option<(f32, bool)> {
        match self.volume_watch() {
            Some(w) => w.master(),
            None => audio::master(),
        }
    }

    fn write_master(&self, level: f32) -> windows::core::Result<()> {
        match self.volume_watch() {
            Some(w) => w.set_master(level),
            None => audio::set_master(level),
        }
    }

    fn write_mute(&self, muted: bool) -> windows::core::Result<()> {
        match self.volume_watch() {
            Some(w) => w.set_mute(muted),
            None => audio::set_mute(muted),
        }
    }

    /// Chuột trái: mở/đổi/đóng bảng của icon. Chuột phải: mở thẳng Settings như trước.
    fn click_system(&mut self, i: usize, button: MouseButton) {
        let Some(&item) = self.sys_items.get(i) else { return };
        if button == MouseButton::Left {
            // Từ dashboard sang bảng hệ thống: bảng có hàng `← Dashboard`.
            if self.panels.open_kind() == Some(PanelKind::Dashboard) {
                self.panels.open_sys_with_back(item.panel(), &mut self.island);
            } else {
                self.panels.toggle(item.panel(), &mut self.island);
            }
            return;
        }
        if button != MouseButton::Right {
            return;
        }
        match item {
            SysItem::Bluetooth => sysstatus::open_settings("ms-settings:bluetooth"),
            SysItem::Network => sysstatus::open_network_settings(),
            SysItem::Volume => sysstatus::open_sound_settings(),
            SysItem::Battery => sysstatus::open_battery_settings(),
        }
    }

    /// Chord ` + Space đã bỏ: hook bàn phím luôn tắt chord, chỉ còn bắt phím cho ô nhập.
    fn sync_chord(&self) {
        if let Some(chord) = &self.chord {
            // Chord ` + Space đã bỏ (ẩn island = Alt+`, `RegisterHotKey`): hook chỉ còn để bắt phím cho ô nhập.
            chord.set_enabled(false);
        }
    }

    /// Đang gõ mật khẩu Wi-Fi (chỉ ASCII): hook dịch phím vật lý thẳng vào ô, bộ gõ tiếng Việt không chen vào.
    /// Ô khác và bảng chỉ cần Esc đi đường phím thường để Telex/VNI ra chữ có dấu.
    fn sync_capture(&mut self) {
        let want = self.text_focus && self.panels.open_kind() == Some(PanelKind::Network) && self.panels.typing();
        if want == self.capturing {
            return;
        }
        self.capturing = want;
        if let Some(chord) = &self.chord {
            chord.set_text_capture(want.then(|| self.island.hwnd()));
        }
    }

    /// Cho island lọt vào ảnh chụp trở lại, ở lần rê/mở kế tiếp sau khi lớp chụp đã đóng băng màn hình (vài giây).
    fn end_capture(&mut self, now: bool) {
        if self.capture_hidden.is_some_and(|t| now || t.elapsed() > std::time::Duration::from_secs(3)) {
            self.capture_hidden = None;
            windypill_platform::screenshot::exclude_from_capture(self.island.hwnd(), false);
        }
    }

    /// Đóng bảng, ẩn hẳn island, chụp mọi màn hình rồi chạy `tool` (lớp phủ) trên ảnh; xong thì island hiện lại.
    /// Chỉ loại khỏi ảnh là không đủ: lớp phủ chạy vòng lặp riêng nên dashboard không kịp thu và còn đè lên chữ.
    /// `None`: không chụp được.
    fn on_frozen_screen<T>(&mut self, tool: impl FnOnce(&Frame) -> T) -> Option<T> {
        self.panels.dismiss(&mut self.island);
        // Người dùng đang ẩn island (Alt+`) thì không hiện nó lên sau đó.
        let shown = self.island.is_visible();
        if shown {
            self.island.show(false);
        }
        // Hai nhịp compositor để cửa sổ vừa ẩn biến khỏi màn hình trước khi chụp.
        unsafe {
            let _ = DwmFlush();
            let _ = DwmFlush();
        }
        let result = capture_virtual_screen().map(|frame| tool(&frame));
        if shown {
            self.island.show(true);
        }
        result
    }

    /// Trích chữ: khoanh vùng trên ảnh đứng hình, đọc ở luồng phụ (`TAG_OCR`).
    fn extract_text(&mut self) {
        if self.ocr_busy || overlay::is_open() {
            return;
        }
        if !ocr::available() {
            windypill_platform::toast::show("Image to text", "Thiếu bộ OCR");
            return;
        }
        let Some(cut) = self.on_frozen_screen(|frame| overlay::select_region(frame).and_then(|r| frame.crop(r))) else {
            windypill_platform::toast::show("Image to text", "Không đọc được");
            return;
        };
        trim_working_set();
        let Some((bgra, w, h)) = cut else { return };
        self.ocr_busy = true;
        run_in_background(self.island.hwnd().0 as isize, TAG_OCR, move || ocr::recognize(&prepare_for_ocr(&bgra, w, h)));
    }

    fn text_extracted(&mut self, result: std::result::Result<Option<String>, OcrError>) {
        self.ocr_busy = false;
        let message = match result {
            // Chữ đọc được vào cửa sổ soạn chữ để xem / sửa / copy; clipboard giữ nguyên.
            Ok(Some(text)) => (!editor::show("Image to text", &text)).then_some("Không đọc được"),
            Ok(None) => Some("Không thấy chữ"),
            Err(OcrError::Missing) => Some("Thiếu bộ OCR"),
            Err(OcrError::Timeout | OcrError::Failed) => Some("Không đọc được"),
        };
        if let Some(message) = message {
            windypill_platform::toast::show("Image to text", message);
        }
        trim_working_set();
    }

    /// Lấy màu một điểm: nhớ vào lịch sử và copy mã HEX.
    fn pick_screen_color(&mut self) {
        if overlay::is_open() {
            return;
        }
        let Some(color) = self.on_frozen_screen(overlay::pick_color) else {
            windypill_platform::toast::show("Lấy màu", "Không đọc được");
            return;
        };
        trim_working_set();
        let Some(color) = color else { return };
        self.colors.push(color);
        let hex = color.hex();
        let message = if plain_text::set(&hex) { format!("Đã copy {hex}") } else { "Không copy được".to_owned() };
        windypill_platform::toast::show("Lấy màu", &message);
    }

    /// Thước đo: đo trên ảnh đứng hình, copy `W x H` và báo bằng toast.
    fn measure_screen(&mut self) {
        if overlay::is_open() {
            return;
        }
        let Some(size) = self.on_frozen_screen(overlay::measure) else {
            windypill_platform::toast::show("Thước đo", "Không đọc được");
            return;
        };
        trim_working_set();
        let Some((w, h)) = size else { return };
        let message = if plain_text::set(&ruler::clipboard_text(w, h)) { format!("Đã copy {}", ruler::label(w, h)) } else { "Không copy được".to_owned() };
        windypill_platform::toast::show("Thước đo", &message);
    }

    /// Bật / tắt tự động ẩn (menu và Win+`).
    fn toggle_auto_hide(&mut self) {
        self.look.auto_hide = !self.look.auto_hide;
        log_line(&format!("auto_hide={}", self.look.auto_hide));
        // Lỗi ghi đã được log; vẫn áp cho phiên này.
        let _ = save_appearance(&self.look);
        self.island.set_auto_hide(self.look.auto_hide);
    }

    /// Phím tắt Alt+` (và mục "Ẩn" của menu): bật/tắt island.
    fn toggle_visible(&mut self) {
        self.user_visible = !self.user_visible;
        log_line(&format!("hotkey user_visible={} fullscreen={}", self.user_visible, self.fullscreen));
        if self.user_visible {
            self.register_appbar();
            self.island.show(true);
        } else {
            // Người dùng có thể ẩn nhầm: báo cách hiện lại.
            windypill_platform::toast::show("WindyPill đã ẩn", "Alt+` hoặc Alt+Space để hiện lại");
            self.end_tray_menu();
            self.island.show(false);
            if let Some(bar) = &mut self.appbar {
                bar.unregister();
            }
            self.appbar = None;
        }
    }

    /// Chuột phải lên icon khay sắp chuyển cho app: app thường mở menu của nó — island coi như đang tương tác
    /// tới khi menu đó đóng, foreground sang app khác, hoặc chuột quay lại island.
    fn begin_tray_menu(&mut self, id: u64) {
        let owner = self.tray.snapshot().iter().find(|e| e.icon.id == id).map(|e| e.icon.data.owner_hwnd);
        let pid = owner.map_or(0, |o| owner_pid(HWND(o as i32 as isize as *mut _)));
        // Bỏ watch cũ trước khi đặt cái mới.
        self.tray_menu_watch = None;
        if pid == 0 {
            self.island.set_tray_menu_open(false);
            return;
        }
        self.tray_menu_watch = watch_tray_menu(pid, Box::new(|| push(Ev::TrayMenuEnded)));
        self.island.set_tray_menu_open(self.tray_menu_watch.is_some());
    }

    fn end_tray_menu(&mut self) {
        self.tray_menu_watch = None;
        self.island.set_tray_menu_open(false);
    }

    /// Menu chuột phải của island; chờ tới khi menu đóng rồi làm theo lệnh đã chọn.
    fn context_menu(&mut self, x: i32, y: i32) {
        let state = MenuState { auto_hide: self.look.auto_hide, quick_customize: true, footer: self.footer };
        self.island.set_menu_open(true);
        let cmd = show_island_menu(self.island.hwnd(), x, y, state);
        // Hỏi lại trước khi thoát; giữ viên thuốc như lúc menu mở. Chỉ đường menu mới hỏi.
        let cmd = match cmd {
            Some(MenuCmd::Quit) => windypill_platform::confirm::ask("Thoát WindyPill?", "Taskbar Windows sẽ hiện lại.", "Thoát")
                .then_some(MenuCmd::Quit),
            other => other,
        };
        self.island.set_menu_open(false);
        match cmd {
            Some(MenuCmd::TaskManager) => open_task_manager(),
            Some(MenuCmd::AutoHide) => self.toggle_auto_hide(),
            Some(MenuCmd::HideIsland) => self.toggle_visible(),
            Some(MenuCmd::Quit) => {
                // Cùng đường với event Quit: thoát vòng lặp, dọn AppBar/island/khay, guard trả taskbar.
                log_line("menu_quit");
                unsafe { PostQuitMessage(0) };
            }
            Some(MenuCmd::QuickCustomize) => self.open_customize(),
            Some(MenuCmd::Tray) => self.open_dashboard(false, true),
            // Mục mờ (chưa có): không bao giờ được chọn.
            None => {}
        }
    }

    /// Lệnh giao diện của bảng (Tuỳ chỉnh nhanh): xem trước chỉ đổi island; lưu ghi registry và thành giao diện
    /// đã lưu (`look`). `auto_hide` luôn lấy từ `look` (menu giữ nó), để bảng không ghi đè lựa chọn của menu.
    fn apply_panel_actions(&mut self) {
        // Lệnh có thể sinh thêm lệnh (menu → lựa chọn → model phát tiếp): làm tới khi hết.
        loop {
            let actions = self.panels.take_actions();
            if actions.is_empty() {
                break;
            }
            for a in actions {
                self.apply_action(a);
            }
        }
    }

    fn apply_action(&mut self, a: Action) {
        {
            let hwnd = self.island.hwnd().0 as isize;
            match a {
                Action::PreviewAppearance(a) => {
                    let a = Appearance { auto_hide: self.look.auto_hide, ..a };
                    self.island.set_appearance(&a);
                }
                Action::SaveAppearance(a) => {
                    self.look = Appearance { auto_hide: self.look.auto_hide, ..a }.clamped();
                    log_line(&format!("customize_save {:?}", self.look));
                    // Lỗi ghi đã được log; vẫn áp cho phiên này.
                    let _ = save_appearance(&self.look);
                    self.island.set_appearance(&self.look);
                }
                Action::SetVolume(level) => match self.write_master(level) {
                    Ok(()) => {
                        let muted = self.volume.is_some_and(|(_, m)| m);
                        self.set_volume_icon(level, muted);
                    }
                    Err(e) => log_line(&format!("volume_set_failed {e}")),
                },
                Action::SetMute(muted) => match self.write_mute(muted) {
                    Ok(()) => {
                        let level = self.volume.map_or(0.0, |(l, _)| l);
                        self.set_volume_icon(level, muted);
                    }
                    Err(e) => log_line(&format!("volume_mute_failed {e}")),
                },
                Action::SetDefaultOutput(id) => {
                    // IPolicyConfig gọi dịch vụ âm thanh (có thể vài chục ms): luồng phụ. Thành công thì theo dõi
                    // thiết bị báo đổi loa → bảng tải lại; lỗi → model ẩn phần chọn loa.
                    log_line("volume_switch_output");
                    // Tag gắn thế hệ của model: kết quả muộn không tới bảng đã mở lại/tải lại.
                    let tag = self.panels.tag(volume::TAG_SWITCH);
                    run_in_background(self.island.hwnd().0 as isize, tag, move || {
                        audio::set_default_output(&id).map_err(|e| e.to_string())
                    });
                }
                Action::SetBrightness(percent) => {
                    if let Err(e) = windypill_platform::brightness::set(percent) {
                        log_line(&format!("brightness_set_failed {e}"));
                    }
                }
                Action::SwitchDevice(id) => {
                    // Gọi dịch vụ âm thanh ở luồng phụ, rồi đọc lại để ô hiện đúng điều Windows nhận.
                    log_line("audio_switch_device");
                    run_in_background(hwnd, self.panels.tag(dash::TAG_FILL), move || {
                        if let Err(e) = audio::set_default_output(&id) {
                            windypill_core::log::line(&format!("audio_switch_failed {e}"));
                        }
                        dashboard::read_fill()
                    });
                }
                Action::Screenshot => {
                    windypill_platform::screenshot::exclude_from_capture(self.island.hwnd(), true);
                    self.capture_hidden = Some(std::time::Instant::now());
                    if !windypill_platform::screenshot::open_snip() {
                        self.end_capture(true);
                        windypill_platform::toast::show("Chụp màn hình", "Không mở được công cụ chụp");
                    }
                }
                Action::Ocr => self.extract_text(),
                Action::PickColor => self.pick_screen_color(),
                Action::Ruler => self.measure_screen(),
                Action::CopyColor(code) => {
                    let message = if plain_text::set(&code) { "Đã copy" } else { "Không copy được" };
                    windypill_platform::toast::show("Lấy màu", message);
                }
                Action::CopyResult(value) => {
                    let message = if plain_text::set(&value) { "Đã copy" } else { "Không copy được" };
                    windypill_platform::toast::show("Máy tính", message);
                }
                Action::SetAppVolume { app, level } => {
                    if let Err(e) = windypill_platform::app_volume::set_level(&app, level) {
                        log_line(&format!("app_volume_set_failed {e}"));
                    }
                }
                Action::SetAppMute { app, muted } => {
                    if let Err(e) = windypill_platform::app_volume::set_mute(&app, muted) {
                        log_line(&format!("app_volume_mute_failed {e}"));
                    }
                }
                Action::SetPowerMode(mode) => {
                    // Gọi dịch vụ nguồn: luồng phụ. Đọc lại chế độ sau khi đặt để bảng hiện đúng điều Windows nhận.
                    log_line(&format!("power_set_mode {mode:?}"));
                    let tag = self.panels.tag(battery::TAG_MODE);
                    run_in_background(self.island.hwnd().0 as isize, tag, move || {
                        if let Err(e) = power::set_power_mode(mode) {
                            windypill_core::log::line(&format!("power_set_mode_failed {mode:?} {e}"));
                        }
                        power::power_mode()
                    });
                }
                Action::SaveFooter(on) => {
                    self.footer = on;
                    if let Err(e) = save_footer(on) {
                        log_line(&format!("footer_save_failed {e}"));
                    }
                }
                Action::Media(cmd) => {
                    use windypill_core::module::MediaCmd;
                    if matches!(cmd, MediaCmd::Next | MediaCmd::Prev) {
                        // Bài đổi sau một nhịp: đọc lại trạng thái để trang Nhạc hiện đúng bài mới.
                        run_in_background(hwnd, self.panels.tag(dash::TAG_FILL), move || {
                            if !windypill_platform::media::send(cmd) {
                                windypill_core::log::line("media_cmd_failed");
                                post_to(hwnd, TAG_DONE, ("media_cmd", false));
                            }
                            std::thread::sleep(std::time::Duration::from_millis(450));
                            dashboard::read_fill()
                        });
                    } else {
                        run_in_background(hwnd, TAG_DONE, move || ("media_cmd", windypill_platform::media::send(cmd)));
                    }
                }
                Action::ScrollPanel(dir) => self.island.scroll_panel(dir),
                Action::ReadFill => {
                    run_in_background(hwnd, self.panels.tag(dash::TAG_FILL), dashboard::read_fill);
                }
                Action::SavePrefs(p) => {
                    if let Err(e) = save_prefs(&p) {
                        log_line(&format!("prefs_save_failed {e}"));
                    }
                    let clock_changed = p.clock_date != self.prefs.clock_date;
                    self.prefs = p;
                    if clock_changed {
                        self.update_clock();
                    }
                }
                Action::SetTimer(minutes) => self.set_user_timer(minutes),
                Action::ScheduleShutdown(minutes) => {
                    schedule_shutdown(minutes);
                    self.sync_shutdown();
                }
                Action::SetAwake(on) => {
                    if !windypill_platform::awake::set(on) {
                        log_line("awake_failed");
                    }
                }
                Action::TransformClipboard(case) => match plain_text::get() {
                    Some(text) => {
                        if !editor::show("Text Transform", &case.apply(&to_lf(&text))) {
                            windypill_platform::toast::show("Text Transform", "Không mở được cửa sổ soạn chữ");
                        }
                    }
                    None => windypill_platform::toast::show("Text Transform", "Clipboard không có chữ"),
                },
                Action::SetMic(m) => {
                    run_in_background(hwnd, TAG_DONE, move || ("mic_mute", audio::set_mic_mute(m).is_ok()));
                }
                Action::SaveUsage(text) => {
                    if let Err(e) = windypill_platform::usage_file::save(&text) {
                        log_line(&format!("usage_save_failed {e}"));
                    }
                }
                Action::SaveModules(layout) => {
                    if let Err(e) = save_modules(&layout) {
                        log_line(&format!("modules_save_failed {e}"));
                    }
                    self.modules = layout;
                }
                Action::OpenCustomize => self.open_customize(),
                Action::OpenDashboard => {
                    if self.panels.open_kind() != Some(PanelKind::Dashboard) {
                        // Về đúng trang hoặc nhóm đã mở bảng này.
                        let at = self.panels.return_place().unwrap_or(dash::Place { page: dash::PageKind::Tiles, group: None });
                        self.open_dashboard_at(false, DashStart::At(at));
                    }
                }
                Action::OpenPanel(PanelKind::Shelf) => {
                    let items = self.shelf_items();
                    // File đã mất hiện mờ lần này, lần mở sau biến mất.
                    self.shelf.retain(|p| std::path::Path::new(p).exists());
                    self.panels.open_with_back(
                        move || Box::new(windypill_core::panel::shelf::ShelfModel::new(items.clone())),
                        &mut self.island,
                    );
                }
                Action::ShelfRemove(path) => self.shelf.retain(|p| !p.eq_ignore_ascii_case(&path)),
                Action::ShelfClear => self.shelf.clear(),
                Action::OpenPanel(PanelKind::MediaDl) => {
                    let model = self.media_model();
                    self.panels.open_with_back(move || Box::new(model), &mut self.island);
                }
                Action::MediaDownload { url, audio } => self.media_start(url, audio),
                Action::MediaCancel => windypill_platform::media_dl::cancel(),
                Action::OpenPanel(PanelKind::Downloads) => {
                    let (folder, files) = windypill_platform::downloads::read();
                    self.panels.open_with_back(move || Box::new(DownloadsModel::new(folder.clone(), files.clone())), &mut self.island);
                }
                Action::CalibrateAi(five, week) => {
                    let tag = self.panels.tag(windypill_core::panel::ai::TAG_AI);
                    run_in_background(hwnd, tag, move || windypill_platform::claude_logs::calibrate(five, week));
                }
                Action::LoadAi => {
                    let tag = self.panels.tag(windypill_core::panel::ai::TAG_AI);
                    run_in_background(hwnd, tag, windypill_platform::claude_logs::snapshot);
                }
                Action::OpenPanel(PanelKind::Bookmarks) => {
                    let (text, file) = (bookmarks_file::load(), bookmarks_file::path_text());
                    self.panels.open_with_back(move || Box::new(BookmarksModel::new(text, file)), &mut self.island);
                }
                Action::SaveBookmarks(text) => {
                    if let Err(e) = bookmarks_file::save(&text) {
                        log_line(&format!("bookmarks_save_failed {e}"));
                    }
                }
                Action::LoadClaudeContext(project) => {
                    let tag = self.panels.tag(windypill_core::panel::ai::TAG_CONTEXT);
                    run_in_background(hwnd, tag, move || windypill_platform::claude_logs::context(&project));
                }
                Action::BookmarkFromClipboard => {
                    let tag = self.panels.tag(windypill_core::panel::bookmarks::TAG_CLIPBOARD);
                    self.panels.posted(tag, Box::new(windypill_platform::plain_text::get()), &mut self.island);
                }
                Action::OpenPanel(PanelKind::Stopwatch) => {
                    let (watch, now) = (self.stopwatch.clone(), now_ms());
                    self.panels.open_with_back(move || Box::new(StopwatchModel::new(watch, now)), &mut self.island);
                }
                Action::Stopwatch(cmd) => {
                    let now = now_ms();
                    self.stopwatch.apply(cmd, now);
                    self.sync_pill_clock();
                    let tag = self.panels.tag(windypill_core::panel::stopwatch::TAG_STATE);
                    self.panels.posted(tag, Box::new((self.stopwatch.clone(), now)), &mut self.island);
                }
                Action::OpenPanel(PanelKind::Recorder) => {
                    self.rec.folder = recorder::folder().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned());
                    let (state, now) = (self.rec.clone(), now_ms());
                    self.panels.open_with_back(move || Box::new(RecorderModel::new(state, now)), &mut self.island);
                }
                Action::Record(on) => self.record(false, on),
                Action::OpenPanel(PanelKind::ScreenRecorder) => {
                    self.screen_rec.folder = screen_recorder::folder().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned());
                    let (state, now) = (self.screen_rec.clone(), now_ms());
                    self.panels.open_with_back(move || Box::new(RecorderModel::screen(state, now)), &mut self.island);
                }
                Action::RecordScreen(on) => self.record(true, on),
                Action::OpenPanel(PanelKind::ClipHistory) => {
                    self.panels.open_with_back(|| Box::new(windypill_core::panel::cliphist::ClipHistoryModel::new()), &mut self.island);
                    let tag = self.panels.tag(windypill_core::panel::cliphist::TAG_ITEMS);
                    run_in_background(hwnd, tag, windypill_platform::clip_history::read);
                }
                Action::CopyClip(text) => {
                    let message = if plain_text::set(&text) { "Đã copy" } else { "Không copy được" };
                    windypill_platform::toast::show("Clipboard", message);
                }
                Action::OpenPanel(PanelKind::Resize) => {
                    let files = windypill_platform::image_resize::clipboard_files();
                    let image = windypill_platform::image_io::clipboard_image_size();
                    self.panels.open_with_back(move || Box::new(ResizeModel::new(files).with_image(image)), &mut self.island);
                }
                Action::EditImage(source) => edit::open(source.as_deref()),
                Action::PickImages => {
                    // Hộp thoại chạy ở tiến trình con (app chính không phải nạp shell của hộp thoại).
                    if let Some(child) = edit::start_pick() {
                        run_in_background(hwnd, TAG_PICKED, move || edit::picked(child));
                    }
                }
                Action::ResizeImages { files, size } => {
                    let tag = self.panels.tag(windypill_core::panel::resize::TAG_DONE);
                    run_in_background(hwnd, tag, move || windypill_platform::image_resize::resize(&files, size));
                }
                Action::OpenPanel(PanelKind::Calendar) => {
                    let t = unsafe { GetLocalTime() };
                    let (y, m, d) = (i32::from(t.wYear), t.wMonth as u8, t.wDay as u8);
                    self.panels.open_with_back(move || Box::new(CalendarModel::new(y, m, d)), &mut self.island);
                }
                Action::OpenPanel(PanelKind::Colors) => {
                    let history = self.colors.clone();
                    self.panels.open_with_back(move || Box::new(ColorsModel::new(history.items())), &mut self.island);
                }
                Action::OpenPanel(kind) => match sys_panel_of(kind) {
                    Some(p) => self.panels.open_sys_with_back(p, &mut self.island),
                    None => log_line(&format!("open_panel_unsupported {kind:?}")),
                },
                Action::Switch(cmd) => self.switch_window(cmd),
                Action::ShowThumbs(wids) => {
                    let key = self
                        .list
                        .apps()
                        .iter()
                        .find(|a| wids.first().is_some_and(|w| a.windows.iter().any(|v| v.wid == *w)))
                        .map(|a| icon_key(&a.app_key));
                    self.island.set_thumb_icon(key);
                    self.island.show_thumbs(&wids);
                }
                Action::HideThumbs => self.island.hide_thumbs(),
                Action::CloseWindow(wid) => {
                    if !windows_watch::close_window(wid) {
                        log_line(&format!("close_window_failed wid={wid:#x}"));
                    }
                }
                Action::LoadNotifications => {
                    run_in_background(hwnd, self.panels.tag(dash::TAG_NOTIFS), windypill_platform::notifications::read);
                }
                Action::DismissNotification(id) => {
                    windypill_platform::notifications::dismiss(id);
                    self.notifs.retain(|n| n.id != id);
                    self.recompute_badges();
                }
                Action::LoadApps => {
                    run_in_background(hwnd, self.panels.tag(dash::TAG_APPS), installed_apps);
                }
                Action::SearchFiles { seq, query } => {
                    self.files_pending = Some((seq, query));
                    unsafe { SetTimer(Some(self.island.hwnd()), FILES_TIMER, FILES_MS, None) };
                }
                Action::Launch(launch) => {
                    allow_foreground_for_launch();
                    run_in_background(hwnd, TAG_DONE, move || ("launch_app", launch_app(&launch).is_ok()));
                }
                Action::OpenPath { path, reveal } => {
                    allow_foreground_for_launch();
                    run_in_background(hwnd, TAG_DONE, move || ("open_path", open_path(&path, reveal)));
                }
                Action::OpenUrl(url) => {
                    allow_foreground_for_launch();
                    run_in_background(hwnd, TAG_DONE, move || ("open_url", open_url(&url)));
                }
                Action::Quick(cmd) => {
                    run_in_background(hwnd, self.panels.tag(dash::TAG_QUICK), move || {
                        if dashboard::run_quick(cmd) {
                            Ok(())
                        } else {
                            Err("quick command failed".to_owned())
                        }
                    });
                }
                Action::SaveBoard(board) => {
                    if let Err(e) = windypill_platform::save_board(&board) {
                        log_line(&format!("board_save_failed {e}"));
                    }
                    self.board = board;
                }
                Action::GroupMenu => {
                    let (x, y) = cursor_pos();
                    self.island.set_menu_open(true);
                    let cmd = windypill_platform::show_group_menu(self.island.hwnd(), x, y);
                    self.island.set_menu_open(false);
                    if let Some(cmd) = cmd {
                        self.panels.input(PanelInput::GroupMenuPick(cmd), &mut self.island);
                    }
                }
                Action::BoardMenu => {
                    let (x, y) = cursor_pos();
                    self.island.set_menu_open(true);
                    let cmd = show_board_menu(self.island.hwnd(), x, y);
                    self.island.set_menu_open(false);
                    if let Some(cmd) = cmd {
                        self.panels.input(PanelInput::GroupMenuPick(cmd), &mut self.island);
                    }
                }
                Action::TileMenu { groups, member, .. } => {
                    let (x, y) = cursor_pos();
                    self.island.set_menu_open(true);
                    let cmd = show_tile_menu(self.island.hwnd(), x, y, &groups, member);
                    self.island.set_menu_open(false);
                    if let Some(cmd) = cmd {
                        self.panels.input(PanelInput::TileMenuPick(cmd), &mut self.island);
                    }
                }
                Action::AppMenu { app_key } => self.app_menu(app_key),
                Action::PowerMenu => {
                    let (x, y) = cursor_pos();
                    self.island.set_menu_open(true);
                    let cmd = show_power_menu(self.island.hwnd(), x, y);
                    self.island.set_menu_open(false);
                    if let Some(cmd) = cmd {
                        self.panels.dismiss(&mut self.island);
                        // `SetSuspendState` chặn tới khi máy thức dậy: luồng phụ.
                        run_in_background(hwnd, TAG_DONE, move || ("run_power", run_power(cmd).is_ok()));
                    }
                }
                Action::SwitchLanguage => {
                    self.panels.dismiss(&mut self.island);
                    switch_language();
                }
                Action::OpenStart => {
                    // Start lấy foreground: dashboard đóng trước, rồi gửi phím Win.
                    self.panels.dismiss(&mut self.island);
                    open_start();
                }
                other => log_line(&format!("panel_action_unhandled {other:?}")),
            }
        }
    }

    /// Chuột trái / thumbnail: đưa cửa sổ lên hoặc thu nhỏ, cập nhật cờ thu nhỏ của danh sách ngay (shell hook không
    /// báo thu nhỏ).
    fn switch_window(&mut self, cmd: SwitchCmd) {
        if !windows_watch::switch(cmd) {
            log_line(&format!("switch_not_applied {cmd:?}"));
        }
        let (wid, minimized) = match cmd {
            SwitchCmd::Minimize(w) => (w, true),
            SwitchCmd::Activate(w) => (w, false),
        };
        self.list.apply(WinEvent::Minimized(wid, minimized));
        self.windows_dirty = true;
    }

    /// Mở bảng Tuỳ chỉnh nhanh (đang mở thì để nguyên, không đóng như bấm lại icon). Mở từ idle: island giãn thẳng
    /// ra bảng.
    fn open_customize(&mut self) {
        let from_dashboard = self.panels.open_kind() == Some(PanelKind::Dashboard);
        if self.panels.open_kind() != Some(PanelKind::Customize) {
            let (saved, footer, prefs) = (self.look, self.footer, self.prefs.clone());
            let make = move || -> Box<dyn windypill_core::panel::PanelModel> {
                Box::new(CustomizeModel::new(saved).with_footer(footer).with_prefs(prefs))
            };
            if from_dashboard {
                // Settings mở từ dashboard: có `← Dashboard`, Esc quay về.
                self.panels.open_with_back(make, &mut self.island);
            } else {
                self.panels.toggle_with(PanelKind::Customize, make, &mut self.island);
            }
        }
    }

    /// Bấm thân viên thuốc / hàng 1 (`focus_search = false`) hoặc Alt+Space (`true`): đang mở dashboard thì đóng,
    /// không thì mở ở trang 1.
    fn toggle_dashboard(&mut self, focus_search: bool) {
        if self.panels.open_kind() == Some(PanelKind::Dashboard) {
            if focus_search {
                self.panels.dismiss(&mut self.island);
            } else {
                self.panels.toggle_with(PanelKind::Dashboard, || unreachable!("dashboard is open"), &mut self.island);
            }
            return;
        }
        self.open_dashboard(focus_search, false);
    }

    /// Alt+Shift+Space / vuốt trên đồng hồ: vào thẳng trang Tiện ích. `hotkey`: bấm lại khi đang ở đó thì thu.
    fn show_tools(&mut self, hotkey: bool) {
        if self.panels.open_kind() != Some(PanelKind::Dashboard) {
            self.open_dashboard(hotkey, false);
        } else if hotkey && windypill_core::panel::widgets::shows_tools(&self.panels.current_rows()) {
            self.panels.dismiss(&mut self.island);
            return;
        }
        if self.panels.open_kind() == Some(PanelKind::Dashboard) {
            self.panels.input(PanelInput::ShowTools, &mut self.island);
        }
    }

    /// Mở dashboard (thay bảng đang mở nếu có). `tray`: mở thẳng màn `App chạy nền`.
    fn open_dashboard(&mut self, focus_search: bool, tray: bool) {
        self.open_dashboard_at(focus_search, if tray { DashStart::Tray } else { DashStart::First });
    }

    fn open_dashboard_at(&mut self, focus_search: bool, start: DashStart) {
        self.end_capture(false);
        // Island đang bị ẩn: Alt+Space hiện lại (phím người dùng quen nhất), rồi mở dashboard như thường.
        if !self.user_visible {
            self.toggle_visible();
        }
        // Toàn màn hình và island đang là vạch: không chen ngang. Người dùng đã rê cho viên thuốc hiện ra thì mở như thường.
        if self.fullscreen && self.island.state() == windypill_core::geometry::PillState::Line {
            log_line("dashboard_skipped fullscreen");
            return;
        }
        // Đang mở (vd. mục `App chạy nền` của menu chuột phải): đóng rồi dựng lại ở màn mới; `toggle_with` sẽ đóng.
        if self.panels.open_kind() == Some(PanelKind::Dashboard) {
            self.panels.dismiss(&mut self.island);
        }
        // Mỗi lần mở thử lại Alt+Space nếu lần trước hỏng; vẫn hỏng thì dashboard hiện lỗi đếm ngược.
        if !self.hotkey_ok {
            self.hotkey_ok = register_dashboard_hotkey(self.island.hwnd());
        }
        let hotkey_failed = !self.hotkey_ok;
        // Cửa sổ của desktop ảo khác (bị cloak) hay đã chết: liệt kê lại (kết quả về sau, model nhận `Windows`).
        self.purge_stale_windows(false);
        // Cờ thu nhỏ có thể cũ (shell hook không báo thu nhỏ): đọc lại một lượt khi mở.
        self.refresh_minimized();
        let (snapshot, layout, apps, footer) =
            (windypill_core::module::SysSnapshot { shutdown_at: pending_shutdown_clock(), stopwatch_on: self.stopwatch.running(), recording: self.rec.since.is_some(), screen_recording: self.screen_rec.since.is_some(), shelf_count: self.shelf.len(), mediadl_on: matches!(self.media, windypill_core::panel::mediadl::DlState::Running(_)), ..dashboard::initial_snapshot(self.bt_present, self.user_timer) }, self.modules.clone(), self.list.apps(), self.footer);
        let page_order = self.prefs.page_order.clone();
        self.hover_pending = None;
        self.hover_sent = None;
        let board = self.board.clone();
        self.panels.toggle_with(
            PanelKind::Dashboard,
            move || {
                let usage = windypill_core::usage::Usage::parse(&windypill_platform::usage_file::load());
                let m = DashboardModel::new(snapshot, layout, apps, footer, focus_search, hotkey_failed)
                    .with_usage(usage)
                    .with_bookmarks(windypill_core::panel::bookmarks::parse(&bookmarks_file::load().unwrap_or_default()))
                    .with_board(board).with_page_order(&page_order);
                Box::new(match start {
                    DashStart::First => m,
                    DashStart::Tray => m.start_on_tray(),
                    DashStart::At(at) => m.start_at(at),
                })
            },
            &mut self.island,
        );
        // Phần trạng thái còn thiếu đọc ở luồng phụ; kết quả gắn thế hệ model nên bị bỏ nếu đóng / mở lại.
        run_in_background(self.island.hwnd().0 as isize, self.panels.tag(dash::TAG_FILL), dashboard::read_fill);
        if let DashStart::At(at) = start {
            self.panels.run_now(at.load(), &mut self.island);
        }
    }

    /// Đọc lại cờ thu nhỏ của mọi cửa sổ trong danh sách (`IsIconic`: rẻ, không gửi message cho cửa sổ đích).
    fn refresh_minimized(&mut self) {
        let wids: Vec<Wid> = self.list.windows().into_iter().map(|w| w.0).collect();
        for wid in wids {
            let iconic = unsafe { IsIconic(HWND(wid as *mut _)) }.as_bool();
            self.list.apply(WinEvent::Minimized(wid, iconic));
        }
    }

    /// Liệt kê lại cửa sổ ở luồng phụ (`win_info` chặn IO + COM); kết quả về `TAG_SEED`.
    fn start_seed(&mut self) {
        if self.seeding {
            self.reseed_again = true;
            return;
        }
        self.seeding = true;
        self.last_seed = Some(std::time::Instant::now());
        run_in_background(self.island.hwnd().0 as isize, TAG_SEED, windows_watch::enum_switchable);
    }

    /// Có cửa sổ trong danh sách không còn "chuyển được" (cloak sau khi đổi desktop ảo, mất tiêu đề, đã đóng)? Thì
    /// liệt kê lại để bỏ chúng. Rẻ (cờ cửa sổ, không IO), không gửi message tới cửa sổ đích.
    fn purge_stale_windows(&mut self, throttle: bool) {
        if !self.seeded_once {
            return;
        }
        let flags: Vec<_> = self
            .list
            .windows()
            .into_iter()
            .map(|(w, _, _)| {
                let h = HWND(w as *mut _);
                (unsafe { IsWindow(Some(h)) }.as_bool(), windows_watch::switch_flags(h))
            })
            .collect();
        if has_stale(&flags)
            && (!throttle || self.last_seed.is_none_or(|t| t.elapsed().as_millis() >= RESEED_MIN_MS))
        {
            self.start_seed();
        }
    }

    /// Kết quả liệt kê: đặt lại danh sách, báo `seeded` để shell hook không báo trùng, rồi cờ thu nhỏ và cửa sổ
    /// đang active (Seed xoá active).
    fn apply_seed(&mut self, list: Vec<WinInfo>) {
        // Cửa sổ đóng trong lúc luồng phụ liệt kê thì bỏ.
        let list: Vec<WinInfo> = list.into_iter().filter(|i| unsafe { IsWindow(Some(HWND(i.wid as *mut _))) }.as_bool()).collect();
        if let Some(w) = &self.watch {
            w.seeded(&list);
        }
        let wids: Vec<Wid> = list.iter().map(|i| i.wid).collect();
        self.list.apply(WinEvent::Seed(list));
        for wid in wids {
            let iconic = unsafe { IsIconic(HWND(wid as *mut _)) }.as_bool();
            self.list.apply(WinEvent::Minimized(wid, iconic));
        }
        let active = windows_watch::active_window();
        self.list.apply(WinEvent::Activated(active));
        self.seeded_once = true;
        self.windows_dirty = true;
        log_line(&format!("windows_seeded n={}", self.list.windows().len()));
    }

    /// Một sự kiện cửa sổ từ shell hook.
    fn window_event(&mut self, e: WinEvent) {
        let mut reseed = false;
        let mut active = None;
        if let WinEvent::Activated(Some(w)) = &e {
            active = Some(*w);
            // Cửa sổ lạ nhận focus (đổi desktop ảo, cửa sổ hiện muộn không bắt được): liệt kê lại.
            reseed = !self.list.windows().iter().any(|(x, _, _)| x == w);
        }
        self.list.apply(e);
        if let Some(w) = active {
            let iconic = unsafe { IsIconic(HWND(w as *mut _)) }.as_bool();
            self.list.apply(WinEvent::Minimized(w, iconic));
        }
        if reseed && self.seeded_once && self.last_seed.is_none_or(|t| t.elapsed().as_millis() >= RESEED_MIN_MS) {
            self.start_seed();
        }
        // Đổi desktop ảo: cửa sổ mới tới dạng `Created` rồi `Activated` nên nhánh trên không chạy; kiểm cờ cả danh sách.
        if active.is_some() && !reseed {
            self.purge_stale_windows(true);
        }
        self.windows_dirty = true;
    }

    /// Danh sách đổi: dashboard đang mở nhận bản mới (một lần cho nhiều sự kiện).
    fn flush_windows(&mut self) {
        if !std::mem::take(&mut self.windows_dirty) {
            return;
        }
        if self.panels.open_kind() == Some(PanelKind::Dashboard) {
            let apps = self.list.apps();
            self.panels.input(PanelInput::Windows(apps), &mut self.island);
        }
        if !self.notifs.is_empty() || !self.badge_keys.is_empty() {
            self.recompute_badges();
        } else {
            self.refresh_apps_cluster();
        }
    }

    /// Cụm icon trái hàng 1: mọi app đang mở, mỗi app kèm số thông báo; nạp icon rồi báo island.
    fn refresh_apps_cluster(&mut self) {
        let mut apps = self.list.apps();
        let keys: Vec<String> = apps.iter().map(|a| a.app_key.clone()).collect();
        // App đang hiện huy hiệu trên viên thuốc idle đứng đầu cụm, cùng thứ tự.
        apps = dash::cluster_order(&keys, &self.badge_keys).into_iter().map(|i| apps[i].clone()).collect();
        self.cluster_keys = apps.iter().map(|a| a.app_key.clone()).collect();
        let items: Vec<(u64, usize)> = apps
            .iter()
            .map(|a| (dash::icon_key(&a.app_key), dash::badge_count(&self.notifs, &a.app_key, &a.app_name)))
            .collect();
        self.sync_icons();
        self.island.set_apps(items);
    }

    /// Bấm icon app ở cụm trái: xoá thông báo của app rồi chuyển tới cửa sổ (như bấm nút taskbar).
    fn activate_app(&mut self, key: &str) {
        let app = self.list.apps().into_iter().find(|a| a.app_key == key);
        let Some(app) = app else { return };
        for id in dash::app_notif_ids(&self.notifs, &app.app_key, &app.app_name) {
            windypill_platform::notifications::dismiss(id);
            self.notifs.retain(|n| n.id != id);
        }
        self.recompute_badges();
        if let Some(w) = app.windows.first().map(|w| w.wid) {
            // Một cửa sổ đang foreground thì bấm lại = thu nhỏ (như `AppList::click`).
            let cmd = if app.windows.len() == 1 && app.active { SwitchCmd::Minimize(w) } else { SwitchCmd::Activate(w) };
            self.switch_window(cmd);
        }
    }

    /// Menu chuột phải của icon app (cụm hàng 1, huy hiệu trên pill, lưới app của dashboard).
    fn app_menu(&mut self, app_key: String) {
        let (x, y) = cursor_pos();
        self.island.set_menu_open(true);
        let cmd = show_app_menu(self.island.hwnd(), x, y);
        self.island.set_menu_open(false);
        let Some(cmd) = cmd else { return };
        // App có thể đã đóng trong lúc menu mở: danh sách cửa sổ rỗng thì không làm gì.
        let wids: Vec<Wid> =
            self.list.apps().into_iter().filter(|a| a.app_key == app_key).flat_map(|a| a.windows.into_iter().map(|w| w.wid)).collect();
        match cmd {
            AppMenuCmd::Activate => {
                if let Some(&w) = wids.first() {
                    self.switch_window(SwitchCmd::Activate(w));
                }
            }
            AppMenuCmd::NewWindow => {
                // COM / shell chặn: luồng phụ. Mở xong thì như "chuyển sang app": đóng dashboard.
                let hwnd = self.island.hwnd().0 as isize;
                run_in_background(hwnd, TAG_DONE, move || ("launch_new", windows_watch::launch_new(&app_key)));
                self.panels.dismiss(&mut self.island);
            }
            AppMenuCmd::Minimize => {
                for wid in wids {
                    self.switch_window(SwitchCmd::Minimize(wid));
                }
            }
            AppMenuCmd::CloseAll => {
                for wid in wids {
                    let _ = windows_watch::close_window(wid);
                }
            }
        }
    }

    /// Mỗi giây khi có đồng hồ trên pill (ghi âm, hẹn giờ, bấm giờ): cập nhật pill, ô và model dashboard (nếu đang mở).
    fn countdown_tick(&mut self) {
        // Đang lưu thì không hỏi: luồng lưu giữ khoá tới khi đóng file.
        if self.rec.since.is_some() && !self.rec.busy && recorder::ended_by_itself() {
            self.record(false, false);
        }
        if self.screen_rec.since.is_some() && !self.screen_rec.busy && screen_recorder::ended_by_itself() {
            self.record(true, false);
        }
        if let Some(deadline) = self.user_deadline {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let secs = (left.as_millis() as u32).div_ceil(1000);
            if let Some(t) = self.user_timer.as_mut() {
                t.remaining_secs = Some(secs);
            }
            if self.panels.open_kind() == Some(PanelKind::Dashboard) {
                let tag = self.panels.tag(dash::TAG_TIMER);
                self.panels.posted(tag, Box::new(Some(secs)), &mut self.island);
            }
            if self.panels.open_kind() == Some(PanelKind::Timer) {
                let tag = self.panels.tag(windypill_core::panel::timer::TAG_STATE);
                self.panels.posted(tag, Box::new(Some(secs)), &mut self.island);
            }
        }
        if self.shutdown_at.is_some() {
            let left = self.shutdown_left();
            if self.panels.open_kind() == Some(PanelKind::Shutdown) {
                let tag = self.panels.tag(windypill_core::panel::shutdown::TAG_STATE);
                self.panels.posted(tag, Box::new(left), &mut self.island);
            }
            if left.is_none() {
                // Tới giờ (hoặc lịch bị huỷ từ ngoài rồi qua mốc): bỏ đồng hồ, dừng timer nếu không còn gì.
                self.shutdown_at = None;
                self.sync_pill_clock();
                return;
            }
        }
        self.paint_pill_clock();
    }

    /// Hẹn giờ xong hoặc huỷ: đếm ngược biến mất (pill còn đồng hồ khác thì hiện nó).
    fn stop_countdown(&mut self) {
        self.user_deadline = None;
        if self.panels.open_kind() == Some(PanelKind::Timer) {
            let tag = self.panels.tag(windypill_core::panel::timer::TAG_STATE);
            self.panels.posted(tag, Box::new(None::<u32>), &mut self.island);
        }
        // Ô Hẹn giờ trên dashboard đang mở cũng về trạng thái tắt.
        if self.panels.open_kind() == Some(PanelKind::Dashboard) {
            let tag = self.panels.tag(dash::TAG_TIMER);
            self.panels.posted(tag, Box::new(None::<u32>), &mut self.island);
        }
        self.sync_pill_clock();
    }

    /// Đọc lại lịch tắt đã lưu (lúc khởi động, sau khi đặt / huỷ) và cập nhật đồng hồ trên pill.
    fn sync_shutdown(&mut self) {
        self.shutdown_at = pending_shutdown_at();
        self.sync_pill_clock();
    }

    /// Số giây tới lúc máy tắt; `None` khi không có lịch.
    fn shutdown_left(&self) -> Option<u32> {
        let left = self.shutdown_at?.saturating_sub(unix_now());
        (left > 0).then(|| u32::try_from(left).unwrap_or(u32::MAX))
    }

    /// Kệ file: bản chụp danh sách cho bảng (kèm file còn tồn tại không).
    fn shelf_items(&self) -> Vec<windypill_core::panel::shelf::ShelfItem> {
        self.shelf
            .iter()
            .map(|p| windypill_core::panel::shelf::ShelfItem { path: p.clone(), exists: std::path::Path::new(p).exists() })
            .collect()
    }

    /// Gửi danh sách mới cho bảng Kệ file đang mở.
    fn post_shelf(&mut self) {
        if self.panels.open_kind() == Some(PanelKind::Shelf) {
            let tag = self.panels.tag(windypill_core::panel::shelf::TAG_ITEMS);
            let items = self.shelf_items();
            self.panels.posted(tag, Box::new(items), &mut self.island);
        }
    }

    /// Kéo một dòng của Kệ file ra app khác (chặn tới khi thả hoặc Esc).
    fn file_drag(&mut self, id: WidgetId) {
        let Some(paths) = self.panels.drag_paths(id) else { return };
        let taken = windypill_platform::file_drop::drag_out(&paths);
        log_line(&format!("shelf_drag_out files={} taken={taken}", paths.len()));
    }

    /// Bảng Tải media theo trạng thái hiện tại; link tự điền khi clipboard đang là URL.
    fn media_model(&self) -> windypill_core::panel::mediadl::MediaDlModel {
        let tools = windypill_platform::media_dl::tools_dir();
        let _ = std::fs::create_dir_all(&tools);
        let ready = windypill_platform::media_dl::ytdlp_path().is_some();
        let url = windypill_platform::plain_text::get();
        windypill_core::panel::mediadl::MediaDlModel::new(ready, &tools.to_string_lossy(), self.media.clone(), url)
    }

    fn post_media(&mut self) {
        if self.panels.open_kind() == Some(PanelKind::MediaDl) {
            let tag = self.panels.tag(windypill_core::panel::mediadl::TAG_STATE);
            let state = self.media.clone();
            self.panels.posted(tag, Box::new(state), &mut self.island);
        }
    }

    fn media_start(&mut self, url: String, audio: bool) {
        let hwnd = self.island.hwnd().0 as isize;
        match windypill_platform::media_dl::start(hwnd, TAG_MEDIADL, &url, audio) {
            Ok(()) => self.media = windypill_core::panel::mediadl::DlState::Running(None),
            Err(why) => {
                log_line(&format!("mediadl_start_failed {why}"));
                self.media = windypill_core::panel::mediadl::DlState::Failed;
                windypill_platform::toast::show("Tải media", why);
            }
        }
        self.paint_pill_clock();
        self.post_media();
    }

    fn media_event(&mut self, e: windypill_platform::media_dl::DlEvent) {
        use windypill_core::panel::mediadl::DlState;
        use windypill_platform::media_dl::DlEvent;
        match e {
            DlEvent::Progress(p) => self.media = DlState::Running(Some(p)),
            DlEvent::Finished { cancelled: true, .. } => self.media = DlState::Idle,
            DlEvent::Finished { ok, path, .. } => {
                self.media = if ok { DlState::Done(path) } else { DlState::Failed };
                windypill_platform::toast::show("Tải media", if ok { "Đã tải" } else { "Tải lỗi" });
            }
        }
        self.paint_pill_clock();
        self.post_media();
    }

    /// Tool đang chạy được hiện trên pill.
    fn pill_tool(&self) -> Option<PillTool> {
        PillTool::pick(
            self.screen_rec.since.is_some(),
            self.rec.since.is_some(),
            self.shutdown_at.is_some(),
            self.user_deadline.is_some(),
            self.stopwatch.running(),
        )
        // Lượt tải media đứng sau các tool đang chạy, trước chip hạn mức AI.
        .or(matches!(self.media, windypill_core::panel::mediadl::DlState::Running(_)).then_some(PillTool::Download))
        // Chip hạn mức AI đứng sau mọi tool đang chạy.
        .or(self.ai_alert.map(|_| PillTool::Ai))
    }

    /// Bấm vào số trên pill: mở bảng của tool đang chạy (ESC và bấm ra ngoài đóng được).
    fn open_pill_tool(&mut self) {
        let Some(tool) = self.pill_tool() else { return };
        if tool != PillTool::Ai && self.panels.open_kind() == Some(tool.panel()) {
            return;
        }
        self.end_capture(false);
        let now = now_ms();
        match tool {
            PillTool::ScreenRecorder => {
                let state = self.screen_rec.clone();
                self.panels.open_from_pill(move || Box::new(RecorderModel::screen(state, now)), &mut self.island);
            }
            PillTool::Recorder => {
                let state = self.rec.clone();
                self.panels.open_from_pill(move || Box::new(RecorderModel::new(state, now)), &mut self.island);
            }
            PillTool::Shutdown => {
                let left = self.shutdown_left();
                let at = clock_after(u64::from(left.unwrap_or(0)));
                let model = windypill_core::panel::shutdown::ShutdownModel::new(left, at);
                self.panels.open_from_pill(move || Box::new(model), &mut self.island);
            }
            PillTool::Timer => {
                let left = self.user_timer.as_ref().and_then(|t| t.remaining_secs);
                let model = windypill_core::panel::timer::TimerModel::new(left);
                self.panels.open_from_pill(move || Box::new(model), &mut self.island);
            }
            PillTool::Stopwatch => {
                let watch = self.stopwatch.clone();
                self.panels.open_from_pill(move || Box::new(StopwatchModel::new(watch, now)), &mut self.island);
            }
            PillTool::Download => {
                let model = self.media_model();
                self.panels.open_from_pill(move || Box::new(model), &mut self.island);
            }
            PillTool::Ai => {
                if self.panels.open_kind() != Some(PanelKind::Dashboard) {
                    self.open_dashboard(false, false);
                }
                if self.panels.open_kind() == Some(PanelKind::Dashboard) {
                    self.panels.input(PanelInput::ShowAi, &mut self.island);
                }
            }
        }
    }

    /// Đồng hồ cạnh giờ trên pill, theo `pill_tool`.
    fn paint_pill_clock(&mut self) {
        // Cộng 100 ms: timer tới sớm vài ms quanh mốc giây không làm số đứng hay nhảy.
        let since = |ms: u64| windypill_core::pill_clock::badge_text(u32::try_from((ms + 100) / 1000).unwrap_or(u32::MAX));
        let shown = self.pill_tool().and_then(|tool| {
            let from = |start: Option<u64>| start.map(|s| since(now_ms().saturating_sub(s)));
            let text = match tool {
                PillTool::ScreenRecorder => from(self.screen_rec.since),
                PillTool::Recorder => from(self.rec.since),
                PillTool::Shutdown => self.shutdown_left().map(windypill_core::pill_clock::badge_text),
                PillTool::Timer => self.user_timer.as_ref().and_then(|t| t.remaining_secs).map(windypill_core::pill_clock::badge_text),
                PillTool::Stopwatch => Some(since(self.stopwatch.elapsed(now_ms()))),
                PillTool::Download => match self.media {
                    windypill_core::panel::mediadl::DlState::Running(p) => Some(format!("{}%", p.unwrap_or(0))),
                    _ => None,
                },
                PillTool::Ai => self.ai_alert.map(|a| format!("{}%", a.pct)),
            };
            text.map(|t| (tool, t))
        });
        self.island.set_countdown(shown.as_ref().map(|(tool, text)| (*tool, text.as_str())));
    }

    /// Bật timer 1 giây khi có đồng hồ để hiện, bỏ khi không còn.
    fn sync_pill_clock(&mut self) {
        let recording = self.rec.since.is_some() || self.screen_rec.since.is_some();
        self.island.set_recording(recording);
        let hwnd = self.island.hwnd();
        if recording || self.shutdown_at.is_some() || self.user_deadline.is_some() || self.stopwatch.running() {
            unsafe { SetTimer(Some(hwnd), COUNTDOWN_TIMER, 1000, None) };
        } else {
            unsafe {
                let _ = KillTimer(Some(hwnd), COUNTDOWN_TIMER);
            }
        }
        self.paint_pill_clock();
    }

    fn rec_state(&mut self, screen: bool) -> &mut RecState {
        if screen { &mut self.screen_rec } else { &mut self.rec }
    }

    /// Bắt đầu hoặc dừng ghi âm (`screen`: quay màn hình). Mở micro và đóng file mất tới vài giây nên chạy ở luồng phụ;
    /// kết quả về `TAG_REC` / `TAG_SCREEN_REC`. Đang có lệnh chạy thì bỏ lệnh mới.
    fn record(&mut self, screen: bool, on: bool) {
        let state = self.rec_state(screen);
        if state.busy || state.since.is_some() == on {
            return;
        }
        state.busy = true;
        state.error = None;
        let t = unsafe { GetLocalTime() };
        let (date, time) = ((t.wYear, t.wMonth, t.wDay), (t.wHour, t.wMinute, t.wSecond));
        let hwnd = self.island.hwnd().0 as isize;
        use windypill_core::panel::recorder::{file_name, video_name};
        match (screen, on) {
            (false, true) => run_in_background(hwnd, TAG_REC, move || RecDone::Started(recorder::start(&file_name(date, time)))),
            (false, false) => run_in_background(hwnd, TAG_REC, || RecDone::stopped(recorder::stop().map(|o| (o.path, o.error)))),
            (true, true) => {
                run_in_background(hwnd, TAG_SCREEN_REC, move || RecDone::Started(screen_recorder::start(&video_name(date, time))))
            }
            (true, false) => {
                run_in_background(hwnd, TAG_SCREEN_REC, || RecDone::stopped(screen_recorder::stop().map(|o| (o.path, o.error))))
            }
        }
        self.post_recording_state(screen);
    }

    fn recording_done(&mut self, screen: bool, done: RecDone) {
        let title = if screen { "Quay màn hình" } else { "Ghi âm" };
        let state = self.rec_state(screen);
        state.busy = false;
        let toast = match done {
            RecDone::Started(Ok(())) => {
                state.since = Some(now_ms());
                state.saved = None;
                let folder = if screen { screen_recorder::folder() } else { recorder::folder() };
                state.folder = folder.map(|p| p.to_string_lossy().into_owned());
                None
            }
            RecDone::Started(Err(e)) => {
                state.error = Some(e.clone());
                Some(e)
            }
            RecDone::Stopped { saved, error } => {
                state.since = None;
                let text = match (&saved, &error) {
                    (Some(_), None) if screen => "Đã lưu video",
                    (Some(_), None) => "Đã lưu bản ghi",
                    (Some(_), Some(_)) => "Bị ngắt, đã lưu phần ghi được",
                    _ => "Không lưu được",
                };
                (state.saved, state.error) = (saved, error);
                Some(text.to_owned())
            }
        };
        // Lỗi đã hiện trong bảng đang mở thì không báo thêm bằng toast.
        let kind = if screen { PanelKind::ScreenRecorder } else { PanelKind::Recorder };
        let starting_failed = self.rec_state(screen).since.is_none() && self.rec_state(screen).saved.is_none();
        if let Some(text) = toast.filter(|_| !(starting_failed && self.panels.open_kind() == Some(kind))) {
            windypill_platform::toast::show(title, &text);
        }
        self.sync_pill_clock();
        self.post_recording_state(screen);
    }

    fn post_recording_state(&mut self, screen: bool) {
        let kind = if screen { PanelKind::ScreenRecorder } else { PanelKind::Recorder };
        if self.panels.open_kind() == Some(kind) {
            let tag = self.panels.tag(windypill_core::panel::recorder::TAG_STATE);
            let state = self.rec_state(screen).clone();
            self.panels.posted(tag, Box::new((state, now_ms())), &mut self.island);
        }
    }
    /// Đọc thông báo Windows ở luồng phụ cho huy hiệu (kết quả `TAG_BADGE`). `force` bỏ giới hạn 5 s giữa hai lần.
    fn read_badges(&mut self, force: bool) {
        if !force && self.badge_read_at.is_some_and(|t| t.elapsed().as_secs() < 5) {
            return;
        }
        self.badge_read_at = Some(std::time::Instant::now());
        run_in_background(self.island.hwnd().0 as isize, TAG_BADGE, windypill_platform::notifications::read);
    }

    /// Tính lại app nào hiện huy hiệu (app đang có cửa sổ và có thông báo; app đã đóng không hiện), nạp icon rồi
    /// báo island.
    fn recompute_badges(&mut self) {
        let apps = self.list.apps();
        let pairs: Vec<(String, String)> = apps.iter().map(|a| (a.app_key.clone(), a.app_name.clone())).collect();
        let found: Vec<(usize, usize)> =
            dash::badge_apps(&self.notifs, &pairs).into_iter().take(windypill_core::geometry::BADGE_MAX_APPS).collect();
        self.badge_keys = found.iter().map(|(i, _)| apps[*i].app_key.clone()).collect();
        let badges: Vec<(u64, usize)> = found.iter().map(|(i, c)| (dash::icon_key(&apps[*i].app_key), *c)).collect();
        self.sync_icons();
        self.island.set_badges(badges);
        self.refresh_apps_cluster();
    }

    /// Rê widget của bảng (thô): mục tiêu mới phải đứng yên 400 ms mới tới model; `None` (rời đi, khe giữa thẻ,
    /// dải chết 3 DIP) đếm cùng timer nên dải thumbnail không biến mất khi chuột đi qua khe.
    fn hover_raw(&mut self, w: Option<WidgetId>) {
        if w.is_some() {
            self.end_capture(false);
        }
        let hwnd = self.island.hwnd();
        if w == self.hover_sent {
            // Quay về chỗ model đã biết: bỏ lượt đang đếm.
            if self.hover_pending.take().is_some() {
                unsafe {
                    let _ = KillTimer(Some(hwnd), HOVER_TIMER);
                }
            }
            return;
        }
        if self.hover_pending == Some(w) {
            return;
        }
        self.hover_pending = Some(w);
        unsafe { SetTimer(Some(hwnd), HOVER_TIMER, HOVER_MS, None) };
    }

    fn hover_tick(&mut self) {
        let Some(w) = self.hover_pending.take() else { return };
        self.hover_sent = w;
        if self.panels.open_kind() == Some(PanelKind::Dashboard) {
            // Cụm icon trên hàng 1 xếp theo huy hiệu, model xếp theo danh sách cửa sổ.
            let w = w.map(|id| dash::cluster_to_list(id, &self.cluster_keys, &self.list.apps()));
            self.panels.input(PanelInput::Hover(w), &mut self.island);
        } else {
            self.pill_hover(w);
        }
    }

    /// Rê icon app ở cụm trái pill (viên thuốc giãn / bảng hệ thống, không phải dashboard): dải thumbnail các cửa sổ
    /// của app đó, như ở dashboard. Rê xuống dải (thumbnail / `×`) thì giữ; ra ngoài thì bỏ.
    fn pill_hover(&mut self, w: Option<WidgetId>) {
        match w {
            Some(id) if dash::thumb_index(id).is_some() => {}
            Some(id) => {
                let app = dash::cluster_index(id)
                    .and_then(|i| self.cluster_keys.get(i).cloned())
                    .and_then(|k| self.list.apps().into_iter().find(|a| a.app_key == k));
                match app.filter(|a| !a.windows.is_empty()) {
                    Some(a) => {
                        self.pill_thumbs = a.windows.iter().map(|v| v.wid).collect();
                        self.island.set_thumb_icon(Some(icon_key(&a.app_key)));
                        self.island.show_thumbs(&self.pill_thumbs);
                    }
                    None => self.hide_pill_thumbs(),
                }
            }
            None => self.hide_pill_thumbs(),
        }
    }

    fn hide_pill_thumbs(&mut self) {
        if !self.pill_thumbs.is_empty() {
            self.pill_thumbs.clear();
            self.island.hide_thumbs();
        }
    }

    /// Island tự bỏ dải thumbnail: model coi như dải chưa hiện (ngay, không đợi timer).
    fn thumbs_gone(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.island.hwnd()), HOVER_TIMER);
        }
        self.hover_pending = None;
        self.hover_sent = None;
        self.pill_thumbs.clear();
        if self.panels.open_kind() == Some(PanelKind::Dashboard) {
            self.panels.input(PanelInput::Hover(None), &mut self.island);
        }
    }

    fn files_tick(&mut self) {
        let Some((seq, query)) = self.files_pending.take() else { return };
        if self.panels.open_kind() != Some(PanelKind::Dashboard) {
            return;
        }
        let tag = self.panels.tag(dash::TAG_FILES);
        run_in_background(self.island.hwnd().0 as isize, tag, move || (seq, search_files(&query, 5).ok()));
    }

    /// Icon app cho các hàng của dashboard đang mở: cái đọc được ngay gửi cho island, cái chặn (app đã cài, app vỏ)
    /// nạp ở luồng phụ.
    fn sync_icons(&mut self) {
        let mut wanted = if self.panels.open_kind() == Some(PanelKind::Dashboard) {
            let rows = self.panels.current_rows();
            self.icons.note_art(&rows);
            dashboard::wanted_icons(&rows)
        } else {
            Vec::new()
        };
        // Icon huy hiệu trên pill cần có cả khi dashboard đóng.
        wanted.extend(self.badge_keys.iter().map(|k| dash::icon_key(k)));
        wanted.extend(self.cluster_keys.iter().map(|k| dash::icon_key(k)));
        wanted.sort_unstable();
        wanted.dedup();
        let px = ((44.0 * self.scale).round() as i32).max(16);
        let plan = self.icons.plan(&wanted, &self.list.apps(), px);
        if let Some(images) = plan.images {
            self.island.set_app_icons(&images);
        }
        let hwnd = self.island.hwnd().0 as isize;
        for (key, src) in plan.load {
            run_in_background(hwnd, TAG_ICON, move || {
                let icon = if src == dashboard::ART_SOURCE { windypill_platform::media_art::icon() } else { icon_for(&src) };
                (key, icon.map(|h| h.0 as isize))
            });
        }
    }

    /// Đặt (`Some(phút)`) hoặc huỷ hẹn giờ của người dùng.
    fn set_user_timer(&mut self, minutes: Option<u32>) {
        let hwnd = self.island.hwnd();
        match minutes.filter(|m| *m > 0) {
            Some(m) => {
                let t = unsafe { GetLocalTime() };
                let total = (u32::from(t.wHour) * 60 + u32::from(t.wMinute) + m) % (24 * 60);
                let ends_at = Some(((total / 60) as u8, (total % 60) as u8));
                self.user_timer = Some(windypill_core::module::TimerInfo { minutes: m, ends_at, remaining_secs: Some(m.saturating_mul(60)) });
                unsafe { SetTimer(Some(hwnd), USER_TIMER, m.saturating_mul(60_000), None) };
                self.user_deadline = Some(std::time::Instant::now() + std::time::Duration::from_secs(u64::from(m) * 60));
                unsafe { SetTimer(Some(hwnd), COUNTDOWN_TIMER, 1000, None) };
                self.countdown_tick();
                log_line(&format!("user_timer_set minutes={m}"));
            }
            None => {
                self.user_timer = None;
                unsafe {
                    let _ = KillTimer(Some(hwnd), USER_TIMER);
                }
                self.stop_countdown();
                log_line("user_timer_cancelled");
            }
        }
    }

    /// Dashboard vừa đóng (mọi đường): không timer, không thumbnail, bỏ danh sách app đã cài, kết quả file và icon.
    fn dashboard_closed(&mut self) {
        let hwnd = self.island.hwnd();
        unsafe {
            let _ = KillTimer(Some(hwnd), HOVER_TIMER);
            let _ = KillTimer(Some(hwnd), FILES_TIMER);
        }
        self.hover_pending = None;
        self.hover_sent = None;
        self.files_pending = None;
        self.island.hide_thumbs();
        if !self.icons.is_idle() {
            self.icons.clear();
            self.island.set_app_icons(&[]);
        }
        // Icon huy hiệu giữ lại sau khi dashboard đóng.
        self.sync_icons();
        log_line("dashboard_closed cleanup");
    }

    /// Sau mỗi đợt event: gửi danh sách cửa sổ mới, đồng bộ icon, dọn khi dashboard vừa đóng.
    fn after_events(&mut self) {
        self.flush_windows();
        self.apply_panel_actions();
        let open = self.panels.open_kind() == Some(PanelKind::Dashboard);
        if open {
            if !self.dash_active {
                // Dashboard vừa mở: đọc thông báo một lần để hiện huy hiệu trên ô app (trang Thông báo đọc lại khi vào).
                let hwnd = self.island.hwnd().0 as isize;
                run_in_background(hwnd, self.panels.tag(dash::TAG_NOTIFS), windypill_platform::notifications::read);
                self.read_badges(true);
            }
            self.sync_icons();
        } else if self.dash_active {
            self.dashboard_closed();
        }
        self.dash_active = open;
    }

    fn handle(&mut self, ev: Ev, guard: &Guard) {
        match ev {
            Ev::TrayChanged => {
                self.tray.prune_dead();
                let snap = self.tray.snapshot();
                let n = snap.len();
                if n != self.logged_icon_count {
                    self.logged_icon_count = n;
                    let owners: Vec<String> = snap.iter().map(|e| format!("{:#x}", e.icon.data.owner_hwnd)).collect();
                    log_line(&format!("tray_icons={n} [{}]", owners.join(" ")));
                }
                self.refresh_tray();
            }
            Ev::Hit(Hit::TrayIcon(id), button, x, y) => {
                if self.tray.prune_dead() {
                    self.refresh_tray();
                }
                if button == MouseButton::Right {
                    self.begin_tray_menu(id);
                }
                self.tray.click(id, button, x, y);
            }
            Ev::Hit(Hit::System(i), button, _, _) => self.click_system(i, button),
            Ev::Expanding => {
                if self.tray.prune_dead() {
                    self.refresh_tray();
                }
                // Có Internet không (WinRT, luồng phụ): giá trị cũ bỏ trước khi vẽ (không chấm than cũ), đổi khi
                // kết quả về.
                let seq = self.wifi_internet.expanding(self.panels.wifi_open());
                let t = std::time::Instant::now();
                self.refresh_system();
                log_line(&format!("expand system_read_ms={}", t.elapsed().as_millis()));
                self.read_bt_state();
                self.read_badges(false);
                run_in_background(self.island.hwnd().0 as isize, TAG_NET_INTERNET, move || (seq, net::wifi_internet()));
            }
            // Icon app ở cụm trái hàng 1 (viên thuốc giãn / bảng): chuyển tới app, không mở / đóng dashboard.
            Ev::Hit(Hit::Pill | Hit::PanelHead, MouseButton::Left, x, y) if self.island.app_at(i32::from(x), i32::from(y)).is_some() => {
                let i = self.island.app_at(i32::from(x), i32::from(y)).unwrap_or(0);
                if let Some(key) = self.cluster_keys.get(i).cloned() {
                    self.activate_app(&key);
                }
            }
            // Thân viên thuốc (lúc nghỉ / mở rộng) hoặc hàng 1 của bảng: mở dashboard, hoặc đóng nếu đang mở.
            // Icon huy hiệu trên pill: chuyển tới cửa sổ của app (như bấm nút taskbar).
            Ev::Hit(Hit::Pill | Hit::PanelHead, MouseButton::Left, x, y) if self.island.badge_at(i32::from(x), i32::from(y)).is_some() => {
                let i = self.island.badge_at(i32::from(x), i32::from(y)).unwrap_or(0);
                let app = self.badge_keys.get(i).and_then(|k| self.list.apps().into_iter().find(|a| &a.app_key == k));
                if let Some(app) = app {
                    // Đọc xong = xoá mọi thông báo của app: icon rời pill ngay (như bấm hàng thông báo ở dashboard).
                    for id in dash::app_notif_ids(&self.notifs, &app.app_key, &app.app_name) {
                        windypill_platform::notifications::dismiss(id);
                        self.notifs.retain(|n| n.id != id);
                    }
                    self.recompute_badges();
                    if let Some(w) = app.windows.first().map(|w| w.wid) {
                        self.switch_window(SwitchCmd::Activate(w));
                    }
                }
            }
            Ev::Hit(Hit::Pill | Hit::PanelHead, MouseButton::Left, _, _) => self.toggle_dashboard(false),
            // Chuột phải icon app: island chỉ chuyển tới đây khi trúng icon (thân viên thuốc đã có menu riêng).
            Ev::Hit(Hit::Pill | Hit::PanelHead, MouseButton::Right, x, y) => {
                let (x, y) = (i32::from(x), i32::from(y));
                let key = match self.island.app_at(x, y) {
                    Some(i) => self.cluster_keys.get(i).cloned(),
                    None => self.island.badge_at(x, y).and_then(|i| self.badge_keys.get(i).cloned()),
                };
                if let Some(key) = key {
                    self.app_menu(key);
                }
            }
            Ev::Hit(..) => {}
            Ev::DashboardKey => self.toggle_dashboard(true),
            Ev::WakeKey => self.island.wake(),
            Ev::AutoHideKey => self.toggle_auto_hide(),
            Ev::ToolsKey => self.show_tools(true),
            Ev::OcrKey => self.extract_text(),
            Ev::PickKey => self.pick_screen_color(),
            Ev::RulerKey => self.measure_screen(),
            Ev::ClockSwipe => self.show_tools(false),
            Ev::PillToolClick => self.open_pill_tool(),
            Ev::FileDrag(id) => self.file_drag(id),
            Ev::Resume => {
                if !self.user_visible {
                    log_line("resume_unhide");
                    self.toggle_visible();
                }
            }
            Ev::WindowEvent(e) => self.window_event(e),
            Ev::ThumbHover(w) => self.hover_raw(w),
            Ev::ThumbsGone => self.thumbs_gone(),
            Ev::HoverTick => self.hover_tick(),
            Ev::FilesTick => self.files_tick(),
            Ev::CountdownTick => self.countdown_tick(),
            Ev::TimerDone => {
                self.user_timer = None;
                self.stop_countdown();
                log_line("user_timer_done");
                windypill_platform::toast::show("Hẹn giờ", "Đã hết giờ");
                // Ba tiếng bíp ở luồng riêng (không chặn vòng lặp chính).
                std::thread::spawn(|| {
                    for _ in 0..3 {
                        unsafe {
                            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(
                                windows::Win32::UI::WindowsAndMessaging::MB_ICONEXCLAMATION,
                            );
                        }
                        std::thread::sleep(std::time::Duration::from_millis(600));
                    }
                });
            }
            Ev::TaskbarCreated => {
                log_line("taskbar_created");
                if self.user_visible {
                    self.register_appbar();
                }
                // Sau AppBar: đăng ký AppBar có thể khiến Explorer hiện và đẩy taskbar lên.
                guard.rehide();
                self.tray.reassert_topmost();
                // Explorer mới có thể nằm trên mình: phát lại để app gửi icon về cửa sổ của mình.
                SUPPRESS_TASKBAR_CREATED.with(|s| s.set(true));
                TrayHost::broadcast_taskbar_created();
                SUPPRESS_TASKBAR_CREATED.with(|s| s.set(false));
            }
            // Toast hiện (hoặc cửa sổ UWP cùng lớp): hẹn một lần đọc huy hiệu; đang hẹn hoặc vừa đọc < 2 s thì bỏ.
            Ev::ToastShown => {
                let recent = self.badge_read_at.is_some_and(|t| t.elapsed().as_secs() < 2);
                if !recent && !std::mem::replace(&mut self.toast_pending, true) {
                    unsafe { SetTimer(Some(self.island.hwnd()), TOAST_TIMER, TOAST_MS, None) };
                }
            }
            Ev::ToastTick => {
                self.toast_pending = false;
                self.read_badges(true);
            }
            Ev::TaskbarShown => {
                self.reshown_count += 1;
                guard.rehide();
                self.tray.reassert_topmost();
            }
            Ev::Rebroadcast => {
                // Một lần, khi Explorer đã xong đợt xếp lại do auto-hide/AppBar: app nào đã gửi icon
                // cho Explorer (lúc taskbar của nó nằm trên khay của mình) sẽ gửi lại cho mình.
                log_line(&format!("rebroadcast taskbar_reshown_so_far={}", self.reshown_count));
                self.tray.reassert_topmost();
                SUPPRESS_TASKBAR_CREATED.with(|s| s.set(true));
                TrayHost::broadcast_taskbar_created();
                SUPPRESS_TASKBAR_CREATED.with(|s| s.set(false));
            }
            Ev::AppBar(AppBarNotify::PosChanged) => self.place_appbar(),
            Ev::AppBar(AppBarNotify::FullScreen(on)) => {
                log_line(&format!("appbar_notify fullscreen={on}"));
                self.fullscreen = on;
                // Không ẩn hẳn: island thu về vạch (và về idle khi hết, nếu tự ẩn tắt).
                self.island.set_fullscreen(on);
                // Game toàn màn hình hay dùng ` mở console: để phím đi thẳng.
                self.sync_chord();
            }
            Ev::AppBar(AppBarNotify::Other) => {}
            Ev::Hotkey => self.toggle_visible(),
            Ev::DisplayChanged => {
                let (monitor, scale) = primary_monitor();
                // Chỉ đặt lại khi thật sự đổi: tránh WM_SETTINGCHANGE → set_rect → WM_SETTINGCHANGE.
                log_work_area("display_or_setting_changed");
                if monitor != self.monitor || scale != self.scale {
                    self.monitor = monitor;
                    self.scale = scale;
                    self.island.relayout(monitor, scale);
                    self.refresh_tray();
                    self.place_appbar();
                    // Icon app đổi cỡ theo DPI; bảng đang mở bố cục lại ở island nên gửi lại hàng.
                    self.icons.forget_sent();
                    self.panels.refresh(&mut self.island);
                }
                guard.rehide();
            }
            Ev::ClockTick => self.update_clock(),
            Ev::KeyboardFocus(on) => {
                self.text_focus = on;
                self.sync_chord();
                self.panels.on_keyboard_focus(on, &mut self.island);
            }
            // Bấm thumbnail / `×` của dải rê từ icon app trên pill (không có dashboard): chuyển tới / đóng cửa sổ.
            Ev::Panel(PanelInput::Click(id)) if self.panels.open_kind() != Some(PanelKind::Dashboard) && dash::thumb_index(id).is_some() => {
                if let Some((i, close)) = dash::thumb_index(id) {
                    if let Some(wid) = self.pill_thumbs.get(i).copied() {
                        if close {
                            if !windows_watch::close_window(wid) {
                                log_line(&format!("close_window_failed wid={wid:#x}"));
                            }
                        } else {
                            self.switch_window(SwitchCmd::Activate(wid));
                            self.hide_pill_thumbs();
                        }
                    }
                }
            }
            Ev::Panel(i) => self.panels.input(i, &mut self.island),
            Ev::Posted(TAG_BT_PRESENT, payload) => {
                self.bt_present = payload.downcast_ref::<bool>().copied().unwrap_or(false);
                log_line(&format!("bt_adapter_present={}", self.bt_present));
                self.read_bt_state();
            }
            Ev::Posted(TAG_BT_STATE, payload) => {
                self.bt_reading = false;
                match payload.downcast::<(Option<bool>, bool)>() {
                    Ok(s) => self.set_bt_state(*s),
                    Err(p) => log_line(&format!("bt_state_failed panicked={}", p.is::<WorkerPanicked>())),
                }
                if std::mem::take(&mut self.bt_dirty) {
                    self.read_bt_state();
                }
            }
            Ev::Posted(TAG_SEED, payload) => {
                self.seeding = false;
                match payload.downcast::<Vec<WinInfo>>() {
                    Ok(list) => {
                        self.apply_seed(*list);
                        // Lần liệt kê đầu: đọc thông báo cho huy hiệu trên pill.
                        self.read_badges(false);
                    }
                    Err(p) => log_line(&format!("seed_failed panicked={}", p.is::<WorkerPanicked>())),
                }
                if std::mem::take(&mut self.reseed_again) {
                    self.start_seed();
                }
            }
            Ev::Posted(TAG_ICON, payload) => {
                // Dashboard đã đóng trong lúc nạp: bỏ icon (không để HICON mồ côi).
                if let Ok(r) = payload.downcast::<(u64, Option<isize>)>() {
                    let (key, hicon) = *r;
                    if self.panels.open_kind() == Some(PanelKind::Dashboard) || !self.badge_keys.is_empty() {
                        self.icons.loaded(key, hicon);
                        self.icons.forget_sent();
                        self.sync_icons();
                    } else if let Some(h) = hicon {
                        unsafe {
                            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyIcon(
                                windows::Win32::UI::WindowsAndMessaging::HICON(h as *mut _),
                            );
                        }
                    }
                }
            }
            Ev::Posted(TAG_PICKED, payload) => {
                if let Ok(files) = payload.downcast::<Vec<String>>() {
                    match files.len() {
                        0 => {}
                        1 => edit::open(Some(&files[0])),
                        _ => self.panels.open_with_back(move || Box::new(ResizeModel::new(*files)), &mut self.island),
                    }
                }
            }
            Ev::Posted(TAG_AI_ALERT, payload) => {
                if let Ok(alert) = payload.downcast::<Option<windypill_core::ai::Alert>>() {
                    self.ai_alert = *alert;
                    self.paint_pill_clock();
                }
            }
            Ev::Posted(TAG_BADGE, payload) => {
                if let Ok(r) = payload.downcast::<Option<Vec<windypill_core::panel::dashboard::Notif>>>() {
                    self.notifs = (*r).unwrap_or_default();
                    self.recompute_badges();
                }
            }
            Ev::Posted(TAG_OCR, payload) => match payload.downcast::<std::result::Result<Option<String>, OcrError>>() {
                Ok(result) => self.text_extracted(*result),
                Err(p) => {
                    log_line(&format!("ocr_job_failed panicked={}", p.is::<WorkerPanicked>()));
                    self.text_extracted(Err(OcrError::Failed));
                }
            },
            Ev::Posted(TAG_DONE, payload) => match payload.downcast::<(&'static str, bool)>() {
                Ok(r) if !r.1 => {
                    log_line(&format!("{}_failed", r.0));
                    if let Some((title, text)) = job_failed_text(r.0) {
                        windypill_platform::toast::show(title, text);
                    }
                    // Ô Micro đã đổi trước khi Windows trả lời: đọc lại để hiện đúng.
                    if r.0 == "mic_mute" && self.panels.open_kind() == Some(PanelKind::Dashboard) {
                        let hwnd = self.island.hwnd().0 as isize;
                        run_in_background(hwnd, self.panels.tag(dash::TAG_FILL), dashboard::read_fill);
                    }
                }
                Ok(_) => {}
                Err(p) => log_line(&format!("job_failed panicked={}", p.is::<WorkerPanicked>())),
            },
            Ev::Posted(tag @ (TAG_REC | TAG_SCREEN_REC), payload) => {
                let done = match payload.downcast::<RecDone>() {
                    Ok(done) => *done,
                    Err(_) => {
                        log_line("recording_job_failed");
                        let recording = self.rec_state(tag == TAG_SCREEN_REC).since.is_some();
                        if recording { RecDone::stopped(None) } else { RecDone::Started(Err("Không bắt đầu được".to_owned())) }
                    }
                };
                self.recording_done(tag == TAG_SCREEN_REC, done);
            }
            Ev::Posted(TAG_SHELF_DROP, payload) => {
                if let Ok(paths) = payload.downcast::<Vec<String>>() {
                    let n = paths.len();
                    windypill_core::panel::shelf::add_paths(&mut self.shelf, *paths);
                    self.post_shelf();
                    windypill_platform::toast::show("Kệ file", &format!("Đã thêm {n} file"));
                }
            }
            Ev::Posted(TAG_MEDIADL, payload) => match payload.downcast::<windypill_platform::media_dl::DlEvent>() {
                Ok(e) => self.media_event(*e),
                Err(_) => self.media_event(windypill_platform::media_dl::DlEvent::Finished { ok: false, cancelled: false, path: None }),
            },
            Ev::Posted(TAG_NET_INTERNET, payload) => match payload.downcast::<(u32, Option<bool>)>() {
                Ok(r) if self.wifi_internet.current(r.0) => self.set_wifi_internet(r.1),
                Ok(_) => log_line("net_internet_stale"),
                Err(p) => log_line(&format!("net_internet_failed panicked={}", p.is::<WorkerPanicked>())),
            },
            Ev::Posted(tag, payload) => {
                // Bảng Bluetooth đổi radio / kết nối / ngắt kết nối / quên: icon đọc lại (luồng phụ).
                let bt_changed = self.panels.is_current(tag)
                    && self.panels.open_kind() == Some(PanelKind::Bluetooth)
                    && (tag & 0xFFFF == bt::TAG_RADIO || tag & 0xFFFF == bt::TAG_OP);
                // Bảng Wi-Fi đọc được có Internet không: icon mạng theo.
                if tag & 0xFFFF == wifi::TAG_INTERNET && self.panels.is_current(tag) {
                    if let Some(WifiUpdate::Internet(v)) = payload.downcast_ref::<WifiUpdate>() {
                        let v = *v;
                        self.wifi_internet.panel_reading();
                        self.set_wifi_internet(v);
                    }
                }
                // Phím âm lượng (callback theo dõi): icon theo luôn.
                // Chỉ kết quả của bảng đang mở (mức của loa cũ xếp trước Reload thì bỏ).
                if tag & 0xFFFF == volume::TAG_MASTER && self.panels.is_current(tag) {
                    if let Some(&(level, muted)) = payload.downcast_ref::<(f32, bool)>() {
                        self.set_volume_icon(level, muted);
                    }
                }
                // Cắm/rút sạc, phần trăm đổi khi bảng pin mở: icon pin theo luôn.
                if tag & 0xFFFF == battery::TAG_STATE && self.panels.is_current(tag) {
                    if let Some(info) = payload.downcast_ref::<PowerSnapshot>().and_then(|s| s.info) {
                        self.set_battery_icon(info.percent, info.on_ac);
                    }
                }
                // Bảng Wi-Fi thấy nối/ngắt: icon mạng theo (sau khi bảng đọc lại danh sách).
                let wifi_link = tag & 0xFFFF == wifi::TAG_WLAN
                    && self.panels.is_current(tag)
                    && self.panels.wifi_open()
                    && payload
                        .downcast_ref::<WlanEvent>()
                        .is_some_and(|e| matches!(e, WlanEvent::Connected { .. } | WlanEvent::Disconnected));
                // Danh sách app đã cài về: app giữ nguồn icon của chúng tới khi dashboard đóng.
                if tag & 0xFFFF == dash::TAG_APPS && self.panels.is_current(tag) {
                    if let Some(apps) = payload.downcast_ref::<Vec<InstalledApp>>() {
                        self.icons.note_installed(apps);
                    }
                }
                let reload = payload.is::<Reload>();
                self.panels.posted(tag, payload, &mut self.island);
                if wifi_link {
                    self.refresh_network_icon();
                }
                if bt_changed {
                    self.read_bt_state();
                }
                // Loa mặc định đổi / cắm rút: icon theo loa mới.
                if reload {
                    if let Some((level, muted)) = self.read_master() {
                        self.set_volume_icon(level, muted);
                    }
                }
            }
            Ev::PanelClosed => self.panels.closed(&self.island),
            Ev::PanelTick => {
                // Timer một lần đã bị KillTimer trong WndProc; đặt lại (nếu còn hạn) sau mỗi event.
                self.panel_timer = None;
                self.panels.tick(&mut self.island);
            }
            Ev::Wheel(Hit::System(i), delta) => {
                if matches!(self.sys_items.get(i), Some(SysItem::Volume)) {
                    self.wheel_volume(delta);
                }
            }
            Ev::Wheel(..) => {}
            Ev::ContextMenu(x, y) => self.context_menu(x, y),
            Ev::TrayMenuEnded => {
                log_line("tray_menu_ended");
                self.end_tray_menu();
            }
            Ev::TestPanic => panic!("--test-panic"),
        }
    }
}

/// Dashboard mở ở đâu: trang đầu, màn App chạy nền, hay đúng chỗ vừa rời.
#[derive(Clone, Copy)]
enum DashStart {
    First,
    Tray,
    At(dash::Place),
}

/// Kết quả bắt đầu / dừng ghi âm hoặc quay màn hình ở luồng phụ.
enum RecDone {
    Started(std::result::Result<(), String>),
    Stopped { saved: Option<String>, error: Option<String> },
}

impl RecDone {
    fn stopped(outcome: Option<(Option<std::path::PathBuf>, Option<String>)>) -> Self {
        let (path, error) = outcome.unwrap_or((None, Some("Không lưu được".to_owned())));
        RecDone::Stopped { saved: path.map(|p| p.to_string_lossy().into_owned()), error }
    }
}

/// Báo cho người dùng khi việc nền `job` hỏng (tiêu đề, chữ). Việc không ai chờ thì chỉ ghi log.
fn job_failed_text(job: &str) -> Option<(&'static str, &'static str)> {
    Some(match job {
        "launch_app" | "launch_new" => ("WindyPill", "Không mở được app"),
        "open_path" => ("WindyPill", "Không mở được, có thể file đã bị xoá"),
        "open_url" => ("WindyPill", "Không mở được link"),
        "media_cmd" => ("Nhạc", "App nhạc không phản hồi"),
        "mic_mute" => ("Micro", "Không đổi được micro"),
        "run_power" => ("WindyPill", "Windows từ chối lệnh nguồn"),
        _ => return None,
    })
}

/// Bảng hệ thống của `PanelKind` (Tuỳ chỉnh / Dashboard không phải bảng hệ thống).
fn sys_panel_of(kind: PanelKind) -> Option<SysPanel> {
    match kind {
        PanelKind::Volume => Some(SysPanel::Volume),
        PanelKind::Battery => Some(SysPanel::Battery),
        PanelKind::Network => Some(SysPanel::Network),
        PanelKind::Bluetooth => Some(SysPanel::Bluetooth),
        PanelKind::Brightness => Some(SysPanel::Brightness),
        PanelKind::Customize | PanelKind::Dashboard | PanelKind::Colors | PanelKind::Calendar | PanelKind::Downloads | PanelKind::Bookmarks | PanelKind::Stopwatch | PanelKind::Timer | PanelKind::Shutdown | PanelKind::Recorder | PanelKind::Resize | PanelKind::ScreenRecorder | PanelKind::ClipHistory | PanelKind::Shelf | PanelKind::MediaDl => None,
    }
}

/// Một cửa sổ trong danh sách đã chết hoặc không còn chuyển được (`is_switchable`).
fn has_stale(flags: &[(bool, windows_watch::SwitchFlags)]) -> bool {
    flags.iter().any(|(alive, f)| !alive || !windows_watch::is_switchable(*f))
}

#[cfg(test)]
mod stale_tests {
    use super::has_stale;
    use windypill_platform::windows_watch::SwitchFlags;

    fn ok() -> SwitchFlags {
        SwitchFlags { visible: true, has_title: true, ..SwitchFlags::default() }
    }

    #[test]
    fn cloaked_or_dead_windows_are_stale() {
        assert!(!has_stale(&[]));
        assert!(!has_stale(&[(true, ok()), (true, ok())]));
        // Cửa sổ của desktop ảo trước: bị cloak.
        assert!(has_stale(&[(true, ok()), (true, SwitchFlags { cloaked: true, ..ok() })]));
        assert!(has_stale(&[(false, ok())]));
    }
}

/// Vị trí con trỏ (toạ độ màn hình) cho menu chuột phải của dashboard.
/// Cho phép tiến trình được ShellExecute (worker) đưa cửa sổ mới lên trước: island còn là foreground lúc này.
fn allow_foreground_for_launch() {
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(
            windows::Win32::UI::WindowsAndMessaging::ASFW_ANY,
        );
    }
}

fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Giờ cục bộ (giờ, phút) sau `secs` giây nữa, làm tròn tới phút gần nhất.
fn clock_after(secs: u64) -> (u8, u8) {
    let t = unsafe { GetLocalTime() };
    let now = u64::from(t.wHour) * 3600 + u64::from(t.wMinute) * 60 + u64::from(t.wSecond);
    let minutes = (now + secs + 30) / 60 % (24 * 60);
    ((minutes / 60) as u8, (minutes % 60) as u8)
}

/// Giờ tắt (giờ cục bộ) của lịch WindyPill đã đặt, nếu còn hiệu lực. Đọc lúc mở dashboard, không cần timer.
fn pending_shutdown_clock() -> Option<(u8, u8)> {
    pending_shutdown_at().map(|at| clock_after(at.saturating_sub(unix_now())))
}

/// Mốc tắt (giây Unix) của lịch đó.
fn pending_shutdown_at() -> Option<u64> {
    let (set_at, at, logon) = windypill_platform::settings::load_shutdown()?;
    let now = unix_now();
    let boot = now.saturating_sub(unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 1000);
    // Lúc khởi động tính từ hai đồng hồ khác nhau: nới vài giây cho sai số làm tròn.
    let same_logon = logon == windypill_platform::session::logon_id();
    windypill_core::module::pending_shutdown(at, set_at, now, boot.saturating_sub(5), same_logon)
}

/// Đặt (`Some(phút)`) hoặc huỷ lịch tắt máy của Windows và báo kết quả.
fn schedule_shutdown(minutes: Option<u32>) {
    use windypill_platform::{session, settings, toast};
    let Some(m) = minutes else {
        let error = session::cancel_shutdown().err().map(|e| {
            log_line(&format!("shutdown_cancel_failed {e}"));
            e.code().0 as u32 & 0xFFFF
        });
        let clear = windypill_core::module::cancel_clears_plan(error);
        let message = match error {
            None => "Đã huỷ hẹn tắt máy",
            Some(_) if clear => "Không còn lịch tắt nào",
            Some(_) => "Không huỷ được. Máy vẫn sẽ tắt; thử lại hoặc chạy shutdown /a",
        };
        if clear {
            settings::save_shutdown(None);
        }
        toast::show("Hẹn tắt máy", message);
        return;
    };
    let secs = m.saturating_mul(60);
    match session::schedule_shutdown(secs) {
        Ok(()) => {
            let now = unix_now();
            settings::save_shutdown(Some((now, now + u64::from(secs), session::logon_id())));
            let (h, min) = clock_after(u64::from(secs));
            log_line(&format!("shutdown_scheduled minutes={m}"));
            toast::show("Hẹn tắt máy", &format!("Máy sẽ tắt lúc {h:02}:{min:02}"));
        }
        Err(e) => {
            log_line(&format!("shutdown_schedule_failed {e}"));
            // 1190 = ERROR_SHUTDOWN_IS_SCHEDULED.
            let message = if e.code().0 as u32 & 0xFFFF == 1190 { "Máy đã có lịch tắt khác" } else { "Không hẹn được tắt máy" };
            toast::show("Hẹn tắt máy", message);
        }
    }
}

/// `windypill.exe --restore`: trả taskbar theo giá trị đã lưu rồi thoát, không mở island.
/// Phiên bản đang chạy (nếu có) được báo Quit trước để nó không ẩn lại taskbar.
fn restore_and_exit() -> Result<()> {
    unsafe {
        if let Ok(running) = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\WindyPill.Spike")) {
            if let Ok(quit) = OpenEventW(EVENT_MODIFY_STATE, false, w!("Local\\WindyPill.Quit")) {
                let _ = SetEvent(quit);
                let _ = CloseHandle(quit);
            }
            let _ = WaitForSingleObject(running, RESTORE_WAIT_MS);
            let _ = CloseHandle(running);
        }
    }
    let original = restore_persisted(&Win32TaskbarOps, &RegistryStateStore);
    TrayHost::broadcast_taskbar_created();
    log_line(&format!("restore_command original_autohide={original:?}"));
    Ok(())
}

fn main() -> Result<()> {
    // Tiến trình con đọc chữ: trước log và mutex một phiên bản, xong là thoát.
    if std::env::args().nth(1).as_deref() == Some(windypill_platform::ocr::CHILD_ARG) {
        std::process::exit(windypill_platform::ocr::run_child());
    }
    // Tiến trình con chỉnh ảnh / chọn file: cũng không đụng log và mutex.
    if let Some(code) = edit::run_child() {
        std::process::exit(code);
    }
    log::init();
    // Crate render/platform/core ghi vào cùng spike.log.
    windypill_core::log::set_sink(log_line);
    if std::env::args().any(|a| a == "--restore") {
        return restore_and_exit();
    }
    let test_panic = std::env::args().any(|a| a == "--test-panic");
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // 1. Một phiên bản duy nhất.
    let mutex = unsafe { CreateMutexW(None, true, w!("Local\\WindyPill.Spike"))? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        log_line("already_running");
        return Ok(());
    }
    let quit: HANDLE = unsafe { CreateEventW(None, false, false, w!("Local\\WindyPill.Quit"))? };
    // Cho script kiểm thử mở/thu viên thuốc mà không cần điều khiển chuột của người dùng. Chỉ bản debug (Phase0 M7).
    #[cfg(debug_assertions)]
    let debug_toggle: HANDLE = unsafe { CreateEventW(None, false, false, w!("Local\\WindyPill.DebugToggle"))? };
    #[cfg(debug_assertions)]
    let events = [quit, debug_toggle];
    #[cfg(not(debug_assertions))]
    let events = [quit];
    unsafe {
        let _ = ResetEvent(quit);
    }

    // 2. Hiện island trước (ngân sách < 300 ms tính tới lúc này); ẩn taskbar và AppBar
    //    làm Explorer xếp lại mọi cửa sổ (~1 s) nên làm sau.
    log_line("stage=main");
    log_work_area("startup");
    let (monitor, scale) = primary_monitor();
    let mut island = Island::create(monitor, scale)?;
    let look = load_appearance();
    island.set_appearance(&look);
    let prefs = load_prefs();
    let (clock, date, _) = clock_text_and_ms_to_next_minute(prefs.clock_date);
    island.set_clock(&clock, &date);
    island.show(true);
    log_line(&format!("startup_ms={}", ms_since_process_creation()));

    // 3. Ẩn taskbar (auto-hide gốc lưu vào registry trước); panic/crash/hết phiên thì khôi phục.
    let guard = TaskbarGuard::hide(Win32TaskbarOps, RegistryStateStore);
    install_crash_restore(guard.original_autohide(), guard.restored_flag());
    let watch = watch_taskbar_shows(Box::new(|| push(Ev::TaskbarShown)));
    windypill_platform::watch_toast_shows(Box::new(|| push(Ev::ToastShown)));
    if watch.is_none() {
        log_line("taskbar_watch_failed");
    }
    log_line(&format!("stage=taskbar_hidden hiding={}", guard.is_hiding()));

    let result = run(island, look, (monitor, scale), &guard, &events, test_panic);

    drop(watch);
    drop(guard);
    unsafe {
        let _ = CloseHandle(quit);
        #[cfg(debug_assertions)]
        let _ = CloseHandle(debug_toggle);
        let _ = CloseHandle(mutex);
    }
    log_line("exit");
    result
}

fn run(
    mut island: Island,
    look: Appearance,
    (monitor, scale): (Rect, f32),
    guard: &Guard,
    events: &[HANDLE],
    test_panic: bool,
) -> Result<()> {
    // 4. Hook của island.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let hwnd = island.hwnd();
    let restored = guard.restored_flag();
    island.on_hit(Box::new(|hit, button, x, y| push(Ev::Hit(hit, button, x, y))));
    island.on_expand(Box::new(|| push(Ev::Expanding)));
    island.on_keyboard_focus(Box::new(|on| push(Ev::KeyboardFocus(on))));
    island.on_context_menu(Box::new(|x, y| push(Ev::ContextMenu(x, y))));
    island.on_panel_input(Box::new(|i| push(Ev::Panel(i))));
    island.on_clock_swipe(Box::new(|| push(Ev::ClockSwipe)));
    island.on_pill_tool(Box::new(|| push(Ev::PillToolClick)));
    island.on_file_drag(Box::new(|id| push(Ev::FileDrag(id))));
    island.on_panel_closed(Box::new(|| push(Ev::PanelClosed)));
    island.on_wheel(Box::new(|hit, delta| push(Ev::Wheel(hit, delta))));
    island.on_panel_hover(Box::new(|id| push(Ev::ThumbHover(id))));
    island.on_thumbs_gone(Box::new(|| push(Ev::ThumbsGone)));
    // Shell hook: chỉ có sự kiện khi cửa sổ mở / đóng / đổi tên / kích hoạt / nháy (không timer, chạy cả lúc nghỉ).
    let watch = match WindowWatch::start(hwnd) {
        Ok(w) => Some(Rc::new(w)),
        Err(e) => {
            log_line(&format!("window_watch_failed {e}"));
            None
        }
    };
    let (shell_msg, hook_watch) = (watch.as_ref().map_or(0, |w| w.shell_msg()), watch.clone());
    island.set_message_hook(Box::new(move |msg, wparam: WPARAM, lparam: LPARAM| {
        let handled = Some(LRESULT(0));
        match msg {
            // `decode` chạy `win_info` cho cửa sổ mới (Ruling: chấp nhận ở luồng giao diện, bọc `guard_callback`).
            m if shell_msg != 0 && m == shell_msg => {
                if let Some(w) = &hook_watch {
                    if let Some(events) = windypill_platform::worker::guard_callback(|| w.decode(wparam.0, lparam.0)) {
                        for e in events {
                            push(Ev::WindowEvent(e));
                        }
                    }
                }
                handled
            }
            WM_HOTKEY if wparam.0 as i32 == DASHBOARD_HOTKEY_ID => {
                push(Ev::DashboardKey);
                handled
            }
            WM_HOTKEY if wparam.0 as i32 == windypill_platform::TOOLS_HOTKEY_ID => {
                push(Ev::ToolsKey);
                handled
            }
            // Lớp phủ đang mở (message tới từ vòng lặp modal của nó): bỏ, không xếp hàng để mở lớp thứ hai.
            WM_HOTKEY if wparam.0 as i32 == OCR_HOTKEY_ID => {
                if !overlay::is_open() {
                    push(Ev::OcrKey);
                }
                handled
            }
            WM_HOTKEY if wparam.0 as i32 == RULER_HOTKEY_ID => {
                if !overlay::is_open() {
                    push(Ev::RulerKey);
                }
                handled
            }
            WM_HOTKEY if wparam.0 as i32 == PICK_HOTKEY_ID => {
                if !overlay::is_open() {
                    push(Ev::PickKey);
                }
                handled
            }
            WM_HOTKEY if wparam.0 as i32 == AUTOHIDE_HOTKEY_ID => {
                push(Ev::AutoHideKey);
                handled
            }
            WM_HOTKEY if wparam.0 as i32 == HIDE_HOTKEY_ID => {
                push(Ev::Hotkey);
                handled
            }
            WM_HOTKEY if wparam.0 as i32 == WAKE_HOTKEY_ID => {
                push(Ev::WakeKey);
                handled
            }
            WM_TIMER if wparam.0 == HOVER_TIMER => {
                unsafe {
                    let _ = KillTimer(Some(hwnd), HOVER_TIMER);
                }
                push(Ev::HoverTick);
                handled
            }
            WM_TIMER if wparam.0 == TOAST_TIMER => {
                unsafe {
                    let _ = KillTimer(Some(hwnd), TOAST_TIMER);
                }
                push(Ev::ToastTick);
                handled
            }
            WM_TIMER if wparam.0 == COUNTDOWN_TIMER => {
                push(Ev::CountdownTick);
                handled
            }
            WM_TIMER if wparam.0 == USER_TIMER => {
                unsafe {
                    let _ = KillTimer(Some(hwnd), USER_TIMER);
                }
                push(Ev::TimerDone);
                handled
            }
            WM_TIMER if wparam.0 == FILES_TIMER => {
                unsafe {
                    let _ = KillTimer(Some(hwnd), FILES_TIMER);
                }
                push(Ev::FilesTick);
                handled
            }
            WM_APPBAR => {
                push(Ev::AppBar(decode_appbar_notify(wparam.0, lparam.0)));
                handled
            }
            WM_APP_HOTKEY => {
                push(Ev::Hotkey);
                handled
            }
            WM_WORKER => {
                // Không mang dữ liệu: lấy hết kết quả đang chờ của cửa sổ này.
                for (tag, payload) in take_posted(hwnd.0 as isize) {
                    push(Ev::Posted(tag, payload));
                }
                handled
            }
            WM_TIMER if wparam.0 == CLOCK_TIMER => {
                push(Ev::ClockTick);
                handled
            }
            WM_TIMER if wparam.0 == PANIC_TIMER => {
                push(Ev::TestPanic);
                handled
            }
            WM_TIMER if wparam.0 == PANEL_TIMER => {
                // Timer một lần.
                unsafe {
                    let _ = KillTimer(Some(hwnd), PANEL_TIMER);
                }
                push(Ev::PanelTick);
                handled
            }
            WM_TIMER if wparam.0 == REBROADCAST_TIMER => {
                // Timer một lần.
                unsafe {
                    let _ = KillTimer(Some(hwnd), REBROADCAST_TIMER);
                }
                push(Ev::Rebroadcast);
                handled
            }
            WM_DPICHANGED => {
                push(Ev::DisplayChanged);
                handled
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                push(Ev::DisplayChanged);
                None
            }
            // Đổi giờ hệ thống / thức dậy sau ngủ: đồng hồ vẽ lại và hẹn lại timer phút ngay (Phase0 M6).
            WM_TIMECHANGE => {
                push(Ev::ClockTick);
                None
            }
            WM_POWERBROADCAST if matches!(wparam.0 as u32, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) => {
                push(Ev::ClockTick);
                // Máy thức dậy: island luôn hiện lại dù trước đó bị ẩn (quên phím tắt vẫn lấy lại được).
                push(Ev::Resume);
                None
            }
            // Hết phiên (đăng xuất/tắt máy/Restart Manager): tiến trình có thể bị dừng ngay sau khi
            // trả lời, vòng lặp chính có thể không chạy nữa — khôi phục đồng bộ ở đây
            // (hiện taskbar bằng ShowWindowAsync: Explorer treo không giữ chân việc tắt máy).
            WM_QUERYENDSESSION => {
                restore_taskbar_for_session_end();
                log_line("query_end_session restored");
                Some(LRESULT(1))
            }
            WM_ENDSESSION => {
                if wparam.0 != 0 {
                    restore_taskbar_for_session_end();
                    // File ghi âm chỉ phát được khi đã đóng.
                    let _ = windypill_platform::recorder::stop();
                    let _ = windypill_platform::screen_recorder::stop();
                    log_line("end_session restored");
                } else if restored.load(std::sync::atomic::Ordering::SeqCst) {
                    // Phiên không kết thúc nhưng đã khôi phục ở WM_QUERYENDSESSION: thoát gọn.
                    log_line("end_session cancelled quit");
                    unsafe { PostQuitMessage(0) };
                }
                handled
            }
            m if m == taskbar_created => {
                if !SUPPRESS_TASKBAR_CREATED.with(|s| s.get()) {
                    push(Ev::TaskbarCreated);
                }
                handled
            }
            _ => None,
        }
    }));

    // 5. AppBar trước, khay sau: ABM_SETPOS làm Explorer đưa Shell_TrayWnd của nó lên trên
    //    cửa sổ khay của mình; nếu phát TaskbarCreated trước thì app trả lời muộn sẽ gửi icon cho Explorer.
    let mut appbar = match AppBar::register(island.hwnd(), WM_APPBAR) {
        Ok(bar) => Some(bar),
        Err(e) => {
            log_line(&format!("appbar_register_failed {e}"));
            None
        }
    };
    if let Some(bar) = &mut appbar {
        match bar.set_rect(floating_appbar_rect(monitor)) {
            Ok(r) => log_line(&format!("appbar_rect left={} top={} right={} bottom={}", r.left, r.top, r.right, r.bottom)),
            Err(e) => log_line(&format!("appbar_set_rect_failed {e}")),
        }
    }
    log_line("stage=appbar_set");
    log_work_area("after_appbar");
    // TaskbarCreated do chính mình phát tới island (cùng luồng, đồng bộ) không phải Explorer khởi động lại.
    SUPPRESS_TASKBAR_CREATED.with(|s| s.set(true));
    let tray = TrayHost::start(Box::new(|| push(Ev::TrayChanged)));
    SUPPRESS_TASKBAR_CREATED.with(|s| s.set(false));
    let tray = tray?;
    log_line("stage=tray_started");

    let mut app = App { island, appbar, tray, monitor, scale, user_visible: true, fullscreen: false, text_focus: false, capturing: false, logged_icon_count: 0, reshown_count: 0, chord: None, app_icons: AppIcons::default(), sys_items: Vec::new(), sys_svgs: Vec::new(), volume: None, look, tray_menu_watch: None, panels: Panels::new(system_opener(hwnd.0 as isize)), bt_present: false, bt_state: None, bt_reading: false, bt_dirty: false, wifi_internet: WifiInternet::default(), panel_timer: None, list: AppList::new(), watch, seeding: false, seeded_once: false, reseed_again: false, last_seed: None, windows_dirty: false, hotkey_ok: false, modules: load_modules(), footer: load_footer(), dash_active: false, hover_pending: None, hover_sent: None, pill_thumbs: Vec::new(), capture_hidden: None, board: windypill_platform::load_board(), files_pending: None, icons: dashboard::IconBook::new(), notifs: Vec::new(), badge_read_at: None, badge_keys: Vec::new(), toast_pending: false, user_timer: None, prefs: load_prefs(), user_deadline: None, shutdown_at: None, stopwatch: Stopwatch::default(), rec: RecState::default(), screen_rec: Default::default(), cluster_keys: Vec::new(), colors: ColorHistory::default(), ocr_busy: false, ai_alert: None, shelf: Vec::new(), media: Default::default() };
    app.refresh_tray();
    app.refresh_system();
    // Icon Bluetooth hiện khi luồng phụ báo có adapter và đọc xong trạng thái (WinRT chặn, không làm chậm khởi động).
    run_in_background(hwnd.0 as isize, TAG_BT_PRESENT, btsys::adapter_present);
    app.update_clock();
    // Lịch tắt đặt từ lần chạy trước (nếu còn) hiện lại đếm ngược.
    app.sync_shutdown();
    let alert_to = hwnd.0 as isize;
    windypill_platform::claude_logs::watch(move |alert| windypill_platform::post_to(alert_to, TAG_AI_ALERT, alert));
    log_line(&format!("ready_ms={}", ms_since_process_creation()));
    unsafe { SetTimer(Some(hwnd), REBROADCAST_TIMER, REBROADCAST_AFTER_MS, None) };

    // 6. Hook bàn phím trên luồng riêng (phím công cụ Win+Shift+T / C, bắt phím cho ô nhập; chord ` + Space đã tắt)
    //    (sống tới hết vòng lặp; Drop dừng và chờ luồng).
    let chord = match ChordHook::install(hwnd, WM_APP_HOTKEY) {
        Ok(h) => {
            log_line(&format!("hotkey_thread_started tid={}", h.thread_id()));
            Some(h)
        }
        Err(e) => {
            log_line(&format!("hotkey_hook_failed {e}"));
            windypill_platform::toast::show("WindyPill", "Không bật được các phím Win+Shift");
            None
        }
    };
    app.chord = chord;
    // Alt+Space mở dashboard (hỏng thì mỗi lần mở dashboard thử lại và hiện lỗi). Danh sách cửa sổ liệt kê ở luồng
    // phụ (`win_info` chặn), sau đó shell hook giữ nó cập nhật.
    app.hotkey_ok = register_dashboard_hotkey(hwnd);
    if app.watch.is_some() {
        app.start_seed();
    }
    if test_panic {
        unsafe { SetTimer(Some(app.island.hwnd()), PANIC_TIMER, 3000, None) };
    }

    // 7. Vòng lặp: chờ message hoặc event Quit, không timer định kỳ. Khi island đang hiệu ứng:
    //    không chờ, vẽ một khung rồi DwmFlush (đợi tới lần compositor kế tiếp, ~ một nhịp màn hình).
    let mut msg = MSG::default();
    let (mut anim_start, mut anim_frames) = (None::<std::time::Instant>, 0u32);
    'outer: loop {
        let timeout = if app.island.animating() { 0 } else { INFINITE };
        let wait = unsafe { MsgWaitForMultipleObjectsEx(Some(events), timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        if wait == WAIT_OBJECT_0 {
            log_line("quit_event");
            break;
        }
        if wait == WAIT_FAILED {
            // Phase0 M8: không coi là có message (vòng lặp quay rỗng). Thoát theo đường dọn thường (guard trả taskbar).
            log_line(&format!("wait_failed {:#x}", unsafe { GetLastError() }.0));
            break;
        }
        #[cfg(debug_assertions)]
        if wait.0 == WAIT_OBJECT_0.0 + 1 {
            use windypill_core::geometry::PillState;
            let next = if app.island.state() == PillState::Idle { PillState::Expanded } else { PillState::Idle };
            app.island.set_state(next);
        }
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'outer;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let mut handled_any = false;
        while let Some(ev) = pop() {
            app.handle(ev, guard);
            // Bảng có thể vừa xem trước/lưu giao diện, hoặc vừa đóng khi chưa áp dụng (trả giao diện đã lưu).
            app.apply_panel_actions();
            app.sync_capture();
            handled_any = true;
        }
        if handled_any {
            // Danh sách cửa sổ mới cho dashboard, icon, dọn khi dashboard vừa đóng.
            app.after_events();
            // Bảng có thể vừa có / hết hạn (lỗi, đang nối) hoặc vừa đóng.
            app.sync_panel_timer();
            // AppBar/hiện-ẩn có thể khiến Explorer đẩy taskbar của nó lên trên cửa sổ khay của mình.
            app.tray.reassert_topmost();
        }
        if app.island.animating() {
            let start = *anim_start.get_or_insert_with(std::time::Instant::now);
            anim_frames += 1;
            if !app.island.tick() {
                log_line(&format!("anim frames={anim_frames} ms={}", start.elapsed().as_millis()));
                anim_start = None;
                anim_frames = 0;
            } else {
                unsafe {
                    let _ = DwmFlush();
                }
            }
        }
        // Bảng vừa đóng: trả RAM khi hiệu ứng đóng đã xong (không đợi thêm, không timer).
        if !app.island.animating() && app.panels.take_trim_pending() {
            trim_working_set();
            log_line("panel_closed trim_working_set");
        }
        // Mất GPU → island đã dựng lại đồ hoạ; đưa lại icon khay từ bản sao HICON của mình.
        if app.island.take_gfx_rebuilt() {
            log_line("gfx_rebuilt reload_tray_icons");
            app.refresh_tray();
            // Bitmap icon app cũng mất: gửi lại cho dashboard đang mở.
            app.icons.forget_sent();
            app.sync_icons();
        }
    }

    unregister_dashboard_hotkey(hwnd);
    // Đang ghi âm / quay mà thoát: đóng file để bản ghi phát được.
    let _ = recorder::stop();
    let _ = screen_recorder::stop();
    windypill_platform::media_dl::cancel();
    windypill_platform::file_drop::revoke(hwnd);

    // Thứ tự dọn: AppBar → island → khay; taskbar do guard khôi phục ở main.
    // Kết quả việc nền chưa lấy (và bảng đang mở) bỏ trước khi huỷ cửa sổ island.
    discard_posted(hwnd.0 as isize);
    app.appbar = None;
    // Cửa sổ soạn chữ (nếu đang mở) đóng trước khi dọn phần còn lại.
    editor::close();
    drop(app);
    Ok(())
}

#[cfg(test)]
mod wifi_internet_tests {
    use super::WifiInternet;

    /// Review M3: giãn lại khi bảng Wi-Fi đóng → không còn chấm than cũ; lượt đọc cũ không đè tin mới hơn.
    #[test]
    fn stale_internet_state_is_dropped() {
        let mut w = WifiInternet { value: Some(false), seq: 0 };
        let first = w.expanding(false);
        assert_eq!(w.value, None, "stale '!' dropped before the expand-time draw");
        assert!(w.current(first));
        // Tin của bảng Wi-Fi tới trước kết quả đọc lúc giãn: kết quả đó cũ.
        w.panel_reading();
        assert!(!w.current(first));
        // Lượt giãn sau làm lượt trước cũ.
        let a = w.expanding(false);
        let b = w.expanding(false);
        assert!(!w.current(a) && w.current(b));
        // Bảng Wi-Fi đang mở: giữ giá trị của bảng.
        w.value = Some(false);
        w.expanding(true);
        assert_eq!(w.value, Some(false));
    }
}

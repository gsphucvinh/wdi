//! Island: viên thuốc (nền màu/độ đục theo `set_appearance`, mặc định đen 80%) ở mép trên; giãn khi rê chuột 300 ms; mở bảng hệ thống dưới hàng 1.
//!
//! Toạ độ "khung" (`Inner::window`, cỡ `window_size_max`, căn giữa ở mép trên) là gốc của mọi hàm hình học;
//! hai cửa sổ thật chỉ chiếm phần cần thiết của khung:
//! - **Cửa sổ vẽ** (`visual`): xuyên chuột (`WS_EX_LAYERED | WS_EX_TRANSPARENT`), giữ target
//!   DirectComposition và surface duy nhất cỡ khung (tạo một lần theo DPI). Cửa sổ rộng bằng khung, cao
//!   `window_height_for(from, to)` trong lúc hiệu ứng và `window_height_for(hình, hình)` lúc đứng yên
//!   (đổi bằng `SWP_NOREDRAW | SWP_NOCOPYBITS`, không tạo lại surface).
//! - **Cửa sổ nhận chuột** (`hwnd`, cái app thấy): không vẽ gì (`WS_EX_NOREDIRECTIONBITMAP`, không content),
//!   cửa sổ đúng bằng hình chữ nhật bao viên thuốc đang vẽ (mỗi khung hiệu ứng đặt lại), vùng
//!   (`SetWindowRgn`) bo góc theo viên thuốc — nên không bao giờ chặn chuột ngoài viên thuốc, kể cả lề
//!   shadow. Vùng không cắt hình vì cửa sổ này không có hình.
//!
//! Hiệu ứng: spring giữa hai `Shape` bất kỳ (`ShapeAnim`), độ đậm nội dung theo tiến độ chuyển trạng thái
//! (`Fade`, xem `island_anim::alphas`). Vòng lặp chính gọi `tick` mỗi khung (nhịp `DwmFlush`); lúc nghỉ
//! không vẽ, không timer.
//!
//! Tái nhập: WndProc chỉ dịch message thành `WinMsg`. Nếu trạng thái đang được mượn (một hàm của `Island`
//! đang chạy và gọi Win32 gửi message đồng bộ: `SetWindowRgn`, `SetForegroundWindow`, `SetCapture`…),
//! message vào hàng đợi và được xử lý ngay khi hàm đó xong, trước khi nhả trạng thái. Callback của app
//! chỉ được gọi khi đã nhả trạng thái (hàng `outbox`).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Instant;

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CreateRoundRectRgn, GetMonitorInfoW, MonitorFromRect, SetWindowRgn, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_LBUTTON, VK_BACK,
    VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetAncestor, GetCursorPos, WindowFromPoint, GA_ROOT, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, IsWindow,
    IsWindowVisible, KillTimer, LoadCursorW, RegisterClassW, SetForegroundWindow, SetLayeredWindowAttributes,
    SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_USERDATA, GWL_EXSTYLE, HTTRANSPARENT, HWND_TOPMOST,
    IDC_ARROW, LWA_ALPHA, MA_ACTIVATE, MA_NOACTIVATE, SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE, SWP_NOCOPYBITS,
    SC_CLOSE, SWP_NOMOVE, SWP_NOREDRAW, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, WM_CLOSE, WM_SYSCOMMAND, SW_SHOWNOACTIVATE, WA_INACTIVE, WM_ACTIVATE,
    WM_CAPTURECHANGED, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_NCDESTROY, WM_NCHITTEST, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windypill_core::appearance::Appearance;
use windypill_core::auto_hide::{Activity, AutoHide, Cmd, COLLAPSE_MS, REVEAL_MS};
use windypill_core::leave_guard::LeaveGuard;
use windypill_core::pill_clock::PillTool;
use windypill_core::geometry::{clock_offset_dip, clock_rect_for, set_row_floor_dip, 
    countdown_rect, app_pitch, app_slot, apps_edge_px, apps_max_scroll, apps_region, clock_wide, expanded_w_dip, set_clock_wide, set_timer_ext_dip, APP_ICON_GAP_DIP,
    badge_ext_for, badge_slot, set_badge_ext_dip, BADGE_GAP_DIP, BADGE_MAX_APPS, dashboard_content_max_px, dip_to_px, hit_test, hit_test_shown, idle_region, lerp_shape, panel_content_rect,
    pill_rect, set_row_height_dip, shape_expanded, shape_for_panel, shape_idle_for, shape_line,
    window_size_for_dashboard, Hit, PillState, Rect, Shape,
};
use windypill_core::island_anim::{alphas, ClockSlide, wheel_scroll, window_plan, Alphas, LIVE_ALPHA};
use windypill_core::log;
use windypill_core::panel::dashboard::{cluster_id, thumb_close_id, thumb_id};
use windypill_core::panel::layout::{
    board_motion, cell_by_key, cell_key, follow_selection, zoom_between, DropSpot, Motion, layout_dashboard, layout_panel_with, slider_track, DASH_VIEWPORT_DIP, slider_value_at, PanelLayout, PANEL_MAX_DIP,
};
use windypill_core::panel::tips::{self, Tip, TipCmd, TipHover, TIP_MS};
use windypill_core::panel::widgets::{Row, BOARD_BG};
use windypill_core::panel::{EditKey, PanelInput, PanelKind, WidgetId};
use windypill_core::spring::{spring_progress, SpringSpec};
use windypill_core::tray_proto::MouseButton;

use crate::gfx::{Frame, Gfx, PanelFrame};
use crate::panel_draw::DragView;
use crate::panel_draw::dot_slots;
use crate::thumbs::{strip_frame_px, Strip, StripGeom};

const CLASS_NAME: PCWSTR = w!("WindyPillIsland");
const VISUAL_CLASS_NAME: PCWSTR = w!("WindyPillIslandVisual");
/// Nằm trong `Win32_UI_Controls` của windows-rs; khai báo tại chỗ để khỏi bật cả feature đó.
const WM_MOUSELEAVE: u32 = 0x02A3;
/// `CF_UNICODETEXT`.
const CF_UNICODETEXT: u32 = 13;
const HOVER_TIMER: usize = 1;
const HOVER_MS: u32 = 300;
/// Chuột rời bảng: giữ thêm 0,8 giây rồi đóng (timer một lần).
const LEAVE_TIMER: usize = 2;
const LEAVE_MS: u32 = 800;
/// Mở rộng: chuột ở trong cửa sổ nhưng ngoài viên thuốc (viền khử răng cưa, dải sát mép trên) quá lâu → thu.
const GRACE_TIMER: usize = 3;
const GRACE_MS: u32 = 150;
/// Tự ẩn (`auto_hide::AutoHide`): idle 2 s không tương tác → vạch; chuột trên vạch 300 ms → idle. Một lần.
/// Công khai cho script của demo (gửi `WM_TIMER` thay cho chờ chuột thật).
pub const COLLAPSE_TIMER: usize = 4;
pub const REVEAL_TIMER: usize = 5;
/// Cụm icon app tự cuộn khi con trỏ sát mép trái/phải cụm: một khung mỗi 16 ms, chỉ chạy khi còn icon để cuộn.
const EDGE_TIMER: usize = 6;
const EDGE_MS: u32 = 16;
/// Giãn (idle → mở rộng/bảng, bảng cao lên): nảy nhẹ. Thu về idle: nhanh, gần như không nảy.
/// Bảng thấp xuống / về mở rộng: giữa hai cái.
const EXPAND_SPRING: SpringSpec = SpringSpec { damping_ratio: 0.72, duration_s: 0.50 };
const COLLAPSE_SPRING: SpringSpec = SpringSpec { damping_ratio: 0.92, duration_s: 0.34 };
const SHRINK_SPRING: SpringSpec = SpringSpec { damping_ratio: 0.88, duration_s: 0.38 };

/// Hiệu ứng lật trang: ngắn hơn 200 ms (đổi trang trong 180 ms), trượt dọc 14 DIP.
const FLIP_S: f64 = 0.18;
const FLIP_SLIDE_DIP: f32 = 14.0;
/// Id giả (không thuộc model) của chấm trang: chấm `i` = `DOT_BASE + i`. Click → `PanelInput::Page(chênh lệch)`.
const DOT_BASE: u32 = 0x7_0000;
/// Một nấc con lăn (`WHEEL_DELTA`) = một trang; chạm / con lăn mịn cộng dồn tới đủ một nấc.
const WHEEL_NOTCH: i32 = 120;

pub type HitCallback = Box<dyn FnMut(Hit, MouseButton, i16, i16)>;
pub type MessageHook = Box<dyn FnMut(u32, WPARAM, LPARAM) -> Option<LRESULT>>;

/// Một icon khay: `id` ổn định của icon (click trả về id này), `key` ổn định cho cùng một hình,
/// `hicon` chỉ cần sống trong lúc gọi `set_tray_icons`.
#[derive(Clone, Copy, Debug)]
pub struct IconImage {
    pub id: u64,
    pub key: u64,
    pub hicon: isize,
}

#[doc(hidden)]
#[derive(Clone, Copy, Debug)]
pub struct IslandDebug {
    pub state: PillState,
    pub shape: Shape,
    pub animating: bool,
    pub scroll: i32,
    pub viewport: i32,
    pub hover: Option<Hit>,
    pub focus: bool,
    pub hold_open: bool,
    pub leave_armed: bool,
    /// Timer tự ẩn 2 s / hiện lại 300 ms đang chạy.
    pub collapse_armed: bool,
    pub reveal_armed: bool,
    /// Cửa sổ nhận chuột đã đặt (toạ độ khung) và bán kính góc của vùng bo.
    pub region: Option<(Rect, i32)>,
    /// Khung (toạ độ màn hình): gốc toạ độ của hình học, cỡ `window_size_max`.
    pub window: Rect,
    /// Cửa sổ nhận chuột thật (`GetWindowRect`, toạ độ màn hình).
    pub input: Rect,
    /// Cửa sổ vẽ thật (`GetWindowRect`, toạ độ màn hình).
    pub visual: Rect,
}

/// Nền để vẽ theo giao diện đã chọn: (màu, độ đục, có phải kính).
fn fill_of(a: &Appearance) -> ((u8, u8, u8), f32, bool) {
    let (rgb, alpha) = windypill_core::appearance::pill_fill(a.color, a.opacity, a.brightness);
    (rgb, alpha, a.color.is_glass())
}

struct ShapeAnim {
    from: Shape,
    to: Shape,
    spec: SpringSpec,
    start: Instant,
}

/// Chuyển trạng thái đang chạy: độ đậm nội dung theo tiến độ `p` của spring `spec`.
struct Fade {
    from: PillState,
    spec: SpringSpec,
    start: Instant,
    p: f32,
    /// Bảng cũ đang đậm bao nhiêu lúc bắt đầu (dưới 1 khi nó chưa kịp hiện hết).
    shown: f32,
}

#[derive(Clone)]
struct PanelData {
    kind: PanelKind,
    rows: Vec<Row>,
    layout: PanelLayout,
    scroll: i32,
}

/// Kiểu chuyển cảnh vùng trang.
#[derive(Clone, Copy)]
enum Turn {
    /// Lật trang: trang cũ trượt đi `-dir`, trang mới trượt vào từ `dir`.
    Page(i8),
    /// Mở (`true`) / đóng folder hay màn con của lưới Tiện ích: phóng và hoà quanh tâm (toạ độ khung nhìn).
    Zoom(bool, (i32, i32)),
}

/// Chuyển cảnh đang chạy (chỉ phần vùng trang được vẽ chồng hai nội dung).
struct Flip {
    old: PanelData,
    turn: Turn,
    start: Instant,
    /// Tiến độ 0..=1 (đã làm mượt) của khung vẽ cuối.
    p: f32,
    /// Trang cũ đang đậm bao nhiêu lúc bắt đầu (lật nhanh khi lượt trước chưa xong).
    shown: f32,
}

/// Message đã dịch từ WndProc. Toạ độ chuột là toạ độ màn hình (cửa sổ nhận chuột dời theo hình viên thuốc,
/// nên toạ độ client đổi gốc mỗi khung; `Inner::to_frame` đưa về toạ độ khung).
#[derive(Clone, Copy, Debug)]
enum WinMsg {
    Move(i32, i32),
    Leave,
    Timer(usize),
    Down(MouseButton, i32, i32),
    Up(MouseButton, i32, i32),
    Wheel(i32, i32, i16),
    Char(u16),
    Key(u16),
    Activate(bool),
    CaptureLost,
    /// Alt+F4: `WM_CLOSE` hoặc `WM_SYSCOMMAND(SC_CLOSE)` (đã nuốt, cửa sổ không bị huỷ).
    Close,
}

/// Kéo sang phải tối thiểu bấy nhiêu DIP trên đồng hồ thì tính là vuốt.
const SWIPE_DIP: f32 = 40.0;
/// Hiệu ứng vuốt: một lượt quét sáng chạy trọn trong `SWIPE_FX_S` giây khi cú vuốt đủ ngưỡng (không bám theo tay).
const SWIPE_FX_S: f64 = 0.75;
/// Ô lưới trượt / nảy sau khi đổi chỗ (giây); mở / đóng folder (giây); bóng kéo "nhấc lên" (giây).
const GLIDE_S: f64 = 0.24;
const ZOOM_S: f64 = 0.22;
const LIFT_S: f64 = 0.12;
/// Kéo một món trên trang Tiện ích: ngưỡng bắt đầu, nhịp (nhanh lúc đang nhấc, thường lúc tự cuộn), bề cao vùng
/// mép (DIP), bước cuộn (DIP).
const DRAG_DIP: f32 = 6.0;
const DRAG_TIMER: usize = 8;
const DRAG_TICK_MS: u32 = 30;
/// Nhịp viền của ô tool đang chạy: chỉ đặt khi bảng đang mở có ô như vậy.
const PULSE_TIMER: usize = 9;
const PULSE_TICK_MS: u32 = 40;
/// Gợi ý khi rê: một lần, chỉ đặt khi con trỏ vào mục có gợi ý.
const TIP_TIMER: usize = 10;
const LIFT_TICK_MS: u32 = 15;
const DRAG_EDGE_DIP: f32 = 24.0;
const DRAG_STEP_DIP: f32 = 8.0;

/// Lượt quét sáng đang chạy: bắt đầu lúc nào, thời gian đã chạy 0..=1 của khung vẽ cuối.
#[derive(Clone, Copy)]
struct SwipeFx {
    start: Instant,
    t: f32,
}

/// Các ô lưới đang chuyển động sau khi hàng đổi.
struct Glide {
    moves: Vec<(WidgetId, Motion)>,
    start: Instant,
    /// Tiến độ 0..=1 (đã làm mượt) của khung vẽ cuối.
    p: f32,
}

fn ease_out(t: f64) -> f32 {
    (1.0 - (1.0 - t).powi(3)) as f32
}

/// Đang giữ chuột trái trên một món kéo được.
#[derive(Clone, Copy)]
struct TileDrag {
    src: WidgetId,
    from: (i32, i32),
    at: (i32, i32),
    active: bool,
    /// Lúc bắt đầu kéo (bóng phóng dần trong `LIFT_S`).
    since: Instant,
}

impl TileDrag {
    fn lift(&self) -> f32 {
        ease_out((self.since.elapsed().as_secs_f64() / LIFT_S).min(1.0))
    }
}

/// Việc cần báo cho app, gọi sau khi đã nhả trạng thái.
enum Out {
    Hit(Hit, MouseButton, i16, i16),
    Expand,
    Input(PanelInput),
    Closed,
    Wheel(Hit, i16),
    Focus(bool),
    /// Chuột phải lên thân viên thuốc: toạ độ màn hình.
    ContextMenu(i32, i32),
    /// Giữ chuột trái trên đồng hồ, kéo sang phải rồi thả.
    ClockSwipe,
    /// Bấm vào số của tool đang chạy cạnh đồng hồ.
    PillTool,
    /// Kéo một widget của Kệ file ra khỏi island (app đưa file cho OLE kéo thả).
    FileDrag(WidgetId),
    /// Widget của bảng dưới con trỏ đổi (`None` = không trên widget nào / rời island).
    Hover(Option<WidgetId>),
    /// Island tự bỏ dải thumbnail mà app không yêu cầu (đổi DPI / màn hình, mọi cửa sổ đích đã đóng, đăng ký thất
    /// bại): model dashboard phải thôi giữ mở / coi như dải chưa hiện.
    ThumbsGone,
}

#[derive(Default)]
struct Callbacks {
    on_thumbs_gone: Option<Box<dyn FnMut()>>,
    on_hit: Option<HitCallback>,
    on_expand: Option<Box<dyn FnMut()>>,
    on_input: Option<Box<dyn FnMut(PanelInput)>>,
    on_closed: Option<Box<dyn FnMut()>>,
    on_wheel: Option<Box<dyn FnMut(Hit, i16)>>,
    on_focus: Option<Box<dyn FnMut(bool)>>,
    on_context_menu: Option<Box<dyn FnMut(i32, i32)>>,
    on_clock_swipe: Option<Box<dyn FnMut()>>,
    on_pill_tool: Option<Box<dyn FnMut()>>,
    on_file_drag: Option<Box<dyn FnMut(WidgetId)>>,
    on_hover: Option<Box<dyn FnMut(Option<WidgetId>)>>,
    hook: Option<MessageHook>,
}

struct Inner {
    hwnd: HWND,
    visual: HWND,
    /// None sau khi mất thiết bị mà dựng lại chưa được: lần vẽ kế tiếp thử lại.
    gfx: Option<Gfx>,
    /// Gfx vừa được dựng lại (bitmap icon khay đã mất): app cần đưa lại icon.
    gfx_rebuilt: bool,
    /// Nền viên thuốc (màu, độ đục) theo `set_appearance`; đặt lại cho Gfx mới sau khi dựng lại.
    fill: ((u8, u8, u8), f32, bool),
    /// Giao diện đã kẹp (vạch: dày, rộng; tự ẩn).
    look: Appearance,
    /// Luật tự ẩn / toàn màn hình; lệnh của nó chạy ở `apply`, trạng thái báo lại ở `sync_auto`.
    auto: AutoHide,
    /// Menu chuột phải của app đang mở (`set_menu_open`): coi như đang tương tác.
    menu_open: bool,
    /// Vừa chuyển chuột phải cho app khay (menu của nó có thể đang mở, `set_tray_menu_open`): cũng là tương tác.
    /// Island tự thôi khi chuột quay lại (rê tới chỗ khác chỗ đã bấm, nhấn nút, lăn).
    tray_menu: bool,
    /// Toạ độ khung của chuột lúc đặt `tray_menu` (WM_MOUSEMOVE giả do Windows phát tại chỗ cũ không tính).
    tray_menu_at: Option<(i32, i32)>,
    scale: f32,
    window: Rect,
    state: PillState,
    /// Hình đang vẽ (DIP).
    shape: Shape,
    anim: Option<ShapeAnim>,
    /// Tiến độ của `anim` ở khung vẽ cuối, và chỗ đồng hồ đang vẽ.
    anim_p: f32,
    clock_slide: ClockSlide,
    /// Độ cuộn của lưới Tiện ích lúc mở folder: đóng folder thì trả lại.
    board_scroll: Option<i32>,
    fade: Option<Fade>,
    /// Bảng của trạng thái `Panel` hiện tại.
    panel: Option<PanelData>,
    /// Bảng cũ đang mờ đi (đổi/đóng bảng), bỏ khi hiệu ứng xong.
    fading: Option<PanelData>,
    /// Cao tối đa (px) khung nhìn của dashboard: 60% vùng làm việc của màn hình chứa island, trừ hàng 1 + lề.
    dash_max_px: i32,
    /// Dải thumbnail DWM đang hiện (chỉ khi dashboard mở); drop = huỷ mọi thumbnail.
    strip: Option<Strip>,
    /// Khoá icon app của dải (cho ô thu nhỏ); khoá các icon app đã nạp (giữ lại khi khay đổi).
    thumb_icon: Option<u64>,
    app_icon_keys: Vec<u64>,
    /// Chấm trang: (trang hiện tại, tổng) do app đặt (`set_page`).
    page: Option<(usize, usize)>,
    /// Hướng lật trang đã báo (`set_page`) chờ hàng mới (`set_panel_rows`) để bắt đầu hiệu ứng.
    flip_pending: Option<i8>,
    flip: Option<Flip>,
    /// Con lăn cộng dồn chưa đủ một nấc (đổi trang).
    wheel_acc: i32,
    /// Con lăn cộng dồn chưa đủ một nấc (cuộn cụm icon app).
    wheel_apps: i32,
    /// Huy hiệu thông báo ở idle: (khoá icon app, số), tối đa `BADGE_MAX_APPS`.
    badges: Vec<(u64, usize)>,
    /// Icon huy hiệu đang rê chuột (chỉ số trong `badges`).
    badge_hover: Option<usize>,
    /// Mọi app đang mở (khoá icon, số thông báo) ở cụm trái hàng 1 khi giãn / mở bảng, và độ cuộn ngang (px).
    apps: Vec<(u64, usize)>,
    apps_scroll: i32,
    apps_hover: Option<usize>,
    /// Timer tự cuộn mép đang chạy.
    edge_armed: bool,
    /// Mốc bắt đầu nhịp (`Some` = `PULSE_TIMER` đang chạy) và độ sáng viền đang vẽ.
    pulse_since: Option<Instant>,
    pulse: f32,
    /// Đếm ngược Hẹn giờ đang chạy ("" = không có).
    countdown: String,
    /// Tool của số đang hiện (`countdown` khác rỗng).
    countdown_tool: PillTool,
    /// Widget bảng đã báo cho `on_hover` lần trước.
    hover_sent: Option<WidgetId>,
    tip: TipHover,
    /// Vùng nhận chuột đã đặt (toạ độ khung; tránh đặt lại cùng một vùng). Cửa sổ nhận chuột
    /// đúng bằng hình chữ nhật của vùng.
    region: Option<(Rect, i32)>,
    /// Chiều cao cửa sổ vẽ đã đặt (px); 0 = chưa đặt.
    visual_h: i32,
    /// Ô khay theo thứ tự: id icon và khoá bitmap, luôn đi cặp (icon nạp lỗi bỏ cả cặp).
    tray_ids: Vec<u64>,
    tray: Vec<u64>,
    sys: Vec<String>,
    /// Bảng ứng với từng icon hệ thống (cùng thứ tự `sys`), để tô sáng icon của bảng đang mở.
    sys_kinds: Vec<Option<PanelKind>>,
    clock: String,
    date: String,
    hover: Option<Hit>,
    /// Nút chuột đang nhấn và chỗ nhấn: click chỉ phát khi thả trên cùng chỗ.
    pressed: Option<(MouseButton, Hit)>,
    /// Thanh trượt đang kéo (đã `SetCapture`).
    drag: Option<WidgetId>,
    /// Đang giữ chuột trái trên đồng hồ (đã capture): toạ độ x lúc nhấn.
    swipe: Option<i32>,
    /// Cú vuốt đang giữ đã phát hiệu ứng.
    swipe_played: bool,
    swipe_fx: Option<SwipeFx>,
    tile_drag: Option<TileDrag>,
    /// Đang giữ chuột trái trên widget của Kệ file: (widget, chỗ nhấn). Kéo xa thì thành Out::FileDrag.
    file_drag: Option<(WidgetId, (i32, i32))>,
    glide: Option<Glide>,
    /// Món vừa thả (khoá ô, con trỏ lúc thả): hàng mới tới thì nó bay từ con trỏ về chỗ.
    dropped: Option<(String, (i32, i32))>,
    /// Toạ độ chuột cuối cùng trong cửa sổ (None khi đã rời).
    cursor: Option<(i32, i32)>,
    tracking: bool,
    hover_pending: bool,
    /// Sau khi mở app/cửa sổ từ bảng, chuột còn nằm trên viên thuốc không được tự dãn dài lại: chỉ hết chặn khi
    /// chuột ra khỏi viên thuốc (hoặc rời cửa sổ).
    hover_block: bool,
    /// Chuột đã vào viên thuốc trong lần mở bảng này (bảng mở bằng phím lúc chuột ở xa thì chưa).
    leave_guard: LeaveGuard,
    leave_armed: bool,
    grace_armed: bool,
    hold_open: bool,
    /// App đang ghi âm: không tự thu về vạch.
    recording: bool,
    /// Island đang nhận phím (ô nhập mở).
    focus: bool,
    /// Cửa sổ foreground trước khi island nhận phím: trả lại khi thôi.
    prev_foreground: HWND,
    /// Đã tạm bỏ `WS_EX_NOACTIVATE` vì Windows không cho kích hoạt.
    dropped_noactivate: bool,
    /// Nửa đầu của cặp UTF-16 từ `WM_CHAR`.
    high_surrogate: Option<u16>,
    /// `WM_MOUSEACTIVATE` đọc ô này: true khi island cần nhận phím.
    activatable: Rc<Cell<bool>>,
    outbox: VecDeque<Out>,
}

struct Shared {
    st: RefCell<Inner>,
    /// Message tới khi `st` đang được mượn.
    queue: RefCell<VecDeque<WinMsg>>,
    cbs: RefCell<Callbacks>,
    activatable: Rc<Cell<bool>>,
    flushing: Cell<bool>,
}

pub struct Island {
    shared: Box<Shared>,
}

/// Esc đang được giữ (island có thể không nhận phím lúc đang kéo).
fn escape_down() -> bool {
    unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE.0)) < 0 }
}

/// Phím sửa của ô nhập / ô tìm. `ctrl`: Ctrl đang giữ (Ctrl+Enter mở thư mục chứa file của dashboard).
fn edit_key(vk: u16, ctrl: bool) -> Option<EditKey> {
    Some(match vk {
        v if v == VK_RETURN.0 && ctrl => EditKey::CtrlEnter,
        v if v == VK_UP.0 => EditKey::Up,
        v if v == VK_DOWN.0 => EditKey::Down,
        v if v == VK_TAB.0 => EditKey::Tab,
        v if v == VK_LEFT.0 => EditKey::Left,
        v if v == VK_RIGHT.0 => EditKey::Right,
        v if v == VK_HOME.0 => EditKey::Home,
        v if v == VK_END.0 => EditKey::End,
        v if v == VK_BACK.0 => EditKey::Backspace,
        v if v == VK_DELETE.0 => EditKey::Delete,
        v if v == VK_RETURN.0 => EditKey::Enter,
        v if v == VK_ESCAPE.0 => EditKey::Escape,
        _ => return None,
    })
}

/// Ô thumbnail `i` và có phải nút `×` không, theo id widget của model (`thumb_id` / `thumb_close_id`).
fn strip_cell_of(id: WidgetId) -> Option<(usize, bool)> {
    let (img, close) = (thumb_id(0).0, thumb_close_id(0).0);
    // Mỗi dải id của model rộng 0x1_0000 (`dashboard::RANGE`).
    match id.0 {
        v if (img..img + 0x1_0000).contains(&v) => Some(((v - img) as usize, false)),
        v if (close..close + 0x1_0000).contains(&v) => Some(((v - close) as usize, true)),
        _ => None,
    }
}
/// Chuột phải tại `hit` có mở menu của island không: thân viên thuốc thì có, icon app (cụm hàng 1, huy hiệu) thì
/// không — app tự hiện menu của icon đó.
fn island_menu_on_right(hit: Hit, on_app_icon: bool) -> bool {
    matches!(hit, Hit::Pill | Hit::PanelHead | Hit::PanelBody) && !on_app_icon
}

/// Ghép đơn vị UTF-16 của `WM_CHAR` thành ký tự in được (cặp surrogate tới thành hai message).
fn typed_char(high: &mut Option<u16>, unit: u16) -> Option<char> {
    let c = match unit {
        0xD800..=0xDBFF => {
            *high = Some(unit);
            return None;
        }
        0xDC00..=0xDFFF => {
            let h = high.take()?;
            char::decode_utf16([h, unit]).next()?.ok()?
        }
        _ => {
            *high = None;
            char::from_u32(unit as u32)?
        }
    };
    (!c.is_control()).then_some(c)
}

/// Cửa sổ gốc dưới con trỏ (`under`, có thể null) có phải một trong các cửa sổ của island (`ours`) không.
fn cursor_owned(under: HWND, ours: &[HWND]) -> bool {
    !under.is_invalid() && ours.contains(&under)
}

/// Lò xo cho một lần đổi hình: về idle / vào vạch thu nhanh; từ vạch hiện lại, to ra thì nảy; nhỏ lại
/// (không về idle) thì êm.
fn spring_for(from: Shape, to: Shape, to_state: PillState) -> SpringSpec {
    if to_state == PillState::Line {
        COLLAPSE_SPRING
    } else if to_state == PillState::Idle && from.lift > 0.5 {
        EXPAND_SPRING
    } else if to_state == PillState::Idle {
        COLLAPSE_SPRING
    } else if to.h >= from.h && to.w >= from.w {
        EXPAND_SPRING
    } else {
        SHRINK_SPRING
    }
}

impl Inner {
    fn animating(&self) -> bool {
        self.anim.is_some() || self.fade.is_some() || self.flip.is_some() || self.glide.is_some() || self.swipe_fx.is_some()
    }

    fn alphas(&self) -> Alphas {
        let (from, p, shown) = self.fade.as_ref().map_or((self.state, 1.0, 1.0), |f| (f.from, f.p, f.shown));
        alphas(from, self.state, p, self.shape, self.idle_shape().w, shown)
    }

    /// Cao tối đa (px) khung nhìn của bảng `kind`: dashboard theo 60% vùng làm việc, bảng khác `PANEL_MAX_DIP`.
    fn max_viewport_px(&self, kind: PanelKind) -> i32 {
        match kind {
            // Khung dashboard cố định: `DASH_VIEWPORT_DIP`, không quá trần 60% màn hình.
            PanelKind::Dashboard => self.dash_max_px.min(dip_to_px(DASH_VIEWPORT_DIP, self.scale)),
            _ => dip_to_px(PANEL_MAX_DIP, self.scale),
        }
    }

    /// Bố cục của bảng `kind`: bề rộng theo hình của loại bảng (dashboard 540 DIP), `TrayGrid` theo số icon khay
    /// hiện có (không cắt theo cỡ hàng khay cũ).
    fn layout_rows(&self, kind: PanelKind, rows: &[Row]) -> PanelLayout {
        let width = panel_content_rect(shape_for_panel(kind, 0.0), self.scale).width();
        let max = self.max_viewport_px(kind);
        if kind == PanelKind::Dashboard {
            layout_dashboard(rows, width, self.scale, self.tray.len(), max).with_viewport(max)
        } else {
            layout_panel_with(rows, width, self.scale, self.tray.len(), max)
        }
    }

    /// Hình đứng yên của trạng thái hiện tại (đúng các hàm mà `Gfx` nhận ra để vẽ nét).
    fn rest_shape(&self) -> Shape {
        match self.state {
            PillState::Idle => self.idle_shape(),
            PillState::Expanded => shape_expanded(),
            PillState::Panel(kind) => {
                shape_for_panel(kind, self.panel.as_ref().map_or(0, |p| p.layout.viewport_height) as f32 / self.scale)
            }
            PillState::Line => self.line_shape(),
        }
    }

    /// Cửa sổ vẽ: tâm ngang (px khung) = tâm viên thuốc.
    fn center_x(&self) -> i32 {
        self.window.width() / 2
    }

    /// Đáy (px khung) của viên thuốc đang vẽ (làm tròn lên): gốc của dải thumbnail.
    fn dashboard_bottom(&self) -> i32 {
        pill_rect(self.shape, self.scale, false).0.bottom.ceil() as i32
    }

    /// Bố cục dải thumbnail theo hình đang vẽ.
    fn strip_geom(&self) -> Option<StripGeom> {
        self.strip.as_ref().map(|s| s.geom(self.dashboard_bottom(), self.center_x()))
    }

    /// Dải thumbnail chỉ tồn tại khi dashboard đang mở (không vẽ lúc đang mờ vào/ra).
    fn strip_live(&self) -> bool {
        self.strip.is_some() && matches!(self.state, PillState::Expanded | PillState::Panel(_))
    }

    /// Huỷ dải thumbnail (mọi `DwmUnregisterThumbnail`), thu cửa sổ vẽ về cỡ hình và vẽ lại. Gọi ở mọi đường
    /// đóng bảng, đổi trang, đổi màn, đổi DPI, ẩn island.
    fn hide_thumbs(&mut self) {
        if self.strip.take().is_none() {
            return;
        }
        self.sync_windows();
        self.redraw();
    }

    /// Đăng ký dải thumbnail cho `wids` trên cửa sổ vẽ (spike Task 1: ở cửa sổ nhận chuột thumbnail bị nền DComp che).
    fn show_thumbs(&mut self, wids: &[isize]) {
        // Dải cũ (nếu có) huỷ trước khi đăng ký dải mới: không bao giờ có hai bộ.
        let had = self.strip.take().is_some();
        if !matches!(self.state, PillState::Expanded | PillState::Panel(_)) || wids.is_empty() {
            if had {
                self.sync_windows();
                self.redraw();
            }
            if !wids.is_empty() {
                self.outbox.push_back(Out::ThumbsGone);
            }
            return;
        }
        let mut strip = Strip::show(self.visual, wids, self.scale);
        strip.icon = self.thumb_icon;
        if !strip.any_alive() {
            self.sync_windows();
            self.redraw();
            self.outbox.push_back(Out::ThumbsGone);
            return;
        }
        self.strip = Some(strip);
        // Cửa sổ vẽ phải đủ cao trước khi DWM đặt thumbnail.
        self.sync_windows();
        self.sync_thumbs(true);
        self.redraw();
    }

    /// Cập nhật thumbnail theo hình đang vẽ (đáy dashboard đổi trong lúc hiệu ứng) và huỷ cái của cửa sổ đã chết.
    /// Hết ô sống thì bỏ cả dải. `force`: gửi lại vị trí dù gốc không đổi.
    fn sync_thumbs(&mut self, force: bool) {
        if self.strip.is_none() {
            return;
        }
        if !self.strip_live() {
            self.hide_thumbs();
            return;
        }
        let Some(geom) = self.strip_geom() else { return };
        let Some(strip) = self.strip.as_mut() else { return };
        let died = strip.sync(&geom, force);
        if died && !strip.any_alive() {
            self.hide_thumbs();
            self.outbox.push_back(Out::ThumbsGone);
        }
    }

    /// Hit của dải thumbnail (ưu tiên hơn bảng): `×` của ô, ô, hoặc khoảng giữa các ô (vẫn thuộc island).
    fn strip_hit(&self, x: i32, y: i32) -> Option<Hit> {
        if !self.strip_live() || self.animating_shape() {
            return None;
        }
        let (strip, geom) = (self.strip.as_ref()?, self.strip_geom()?);
        for i in 0..strip.len() {
            if !strip.alive(i) {
                continue;
            }
            let Some(c) = geom.card(i) else { continue };
            if c.close.contains(x, y) {
                return Some(Hit::Panel(thumb_close_id(i)));
            }
            if c.card.contains(x, y) {
                return Some(Hit::Panel(thumb_id(i)));
            }
        }
        geom.bounds().contains(x, y).then_some(Hit::PanelBody)
    }

    /// Hình đang đổi (spring chạy): dải chỉ nhận chuột khi dashboard đứng yên.
    fn animating_shape(&self) -> bool {
        self.anim.is_some()
    }

    /// Chấm trang `i` dưới con trỏ (`x, y` toạ độ khung): chỉ khi bảng có chấm và đứng yên.
    fn dot_at(&self, x: i32, y: i32) -> Option<usize> {
        let (_, n) = self.page?;
        let p = self.panel.as_ref()?;
        if self.anim.is_some() || !matches!(self.state, PillState::Panel(_)) {
            return None;
        }
        let content = panel_content_rect(self.shape, self.scale);
        let page = Rect { bottom: content.top + p.layout.page_viewport_height(), ..content };
        dot_slots(page, n, self.scale).iter().position(|s| s.contains(x, y))
    }

    fn line_shape(&self) -> Shape {
        shape_line(&self.look, self.scale)
    }

    /// Viên thuốc idle theo giao diện hiện hành (rộng/cao cấu hình được; Expanded/Panel giữ 380 DIP).
    fn idle_shape(&self) -> Shape {
        shape_idle_for(&self.look)
    }

    /// Tương tác đang diễn ra và chuột có đang trên vạch không (cho `AutoHide::observe`).
    fn activity(&self) -> (Activity, bool) {
        let a = Activity {
            pointer: self.cursor.is_some(),
            open: matches!(self.state, PillState::Expanded | PillState::Panel(_)),
            text_focus: self.focus,
            dragging: self.drag.is_some(),
            menu_open: self.menu_open || self.tray_menu,
            recording: self.recording,
        };
        let on_line = self.state == PillState::Line && self.cursor.is_some_and(|(x, y)| self.hit(x, y) != Hit::Transparent);
        (a, on_line)
    }

    /// Báo trạng thái hiện tại cho máy tự ẩn và làm theo lệnh của nó tới khi ổn định
    /// (gọi sau mỗi lần xử lý trong `Shared::run`).
    fn sync_auto(&mut self) {
        // Mỗi vòng chỉ có thể vào/rời vạch một lần; 4 vòng là quá đủ.
        for _ in 0..4 {
            let (a, on_line) = self.activity();
            let cmds = self.auto.observe(self.state == PillState::Line, on_line, a);
            if cmds.is_empty() {
                return;
            }
            self.apply(cmds);
        }
    }

    fn apply(&mut self, cmds: Vec<Cmd>) {
        for c in cmds {
            match c {
                Cmd::ArmCollapse => self.set_timer(COLLAPSE_TIMER, COLLAPSE_MS),
                Cmd::CancelCollapse => self.kill_timer(COLLAPSE_TIMER),
                Cmd::ArmReveal => self.set_timer(REVEAL_TIMER, REVEAL_MS),
                Cmd::CancelReveal => self.kill_timer(REVEAL_TIMER),
                Cmd::EnterLine => {
                    log::line(&format!(
                        "line_enter from={:?} auto_hide={} fullscreen={}",
                        self.state,
                        self.auto.auto_hide(),
                        self.auto.fullscreen()
                    ));
                    match self.state {
                        PillState::Line => {}
                        PillState::Panel(_) => self.close_by_island(PillState::Line),
                        PillState::Idle | PillState::Expanded => {
                            let target = self.line_shape();
                            self.transition(PillState::Line, target);
                        }
                    }
                }
                Cmd::LeaveLine => {
                    log::line(&format!(
                        "line_leave auto_hide={} fullscreen={}",
                        self.auto.auto_hide(),
                        self.auto.fullscreen()
                    ));
                    if self.state == PillState::Line {
                        self.transition(PillState::Idle, self.idle_shape());
                    }
                }
            }
        }
    }

    /// Giao diện mới (đã kẹp): nền, hình vạch (đang ở vạch thì chạy spring sang hình mới), tự ẩn.
    fn set_look(&mut self, a: Appearance) {
        let fill = fill_of(&a);
        // Hàng 1 / viên thuốc kéo dài cao bằng idle; không đổi giữa chừng khi bảng hoặc viên thuốc kéo dài đang mở
        // (đóng về idle sẽ đặt lại, xem `close_panel`).
        if matches!(self.state, PillState::Idle | PillState::Line) {
            set_row_height_dip(a.pill_height_dip);
        }
        let old = std::mem::replace(&mut self.look, a);
        if self.fill != fill {
            self.fill = fill;
            if let Some(gfx) = self.gfx.as_mut() {
                gfx.set_fill(fill.0, fill.1, fill.2);
            }
            self.redraw();
        }
        if (old.line_thickness_px, old.line_width_dip) != (a.line_thickness_px, a.line_width_dip)
            && self.state == PillState::Line
        {
            let target = self.line_shape();
            self.animate_to(target, SHRINK_SPRING);
        }
        if (old.pill_width_dip, old.pill_height_dip) != (a.pill_width_dip, a.pill_height_dip)
            && self.state == PillState::Idle
        {
            let target = self.idle_shape();
            if unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
                // Đang idle (hoặc đang thu về idle): chạy tiếp từ hình đang vẽ sang cỡ idle mới; vùng nhận chuột theo.
                self.animate_to(target, SHRINK_SPRING);
            } else {
                // Chưa hiện (lúc khởi động, cỡ đã lưu) hoặc đã ẩn (trả giao diện sau khi ẩn bằng phím tắt): đặt thẳng,
                // không chạy hiệu ứng cho cửa sổ không ai thấy.
                self.anim = None;                set_row_floor_dip(None);
                self.fade = None;
                self.shape = target;
                self.sync_windows();
                self.redraw();
            }
        }
        if old.auto_hide != a.auto_hide {
            let cmds = self.auto.set_auto_hide(a.auto_hide);
            self.apply(cmds);
        }
    }

    fn active_sys(&self) -> Option<usize> {
        match self.state {
            PillState::Panel(k) => self.sys_kinds.iter().position(|s| *s == Some(k)),
            _ => None,
        }
    }

    fn draw_once(&mut self) -> Result<()> {
        let a = self.alphas();
        let active_sys = self.active_sys();
        let idle = self.idle_shape();
        // Dải thumbnail (nếu có): dựng khung vẽ trước khi mượn `gfx` (độc lập với bảng).
        // Đồng hồ (và số của tool) trượt tới chỗ mới thay vì nhảy.
        let natural = clock_offset_dip(idle, self.shape);
        let p = if self.anim.is_some() { self.anim_p } else { 1.0 };
        let clock_shift = (self.clock_slide.at(natural, p) - natural) * self.scale;
        let strip_frame = match (self.strip.as_ref(), self.strip_geom()) {
            (Some(strip), Some(geom)) if self.strip_live() => {
                let (hover, close) = match self.hover {
                    Some(Hit::Panel(id)) => strip_cell_of(id).map_or((None, false), |(i, c)| (Some(i), c)),
                    _ => (None, false),
                };
                Some(strip.frame(&geom, hover, close))
            }
            _ => None,
        };
        let drag_view = self
            .tile_drag
            .filter(|d| d.active)
            .map(|d| DragView { src: d.src, spot: self.drag_spot(&d), at: d.at, lift: d.lift() });
        let tip = self.tip.shown().and_then(|text| self.tip_under_cursor().filter(|t| t.text == text));
        let Some(gfx) = self.gfx.as_mut() else { return Ok(()) };
        let panel_hover = match self.hover {
            Some(Hit::Panel(id)) => Some(id),
            _ => None,
        };
        let panel_pressed = match self.pressed {
            Some((MouseButton::Left, Hit::Panel(id))) => Some(id),
            _ => None,
        };
        let tray_hover = match self.hover {
            Some(Hit::TrayIcon(id)) => self.tray_ids.iter().position(|&t| t == id),
            _ => None,
        };
        let dot_hover = match self.hover {
            Some(Hit::Panel(WidgetId(id))) if (DOT_BASE..DOT_BASE + 64).contains(&id) => Some((id - DOT_BASE) as usize),
            _ => None,
        };
        let page_dots = self.page;
        let swipe = self.swipe_fx.map(|f| f.t);
        // Chuyển cảnh: lật trang (trượt dọc) hoặc mở / đóng folder (phóng); chỉ vùng trang, footer đứng yên.
        let flip = self.flip.as_ref().map(|f| (f, f.p, f.turn));
        let glide = self.glide.as_ref();
        let slide = FLIP_SLIDE_DIP * self.scale;
        let tray = &self.tray[..];
        let panel = self.panel.as_ref().map(|p| {
            let mut pf = panel_frame(p, tray, a.new_panel, self.pulse);
            pf.hover = panel_hover;
            pf.pressed = panel_pressed;
            pf.tray_hover = tray_hover;
            pf.dots = page_dots;
            pf.dot_hover = dot_hover;
            pf.tip = tip.map(|t| (t.text, t.rect));
            pf.drag = drag_view;
            if let Some(g) = glide {
                pf.motion = &g.moves;
                pf.motion_p = g.p;
            }
            if let Some((_, e, turn)) = flip {
                pf.page_alpha = e;
                match turn {
                    Turn::Page(dir) => pf.page_dy = f32::from(dir) * slide * (1.0 - e),
                    // Mở: màn mới lớn dần từ folder; đóng: lưới thu về từ hơi to.
                    Turn::Zoom(opening, (x, y)) => {
                        let s = if opening { 0.86 + 0.14 * e } else { 1.1 - 0.1 * e };
                        pf.page_zoom = Some((s, x, y));
                    }
                }
            }
            pf
        });
        let flip_old = flip.map(|(f, e, turn)| {
            let mut pf = panel_frame(&f.old, tray, a.new_panel, self.pulse);
            pf.footer = false;
            pf.page_alpha = (1.0 - e) * f.shown;
            match turn {
                Turn::Page(dir) => pf.page_dy = -f32::from(dir) * slide * e,
                Turn::Zoom(opening, (x, y)) => {
                    let s = if opening { 1.0 + 0.1 * e } else { 1.0 - 0.14 * e };
                    pf.page_zoom = Some((s, x, y));
                }
            }
            pf
        });
        let fading = self.fading.as_ref().filter(|_| a.old_panel > 0.0).map(|p| panel_frame(p, tray, a.old_panel, self.pulse));
        let frame = Frame {
            scale: self.scale,
            shape: self.shape,
            idle,
            row1_alpha: a.row1,
            clock: &self.clock,
            clock_shift,
            date: &self.date,
            sys: &self.sys,
            hover: self.hover,
            panel,
            fading,
            flip_old,
            strip: strip_frame.as_ref(),
            active_sys,
            badges: &self.badges,
            badge_hover: self.badge_hover,
            apps: &self.apps,
            apps_scroll: self.apps_scroll,
            apps_hover: self.apps_hover,
            countdown: &self.countdown,
            countdown_tool: self.countdown_tool,
            swipe,
        };
        gfx.draw(&frame)
    }

    /// Bỏ Gfx cũ rồi dựng lại (D3D/D2D/DComp + surface). Gfx cũ phải huỷ trước:
    /// mỗi HWND chỉ có một DComp target.
    fn rebuild_gfx(&mut self) -> bool {
        self.gfx = None;
        let (w, h) = (self.window.width(), self.window.height());
        match Gfx::new(self.visual).and_then(|mut g| g.resize(w, h).map(|_| g)) {
            Ok(mut g) => {
                g.set_fill(self.fill.0, self.fill.1, self.fill.2);
                self.gfx = Some(g);
                self.gfx_rebuilt = true;
                log::line("gfx_rebuilt");
                true
            }
            Err(e) => {
                log::line(&format!("gfx_rebuild_failed {e}"));
                false
            }
        }
    }

    /// Lỗi đồ hoạ `e` khi làm `what`: ghi log; mất thiết bị thì dựng lại. Trả về true nếu đã dựng lại.
    fn recover(&mut self, what: &str, e: &windows::core::Error) -> bool {
        let lost = self.gfx.as_ref().map_or(true, |g| g.device_lost(e));
        log::line(&format!("{what}_failed {e} device_lost={lost}"));
        lost && self.rebuild_gfx()
    }

    fn wants_pulse(&self) -> bool {
        matches!(self.state, PillState::Panel(_)) && self.panel.as_ref().is_some_and(|p| p.rows.iter().any(Row::is_live))
    }

    /// Đặt / huỷ timer nhịp theo bảng đang vẽ (gọi mỗi lần vẽ nên không sót đường đóng bảng nào).
    fn sync_pulse(&mut self) {
        match (self.wants_pulse(), self.pulse_since) {
            (true, None) => {
                self.pulse_since = Some(Instant::now());
                self.set_timer(PULSE_TIMER, PULSE_TICK_MS);
            }
            (false, Some(_)) => {
                self.pulse_since = None;
                self.pulse = 0.0;
                self.kill_timer(PULSE_TIMER);
            }
            _ => {}
        }
    }

    fn pulse_tick(&mut self) {
        let Some(since) = self.pulse_since.filter(|_| self.wants_pulse()) else {
            self.sync_pulse();
            return;
        };
        let now = windypill_core::panel::widgets::heartbeat(since.elapsed().as_millis() as u64);
        // Quãng nghỉ giữa hai nhịp không vẽ lại.
        if now != self.pulse {
            self.pulse = now;
            self.redraw();
        }
    }

    /// Vẽ một khung; lỗi thì ghi log, mất thiết bị thì dựng lại và vẽ lại một lần.
    fn draw(&mut self) {
        // Thumbnail bám đáy dashboard của đúng khung này và bỏ cái của cửa sổ đã chết trước khi vẽ.
        self.sync_thumbs(false);
        self.sync_pulse();
        if self.gfx.is_none() && !self.rebuild_gfx() {
            return;
        }
        if let Err(e) = self.draw_once() {
            if self.recover("draw", &e) {
                if let Err(e) = self.draw_once() {
                    log::line(&format!("draw_failed_after_rebuild {e}"));
                }
            }
        }
    }

    /// Vẽ lại nếu không có hiệu ứng (đang có thì khung kế tiếp sẽ vẽ).
    fn redraw(&mut self) {
        if !self.animating() {
            self.draw();
        }
    }

    /// Đặt cỡ hai cửa sổ theo hình đang vẽ (gọi trước khi vẽ mỗi khung), theo `window_plan`:
    /// cửa sổ nhận chuột = hình chữ nhật bao viên thuốc (idle đứng yên: vùng idle cũ, kéo lên mép màn hình),
    /// vùng bo góc theo viên thuốc; cửa sổ vẽ rộng bằng khung, cao vừa hiệu ứng / hình đứng yên.
    fn sync_windows(&mut self) {
        let flags: SET_WINDOW_POS_FLAGS = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW | SWP_NOCOPYBITS;
        let rest = (self.state == PillState::Idle && !self.animating()).then(|| idle_region(self.idle_shape(), self.scale));
        let anim = self.anim.as_ref().map(|a| (a.from, a.to));
        let mut plan = window_plan(self.shape, anim, rest, self.scale, self.window.height());
        if let Some(geom) = self.strip_geom().filter(|_| self.strip_live()) {
            // Dải thumbnail dưới dashboard: cửa sổ vẽ (nơi DWM đặt thumbnail) và cửa sổ nhận chuột phải phủ tới đáy dải.
            let bottom = geom.bottom() + dip_to_px(windypill_core::geometry::SHADOW_MARGIN_DIP / 2.0, self.scale);
            plan.visual_h = plan.visual_h.max(bottom).min(self.window.height());
            plan.input.bottom = plan.input.bottom.max(geom.bottom() + 1).min(self.window.height());
        }
        if plan.visual_h != self.visual_h {
            self.visual_h = plan.visual_h;
            let w = self.window;
            unsafe {
                if let Err(e) = SetWindowPos(self.visual, None, w.left, w.top, w.width(), plan.visual_h, flags) {
                    log::line(&format!("visual_resize_failed {e}"));
                }
            }
        }
        let want = (plan.input, plan.radius);
        if self.region == Some(want) {
            return;
        }
        self.region = Some(want);
        let r = plan.input;
        let d = plan.radius * 2;
        unsafe {
            let (x, y) = (self.window.left + r.left, self.window.top + r.top);
            if let Err(e) = SetWindowPos(self.hwnd, None, x, y, r.width(), r.height(), flags) {
                log::line(&format!("input_resize_failed {e}"));
            }
            let rgn = CreateRoundRectRgn(0, 0, r.width(), r.height(), d, d);
            // Hệ thống giữ vùng sau khi SetWindowRgn thành công. Cửa sổ này không vẽ gì: không cần vẽ lại.
            SetWindowRgn(self.hwnd, Some(rgn), false);
        }
    }

    /// Toạ độ màn hình → toạ độ khung.
    fn to_frame(&self, sx: i32, sy: i32) -> (i32, i32) {
        (sx - self.window.left, sy - self.window.top)
    }

    fn set_timer(&self, id: usize, ms: u32) {
        unsafe {
            SetTimer(Some(self.hwnd), id, ms, None);
        }
    }

    fn kill_timer(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), id);
        }
    }

    fn arm_leave(&mut self) {
        if !self.leave_armed {
            self.leave_armed = true;
            self.set_timer(LEAVE_TIMER, LEAVE_MS);
        }
    }

    fn disarm_leave(&mut self) {
        if self.leave_armed {
            self.leave_armed = false;
            self.kill_timer(LEAVE_TIMER);
        }
    }

    fn disarm_grace(&mut self) {
        if self.grace_armed {
            self.grace_armed = false;
            self.kill_timer(GRACE_TIMER);
        }
    }

    fn disarm_hover(&mut self) {
        if self.hover_pending {
            self.hover_pending = false;
            self.kill_timer(HOVER_TIMER);
        }
    }

    /// Thôi kéo thanh trượt (nếu đang kéo): phát `SlideEnd`, nhả chuột.
    fn end_drag(&mut self) {
        if let Some(id) = self.drag.take() {
            self.outbox.push_back(Out::Input(PanelInput::SlideEnd(id)));
            unsafe {
                let _ = ReleaseCapture();
            }
        }
    }

    /// Đổi hình từ chỗ đang vẽ sang `to`; đồng hồ đi tiếp từ chỗ đang thấy.
    fn animate_to(&mut self, to: Shape, spec: SpringSpec) {
        self.clock_slide.retarget(clock_offset_dip(self.idle_shape(), self.shape));
        self.anim_p = 0.0;
        self.anim = Some(ShapeAnim { from: self.shape, to, spec, start: Instant::now() });
    }

    /// Bắt đầu chuyển sang `to` với hình đích `target`: spring từ hình đang vẽ, độ đậm nội dung theo tiến độ.
    fn transition(&mut self, to: PillState, target: Shape) {
        let from = self.state;
        let spec = spring_for(self.shape, target, to);
        // Ngắt giữa chừng: bảng đang hiện dở mờ đi từ đúng độ đậm đang thấy.
        let shown = self.alphas().new_panel;
        set_row_floor_dip(None);
        self.animate_to(target, spec);
        self.fade = Some(Fade { from, spec, start: Instant::now(), p: 0.0, shown });
        self.state = to;
        self.hover = None;
        self.pressed = None;
        self.point_tip(None);
        self.end_drag();
        self.cancel_tile_drag(true);
        self.disarm_grace();
        self.disarm_leave();
        if matches!(to, PillState::Idle | PillState::Line) {
            self.disarm_hover();
        }
        let small = |s: PillState| matches!(s, PillState::Idle | PillState::Line);
        if small(from) && !small(to) {
            self.outbox.push_back(Out::Expand);
        }
        // Rời bảng (đóng, về idle/vạch): không thumbnail, không chấm trang, không lật trang dở dang.
        if !matches!(to, PillState::Panel(_)) {
            self.reset_page_state();
            self.hide_thumbs();
        }
    }

    /// Bỏ trạng thái phân trang (chấm, lật trang đang chờ/chạy, con lăn cộng dồn, hover đã báo).
    fn reset_page_state(&mut self) {
        self.page = None;
        self.flip_pending = None;
        self.flip = None;
        self.glide = None;
        self.dropped = None;
        self.wheel_acc = 0;
        self.hover_sent = None;
    }

    /// Đổi giữa Idle và Expanded; từ bảng thì đóng bảng (báo `Closed`, như island tự đóng).
    fn set_state(&mut self, s: PillState) {
        match (self.state, s) {
            (a, b) if a == b => {}
            (_, PillState::Panel(_)) => log::line("set_state_panel_ignored use open_panel"),
            // Vạch do luật tự ẩn quyết định (`set_auto_hide`, `set_fullscreen`).
            (_, PillState::Line) => log::line("set_state_line_ignored"),
            (PillState::Panel(_), to) => self.close_by_island(to),
            (_, PillState::Idle) => self.transition(PillState::Idle, self.idle_shape()),
            (_, PillState::Expanded) => self.transition(PillState::Expanded, shape_expanded()),
        }
    }

    fn open_panel(&mut self, kind: PanelKind, rows: Vec<Row>) {
        if self.state == PillState::Panel(kind) {
            self.set_panel_rows(rows);
            return;
        }
        if matches!(self.state, PillState::Panel(_)) {
            // Đổi bảng: ô nhập của bảng cũ không còn — thôi nhận phím, thôi giữ mở (như `close_panel`).
            self.release_focus();
            self.hold_open = false;
            // Dải thumbnail và lật trang thuộc bảng cũ; chấm trang giữ lại (app vừa đặt bằng `set_page`
            // ngay trước `open_panel`, vd. dashboard thay bảng khác từ hàng `← Dashboard`).
            let dots = self.page;
            self.reset_page_state();
            self.page = dots;
            self.hide_thumbs();
        }
        let from_panel = matches!(self.state, PillState::Panel(_));
        let was_inside = self.cursor_in_target(self.target_shape());
        if !from_panel {
            self.leave_guard.opened(self.tracking);
        }
        let layout = self.layout_rows(kind, &rows);
        let target = shape_for_panel(kind, layout.viewport_height as f32 / self.scale);
        // Đổi cỡ (bấm tool trong dashboard, bấm icon trên pill) có thể bỏ chuột lại bên ngoài.
        self.leave_guard.resized(was_inside, self.cursor_in_target(target));
        // Bảng cũ (nếu đang mở) mờ đi; bảng đang mờ dở từ lần trước bị bỏ.
        self.fading = self.panel.take();
        self.panel = Some(PanelData { kind, rows, layout, scroll: 0 });
        self.transition(PillState::Panel(kind), target);
        if !self.tracking {
            // Mở khi chuột không ở trên island (vd. app mở bằng phím): đếm giờ rời như thường.
            self.arm_leave_if_free();
        }
    }

    /// Phần rộng thêm của hàng 1 đổi (huy hiệu, đồng hồ đang chạy, giờ kèm ngày): bố cục lại và đổi cỡ cả khi bảng
    /// đang mở, để icon hai bên không bị đẩy ra ngoài viên thuốc.
    fn refit_width(&mut self) {
        match self.state {
            PillState::Idle => self.transition(PillState::Idle, self.idle_shape()),
            PillState::Line => self.redraw(),
            PillState::Expanded | PillState::Panel(_) => {
                if let PillState::Panel(kind) = self.state {
                    if let Some(rows) = self.panel.as_ref().map(|p| p.rows.clone()) {
                        let layout = self.layout_rows(kind, &rows);
                        if let Some(p) = self.panel.as_mut() {
                            p.scroll = layout.clamp_scroll(p.scroll);
                            p.layout = layout;
                        }
                    }
                }
                let target = self.rest_shape();
                if target != self.target_shape() {
                    let spec = spring_for(self.shape, target, self.state);
                    self.leave_guard.resized(self.cursor_in_target(self.target_shape()), self.cursor_in_target(target));
                    if self.leave_guard.stranded() {
                        self.disarm_leave();
                    }
                    set_row_floor_dip(Some(self.shape.w));
                    self.animate_to(target, spec);
                }
                self.refresh_hover();
                self.redraw();
            }
        }
    }

    fn set_panel_rows(&mut self, rows: Vec<Row>) {
        let Some(kind) = self.panel.as_ref().map(|p| p.kind) else { return };
        let layout = self.layout_rows(kind, &rows);
        let scale = self.scale;
        // Đổi trang (`set_page` đã báo hướng): giữ ảnh chụp bảng cũ để trượt đi; khung nhìn cũ vẫn dùng bố cục cũ.
        let page_turn = self.flip_pending.take().and_then(|dir| self.panel.clone().map(|old| (old, Turn::Page(dir))));
        // Dashboard, không lật trang: mở / đóng folder thì phóng; lưới đổi chỗ thì các ô trượt.
        let dash = kind == PanelKind::Dashboard && matches!(self.state, PillState::Panel(_));
        let (mut zoom, mut moves) = (None, Vec::new());
        let back_to = self.board_scroll.unwrap_or(0);
        if let Some(old) = self.panel.as_ref().filter(|_| dash && page_turn.is_none()) {
            let leaving = rows.iter().any(|r| matches!(r, Row::Board { .. })) && !old.rows.iter().any(|r| matches!(r, Row::Board { .. }));
            let scroll = layout.clamp_scroll(if leaving { back_to } else { old.scroll });
            zoom = zoom_between((&old.rows, &old.layout, old.scroll), (&rows, &layout, scroll))
                .map(|(opening, at)| (old.clone(), Turn::Zoom(opening, at)));
            moves = board_motion((&old.rows, &old.layout), (&rows, &layout));
        }
        if let Some((key, at)) = self.dropped.take() {
            let scroll = self.panel.as_ref().map_or(0, |p| layout.clamp_scroll(p.scroll));
            if let Some((id, r)) = cell_by_key(&rows, &layout, &key) {
                moves.retain(|m| m.0 != id);
                moves.push((id, self.fly_from(at, r, scroll)));
            }
        }
        let flip_old = page_turn.or(zoom);
        let Some(p) = self.panel.as_mut() else { return };
        let old_h = p.layout.viewport_height;
        let old_drag = self.tile_drag.and_then(|d| p.layout.drag_of(d.src)).map(|h| h.rect);
        p.scroll = match &flip_old {
            Some((_, Turn::Page(_))) => 0,
            // Vào folder: từ đầu, nhớ chỗ của lưới; ra khỏi folder: về đúng chỗ đó.
            Some((old, Turn::Zoom(true, _))) => {
                self.board_scroll = Some(old.scroll);
                0
            }
            Some((_, Turn::Zoom(false, _))) => layout.clamp_scroll(back_to),
            None if dash => follow_selection((&p.rows, &p.layout), (&rows, &layout), p.scroll),
            None => layout.clamp_scroll(p.scroll),
        };
        p.layout = layout;
        p.rows = rows;
        let new_h = p.layout.viewport_height;
        // Món đang kéo đổi chỗ (hàng mới): huỷ, id có thể đã chỉ sang món khác.
        let moved = self.tile_drag.is_some_and(|d| p.layout.drag_of(d.src).map(|h| h.rect) != old_drag);
        if let Some(id) = self.drag {
            if p.layout.rect_of(id).is_none() {
                self.end_drag();
                self.pressed = None;
            }
        }
        if moved {
            self.cancel_tile_drag(true);
        }
        if let Some((old, turn)) = flip_old {
            let shown = self.flip.as_ref().map_or(1.0, |f| f.p);
            self.flip = Some(Flip { old, turn, start: Instant::now(), p: 0.0, shown });
            // Id của ô theo hàng cũ: chuyển động dở không còn đúng.
            self.glide = None;
            self.wheel_acc = 0;
        }
        if !moves.is_empty() {
            self.glide = Some(Glide { moves, start: Instant::now(), p: 0.0 });
        }
        if new_h != old_h && matches!(self.state, PillState::Panel(_)) {
            // Chỉ đổi chiều cao: hình chạy tiếp từ chỗ đang vẽ, độ đậm (nếu đang mở dở) giữ nhịp cũ.
            // Dải thumbnail (nếu còn) bám theo đáy mới ở mỗi khung của hiệu ứng (`tick` → `draw` → `sync_thumbs`).
            let target = shape_for_panel(kind, new_h as f32 / scale);
            let spec = spring_for(self.shape, target, self.state);
            self.leave_guard.resized(self.cursor_in_target(self.target_shape()), self.cursor_in_target(target));
            if self.leave_guard.stranded() {
                self.disarm_leave();
            }
            self.animate_to(target, spec);
        }
        self.refresh_hover();
        self.redraw();
    }

    /// Chấm trang do app đặt (gọi TRƯỚC `set_panel_rows` của lần đổi trang). Đổi trang: huỷ dải thumbnail và chuẩn
    /// bị hiệu ứng lật (bắt đầu ở `set_panel_rows` kế tiếp). `None`: bảng không phân trang.
    fn set_page(&mut self, page: Option<(usize, usize)>) {
        let changed = match (self.page, page) {
            (Some((a, _)), Some((b, _))) if a != b => Some(if b > a { 1i8 } else { -1 }),
            _ => None,
        };
        self.page = page;
        if page.is_none() {
            self.flip_pending = None;
            self.flip = None;
        }
        if let Some(dir) = changed {
            self.hide_tip();
            self.hide_thumbs();
            if matches!(self.state, PillState::Panel(_)) {
                self.flip_pending = Some(dir);
            }
        }
        self.redraw();
    }

    fn close_panel(&mut self, to: PillState) {
        if !matches!(self.state, PillState::Panel(_)) {
            return;
        }
        if to == PillState::Idle {
            set_row_height_dip(self.look.pill_height_dip);
        }
        // Liệt kê đủ: trạng thái mới (vd. `Line`) phải tự chọn hình đích ở đây.
        let (to, target) = match to {
            PillState::Idle => (PillState::Idle, self.idle_shape()),
            PillState::Expanded | PillState::Panel(_) => (PillState::Expanded, shape_expanded()),
            PillState::Line => (PillState::Line, self.line_shape()),
        };
        self.release_focus();
        self.hold_open = false;
        self.fading = self.panel.take();
        self.transition(to, target);
    }

    /// Island tự đóng bảng (hết giờ rời chuột, mất kích hoạt, ẩn): như `close_panel` và báo app.
    fn close_by_island(&mut self, to: PillState) {
        if matches!(self.state, PillState::Panel(_)) {
            self.close_panel(to);
            self.outbox.push_back(Out::Closed);
        }
    }

    /// Toạ độ khung của con trỏ (đọc thẳng từ hệ thống, không theo WM_MOUSEMOVE), chỉ khi cửa sổ dưới con trỏ là
    /// của island. Cửa sổ khác (topmost) đè lên bảng mà con trỏ nằm trên nó thì coi như ngoài: không theo dõi lại
    /// mỗi 0,8 s mãi (không thành timer định kỳ).
    fn cursor_in_frame(&self) -> Option<(i32, i32)> {
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt) }.ok()?;
        let under = unsafe { GetAncestor(WindowFromPoint(pt), GA_ROOT) };
        if !cursor_owned(under, &[self.hwnd, self.visual]) {
            return None;
        }
        Some(self.to_frame(pt.x, pt.y))
    }

    /// Menu chuột phải của app mở/đóng. Mở: thôi đếm giờ rời (chuột đang trên menu, không phải rời bảng).
    /// Đóng: chuột đang trên viên thuốc thì theo dõi lại như vừa rê vào; ngoài thì đếm giờ rời như thường.
    fn set_menu_open(&mut self, open: bool) {
        self.menu_open = open;
        if open {
            self.disarm_leave();
            return;
        }
        if !matches!(self.state, PillState::Panel(_)) {
            return;
        }
        match self.cursor_in_frame() {
            Some((x, y)) if self.hit(x, y) != Hit::Transparent => self.on_move(x, y),
            _ => self.arm_leave_if_free(),
        }
    }

    /// Hình viên thuốc đang hướng tới (hết hiệu ứng thì là hình đang vẽ).
    fn target_shape(&self) -> Shape {
        self.anim.as_ref().map_or(self.shape, |a| a.to)
    }

    fn point_in_shape(&self, x: i32, y: i32, shape: Shape) -> bool {
        let r = pill_rect(shape, self.scale, true).0;
        let (x, y) = (x as f32, y as f32);
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    fn cursor_in_target(&self, shape: Shape) -> bool {
        self.cursor_in_frame().is_some_and(|(x, y)| self.point_in_shape(x, y, shape))
    }

    fn arm_leave_if_free(&mut self) {
        // Bảng mở bằng phím (chuột chưa từng vào) mà island đang nhận phím, hoặc bảng đổi cỡ bỏ chuột lại bên ngoài:
        // không thu theo "chuột rời"; chỉ thu khi bấm ra ngoài (mất kích hoạt), ESC, hoặc chuột vào trong rồi rời ra.
        if !self.leave_guard.may_close(self.focus) {
            return;
        }
        if matches!(self.state, PillState::Panel(_)) && !self.hold_open && !self.menu_open {
            self.arm_leave();
        }
    }

    fn set_hold_open(&mut self, hold: bool) {
        self.hold_open = hold;
        if !hold && !self.tracking {
            // Chuột đã ở ngoài trong lúc giữ: bắt đầu đếm từ giờ.
            self.arm_leave_if_free();
        }
    }

    fn set_keyboard_focus(&mut self, on: bool) {
        if on == self.focus {
            return;
        }
        if !on {
            self.release_focus();
            return;
        }
        unsafe {
            let prev = GetForegroundWindow();
            if prev != self.hwnd {
                self.prev_foreground = prev;
            }
            self.focus = true;
            self.activatable.set(true);
            let mut ok = SetForegroundWindow(self.hwnd).as_bool() && GetForegroundWindow() == self.hwnd;
            if !ok {
                // Windows từ chối kích hoạt cửa sổ WS_EX_NOACTIVATE: tạm bỏ cờ rồi thử lại.
                let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex & !(WS_EX_NOACTIVATE.0 as isize));
                self.dropped_noactivate = true;
                ok = SetForegroundWindow(self.hwnd).as_bool() && GetForegroundWindow() == self.hwnd;
            }
            log::line(&format!("keyboard_focus on activated={ok} dropped_noactivate={}", self.dropped_noactivate));
            if !ok {
                // Windows vẫn từ chối: không có phím nào tới và cũng sẽ không có WM_ACTIVATE để đóng bảng.
                // Thôi nhận phím, thôi giữ mở (ô nhập vô dụng), báo app; chuột đã ở ngoài thì đếm 0,8 s.
                self.focus = false;
                self.activatable.set(false);
                self.restore_noactivate();
                self.prev_foreground = HWND::default();
                self.hold_open = false;
                if !self.tracking {
                    self.arm_leave_if_free();
                }
                self.outbox.push_back(Out::Focus(false));
                return;
            }
            let _ = SetFocus(Some(self.hwnd));
        }
        self.outbox.push_back(Out::Focus(true));
    }

    /// Thôi nhận phím: trả foreground cho cửa sổ trước đó (nếu island còn đang foreground).
    fn release_focus(&mut self) {
        if !self.focus {
            return;
        }
        // Đặt trước: WM_ACTIVATE(WA_INACTIVE) do chính lệnh trả foreground gây ra không được đóng bảng.
        self.focus = false;
        self.activatable.set(false);
        self.high_surrogate = None;
        unsafe {
            self.restore_noactivate();
            let prev = self.prev_foreground;
            if GetForegroundWindow() == self.hwnd && !prev.is_invalid() && IsWindow(Some(prev)).as_bool() {
                let _ = SetForegroundWindow(prev);
            }
        }
        self.prev_foreground = HWND::default();
        self.outbox.push_back(Out::Focus(false));
    }

    unsafe fn restore_noactivate(&mut self) {
        if self.dropped_noactivate {
            self.dropped_noactivate = false;
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
        }
    }

    /// Một khung hiệu ứng. Trả về `true` nếu còn khung kế tiếp.
    fn tick(&mut self) -> bool {
        if !self.animating() {
            return false;
        }
        let mut running = false;
        if let Some(a) = &self.anim {
            let (p, done) = spring_progress(a.spec, 0.0, 1.0, a.start.elapsed().as_secs_f64());
            self.shape = if done { a.to } else { lerp_shape(a.from, a.to, p) };
            self.anim_p = p;
            if done {
                self.anim = None;
                set_row_floor_dip(None);
            } else {
                running = true;
            }
        }
        if let Some(f) = &mut self.fade {
            let (p, done) = spring_progress(f.spec, 0.0, 1.0, f.start.elapsed().as_secs_f64());
            f.p = p;
            if done {
                self.fade = None;
                self.fading = None;
            } else {
                running = true;
            }
        }
        if let Some(f) = &mut self.flip {
            // Lật trang / phóng folder: ease-out (1 − (1 − t)³); hết giờ thì bỏ nội dung cũ.
            let length = match f.turn {
                Turn::Page(_) => FLIP_S,
                Turn::Zoom(..) => ZOOM_S,
            };
            let t = (f.start.elapsed().as_secs_f64() / length).min(1.0);
            f.p = ease_out(t);
            if t >= 1.0 {
                self.flip = None;
            } else {
                running = true;
            }
        }
        if let Some(g) = &mut self.glide {
            let t = (g.start.elapsed().as_secs_f64() / GLIDE_S).min(1.0);
            g.p = ease_out(t);
            if t >= 1.0 {
                self.glide = None;
            } else {
                running = true;
            }
        }
        if let Some(s) = &mut self.swipe_fx {
            s.t = (s.start.elapsed().as_secs_f64() / SWIPE_FX_S).min(1.0) as f32;
            if s.t >= 1.0 {
                self.swipe_fx = None;
            } else {
                running = true;
            }
        }
        self.sync_windows();
        self.draw();
        if !running {
            self.refresh_hover();
            if matches!(self.state, PillState::Idle | PillState::Line) {
                // Đã thu về nghỉ: trả bộ nhớ tạm của driver (không timer, chỉ ở cuối hiệu ứng).
                if let Some(g) = &self.gfx {
                    g.trim();
                }
            }
        }
        running
    }

    /// Mọi thứ phụ thuộc DPI: vị trí, cỡ cửa sổ (`window_size_max`), surface (chỉ tạo lại khi đổi cỡ),
    /// bố cục bảng. Hiệu ứng đang chạy kết thúc ngay ở hình đích.
    fn layout(&mut self, monitor: Rect, scale: f32) -> Result<()> {
        // Đổi DPI / màn hình: thumbnail đang đặt theo toạ độ cũ → huỷ hết (app hiện lại sau khi bố cục xong).
        if self.strip.take().is_some() {
            self.outbox.push_back(Out::ThumbsGone);
        }
        self.flip = None;
        self.flip_pending = None;
        self.glide = None;
        self.scale = scale;
        // Dashboard cao tối đa 60% vùng làm việc của màn hình chứa island; cửa sổ chừa thêm chỗ cho dải thumbnail.
        self.dash_max_px = dashboard_content_max_px(work_area_height(monitor), scale);
        let (w, h) = window_size_for_dashboard(scale, self.dash_max_px, strip_frame_px(scale));
        let left = monitor.left + (monitor.width() - w) / 2;
        let old = self.window;
        self.window = Rect { left, top: monitor.top, right: left + w, bottom: monitor.top + h };
        unsafe {
            // Chỉ giữ topmost ở đây; vị trí và cỡ thật do `sync_windows` đặt theo hình bên dưới.
            for hwnd in [self.hwnd, self.visual] {
                SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE)?;
            }
        }
        self.visual_h = 0;
        if old.width() != w || old.height() != h || self.gfx.as_ref().is_some_and(|g| !g.has_surface()) {
            if let Some(g) = self.gfx.as_mut() {
                if let Err(e) = g.resize(w, h) {
                    // Dựng lại đã gồm resize theo cỡ mới; lỗi khác thì báo lên.
                    if !self.recover("resize", &e) {
                        return Err(e);
                    }
                }
            }
        }
        let (tray_count, dash_max) = (self.tray.len(), self.dash_max_px.min(dip_to_px(DASH_VIEWPORT_DIP, scale)));
        for p in [&mut self.panel, &mut self.fading].into_iter().flatten() {
            let dash = p.kind == PanelKind::Dashboard;
            let max = if dash { dash_max } else { dip_to_px(PANEL_MAX_DIP, scale) };
            let width = panel_content_rect(shape_for_panel(p.kind, 0.0), scale).width();
            p.layout = if dash {
                layout_dashboard(&p.rows, width, scale, tray_count, max).with_viewport(max)
            } else {
                layout_panel_with(&p.rows, width, scale, tray_count, max)
            };
            p.scroll = p.layout.clamp_scroll(p.scroll);
        }
        self.anim = None;        set_row_floor_dip(None);
        self.fade = None;
        self.fading = None;
        self.shape = self.rest_shape();
        self.region = None;
        self.sync_windows();
        self.draw();
        Ok(())
    }

    fn hit(&self, x: i32, y: i32) -> Hit {
        // Mọi icon khay đều là ô của lưới `Row::TrayGrid` (viên thuốc mở rộng không còn hàng khay).
        let tray = &self.tray_ids[..];
        let panel = self.panel.as_ref().map(|p| (&p.layout, p.scroll));
        if self.state == PillState::Line {
            // Vạch (đứng yên hay đang thu/giãn): chỉ chính vạch, theo hình đang vẽ.
            return hit_test_shown(x, y, self.state, self.shape, self.scale, &[], 0, None);
        }
        // Dải thumbnail và chấm trang nằm đè lên bảng: xét trước.
        if let Some(h) = self.strip_hit(x, y) {
            return h;
        }
        if let Some(i) = self.dot_at(x, y) {
            return Hit::Panel(WidgetId(DOT_BASE + i as u32));
        }
        if !self.animating() {
            return hit_test(x, y, self.state, self.scale, self.idle_shape(), tray, self.sys.len(), panel);
        }
        // Đang hiệu ứng: theo hình đang vẽ; chỉ phần đã hiện hẳn nhận chuột.
        let a = self.alphas();
        let live = |v: f32| v >= LIVE_ALPHA;
        hit_test_shown(
            x,
            y,
            self.state,
            self.shape,
            self.scale,
            if live(a.new_panel) { tray } else { &[] },
            if live(a.row1) { self.sys.len() } else { 0 },
            panel.filter(|_| live(a.new_panel)),
        )
    }

    fn slider_value(&self, id: WidgetId, x: i32) -> Option<f32> {
        let p = self.panel.as_ref()?;
        let hot = p.layout.rect_of(id)?;
        let content = panel_content_rect(self.shape, self.scale);
        Some(slider_value_at(slider_track(hot, self.scale), x - content.left))
    }

    fn is_slider(&self, id: WidgetId) -> bool {
        self.panel.as_ref().is_some_and(|p| p.rows.iter().any(|r| matches!(r, Row::Slider { id: s, .. } if *s == id)))
    }

    /// Icon huy hiệu tại toạ độ khung `x, y` (chỉ ở idle: vùng trái viên thuốc; mở rộng / bảng thì icon đó nằm đầu
    /// cụm app, xem `app_index`).
    fn badge_index(&self, x: i32, y: i32) -> Option<usize> {
        if self.badges.is_empty() {
            return None;
        }
        let n = self.badges.len();
        let idle = self.idle_shape();
        let pad = dip_to_px(BADGE_GAP_DIP / 2.0, self.scale);
        // Hàng 1 giãn / bảng: huy hiệu thông báo nằm ngay trên icon app ở cụm trái (`app_index`).
        if self.state != PillState::Idle {
            return None;
        }
        (0..n).find(|&i| {
            let r = badge_slot(i, n, idle, self.scale);
            x >= r.left - pad && x < r.right + pad && y >= r.top - pad && y < r.bottom + pad
        })
    }

    /// Cụm icon app có hiện không (hàng 1 đã giãn: viên thuốc mở rộng / bảng) và vùng của nó.
    fn apps_region_now(&self) -> Option<Rect> {
        let shown = matches!(self.state, PillState::Expanded | PillState::Panel(_)) && self.shape.w + 0.5 >= expanded_w_dip();
        if !shown || self.apps.is_empty() {
            return None;
        }
        let r = apps_region(self.idle_shape(), self.shape, self.scale);
        (r.width() > app_pitch(self.scale) / 2).then_some(r)
    }

    /// Icon app tại toạ độ khung `x, y` (chỉ phần nhìn thấy trong vùng cụm).
    fn app_index(&self, x: i32, y: i32) -> Option<usize> {
        let region = self.apps_region_now()?;
        if !region.contains(x, y) {
            return None;
        }
        (0..self.apps.len()).find(|&i| {
            let s = app_slot(i, region, self.apps_scroll, self.scale);
            let pad = dip_to_px(APP_ICON_GAP_DIP / 2.0, self.scale);
            x >= s.left - pad && x < s.right + pad
        })
    }

    /// Hướng tự cuộn của cụm app (-1 trái, 1 phải, 0 không) theo con trỏ: sát mép và còn icon để cuộn.
    fn edge_dir(&self) -> i32 {
        let Some(region) = self.apps_region_now() else { return 0 };
        let Some((x, y)) = self.cursor else { return 0 };
        if !region.contains(x, y) {
            return 0;
        }
        let edge = apps_edge_px(self.scale);
        let max = apps_max_scroll(self.apps.len(), region, self.scale);
        if x < region.left + edge && self.apps_scroll > 0 {
            -1
        } else if x >= region.right - edge && self.apps_scroll < max {
            1
        } else {
            0
        }
    }

    /// Bật/tắt timer tự cuộn mép (0 timer khi không ở mép).
    fn sync_edge_timer(&mut self) {
        let want = self.edge_dir() != 0;
        if want && !self.edge_armed {
            self.edge_armed = true;
            self.set_timer(EDGE_TIMER, EDGE_MS);
        } else if !want && self.edge_armed {
            self.edge_armed = false;
            self.kill_timer(EDGE_TIMER);
        }
    }

    fn edge_tick(&mut self) {
        self.edge_armed = false;
        let dir = self.edge_dir();
        if dir != 0 {
            if let Some(region) = self.apps_region_now() {
                let max = apps_max_scroll(self.apps.len(), region, self.scale);
                let step = dip_to_px(2.0, self.scale).max(1);
                self.apps_scroll = (self.apps_scroll + dir * step).max(0).min(max);
                self.redraw();
            }
        }
        self.sync_edge_timer();
    }

    /// Gợi ý dưới con trỏ (khung của mục tính theo khung nhìn bảng).
    fn tip_under_cursor(&self) -> Option<Tip> {
        let (x, y) = self.cursor?;
        let p = self.panel.as_ref().filter(|_| matches!(self.state, PillState::Panel(_)))?;
        let c = panel_content_rect(self.shape, self.scale);
        tips::at(p.kind, &p.rows, &p.layout, (x - c.left, y - c.top), p.scroll, self.scale)
    }

    fn point_tip(&mut self, text: Option<&'static str>) {
        let was = self.tip.shown();
        match self.tip.point(text) {
            TipCmd::Keep => {}
            TipCmd::Arm => self.set_timer(TIP_TIMER, TIP_MS),
            TipCmd::Cancel => self.kill_timer(TIP_TIMER),
        }
        if was.is_some() && self.tip.shown().is_none() {
            self.redraw();
        }
    }

    /// Bấm, cuộn, lật trang: tắt gợi ý, im tới khi con trỏ sang mục khác.
    fn hide_tip(&mut self) {
        let was = self.tip.shown();
        if self.tip.dismiss() == TipCmd::Cancel {
            self.kill_timer(TIP_TIMER);
        }
        if was.is_some() {
            self.redraw();
        }
    }

    fn set_hover(&mut self, hit: Hit) {
        let tip = (hit != Hit::Transparent).then(|| self.tip_under_cursor()).flatten().map(|t| t.text);
        self.point_tip(tip);
        if hit == Hit::Transparent && self.edge_armed {
            self.edge_armed = false;
            self.kill_timer(EDGE_TIMER);
        } else if hit != Hit::Transparent {
            self.sync_edge_timer();
        }
        let ah =self.cursor.and_then(|(x, y)| self.app_index(x, y)).filter(|_| hit != Hit::Transparent);
        if ah != self.apps_hover {
            self.apps_hover = ah;
            self.redraw();
        }
        // Rê icon huy hiệu: phóng nhẹ icon đó (vẽ lại khi đổi).
        let bh = self.cursor.and_then(|(x, y)| self.badge_index(x, y)).filter(|_| hit != Hit::Transparent);
        if bh != self.badge_hover {
            self.badge_hover = bh;
            self.redraw();
        }
        let hover = matches!(hit, Hit::TrayIcon(_) | Hit::System(_) | Hit::Panel(_)).then_some(hit);
        let hover = if matches!(self.state, PillState::Idle | PillState::Line) { None } else { hover };
        if hover != self.hover {
            self.hover = hover;
            self.redraw();
        }
        // App đặt timer 400 ms (rê icon app → dải thumbnail) theo widget dưới con trỏ: báo mỗi lần đổi.
        // Chấm trang là id giả của island, không báo.
        // Icon app ở cụm trái hàng 1 (pill giãn / mọi bảng) cũng báo như một widget: `cluster_id`. Dải thumbnail
        // báo ở cả viên thuốc mở rộng để chuột đi từ icon xuống dải không làm dải biến mất.
        let widget = match hover {
            Some(Hit::Panel(id)) if !is_dot(id) && (matches!(self.state, PillState::Panel(_)) || strip_cell_of(id).is_some()) => Some(id),
            _ => None,
        };
        let cluster = ah.filter(|_| matches!(self.state, PillState::Expanded | PillState::Panel(_))).map(cluster_id);
        let widget = widget.or(cluster);
        if widget != self.hover_sent {
            self.hover_sent = widget;
            self.outbox.push_back(Out::Hover(widget));
        }
    }

    /// Hover theo vị trí chuột cuối (sau khi cuộn, đổi hàng, hết hiệu ứng).
    fn refresh_hover(&mut self) {
        if let Some((x, y)) = self.cursor {
            if self.drag.is_none() && !self.tile_drag.is_some_and(|d| d.active) {
                let hit = self.hit(x, y);
                self.set_hover(hit);
            }
        }
    }

    fn on_move(&mut self, x: i32, y: i32) {
        self.cursor = Some((x, y));
        if !self.tracking {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            self.tracking = unsafe { TrackMouseEvent(&mut tme) }.is_ok();
        }
        if let Some(id) = self.drag {
            if let Some(v) = self.slider_value(id, x) {
                self.outbox.push_back(Out::Input(PanelInput::Slide(id, v)));
            }
            return;
        }
        if let Some(from) = self.swipe {
            // Đang vuốt trên đồng hồ: không đổi hover, không đếm giờ thu; đủ ngưỡng thì phát hiệu ứng.
            if (x - from) as f32 >= SWIPE_DIP * self.scale {
                self.swipe_play();
            }
            return;
        }
        if let Some((id, from)) = self.file_drag {
            let far = ((x - from.0) as f32).hypot((y - from.1) as f32) > DRAG_DIP * self.scale;
            if unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } >= 0 {
                self.file_drag = None;
            } else if far {
                self.file_drag = None;
                self.pressed = None;
                self.outbox.push_back(Out::FileDrag(id));
                return;
            }
        }
        if let Some(mut d) = self.tile_drag {
            d.at = (x, y);
            let (dx, dy) = ((x - d.from.0) as f32, (y - d.from.1) as f32);
            if !d.active && dx.hypot(dy) > DRAG_DIP * self.scale {
                d.active = true;
                d.since = Instant::now();
                self.pressed = None;
                self.set_hover(Hit::Transparent);
                self.disarm_leave();
                self.set_timer(DRAG_TIMER, LIFT_TICK_MS);
            }
            self.tile_drag = Some(d);
            if d.active {
                if escape_down() {
                    self.fly_back();
                } else {
                    self.redraw();
                }
                return;
            }
        }
        let hit = self.hit(x, y);
        match self.state {
            PillState::Idle => {
                if hit != Hit::Pill {
                    self.hover_block = false;
                }
                // Rê lên số của tool: không giãn pill, để nút đứng yên mà bấm.
                if hit == Hit::Pill && !self.on_pill_tool_badge(x, y) {
                    if !self.hover_pending && !self.hover_block {
                        self.hover_pending = true;
                        self.set_timer(HOVER_TIMER, HOVER_MS);
                    }
                } else {
                    self.disarm_hover();
                }
            }
            PillState::Expanded => {
                if hit == Hit::Transparent {
                    if !self.grace_armed {
                        self.grace_armed = true;
                        self.set_timer(GRACE_TIMER, GRACE_MS);
                    }
                } else {
                    self.disarm_grace();
                }
            }
            PillState::Panel(_) => {
                if hit == Hit::Transparent {
                    self.arm_leave_if_free();
                } else {
                    // Đang chạy hiệu ứng thu: chỉ tính là đã vào khi nằm trong hình đích, không phải hình đang vẽ.
                    if self.point_in_shape(x, y, self.target_shape()) {
                        self.leave_guard.pointer_inside();
                    }
                    self.disarm_leave();
                }
            }
            // Rê lên vạch: `sync_auto` thấy chuột trên vạch và đặt timer 300 ms.
            PillState::Line => {}
        }
        self.set_hover(hit);
    }

    /// Kéo thanh trượt vừa xong (thả chuột hoặc mất capture) ở toạ độ khung `x, y`. Trong lúc kéo `on_leave`
    /// bỏ qua; nếu thả ngoài viên thuốc thì sẽ không còn WM_MOUSEMOVE/WM_MOUSELEAVE nào tới: coi như vừa rời.
    fn after_drag(&mut self, x: i32, y: i32) {
        if self.hit(x, y) == Hit::Transparent {
            self.on_leave();
        } else {
            self.cursor = Some((x, y));
            self.refresh_hover();
        }
    }

    fn on_leave(&mut self) {
        self.tracking = false;
        if self.drag.is_some() || self.swipe.is_some() || self.tile_drag.is_some() {
            // Đang kéo (đã capture): chuột vẫn thuộc island tới khi thả.
            return;
        }
        self.cursor = None;
        self.hover_block = false;
        self.disarm_hover();
        self.pressed = None;
        match self.state {
            PillState::Idle | PillState::Line => {}
            PillState::Expanded => self.transition(PillState::Idle, self.idle_shape()),
            PillState::Panel(_) => self.arm_leave_if_free(),
        }
        self.set_hover(Hit::Transparent);
    }

    fn on_timer(&mut self, id: usize) {
        self.kill_timer(id);
        match id {
            HOVER_TIMER => {
                self.hover_pending = false;
                if self.state == PillState::Idle {
                    self.transition(PillState::Expanded, shape_expanded());
                }
            }
            GRACE_TIMER => {
                self.grace_armed = false;
                if self.state == PillState::Expanded {
                    self.transition(PillState::Idle, self.idle_shape());
                }
            }
            LEAVE_TIMER => {
                self.leave_armed = false;
                if self.hold_open || self.menu_open || !self.leave_guard.may_close(self.focus) {
                    return;
                }
                // Phòng thủ: WM_MOUSELEAVE có thể tới khi chuột thật ra vẫn trên bảng (vd. bảng giãn dưới con trỏ
                // đứng yên sau khi menu đóng). Chuột còn trong viên thuốc thì theo dõi lại thay vì đóng.
                if let Some((x, y)) = self.cursor_in_frame() {
                    if self.hit(x, y) != Hit::Transparent {
                        log::line("leave_timer_cursor_inside retrack");
                        self.on_move(x, y);
                        return;
                    }
                }
                self.close_by_island(PillState::Idle);
            }
            COLLAPSE_TIMER => {
                let cmds = self.auto.collapse_elapsed();
                self.apply(cmds);
            }
            REVEAL_TIMER => {
                let cmds = self.auto.reveal_elapsed();
                self.apply(cmds);
            }
            EDGE_TIMER => self.edge_tick(),
            DRAG_TIMER => self.drag_tick(),
            PULSE_TIMER => self.pulse_tick(),
            TIP_TIMER => {
                self.tip.elapsed();
                self.redraw();
            }
            _ => {}
        }
    }

    fn on_down(&mut self, button: MouseButton, x: i32, y: i32) {
        self.hide_tip();
        let hit = self.hit(x, y);
        if button == MouseButton::Left {
            if let Hit::Panel(id) = hit {
                if self.is_slider(id) {
                    unsafe {
                        SetCapture(self.hwnd);
                    }
                    self.drag = Some(id);
                    self.pressed = Some((button, hit));
                    if let Some(v) = self.slider_value(id, x) {
                        self.outbox.push_back(Out::Input(PanelInput::Slide(id, v)));
                    }
                    self.redraw();
                    return;
                }
            }
        }
        self.pressed = Some((button, hit));
        self.file_drag = match hit {
            Hit::Panel(id) if button == MouseButton::Left && self.state == PillState::Panel(PanelKind::Shelf) => Some((id, (x, y))),
            _ => None,
        };
        if matches!(hit, Hit::Panel(_)) {
            self.redraw();
        }
        if let Hit::Panel(id) = hit {
            let draggable = button == MouseButton::Left
                && matches!(self.state, PillState::Panel(_))
                && self.panel.as_ref().is_some_and(|p| p.layout.drag_of(id).is_some());
            if draggable {
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.dropped = None;
                self.tile_drag = Some(TileDrag { src: id, from: (x, y), at: (x, y), active: false, since: Instant::now() });
            }
        }
        if button == MouseButton::Left && matches!(hit, Hit::Pill | Hit::PanelHead) && self.on_clock(x, y) && !self.on_pill_tool_badge(x, y) {
            unsafe {
                SetCapture(self.hwnd);
            }
            self.swipe = Some(x);
            self.swipe_played = false;
        }
    }

    /// Phát một lượt quét sáng cho cú vuốt đang giữ (mỗi cú một lần); vòng hiệu ứng tự chạy và tự tắt.
    fn swipe_play(&mut self) {
        if !std::mem::replace(&mut self.swipe_played, true) {
            self.swipe_fx = Some(SwipeFx { start: Instant::now(), t: 0.0 });
        }
    }

    /// Chuyển động bay từ con trỏ `at` (toạ độ khung) về ô `r` (toạ độ nội dung, đang cuộn `scroll`).
    fn fly_from(&self, at: (i32, i32), r: Rect, scroll: i32) -> Motion {
        let content = panel_content_rect(self.shape, self.scale);
        let (x, y) = (at.0 - content.left, at.1 - content.top + scroll);
        Motion::Slide(x - (r.left + r.right) / 2, y - (r.top + r.bottom) / 2)
    }

    /// Bỏ lượt kéo mà không thả vào đâu: món bay từ con trỏ về chỗ cũ.
    fn fly_back(&mut self) {
        let Some(d) = self.tile_drag.filter(|d| d.active) else {
            self.cancel_tile_drag(true);
            return;
        };
        let back = self.panel.as_ref().and_then(|p| p.layout.drag_of(d.src).map(|h| (h.rect, p.scroll)));
        self.cancel_tile_drag(true);
        if let Some((r, scroll)) = back {
            let m = self.fly_from(d.at, r, scroll);
            self.glide = Some(Glide { moves: vec![(d.src, m)], start: Instant::now(), p: 0.0 });
        }
    }

    fn drag_spot(&self, d: &TileDrag) -> Option<DropSpot> {
        let p = self.panel.as_ref()?;
        let content = panel_content_rect(self.shape, self.scale);
        p.layout.drop_at(d.at.0 - content.left, d.at.1 - content.top, p.scroll, d.src, self.scale)
    }

    /// Bỏ lượt kéo món (Esc, mất capture, hàng đổi, đổi trạng thái); `release`: còn đang giữ capture.
    fn cancel_tile_drag(&mut self, release: bool) {
        let Some(d) = self.tile_drag.take() else { return };
        self.kill_timer(DRAG_TIMER);
        if release {
            unsafe {
                let _ = ReleaseCapture();
            }
        }
        if d.active {
            self.pressed = None;
            self.redraw();
        }
    }

    /// Nhịp trong lúc kéo: Esc huỷ; con trỏ sát mép trên / dưới vùng trang thì cuộn.
    fn drag_tick(&mut self) {
        let Some(d) = self.tile_drag.filter(|d| d.active) else { return };
        if escape_down() {
            self.fly_back();
            return;
        }
        let lifting = d.since.elapsed().as_secs_f64() < LIFT_S + 0.03;
        if lifting {
            self.redraw();
        }
        let content = panel_content_rect(self.shape, self.scale);
        let scale = self.scale;
        if let Some(p) = self.panel.as_mut() {
            let y = (d.at.1 - content.top) as f32;
            let top = p.layout.header_bottom().unwrap_or(0) as f32;
            let bottom = p.layout.page_viewport_height() as f32;
            let step = dip_to_px(DRAG_STEP_DIP, scale);
            let dir = if y < top + DRAG_EDGE_DIP * scale {
                -step
            } else if y > bottom - DRAG_EDGE_DIP * scale {
                step
            } else {
                0
            };
            let s = p.layout.clamp_scroll(p.scroll + dir);
            if s != p.scroll {
                p.scroll = s;
                self.redraw();
            }
        }
        self.set_timer(DRAG_TIMER, if lifting { LIFT_TICK_MS } else { DRAG_TICK_MS });
    }

    /// `x, y` (toạ độ khung) nằm trong vùng trang của lưới Tiện ích.
    fn over_board(&self, x: i32, y: i32) -> bool {
        let content = panel_content_rect(self.shape, self.scale);
        self.panel.as_ref().is_some_and(|p| {
            p.layout.has_board()
                && content.contains(x, y)
                && y - content.top >= p.layout.header_bottom().unwrap_or(0)
                && y - content.top < p.layout.page_viewport_height()
        })
    }

    /// `x, y` (toạ độ khung) nằm trên đồng hồ (nới thêm vài DIP, cao hết ô).
    fn on_clock(&self, x: i32, y: i32) -> bool {
        if self.state == PillState::Line {
            return false;
        }
        let r = clock_rect_for(self.idle_shape(), self.shape, self.scale);
        let (x, y, pad) = (x as f32, y as f32, 6.0 * self.scale);
        x >= r.left - pad && x < r.right + pad && y >= r.top - pad && y < r.bottom + pad
    }

    /// `x, y` (toạ độ khung) nằm trên số của tool đang chạy.
    fn on_pill_tool_badge(&self, x: i32, y: i32) -> bool {
        if self.countdown.is_empty() || self.state == PillState::Line {
            return false;
        }
        let r = countdown_rect(self.idle_shape(), self.shape, self.scale);
        let (x, y) = (x as f32, y as f32);
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    fn on_up(&mut self, button: MouseButton, x: i32, y: i32) {
        self.file_drag = None;
        if button == MouseButton::Left {
            if let Some(from) = self.swipe.take() {
                unsafe {
                    let _ = ReleaseCapture();
                }
                let swiped = (x - from) as f32 >= SWIPE_DIP * self.scale;
                if swiped {
                    self.swipe_play();
                }
                if swiped || self.hit(x, y) == Hit::Transparent {
                    self.pressed = None;
                    if swiped {
                        self.outbox.push_back(Out::ClockSwipe);
                    }
                    self.after_drag(x, y);
                    return;
                }
            }
        }
        if button == MouseButton::Left {
            if let Some(mut d) = self.tile_drag.take() {
                self.kill_timer(DRAG_TIMER);
                unsafe {
                    let _ = ReleaseCapture();
                }
                if d.active {
                    d.at = (x, y);
                    self.pressed = None;
                    match self.drag_spot(&d) {
                        Some(to) => {
                            let key = self.panel.as_ref().and_then(|p| cell_key(&p.rows, &p.layout, d.src));
                            self.dropped = key.map(|k| (k, d.at));
                            self.outbox.push_back(Out::Input(PanelInput::Drop { src: d.src, to }));
                        }
                        // Thả ra ngoài: món bay về chỗ cũ.
                        None => {
                            self.tile_drag = Some(d);
                            self.fly_back();
                        }
                    }
                    self.redraw();
                    self.after_drag(x, y);
                    return;
                }
            }
        } else if self.tile_drag.is_some_and(|d| d.active) {
            return;
        }
        if button == MouseButton::Left && self.drag.is_some() {
            self.end_drag();
            self.pressed = None;
            self.redraw();
            self.after_drag(x, y);
            return;
        }
        let down = self.pressed.take();
        if matches!(down, Some((_, Hit::Panel(_)))) {
            self.redraw();
        }
        if self.state == PillState::Line {
            // Vạch không có nút nào: chỉ rê 300 ms mới hiện lại.
            return;
        }
        let hit = self.hit(x, y);
        // Click chỉ khi nhấn và thả trên cùng một chỗ (kéo từ chỗ khác thả lên icon không phải click).
        if down != Some((button, hit)) {
            return;
        }
        if button == MouseButton::Left && matches!(hit, Hit::Pill | Hit::PanelHead) && self.on_pill_tool_badge(x, y) {
            self.disarm_hover();
            self.outbox.push_back(Out::PillTool);
            return;
        }
        match hit {
            // Chấm trang: nhảy tới trang đó (chênh lệch so với trang hiện tại).
            Hit::Panel(id) if button == MouseButton::Left && is_dot(id) => {
                if let Some((cur, _)) = self.page {
                    let diff = i64::from(id.0 - DOT_BASE) - cur as i64;
                    if diff != 0 {
                        let d = diff.max(i64::from(i8::MIN)).min(i64::from(i8::MAX)) as i8;
                        self.outbox.push_back(Out::Input(PanelInput::Page(d)));
                    }
                }
            }
            Hit::Panel(id) if button == MouseButton::Left => self.outbox.push_back(Out::Input(PanelInput::Click(id))),
            // Chuột phải widget (ô điều khiển nhanh, icon app): model hiện menu. Chấm trang và dải thumbnail không có.
            Hit::Panel(id) if button == MouseButton::Right && !is_dot(id) && strip_cell_of(id).is_none() => {
                self.outbox.push_back(Out::Input(PanelInput::Secondary(id)));
            }
            Hit::Panel(_) => {}
            // Vùng trống của lưới Tiện ích: menu "Nhóm mới".
            Hit::PanelBody if button == MouseButton::Right && self.over_board(x, y) => {
                self.outbox.push_back(Out::Input(PanelInput::Secondary(BOARD_BG)));
            }
            // Thân viên thuốc (không phải icon hay widget): menu của island. Icon app rơi xuống `Out::Hit`.
            _ if button == MouseButton::Right
                && island_menu_on_right(hit, self.app_index(x, y).is_some() || self.badge_index(x, y).is_some()) =>
            {
                self.outbox.push_back(Out::ContextMenu(self.window.left + x, self.window.top + y));
            }
            _ => {
                let (sx, sy) = (self.window.left + x, self.window.top + y);
                self.outbox.push_back(Out::Hit(hit, button, sx as i16, sy as i16));
            }
        }
    }

    /// `sx, sy`: toạ độ màn hình của `WM_MOUSEWHEEL`.
    fn on_wheel(&mut self, sx: i32, sy: i32, delta: i16) {
        if self.state == PillState::Line || self.tile_drag.is_some_and(|d| d.active) {
            return;
        }
        self.hide_tip();
        let (x, y) = self.to_frame(sx, sy);
        let hit = self.hit(x, y);
        // Hàng thanh trượt (rãnh, núm, icon bên trái): con lăn đổi giá trị, ưu tiên hơn cuộn bảng.
        if let (PillState::Panel(_), Hit::Panel(id)) = (self.state, hit) {
            if let Some(slider) = self.panel.as_ref().and_then(|p| p.layout.wheel_target(id)) {
                self.outbox.push_back(Out::Input(PanelInput::Wheel(slider, delta)));
                return;
            }
        }
        // Cụm icon app ở trái hàng 1: con lăn cuộn ngang icon (không lật trang, kể cả khi đã hết icon để cuộn).
        if let Some(region) = self.apps_region_now().filter(|r| r.contains(x, y)) {
            self.wheel_apps = self.wheel_apps.signum().eq(&i32::from(delta).signum()).then_some(self.wheel_apps).unwrap_or(0);
            self.wheel_apps += i32::from(delta);
            let steps = self.wheel_apps / 120;
            if steps != 0 {
                self.wheel_apps -= steps * 120;
                let max = apps_max_scroll(self.apps.len(), region, self.scale);
                let s = (self.apps_scroll - steps * app_pitch(self.scale)).max(0).min(max);
                if s != self.apps_scroll {
                    self.apps_scroll = s;
                    self.cursor = Some((x, y));
                    self.refresh_hover();
                    self.redraw();
                }
            }
            return;
        }
        if matches!(self.state, PillState::Panel(_)) && !matches!(hit, Hit::System(_) | Hit::Transparent) {
            let content = panel_content_rect(self.shape, self.scale);
            let scale = self.scale;
            // Dashboard: con lăn trong vùng trang (trừ footer) lật trang, một nấc một trang. Rê trên hàng `Item`
            // (danh sách thông báo) thì chỉ cuộn danh sách, không bao giờ lật; trang dài hơn khung nhìn thì chỉ lật
            // khi chuột ở thanh tìm / tiêu đề (trừ trang kết quả tìm, vẫn cuộn như cũ).
            if self.panel.as_ref().is_some_and(|p| {
                if self.page.is_none() || !content.contains(x, y) {
                    return false;
                }
                // Cột chấm trang (mép phải vùng trang): luôn lật trang, dù trang dài hay có danh sách cuộn.
                if x >= content.right - dip_to_px(windypill_core::panel::layout::PAGE_DOTS_DIP, scale)
                    && y - content.top < p.layout.page_viewport_height()
                {
                    return true;
                }
                // Footer ghim: con lăn luôn lật trang (chỉ khung nội dung mới cuộn danh sách).
                if p.layout.footer_range().is_some() && y - content.top >= p.layout.page_viewport_height() {
                    return true;
                }
                if y - content.top >= p.layout.page_viewport_height() {
                    return false;
                }
                let pinned = p.layout.header_bottom().is_some_and(|hb| y - content.top < hb);
                let yy = y - content.top + if pinned { 0 } else { p.scroll };
                let row = p.rows.iter().zip(&p.layout.rows).find(|(_, r)| yy >= r.top && yy < r.bottom).map(|(row, _)| row);
                if matches!(row, Some(Row::Item { .. })) {
                    return false;
                }
                if p.layout.content_height <= p.layout.viewport_height {
                    return true;
                }
                let on_fixed = matches!(row, Some(Row::Search { .. }));
                let on_title = matches!(row, Some(Row::Header { .. } | Row::HeaderAction { .. }));
                (on_fixed || on_title) && !p.rows.iter().any(|r| matches!(r, Row::Result { .. }))
            }) {
                self.wheel_acc = if self.wheel_acc.signum() == i32::from(delta).signum() { self.wheel_acc } else { 0 };
                self.wheel_acc += i32::from(delta);
                if self.wheel_acc.abs() >= WHEEL_NOTCH {
                    // Lăn xuống (delta âm) = trang kế.
                    let dir: i8 = if self.wheel_acc < 0 { 1 } else { -1 };
                    self.wheel_acc = 0;
                    self.outbox.push_back(Out::Input(PanelInput::Page(dir)));
                }
                return;
            }
            if let Some(p) = self.panel.as_mut().filter(|_| content.contains(x, y)) {
                let s = wheel_scroll(&p.layout, p.scroll, delta, scale);
                if s != p.scroll {
                    p.scroll = s;
                    self.cursor = Some((x, y));
                    self.refresh_hover();
                    self.redraw();
                }
                return;
            }
        }
        self.outbox.push_back(Out::Wheel(hit, delta));
    }

    fn on_key(&mut self, vk: u16) {
        if vk == VK_ESCAPE.0 && self.tile_drag.is_some_and(|d| d.active) {
            self.cancel_tile_drag(true);
            return;
        }
        if !self.focus {
            return;
        }
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        if ctrl && vk == u16::from(b'V') {
            if let Some(text) = read_clipboard_text(self.hwnd) {
                self.outbox.push_back(Out::Input(PanelInput::Paste(text)));
            }
        } else if let Some(k) = edit_key(vk, ctrl) {
            self.outbox.push_back(Out::Input(PanelInput::Key(k)));
        }
    }

    fn handle(&mut self, m: WinMsg) {
        match m {
            WinMsg::Move(sx, sy) => {
                let (x, y) = self.to_frame(sx, sy);
                if self.tray_menu_at != Some((x, y)) {
                    self.tray_menu = false;
                }
                self.on_move(x, y)
            }
            WinMsg::Leave => self.on_leave(),
            WinMsg::Timer(id) => self.on_timer(id),
            WinMsg::Down(b, sx, sy) => {
                self.tray_menu = false;
                let (x, y) = self.to_frame(sx, sy);
                self.on_down(b, x, y)
            }
            WinMsg::Up(b, sx, sy) => {
                let (x, y) = self.to_frame(sx, sy);
                self.on_up(b, x, y)
            }
            WinMsg::Wheel(x, y, d) => {
                self.tray_menu = false;
                self.on_wheel(x, y, d)
            }
            WinMsg::Char(u) => {
                if self.focus {
                    if let Some(c) = typed_char(&mut self.high_surrogate, u) {
                        self.outbox.push_back(Out::Input(PanelInput::Char(c)));
                    }
                }
            }
            WinMsg::Key(vk) => self.on_key(vk),
            WinMsg::Activate(active) => {
                if !active && self.focus {
                    // Bấm ra ngoài khi đang nhập: đóng bảng (cả khi đang giữ), không giành lại foreground.
                    log::line("island_deactivated close_panel");
                    self.focus = false;
                    self.activatable.set(false);
                    self.high_surrogate = None;
                    unsafe { self.restore_noactivate() };
                    self.prev_foreground = HWND::default();
                    self.outbox.push_back(Out::Focus(false));
                    self.close_by_island(PillState::Idle);
                }
            }
            WinMsg::CaptureLost => {
                self.swipe = None;
                self.cancel_tile_drag(false);
                if let Some(id) = self.drag.take() {
                    // Mất capture giữa chừng (Alt+Tab, hộp thoại…): kết thúc kéo.
                    self.outbox.push_back(Out::Input(PanelInput::SlideEnd(id)));
                    self.pressed = None;
                    self.redraw();
                    let mut pt = POINT::default();
                    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                        let (x, y) = self.to_frame(pt.x, pt.y);
                        self.after_drag(x, y);
                    }
                }
            }
            WinMsg::Close => {
                // Alt+F4 (WM_SYSCOMMAND SC_CLOSE / WM_CLOSE) chỉ tới khi island đang nhận phím: như Esc, đóng bảng.
                // Cửa sổ không bao giờ bị huỷ theo đường này (wndproc đã nuốt message).
                log::line(&format!("island_close_request focus={}", self.focus));
                if self.focus {
                    self.close_by_island(PillState::Idle);
                }
            }
        }
    }

    /// Ẩn island: về idle ngay (không hiệu ứng), đóng bảng (báo app), thôi nhận phím, tắt mọi timer.
    fn reset_hidden(&mut self) {
        self.release_focus();
        self.hold_open = false;
        if matches!(self.state, PillState::Panel(_)) {
            self.outbox.push_back(Out::Closed);
        }
        self.end_drag();
        self.cancel_tile_drag(true);
        self.swipe_fx = None;
        self.glide = None;
        self.dropped = None;
        self.disarm_hover();
        self.disarm_grace();
        self.disarm_leave();
        self.state = PillState::Idle;
        self.anim = None;        set_row_floor_dip(None);
        self.fade = None;
        self.panel = None;
        self.fading = None;
        // Không để thumbnail nào ở lại sau khi island ẩn.
        self.reset_page_state();
        self.strip = None;
        self.hover = None;
        self.pressed = None;
        self.cursor = None;
        self.shape = self.idle_shape();
        self.sync_windows();
        self.draw();
        if let Some(g) = &self.gfx {
            g.trim();
        }
    }
}

/// Văn bản trong clipboard (`CF_UNICODETEXT`). Có thể là mật khẩu: bộ đệm tạm được xoá, không ghi log.
fn read_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        OpenClipboard(Some(hwnd)).ok()?;
        let text = (|| {
            let h = GetClipboardData(CF_UNICODETEXT).ok()?;
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *p.add(len) != 0 {
                len += 1;
            }
            let mut units = std::slice::from_raw_parts(p, len).to_vec();
            let _ = GlobalUnlock(g);
            let s = String::from_utf16_lossy(&units);
            units.iter_mut().for_each(|u| *u = 0);
            Some(s)
        })();
        let _ = CloseClipboard();
        text
    }
}

impl Shared {
    /// Chạy `f` trên trạng thái, rồi xử lý message tới trong lúc đó, rồi gọi callback của app.
    fn run<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        let r = {
            let mut st = self.st.borrow_mut();
            let r = f(&mut st);
            loop {
                let next = self.queue.borrow_mut().pop_front();
                match next {
                    Some(m) => st.handle(m),
                    None => {
                        // Mọi thay đổi trạng thái đi qua đây: báo máy tự ẩn (có thể vào/rời vạch, gửi thêm
                        // message đồng bộ vào hàng đợi — xử lý tiếp rồi báo lại).
                        st.sync_auto();
                        if self.queue.borrow().is_empty() {
                            break;
                        }
                    }
                }
            }
            r
        };
        self.flush();
        r
    }

    /// Message từ WndProc: xử lý ngay, hoặc xếp hàng nếu trạng thái đang được mượn (tái nhập).
    fn dispatch(&self, m: WinMsg) {
        let busy = self.st.try_borrow_mut().is_err();
        if busy {
            self.queue.borrow_mut().push_back(m);
        } else {
            self.run(|st| st.handle(m));
        }
    }

    /// Gọi callback cho từng việc trong `outbox`, không giữ mượn nào trong lúc gọi
    /// (callback có thể gọi lại `Island`).
    fn flush(&self) {
        if self.flushing.replace(true) {
            return;
        }
        loop {
            let Ok(mut st) = self.st.try_borrow_mut() else { break };
            let Some(out) = st.outbox.pop_front() else { break };
            drop(st);
            self.call(out);
        }
        self.flushing.set(false);
    }

    fn call(&self, out: Out) {
        macro_rules! invoke {
            ($field:ident, |$f:ident| $call:expr) => {{
                let taken = self.cbs.try_borrow_mut().ok().and_then(|mut c| c.$field.take());
                if let Some(mut $f) = taken {
                    $call;
                    if let Ok(mut c) = self.cbs.try_borrow_mut() {
                        if c.$field.is_none() {
                            c.$field = Some($f);
                        }
                    }
                }
            }};
        }
        match out {
            Out::Hit(hit, b, x, y) => invoke!(on_hit, |f| f(hit, b, x, y)),
            Out::Expand => invoke!(on_expand, |f| f()),
            Out::Input(i) => invoke!(on_input, |f| f(i)),
            Out::Closed => invoke!(on_closed, |f| f()),
            Out::Wheel(hit, d) => invoke!(on_wheel, |f| f(hit, d)),
            Out::Focus(on) => invoke!(on_focus, |f| f(on)),
            Out::ContextMenu(x, y) => invoke!(on_context_menu, |f| f(x, y)),
            Out::ClockSwipe => invoke!(on_clock_swipe, |f| f()),
            Out::PillTool => invoke!(on_pill_tool, |f| f()),
            Out::FileDrag(id) => invoke!(on_file_drag, |f| f(id)),
            Out::Hover(id) => invoke!(on_hover, |f| f(id)),
            Out::ThumbsGone => invoke!(on_thumbs_gone, |f| f()),
        }
    }

    /// Hook của app cho message island không tự xử lý; không giữ mượn nào trong lúc gọi.
    fn hook(&self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let mut hook = self.cbs.try_borrow_mut().ok()?.hook.take()?;
        let r = hook(msg, wparam, lparam);
        if let Ok(mut c) = self.cbs.try_borrow_mut() {
            if c.hook.is_none() {
                c.hook = Some(hook);
            }
        }
        r
    }
}

impl Island {
    pub fn create(monitor: Rect, scale: f32) -> Result<Island> {
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                lpszClassName: CLASS_NAME,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let vc = WNDCLASSW {
                lpfnWndProc: Some(visual_wndproc),
                hInstance: instance.into(),
                lpszClassName: VISUAL_CLASS_NAME,
                ..Default::default()
            };
            RegisterClassW(&vc);
            // Cỡ ban đầu; `layout` ngay sau đó đặt cỡ thật theo vùng làm việc.
            let (w, h) = window_size_for_dashboard(scale, 0, 0);
            let left = monitor.left + (monitor.width() - w) / 2;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                CLASS_NAME,
                w!("WindyPill"),
                WS_POPUP,
                left,
                monitor.top,
                w,
                h,
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            // Cửa sổ vẽ thuộc (owned) cửa sổ nhận chuột: luôn nằm trên nó, xuyên chuột hoàn toàn.
            let visual = match CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_NOREDIRECTIONBITMAP
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                VISUAL_CLASS_NAME,
                w!("WindyPill visual"),
                WS_POPUP,
                left,
                monitor.top,
                w,
                h,
                Some(hwnd),
                None,
                Some(instance.into()),
                None,
            ) {
                Ok(v) => v,
                Err(e) => {
                    let _ = DestroyWindow(hwnd);
                    return Err(e);
                }
            };
            // Cửa sổ layered chỉ hiện sau lần đặt thuộc tính đầu tiên; nội dung vẫn do DComp vẽ.
            let _ = SetLayeredWindowAttributes(visual, COLORREF(0), 255, LWA_ALPHA);
            let defaults = Appearance::default();
            let fill = fill_of(&defaults);
            let gfx = match Gfx::new(visual) {
                Ok(mut g) => {
                    g.set_fill(fill.0, fill.1, fill.2);
                    g
                }
                Err(e) => {
                    let _ = DestroyWindow(visual);
                    let _ = DestroyWindow(hwnd);
                    return Err(e);
                }
            };
            let activatable = Rc::new(Cell::new(false));
            let shared = Box::new(Shared {
                st: RefCell::new(Inner {
                    hwnd,
                    visual,
                    gfx: Some(gfx),
                    gfx_rebuilt: false,
                    fill,
                    look: defaults,
                    auto: AutoHide::new(defaults.auto_hide),
                    menu_open: false,
                    tray_menu: false,
                    tray_menu_at: None,
                    scale,
                    window: Rect { left: 0, top: 0, right: 0, bottom: 0 },
                    state: PillState::Idle,
                    shape: shape_idle_for(&Appearance::default()),
                    anim: None,
                    anim_p: 1.0,
                    clock_slide: ClockSlide::default(),
                    board_scroll: None,
                    fade: None,
                    panel: None,
                    fading: None,
                    dash_max_px: 0,
                    strip: None,
                    thumb_icon: None,
                    app_icon_keys: Vec::new(),
                    page: None,
                    flip_pending: None,
                    flip: None,
                    wheel_acc: 0,
                    wheel_apps: 0,
                    badges: Vec::new(),
                    badge_hover: None,
                    apps: Vec::new(),
                    apps_scroll: 0,
                    apps_hover: None,
                    edge_armed: false, pulse_since: None, pulse: 0.0,
                    countdown: String::new(),
                    countdown_tool: PillTool::Timer,
                    hover_sent: None,
            tip: TipHover::default(),
                    region: None,
                    visual_h: 0,
                    tray_ids: Vec::new(),
                    tray: Vec::new(),
                    sys: Vec::new(),
                    sys_kinds: Vec::new(),
                    clock: String::new(),
                    date: String::new(),
                    hover: None,
                    pressed: None,
                    drag: None,
                    swipe: None,
                    swipe_played: false,
                    swipe_fx: None,
                    tile_drag: None,
                    file_drag: None,
                    glide: None,
                    dropped: None,
                    cursor: None,
                    tracking: false,
                    hover_pending: false,
                    hover_block: false,
                    leave_guard: LeaveGuard::default(),
                    leave_armed: false,
                    grace_armed: false,
                    hold_open: false,
                    recording: false,
                    focus: false,
                    prev_foreground: HWND::default(),
                    dropped_noactivate: false,
                    high_surrogate: None,
                    activatable: activatable.clone(),
                    outbox: VecDeque::new(),
                }),
                queue: RefCell::new(VecDeque::new()),
                cbs: RefCell::new(Callbacks::default()),
                activatable,
                flushing: Cell::new(false),
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, &*shared as *const Shared as isize);
            let island = Island { shared };
            island.shared.run(|st| st.layout(monitor, scale))?;
            Ok(island)
        }
    }

    fn run<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        self.shared.run(f)
    }

    fn read<R>(&self, f: impl FnOnce(&Inner) -> R) -> R {
        f(&self.shared.st.borrow())
    }

    /// Cửa sổ nhận chuột (AppBar, message của app, timer đăng ký vào đây).
    pub fn hwnd(&self) -> HWND {
        self.read(|st| st.hwnd)
    }

    pub fn state(&self) -> PillState {
        self.read(|st| st.state)
    }

    /// Icon huy hiệu (chỉ số trong danh sách của `set_badges`) tại toạ độ màn hình `sx, sy`; chỉ ở idle.
    pub fn badge_at(&self, sx: i32, sy: i32) -> Option<usize> {
        self.read(|st| {
            let (x, y) = st.to_frame(sx, sy);
            st.badge_index(x, y)
        })
    }

    /// Idle ↔ Expanded. Đang mở bảng thì đóng bảng (có báo `on_panel_closed`). `Panel` bị bỏ qua:
    /// mở bảng bằng `open_panel`.
    pub fn set_state(&mut self, s: PillState) {
        self.run(|st| st.set_state(s));
    }

    /// Mở bảng `kind` (từ mở rộng, idle hoặc bảng khác): spring sang `shape_panel` theo nội dung, nội dung cũ
    /// mờ trong 40% đầu, mới hiện trong 60% cuối. Đúng bảng đang mở thì như `set_panel_rows`.
    pub fn open_panel(&mut self, kind: PanelKind, rows: Vec<Row>) {
        self.run(|st| st.open_panel(kind, rows));
    }

    /// Hàng mới cho bảng đang mở: bố cục lại, giữ cuộn (đã kẹp), đổi chiều cao bằng spring nếu khác.
    pub fn set_panel_rows(&mut self, rows: Vec<Row>) {
        self.run(|st| st.set_panel_rows(rows));
    }

    /// Đóng bảng về `to` (`Idle` hoặc `Expanded`); thôi nhận phím. Không gọi `on_panel_closed`
    /// (app tự đóng thì đã biết). Huỷ cả dải thumbnail và chấm trang.
    pub fn close_panel(&mut self, to: PillState) {
        self.run(|st| st.close_panel(to));
    }

    /// Như `close_panel` nhưng không trả foreground cho cửa sổ trước đó: app sắp chuyển/mở cửa sổ khác và island
    /// còn là foreground nên được phép làm việc đó.
    pub fn close_panel_keep_focus(&mut self, to: PillState) {
        self.run(|st| {
            st.prev_foreground = HWND::default();
            st.hover_block = true;
            st.close_panel(to)
        });
    }

    /// Chấm trang của bảng đang mở: (trang hiện tại từ 0, tổng số trang) từ `PanelModel::page_dots`; `None` = không
    /// phân trang. Gọi TRƯỚC `set_panel_rows` của lần đổi trang: trang đổi thì dải thumbnail bị huỷ và `set_panel_rows`
    /// kế tiếp chạy hiệu ứng lật (≤ 200 ms, cuộn vùng trang, footer đứng yên). Con lăn trong vùng trang (không phải
    /// thanh trượt, trang không cuộn) → `PanelInput::Page(±1)`; bấm chấm → `PanelInput::Page(chênh lệch)`.
    pub fn set_page(&mut self, page: Option<(usize, usize)>) {
        self.run(|st| st.set_page(page));
    }

    /// Hiện dải thumbnail DWM ngay dưới dashboard cho các cửa sổ `wids` (HWND, thứ tự = `thumb_id(i)`): đăng ký
    /// `DwmRegisterThumbnail` trên cửa sổ vẽ của island, đọc cỡ nguồn, xếp bằng `thumb_layout`, cửa sổ island cao thêm.
    /// Cửa sổ thu nhỏ vẽ icon + `Đã thu nhỏ`; cửa sổ đóng giữa chừng bị bỏ ngay. Chỉ khi dashboard đang mở;
    /// gọi lại thì thay dải cũ. Bấm thumbnail → `PanelInput::Click(thumb_id(i))`, bấm `×` →
    /// `PanelInput::Click(thumb_close_id(i))`.
    pub fn show_thumbs(&mut self, wids: &[isize]) {
        self.run(|st| st.show_thumbs(wids));
    }

    /// Cuộn bảng đang mở một nấc con lăn: dir > 0 xuống, < 0 lên. Danh sách ngắn thì không đổi.
    pub fn scroll_panel(&mut self, dir: i8) {
        self.run(|st| {
            let scale = st.scale;
            let Some(p) = st.panel.as_mut() else { return };
            let s = wheel_scroll(&p.layout, p.scroll, -i16::from(dir.signum()) * 120, scale);
            if s != p.scroll {
                p.scroll = s;
                st.refresh_hover();
                st.redraw();
            }
        });
    }

    /// Huỷ mọi thumbnail (idempotent).
    pub fn hide_thumbs(&mut self) {
        self.run(|st| st.hide_thumbs());
    }

    /// Huy hiệu thông báo trên viên thuốc idle: (khoá icon app, số), tối đa `BADGE_MAX_APPS`; rỗng = bỏ. Icon nằm
    /// chung cache với `set_app_icons` (app gửi kèm khoá). Viên thuốc idle rộng ra / hẹp lại theo số icon.
    pub fn set_badges(&mut self, badges: Vec<(u64, usize)>) {
        self.run(|st| {
            let mut b = badges;
            b.truncate(BADGE_MAX_APPS);
            if b == st.badges {
                return;
            }
            set_badge_ext_dip(badge_ext_for(b.len()));
            st.badges = b;
            st.badge_hover = None;
            st.refit_width();
        });
    }

    /// Mọi app đang mở ở cụm trái hàng 1 (khoá icon, số thông báo), thứ tự = thứ tự cụm; rỗng = ẩn cụm. Giữ độ cuộn
    /// (đã kẹp) khi danh sách đổi.
    pub fn set_apps(&mut self, apps: Vec<(u64, usize)>) {
        self.run(|st| {
            if apps == st.apps {
                return;
            }
            st.apps = apps;
            st.apps_hover = None;
            let region = apps_region(st.idle_shape(), st.shape, st.scale);
            st.apps_scroll = st.apps_scroll.max(0).min(apps_max_scroll(st.apps.len(), region, st.scale));
            st.redraw();
        });
    }

    /// Icon app (chỉ số trong danh sách của `set_apps`) tại toạ độ màn hình `sx, sy`; chỉ khi hàng 1 đã giãn.
    pub fn app_at(&self, sx: i32, sy: i32) -> Option<usize> {
        self.read(|st| {
            let (x, y) = st.to_frame(sx, sy);
            st.app_index(x, y)
        })
    }

    /// Đếm ngược Hẹn giờ (`mm:ss`) cạnh đồng hồ ở mọi trạng thái trừ vạch; `None` = bỏ. Viên thuốc idle rộng ra / hẹp lại
    /// khi có / hết đếm ngược; chỉ đổi chữ thì chỉ vẽ lại.
    pub fn set_countdown(&mut self, shown: Option<(PillTool, &str)>) {
        self.run(|st| {
            let (tool, text) = shown.unwrap_or((st.countdown_tool, ""));
            if st.countdown == text && st.countdown_tool == tool {
                return;
            }
            st.countdown_tool = tool;
            let was = !st.countdown.is_empty();
            st.countdown = text.to_owned();
            if was == !text.is_empty() {
                st.redraw();
                return;
            }
            set_timer_ext_dip(!text.is_empty());
            st.refit_width();
        });
    }

    /// Khoá icon (cùng `AppCell::icon`) của app đang hiện dải thumbnail: ô cửa sổ thu nhỏ vẽ icon này.
    pub fn set_thumb_icon(&mut self, key: Option<u64>) {
        self.run(|st| {
            st.thumb_icon = key;
            if let Some(s) = st.strip.as_mut() {
                s.icon = key;
                st.redraw();
            }
        });
    }

    /// Icon app của dashboard (dải app, kết quả tìm, ô thu nhỏ): cặp (khoá, `HICON`); thay toàn bộ tập trước. Bitmap
    /// nằm chung cache với icon khay, tra theo khoá `u64` (`AppCell::icon`, `Row::Result::icon`). Gọi lại sau
    /// `take_gfx_rebuilt`.
    pub fn set_app_icons(&mut self, icons: &[IconImage]) {
        self.run(|inner| {
            let mut newly = false;
            let keys: Vec<u64> = match inner.gfx.as_mut() {
                Some(gfx) => icons
                    .iter()
                    .filter(|i| {
                        let had = gfx.has_icon(i.key);
                        let ok = gfx.load_icon(i.key, i.hicon);
                        newly |= ok && !had;
                        ok
                    })
                    .map(|i| i.key)
                    .collect(),
                None => icons.iter().map(|i| i.key).collect(),
            };
            let removed = keys != inner.app_icon_keys;
            inner.app_icon_keys = keys;
            let keep: Vec<u64> = inner.tray.iter().chain(&inner.app_icon_keys).copied().collect();
            if let Some(gfx) = inner.gfx.as_mut() {
                gfx.retain_icons(&keep);
            }
            if newly || removed {
                inner.redraw();
            }
        });
    }

    /// Widget của bảng dưới con trỏ đổi (`None` = không trên widget nào hoặc rời island): app đặt timer 400 ms rồi gửi
    /// `PanelInput::Hover`. Không timer trong island.
    pub fn on_panel_hover(&mut self, f: Box<dyn FnMut(Option<WidgetId>)>) {
        self.shared.cbs.borrow_mut().on_hover = Some(f);
    }

    /// Island tự bỏ dải thumbnail (đổi DPI / màn hình, mọi cửa sổ đích đã đóng hay không đăng ký được): app báo
    /// cho model (`PanelInput::Hover(None)`) để nó thôi giữ mở. Không gọi khi chính app gọi `hide_thumbs`.
    pub fn on_thumbs_gone(&mut self, f: Box<dyn FnMut()>) {
        self.shared.cbs.borrow_mut().on_thumbs_gone = Some(f);
    }

    /// Thao tác trên widget của bảng (click, kéo thanh trượt, phím, dán).
    pub fn on_panel_input(&mut self, f: Box<dyn FnMut(PanelInput)>) {
        self.shared.cbs.borrow_mut().on_input = Some(f);
    }

    /// Island tự đóng bảng: hết giờ sau khi chuột rời, mất kích hoạt khi đang nhập, bị ẩn, `set_state`.
    pub fn on_panel_closed(&mut self, f: Box<dyn FnMut()>) {
        self.shared.cbs.borrow_mut().on_closed = Some(f);
    }

    /// Con lăn ngoài vùng nội dung bảng (icon hệ thống, viên thuốc mở rộng…): `Hit` và delta gốc.
    pub fn on_wheel(&mut self, f: Box<dyn FnMut(Hit, i16)>) {
        self.shared.cbs.borrow_mut().on_wheel = Some(f);
    }

    /// Island bắt đầu/thôi nhận phím (kể cả khi tự thôi vì mất kích hoạt): app tắt phím tắt ` + Space
    /// trong lúc đó để ` gõ vào ô nhập không bị nuốt.
    pub fn on_keyboard_focus(&mut self, f: Box<dyn FnMut(bool)>) {
        self.shared.cbs.borrow_mut().on_focus = Some(f);
    }

    /// Không đóng bảng khi chuột rời (đang nhập). Thôi giữ khi chuột đã ở ngoài: bắt đầu đếm 0,8 s.
    pub fn set_hold_open(&mut self, hold: bool) {
        self.run(|st| st.set_hold_open(hold));
    }

    /// Bật: nhớ cửa sổ foreground, kích hoạt island để nhận `WM_CHAR`/`WM_KEYDOWN`.
    /// Tắt: trả foreground về cửa sổ đã nhớ (nếu còn).
    pub fn set_keyboard_focus(&mut self, on: bool) {
        self.run(|st| st.set_keyboard_focus(on));
    }

    pub fn has_keyboard_focus(&self) -> bool {
        self.read(|st| st.focus)
    }

    /// Ảnh chụp trạng thái cho demo/kiểm thử (không dùng trong app).
    #[doc(hidden)]
    pub fn debug_snapshot(&self) -> IslandDebug {
        self.read(|st| IslandDebug {
            state: st.state,
            shape: st.shape,
            animating: st.animating(),
            scroll: st.panel.as_ref().map_or(0, |p| p.scroll),
            viewport: st.panel.as_ref().map_or(0, |p| p.layout.viewport_height),
            hover: st.hover,
            focus: st.focus,
            hold_open: st.hold_open,
            leave_armed: st.leave_armed,
            collapse_armed: st.auto.collapse_armed(),
            reveal_armed: st.auto.reveal_armed(),
            region: st.region,
            window: st.window,
            input: window_rect(st.hwnd),
            visual: window_rect(st.visual),
        })
    }

    /// Có hiệu ứng đang chạy: vòng lặp chính gọi `tick` mỗi khung.
    pub fn animating(&self) -> bool {
        self.read(|st| st.animating())
    }

    pub fn tick(&mut self) -> bool {
        self.run(|st| st.tick())
    }

    pub fn set_tray_icons(&mut self, icons: &[IconImage]) {
        self.run(|inner| {
            // Icon nạp lỗi bị bỏ cùng id của nó, nên ô sau không nhận nhầm click của ô trước.
            // Chưa có Gfx (đang chờ dựng lại sau mất thiết bị) thì giữ cả danh sách; nạp sau khi dựng lại.
            let mut newly_loaded = false;
            let shown: Vec<&IconImage> = match inner.gfx.as_mut() {
                Some(gfx) => icons
                    .iter()
                    .filter(|i| {
                        let had = gfx.has_icon(i.key);
                        let ok = gfx.load_icon(i.key, i.hicon);
                        newly_loaded |= ok && !had;
                        ok
                    })
                    .collect(),
                None => icons.iter().collect(),
            };
            let keys: Vec<u64> = shown.iter().map(|i| i.key).collect();
            let ids: Vec<u64> = shown.iter().map(|i| i.id).collect();
            if let Some(gfx) = inner.gfx.as_mut() {
                // Giữ cả bitmap icon app (cùng cache).
                let keep: Vec<u64> = keys.iter().chain(&inner.app_icon_keys).copied().collect();
                gfx.retain_icons(&keep);
            }
            if keys == inner.tray && ids == inner.tray_ids {
                // Cùng danh sách nhưng bitmap vừa nạp lại (sau khi dựng lại Gfx): vẽ lại.
                if newly_loaded {
                    inner.redraw();
                }
            } else {
                inner.tray = keys;
                inner.tray_ids = ids;
                // Icon đang hover có thể đã mất.
                if let Some(Hit::TrayIcon(id)) = inner.hover {
                    if !inner.tray_ids.contains(&id) {
                        inner.hover = None;
                    }
                }
                // Lưới khay đang mở: số icon đổi thì chiều cao của hàng đổi theo.
                let rows = inner.panel.as_ref().map(|p| p.rows.clone()).filter(|r| r.iter().any(|r| matches!(r, Row::TrayGrid)));
                match rows {
                    Some(rows) => inner.set_panel_rows(rows),
                    None => inner.redraw(),
                }
            }
        });
    }

    /// Icon hệ thống dạng SVG (viewBox 24×24), trái sang phải.
    pub fn set_system_icons(&mut self, svgs: Vec<String>) {
        self.run(|inner| {
            if svgs != inner.sys {
                inner.sys = svgs;
                if let Some(Hit::System(i)) = inner.hover {
                    if i >= inner.sys.len() {
                        inner.hover = None;
                    }
                }
                inner.redraw();
            }
        });
    }

    /// Bảng ứng với từng icon hệ thống (cùng thứ tự với `set_system_icons`): icon của bảng đang mở được tô sáng.
    pub fn set_system_kinds(&mut self, kinds: Vec<Option<PanelKind>>) {
        self.run(|inner| {
            if kinds != inner.sys_kinds {
                inner.sys_kinds = kinds;
                inner.redraw();
            }
        });
    }

    pub fn set_clock(&mut self, clock: &str, date: &str) {
        self.run(|inner| {
            if inner.clock != clock || inner.date != date {
                inner.clock = clock.to_owned();
                inner.date = date.to_owned();
                // Giờ kèm ngày dài hơn "20:37": nới vùng đồng hồ của viên thuốc idle.
                let wide = clock.chars().count() > 6;
                if wide != clock_wide() {
                    set_clock_wide(wide);
                    inner.refit_width();
                    return;
                }
                inner.redraw();
            }
        });
    }

    /// Giao diện đã lưu: nền viên thuốc (và vạch) = `color` với độ đục `opacity` ở mọi trạng thái (chữ/icon vẫn
    /// đục); hình vạch (`line_thickness_px`, `line_width_dip`); tự ẩn (`auto_hide`, như `set_auto_hide`).
    /// Kẹp trước khi dùng. Mặc định (trước lần gọi đầu) là `Appearance::default()`. Không đọc registry: app truyền vào.
    pub fn set_appearance(&mut self, a: &Appearance) {
        let a = a.clamped();
        self.run(|inner| inner.set_look(a));
    }

    /// Phím đánh thức (Ctrl+Alt+Space): đang ở vạch do tự ẩn thì hiện lại idle.
    pub fn wake(&mut self) {
        self.run(|inner| {
            let cmds = inner.auto.wake();
            inner.apply(cmds);
        });
    }

    /// Tự ẩn: bật thì idle 2 s không tương tác thu về vạch; tắt khi đang ở vạch (và không toàn màn hình) thì
    /// hiện lại idle ngay.
    pub fn set_auto_hide(&mut self, on: bool) {
        self.run(|inner| {
            let look = Appearance { auto_hide: on, ..inner.look };
            inner.set_look(look);
        });
    }

    /// App toàn màn hình (`ABN_FULLSCREENAPP`): bật → thu về vạch ngay (kể cả tự ẩn tắt; đang mở bảng thì
    /// đóng bảng, báo `on_panel_closed`); trong lúc đó áp luật tự ẩn. Tắt → tự ẩn tắt thì về idle.
    /// Không ẩn hẳn island.
    pub fn set_fullscreen(&mut self, on: bool) {
        self.run(|inner| {
            let cmds = inner.auto.set_fullscreen(on);
            inner.apply(cmds);
        });
    }

    /// Đang ghi âm thì island không tự thu về vạch.
    pub fn set_recording(&mut self, on: bool) {
        self.run(|inner| inner.recording = on);
    }

    /// Menu chuột phải của app đang mở: coi như đang tương tác (không thu về vạch).
    pub fn set_menu_open(&mut self, open: bool) {
        self.run(|inner| inner.set_menu_open(open));
    }

    /// Vừa chuyển chuột phải cho app khay (menu của nó có thể đang mở): coi như đang tương tác. Island tự thôi khi
    /// chuột quay lại viên thuốc; app thôi khi menu đó đóng hoặc foreground đổi sang app khác.
    pub fn set_tray_menu_open(&mut self, open: bool) {
        self.run(|inner| {
            inner.tray_menu = open;
            inner.tray_menu_at = if open { inner.cursor } else { None };
        });
    }

    /// Chuột phải lên thân viên thuốc (idle, mở rộng, nền bảng; không phải icon hay widget): toạ độ màn hình.
    /// Vạch không có menu.
    pub fn on_context_menu(&mut self, f: Box<dyn FnMut(i32, i32)>) {
        self.shared.cbs.borrow_mut().on_context_menu = Some(f);
    }

    /// Vuốt sang phải (từ 40 DIP) bắt đầu trên đồng hồ.
    /// Kéo một dòng của Kệ file ra ngoài (chuột trái giữ và kéo quá ngưỡng).
    pub fn on_file_drag(&mut self, f: Box<dyn FnMut(WidgetId)>) {
        self.shared.cbs.borrow_mut().on_file_drag = Some(f);
    }

    pub fn on_pill_tool(&mut self, f: Box<dyn FnMut()>) {
        self.shared.cbs.borrow_mut().on_pill_tool = Some(f);
    }

    pub fn on_clock_swipe(&mut self, f: Box<dyn FnMut()>) {
        self.shared.cbs.borrow_mut().on_clock_swipe = Some(f);
    }

    pub fn relayout(&mut self, monitor: Rect, scale: f32) {
        if let Err(e) = self.run(|st| st.layout(monitor, scale)) {
            log::line(&format!("relayout_failed {e}"));
        }
    }

    /// Đồ hoạ vừa được dựng lại sau khi mất thiết bị (lần gọi đầu sau đó trả true):
    /// bitmap icon khay đã mất, app cần gọi lại `set_tray_icons`.
    pub fn take_gfx_rebuilt(&mut self) -> bool {
        self.run(|st| std::mem::take(&mut st.gfx_rebuilt))
    }

    /// Ẩn: về idle ngay (cả từ vạch), đóng bảng (báo `on_panel_closed`), thôi nhận phím, tắt timer.
    /// Hiện: ở idle; luật tự ẩn đếm 2 s như thường.
    pub fn show(&mut self, visible: bool) {
        let (hwnd, visual) = self.read(|st| (st.hwnd, st.visual));
        if !visible {
            self.run(|st| {
                let cmds = st.auto.set_visible(false);
                st.apply(cmds);
                st.reset_hidden();
            });
        }
        unsafe {
            let cmd = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
            let _ = ShowWindow(visual, cmd);
            let _ = ShowWindow(hwnd, cmd);
        }
        if visible {
            self.run(|st| {
                let cmds = st.auto.set_visible(true);
                st.apply(cmds);
            });
        }
    }

    pub fn is_visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd()).as_bool() }
    }

    /// Click lên viên thuốc (ngoài widget bảng): `Hit`, nút chuột, toạ độ màn hình.
    pub fn on_hit(&mut self, f: HitCallback) {
        self.shared.cbs.borrow_mut().on_hit = Some(f);
    }

    /// Gọi khi viên thuốc bắt đầu giãn từ idle (đọc trạng thái hệ thống trước khi nội dung hiện ra).
    pub fn on_expand(&mut self, f: Box<dyn FnMut()>) {
        self.shared.cbs.borrow_mut().on_expand = Some(f);
    }

    /// Mọi message island không tự xử lý (AppBar, timer của app, TaskbarCreated…).
    pub fn set_message_hook(&mut self, f: MessageHook) {
        self.shared.cbs.borrow_mut().hook = Some(f);
    }
}

impl Drop for Island {
    fn drop(&mut self) {
        let (hwnd, visual) = self.read(|st| (st.hwnd, st.visual));
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            // Thumbnail DWM (đích là cửa sổ vẽ) và Gfx (target DComp của cửa sổ vẽ) huỷ trước cửa sổ.
            self.shared.st.borrow_mut().strip = None;
            self.shared.st.borrow_mut().gfx = None;
            let _ = DestroyWindow(visual);
            let _ = DestroyWindow(hwnd);
        }
    }
}

/// Khung vẽ của một bảng (kèm bitmap khay cho `TrayGrid`).
fn panel_frame<'a>(p: &'a PanelData, tray: &'a [u64], alpha: f32, pulse: f32) -> PanelFrame<'a> {
    let mut pf = PanelFrame::new(p.kind, &p.rows, &p.layout, p.scroll, alpha);
    pf.tray = tray;
    pf.pulse = pulse;
    pf
}
/// Chiều cao (px) vùng làm việc của màn hình chứa `monitor` (trừ taskbar/AppBar); lỗi thì 95% màn hình.
fn work_area_height(monitor: Rect) -> i32 {
    let r = RECT { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.bottom };
    unsafe {
        let hm = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(hm, &mut mi).as_bool() {
            let h = mi.rcWork.bottom - mi.rcWork.top;
            if h > 0 {
                return h;
            }
        }
    }
    monitor.height() * 95 / 100
}

/// Id giả của chấm trang (xem `DOT_BASE`).
fn is_dot(id: WidgetId) -> bool {
    (DOT_BASE..DOT_BASE + 64).contains(&id.0)
}
fn window_rect(hwnd: HWND) -> Rect {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

fn lparam_xy(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32)
}

/// Cửa sổ vẽ: không nhận chuột (đã `WS_EX_TRANSPARENT`; `HTTRANSPARENT` thêm cho chắc).
unsafe extern "system" fn visual_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        // Không bao giờ kích hoạt nên không nhận Alt+F4, nhưng cũng không để ai đóng được.
        WM_CLOSE => LRESULT(0),
        WM_SYSCOMMAND if (wparam.0 & 0xFFF0) as u32 == SC_CLOSE => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Chỉ dịch message: mọi thay đổi trạng thái đi qua `Shared::dispatch`.
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Shared;
    if p.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    // Chỉ tham chiếu chung: mọi trạng thái nằm trong RefCell/Cell.
    let s = &*p;
    // Chuột (trừ con lăn, vốn đã là toạ độ màn hình): client → màn hình theo vị trí cửa sổ lúc này.
    let (x, y) = {
        let (cx, cy) = lparam_xy(lparam);
        let mut pt = POINT { x: cx, y: cy };
        if matches!(msg, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP) {
            let _ = ClientToScreen(hwnd, &mut pt);
        }
        (pt.x, pt.y)
    };
    let m = match msg {
        WM_MOUSEACTIVATE => {
            return LRESULT(if s.activatable.get() { MA_ACTIVATE } else { MA_NOACTIVATE } as isize);
        }
        WM_MOUSEMOVE => WinMsg::Move(x, y),
        WM_MOUSELEAVE => WinMsg::Leave,
        WM_TIMER if matches!(wparam.0, HOVER_TIMER..=EDGE_TIMER | DRAG_TIMER | PULSE_TIMER | TIP_TIMER) => WinMsg::Timer(wparam.0),
        WM_LBUTTONDOWN => WinMsg::Down(MouseButton::Left, x, y),
        WM_RBUTTONDOWN => WinMsg::Down(MouseButton::Right, x, y),
        WM_LBUTTONUP => WinMsg::Up(MouseButton::Left, x, y),
        WM_RBUTTONUP => WinMsg::Up(MouseButton::Right, x, y),
        WM_MOUSEWHEEL => WinMsg::Wheel(x, y, ((wparam.0 >> 16) & 0xFFFF) as u16 as i16),
        WM_CHAR => WinMsg::Char(wparam.0 as u16),
        WM_KEYDOWN => WinMsg::Key(wparam.0 as u16),
        WM_ACTIVATE => {
            s.dispatch(WinMsg::Activate((wparam.0 & 0xFFFF) as u32 != WA_INACTIVE));
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        WM_CAPTURECHANGED => {
            s.dispatch(WinMsg::CaptureLost);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        // Alt+F4 khi island đang nhận phím: DefWindowProc sẽ DestroyWindow cả island lẫn cửa sổ vẽ (app sống
        // tiếp với hwnd chết). Nuốt và để island đóng bảng như Esc.
        WM_CLOSE => WinMsg::Close,
        WM_SYSCOMMAND if (wparam.0 & 0xFFF0) as u32 == SC_CLOSE => WinMsg::Close,
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        _ => {
            if let Some(r) = s.hook(msg, wparam, lparam) {
                return r;
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
    };
    s.dispatch(m);
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::{cursor_owned, spring_for, typed_char, edit_key, COLLAPSE_SPRING, EXPAND_SPRING, SHRINK_SPRING};
    use windows::Win32::Foundation::HWND;

    #[test]
    fn cursor_owned_only_for_island_windows() {
        let (input, visual, other) = (HWND(10 as *mut _), HWND(20 as *mut _), HWND(30 as *mut _));
        assert!(cursor_owned(input, &[input, visual]));
        assert!(cursor_owned(visual, &[input, visual]));
        assert!(!cursor_owned(other, &[input, visual]), "a window over the panel counts as outside");
        assert!(!cursor_owned(HWND(std::ptr::null_mut()), &[input, HWND(std::ptr::null_mut())]));
    }
    use windypill_core::geometry::{shape_expanded, shape_idle, shape_panel, PillState};
    use windypill_core::panel::{EditKey, PanelKind};

    #[test]
    fn right_click_on_app_icon_is_not_the_island_menu() {
        use super::island_menu_on_right;
        use windypill_core::geometry::Hit;
        assert!(island_menu_on_right(Hit::Pill, false));
        assert!(island_menu_on_right(Hit::PanelHead, false));
        assert!(!island_menu_on_right(Hit::Pill, true));
        assert!(!island_menu_on_right(Hit::PanelHead, true));
        assert!(!island_menu_on_right(Hit::Transparent, false));
    }

    #[test]
    fn typed_char_filters_controls_and_joins_surrogates() {
        let mut h = None;
        assert_eq!(typed_char(&mut h, 'a' as u16), Some('a'));
        assert_eq!(typed_char(&mut h, '`' as u16), Some('`'));
        assert_eq!(typed_char(&mut h, 0x00E2), Some('â'));
        // Backspace, Enter, Esc, Ctrl+V (0x16) đi qua WM_KEYDOWN, không thành ký tự.
        for c in [0x08u16, 0x0D, 0x1B, 0x16, 0x7F] {
            assert_eq!(typed_char(&mut h, c), None, "{c:#x}");
        }
        // 😀 = D83D DE00.
        assert_eq!(typed_char(&mut h, 0xD83D), None);
        assert_eq!(typed_char(&mut h, 0xDE00), Some('😀'));
        // Nửa sau lạc: bỏ.
        assert_eq!(typed_char(&mut h, 0xDE00), None);
    }

    #[test]
    fn edit_keys() {
        assert_eq!(edit_key(0x25, false), Some(EditKey::Left));
        assert_eq!(edit_key(0x27, false), Some(EditKey::Right));
        assert_eq!(edit_key(0x24, false), Some(EditKey::Home));
        assert_eq!(edit_key(0x23, false), Some(EditKey::End));
        assert_eq!(edit_key(0x08, false), Some(EditKey::Backspace));
        assert_eq!(edit_key(0x2E, false), Some(EditKey::Delete));
        assert_eq!(edit_key(0x0D, false), Some(EditKey::Enter));
        assert_eq!(edit_key(0x1B, false), Some(EditKey::Escape));
        assert_eq!(edit_key(0x41, false), None);
        // Dashboard 1b: ↑/↓ đi qua kết quả, Tab đổi công cụ web, Ctrl+Enter mở thư mục chứa.
        assert_eq!(edit_key(0x26, false), Some(EditKey::Up));
        assert_eq!(edit_key(0x28, false), Some(EditKey::Down));
        assert_eq!(edit_key(0x09, false), Some(EditKey::Tab));
        assert_eq!(edit_key(0x0D, true), Some(EditKey::CtrlEnter));
        // Ctrl giữ mà phím khác Enter: không đổi nghĩa.
        assert_eq!(edit_key(0x25, true), Some(EditKey::Left));
    }

    #[test]
    fn strip_ids_map_to_cells() {
        use super::{is_dot, strip_cell_of, DOT_BASE};
        use windypill_core::panel::dashboard::{thumb_close_id, thumb_id};
        use windypill_core::panel::WidgetId;
        assert_eq!(strip_cell_of(thumb_id(4)), Some((4, false)));
        assert_eq!(strip_cell_of(thumb_close_id(2)), Some((2, true)));
        assert_eq!(strip_cell_of(WidgetId(7)), None);
        assert!(is_dot(WidgetId(DOT_BASE + 1)) && !is_dot(thumb_id(0)));
    }

    #[test]
    fn springs_by_direction() {
        let p = PillState::Panel(PanelKind::Volume);
        let eq = |a: windypill_core::spring::SpringSpec, b: windypill_core::spring::SpringSpec| {
            a.damping_ratio == b.damping_ratio && a.duration_s == b.duration_s
        };
        assert!(eq(spring_for(shape_idle(), shape_expanded(), PillState::Expanded), EXPAND_SPRING));
        assert!(eq(spring_for(shape_expanded(), shape_panel(200.0), p), EXPAND_SPRING));
        assert!(eq(spring_for(shape_panel(200.0), shape_panel(100.0), p), SHRINK_SPRING));
        assert!(eq(spring_for(shape_panel(200.0), shape_expanded(), PillState::Expanded), SHRINK_SPRING));
        assert!(eq(spring_for(shape_panel(200.0), shape_idle(), PillState::Idle), COLLAPSE_SPRING));
        let line = windypill_core::geometry::shape_line(&windypill_core::appearance::Appearance::default(), 1.0);
        assert!(eq(spring_for(shape_idle(), line, PillState::Line), COLLAPSE_SPRING));
        assert!(eq(spring_for(line, shape_idle(), PillState::Idle), EXPAND_SPRING));
    }
}

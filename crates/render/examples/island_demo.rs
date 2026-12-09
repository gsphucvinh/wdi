//! Island thật trên màn hình chính, đồng hồ "14:05". Thoát bằng Ctrl+C trong console
//! hoặc kết thúc tiến trình (demo không ẩn taskbar nên giết tiến trình là an toàn).
//!
//! `--panel volume|wifi|battery|bt|misc`: mở bảng đó trên `Island` thật, với model giả trong demo
//! (thanh trượt âm lượng chạy thật, bấm "Cafe_5G" mở ô mật khẩu và cho island nhận phím, Esc đóng bảng,
//! bấm icon hệ thống đổi bảng / về mở rộng). Thoát sau `--hold GIÂY` (mặc định 60).
//!
//! `--script`: tự kiểm (không cần người): chỉ gửi message tới cửa sổ của chính demo, kiểm tra trạng thái và
//! cỡ cửa sổ, in `anim frames=` mỗi hiệu ứng, cuối cùng in `script ok`/`script FAILED` (mã thoát 1 nếu lỗi).
//! Thêm `--focus` để thử cả phần nhận phím (island giành foreground trong chốc lát rồi trả lại): ba vòng gõ/Enter,
//! Alt+F4, mất kích hoạt; `--first type|alt|deact` chọn vòng chạy trước (Windows thường chỉ cho kích hoạt lần đầu).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::env;
use std::rc::Rc;
use std::time::{Duration, Instant};

use windows::core::Result;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetForegroundWindow, IsWindow, MsgWaitForMultipleObjectsEx, PeekMessageW, SendMessageW,
    SetForegroundWindow, SetTimer, TranslateMessage, MSG, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, SC_CLOSE, WA_INACTIVE,
    WM_ACTIVATE, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSCOMMAND, WM_CLOSE, WM_TIMER,
};
use windypill_core::appearance::{Appearance, PillColor};
use windypill_core::geometry::{
    idle_region, input_region, panel_content_rect, pill_rect, shape_idle, shape_line, shape_panel, sys_icon_slot,
    window_height_for, Hit, PillState, Rect,
};
use windypill_render::island::REVEAL_TIMER;
use windypill_core::glyphs::{battery_svg, network_svg, volume_svg, Net};
use windypill_core::panel::layout::{layout_panel, slider_track, PanelLayout, ROW_DIP};
use windypill_core::panel::text_field::{FieldEvent, FieldKind, TextField};
use windypill_core::panel::widgets::{Button, Row, Tone};
use windypill_core::panel::customize::CustomizeModel;
use windypill_core::panel::{EditKey, PanelInput, PanelKind, PanelModel, WidgetId};
use windypill_core::tray_proto::MouseButton;
use windypill_render::{Island, IslandDebug};

const WM_MOUSELEAVE: u32 = 0x02A3;
const QUIT_TIMER: usize = 77;
/// Thứ tự icon hệ thống trái → phải (spec): Bluetooth, mạng, âm lượng, pin.
const SYS_KINDS: [PanelKind; 4] = [PanelKind::Bluetooth, PanelKind::Network, PanelKind::Volume, PanelKind::Battery];

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let has = |name: &str| args.iter().any(|a| a == name);
    windypill_core::log::set_sink(|s| println!("log {s}"));
    if flag("--panel").is_some_and(|n| panel_arg(&n).is_none()) {
        eprintln!("--panel volume|wifi|battery|bt|misc");
        return Ok(());
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut info);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let r = info.rcMonitor;
        let monitor = Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
        let scale = dx as f32 / 96.0;

        let mut demo = Demo::new(monitor, scale)?;
        // Giao diện mặc định; `--opacity 0.5..1` và `--color 0..4` (chỉ số `PillColor`) để thử, kẹp như cấu hình.
        let mut look = Appearance::default();
        if let Some(o) = flag("--opacity").and_then(|v| v.parse::<f32>().ok()) {
            look.opacity = o;
        }
        if let Some(c) = flag("--color").and_then(|v| v.parse::<u32>().ok()) {
            look.color = PillColor::from_index(c);
        }
        // `--auto-hide`: idle 2 s không tương tác thu về vạch, rê 300 ms lên vạch thì hiện lại.
        look.auto_hide = has("--auto-hide");
        demo.island.set_appearance(&look.clamped());
        if has("--script") {
            let ok = script(&mut demo, has("--focus").then(|| flag("--first").unwrap_or_else(|| "type".into())));
            println!("{}", if ok { "script ok" } else { "script FAILED" });
            std::process::exit(if ok { 0 } else { 1 });
        }
        let hold = flag("--hold").and_then(|v| v.parse::<u32>().ok()).unwrap_or(60).max(1);
        SetTimer(Some(demo.island.hwnd()), QUIT_TIMER, hold * 1000, None);
        if let Some(name) = flag("--panel") {
            let Some((kind, misc)) = panel_arg(&name) else { return Ok(()) };
            demo.model.misc = misc;
            demo.island.set_state(PillState::Expanded);
            demo.settle("expand");
            demo.open(kind);
            demo.settle("open");
            println!("panel {name}: rê/kéo/cuộn/gõ thử; thoát sau {hold} s");
        }
        demo.run_until(None);
        Ok(())
    }
}

fn panel_arg(name: &str) -> Option<(PanelKind, bool)> {
    Some(match name {
        "volume" => (PanelKind::Volume, false),
        "wifi" => (PanelKind::Network, false),
        "battery" => (PanelKind::Battery, false),
        "bt" => (PanelKind::Bluetooth, false),
        "customize" => (PanelKind::Customize, false),
        "misc" => (PanelKind::Network, true),
        _ => return None,
    })
}

// --- Icon giả cho demo (bảng thật dùng glyph của từng bảng ở các task sau) ---

fn svg(body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    )
}

fn bluetooth() -> String {
    svg(r##"<path d="M7 7.5l10 9-5 4.5V3l5 4.5-10 9"/>"##)
}
fn wifi(bars: u8, lock: bool) -> String {
    let dim = |on: bool| if on { "1" } else { "0.32" };
    let mut s = format!(
        r##"<circle cx="12" cy="18.5" r="1.4" fill="#fff" stroke="none"/><path d="M8.7 15.2a4.7 4.7 0 0 1 6.6 0" opacity="{}"/><path d="M5.9 12.4a8.6 8.6 0 0 1 12.2 0" opacity="{}"/><path d="M3 9.5a12.7 12.7 0 0 1 18 0" opacity="{}"/>"##,
        dim(bars >= 1),
        dim(bars >= 2),
        dim(bars >= 3)
    );
    if lock {
        s.push_str(r##"<rect x="16" y="16" width="7" height="6" rx="1.2" fill="#fff" stroke="#000" stroke-width="1"/><path d="M17.6 16v-1.3a1.9 1.9 0 0 1 3.8 0V16" stroke-width="1.4"/>"##);
    }
    svg(&s)
}
fn headphones() -> String {
    svg(r##"<path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3" y="14" width="4.5" height="6.5" rx="1.5"/><rect x="16.5" y="14" width="4.5" height="6.5" rx="1.5"/>"##)
}
fn mouse() -> String {
    svg(r##"<rect x="6.5" y="3" width="11" height="18" rx="5.5"/><path d="M12 7v3"/>"##)
}
fn phone() -> String {
    svg(r##"<rect x="7" y="2.5" width="10" height="19" rx="2.2"/><path d="M11 18.3h2"/>"##)
}
fn gear() -> String {
    svg(r##"<circle cx="12" cy="12" r="3"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8"/>"##)
}
fn leaf() -> String {
    svg(r##"<path d="M5 19c0-8 5-13.5 14-14-.5 9-6 14-14 14z"/><path d="M5 19l7.5-7.5"/>"##)
}

fn id(n: u32) -> WidgetId {
    WidgetId(n)
}

fn item(n: u32, icon: String, title: &str, subtitle: Option<&str>, trailing: Option<(u32, &str)>, selected: bool) -> Row {
    Row::Item {
        id: id(n),
        icon,
        title: title.into(),
        subtitle: subtitle.map(Into::into),
        trailing: trailing.map(|(b, label)| Button { id: id(b), label: label.into(), enabled: true }),
        selected,
        enabled: true,
    }
}

fn link(n: u32, title: &str) -> Row {
    Row::Link { id: id(n), icon: gear(), title: title.into() }
}

// --- Model giả ---

const VOL_SLIDER: WidgetId = WidgetId(1);
const VOL_MUTE: WidgetId = WidgetId(2);
const WIFI_LOCKED: WidgetId = WidgetId(4);
const WIFI_INPUT: WidgetId = WidgetId(5);
const WIFI_REVEAL: WidgetId = WidgetId(6);
const WIFI_SUBMIT: WidgetId = WidgetId(7);

struct Model {
    volume: f32,
    muted: bool,
    /// Bảng mạng dạng dài (trạng thái phụ, danh sách cuộn).
    misc: bool,
    /// Số mạng phụ trong bảng dài (để thử bảng ngắn lại khi đang cuộn).
    misc_count: u32,
    input_open: bool,
    reveal: bool,
    field: TextField,
    slides: Vec<f32>,
    slide_ends: u32,
    clicks: Vec<WidgetId>,
    submits: Vec<usize>,
    wheels: Vec<(Hit, i16)>,
    closed: u32,
    focus_events: Vec<bool>,
}

impl Model {
    fn rows(&self, kind: PanelKind) -> Vec<Row> {
        match kind {
            PanelKind::Volume => vec![
                Row::Slider {
                    id: VOL_SLIDER,
                    icon: (VOL_MUTE, volume_svg(self.volume, self.muted)),
                    value: self.volume,
                    label: format!("{}%", (self.volume * 100.0).round()),
                },
                Row::Header { title: "Loa ra".into(), toggle: None },
                item(3, String::new(), "Loa Realtek", None, None, true),
                item(4, String::new(), "Tai nghe WH-1000XM4", None, None, false),
                Row::Separator,
                link(5, "Cài đặt âm thanh"),
            ],
            PanelKind::Network if self.misc => self.misc_rows(),
            PanelKind::Network => {
                let mut rows = vec![
                    Row::Header { title: "Wi-Fi".into(), toggle: Some((id(1), true)) },
                    item(2, wifi(3, false), "Nha_Bill", Some("Đã kết nối"), Some((3, "Ngắt")), true),
                    item(WIFI_LOCKED.0, wifi(3, true), "Cafe_5G", None, None, false),
                ];
                if self.input_open {
                    rows.push(Row::Input {
                        id: WIFI_INPUT,
                        placeholder: "Mật khẩu".into(),
                        display: self.field.display(self.reveal),
                        cursor: self.field.cursor(),
                        reveal: WIFI_REVEAL,
                        submit: Button { id: WIFI_SUBMIT, label: "Nối".into(), enabled: self.field.is_valid() },
                    });
                }
                rows.push(item(8, wifi(2, true), "Hang_xom", None, None, false));
                rows.push(item(9, wifi(1, false), "Free_WiFi", None, None, false));
                rows.push(link(10, "Cài đặt mạng"));
                rows
            }
            PanelKind::Battery => vec![
                Row::BigValue { value: "78%".into(), caption: "Đang dùng pin · còn ~3 giờ 10 phút".into() },
                Row::Segmented {
                    options: vec![(id(1), "Tiết kiệm".into()), (id(2), "Cân bằng".into()), (id(3), "Hiệu suất".into())],
                    selected: Some(1),
                },
                item(4, leaf(), "Trình tiết kiệm pin", Some("Tắt"), None, false),
                link(5, "Cài đặt pin"),
            ],
            PanelKind::Bluetooth => vec![
                Row::Header { title: "Bluetooth".into(), toggle: Some((id(1), true)) },
                item(2, headphones(), "WH-1000XM4", Some("Đã kết nối"), Some((3, "Ngắt")), true),
                item(4, mouse(), "MX Master 3", Some("Đã kết nối"), None, true),
                item(5, phone(), "Pixel 8", Some("Chưa kết nối"), Some((6, "Nối")), false),
                link(8, "Cài đặt Bluetooth"),
            ],
            // Chỉ để xem bố cục; thao tác không đổi gì (model thật nằm ở app).
            PanelKind::Customize => CustomizeModel::new(Appearance::default()).rows(),
            PanelKind::Brightness => windypill_core::panel::brightness::BrightnessModel::new(Some(70)).rows(),
            PanelKind::Colors => windypill_core::panel::colors::ColorsModel::new(&[Default::default()]).rows(),
            PanelKind::Calendar => windypill_core::panel::calendar::CalendarModel::new(2026, 12, 8).rows(),
            PanelKind::Downloads => windypill_core::panel::downloads::DownloadsModel::new(Some("C:\\".to_owned()), Vec::new()).rows(),
            PanelKind::Bookmarks => windypill_core::panel::bookmarks::BookmarksModel::new(Some(String::new()), None).rows(),
            PanelKind::Stopwatch => windypill_core::panel::stopwatch::StopwatchModel::new(Default::default(), 0).rows(),
            PanelKind::Timer => windypill_core::panel::timer::TimerModel::new(Some(90)).rows(),
            PanelKind::Shutdown => windypill_core::panel::shutdown::ShutdownModel::new(Some(1800), (23, 0)).rows(),
            PanelKind::Recorder => windypill_core::panel::recorder::RecorderModel::new(Default::default(), 0).rows(),
            PanelKind::ScreenRecorder => windypill_core::panel::recorder::RecorderModel::screen(Default::default(), 0).rows(),
            PanelKind::ClipHistory => windypill_core::panel::cliphist::ClipHistoryModel::new().rows(),
            PanelKind::Shelf => windypill_core::panel::shelf::ShelfModel::new(Vec::new()).rows(),
            PanelKind::MediaDl => windypill_core::panel::mediadl::MediaDlModel::new(true, "", Default::default(), None).rows(),
            PanelKind::Resize => windypill_core::panel::resize::ResizeModel::default().rows(),
            // Dashboard 1b: demo chưa có (Task 8 vẽ hàng mới).
            PanelKind::Dashboard => Vec::new(),
        }
    }

    /// Trạng thái phụ: dòng trạng thái, nút/hàng tắt, ô rỗng, chữ dài, danh sách dài để cuộn.
    fn misc_rows(&self) -> Vec<Row> {
        let mut rows = vec![
            Row::Header { title: "Wi-Fi".into(), toggle: Some((id(1), false)) },
            Row::Status { text: "Đang quét mạng".into(), tone: Tone::Normal },
            Row::Status { text: "Đang nối Cafe_5G".into(), tone: Tone::Busy },
            Row::Status { text: "Sai mật khẩu".into(), tone: Tone::Error },
            Row::Item {
                id: id(2),
                icon: wifi(3, true),
                title: "Mạng doanh nghiệp".into(),
                subtitle: Some("Mở Cài đặt".into()),
                trailing: None,
                selected: false,
                enabled: false,
            },
            Row::Item {
                id: id(3),
                icon: wifi(2, true),
                title: "Một tên mạng rất dài để thử cắt chữ ở cuối hàng".into(),
                subtitle: Some("Đang nối…".into()),
                trailing: Some(Button { id: id(4), label: "Nối".into(), enabled: false }),
                selected: false,
                enabled: true,
            },
        ];
        for n in 0..self.misc_count {
            rows.push(item(20 + n, wifi((n % 3 + 1) as u8, n % 2 == 0), &format!("Mạng {n}"), None, None, false));
        }
        rows.push(link(40, "Cài đặt mạng"));
        rows
    }
}

enum Ev {
    Input(PanelInput),
    Closed,
    Wheel(Hit, i16),
    Hit(Hit, MouseButton),
    Focus(bool),
    /// Chuột phải lên thân viên thuốc (demo không mở menu thật, chỉ đếm).
    ContextMenu,
    Quit,
}

struct Demo {
    island: Island,
    model: Model,
    events: Rc<RefCell<VecDeque<Ev>>>,
    kind: Option<PanelKind>,
    scale: f32,
    quit: bool,
    /// Số lần `on_context_menu` và click cuối cùng qua `on_hit`.
    menus: u32,
    last_hit: Option<(Hit, MouseButton)>,
    /// `anim frames=` của các hiệu ứng đã chạy: (tên, khung, ms).
    anims: Vec<(String, u32, u128)>,
}

impl Demo {
    fn new(monitor: Rect, scale: f32) -> Result<Demo> {
        let mut island = Island::create(monitor, scale)?;
        island.set_clock("00:12", "Thứ 3, 1/12");
        island.set_system_icons(vec![
            bluetooth(),
            network_svg(Net::Wifi(3)),
            volume_svg(0.62, false),
            battery_svg(78, false),
        ]);
        island.set_system_kinds(SYS_KINDS.iter().map(|k| Some(*k)).collect());
        let events: Rc<RefCell<VecDeque<Ev>>> = Rc::default();
        let push = |events: &Rc<RefCell<VecDeque<Ev>>>| {
            let q = events.clone();
            move |e: Ev| q.borrow_mut().push_back(e)
        };
        let p = push(&events);
        island.on_panel_input(Box::new(move |i| p(Ev::Input(i))));
        let p = push(&events);
        island.on_panel_closed(Box::new(move || p(Ev::Closed)));
        let p = push(&events);
        island.on_wheel(Box::new(move |h, d| p(Ev::Wheel(h, d))));
        let p = push(&events);
        island.on_hit(Box::new(move |h, b, _, _| p(Ev::Hit(h, b))));
        let p = push(&events);
        island.on_keyboard_focus(Box::new(move |on| p(Ev::Focus(on))));
        let p = push(&events);
        island.on_context_menu(Box::new(move |_, _| p(Ev::ContextMenu)));
        let p = push(&events);
        island.set_message_hook(Box::new(move |msg, wp: WPARAM, _| {
            (msg == WM_TIMER && wp.0 == QUIT_TIMER).then(|| {
                p(Ev::Quit);
                LRESULT(0)
            })
        }));
        island.show(true);
        let model = Model {
            volume: 0.62,
            muted: false,
            misc: false,
            misc_count: 12,
            input_open: false,
            reveal: false,
            field: TextField::new(FieldKind::WpaPassword),
            slides: Vec::new(),
            slide_ends: 0,
            clicks: Vec::new(),
            submits: Vec::new(),
            wheels: Vec::new(),
            closed: 0,
            focus_events: Vec::new(),
        };
        Ok(Demo { island, model, events, kind: None, scale, quit: false, menus: 0, last_hit: None, anims: Vec::new() })
    }

    fn open(&mut self, kind: PanelKind) {
        self.kind = Some(kind);
        let rows = self.model.rows(kind);
        self.island.open_panel(kind, rows);
    }

    fn refresh(&mut self) {
        if let Some(k) = self.kind {
            let rows = self.model.rows(k);
            self.island.set_panel_rows(rows);
        }
    }

    fn close_input(&mut self) {
        if self.model.input_open {
            self.model.input_open = false;
            self.model.field.clear();
            self.island.set_keyboard_focus(false);
            self.island.set_hold_open(false);
        }
    }

    fn handle(&mut self, ev: Ev) {
        match ev {
            Ev::Input(i) => {
                println!("input {i:?}");
                match i {
                    PanelInput::Slide(VOL_SLIDER, v) => {
                        self.model.slides.push(v);
                        self.model.volume = v;
                        self.refresh();
                    }
                    PanelInput::SlideEnd(_) => self.model.slide_ends += 1,
                    PanelInput::Click(c) => {
                        self.model.clicks.push(c);
                        match (self.kind, c) {
                            (Some(PanelKind::Volume), VOL_MUTE) => {
                                self.model.muted = !self.model.muted;
                                self.refresh();
                            }
                            (Some(PanelKind::Network), WIFI_LOCKED) if !self.model.misc => {
                                if self.model.input_open {
                                    self.close_input();
                                } else {
                                    self.model.input_open = true;
                                    // Ô nhập: không đóng vì chuột rời; island nhận phím.
                                    self.island.set_hold_open(true);
                                    self.island.set_keyboard_focus(true);
                                }
                                self.refresh();
                            }
                            (Some(PanelKind::Network), WIFI_REVEAL) => {
                                self.model.reveal = !self.model.reveal;
                                self.refresh();
                            }
                            (Some(PanelKind::Network), WIFI_SUBMIT) => self.submit(),
                            _ => {}
                        }
                    }
                    PanelInput::Key(EditKey::Escape) => {
                        // Esc: đóng bảng.
                        self.close_input();
                        self.island.close_panel(PillState::Idle);
                        self.kind = None;
                    }
                    edit @ (PanelInput::Char(_) | PanelInput::Key(_) | PanelInput::Paste(_)) => {
                        if self.model.input_open {
                            match self.model.field.apply(&edit) {
                                FieldEvent::Changed => self.refresh(),
                                FieldEvent::Submit => self.submit(),
                                FieldEvent::Cancel | FieldEvent::Ignored => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ev::Closed => {
                println!("panel closed by island");
                self.model.closed += 1;
                self.kind = None;
                if self.model.input_open {
                    self.model.input_open = false;
                    self.model.field.clear();
                    self.island.set_hold_open(false);
                }
            }
            Ev::Wheel(h, d) => {
                println!("wheel {h:?} {d}");
                self.model.wheels.push((h, d));
            }
            Ev::Hit(Hit::System(i), MouseButton::Left) => {
                self.last_hit = Some((Hit::System(i), MouseButton::Left));
                let Some(&k) = SYS_KINDS.get(i) else { return };
                let state = self.island.state();
                if state == PillState::Panel(k) {
                    self.close_input();
                    self.island.close_panel(PillState::Expanded);
                    self.kind = None;
                } else if state != PillState::Idle {
                    self.close_input();
                    self.open(k);
                }
            }
            Ev::Hit(h, b) => {
                println!("hit {h:?} {b:?}");
                self.last_hit = Some((h, b));
            }
            Ev::ContextMenu => {
                println!("context menu");
                self.menus += 1;
            }
            Ev::Focus(on) => {
                println!("keyboard focus {on}");
                self.model.focus_events.push(on);
            }
            Ev::Quit => self.quit = true,
        }
    }

    fn submit(&mut self) {
        if self.model.field.is_valid() {
            let pw = self.model.field.take();
            println!("submit len={}", pw.chars().count());
            self.model.submits.push(pw.chars().count());
            self.close_input();
            self.refresh();
        }
    }

    fn drain_events(&mut self) {
        loop {
            let ev = self.events.borrow_mut().pop_front();
            match ev {
                Some(e) => self.handle(e),
                None => break,
            }
        }
    }

    /// Bơm message + vẽ hiệu ứng tới khi `until` qua (None: tới khi thoát). Mỗi hiệu ứng in `anim frames=`.
    fn run_until(&mut self, until: Option<Instant>) {
        let mut msg = MSG::default();
        let (mut start, mut frames) = (None::<Instant>, 0u32);
        loop {
            self.drain_events();
            if self.quit {
                return;
            }
            let animating = self.island.animating();
            if !animating {
                if let Some(t) = until {
                    if Instant::now() >= t {
                        return;
                    }
                }
            }
            let timeout = if animating {
                0
            } else {
                until.map_or(u32::MAX, |t| t.saturating_duration_since(Instant::now()).as_millis() as u32)
            };
            unsafe {
                let _ = MsgWaitForMultipleObjectsEx(None, timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        self.quit = true;
                        return;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            self.drain_events();
            if self.island.animating() {
                let s = *start.get_or_insert_with(Instant::now);
                frames += 1;
                if !self.island.tick() {
                    let ms = s.elapsed().as_millis();
                    println!("anim frames={frames} ms={ms}");
                    self.anims.push((String::new(), frames, ms));
                    start = None;
                    frames = 0;
                } else {
                    unsafe {
                        let _ = DwmFlush();
                    }
                }
            }
        }
    }

    /// Chạy tới khi hết hiệu ứng (và bơm thêm một chút cho message đã post); đặt tên cho hiệu ứng vừa xong.
    fn settle(&mut self, name: &str) {
        let n = self.anims.len();
        self.run_until(Some(Instant::now() + Duration::from_millis(30)));
        for a in &mut self.anims[n..] {
            a.0 = name.to_owned();
        }
    }

    fn pump(&mut self, ms: u64) {
        self.run_until(Some(Instant::now() + Duration::from_millis(ms)));
    }

    fn snap(&self) -> IslandDebug {
        self.island.debug_snapshot()
    }

    fn layout(&self) -> Option<PanelLayout> {
        let rows = self.model.rows(self.kind?);
        Some(layout_panel(&rows, panel_content_rect(shape_panel(0.0), self.scale).width(), self.scale))
    }

    /// Gửi (đồng bộ) một message chuột tới cửa sổ nhận chuột, toạ độ khung → toạ độ client.
    fn mouse(&mut self, msg: u32, wparam: usize, x: i32, y: i32) {
        let s = self.snap();
        let (cx, cy) = (s.window.left + x - s.input.left, s.window.top + y - s.input.top);
        let lp = ((cy as u16 as u32) << 16 | cx as u16 as u32) as isize;
        unsafe {
            SendMessageW(self.island.hwnd(), msg, Some(WPARAM(wparam)), Some(LPARAM(lp)));
        }
        self.drain_events();
    }

    fn wheel(&mut self, x: i32, y: i32, delta: i16) {
        let s = self.snap();
        let (sx, sy) = (s.window.left + x, s.window.top + y);
        let lp = ((sy as u16 as u32) << 16 | sx as u16 as u32) as isize;
        let wp = ((delta as u16 as usize) << 16) as usize;
        unsafe {
            SendMessageW(self.island.hwnd(), WM_MOUSEWHEEL, Some(WPARAM(wp)), Some(LPARAM(lp)));
        }
        self.drain_events();
    }

    fn send(&mut self, msg: u32, wparam: usize) {
        unsafe {
            SendMessageW(self.island.hwnd(), msg, Some(WPARAM(wparam)), Some(LPARAM(0)));
        }
        self.drain_events();
    }

    fn rclick(&mut self, x: i32, y: i32) {
        self.mouse(WM_MOUSEMOVE, 0, x, y);
        self.mouse(WM_RBUTTONDOWN, 2, x, y);
        self.mouse(WM_RBUTTONUP, 0, x, y);
    }

    fn click(&mut self, x: i32, y: i32) {
        self.mouse(WM_MOUSEMOVE, 0, x, y);
        self.mouse(WM_LBUTTONDOWN, 1, x, y);
        self.mouse(WM_LBUTTONUP, 0, x, y);
    }

    /// Tâm (toạ độ khung) của widget `id` trong bảng đang mở.
    fn center_of(&self, wid: WidgetId) -> Option<(i32, i32)> {
        let l = self.layout()?;
        let r = l.rect_of(wid)?;
        let s = self.snap();
        let c = panel_content_rect(s.shape, self.scale);
        Some((c.left + (r.left + r.right) / 2, c.top + (r.top + r.bottom) / 2 - s.scroll))
    }
}

struct Checks {
    ok: bool,
}

impl Checks {
    fn check(&mut self, cond: bool, what: &str) {
        println!("{} {what}", if cond { "PASS" } else { "FAIL" });
        self.ok &= cond;
    }
}

fn fmt_rect(r: Rect) -> String {
    format!("({},{})-({},{}) {}x{}", r.left, r.top, r.right, r.bottom, r.width(), r.height())
}

/// Cỡ hai cửa sổ khớp hình đang đứng yên: cửa sổ nhận chuột = hình chữ nhật bao viên thuốc (không lớn hơn),
/// cửa sổ vẽ cao `window_height_for(hình, hình)`.
fn check_rects(d: &Demo, c: &mut Checks, label: &str) {
    let s = d.snap();
    println!("rects {label}: state={:?} input={} visual={}", s.state, fmt_rect(s.input), fmt_rect(s.visual));
    let (want, _) = if s.state == PillState::Idle { idle_region(shape_idle(), d.scale) } else { input_region(s.shape, d.scale) };
    let want = Rect {
        left: s.window.left + want.left,
        top: s.window.top + want.top,
        right: s.window.left + want.right + 1,
        bottom: s.window.top + want.bottom + 1,
    };
    c.check(s.input == want, &format!("{label}: input window = pill bounds {}", fmt_rect(want)));
    let (pill, _) = pill_rect(s.shape, d.scale, false);
    c.check(
        s.input.width() as f32 <= pill.right - pill.left + 4.0 && s.input.bottom - s.window.top <= pill.bottom.ceil() as i32 + 2,
        &format!("{label}: input window no larger than pill"),
    );
    let vh = window_height_for(s.shape, s.shape, d.scale);
    c.check(s.visual.height() == vh && s.visual.top == s.window.top, &format!("{label}: visual height {vh}"));
}

fn script(d: &mut Demo, focus: Option<String>) -> bool {
    let mut c = Checks { ok: true };
    let scale = d.scale;
    d.pump(100);
    check_rects(d, &mut c, "idle");

    // Mở rộng rồi mở bảng âm lượng (spring sang shape_panel).
    d.island.set_state(PillState::Expanded);
    d.settle("idle->expanded");
    check_rects(d, &mut c, "expanded");
    d.open(PanelKind::Volume);
    d.settle("expanded->volume");
    let s = d.snap();
    c.check(s.state == PillState::Panel(PanelKind::Volume) && !s.animating, "volume panel open");
    c.check(s.shape == shape_panel(s.viewport as f32 / scale), "resting shape = shape_panel(viewport/scale)");
    check_rects(d, &mut c, "volume");
    d.island.set_hold_open(true);

    // Thanh trượt: nhấn ở 25% rãnh, kéo tới 75%, thả.
    let lay = d.layout().expect("layout");
    let hot = lay.rect_of(VOL_SLIDER).expect("slider");
    let track = slider_track(hot, scale);
    let content = panel_content_rect(d.snap().shape, scale);
    let y = content.top + (hot.top + hot.bottom) / 2;
    let at = |f: f32| content.left + track.left + (track.width() as f32 * f) as i32;
    // Không giữ mở trong lúc kéo: thả chuột ngoài viên thuốc phải bắt đầu đếm 0,8 s.
    d.island.set_hold_open(false);
    d.mouse(WM_MOUSEMOVE, 0, at(0.25), y);
    c.check(d.snap().hover == Some(Hit::Panel(VOL_SLIDER)), "hover on slider");
    d.mouse(WM_LBUTTONDOWN, 1, at(0.25), y);
    d.mouse(WM_MOUSEMOVE, 1, at(0.75), y);
    // Kéo ra ngoài rãnh (vẫn capture): kẹp 1.0. Ra khỏi cửa sổ khi đang kéo: chưa đếm giờ rời.
    d.mouse(WM_MOUSEMOVE, 1, content.right + 40, y + 200);
    d.send(WM_MOUSELEAVE, 0);
    c.check(!d.snap().leave_armed, "no leave timer while dragging outside");
    d.mouse(WM_LBUTTONUP, 0, content.right + 40, y + 200);
    c.check(d.snap().leave_armed, "release outside the pill after a drag arms the leave timer");
    d.island.set_hold_open(true);
    let sl = d.model.slides.clone();
    println!("slides {sl:?}");
    c.check(sl.len() == 3, "three Slide events");
    c.check(sl.first().is_some_and(|v| (v - 0.25).abs() < 0.03), "slide starts at ~0.25");
    c.check(sl.get(1).is_some_and(|v| (v - 0.75).abs() < 0.03), "slide drags to ~0.75");
    c.check(sl.get(2) == Some(&1.0), "drag outside clamps to 1.0");
    c.check(d.model.slide_ends == 1, "SlideEnd on button up");

    // Click: nhấn và thả trên cùng nút tắt tiếng → Click; nhấn trên nút, thả nơi khác → không.
    let (mx, my) = d.center_of(VOL_MUTE).expect("mute");
    d.click(mx, my);
    c.check(d.model.clicks == vec![VOL_MUTE], "click on mute icon");
    d.mouse(WM_LBUTTONDOWN, 1, mx, my);
    d.mouse(WM_LBUTTONUP, 0, at(0.5), y);
    c.check(d.model.clicks.len() == 1, "press on one widget, release on another: no click");

    // Con lăn trên icon hệ thống → on_wheel; đổi bảng (bấm icon mạng) với bảng dài để cuộn.
    let n = SYS_KINDS.len();
    let vol_icon = sys_icon_slot(2, n, scale);
    d.wheel((vol_icon.left + vol_icon.right) / 2, (vol_icon.top + vol_icon.bottom) / 2, -120);
    c.check(d.model.wheels.last() == Some(&(Hit::System(2), -120)), "wheel over system icon goes to on_wheel");
    d.model.misc = true;
    let net = sys_icon_slot(1, n, scale);
    d.click((net.left + net.right) / 2, (net.top + net.bottom) / 2);
    d.settle("volume->network(long)");
    let s = d.snap();
    c.check(s.state == PillState::Panel(PanelKind::Network), "system icon click switches panel");
    c.check(!s.hold_open, "switching panel kind releases hold_open");
    d.island.set_hold_open(true);
    // Alt+F4 không có phím (island không nhận phím): bị nuốt, cửa sổ và bảng còn nguyên.
    d.send(WM_SYSCOMMAND, SC_CLOSE as usize);
    d.send(WM_CLOSE, 0);
    let s = d.snap();
    c.check(
        unsafe { IsWindow(Some(d.island.hwnd())) }.as_bool() && s.visual.width() > 0 && s.state == PillState::Panel(PanelKind::Network),
        "WM_SYSCOMMAND(SC_CLOSE)/WM_CLOSE swallowed without focus",
    );
    check_rects(d, &mut c, "network-long");
    let lay = d.layout().expect("layout");
    let content = panel_content_rect(s.shape, scale);
    d.wheel(content.left + 20, content.top + 20, -120);
    let step = (3.0 * ROW_DIP * scale).round() as i32;
    let s = d.snap();
    c.check(s.scroll == lay.clamp_scroll(step), &format!("wheel scrolls 3 rows ({} px)", s.scroll));
    for _ in 0..20 {
        d.wheel(content.left + 20, content.top + 20, -120);
    }
    let s = d.snap();
    c.check(s.scroll == lay.clamp_scroll(i32::MAX / 2), "wheel clamps at the end");
    // Danh sách ngắn lại khi đang cuộn: cuộn kẹp lại, chiều cao chạy spring.
    d.model.misc_count = 1;
    d.refresh();
    d.settle("network shrink");
    let s = d.snap();
    let lay = d.layout().expect("layout");
    c.check(s.scroll == lay.clamp_scroll(s.scroll) && s.scroll <= lay.clamp_scroll(i32::MAX / 2), "scroll re-clamped");
    c.check(s.shape == shape_panel(s.viewport as f32 / scale), "shape follows shorter content");
    check_rects(d, &mut c, "network-short");

    // Bảng Wi-Fi: bấm mạng có khoá mở ô nhập.
    d.model.misc = false;
    d.refresh();
    d.settle("network rows");
    let fg = unsafe { GetForegroundWindow() };
    if let Some(first) = focus.as_deref() {
        // Windows thường chỉ cho kích hoạt lần đầu (tiến trình vừa chạy): `--first` chọn vòng nào chạy trước.
        let mut rounds = vec!["type", "alt", "deact"];
        if let Some(i) = rounds.iter().position(|r| *r == first) {
            let r = rounds.remove(i);
            rounds.insert(0, r);
        }
        for round in rounds {
            reopen_network(d);
            println!("focus round {round}");
            if !open_input(d, &mut c, fg) {
                continue;
            }
            match round {
                // Gõ, Backspace, Left, Enter.
                "type" => {
                    for ch in "matkhau123".encode_utf16() {
                        d.send(WM_CHAR, ch as usize);
                    }
                    d.send(WM_KEYDOWN, 0x08); // Backspace
                    d.send(WM_KEYDOWN, 0x25); // Left
                    c.check(d.model.field.display(true) == "matkhau12" && d.model.field.cursor() == 8, "typing, backspace, left");
                    d.send(WM_KEYDOWN, 0x0D); // Enter
                    c.check(d.model.submits == vec![9] && !d.island.has_keyboard_focus(), "enter submits and releases focus");
                    let back = unsafe { GetForegroundWindow() };
                    c.check(back == fg || fg.is_invalid(), "foreground returned to previous window");
                    give_back(d, fg);
                    d.settle("input closed");
                }
                // Alt+F4 khi đang nhận phím → đóng bảng như Esc, cửa sổ còn sống.
                "alt" => {
                    let closed = d.model.closed;
                    d.send(WM_SYSCOMMAND, SC_CLOSE as usize);
                    d.send(WM_CLOSE, 0);
                    give_back(d, fg);
                    d.settle("alt+f4->idle");
                    let s = d.snap();
                    c.check(
                        d.model.closed == closed + 1 && s.state == PillState::Idle && !d.island.has_keyboard_focus(),
                        "Alt+F4 while focused closes the panel",
                    );
                    c.check(
                        unsafe { IsWindow(Some(d.island.hwnd())) }.as_bool() && s.visual.width() > 0,
                        "island survives Alt+F4",
                    );
                }
                // Mất kích hoạt khi đang nhập → đóng bảng (kể cả khi giữ mở).
                _ => {
                    let closed = d.model.closed;
                    d.send(WM_ACTIVATE, WA_INACTIVE as usize);
                    give_back(d, fg);
                    d.settle("deactivate->idle");
                    c.check(d.model.closed == closed + 1 && d.snap().state == PillState::Idle, "deactivation closes the panel");
                }
            }
        }
        reopen_network(d);
    } else {
        // Không giành foreground: chỉ kiểm phím khi island chưa nhận phím (bị bỏ qua).
        d.send(WM_CHAR, 'x' as usize);
        c.check(d.model.field.display(true).is_empty(), "WM_CHAR ignored without keyboard focus");
    }

    // Rời chuột: 0,8 s rồi đóng; quay lại thì huỷ.
    d.island.set_hold_open(false);
    let (x, y) = d.center_of(WidgetId(10)).expect("settings link");
    d.mouse(WM_MOUSEMOVE, 0, x, y);
    d.send(WM_MOUSELEAVE, 0);
    c.check(d.snap().leave_armed, "leave arms 0.8 s timer");
    d.pump(700);
    d.mouse(WM_MOUSEMOVE, 0, x, y);
    c.check(!d.snap().leave_armed, "re-entry cancels the timer");
    // TrackMouseEvent vừa post WM_MOUSELEAVE (chuột thật không ở đây): đếm lại từ đầu.
    let t = Instant::now();
    let closed = d.model.closed;
    while d.model.closed == closed && t.elapsed() < Duration::from_millis(3000) {
        d.pump(50);
    }
    let waited = t.elapsed().as_millis();
    println!("leave closed after {waited} ms");
    c.check(d.model.closed == closed + 1 && (700..1300).contains(&waited), "panel closes ~0.8 s after leave");
    d.settle("panel->idle");
    check_rects(d, &mut c, "idle-after");

    line_script(d, &mut c);

    for (name, frames, ms) in &d.anims {
        let fps = if *ms > 0 { *frames as f64 * 1000.0 / *ms as f64 } else { 0.0 };
        println!("anim {name}: frames={frames} ms={ms} fps={fps:.0}");
        if name.contains("line") && *ms > 100 {
            c.check(fps >= 50.0, &format!("{name}: >= 50 fps"));
        }
    }
    c.ok
}

/// Bơm message tới khi island vào vạch (tối đa `max_ms`); trả về số ms đã chờ.
fn wait_line(d: &mut Demo, max_ms: u64) -> u128 {
    let t = Instant::now();
    while d.snap().state != PillState::Line && t.elapsed() < Duration::from_millis(max_ms) {
        d.pump(20);
    }
    t.elapsed().as_millis()
}

/// Tự ẩn / vạch: timer 2 s thật, hiện lại bằng `WM_TIMER(REVEAL_TIMER)` gửi đồng bộ (chuột giả gửi bằng
/// SendMessage bị `TrackMouseEvent` báo rời ngay, nên không thể "đứng yên" 300 ms thật).
fn line_script(d: &mut Demo, c: &mut Checks) {
    let scale = d.scale;
    let look = Appearance::default();
    let line = shape_line(&look, scale);
    d.island.set_auto_hide(true);
    d.pump(30);
    c.check(d.snap().collapse_armed, "auto-hide on at idle arms the 2 s timer");
    let waited = wait_line(d, 4000);
    println!("idle->line after {waited} ms");
    c.check(d.snap().state == PillState::Line && (1800..2700).contains(&waited), "idle collapses to line after ~2 s");
    d.settle("idle->line");
    let s = d.snap();
    c.check(s.shape == line && !s.animating, "resting shape = shape_line");
    let (r, _) = pill_rect(s.shape, scale, true);
    c.check(r.top == 0.0 && r.height() == look.line_thickness_px as f32, "line touches the top edge, 4 px tall");
    check_rects(d, c, "line");
    let lx = ((r.left + r.right) / 2.0) as i32;

    // Rời vạch trước 300 ms: vẫn là vạch.
    d.mouse(WM_MOUSEMOVE, 0, lx, 1);
    c.check(d.snap().reveal_armed, "pointer on line arms the 300 ms timer");
    d.send(WM_MOUSELEAVE, 0);
    c.check(!d.snap().reveal_armed, "leaving the line cancels it");
    d.pump(400);
    c.check(d.snap().state == PillState::Line, "still line after leaving early");

    // Chuột phải lên vạch: nuốt, không menu.
    let menus = d.menus;
    d.rclick(lx, 1);
    d.send(WM_MOUSELEAVE, 0);
    c.check(d.menus == menus && d.snap().state == PillState::Line, "right-click on the line: no context menu");

    // Đứng yên 300 ms trên vạch → idle.
    d.mouse(WM_MOUSEMOVE, 0, lx, 1);
    d.send(WM_TIMER, REVEAL_TIMER);
    c.check(d.snap().state == PillState::Idle, "300 ms on the line reveals idle");
    d.settle("line->idle");
    c.check(d.snap().shape == shape_idle(), "back to idle shape");
    c.check(d.snap().collapse_armed, "pointer gone: 2 s timer re-armed");

    // Tương tác chặn thu: menu, mở rộng, chuột trên viên thuốc.
    d.island.set_menu_open(true);
    c.check(!d.snap().collapse_armed, "menu open blocks collapse");
    d.island.set_menu_open(false);
    c.check(d.snap().collapse_armed, "menu closed re-arms");
    d.island.set_state(PillState::Expanded);
    d.settle("idle->expanded");
    c.check(!d.snap().collapse_armed, "expanded blocks collapse");
    d.island.set_state(PillState::Idle);
    d.settle("expanded->idle");
    c.check(d.snap().collapse_armed, "back at idle re-arms");

    // Chuột phải lên thân viên thuốc (idle) → on_context_menu (không qua on_hit); demo không mở menu thật.
    let (px, py) = { let (p, _) = pill_rect(shape_idle(), scale, true); (((p.left + p.right) / 2.0) as i32, 10) };
    let (menus, last_hit) = (d.menus, d.last_hit);
    d.rclick(px, py);
    d.send(WM_MOUSELEAVE, 0);
    c.check(d.menus == menus + 1 && d.last_hit == last_hit, "right-click on the pill body: context-menu callback");
    // Menu của app khay: chặn thu; chuột quay lại island thì thôi.
    d.island.set_tray_menu_open(true);
    c.check(!d.snap().collapse_armed, "tray-app menu blocks collapse");
    d.mouse(WM_MOUSEMOVE, 0, px, py);
    d.send(WM_MOUSELEAVE, 0);
    c.check(d.snap().collapse_armed, "pointer back on the island clears the tray-app menu");

    // Tương tác trong 2 s đặt lại timer.
    d.pump(1200);
    let (ix, iy) = { let (p, _) = pill_rect(shape_idle(), scale, true); (((p.left + p.right) / 2.0) as i32, 10) };
    d.mouse(WM_MOUSEMOVE, 0, ix, iy);
    c.check(!d.snap().collapse_armed && d.snap().state == PillState::Idle, "pointer over pill cancels the timer");
    d.send(WM_MOUSELEAVE, 0);
    c.check(d.snap().collapse_armed, "pointer leaves: timer restarts");
    let waited = wait_line(d, 4000);
    println!("reset idle->line after {waited} ms");
    c.check(d.snap().state == PillState::Line && waited >= 1800, "collapse counted from the end of the interaction");
    d.settle("idle->line (reset)");

    // Tắt tự ẩn khi đang ở vạch → idle ngay.
    d.island.set_auto_hide(false);
    c.check(d.snap().state == PillState::Idle && !d.snap().collapse_armed, "auto-hide off on line reveals idle at once");
    d.settle("line->idle (auto-hide off)");

    // Toàn màn hình (tự ẩn tắt): vạch ngay; rê → idle; trong lúc đó luật tự ẩn; hết → idle, không đếm.
    d.island.set_fullscreen(true);
    c.check(d.snap().state == PillState::Line, "fullscreen enters line immediately (auto-hide off)");
    d.settle("idle->line (fullscreen)");
    d.mouse(WM_MOUSEMOVE, 0, lx, 1);
    d.send(WM_TIMER, REVEAL_TIMER);
    d.settle("line->idle (fullscreen)");
    c.check(d.snap().state == PillState::Idle && d.snap().collapse_armed, "during fullscreen: reveal, then 2 s rule");
    d.island.set_fullscreen(false);
    c.check(d.snap().state == PillState::Idle && !d.snap().collapse_armed, "fullscreen off + auto-hide off: idle, no timer");

    // Cú nháy lúc khởi động (bật rồi tắt ngay): về idle, không còn gì dở.
    d.island.set_fullscreen(true);
    d.island.set_fullscreen(false);
    d.settle("fullscreen blip");
    let s = d.snap();
    c.check(s.state == PillState::Idle && s.shape == shape_idle() && !s.collapse_armed, "fullscreen on/off blip ends idle");

    // Toàn màn hình khi bảng đang mở: đóng bảng, vạch.
    d.island.set_state(PillState::Expanded);
    d.settle("idle->expanded");
    d.open(PanelKind::Volume);
    d.settle("->volume");
    let closed = d.model.closed;
    d.island.set_fullscreen(true);
    c.check(d.snap().state == PillState::Line, "fullscreen with a panel open enters line");
    d.settle("panel->line (fullscreen)");
    c.check(d.model.closed == closed + 1, "fullscreen closes the panel (on_panel_closed)");
    check_rects(d, c, "line-fullscreen");

    // ` + Space từ vạch: ẩn hẳn (về idle); hiện lại: idle, luật 2 s (toàn màn hình vẫn bật).
    d.island.show(false);
    c.check(!d.island.is_visible() && d.snap().state == PillState::Idle && !d.snap().collapse_armed, "hide from line");
    d.island.show(true);
    c.check(d.snap().state == PillState::Idle && d.snap().collapse_armed, "show again: idle, 2 s rule");
    d.island.set_fullscreen(false);
    c.check(!d.snap().collapse_armed, "fullscreen off: timer cancelled");
    d.pump(100);
    check_rects(d, c, "idle-end");
}

/// Bảng mạng đang mở (không ô nhập): bấm "Cafe_5G" mở ô nhập và xin nhận phím. Trả về true nếu island
/// thật sự nhận phím; Windows từ chối kích hoạt thì kiểm island đã thôi nhận phím và thôi giữ mở.
fn open_input(d: &mut Demo, c: &mut Checks, fg: HWND) -> bool {
    let (lx, ly) = d.center_of(WIFI_LOCKED).expect("locked item");
    d.click(lx, ly);
    d.settle("input row");
    c.check(d.model.input_open, "click locked network opens input");
    let focused = d.island.has_keyboard_focus();
    let is_fg = unsafe { GetForegroundWindow() } == d.island.hwnd();
    println!("island focused={focused} foreground={is_fg}");
    if !focused {
        let s = d.snap();
        c.check(
            d.model.focus_events.last() == Some(&false) && !s.hold_open && !is_fg,
            "activation refused: Focus(false) emitted, hold_open released",
        );
        give_back(d, fg);
    }
    focused
}

/// Trả foreground cho cửa sổ trước đó nếu island còn giữ.
fn give_back(d: &Demo, fg: HWND) {
    unsafe {
        if !fg.is_invalid() && GetForegroundWindow() == d.island.hwnd() {
            let _ = SetForegroundWindow(fg);
        }
    }
}

/// Về bảng mạng (ngắn, không ô nhập) đang mở, từ bất kỳ trạng thái nào.
fn reopen_network(d: &mut Demo) {
    d.close_input();
    d.island.set_hold_open(false);
    if d.island.state() == PillState::Idle {
        d.island.set_state(PillState::Expanded);
        d.settle("idle->expanded");
    }
    if d.island.state() != PillState::Panel(PanelKind::Network) {
        d.open(PanelKind::Network);
        d.settle("->network");
    } else {
        d.refresh();
        d.settle("network rows");
    }
}
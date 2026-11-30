//! Viên thuốc trên màn hình chính, đồng hồ "14:05". Thoát bằng Ctrl+C trong console
//! hoặc kết thúc tiến trình (demo không ẩn taskbar nên giết tiến trình là an toàn).
//!
//! `--panel volume|wifi|battery|bt|misc`: vẽ tĩnh một bảng hệ thống với hàng giả theo bản phác trong spec
//! (cửa sổ riêng, không phải Island). Thêm `--hover N` / `--pressed N` (id widget), `--scroll PX`,
//! `--hold GIÂY` (mặc định 20). Bấm chuột vào bảng hoặc hết giờ thì thoát.

use std::env;

use windows::core::{w, Result};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PeekMessageW, PostQuitMessage,
    RegisterClassW, SetTimer, ShowWindow, TranslateMessage, WaitMessage, MSG, PM_REMOVE, SW_SHOWNOACTIVATE,
    WM_DESTROY, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_QUIT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, MA_NOACTIVATE,
};
use windypill_core::geometry::{panel_content_rect, shape_panel, window_size_max, Rect};
use windypill_core::glyphs::{battery_svg, network_svg, volume_svg, Net};
use windypill_core::panel::layout::layout_panel;
use windypill_core::panel::widgets::{Button, Row, Tone};
use windypill_core::panel::WidgetId;
use windypill_render::{Frame, Gfx, Island, PanelFrame};

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let num = |name: &str| flag(name).and_then(|v| v.parse::<i32>().ok());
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

        if let Some(kind) = flag("--panel") {
            let opts = PanelOpts {
                hover: num("--hover").map(|n| WidgetId(n as u32)),
                pressed: num("--pressed").map(|n| WidgetId(n as u32)),
                scroll: num("--scroll").unwrap_or(0),
                hold_s: num("--hold").unwrap_or(20).max(1) as u32,
            };
            return panel_demo(&kind, monitor, scale, opts);
        }

        let mut island = Island::create(monitor, scale)?;
        island.set_clock("14:05", "Thứ 2, 30/11");
        island.on_hit(Box::new(|hit, button, x, y| println!("hit {hit:?} {button:?} at ({x}, {y})")));
        island.show(true);
        let mut msg = MSG::default();
        loop {
            if !island.animating() {
                let _ = WaitMessage();
            }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if island.animating() {
                island.tick();
                let _ = DwmFlush();
            }
        }
    }
}

struct PanelOpts {
    hover: Option<WidgetId>,
    pressed: Option<WidgetId>,
    scroll: i32,
    hold_s: u32,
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
fn plus() -> String {
    svg(r##"<path d="M12 5v14M5 12h14"/>"##)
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

/// Hàng theo bản phác trong spec ("Trạng thái và hình của island"); số trả về là icon hệ thống đang mở
/// (thứ tự Bluetooth, mạng, âm lượng, pin).
fn demo_rows(kind: &str) -> Option<(Vec<Row>, usize)> {
    let rows = match kind {
        "volume" => (
            vec![
                Row::Slider { id: id(1), icon: (id(2), volume_svg(0.62, false)), value: 0.62, label: "62%".into() },
                Row::Header { title: "Loa ra".into(), toggle: None },
                item(3, String::new(), "Loa Realtek", None, None, true),
                item(4, String::new(), "Tai nghe WH-1000XM4", None, None, false),
                Row::Separator,
                link(5, "Cài đặt âm thanh"),
            ],
            2,
        ),
        "wifi" => (
            vec![
                Row::Header { title: "Wi-Fi".into(), toggle: Some((id(1), true)) },
                item(2, wifi(3, false), "Nha_Bill", Some("Đã kết nối"), Some((3, "Ngắt")), true),
                item(4, wifi(3, true), "Cafe_5G", None, None, false),
                Row::Input {
                    id: id(5),
                    placeholder: "Mật khẩu".into(),
                    display: "••••••••".into(),
                    cursor: 8,
                    reveal: id(6),
                    submit: Button { id: id(7), label: "Nối".into(), enabled: true },
                },
                item(8, wifi(2, true), "Hang_xom", None, None, false),
                item(9, wifi(1, false), "Free_WiFi", None, None, false),
                link(10, "Cài đặt mạng"),
            ],
            1,
        ),
        "battery" => (
            vec![
                Row::BigValue { value: "78%".into(), caption: "Đang dùng pin · còn ~3 giờ 10 phút".into() },
                Row::Segmented {
                    options: vec![(id(1), "Tiết kiệm".into()), (id(2), "Cân bằng".into()), (id(3), "Hiệu suất".into())],
                    selected: Some(1),
                },
                item(4, leaf(), "Trình tiết kiệm pin", Some("Tắt"), None, false),
                link(5, "Cài đặt pin"),
            ],
            3,
        ),
        "bt" => (
            vec![
                Row::Header { title: "Bluetooth".into(), toggle: Some((id(1), true)) },
                item(2, headphones(), "WH-1000XM4", Some("Đã kết nối"), Some((3, "Ngắt")), true),
                item(4, mouse(), "MX Master 3", Some("Đã kết nối"), None, true),
                item(5, phone(), "Pixel 8", Some("Chưa kết nối"), Some((6, "Nối")), false),
                item(7, plus(), "Thêm thiết bị", None, None, false),
                link(8, "Cài đặt Bluetooth"),
            ],
            0,
        ),
        // Các trạng thái phụ: dòng trạng thái, nút/hàng tắt, ô nhập rỗng, chữ dài, danh sách dài để cuộn.
        "misc" => {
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
                Row::Input {
                    id: id(5),
                    placeholder: "Mật khẩu".into(),
                    display: String::new(),
                    cursor: 0,
                    reveal: id(6),
                    submit: Button { id: id(7), label: "Nối".into(), enabled: false },
                },
                Row::Input {
                    id: id(8),
                    placeholder: "Mật khẩu".into(),
                    display: "mat-khau-hien-ra-rat-dai-de-thu-cuon-ngang-trong-o".into(),
                    cursor: 20,
                    reveal: id(9),
                    submit: Button { id: id(10), label: "Nối".into(), enabled: true },
                },
            ];
            for n in 0..6 {
                rows.push(item(20 + n, wifi((n % 3 + 1) as u8, n % 2 == 0), &format!("Mạng {n}"), None, None, false));
            }
            rows.push(link(40, "Cài đặt mạng"));
            (rows, 1)
        }
        _ => return None,
    };
    Some(rows)
}

unsafe extern "system" fn demo_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONUP | WM_RBUTTONUP | WM_TIMER => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn panel_demo(kind: &str, monitor: Rect, scale: f32, o: PanelOpts) -> Result<()> {
    let Some((rows, active)) = demo_rows(kind) else {
        eprintln!("--panel volume|wifi|battery|bt|misc");
        return Ok(());
    };
    let width = panel_content_rect(shape_panel(0.0), scale).width();
    let layout = layout_panel(&rows, width, scale);
    let shape = shape_panel(layout.viewport_height as f32 / scale);
    let sys = vec![bluetooth(), network_svg(Net::Wifi(3)), volume_svg(0.62, false), battery_svg(78, false)];

    let instance = GetModuleHandleW(None)?;
    let class = w!("WindyPillPanelDemo");
    let wc = WNDCLASSW { lpfnWndProc: Some(demo_wndproc), hInstance: instance.into(), lpszClassName: class, ..Default::default() };
    RegisterClassW(&wc);
    let (w, h) = window_size_max(scale);
    let left = monitor.left + (monitor.width() - w) / 2;
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
        class,
        w!("WindyPill panel demo"),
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
    let mut gfx = Gfx::new(hwnd)?;
    gfx.resize(w, h)?;
    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    let frame = Frame {
        scale,
        shape,
        row1_alpha: 1.0,
        tray_alpha: 0.0,
        clock: "00:12",
        date: "Thứ 3, 1/12",
        tray: &[],
        tray_ids: &[],
        sys: &sys,
        hover: None,
        panel: Some(PanelFrame {
            rows: &rows,
            layout: &layout,
            scroll: layout.clamp_scroll(o.scroll),
            alpha: 1.0,
            hover: o.hover,
            pressed: o.pressed,
        }),
        fading: None,
        active_sys: Some(active),
    };
    gfx.draw(&frame)?;
    println!(
        "panel {kind}: scale {scale}, window {w}x{h}, content {}x{} (viewport {}), {} rows",
        width, layout.content_height, layout.viewport_height, rows.len()
    );
    SetTimer(Some(hwnd), 1, o.hold_s * 1000, None);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Ok(())
}

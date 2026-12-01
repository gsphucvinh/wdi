//! Spike Task 1 (Giai đoạn 1b): đưa cửa sổ lên trước và thumbnail DWM từ cửa sổ kiểu island.
//!
//! Cửa sổ thử giống island: cửa sổ nhận chuột `WS_POPUP` + `TOOLWINDOW | TOPMOST | NOACTIVATE |
//! NOREDIRECTIONBITMAP`, cộng cửa sổ vẽ (owned, layered, xuyên chuột) mà DirectComposition vẽ lên.
//!
//! Hàng trên: chọn cách (a)–(d), chọn cửa sổ đích của thumbnail (nhận chuột / vẽ), Làm mới, Thoát.
//! Các hàng dưới: một ô mỗi cửa sổ kiểu Alt+Tab. Bấm ô → đưa cửa sổ đó lên trước bằng cách đang chọn,
//! sau 100 ms ghi `ok`/`FAIL`. Rê ô 400 ms → thumbnail DWM sống dưới các hàng ô.
//! Log ra console và `.superpowers/sdd/2026-12-01-dashboard-modules/switch_spike.log`.

use std::cell::RefCell;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::mem::ManuallyDrop;
use std::path::PathBuf;

use windows::core::{w, Interface, Result, PWSTR};
use windows::Win32::Foundation::{CloseHandle, COLORREF, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateDevice, ID2D1DeviceContext, ID2D1RenderTarget, D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties, DWMWA_CLOAKED, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
    DWM_TNP_VISIBLE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::Win32::Graphics::Dxgi::Common::DXGI_ALPHA_MODE_PREMULTIPLIED;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, SendInput, TrackMouseEvent, MOD_ALT, MOD_CONTROL, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, TME_LEAVE,
    TRACKMOUSEEVENT, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GetClassNameW,
    GetForegroundWindow, GetMessageW, GetWindow, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
    SetLayeredWindowAttributes, SetTimer, ShowWindow, ShowWindowAsync, SwitchToThisWindow, WM_HOTKEY, TranslateMessage, ASFW_ANY, GWL_EXSTYLE,
    GW_OWNER, IDC_ARROW, LWA_ALPHA, MA_NOACTIVATE, MSG, SW_RESTORE, SW_SHOWNOACTIVATE, WM_DESTROY, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_TIMER, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const HOVER_TIMER: usize = 1;
const CHECK_TIMER: usize = 2;

// Bố cục (DIP).
const W: f32 = 900.0;
const PAD: f32 = 9.0;
const TOP_H: f32 = 32.0;
const APP_Y: f32 = 50.0;
const APP_W: f32 = 140.0;
const APP_H: f32 = 40.0;
const APP_GAP: f32 = 6.0;
const APP_COLS: usize = 6;
const APP_ROWS: usize = 4;
const THUMB_Y: f32 = APP_Y + APP_ROWS as f32 * (APP_H + APP_GAP) + 8.0;
const THUMB_H: f32 = 220.0;
const STATUS_Y: f32 = THUMB_Y + THUMB_H + 6.0;
const H: f32 = STATUS_Y + 26.0;

const METHODS: [&str; 4] = ["a SetFg", "b Allow+SetFg", "c Alt+SetFg", "d SwitchTo"];

#[derive(Clone, Copy, PartialEq)]
enum Tile {
    Method(usize),
    Dest,
    Refresh,
    Quit,
    App(usize),
}

struct AppWin {
    hwnd: HWND,
    exe: String,
    title: String,
}

struct Pending {
    method: usize,
    target: HWND,
    label: String,
    was_iconic: bool,
    prev: String,
}

struct State {
    input: HWND,
    visual: HWND,
    scale: f32,
    w: i32,
    h: i32,
    dc: ID2D1DeviceContext,
    dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    _root: IDCompositionVisual,
    surface: IDCompositionSurface,
    font: IDWriteTextFormat,
    apps: Vec<AppWin>,
    method: usize,
    thumb_on_visual: bool,
    hovered: Option<Tile>,
    tracking: bool,
    thumb: Option<isize>,
    pending: Option<Pending>,
    status: String,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn log_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.superpowers/sdd/2026-12-01-dashboard-modules/switch_spike.log")
}

fn log(s: &str) {
    println!("{s}");
    let p = log_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let _ = writeln!(f, "{t} {s}");
    }
}

fn wide_to_string(buf: &[u16]) -> String {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

fn title_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn exe_of(hwnd: HWND) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return format!("pid {pid}") };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return format!("pid {pid}");
        }
        let full = wide_to_string(&buf[..len as usize]);
        full.rsplit('\\').next().unwrap_or(&full).to_string()
    }
}

fn label_of(hwnd: HWND) -> String {
    format!("{} | {} ({:?})", exe_of(hwnd), title_of(hwnd), hwnd.0)
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    let out = &mut *(lparam.0 as *mut Vec<HWND>);
    out.push(hwnd);
    true.into()
}

/// Cửa sổ kiểu Alt+Tab (bản spike): hiện, không owner, không TOOLWINDOW (trừ APPWINDOW), không cloak, có tiêu đề.
fn list_windows(own: &[HWND]) -> Vec<AppWin> {
    let mut all: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut all as *mut _ as isize));
    }
    let mut out = Vec::new();
    log("--- liệt kê cửa sổ ---");
    for hwnd in all {
        if own.contains(&hwnd) {
            continue;
        }
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == GetCurrentProcessId() {
                continue;
            }
            if !IsWindowVisible(hwnd).as_bool() {
                continue;
            }
            if GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
                continue;
            }
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if ex & WS_EX_TOOLWINDOW.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0 {
                continue;
            }
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
            let title = title_of(hwnd);
            if cloaked != 0 {
                log(&format!("  (bỏ, cloaked={cloaked}) {} [{}] {}", exe_of(hwnd), class_of(hwnd), title));
                continue;
            }
            if title.is_empty() {
                continue;
            }
            let exe = exe_of(hwnd);
            log(&format!("  {exe} [{}] {title}{}", class_of(hwnd), if IsIconic(hwnd).as_bool() { " (thu nhỏ)" } else { "" }));
            out.push(AppWin { hwnd, exe, title });
        }
    }
    out.truncate(APP_COLS * APP_ROWS);
    out
}

fn top_tiles() -> Vec<Tile> {
    vec![Tile::Method(0), Tile::Method(1), Tile::Method(2), Tile::Method(3), Tile::Dest, Tile::Refresh, Tile::Quit]
}

/// Ô (DIP).
fn tile_rect(t: Tile) -> D2D_RECT_F {
    let top = |i: usize| {
        let w = (W - 2.0 * PAD - 6.0 * 6.0) / 7.0;
        let l = PAD + i as f32 * (w + 6.0);
        D2D_RECT_F { left: l, top: PAD, right: l + w, bottom: PAD + TOP_H }
    };
    match t {
        Tile::Method(i) => top(i),
        Tile::Dest => top(4),
        Tile::Refresh => top(5),
        Tile::Quit => top(6),
        Tile::App(i) => {
            let (r, c) = (i / APP_COLS, i % APP_COLS);
            let l = PAD + c as f32 * (APP_W + APP_GAP);
            let t = APP_Y + r as f32 * (APP_H + APP_GAP);
            D2D_RECT_F { left: l, top: t, right: l + APP_W, bottom: t + APP_H }
        }
    }
}

fn hit(s: &State, x: f32, y: f32) -> Option<Tile> {
    let inside = |r: D2D_RECT_F| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    top_tiles()
        .into_iter()
        .chain((0..s.apps.len()).map(Tile::App))
        .find(|&t| inside(tile_rect(t)))
}

fn tile_text(s: &State, t: Tile) -> String {
    match t {
        Tile::Method(i) => METHODS[i].to_string(),
        Tile::Dest => format!("Thumb: {}", if s.thumb_on_visual { "cửa sổ vẽ" } else { "cửa sổ chuột" }),
        Tile::Refresh => "Làm mới".into(),
        Tile::Quit => "Thoát".into(),
        Tile::App(i) => {
            let a = &s.apps[i];
            let title: String = a.title.chars().take(22).collect();
            format!("{}\n{}", a.exe, title)
        }
    }
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn redraw(s: &State) -> Result<()> {
    unsafe {
        let mut offset = POINT::default();
        let dxgi: IDXGISurface = s.surface.BeginDraw(None, &mut offset)?;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: ManuallyDrop::new(None),
        };
        let target = s.dc.CreateBitmapFromDxgiSurface(&dxgi, Some(&props))?;
        let dc = &s.dc;
        dc.SetTarget(&target);
        dc.BeginDraw();
        let k = s.scale;
        let m = windows_numerics::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: offset.x as f32, M32: offset.y as f32 };
        dc.SetTransform(&m);
        dc.Clear(Some(&color(0.0, 0.0, 0.0, 0.0)));
        let bg = dc.CreateSolidColorBrush(&color(0.08, 0.08, 0.09, 0.92), None)?;
        let tile = dc.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.08), None)?;
        let hover = dc.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.16), None)?;
        let sel = dc.CreateSolidColorBrush(&color(0.04, 0.52, 1.0, 0.85), None)?;
        let text = dc.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.95), None)?;
        let dim = dc.CreateSolidColorBrush(&color(1.0, 1.0, 1.0, 0.5), None)?;
        let rr = |r: D2D_RECT_F, rad: f32| D2D1_ROUNDED_RECT { rect: r, radiusX: rad, radiusY: rad };
        dc.FillRoundedRectangle(&rr(D2D_RECT_F { left: 0.0, top: 0.0, right: W, bottom: H }, 14.0), &bg);
        let rt: &ID2D1RenderTarget = dc;
        let draw_text = |t: &str, r: D2D_RECT_F, b: &windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush| {
            let wide: Vec<u16> = t.encode_utf16().collect();
            rt.DrawText(&wide, &s.font, &r, b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        };
        let tiles: Vec<Tile> = top_tiles().into_iter().chain((0..s.apps.len()).map(Tile::App)).collect();
        for t in tiles {
            let r = tile_rect(t);
            let selected = t == Tile::Method(s.method);
            let brush = if selected { &sel } else if s.hovered == Some(t) { &hover } else { &tile };
            dc.FillRoundedRectangle(&rr(r, 8.0), brush);
            let inner = D2D_RECT_F { left: r.left + 7.0, top: r.top + 4.0, right: r.right - 5.0, bottom: r.bottom - 2.0 };
            draw_text(&tile_text(s, t), inner, &text);
        }
        let area = D2D_RECT_F { left: PAD, top: THUMB_Y, right: W - PAD, bottom: THUMB_Y + THUMB_H };
        dc.FillRoundedRectangle(&rr(area, 8.0), &tile);
        draw_text(
            "Vùng thumbnail (rê một ô app 400 ms). Nền này vẽ bằng DComp.",
            D2D_RECT_F { left: area.left + 8.0, top: area.top + 6.0, right: area.right, bottom: area.top + 24.0 },
            &dim,
        );
        draw_text(&s.status, D2D_RECT_F { left: PAD + 4.0, top: STATUS_Y + 4.0, right: W - PAD, bottom: H }, &text);
        let r = dc.EndDraw(None, None);
        dc.SetTarget(None::<&windows::Win32::Graphics::Direct2D::ID2D1Image>);
        s.surface.EndDraw()?;
        r?;
        s.dcomp.Commit()?;
    }
    Ok(())
}

fn px(s: &State, v: f32) -> i32 {
    (v * s.scale).round() as i32
}

fn unregister_thumb(s: &mut State) {
    if let Some(h) = s.thumb.take() {
        unsafe {
            let _ = DwmUnregisterThumbnail(h);
        }
    }
}

fn show_thumb(s: &mut State, i: usize) {
    unregister_thumb(s);
    let Some(a) = s.apps.get(i) else { return };
    let src = a.hwnd;
    let dest = if s.thumb_on_visual { s.visual } else { s.input };
    unsafe {
        let iconic = IsIconic(src).as_bool();
        let h = match DwmRegisterThumbnail(dest, src) {
            Ok(h) => h,
            Err(e) => {
                log(&format!("thumb register FAIL {e} src={}", label_of(src)));
                return;
            }
        };
        let size = DwmQueryThumbnailSourceSize(h).unwrap_or_default();
        let (max_w, max_h) = (360.0 * s.scale, (THUMB_H - 34.0) * s.scale);
        let (sw, sh) = (size.cx.max(1) as f32, size.cy.max(1) as f32);
        let k = (max_w / sw).min(max_h / sh);
        let (tw, th) = ((sw * k) as i32, (sh * k) as i32);
        let left = px(s, W / 2.0) - tw / 2;
        let top = px(s, THUMB_Y + 28.0);
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
            rcDestination: RECT { left, top, right: left + tw, bottom: top + th },
            opacity: 255,
            fVisible: true.into(),
            ..Default::default()
        };
        let ok = DwmUpdateThumbnailProperties(h, &props);
        log(&format!(
            "thumb dest={} src={} size={}x{} iconic={iconic} update={:?}",
            if s.thumb_on_visual { "visual" } else { "input" },
            label_of(src),
            size.cx,
            size.cy,
            ok.err()
        ));
        s.thumb = Some(h);
    }
}

fn alt_tap(up: bool) {
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VK_MENU, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() },
        },
    };
    unsafe {
        SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

/// Đưa cửa sổ lên trước bằng cách `method`; không giữ mượn `STATE` (gọi chéo tiến trình có thể gửi message).
fn activate(method: usize, target: HWND) -> String {
    unsafe {
        // Async: ShowWindow chéo tiến trình chờ app đích trả lời; app kẹt thì spike kẹt theo.
        if IsIconic(target).as_bool() {
            log("  ShowWindowAsync(SW_RESTORE)");
            let _ = ShowWindowAsync(target, SW_RESTORE);
        }
        log(&format!("  gọi cách {}", METHODS[method]));
        match method {
            0 => format!("SetForegroundWindow={}", SetForegroundWindow(target).as_bool()),
            1 => {
                let a = AllowSetForegroundWindow(ASFW_ANY).is_ok();
                format!("Allow={a} SetForegroundWindow={}", SetForegroundWindow(target).as_bool())
            }
            2 => {
                alt_tap(false);
                let r = SetForegroundWindow(target).as_bool();
                alt_tap(true);
                format!("SetForegroundWindow={r}")
            }
            _ => {
                SwitchToThisWindow(target, true);
                "SwitchToThisWindow".into()
            }
        }
    }
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn refresh(s: &mut State) {
    unregister_thumb(s);
    s.apps = list_windows(&[s.input, s.visual]);
    s.hovered = None;
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            with_state(|s| {
                if !s.tracking {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    s.tracking = true;
                }
                let t = hit(s, x / s.scale, y / s.scale);
                if t != s.hovered {
                    s.hovered = t;
                    let _ = KillTimer(Some(hwnd), HOVER_TIMER);
                    unregister_thumb(s);
                    if matches!(t, Some(Tile::App(_))) {
                        SetTimer(Some(hwnd), HOVER_TIMER, 400, None);
                    }
                    let _ = redraw(s);
                }
            });
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            with_state(|s| {
                s.tracking = false;
                s.hovered = None;
                let _ = KillTimer(Some(hwnd), HOVER_TIMER);
                unregister_thumb(s);
                let _ = redraw(s);
            });
            return LRESULT(0);
        }
        WM_TIMER if wparam.0 == HOVER_TIMER => {
            let _ = KillTimer(Some(hwnd), HOVER_TIMER);
            with_state(|s| {
                if let Some(Tile::App(i)) = s.hovered {
                    show_thumb(s, i);
                }
            });
            return LRESULT(0);
        }
        WM_TIMER if wparam.0 == CHECK_TIMER => {
            let _ = KillTimer(Some(hwnd), CHECK_TIMER);
            with_state(|s| {
                if let Some(p) = s.pending.take() {
                    let fg = GetForegroundWindow();
                    let ok = fg == p.target;
                    let line = format!(
                        "{} {} -> {} | iconic={} | fg trước: {} | fg sau: {}",
                        if ok { "ok  " } else { "FAIL" },
                        METHODS[p.method],
                        p.label,
                        p.was_iconic,
                        p.prev,
                        label_of(fg)
                    );
                    log(&line);
                    s.status = format!("{} {} → {}", if ok { "OK" } else { "FAIL" }, METHODS[p.method], p.label);
                    refresh(s);
                    let _ = redraw(s);
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            let action = with_state(|s| {
                let t = hit(s, x / s.scale, y / s.scale);
                match t {
                    Some(Tile::Method(i)) => {
                        s.method = i;
                        log(&format!("chọn cách {}", METHODS[i]));
                    }
                    Some(Tile::Dest) => {
                        s.thumb_on_visual = !s.thumb_on_visual;
                        unregister_thumb(s);
                    }
                    Some(Tile::Refresh) => refresh(s),
                    Some(Tile::Quit) => return Some(None),
                    Some(Tile::App(i)) => {
                        unregister_thumb(s);
                        let _ = KillTimer(Some(hwnd), HOVER_TIMER);
                        let a = &s.apps[i];
                        return Some(Some((s.method, a.hwnd)));
                    }
                    None => {}
                }
                let _ = redraw(s);
                None
            })
            .flatten();
            match action {
                Some(None) => PostQuitMessage(0),
                Some(Some((method, target))) => {
                    if !IsWindow(Some(target)).as_bool() {
                        log("đích đã đóng");
                        with_state(refresh);
                    } else {
                        let pending = Pending {
                            method,
                            target,
                            label: label_of(target),
                            was_iconic: IsIconic(target).as_bool(),
                            prev: label_of(GetForegroundWindow()),
                        };
                        log(&format!("bấm {} -> {} (iconic={})", METHODS[method], pending.label, pending.was_iconic));
                        let r = activate(method, target);
                        log(&format!("  xong: {r}"));
                        with_state(|s| s.pending = Some(pending));
                        SetTimer(Some(hwnd), CHECK_TIMER, 100, None);
                    }
                }
                None => {}
            }
            return LRESULT(0);
        }
        WM_HOTKEY => {
            log("Ctrl+Alt+Q: thoát");
            PostQuitMessage(0);
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn visual_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn main() -> Result<()> {
    log("=== switch_spike bắt đầu ===");
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut info);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let scale = dx as f32 / 96.0;
        let r = info.rcMonitor;
        let (w, h) = ((W * scale).round() as i32, (H * scale).round() as i32);
        let left = r.left + (r.right - r.left - w) / 2;
        let top = r.top + (40.0 * scale) as i32;

        let instance = GetModuleHandleW(None)?;
        let hinst = windows::Win32::Foundation::HINSTANCE(instance.0);
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: w!("SwitchSpikeInput"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        });
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(visual_wndproc),
            hInstance: hinst,
            lpszClassName: w!("SwitchSpikeVisual"),
            ..Default::default()
        });
        let input = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            w!("SwitchSpikeInput"),
            w!("switch_spike"),
            WS_POPUP,
            left,
            top,
            w,
            h,
            None,
            None,
            Some(hinst),
            None,
        )?;
        let visual = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            w!("SwitchSpikeVisual"),
            w!("switch_spike visual"),
            WS_POPUP,
            left,
            top,
            w,
            h,
            Some(input),
            None,
            Some(hinst),
            None,
        )?;
        let _ = SetLayeredWindowAttributes(visual, COLORREF(0), 255, LWA_ALPHA);
        // Lối thoát khi giao diện kẹt: Ctrl+Alt+Q.
        let _ = RegisterHotKey(Some(input), 1, MOD_CONTROL | MOD_ALT, 'Q' as u32);

        let mut d3d = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d3d),
            None,
            None,
        )?;
        let dxgi: IDXGIDevice = d3d.unwrap().cast()?;
        let d2d = D2D1CreateDevice(&dxgi, None)?;
        let dc = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
        let target = dcomp.CreateTargetForHwnd(visual, true)?;
        let root = dcomp.CreateVisual()?;
        target.SetRoot(&root)?;
        let surface = dcomp.CreateSurface(w as u32, h as u32, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
        root.SetContent(&surface)?;
        let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let font = dwrite.CreateTextFormat(
            w!("Segoe UI"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            11.5,
            w!("vi-VN"),
        )?;
        font.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;

        let mut s = State {
            input,
            visual,
            scale,
            w,
            h,
            dc,
            dcomp,
            _target: target,
            _root: root,
            surface,
            font,
            apps: Vec::new(),
            method: 0,
            thumb_on_visual: true,
            hovered: None,
            tracking: false,
            thumb: None,
            pending: None,
            status: "Chọn cách (a–d), bấm ô app để đưa lên trước; rê ô 400 ms xem thumbnail.".into(),
        };
        let _ = (s.w, s.h);
        refresh(&mut s);
        redraw(&s)?;
        STATE.with(|c| *c.borrow_mut() = Some(s));
        let _ = ShowWindow(input, SW_SHOWNOACTIVATE);
        let _ = ShowWindow(visual, SW_SHOWNOACTIVATE);
        log(&format!("cửa sổ thử {w}x{h} scale={scale}; log: {}", log_path().display()));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with_state(unregister_thumb);
        log("=== switch_spike thoát ===");
    }
    Ok(())
}

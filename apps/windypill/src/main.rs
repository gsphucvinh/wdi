#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod log;
mod monitor;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use log::log_line;
use monitor::primary_monitor;
use windows::core::{w, Result};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, FILETIME, HANDLE, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTimeAsFileTime};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcess, GetProcessTimes, ResetEvent, INFINITE,
};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MsgWaitForMultipleObjectsEx, PeekMessageW, RegisterWindowMessageW, SetTimer, TranslateMessage,
    MSG, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, WM_APP, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY, WM_QUIT,
    WM_SETTINGCHANGE, WM_TIMER,
};
use windypill_core::geometry::{appbar_rect, Hit, Rect};
use windypill_core::taskbar_guard::TaskbarGuard;
use windypill_core::tray_proto::MouseButton;
use windypill_platform::{
    decode_appbar_notify, install_crash_restore, register_hotkey, AppBar, AppBarNotify, HotkeyError, TrayHost,
    Win32TaskbarOps, TOGGLE_HOTKEY,
};
use windypill_render::Island;

const WM_APPBAR: u32 = WM_APP + 1;
const HOTKEY_TOGGLE: i32 = 1;
const CLOCK_TIMER: usize = 100;
const PANIC_TIMER: usize = 101;

/// Việc cần làm, xếp hàng từ WndProc/callback rồi xử lý trong vòng lặp chính
/// (không gọi lồng vào Island/TrayHost từ bên trong WndProc của chúng).
enum Ev {
    TrayChanged,
    Hit(Hit, MouseButton, i16, i16),
    TaskbarCreated,
    AppBar(AppBarNotify),
    Hotkey,
    DisplayChanged,
    ClockTick,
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

fn clock_text_and_ms_to_next_minute() -> (String, u32) {
    let t = unsafe { GetLocalTime() };
    let ms_into_minute = t.wSecond as u32 * 1000 + t.wMilliseconds as u32;
    (format!("{:02}:{:02}", t.wHour, t.wMinute), 60_000 - ms_into_minute + 5)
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
            if let Err(e) = bar.set_rect(appbar_rect(self.monitor, self.scale)) {
                log_line(&format!("appbar_set_rect_failed {e}"));
            }
        }
    }

    fn update_clock(&mut self) {
        let (text, next_ms) = clock_text_and_ms_to_next_minute();
        self.island.set_clock(&text);
        unsafe { SetTimer(Some(self.island.hwnd()), CLOCK_TIMER, next_ms, None) };
    }

    fn handle(&mut self, ev: Ev, guard: &TaskbarGuard<Win32TaskbarOps>) {
        match ev {
            Ev::TrayChanged => self.island.set_tray_icons(&self.tray.state().icons),
            Ev::Hit(Hit::TrayIcon(i), button, x, y) => self.tray.click(i, button, x, y),
            Ev::Hit(..) => {}
            Ev::TaskbarCreated => {
                log_line("taskbar_created");
                guard.rehide();
                self.tray.reassert_topmost();
                if self.user_visible {
                    self.register_appbar();
                }
                // Explorer mới có thể nằm trên mình: phát lại để app gửi icon về cửa sổ của mình.
                SUPPRESS_TASKBAR_CREATED.with(|s| s.set(true));
                TrayHost::broadcast_taskbar_created();
                SUPPRESS_TASKBAR_CREATED.with(|s| s.set(false));
            }
            Ev::AppBar(AppBarNotify::PosChanged) => self.place_appbar(),
            Ev::AppBar(AppBarNotify::FullScreen(on)) => {
                self.fullscreen = on;
                self.island.show(self.user_visible && !on);
            }
            Ev::AppBar(AppBarNotify::Other) => {}
            Ev::Hotkey => {
                self.user_visible = !self.user_visible;
                if self.user_visible {
                    self.register_appbar();
                    self.island.show(!self.fullscreen);
                } else {
                    self.island.show(false);
                    if let Some(bar) = &mut self.appbar {
                        bar.unregister();
                    }
                    self.appbar = None;
                }
            }
            Ev::DisplayChanged => {
                let (monitor, scale) = primary_monitor();
                // Chỉ đặt lại khi thật sự đổi: set_rect làm đổi work area → WM_SETTINGCHANGE → vòng lặp.
                if monitor != self.monitor || scale != self.scale {
                    self.monitor = monitor;
                    self.scale = scale;
                    self.island.relayout(monitor, scale);
                    self.place_appbar();
                }
                guard.rehide();
            }
            Ev::ClockTick => self.update_clock(),
            Ev::TestPanic => panic!("--test-panic"),
        }
    }
}

fn main() -> Result<()> {
    log::init();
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
    unsafe {
        let _ = ResetEvent(quit);
    }

    // 2. Hiện island trước (ngân sách < 300 ms tính tới lúc này); ẩn taskbar và AppBar
    //    làm Explorer xếp lại mọi cửa sổ (~1 s) nên làm sau.
    log_line("stage=main");
    let (monitor, scale) = primary_monitor();
    let mut island = Island::create(monitor, scale)?;
    island.set_clock(&clock_text_and_ms_to_next_minute().0);
    island.show(true);
    log_line(&format!("startup_ms={}", ms_since_process_creation()));

    // 3. Ẩn taskbar; panic/crash thì khôi phục.
    let guard = TaskbarGuard::hide(Win32TaskbarOps);
    install_crash_restore(guard.original_autohide());
    log_line("stage=taskbar_hidden");

    let result = run(island, (monitor, scale), &guard, quit, test_panic);

    drop(guard);
    unsafe {
        let _ = CloseHandle(quit);
        let _ = CloseHandle(mutex);
    }
    log_line("exit");
    result
}

fn run(
    mut island: Island,
    (monitor, scale): (Rect, f32),
    guard: &TaskbarGuard<Win32TaskbarOps>,
    quit: HANDLE,
    test_panic: bool,
) -> Result<()> {
    // 4. Khay.
    let tray = TrayHost::start(Box::new(|_| push(Ev::TrayChanged)))?;
    log_line("stage=tray_started");

    // 5. Hook của island + AppBar.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    island.on_hit(Box::new(|hit, button, x, y| push(Ev::Hit(hit, button, x, y))));
    island.set_message_hook(Box::new(move |msg, wparam: WPARAM, lparam: LPARAM| {
        let handled = Some(LRESULT(0));
        match msg {
            WM_HOTKEY if wparam.0 as i32 == HOTKEY_TOGGLE => {
                push(Ev::Hotkey);
                handled
            }
            WM_APPBAR => {
                push(Ev::AppBar(decode_appbar_notify(wparam.0, lparam.0)));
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
            WM_DPICHANGED => {
                push(Ev::DisplayChanged);
                handled
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                push(Ev::DisplayChanged);
                None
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

    let mut app = App { island, appbar: None, tray, monitor, scale, user_visible: true, fullscreen: false };
    app.register_appbar();
    log_line("stage=appbar_set");
    app.island.set_tray_icons(&app.tray.state().icons);
    app.update_clock();
    log_line(&format!("ready_ms={}", ms_since_process_creation()));

    // 6. Phím tắt.
    let (mods, vk) = TOGGLE_HOTKEY;
    match register_hotkey(app.island.hwnd(), HOTKEY_TOGGLE, mods, vk) {
        Ok(()) => {}
        Err(HotkeyError::Taken) => log_line("hotkey_taken Ctrl+Alt+Space"),
        Err(HotkeyError::Other(code)) => log_line(&format!("hotkey_failed {code:#x}")),
    }
    if test_panic {
        unsafe { SetTimer(Some(app.island.hwnd()), PANIC_TIMER, 3000, None) };
    }

    // 7. Vòng lặp: chờ message hoặc event Quit, không timer định kỳ.
    let mut msg = MSG::default();
    'outer: loop {
        let wait = unsafe { MsgWaitForMultipleObjectsEx(Some(&[quit]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        if wait == WAIT_OBJECT_0 {
            log_line("quit_event");
            break;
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
        while let Some(ev) = pop() {
            app.handle(ev, guard);
        }
    }

    // Thứ tự dọn: AppBar → island → khay; taskbar do guard khôi phục ở main.
    app.appbar = None;
    drop(app);
    Ok(())
}

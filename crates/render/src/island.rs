//! Cửa sổ island: viên thuốc đen ở mép trên, giãn ra khi rê chuột 300 ms.
//!
//! - Hiệu ứng: spring tính trên CPU, mỗi khung vẽ lại bằng D2D (`tick`, nhịp do vòng lặp chính
//!   đồng bộ với DWM). Lúc nghỉ không vẽ gì.
//! - Chuột đi xuyên vùng ngoài viên thuốc nhờ `SetWindowRgn`. Vùng này chỉ để nhận chuột và rộng hơn
//!   mép vẽ 1 px, nên không cắt vào viền khử răng cưa. Khi mở rộng (và cả lúc đang co giãn)
//!   bỏ vùng để shadow hiện đủ.

use std::time::Instant;

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn, HRGN};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, KillTimer, RegisterClassW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_USERDATA, HWND_TOPMOST, MA_NOACTIVATE, SWP_NOACTIVATE,
    SW_HIDE, SW_SHOWNOACTIVATE, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCDESTROY, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windypill_core::geometry::{
    hit_test, idle_region, island_window_rect, lerp_shape, max_tray_icons, shape_expanded, shape_idle, Hit, PillState,
    Rect,
};
use windypill_core::log;
use windypill_core::spring::{spring_progress, SpringSpec};
use windypill_core::tray_proto::MouseButton;

use crate::gfx::{content_alpha, Frame, Gfx};

const CLASS_NAME: PCWSTR = w!("WindyPillIsland");
/// Nằm trong `Win32_UI_Controls` của windows-rs; khai báo tại chỗ để khỏi bật cả feature đó.
const WM_MOUSELEAVE: u32 = 0x02A3;
const HOVER_TIMER: usize = 1;
const HOVER_MS: u32 = 300;
/// Giãn: nảy nhẹ. Co: nhanh hơn, gần như không nảy.
const EXPAND_SPRING: SpringSpec = SpringSpec { damping_ratio: 0.72, duration_s: 0.50 };
const COLLAPSE_SPRING: SpringSpec = SpringSpec { damping_ratio: 0.92, duration_s: 0.34 };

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

struct Anim {
    from: f32,
    to: f32,
    spec: SpringSpec,
    start: Instant,
}

struct Inner {
    hwnd: HWND,
    /// None sau khi mất thiết bị mà dựng lại chưa được: lần vẽ kế tiếp thử lại.
    gfx: Option<Gfx>,
    /// Gfx vừa được dựng lại (bitmap icon khay đã mất): app cần đưa lại icon.
    gfx_rebuilt: bool,
    scale: f32,
    window: Rect,
    state: PillState,
    progress: f32,
    anim: Option<Anim>,
    /// Ô khay theo thứ tự: id icon và khoá bitmap, luôn đi cặp (icon nạp lỗi bỏ cả cặp).
    tray_ids: Vec<u64>,
    tray: Vec<u64>,
    sys: Vec<String>,
    clock: String,
    date: String,
    hover: Option<Hit>,
    tracking: bool,
    hover_pending: bool,
    on_hit: Option<HitCallback>,
    on_expand: Option<Box<dyn FnMut()>>,
    hook: Option<MessageHook>,
}

pub struct Island {
    inner: *mut Inner,
}

fn target_of(s: PillState) -> f32 {
    match s {
        PillState::Idle => 0.0,
        PillState::Expanded | PillState::Panel(_) => 1.0,
    }
}

impl Inner {
    fn visible_tray(&self) -> usize {
        self.tray.len().min(max_tray_icons(self.scale))
    }

    fn draw_once(&mut self) -> Result<()> {
        let Some(gfx) = self.gfx.as_mut() else { return Ok(()) };
        let n = self.tray.len().min(max_tray_icons(self.scale));
        // Tạm (R3): hình nội suy idle ↔ mở rộng theo `progress`; Task 6 thay bằng spring giữa hai hình.
        let content = content_alpha(self.progress);
        let frame = Frame {
            scale: self.scale,
            shape: lerp_shape(shape_idle(), shape_expanded(), self.progress),
            row1_alpha: content,
            tray_alpha: content,
            clock: &self.clock,
            date: &self.date,
            tray: &self.tray[..n],
            tray_ids: &self.tray_ids[..n],
            sys: &self.sys,
            hover: self.hover,
            panel: None,
            fading: None,
            active_sys: None,
        };
        gfx.draw(&frame)
    }

    /// Bỏ Gfx cũ rồi dựng lại (D3D/D2D/DComp + surface). Gfx cũ phải huỷ trước:
    /// mỗi HWND chỉ có một DComp target.
    fn rebuild_gfx(&mut self) -> bool {
        self.gfx = None;
        let (w, h) = (self.window.width(), self.window.height());
        match Gfx::new(self.hwnd).and_then(|mut g| g.resize(w, h).map(|_| g)) {
            Ok(g) => {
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

    /// Vẽ một khung; lỗi thì ghi log, mất thiết bị thì dựng lại và vẽ lại một lần.
    fn draw(&mut self) {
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
        if self.anim.is_none() {
            self.draw();
        }
    }

    fn set_region(&self, idle: bool) {
        unsafe {
            if idle {
                let (r, radius) = idle_region(self.scale);
                let d = radius * 2;
                let rgn = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, d, d);
                // Hệ thống giữ vùng sau khi SetWindowRgn thành công.
                SetWindowRgn(self.hwnd, Some(rgn), true);
            } else {
                SetWindowRgn(self.hwnd, None::<HRGN>, true);
            }
        }
    }

    fn set_state(&mut self, s: PillState) {
        if s == self.state {
            return;
        }
        self.state = s;
        let spec = if s == PillState::Expanded { EXPAND_SPRING } else { COLLAPSE_SPRING };
        self.anim = Some(Anim { from: self.progress, to: target_of(s), spec, start: Instant::now() });
        self.set_region(false);
        if s == PillState::Expanded {
            if let Some(mut f) = self.on_expand.take() {
                f();
                if self.on_expand.is_none() {
                    self.on_expand = Some(f);
                }
            }
        } else {
            self.hover = None;
        }
    }

    /// Một khung hiệu ứng. Trả về `true` nếu còn khung kế tiếp.
    fn tick(&mut self) -> bool {
        let Some(a) = &self.anim else { return false };
        let (p, done) = spring_progress(a.spec, a.from, a.to, a.start.elapsed().as_secs_f64());
        self.progress = p;
        if done {
            self.anim = None;
            if self.state == PillState::Idle {
                self.set_region(true);
            }
        }
        self.draw();
        if done && self.state == PillState::Idle {
            // Đã thu về nghỉ: trả bộ nhớ tạm của driver (không timer, chỉ ở cuối hiệu ứng).
            if let Some(g) = &self.gfx {
                g.trim();
            }
        }
        !done
    }

    fn layout(&mut self, monitor: Rect, scale: f32) -> Result<()> {
        self.scale = scale;
        self.window = island_window_rect(monitor, scale);
        let w = self.window;
        unsafe {
            SetWindowPos(self.hwnd, Some(HWND_TOPMOST), w.left, w.top, w.width(), w.height(), SWP_NOACTIVATE)?;
        }
        if let Some(g) = self.gfx.as_mut() {
            if let Err(e) = g.resize(w.width(), w.height()) {
                // Dựng lại đã gồm resize theo cỡ mới; lỗi khác thì báo lên.
                if !self.recover("resize", &e) {
                    return Err(e);
                }
            }
        }
        self.set_region(self.state == PillState::Idle && self.anim.is_none());
        self.draw();
        Ok(())
    }

    fn hit(&self, x: i32, y: i32) -> Hit {
        hit_test(x, y, self.state, self.scale, &self.tray_ids[..self.visible_tray()], self.sys.len(), None)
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
                ..Default::default()
            };
            RegisterClassW(&wc);
            let r = island_window_rect(monitor, scale);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
                CLASS_NAME,
                w!("WindyPill"),
                WS_POPUP,
                r.left,
                r.top,
                r.width(),
                r.height(),
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            let gfx = match Gfx::new(hwnd) {
                Ok(g) => g,
                Err(e) => {
                    let _ = DestroyWindow(hwnd);
                    return Err(e);
                }
            };
            let inner = Box::into_raw(Box::new(Inner {
                hwnd,
                gfx: Some(gfx),
                gfx_rebuilt: false,
                scale,
                window: r,
                state: PillState::Idle,
                progress: 0.0,
                anim: None,
                tray_ids: Vec::new(),
                tray: Vec::new(),
                sys: Vec::new(),
                clock: String::new(),
                date: String::new(),
                hover: None,
                tracking: false,
                hover_pending: false,
                on_hit: None,
                on_expand: None,
                hook: None,
            }));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, inner as isize);
            let island = Island { inner };
            (*inner).layout(monitor, scale)?;
            Ok(island)
        }
    }

    fn inner(&self) -> &mut Inner {
        unsafe { &mut *self.inner }
    }

    pub fn hwnd(&self) -> HWND {
        self.inner().hwnd
    }

    pub fn state(&self) -> PillState {
        self.inner().state
    }

    pub fn set_state(&mut self, s: PillState) {
        self.inner().set_state(s);
    }

    /// Có hiệu ứng đang chạy: vòng lặp chính gọi `tick` mỗi khung.
    pub fn animating(&self) -> bool {
        self.inner().anim.is_some()
    }

    pub fn tick(&mut self) -> bool {
        self.inner().tick()
    }

    pub fn set_tray_icons(&mut self, icons: &[IconImage]) {
        let inner = self.inner();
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
            gfx.retain_icons(&keys);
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
            inner.redraw();
        }
    }

    /// Icon hệ thống dạng SVG (viewBox 24×24), trái sang phải.
    pub fn set_system_icons(&mut self, svgs: Vec<String>) {
        let inner = self.inner();
        if svgs != inner.sys {
            inner.sys = svgs;
            inner.redraw();
        }
    }

    pub fn set_clock(&mut self, clock: &str, date: &str) {
        let inner = self.inner();
        if inner.clock != clock || inner.date != date {
            inner.clock = clock.to_owned();
            inner.date = date.to_owned();
            inner.redraw();
        }
    }

    pub fn relayout(&mut self, monitor: Rect, scale: f32) {
        if let Err(e) = self.inner().layout(monitor, scale) {
            log::line(&format!("relayout_failed {e}"));
        }
    }

    /// Đồ hoạ vừa được dựng lại sau khi mất thiết bị (lần gọi đầu sau đó trả true):
    /// bitmap icon khay đã mất, app cần gọi lại `set_tray_icons`.
    pub fn take_gfx_rebuilt(&mut self) -> bool {
        std::mem::take(&mut self.inner().gfx_rebuilt)
    }

    pub fn show(&self, visible: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd(), if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }

    pub fn is_visible(&self) -> bool {
        unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(self.hwnd()).as_bool() }
    }

    /// Click lên viên thuốc: `Hit`, nút chuột, toạ độ màn hình.
    pub fn on_hit(&mut self, f: HitCallback) {
        self.inner().on_hit = Some(f);
    }

    /// Gọi khi viên thuốc bắt đầu giãn (đọc trạng thái hệ thống trước khi nội dung hiện ra).
    pub fn on_expand(&mut self, f: Box<dyn FnMut()>) {
        self.inner().on_expand = Some(f);
    }

    /// Mọi message island không tự xử lý (AppBar, timer của app, TaskbarCreated…).
    pub fn set_message_hook(&mut self, f: MessageHook) {
        self.inner().hook = Some(f);
    }
}

impl Drop for Island {
    fn drop(&mut self) {
        unsafe {
            let hwnd = (*self.inner).hwnd;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(hwnd);
            drop(Box::from_raw(self.inner));
        }
    }
}

fn lparam_xy(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Inner;
    if p.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            if !(*p).tracking {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                (*p).tracking = TrackMouseEvent(&mut tme).is_ok();
            }
            let (x, y) = lparam_xy(lparam);
            let hit = (*p).hit(x, y);
            match (*p).state {
                PillState::Idle => {
                    if !(*p).hover_pending && hit == Hit::Pill {
                        (*p).hover_pending = true;
                        SetTimer(Some(hwnd), HOVER_TIMER, HOVER_MS, None);
                    }
                }
                PillState::Expanded | PillState::Panel(_) => {
                    let hover = matches!(hit, Hit::TrayIcon(_) | Hit::System(_)).then_some(hit);
                    if hover != (*p).hover {
                        (*p).hover = hover;
                        (*p).redraw();
                    }
                }
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            (*p).tracking = false;
            (*p).hover_pending = false;
            let _ = KillTimer(Some(hwnd), HOVER_TIMER);
            (*p).set_state(PillState::Idle);
            return LRESULT(0);
        }
        WM_TIMER if wparam.0 == HOVER_TIMER => {
            let _ = KillTimer(Some(hwnd), HOVER_TIMER);
            (*p).hover_pending = false;
            (*p).set_state(PillState::Expanded);
            return LRESULT(0);
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let (x, y) = lparam_xy(lparam);
            let hit = (*p).hit(x, y);
            let button = if msg == WM_LBUTTONUP { MouseButton::Left } else { MouseButton::Right };
            let (sx, sy) = ((*p).window.left + x, (*p).window.top + y);
            if let Some(mut f) = (*p).on_hit.take() {
                f(hit, button, sx as i16, sy as i16);
                let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Inner;
                if !p.is_null() && (*p).on_hit.is_none() {
                    (*p).on_hit = Some(f);
                }
            }
            return LRESULT(0);
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        }
        _ => {
            // Gọi hook mà không giữ tham chiếu vào Inner: hook có thể gọi lại Island.
            if let Some(mut hook) = (*p).hook.take() {
                let r = hook(msg, wparam, lparam);
                let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Inner;
                if !p.is_null() && (*p).hook.is_none() {
                    (*p).hook = Some(hook);
                }
                if let Some(r) = r {
                    return r;
                }
            }
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

//! Cửa sổ island: viên thuốc đen ở mép trên, giãn ra khi rê chuột 300 ms.
//!
//! - Nội dung vẽ một lần ở dạng mở rộng; co giãn = animation trên `IDCompositionRectangleClip`
//!   do compositor chạy (không timer vẽ khung hình).
//! - Chuột đi xuyên vùng ngoài viên thuốc nhờ `SetWindowRgn` (không dùng `HTTRANSPARENT`).

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, KillTimer, RegisterClassW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_USERDATA, HWND_TOPMOST, MA_NOACTIVATE, SWP_NOACTIVATE,
    SW_HIDE, SW_SHOWNOACTIVATE, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCDESTROY,
    WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windypill_core::geometry::{
    dip_to_px, hit_test, island_window_rect, pill_clip_at, tray_icon_slot, Hit, PillState, Rect, WINDOW_MARGIN_DIP,
};
use windypill_core::spring::{scale_segments, spring_segments, CubicSegment, SpringSpec};
use windypill_core::tray_proto::{MouseButton, TrayIcon};

use crate::gfx::{Gfx, Scene};

const CLASS_NAME: PCWSTR = w!("WindyPillIsland");
/// Nằm trong `Win32_UI_Controls` của windows-rs; khai báo tại chỗ để khỏi bật cả feature đó.
const WM_MOUSELEAVE: u32 = 0x02A3;
const HOVER_TIMER: usize = 1;
const ANIM_TIMER: usize = 2;
const HOVER_MS: u32 = 300;
/// Spring vượt tối đa ~4,6%: vùng chuột trong lúc giãn đủ rộng để không cắt phần nảy.
const OVERSHOOT_PROGRESS: f32 = 1.05;
const CLOCK_FONT_DIP: f32 = 14.0;

pub type HitCallback = Box<dyn FnMut(Hit, MouseButton, i16, i16)>;
pub type MessageHook = Box<dyn FnMut(u32, WPARAM, LPARAM) -> Option<LRESULT>>;

struct Inner {
    hwnd: HWND,
    gfx: Gfx,
    monitor: Rect,
    scale: f32,
    window: Rect,
    state: PillState,
    icons: Vec<TrayIcon>,
    clock: String,
    tracking: bool,
    hover_pending: bool,
    on_hit: Option<HitCallback>,
    hook: Option<MessageHook>,
}

pub struct Island {
    inner: *mut Inner,
}

fn progress_of(s: PillState) -> f32 {
    match s {
        PillState::Idle => 0.0,
        PillState::Expanded => 1.0,
    }
}

impl Inner {
    /// Số icon vừa trong viên thuốc mở rộng (chừa lề phải 16 dip).
    fn visible_icon_count(&self) -> usize {
        let (pill, _) = pill_clip_at(1.0, self.scale);
        let limit = pill.right - dip_to_px(WINDOW_MARGIN_DIP, self.scale);
        let fit = (0..).take_while(|&i| tray_icon_slot(i, self.scale).right <= limit).count();
        self.icons.len().min(fit)
    }

    fn redraw(&self) -> Result<()> {
        let icons: Vec<(Rect, u32)> = (0..self.visible_icon_count())
            .map(|i| (tray_icon_slot(i, self.scale), self.icons[i].data.icon))
            .collect();
        let scene = Scene {
            clock: &self.clock,
            clock_rect: pill_clip_at(0.0, self.scale).0,
            icons: &icons,
            font_px: CLOCK_FONT_DIP * self.scale,
        };
        self.gfx.draw(&scene)?;
        self.gfx.commit()
    }

    fn set_region(&self, progress: f32) {
        let (r, radius) = pill_clip_at(progress, self.scale);
        let d = (radius * 2.0).round() as i32;
        unsafe {
            let rgn = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, d, d);
            // Hệ thống giữ vùng sau khi SetWindowRgn thành công.
            SetWindowRgn(self.hwnd, Some(rgn), false);
        }
    }

    fn apply_static(&self, progress: f32) -> Result<()> {
        let (r, rad) = pill_clip_at(progress, self.scale);
        let c = &self.gfx.clip;
        unsafe {
            c.SetLeft2(r.left as f32)?;
            c.SetTop2(r.top as f32)?;
            c.SetRight2(r.right as f32)?;
            c.SetBottom2(r.bottom as f32)?;
            c.SetTopLeftRadiusX2(rad)?;
            c.SetTopLeftRadiusY2(rad)?;
            c.SetTopRightRadiusX2(rad)?;
            c.SetTopRightRadiusY2(rad)?;
            c.SetBottomLeftRadiusX2(rad)?;
            c.SetBottomLeftRadiusY2(rad)?;
            c.SetBottomRightRadiusX2(rad)?;
            c.SetBottomRightRadiusY2(rad)?;
        }
        Ok(())
    }

    fn animate(&self, from: f32, to: f32) -> Result<()> {
        let spec = SpringSpec::default();
        let base: Vec<CubicSegment> = spring_segments(spec, 8);
        let (fr, frad) = pill_clip_at(from, self.scale);
        let (tr, trad) = pill_clip_at(to, self.scale);
        let end = spec.duration_s + 0.001;
        let anim = |a: f32, b: f32| self.gfx.animation(&scale_segments(&base, a, b), end, b);
        let c = &self.gfx.clip;
        unsafe {
            c.SetLeft(&anim(fr.left as f32, tr.left as f32)?)?;
            c.SetTop2(0.0)?;
            c.SetRight(&anim(fr.right as f32, tr.right as f32)?)?;
            c.SetBottom(&anim(fr.bottom as f32, tr.bottom as f32)?)?;
            let radius = anim(frad, trad)?;
            c.SetTopLeftRadiusX(&radius)?;
            c.SetTopLeftRadiusY(&radius)?;
            c.SetTopRightRadiusX(&radius)?;
            c.SetTopRightRadiusY(&radius)?;
            c.SetBottomLeftRadiusX(&radius)?;
            c.SetBottomLeftRadiusY(&radius)?;
            c.SetBottomRightRadiusX(&radius)?;
            c.SetBottomRightRadiusY(&radius)?;
        }
        self.gfx.commit()
    }

    fn set_state(&mut self, s: PillState) {
        if s == self.state {
            return;
        }
        let (from, to) = (progress_of(self.state), progress_of(s));
        self.state = s;
        let _ = self.animate(from, to);
        if s == PillState::Expanded {
            self.set_region(OVERSHOOT_PROGRESS);
        }
        // Khi thu gọn, vùng chuột giữ dạng mở rộng tới hết hiệu ứng rồi mới về idle.
        let ms = (SpringSpec::default().duration_s * 1000.0) as u32 + 20;
        unsafe { SetTimer(Some(self.hwnd), ANIM_TIMER, ms, None) };
    }

    fn finish_animation(&self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), ANIM_TIMER);
        }
        let p = progress_of(self.state);
        let _ = self.apply_static(p);
        let _ = self.gfx.commit();
        self.set_region(p);
    }

    fn layout(&mut self, monitor: Rect, scale: f32) -> Result<()> {
        self.monitor = monitor;
        self.scale = scale;
        self.window = island_window_rect(monitor, scale);
        let w = self.window;
        unsafe {
            SetWindowPos(self.hwnd, Some(HWND_TOPMOST), w.left, w.top, w.width(), w.height(), SWP_NOACTIVATE)?;
        }
        self.gfx.resize(w.width(), w.height())?;
        self.apply_static(progress_of(self.state))?;
        self.set_region(progress_of(self.state));
        self.redraw()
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
                gfx,
                monitor,
                scale,
                window: r,
                state: PillState::Idle,
                icons: Vec::new(),
                clock: String::new(),
                tracking: false,
                hover_pending: false,
                on_hit: None,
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

    pub fn set_tray_icons(&mut self, icons: &[TrayIcon]) {
        let inner = self.inner();
        inner.icons = icons.to_vec();
        let _ = inner.redraw();
    }

    pub fn set_clock(&mut self, text: &str) {
        let inner = self.inner();
        if inner.clock != text {
            inner.clock = text.to_owned();
            let _ = inner.redraw();
        }
    }

    pub fn relayout(&mut self, monitor: Rect, scale: f32) {
        let _ = self.inner().layout(monitor, scale);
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

    /// Mọi message island không tự xử lý (AppBar, phím tắt, timer của app, TaskbarCreated…).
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
            if (*p).state == PillState::Idle && !(*p).hover_pending {
                let (x, y) = lparam_xy(lparam);
                if hit_test(x, y, PillState::Idle, (*p).scale, 0) == Hit::Pill {
                    (*p).hover_pending = true;
                    SetTimer(Some(hwnd), HOVER_TIMER, HOVER_MS, None);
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
        WM_TIMER if wparam.0 == ANIM_TIMER => {
            (*p).finish_animation();
            return LRESULT(0);
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let (x, y) = lparam_xy(lparam);
            let hit = hit_test(x, y, (*p).state, (*p).scale, (*p).visible_icon_count());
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

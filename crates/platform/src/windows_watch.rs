//! Cửa sổ "chuyển được" kiểu Alt+Tab (spec "Trang 1"), danh tính app của cửa sổ, theo dõi qua shell hook
//! và các thao tác: đưa lên trước / thu nhỏ, đóng, mở cửa sổ mới.
//!
//! Shell hook chỉ có sự kiện khi cửa sổ đổi, không timer: chạy được cả lúc nghỉ.

use std::cell::RefCell;
use std::collections::HashMap;

use windows::core::{w, Result, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_MENU,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{
    ApplicationActivationManager, IApplicationActivationManager, ShellExecuteW, AO_NONE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DeregisterShellHookWindow, EnumWindows, FindWindowExW, GetAncestor, GetClassNameW, GetForegroundWindow,
    GetWindow, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    PostMessageW, RegisterShellHookWindow, RegisterWindowMessageW, SetForegroundWindow, ShowWindowAsync,
    GA_ROOTOWNER, GWL_EXSTYLE, GW_OWNER, HSHELL_HIGHBIT, HSHELL_REDRAW, HSHELL_WINDOWACTIVATED,
    HSHELL_WINDOWCREATED, HSHELL_WINDOWDESTROYED, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windypill_core::app_list::{SwitchCmd, Wid, WinEvent, WinInfo};
use windypill_core::log;

use crate::app_icon::exe_of_window;

/// `PKEY_AppUserModel_ID` (propkey.h).
const PKEY_APP_USER_MODEL_ID: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

/// Không có trong windows-rs: winuser.h `HSHELL_RLACTIVATE` / `HSHELL_FLASH` (có `HSHELL_HIGHBIT`).
const HSHELL_RLACTIVATE: u32 = HSHELL_WINDOWACTIVATED | HSHELL_HIGHBIT;
const HSHELL_FLASH: u32 = HSHELL_REDRAW | HSHELL_HIGHBIT;

/// Cờ quyết định cửa sổ có hiện trong danh sách chuyển (như Alt+Tab) không.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SwitchFlags {
    pub visible: bool,
    pub has_title: bool,
    pub tool_window: bool,
    pub app_window: bool,
    pub has_owner: bool,
    pub cloaked: bool,
}

/// Hiện, có tiêu đề, không `WS_EX_TOOLWINDOW`, không cloak (UWP chạy ngầm, desktop ảo khác),
/// cửa sổ gốc hoặc có `WS_EX_APPWINDOW`.
pub fn is_switchable(f: SwitchFlags) -> bool {
    f.visible && f.has_title && !f.tool_window && !f.cloaked && (!f.has_owner || f.app_window)
}

fn hwnd_of(wid: Wid) -> HWND {
    HWND(wid as *mut _)
}

fn title_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn is_own(hwnd: HWND) -> bool {
    pid_of(hwnd) == unsafe { GetCurrentProcessId() }
}

/// Đọc cờ của một cửa sổ thật.
pub fn switch_flags(hwnd: HWND) -> SwitchFlags {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        SwitchFlags {
            visible: IsWindowVisible(hwnd).as_bool(),
            has_title: !title_of(hwnd).is_empty(),
            tool_window: ex & WS_EX_TOOLWINDOW.0 != 0,
            app_window: ex & WS_EX_APPWINDOW.0 != 0,
            has_owner: GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid()),
            cloaked: cloaked != 0,
        }
    }
}

/// Cửa sổ chuyển được và không thuộc tiến trình WindyPill.
fn listed(hwnd: HWND) -> bool {
    !hwnd.is_invalid() && !is_own(hwnd) && is_switchable(switch_flags(hwnd))
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    let _ = crate::worker::guard_callback(|| {
        let out = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
        out.push(hwnd);
    });
    true.into()
}

/// Cửa sổ chuyển được theo z-order (trên cùng trước), bỏ cửa sổ của tiến trình mình.
pub fn enum_switchable() -> Vec<WinInfo> {
    let mut all: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut all as *mut _ as isize));
    }
    all.into_iter().filter(|&h| listed(h)).filter_map(win_info).collect()
}

/// Cửa sổ mang tiến trình thật của app: khung `ApplicationFrameHost` (UWP) chứa cửa sổ con
/// `Windows.UI.Core.CoreWindow` của tiến trình app; app UWP đang thu nhỏ có thể không còn cửa sổ con
/// đó → dùng chính khung.
pub fn app_process_window(hwnd: HWND) -> HWND {
    if class_of(hwnd) != "ApplicationFrameWindow" {
        return hwnd;
    }
    let host = pid_of(hwnd);
    let mut after: Option<HWND> = None;
    loop {
        let Ok(child) = (unsafe { FindWindowExW(Some(hwnd), after, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) })
        else {
            return hwnd;
        };
        if child.is_invalid() {
            return hwnd;
        }
        if pid_of(child) != host {
            return child;
        }
        after = Some(child);
    }
}

fn aumid_of(hwnd: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = match SHGetPropertyStoreForWindow(hwnd) {
            Ok(s) => s,
            Err(e) => {
                log::line(&format!("aumid_store_failed hwnd={:#x} {e}", hwnd.0 as isize));
                return None;
            }
        };
        let mut pv = store.GetValue(&PKEY_APP_USER_MODEL_ID).ok()?;
        let inner = &pv.Anonymous.Anonymous;
        let id = if inner.vt == VT_LPWSTR && !inner.Anonymous.pwszVal.is_null() {
            inner.Anonymous.pwszVal.to_string().ok()
        } else {
            None
        };
        let _ = PropVariantClear(&mut pv);
        id.filter(|s| !s.is_empty())
    }
}

/// AUMID của tiến trình app đóng gói (MSIX/UWP) khi cửa sổ không tự ghi AUMID: `launch_new` mở được
/// app đóng gói (chạy thẳng exe trong `WindowsApps` thường bị từ chối).
fn process_aumid(hwnd: HWND) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid_of(hwnd)).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let r = GetApplicationUserModelId(h, &mut len, Some(PWSTR(buf.as_mut_ptr())));
        let _ = CloseHandle(h);
        if r != ERROR_SUCCESS {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..n])).filter(|s| !s.is_empty())
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// FileDescription trong tài nguyên phiên bản của exe (theo ngôn ngữ đầu tiên của bảng Translation).
fn file_description(path: &str) -> Option<String> {
    unsafe {
        let wpath = wide(path);
        let size = GetFileVersionInfoSizeW(PCWSTR(wpath.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(wpath.as_ptr()), None, size, data.as_mut_ptr() as *mut _).ok()?;
        let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let mut langs: Vec<(u16, u16)> = Vec::new();
        if VerQueryValueW(data.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut p, &mut len).as_bool()
            && !p.is_null()
        {
            let pairs = std::slice::from_raw_parts(p as *const u16, (len as usize / 2) & !1);
            langs.extend(pairs.chunks_exact(2).map(|c| (c[0], c[1])));
        }
        // Khi bảng Translation thiếu hoặc sai: en-US Unicode và en-US Latin-1.
        langs.extend([(0x0409, 0x04b0), (0x0409, 0x04e4)]);
        for (lang, cp) in langs {
            let key = wide(&format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\FileDescription"));
            let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut len = 0u32;
            if VerQueryValueW(data.as_ptr() as *const _, PCWSTR(key.as_ptr()), &mut p, &mut len).as_bool()
                && !p.is_null()
                && len > 0
            {
                let s = std::slice::from_raw_parts(p as *const u16, len as usize);
                let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
                let d = String::from_utf16_lossy(&s[..n]).trim().to_string();
                if !d.is_empty() {
                    return Some(d);
                }
            }
        }
        None
    }
}

thread_local! {
    /// Đường dẫn exe → tên app (đọc tài nguyên phiên bản là IO file; exe hiếm khi đổi trong phiên).
    static NAMES: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

fn app_name_of(path: &str) -> String {
    if let Some(n) = NAMES.with(|m| m.borrow().get(path).cloned()) {
        return n;
    }
    let name = file_description(path).unwrap_or_else(|| {
        let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
        match file.rfind('.') {
            Some(i) if i > 0 => file[..i].to_string(),
            _ => file.to_string(),
        }
    });
    NAMES.with(|m| m.borrow_mut().insert(path.to_string(), name.clone()));
    name
}

/// Danh tính app của cửa sổ. `None` khi cửa sổ đã mất hoặc không đọc được tiến trình (cửa sổ sống ngắn).
pub fn win_info(hwnd: HWND) -> Option<WinInfo> {
    // Property store là COM: luồng gọi (có thể là luồng phụ) cần apartment. Chỉ gỡ nếu mình khởi tạo.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let info = win_info_inner(hwnd);
    if com {
        unsafe { CoUninitialize() };
    }
    info
}

fn win_info_inner(hwnd: HWND) -> Option<WinInfo> {
    let real = app_process_window(hwnd);
    let exe = exe_of_window(real)?;
    let app_key = aumid_of(hwnd)
        .or_else(|| (real != hwnd).then(|| aumid_of(real)).flatten())
        .or_else(|| process_aumid(real))
        .unwrap_or_else(|| exe.clone());
    Some(WinInfo { wid: hwnd.0 as Wid, app_key, app_name: app_name_of(&exe), title: title_of(hwnd) })
}

/// Cửa sổ trong danh sách tương ứng cửa sổ đang được kích hoạt: chính nó, hoặc cửa sổ gốc sở hữu
/// (hộp thoại của app → cửa sổ chính); không thuộc danh sách → `None`.
fn listed_for_active(hwnd: HWND) -> Option<Wid> {
    if hwnd.is_invalid() {
        return None;
    }
    if listed(hwnd) {
        return Some(hwnd.0 as Wid);
    }
    let root = unsafe { GetAncestor(hwnd, GA_ROOTOWNER) };
    (root != hwnd && listed(root)).then(|| root.0 as Wid)
}

/// Cửa sổ trong danh sách đang ở foreground (gửi `Activated` sau `Seed`).
pub fn active_window() -> Option<Wid> {
    listed_for_active(unsafe { GetForegroundWindow() })
}

/// Cửa sổ đã báo `Created` (hoặc có trong `Seed`). Thuần, không cần cửa sổ thật.
#[derive(Debug, Default)]
pub struct Announced(std::collections::HashSet<Wid>);

impl Announced {
    /// `true` (cần báo `Created`) khi cửa sổ chuyển được mà chưa từng báo.
    pub fn admit(&mut self, wid: Wid, switchable: bool) -> bool {
        switchable && self.0.insert(wid)
    }
    pub fn contains(&self, wid: Wid) -> bool {
        self.0.contains(&wid)
    }
    pub fn forget(&mut self, wid: Wid) {
        self.0.remove(&wid);
    }
    pub fn reset(&mut self, wids: impl IntoIterator<Item = Wid>) {
        self.0 = wids.into_iter().collect();
    }
}

/// Nhận tin shell hook cho một cửa sổ của WindyPill; Drop → huỷ đăng ký.
pub struct WindowWatch {
    hwnd: HWND,
    msg: u32,
    announced: RefCell<Announced>,
}

impl WindowWatch {
    pub fn start(hwnd: HWND) -> Result<WindowWatch> {
        unsafe {
            let msg = RegisterWindowMessageW(w!("SHELLHOOK"));
            if msg == 0 {
                return Err(windows::core::Error::from_thread());
            }
            RegisterShellHookWindow(hwnd).ok()?;
            Ok(WindowWatch { hwnd, msg, announced: RefCell::new(Announced::default()) })
        }
    }

    /// Mã message `SHELLHOOK` mà cửa sổ nhận.
    pub fn shell_msg(&self) -> u32 {
        self.msg
    }

    /// Báo danh sách vừa dùng làm `Seed` để không báo `Created` lần nữa.
    pub fn seeded(&self, list: &[WinInfo]) {
        self.announced.borrow_mut().reset(list.iter().map(|i| i.wid));
    }

    /// `Created` cho cửa sổ chuyển được chưa từng báo (tạo ẩn / chưa tiêu đề rồi mới hiện).
    fn announce(&self, hwnd: HWND, out: &mut Vec<WinEvent>) {
        let wid = hwnd.0 as Wid;
        if hwnd.is_invalid() || self.announced.borrow().contains(wid) || !listed(hwnd) {
            return;
        }
        match win_info(hwnd) {
            Some(info) => {
                self.announced.borrow_mut().admit(wid, true);
                out.push(WinEvent::Created(info));
            }
            // Cửa sổ sống ngắn: chưa đánh dấu, lần sau thử lại.
            None => {}
        }
    }

    /// Đổi (wParam, lParam) của tin `SHELLHOOK` thành các sự kiện danh sách cửa sổ (theo thứ tự áp dụng).
    pub fn decode(&self, wparam: usize, lparam: isize) -> Vec<WinEvent> {
        let hwnd = HWND(lparam as *mut _);
        let wid = lparam as Wid;
        let mut out = Vec::new();
        match wparam as u32 {
            HSHELL_WINDOWCREATED => self.announce(hwnd, &mut out),
            HSHELL_WINDOWDESTROYED => {
                self.announced.borrow_mut().forget(wid);
                out.push(WinEvent::Destroyed(wid));
            }
            HSHELL_REDRAW => {
                if hwnd.is_invalid() {
                } else if self.announced.borrow().contains(wid) {
                    out.push(WinEvent::Renamed(wid, title_of(hwnd)));
                } else {
                    self.announce(hwnd, &mut out);
                }
            }
            HSHELL_WINDOWACTIVATED | HSHELL_RLACTIVATE => {
                let active = listed_for_active(hwnd);
                if let Some(a) = active {
                    self.announce(hwnd_of(a), &mut out);
                }
                out.push(WinEvent::Activated(active));
            }
            HSHELL_FLASH => out.push(WinEvent::Flash(wid)),
            _ => {}
        }
        out
    }
}
impl Drop for WindowWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = DeregisterShellHookWindow(self.hwnd);
        }
    }
}

fn alt_tap(up: bool) {
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VK_MENU, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() },
        },
    };
    let sent = unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
    if sent == 0 {
        log::line("switch_sendinput_failed");
    }
}

/// Đưa cửa sổ lên trước (cách chọn ở spike Task 1) hoặc thu nhỏ. Không bao giờ `ShowWindow` đồng bộ lên
/// cửa sổ app khác (app đích kẹt thì WindyPill kẹt theo). `true` khi lệnh có hiệu lực.
pub fn switch(cmd: SwitchCmd) -> bool {
    unsafe {
        match cmd {
            SwitchCmd::Minimize(wid) => ShowWindowAsync(hwnd_of(wid), SW_MINIMIZE).as_bool(),
            SwitchCmd::Activate(wid) => {
                let target = hwnd_of(wid);
                if IsIconic(target).as_bool() {
                    let _ = ShowWindowAsync(target, SW_RESTORE);
                }
                let _ = SetForegroundWindow(target);
                if GetForegroundWindow() == target {
                    return true;
                }
                // Khoá foreground: tiêm Alt rồi thử lại một lần.
                alt_tap(false);
                let _ = SetForegroundWindow(target);
                alt_tap(true);
                let ok = GetForegroundWindow() == target;
                if !ok {
                    log::line(&format!("switch_failed wid={wid:#x}"));
                }
                ok
            }
        }
    }
}

/// Xin cửa sổ đóng (`WM_CLOSE`; app tự hỏi lưu). Không chờ.
pub fn close_window(wid: Wid) -> bool {
    unsafe { PostMessageW(Some(hwnd_of(wid)), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}

fn is_exe_path(key: &str) -> bool {
    key.contains(":\\") || key.starts_with("\\\\")
}

/// Mở cửa sổ mới của app: AUMID → `IApplicationActivationManager::ActivateApplication`, hỏng thì
/// `shell:AppsFolder\<AUMID>` (AUMID của app desktop); đường dẫn exe → `ShellExecuteW`.
/// Gọi COM/shell, có thể chặn: chạy ở luồng phụ.
pub fn launch_new(app_key: &str) -> bool {
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let ok = if is_exe_path(app_key) {
            shell_open(app_key)
        } else {
            let id = wide(app_key);
            let activated = CoCreateInstance::<_, IApplicationActivationManager>(
                &ApplicationActivationManager,
                None,
                CLSCTX_LOCAL_SERVER,
            )
            .and_then(|m| m.ActivateApplication(PCWSTR(id.as_ptr()), PCWSTR::null(), AO_NONE))
            .is_ok();
            activated || shell_open(&format!("shell:AppsFolder\\{app_key}"))
        };
        if com {
            CoUninitialize();
        }
        if !ok {
            log::line("launch_new_failed");
        }
        ok
    }
}

fn shell_open(file: &str) -> bool {
    let f = wide(file);
    let r = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(f.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    r.0 as isize > 32
}

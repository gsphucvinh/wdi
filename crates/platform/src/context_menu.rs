//! Menu chuột phải của island (menu Win32 `TrackPopupMenuEx`, giao diện tối nếu uxtheme cho), mở Task Manager,
//! và theo dõi menu của app khay (khi nào menu đó đóng) để island không thu về vạch trong lúc nó mở.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};

use windows::core::{w, PCSTR, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetForegroundWindow, GetWindowLongPtrW, IsWindow, PostMessageW,
    SetForegroundWindow, SetWindowLongPtrW, TrackPopupMenuEx, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MENUPOPUPEND,
    EVENT_SYSTEM_MENUPOPUPSTART, GWL_EXSTYLE, MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING,
    SW_SHOWNORMAL, TPM_RETURNCMD, TPM_RIGHTBUTTON, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_NULL,
    WS_EX_NOACTIVATE,
};
use windypill_core::context_menu::{island_menu, MenuCmd, MenuEntry, MenuState};
use windypill_core::log;
use windypill_core::module::{GroupCmd, TileCmd};

use crate::custom_menu::{self, MenuItem};
use crate::session::{sleep_allowed, PowerCmd};
use crate::taskbar::window_pid;

thread_local! {
    static DARK_TRIED: Cell<bool> = const { Cell::new(false) };
}

/// Cho menu Win32 của tiến trình theo giao diện tối của hệ thống: `SetPreferredAppMode(AllowDark)` (uxtheme
/// ordinal 135, không tài liệu) rồi `FlushMenuThemes` (ordinal 136). Thiếu hàm thì menu sáng, không báo lỗi.
/// Cửa sổ chủ cũng được cho phép tối (`AllowDarkModeForWindow`, ordinal 133). Chỉ thử một lần (chủ luôn là cửa sổ
/// nhận chuột của island, sống suốt tiến trình).
fn allow_dark_menus(owner: HWND) {
    if DARK_TRIED.with(|t| t.replace(true)) {
        return;
    }
    unsafe {
        let Ok(ux) = LoadLibraryW(w!("uxtheme.dll")) else {
            log::line("menu_dark uxtheme_missing");
            return;
        };
        // Thư viện giữ nạp tới hết tiến trình (hàm của nó có thể được gọi lại về sau).
        let Some(set_mode) = GetProcAddress(ux, PCSTR(135usize as *const u8)) else {
            log::line("menu_dark set_preferred_app_mode_missing");
            return;
        };
        let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
        set_mode(1); // AllowDark
        if let Some(allow_window) = GetProcAddress(ux, PCSTR(133usize as *const u8)) {
            let allow_window: unsafe extern "system" fn(HWND, i32) -> i32 = std::mem::transmute(allow_window);
            allow_window(owner, 1);
        }
        if let Some(flush) = GetProcAddress(ux, PCSTR(136usize as *const u8)) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
        log::line("menu_dark allow");
    }
}

/// Hiện menu island tại toạ độ màn hình `x, y`, chủ là `owner` (cửa sổ nhận chuột của island); chờ tới khi menu
/// đóng (vòng lặp modal của Windows, message của các cửa sổ khác vẫn được xử lý) và trả lệnh đã chọn.
pub fn show_island_menu(owner: HWND, x: i32, y: i32, state: MenuState) -> Option<MenuCmd> {
    let items: Vec<Item> = island_menu(state)
        .into_iter()
        .map(|e| match e {
            MenuEntry::Separator => Item::Separator,
            MenuEntry::Item { cmd, enabled, checked } => Item::Text { id: cmd.id(), text: cmd.label().into(), enabled, checked },
        })
        .collect();
    let cmd = MenuCmd::from_id(popup(owner, x, y, &items));
    log::line(&format!("menu_closed cmd={cmd:?}"));
    cmd
}

/// Một mục của menu Win32 (id 0 dành cho "không chọn gì").
enum Item {
    Separator,
    Text { id: u32, text: Cow<'static, str>, enabled: bool, checked: bool },
}

fn item(id: u32, text: &'static str, enabled: bool) -> Item {
    Item::Text { id, text: text.into(), enabled, checked: false }
}

/// Menu chuột phải của ô trang Tiện ích. Mục nhóm nằm phẳng (một cú bấm): `groups` là tên các nhóm, `member` là
/// nhóm đang chứa ô.
pub fn show_tile_menu(owner: HWND, x: i32, y: i32, groups: &[String], member: Option<u8>) -> Option<TileCmd> {
    const GROUP_ID: u32 = 100;
    let mut items = vec![item(4, "Nhóm mới", true)];
    for (i, name) in groups.iter().enumerate() {
        if member != Some(i as u8) {
            // `&` trong menu Win32 là phím tắt: nhân đôi để hiện đúng tên.
            let text = format!("Chuyển vào: {}", name.replace('&', "&&"));
            items.push(Item::Text { id: GROUP_ID + i as u32, text: text.into(), enabled: true, checked: false });
        }
    }
    if member.is_some() {
        items.push(item(5, "Đưa ra ngoài", true));
    }
    items.extend([Item::Separator, item(1, "Bỏ ghim", true)]);
    let cmd = match popup(owner, x, y, &items) {
        1 => Some(TileCmd::Unpin),
        4 => Some(TileCmd::NewGroup),
        5 => Some(TileCmd::Ungroup),
        n if n >= GROUP_ID => Some(TileCmd::Group((n - GROUP_ID) as u8)),
        _ => None,
    };
    log::line(&format!("tile_menu_closed cmd={cmd:?}"));
    cmd
}

/// Menu chuột phải của folder: đổi tên, giải tán.
pub fn show_group_menu(owner: HWND, x: i32, y: i32) -> Option<GroupCmd> {
    let items = [item(1, "Đổi tên", true), item(2, "Giải tán nhóm", true)];
    let cmd = match popup(owner, x, y, &items) {
        1 => Some(GroupCmd::Rename),
        2 => Some(GroupCmd::Delete),
        _ => None,
    };
    log::line(&format!("group_menu_closed cmd={cmd:?}"));
    cmd
}

/// Menu chuột phải vùng trống của trang Tiện ích.
pub fn show_board_menu(owner: HWND, x: i32, y: i32) -> Option<GroupCmd> {
    let cmd = (popup(owner, x, y, &[item(1, "Nhóm mới", true)]) == 1).then_some(GroupCmd::New);
    log::line(&format!("board_menu_closed cmd={cmd:?}"));
    cmd
}

/// Lệnh của menu chuột phải trên icon app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMenuCmd {
    Activate,
    NewWindow,
    Minimize,
    CloseAll,
}

/// Menu chuột phải của icon app (cụm hàng 1, huy hiệu, lưới app).
pub fn show_app_menu(owner: HWND, x: i32, y: i32) -> Option<AppMenuCmd> {
    let items = [
        item(1, "Chuyển tới", true),
        item(2, "Mở cửa sổ mới", true),
        item(3, "Thu nhỏ", true),
        Item::Separator,
        item(4, "Đóng tất cả cửa sổ", true),
    ];
    let cmd = match popup(owner, x, y, &items) {
        1 => Some(AppMenuCmd::Activate),
        2 => Some(AppMenuCmd::NewWindow),
        3 => Some(AppMenuCmd::Minimize),
        4 => Some(AppMenuCmd::CloseAll),
        _ => None,
    };
    log::line(&format!("app_menu_closed cmd={cmd:?}"));
    cmd
}

/// Menu nguồn của footer ⏻. `Ngủ` xám khi máy không cho ngủ.
pub fn show_power_menu(owner: HWND, x: i32, y: i32) -> Option<PowerCmd> {
    let items = [
        item(1, "Khoá", true),
        item(2, "Ngủ", sleep_allowed()),
        item(3, "Đăng xuất", true),
        item(4, "Khởi động lại", true),
        item(5, "Tắt máy", true),
    ];
    let cmd = match popup(owner, x, y, &items) {
        1 => Some(PowerCmd::Lock),
        2 => Some(PowerCmd::Sleep),
        3 => Some(PowerCmd::SignOut),
        4 => Some(PowerCmd::Restart),
        5 => Some(PowerCmd::Shutdown),
        _ => None,
    };
    log::line(&format!("power_menu_closed cmd={cmd:?}"));
    cmd
}

/// Hiện menu Win32 tại toạ độ màn hình `x, y`, chủ là `owner`; chờ menu đóng, trả id đã chọn (0: không chọn).
fn popup(owner: HWND, x: i32, y: i32, items: &[Item]) -> u32 {
    allow_dark_menus(owner);
    unsafe {
        let menu = match CreatePopupMenu() {
            Ok(m) => m,
            Err(e) => {
                log::line(&format!("menu_create_failed {e}"));
                return 0;
            }
        };
        // Chuỗi UTF-16 phải sống tới khi `TrackPopupMenuEx` xong.
        let mut texts: Vec<Vec<u16>> = Vec::new();
        for e in items {
            let ok = match e {
                Item::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()),
                Item::Text { id, text, enabled, checked } => {
                    let mut flags: MENU_ITEM_FLAGS = MF_STRING;
                    if !*enabled {
                        flags |= MF_GRAYED;
                    }
                    if *checked {
                        flags |= MF_CHECKED;
                    }
                    texts.push(text.encode_utf16().chain(Some(0)).collect());
                    let text = texts.last().map_or(PCWSTR::null(), |t| PCWSTR(t.as_ptr()));
                    AppendMenuW(menu, flags, *id as usize, text)
                }
            };
            if let Err(e) = ok {
                log::line(&format!("menu_append_failed {e}"));
            }
        }

        // Menu chỉ tự đóng khi bấm ra ngoài nếu chủ của nó đang foreground. Island mang WS_EX_NOACTIVATE:
        // Windows từ chối thì tạm bỏ cờ rồi thử lại (như lúc island nhận phím), trả cờ sau khi menu đóng.
        let prev = GetForegroundWindow();
        let mut dropped = false;
        if prev != owner {
            let mut ok = SetForegroundWindow(owner).as_bool() && GetForegroundWindow() == owner;
            if !ok {
                let ex = GetWindowLongPtrW(owner, GWL_EXSTYLE);
                SetWindowLongPtrW(owner, GWL_EXSTYLE, ex & !(WS_EX_NOACTIVATE.0 as isize));
                dropped = true;
                ok = SetForegroundWindow(owner).as_bool() && GetForegroundWindow() == owner;
            }
            log::line(&format!("menu_foreground ok={ok} dropped_noactivate={dropped}"));
        }
        // Menu vẽ tay đồng bộ với viên thuốc; dựng đồ hoạ lỗi thì rơi về menu Win32.
        let custom: Vec<MenuItem> = items
            .iter()
            .map(|e| match e {
                Item::Separator => MenuItem::Separator,
                &Item::Text { id, ref text, enabled, checked } => MenuItem::Text { id, text: text.clone(), enabled, checked },
            })
            .collect();
        let picked_id = match custom_menu::run(owner, x, y, &custom) {
            Some(id) => id,
            None => {
                log::line("custom_menu_failed fallback_native");
                TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, owner, None).0 as u32
            }
        };
        // Win32 yêu cầu: để lần mở menu sau không bị đóng ngay.
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        if dropped {
            let ex = GetWindowLongPtrW(owner, GWL_EXSTYLE);
            SetWindowLongPtrW(owner, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
        }
        // Đóng bằng Esc hoặc chọn mục: island vẫn foreground — trả lại cửa sổ trước đó. Bấm ra ngoài thì
        // foreground đã sang cửa sổ được bấm, không động tới.
        if prev != owner && GetForegroundWindow() == owner && !prev.is_invalid() && IsWindow(Some(prev)).as_bool() {
            let _ = SetForegroundWindow(prev);
        }
        let _ = DestroyMenu(menu);
        picked_id
    }
}

/// Chạy Task Manager (ShellExecute: tự xin quyền nâng nếu cần).
pub fn open_task_manager() {
    unsafe {
        let r = ShellExecuteW(None, w!("open"), w!("taskmgr.exe"), PCWSTR::null(), None, SW_SHOWNORMAL);
        if r.0 as isize <= 32 {
            log::line(&format!("taskmgr_launch_failed code={}", r.0 as isize));
        }
    }
}

struct MenuWatchState {
    /// Lần theo dõi nào (Drop của watch cũ không xoá watch mới).
    gen: u64,
    pid: u32,
    /// Số menu popup của app đang mở (menu con tính riêng).
    depth: u32,
    on_end: Box<dyn FnMut()>,
}

thread_local! {
    static MENU_WATCH: RefCell<Option<MenuWatchState>> = const { RefCell::new(None) };
    static MENU_WATCH_GEN: Cell<u64> = const { Cell::new(0) };
}

/// Theo dõi menu của một app khay (tiến trình `pid`) sau khi chuyển click cho nó. `on_end` gọi (một lần) khi:
/// menu popup cuối cùng của app đóng, hoặc foreground chuyển sang cửa sổ của tiến trình khác.
/// Hook out-of-context chỉ sống trong lúc theo dõi (Drop gỡ); callback chạy trong vòng lặp message của luồng gọi.
pub struct TrayMenuWatch {
    hook: HWINEVENTHOOK,
    gen: u64,
}

unsafe extern "system" fn on_menu_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let fire = MENU_WATCH.with(|w| {
        let Ok(mut w) = w.try_borrow_mut() else { return false };
        let Some(st) = w.as_mut() else { return false };
        let same_app = !hwnd.is_invalid() && window_pid(hwnd) == st.pid;
        match event {
            EVENT_SYSTEM_MENUPOPUPSTART if same_app => {
                st.depth += 1;
                false
            }
            EVENT_SYSTEM_MENUPOPUPEND if same_app && st.depth > 0 => {
                st.depth -= 1;
                st.depth == 0
            }
            EVENT_SYSTEM_FOREGROUND => !hwnd.is_invalid() && !same_app,
            _ => false,
        }
    });
    if fire {
        // Lấy callback ra trước khi gọi: callback có thể bỏ (drop) chính watch này.
        let cb = MENU_WATCH.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.take()));
        if let Some(mut st) = cb {
            (st.on_end)();
        }
    }
}

/// Bắt đầu theo dõi (thay lần theo dõi trước, nếu còn). None nếu không đặt được hook.
pub fn watch_tray_menu(pid: u32, on_end: Box<dyn FnMut()>) -> Option<TrayMenuWatch> {
    let gen = MENU_WATCH_GEN.with(|g| {
        g.set(g.get() + 1);
        g.get()
    });
    MENU_WATCH.with(|w| *w.borrow_mut() = Some(MenuWatchState { gen, pid, depth: 0, on_end }));
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_MENUPOPUPEND,
            None,
            Some(on_menu_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if hook.is_invalid() {
        MENU_WATCH.with(|w| *w.borrow_mut() = None);
        None
    } else {
        Some(TrayMenuWatch { hook, gen })
    }
}

impl Drop for TrayMenuWatch {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.hook);
        }
        MENU_WATCH.with(|w| {
            if let Ok(mut w) = w.try_borrow_mut() {
                if w.as_ref().is_some_and(|s| s.gen == self.gen) {
                    *w = None;
                }
            }
        });
    }
}

/// Tiến trình sở hữu cửa sổ `hwnd` (0 nếu không đọc được).
pub fn owner_pid(hwnd: HWND) -> u32 {
    window_pid(hwnd)
}

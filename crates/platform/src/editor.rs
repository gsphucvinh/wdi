//! Cửa sổ soạn chữ cho Image to text và Text Transform: một cửa sổ nền tối, luôn nằm trên, ô RichEdit chữ thuần
//! (`msftedit.dll`, chỉ nạp khi mở lần đầu), hàng nút đổi kiểu chữ và `Copy tất cả`. Chạy trên vòng message của
//! luồng gọi. Không ghi chữ ra đĩa, không log nội dung.

use std::cell::Cell;

use windows::core::{w, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, GetMonitorInfoW, MonitorFromPoint, SelectObject,
    SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE,
    DT_VCENTER, FW_NORMAL, HFONT, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::Controls::RichEdit::{
    CFM_COLOR, CFM_FACE, CFM_SIZE, CHARFORMATW, CHARRANGE, EM_EXGETSEL, EM_EXLIMITTEXT, EM_EXSETSEL, EM_GETSELTEXT,
    EM_GETTEXTLENGTHEX, EM_SETBKGNDCOLOR, EM_SETCHARFORMAT, EM_SETEVENTMASK, EM_SETTEXTMODE, ENM_KEYEVENTS,
    ENM_MOUSEEVENTS, EN_MSGFILTER, GETTEXTLENGTHEX, GTL_NUMCHARS, GTL_PRECISE, MSFTEDIT_CLASS, MSGFILTER, SCF_ALL,
    TM_MULTILEVELUNDO, TM_PLAINTEXT,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, EM_EMPTYUNDOBUFFER, EM_REPLACESEL, ODS_SELECTED};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, GetClientRect,
    GetCursorPos, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, IsIconic, LoadCursorW, MoveWindow,
    PostMessageW, RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowPos, SetWindowTextW, ShowWindow,
    TrackPopupMenu, BS_OWNERDRAW, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN, HMENU, IDC_ARROW,
    MF_STRING, MINMAXINFO, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE, SW_SHOW, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_COPY, WM_CUT, WM_DESTROY, WM_DPICHANGED,
    WM_DRAWITEM, WM_GETMINMAXINFO, WM_KEYDOWN, WM_NOTIFY, WM_PASTE, WM_RBUTTONUP, WM_SETFOCUS, WM_SETFONT, WM_SIZE,
    WM_UNDO, WNDCLASSW, WS_CHILD, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
};
use windypill_core::editor_text::{recase, to_crlf};
use windypill_core::log;
use windypill_core::module::TextCase;

use crate::worker::guard_callback;

const CLASS: PCWSTR = w!("WindyPillEditor");
const BACK: COLORREF = COLORREF(0x0022_2020);
const BUTTON: COLORREF = COLORREF(0x003A_3737);
const BUTTON_DOWN: COLORREF = COLORREF(0x0054_5050);
const ACCENT: COLORREF = COLORREF(0x00B0_6A2D);
const TEXT: COLORREF = COLORREF(0x00EB_EBEB);
/// Cỡ mặc định và nhỏ nhất (DIP).
const SIZE: (i32, i32) = (560, 360);
const MIN_SIZE: (i32, i32) = (480, 220);
const PAD: i32 = 10;
const BUTTON_H: i32 = 30;
const COPY_ID: usize = 104;
const FIRST_ID: usize = 100;
/// (nhãn, rộng DIP); bốn nút đầu theo thứ tự `CASES`, nút cuối là `Copy tất cả`.
const LABELS: [(&str, i32); 5] = [("ABC", 60), ("abc", 60), ("Abc Abc", 80), ("Abc.", 60), ("Copy tất cả", 110)];
const CASES: [TextCase; 4] = [TextCase::Upper, TextCase::Lower, TextCase::Title, TextCase::Sentence];

#[derive(Clone, Copy)]
struct State {
    window: HWND,
    edit: HWND,
    buttons: [HWND; 5],
    font: HFONT,
}

thread_local! {
    static STATE: Cell<Option<State>> = const { Cell::new(None) };
}

fn state() -> Option<State> {
    STATE.with(Cell::get)
}

/// Mở (hoặc dùng lại) cửa sổ soạn chữ với tiêu đề và chữ mới, xoá lịch sử hoàn tác, đưa lên trước.
/// `false`: không tạo được cửa sổ.
pub fn show(title: &str, text: &str) -> bool {
    let st = match state() {
        Some(s) => s,
        None => match unsafe { create() } {
            Some(s) => s,
            None => {
                log::line("editor_create_failed");
                return false;
            }
        },
    };
    unsafe {
        let _ = SetWindowTextW(st.window, &HSTRING::from(title));
        let _ = SetWindowTextW(st.edit, &HSTRING::from(to_crlf(text).as_str()));
        format(st);
        SendMessageW(st.edit, EM_EMPTYUNDOBUFFER, None, None);
        select(0, 0);
        let _ = ShowWindow(st.window, if IsIconic(st.window).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(st.window);
        if GetForegroundWindow() != st.window {
            // Chữ OCR tới sau thao tác của người dùng: xin lại quyền foreground (như lớp phủ).
            crate::keyhook::tap_mask_key();
            let _ = SetForegroundWindow(st.window);
        }
        let _ = SetFocus(Some(st.edit));
    }
    true
}

/// Đóng và bỏ chữ (chưa mở thì không làm gì).
pub fn close() {
    if let Some(s) = state() {
        let _ = unsafe { DestroyWindow(s.window) };
    }
}

pub fn is_open() -> bool {
    state().is_some()
}

/// Toàn bộ chữ (xuống dòng `\r\n`); `None` khi không có cửa sổ.
pub fn text() -> Option<String> {
    let st = state()?;
    unsafe {
        // Độ dài báo trước có thể tính xuống dòng là một đơn vị: cấp gấp đôi.
        let mut buf = vec![0u16; GetWindowTextLengthW(st.edit).max(0) as usize * 2 + 2];
        let n = GetWindowTextW(st.edit, &mut buf).max(0) as usize;
        Some(String::from_utf16_lossy(&buf[..n]))
    }
}

/// Bôi đen `start..end` (đơn vị UTF-16 của RichEdit, xuống dòng tính một).
pub fn select(start: usize, end: usize) {
    if let Some(st) = state() {
        set_range(st.edit, CHARRANGE { cpMin: start as i32, cpMax: end as i32 });
    }
}

/// Đổi kiểu đoạn đang bôi đen (giữ bôi đen); không bôi thì đổi cả bài. Hoàn tác được bằng một bước.
pub fn apply(case: TextCase) {
    let Some(st) = state() else { return };
    let before = range(st.edit);
    let all = before.cpMin == before.cpMax;
    let target = if all { CHARRANGE { cpMin: 0, cpMax: length(st.edit) } } else { before };
    set_range(st.edit, target);
    let old = selected(st.edit);
    let new = recase(&old, case);
    if new != old {
        let wide = HSTRING::from(new.as_str());
        unsafe { SendMessageW(st.edit, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if all {
        set_range(st.edit, before);
    } else {
        let end = range(st.edit).cpMax;
        set_range(st.edit, CHARRANGE { cpMin: target.cpMin, cpMax: if new == old { target.cpMax } else { end } });
    }
}

pub fn undo() {
    if let Some(st) = state() {
        unsafe { SendMessageW(st.edit, WM_UNDO, None, None) };
    }
}

fn range(edit: HWND) -> CHARRANGE {
    let mut r = CHARRANGE::default();
    unsafe { SendMessageW(edit, EM_EXGETSEL, None, Some(LPARAM(&mut r as *mut _ as isize))) };
    r
}

fn set_range(edit: HWND, r: CHARRANGE) {
    unsafe { SendMessageW(edit, EM_EXSETSEL, None, Some(LPARAM(&r as *const _ as isize))) };
}

fn length(edit: HWND) -> i32 {
    let q = GETTEXTLENGTHEX { flags: GTL_NUMCHARS | GTL_PRECISE, codepage: 1200 };
    unsafe { SendMessageW(edit, EM_GETTEXTLENGTHEX, Some(WPARAM(&q as *const _ as usize)), None) }.0.max(0) as i32
}

fn selected(edit: HWND) -> String {
    let r = range(edit);
    let mut buf = vec![0u16; (r.cpMax - r.cpMin).max(0) as usize * 2 + 2];
    let n = unsafe { SendMessageW(edit, EM_GETSELTEXT, None, Some(LPARAM(buf.as_mut_ptr() as isize))) }.0.max(0) as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

fn scaled(dip: i32, dpi: u32) -> i32 {
    dip * dpi as i32 / 96
}

unsafe fn create() -> Option<State> {
    // Giữ DLL tới hết tiến trình; nạp lần hai chỉ tăng đếm tham chiếu.
    LoadLibraryW(w!("msftedit.dll")).ok()?;
    let instance: HINSTANCE = GetModuleHandleW(None).ok()?.into();
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: CLASS,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        hbrBackground: CreateSolidBrush(BACK),
        ..Default::default()
    };
    // Lần sau lớp đã đăng ký: lỗi bỏ qua.
    RegisterClassW(&class);

    let mut cursor = POINT::default();
    let _ = GetCursorPos(&mut cursor);
    let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return None;
    }
    let (mut dpi, mut dpi_y) = (96u32, 96u32);
    let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
    let work = info.rcWork;
    let w = scaled(SIZE.0, dpi).min(work.right - work.left);
    let h = scaled(SIZE.1, dpi).min(work.bottom - work.top);
    let window = CreateWindowExW(
        WS_EX_TOPMOST,
        CLASS,
        w!(""),
        WS_OVERLAPPEDWINDOW,
        work.left + (work.right - work.left - w) / 2,
        work.top + (work.bottom - work.top - h) / 2,
        w,
        h,
        None,
        None,
        Some(instance),
        None,
    )
    .ok()?;
    // Thanh tiêu đề tối (DWMWA_USE_IMMERSIVE_DARK_MODE, Windows 10 20H1+); bản cũ hơn bỏ qua.
    let dark = BOOL(1);
    let _ = DwmSetWindowAttribute(window, DWMWINDOWATTRIBUTE(20), &dark as *const _ as *const _, 4);

    let child = |class: PCWSTR, text: PCWSTR, style: u32, id: usize| {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            text,
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
            0,
            0,
            0,
            0,
            Some(window),
            Some(HMENU(id as *mut _)),
            Some(instance),
            None,
        )
        .ok()
    };
    let style = (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | ES_NOHIDESEL) as u32 | WS_VSCROLL.0;
    let Some(edit) = child(MSFTEDIT_CLASS, w!(""), style, 1) else {
        let _ = DestroyWindow(window);
        return None;
    };
    // Chữ thuần (dán / copy không mang định dạng), hoàn tác nhiều bước: chỉ đặt được khi ô còn rỗng.
    SendMessageW(edit, EM_SETTEXTMODE, Some(WPARAM((TM_PLAINTEXT.0 | TM_MULTILEVELUNDO.0) as usize)), None);
    SendMessageW(edit, EM_EXLIMITTEXT, None, Some(LPARAM(4_000_000)));
    SendMessageW(edit, EM_SETBKGNDCOLOR, None, Some(LPARAM(BACK.0 as isize)));
    SendMessageW(edit, EM_SETEVENTMASK, None, Some(LPARAM((ENM_KEYEVENTS | ENM_MOUSEEVENTS) as isize)));

    let mut buttons = [HWND::default(); 5];
    for (i, (label, _)) in LABELS.iter().enumerate() {
        let label = HSTRING::from(*label);
        let Some(b) = child(w!("BUTTON"), PCWSTR(label.as_ptr()), BS_OWNERDRAW as u32, FIRST_ID + i) else {
            let _ = DestroyWindow(window);
            return None;
        };
        buttons[i] = b;
    }
    let st = State { window, edit, buttons, font: make_font(GetDpiForWindow(window)) };
    STATE.with(|s| s.set(Some(st)));
    apply_font(st);
    layout(st);
    Some(st)
}

unsafe fn make_font(dpi: u32) -> HFONT {
    CreateFontW(
        -scaled(14, dpi),
        0,
        0,
        0,
        FW_NORMAL.0 as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        0,
        w!("Segoe UI"),
    )
}

unsafe fn apply_font(st: State) {
    for b in st.buttons {
        SendMessageW(b, WM_SETFONT, Some(WPARAM(st.font.0 as usize)), Some(LPARAM(1)));
    }
}

/// Phông và màu chữ của ô soạn (Segoe UI 11 pt). RichEdit tính điểm theo DPI hệ thống: bù theo DPI cửa sổ.
unsafe fn format(st: State) {
    let mut f = CHARFORMATW {
        cbSize: std::mem::size_of::<CHARFORMATW>() as u32,
        dwMask: CFM_COLOR | CFM_FACE | CFM_SIZE,
        yHeight: 220 * GetDpiForWindow(st.window) as i32 / GetDpiForSystem().max(1) as i32,
        crTextColor: TEXT,
        ..Default::default()
    };
    for (d, c) in f.szFaceName.iter_mut().zip("Segoe UI".encode_utf16()) {
        *d = c;
    }
    SendMessageW(st.edit, EM_SETCHARFORMAT, Some(WPARAM(SCF_ALL as usize)), Some(LPARAM(&f as *const _ as isize)));
}

unsafe fn layout(st: State) {
    let mut r = RECT::default();
    if GetClientRect(st.window, &mut r).is_err() {
        return;
    }
    let dpi = GetDpiForWindow(st.window);
    let (pad, bh) = (scaled(PAD, dpi), scaled(BUTTON_H, dpi));
    let row = r.bottom - pad - bh;
    let _ = MoveWindow(st.edit, pad, pad, (r.right - 2 * pad).max(0), (row - 2 * pad).max(0), true);
    let mut x = pad;
    for (i, b) in st.buttons.iter().enumerate() {
        let w = scaled(LABELS[i].1, dpi);
        // Nút cuối (`Copy tất cả`) sát mép phải.
        let left = if i == st.buttons.len() - 1 { r.right - pad - w } else { x };
        let _ = MoveWindow(*b, left, row, w, bh, true);
        x += w + scaled(6, dpi);
    }
}

unsafe fn draw_button(d: &DRAWITEMSTRUCT) {
    let down = d.itemState.0 & ODS_SELECTED.0 != 0;
    let color = match (d.CtlID as usize == COPY_ID, down) {
        (_, true) => BUTTON_DOWN,
        (true, false) => ACCENT,
        (false, false) => BUTTON,
    };
    let brush = CreateSolidBrush(color);
    FillRect(d.hDC, &d.rcItem, brush);
    let _ = DeleteObject(brush.into());
    let old = state().map(|s| SelectObject(d.hDC, HGDIOBJ(s.font.0)));
    SetBkMode(d.hDC, TRANSPARENT);
    SetTextColor(d.hDC, TEXT);
    let mut buf = [0u16; 32];
    let n = GetWindowTextW(d.hwndItem, &mut buf).max(0) as usize;
    let mut r = d.rcItem;
    DrawTextW(d.hDC, &mut buf[..n], &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    if let Some(old) = old {
        SelectObject(d.hDC, old);
    }
}

fn copy_all() {
    let Some(t) = text() else { return };
    let message = if crate::plain_text::set(&t) { "Đã copy" } else { "Không copy được" };
    crate::toast::show("WindyPill", message);
}

unsafe fn context_menu(st: State) {
    let Ok(menu) = CreatePopupMenu() else { return };
    for (id, label) in [(1usize, w!("Cắt")), (2, w!("Copy")), (3, w!("Dán")), (4, w!("Chọn tất cả"))] {
        let _ = AppendMenuW(menu, MF_STRING, id, label);
    }
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, st.window, None).0;
    let _ = DestroyMenu(menu);
    match cmd {
        1 => {
            SendMessageW(st.edit, WM_CUT, None, None);
        }
        2 => {
            SendMessageW(st.edit, WM_COPY, None, None);
        }
        3 => {
            SendMessageW(st.edit, WM_PASTE, None, None);
        }
        4 => set_range(st.edit, CHARRANGE { cpMin: 0, cpMax: -1 }),
        _ => {}
    }
}

unsafe fn handle(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Message lúc đang tạo cửa sổ (chưa có trạng thái) đi đường mặc định.
    let st = state().filter(|s| s.window == hwnd);
    match (msg, st) {
        (WM_SIZE, Some(s)) => layout(s),
        (WM_SETFOCUS, Some(s)) => {
            let _ = SetFocus(Some(s.edit));
        }
        (WM_GETMINMAXINFO, _) => {
            let dpi = GetDpiForWindow(hwnd);
            let info = &mut *(lparam.0 as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: scaled(MIN_SIZE.0, dpi), y: scaled(MIN_SIZE.1, dpi) };
        }
        (WM_DPICHANGED, Some(mut s)) => {
            let r = &*(lparam.0 as *const RECT);
            let _ = DeleteObject(s.font.into());
            s.font = make_font((wparam.0 & 0xFFFF) as u32);
            STATE.with(|c| c.set(Some(s)));
            apply_font(s);
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            format(s);
        }
        (WM_COMMAND, Some(s)) => {
            let id = wparam.0 & 0xFFFF;
            if id == COPY_ID {
                copy_all();
            } else if let Some(case) = id.checked_sub(FIRST_ID).and_then(|i| CASES.get(i)) {
                apply(*case);
            } else {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            let _ = SetFocus(Some(s.edit));
        }
        (WM_DRAWITEM, Some(_)) => {
            draw_button(&*(lparam.0 as *const DRAWITEMSTRUCT));
            return LRESULT(1);
        }
        (WM_NOTIFY, Some(s)) => {
            let header = &*(lparam.0 as *const windows::Win32::UI::Controls::NMHDR);
            if header.hwndFrom == s.edit && header.code == EN_MSGFILTER {
                // `MSGFILTER` đóng gói 4 byte: chép ra trước khi đọc.
                let f = std::ptr::read_unaligned(lparam.0 as *const MSGFILTER);
                let (m, key) = (f.msg, f.wParam);
                if m == WM_KEYDOWN && key.0 == VK_ESCAPE.0 as usize {
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    return LRESULT(1);
                }
                if m == WM_RBUTTONUP {
                    context_menu(s);
                    return LRESULT(1);
                }
            }
        }
        (WM_DESTROY, Some(s)) => {
            STATE.with(|c| c.set(None));
            let _ = DeleteObject(s.font.into());
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match guard_callback(|| unsafe { handle(hwnd, msg, wparam, lparam) }) {
        Some(r) => r,
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

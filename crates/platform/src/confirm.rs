//! Hộp thoại hỏi lại nền tối (hỏi trước khi thoát): hai nút, mặc định `Huỷ`. Chạy vòng message riêng trên luồng
//! gọi và chỉ trả về khi người dùng chọn. Esc, đóng cửa sổ, Enter khi chưa chuyển nút = `Huỷ`.

use std::cell::Cell;

use windows::core::{w, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, FrameRect, GetMonitorInfoW,
    MonitorFromPoint, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FW_NORMAL, HFONT, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos, GetForegroundWindow,
    GetMessageW, GetWindowTextW, IsWindow, LoadCursorW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
    ShowWindow, TranslateMessage, BS_OWNERDRAW, HMENU, IDC_ARROW, MSG, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_KEYDOWN, WM_PAINT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_TOPMOST, WS_POPUP,
    WS_SYSMENU, WS_VISIBLE,
};
use windypill_core::log;

use crate::worker::guard_callback;

const CLASS: PCWSTR = w!("WindyPillConfirm");
const BACK: COLORREF = COLORREF(0x0022_2020);
const BUTTON: COLORREF = COLORREF(0x003A_3737);
const BUTTON_DOWN: COLORREF = COLORREF(0x0054_5050);
const ACCENT: COLORREF = COLORREF(0x00B0_6A2D);
const TEXT: COLORREF = COLORREF(0x00EB_EBEB);
/// Vùng khách (DIP), lề, cỡ nút.
const SIZE: (i32, i32) = (360, 120);
const PAD: i32 = 16;
const BUTTON_SIZE: (i32, i32) = (96, 30);
const YES_ID: usize = 1;
const NO_ID: usize = 2;

thread_local! {
    static ANSWER: Cell<Option<bool>> = const { Cell::new(None) };
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static LOOK: Cell<(isize, u32)> = const { Cell::new((0, 96)) };
}

fn scaled(dip: i32, dpi: u32) -> i32 {
    dip * dpi as i32 / 96
}

/// Hỏi `body` với tiêu đề `title`; `true` chỉ khi người dùng chọn nút `yes`. Đang hỏi rồi, hoặc không tạo được cửa
/// sổ → `false`.
pub fn ask(title: &str, body: &str, yes: &str) -> bool {
    if OPEN.with(Cell::get) {
        return false;
    }
    OPEN.with(|o| o.set(true));
    let answer = unsafe { run(title, body, yes) };
    OPEN.with(|o| o.set(false));
    answer
}

unsafe fn run(title: &str, body: &str, yes: &str) -> bool {
    let Ok(module) = GetModuleHandleW(None) else { return false };
    let instance: HINSTANCE = module.into();
    let background = CreateSolidBrush(BACK);
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: CLASS,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        hbrBackground: background,
        ..Default::default()
    };
    // Lần sau lớp đã đăng ký: bỏ qua lỗi và giải phóng brush không dùng tới.
    if RegisterClassW(&class) == 0 {
        let _ = DeleteObject(background.into());
    }

    let mut cursor = POINT::default();
    let _ = GetCursorPos(&mut cursor);
    let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return false;
    }
    let (mut dpi, mut dpi_y) = (96u32, 96u32);
    let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
    let mut frame = RECT { left: 0, top: 0, right: scaled(SIZE.0, dpi), bottom: scaled(SIZE.1, dpi) };
    let _ = AdjustWindowRectExForDpi(&mut frame, style, false, WS_EX_TOPMOST, dpi);
    let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
    let work = info.rcWork;
    let created = CreateWindowExW(
        WS_EX_TOPMOST,
        CLASS,
        &HSTRING::from(title),
        style,
        work.left + (work.right - work.left - w) / 2,
        work.top + (work.bottom - work.top - h) / 2,
        w,
        h,
        None,
        None,
        Some(instance),
        None,
    );
    let hwnd = match created {
        Ok(h) => h,
        Err(e) => {
            log::line(&format!("confirm_create_failed {e}"));
            return false;
        }
    };
    let dark = BOOL(1);
    let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(20), &dark as *const _ as *const _, 4);
    let font = make_font(dpi);
    LOOK.with(|l| l.set((font.0 as isize, dpi)));
    ANSWER.with(|a| a.set(None));

    let (bw, bh, pad) = (scaled(BUTTON_SIZE.0, dpi), scaled(BUTTON_SIZE.1, dpi), scaled(PAD, dpi));
    let top = scaled(SIZE.1, dpi) - pad - bh;
    let button = |label: &str, id: usize, left: i32| {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            &HSTRING::from(label),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_OWNERDRAW as u32),
            left,
            top,
            bw,
            bh,
            Some(hwnd),
            Some(HMENU(id as *mut _)),
            Some(instance),
            None,
        )
        .ok()
    };
    let right = scaled(SIZE.0, dpi) - pad;
    let (Some(yes_button), Some(no_button)) = (button(yes, YES_ID, right - 2 * bw - scaled(8, dpi)), button("Huỷ", NO_ID, right - bw))
    else {
        let _ = DestroyWindow(hwnd);
        let _ = DeleteObject(font.into());
        return false;
    };
    BODY.with_borrow_mut(|b| *b = body.encode_utf16().collect());

    let previous = GetForegroundWindow();
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    if GetForegroundWindow() != hwnd {
        crate::keyhook::tap_mask_key();
        let _ = SetForegroundWindow(hwnd);
    }
    let _ = SetFocus(Some(no_button));

    // Nút nào đang chọn: giữ riêng vì cửa sổ không lấy được foreground thì `GetFocus` trống.
    let mut on_yes = false;
    let mut msg = MSG::default();
    let answer = loop {
        if let Some(a) = ANSWER.with(Cell::get) {
            break a;
        }
        let got = GetMessageW(&mut msg, None, 0, 0).0;
        if got <= 0 {
            // WM_QUIT: trả lại cho vòng lặp chính.
            if got == 0 {
                PostQuitMessage(msg.wParam.0 as i32);
            }
            break false;
        }
        if msg.message == WM_KEYDOWN && (msg.hwnd == hwnd || msg.hwnd == yes_button || msg.hwnd == no_button) {
            let key = msg.wParam.0 as u16;
            if key == VK_ESCAPE.0 {
                break false;
            }
            if key == VK_RETURN.0 {
                break on_yes;
            }
            if key == VK_TAB.0 || key == VK_LEFT.0 || key == VK_RIGHT.0 {
                on_yes = !on_yes;
                let _ = SetFocus(Some(if on_yes { yes_button } else { no_button }));
                continue;
            }
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
        let focus = GetFocus();
        if focus == yes_button || focus == no_button {
            on_yes = focus == yes_button;
        }
    };
    if GetForegroundWindow() == hwnd && !previous.is_invalid() && IsWindow(Some(previous)).as_bool() {
        let _ = SetForegroundWindow(previous);
    }
    let _ = DestroyWindow(hwnd);
    let _ = DeleteObject(font.into());
    answer
}

thread_local! {
    static BODY: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) };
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

unsafe fn draw_button(d: &DRAWITEMSTRUCT) {
    let color = match (d.itemState.0 & ODS_SELECTED.0 != 0, d.CtlID as usize == NO_ID) {
        (true, _) => BUTTON_DOWN,
        (false, true) => ACCENT,
        (false, false) => BUTTON,
    };
    let brush = CreateSolidBrush(color);
    FillRect(d.hDC, &d.rcItem, brush);
    let _ = DeleteObject(brush.into());
    if d.itemState.0 & ODS_FOCUS.0 != 0 {
        let ring = CreateSolidBrush(TEXT);
        FrameRect(d.hDC, &d.rcItem, ring);
        let _ = DeleteObject(ring.into());
    }
    let font = HGDIOBJ(LOOK.with(Cell::get).0 as *mut _);
    let old = SelectObject(d.hDC, font);
    SetBkMode(d.hDC, TRANSPARENT);
    SetTextColor(d.hDC, TEXT);
    let mut buf = [0u16; 32];
    let n = GetWindowTextW(d.hwndItem, &mut buf).max(0) as usize;
    let mut r = d.rcItem;
    DrawTextW(d.hDC, &mut buf[..n], &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(d.hDC, old);
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let (font, dpi) = LOOK.with(Cell::get);
    let old = SelectObject(dc, HGDIOBJ(font as *mut _));
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, TEXT);
    let mut r = RECT::default();
    let _ = GetClientRect(hwnd, &mut r);
    let pad = scaled(PAD, dpi);
    let mut area = RECT { left: pad, top: pad, right: r.right - pad, bottom: r.bottom - 2 * pad - scaled(BUTTON_SIZE.1, dpi) };
    BODY.with_borrow(|b| {
        let mut text = b.clone();
        DrawTextW(dc, &mut text, &mut area, DT_LEFT | DT_WORDBREAK);
    });
    SelectObject(dc, old);
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn handle(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_CLOSE => ANSWER.with(|a| a.set(Some(false))),
        WM_COMMAND => match wparam.0 & 0xFFFF {
            YES_ID => ANSWER.with(|a| a.set(Some(true))),
            NO_ID => ANSWER.with(|a| a.set(Some(false))),
            _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
        },
        WM_DRAWITEM => {
            draw_button(&*(lparam.0 as *const DRAWITEMSTRUCT));
            return LRESULT(1);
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

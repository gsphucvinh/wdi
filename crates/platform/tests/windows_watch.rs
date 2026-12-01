use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, ShowWindow, SW_SHOWNOACTIVATE, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_OVERLAPPEDWINDOW,
};
use windypill_platform::windows_watch::{enum_switchable, is_switchable, switch_flags, SwitchFlags};

const NORMAL: SwitchFlags = SwitchFlags {
    visible: true,
    has_title: true,
    tool_window: false,
    app_window: false,
    has_owner: false,
    cloaked: false,
};

#[test]
fn switchable_rules() {
    let cases = [
        (NORMAL, true),
        (SwitchFlags { tool_window: true, ..NORMAL }, false),
        (SwitchFlags { has_owner: true, ..NORMAL }, false),
        (SwitchFlags { has_owner: true, app_window: true, ..NORMAL }, true),
        (SwitchFlags { cloaked: true, ..NORMAL }, false),
        (SwitchFlags { has_title: false, ..NORMAL }, false),
        (SwitchFlags { visible: false, ..NORMAL }, false),
    ];
    for (flags, want) in cases {
        assert_eq!(is_switchable(flags), want, "{flags:?}");
    }
}

#[test]
fn enum_excludes_own_process() {
    unsafe extern "system" fn wndproc(
        h: HWND,
        m: u32,
        w: windows::Win32::Foundation::WPARAM,
        l: windows::Win32::Foundation::LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        DefWindowProcW(h, m, w, l)
    }
    unsafe {
        let inst = GetModuleHandleW(None).unwrap();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            lpszClassName: w!("WindyPillWindowsWatchTest"),
            ..Default::default()
        };
        RegisterClassW(&wc);
        // Cửa sổ gốc, có tiêu đề, hiện (ngoài màn hình): theo cờ thì "chuyển được", chỉ bị loại vì là của mình.
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE,
            w!("WindyPillWindowsWatchTest"),
            w!("WindyPill windows_watch test"),
            WS_OVERLAPPEDWINDOW,
            -20000,
            -20000,
            100,
            100,
            None,
            None,
            Some(inst.into()),
            None,
        )
        .unwrap();
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let flags = switch_flags(hwnd);
        assert!(flags.visible && flags.has_title && !flags.has_owner && !flags.tool_window, "{flags:?}");
        let list = enum_switchable();
        let _ = DestroyWindow(hwnd);
        assert!(list.iter().all(|i| i.wid != hwnd.0 as isize));
    }
}

#[test]
#[ignore] // in danh sách thật để đối chiếu tay với Alt+Tab
fn prints_switchable_windows() {
    for i in enum_switchable() {
        println!("{:#x} | {} | {} | {}", i.wid, i.app_name, i.app_key, i.title);
    }
    println!("active={:?}", windypill_platform::windows_watch::active_window());
}
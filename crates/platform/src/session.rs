//! Lệnh nguồn từ footer ⏻ (khoá, ngủ, đăng xuất, khởi động lại, tắt máy) và ⊞ Start (gửi phím Win).

use windows::core::{w, Error, Result};
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, GetTokenInformation, LookupPrivilegeValueW, TokenStatistics, TOKEN_STATISTICS, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Power::{IsPwrSuspendAllowed, SetSuspendState};
use windows::Win32::System::Shutdown::{
    AbortSystemShutdownW, ExitWindowsEx, InitiateSystemShutdownExW, LockWorkStation, EWX_LOGOFF, EWX_POWEROFF, EWX_REBOOT, EXIT_WINDOWS_FLAGS,
    SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_OTHER, SHTDN_REASON_MINOR_OTHER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_LWIN, VK_SPACE,
};
use windypill_core::log;

/// Lệnh của menu nguồn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerCmd {
    Lock,
    Sleep,
    SignOut,
    Restart,
    Shutdown,
}

/// Máy cho ngủ không (menu làm xám `Ngủ` nếu không).
pub fn sleep_allowed() -> bool {
    unsafe { IsPwrSuspendAllowed() }
}

/// Mã phiên đăng nhập hiện tại (LUID của token): đổi sau khi đăng xuất hoặc tắt máy. 0 = không đọc được.
pub fn logon_id() -> u64 {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return 0;
        }
        let mut stats = TOKEN_STATISTICS::default();
        let size = std::mem::size_of::<TOKEN_STATISTICS>() as u32;
        let mut used = 0;
        let read = GetTokenInformation(token, TokenStatistics, Some(&mut stats as *mut _ as *mut _), size, &mut used);
        let _ = CloseHandle(token);
        match read {
            Ok(()) => (stats.AuthenticationId.HighPart as u64) << 32 | u64::from(stats.AuthenticationId.LowPart),
            Err(_) => 0,
        }
    }
}

/// Bật `SeShutdownPrivilege` cho tiến trình (cần cho khởi động lại / tắt máy).
fn enable_shutdown_privilege() -> Result<()> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token)?;
        let mut luid = LUID::default();
        let r = LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut luid).and_then(|()| {
            let mut tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            tp.Privileges[0].Luid = luid;
            tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None)?;
            // AdjustTokenPrivileges thành công cả khi không gán được (ERROR_NOT_ALL_ASSIGNED ở GetLastError).
            let last = Error::from_thread();
            if last.code().is_err() {
                return Err(last);
            }
            Ok(())
        });
        let _ = CloseHandle(token);
        r
    }
}

fn exit_windows(flags: EXIT_WINDOWS_FLAGS) -> Result<()> {
    enable_shutdown_privilege()?;
    unsafe {
        ExitWindowsEx(flags, SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_MINOR_OTHER | SHTDN_REASON_FLAG_PLANNED)
    }
}

/// Chạy lệnh nguồn. Không ép (`EWX_FORCE`): app còn tài liệu chưa lưu vẫn được hỏi.
pub fn run_power(cmd: PowerCmd) -> Result<()> {
    log::line(&format!("power_cmd {cmd:?}"));
    let r = match cmd {
        PowerCmd::Lock => unsafe { LockWorkStation() },
        PowerCmd::Sleep => {
            if unsafe { SetSuspendState(false, false, false) } {
                Ok(())
            } else {
                Err(Error::from_thread())
            }
        }
        PowerCmd::SignOut => exit_windows(EWX_LOGOFF),
        PowerCmd::Restart => exit_windows(EWX_REBOOT),
        PowerCmd::Shutdown => exit_windows(EWX_POWEROFF),
    };
    if let Err(e) = &r {
        log::line(&format!("power_cmd_failed {cmd:?} {e}"));
    }
    r
}

/// Nhờ Windows tắt máy sau `secs` giây; lịch do Windows giữ nên WindyPill thoát vẫn tắt. Không ép đóng app (khác
/// `shutdown /s /t`, lệnh đó ép đóng): app còn tài liệu chưa lưu vẫn được hỏi. Đã có lịch khác → lỗi 1190.
pub fn schedule_shutdown(secs: u32) -> Result<()> {
    enable_shutdown_privilege()?;
    unsafe {
        InitiateSystemShutdownExW(
            None,
            w!("WindyPill: hẹn tắt máy"),
            secs,
            false,
            false,
            SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_MINOR_OTHER | SHTDN_REASON_FLAG_PLANNED,
        )
    }
}

/// Huỷ lịch tắt đang chờ.
pub fn cancel_shutdown() -> Result<()> {
    enable_shutdown_privilege()?;
    unsafe { AbortSystemShutdownW(None) }
}

fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } },
    }
}

/// Chuyển ngôn ngữ bàn phím: Win+Space (Windows chuyển sang bộ gõ kế tiếp).
pub fn switch_language() {
    let inputs = [
        key(VK_LWIN, KEYBD_EVENT_FLAGS(0)),
        key(VK_SPACE, KEYBD_EVENT_FLAGS(0)),
        key(VK_SPACE, KEYEVENTF_KEYUP),
        key(VK_LWIN, KEYEVENTF_KEYUP),
    ];
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log::line(&format!("switch_language_sendinput sent={sent}"));
    }
}

/// Mở Start của Windows: phím Win xuống rồi lên.
pub fn open_start() {
    let inputs = [key(VK_LWIN, KEYBD_EVENT_FLAGS(0)), key(VK_LWIN, KEYEVENTF_KEYUP)];
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log::line(&format!("open_start_sendinput sent={sent}"));
    }
}

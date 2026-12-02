//! Thông báo Windows (toast trong trung tâm thông báo) qua `UserNotificationListener`: đọc và xoá. Chặn (WinRT
//! `.get()`): chỉ gọi ở luồng phụ (`run_in_background`). Không cần package identity trên máy đã cấp quyền Thông báo
//! (Settings › Quyền riêng tư › Thông báo); chưa cấp thì `read` trả `None` và trang hiện hướng dẫn.

use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windypill_core::log;
use windypill_core::panel::dashboard::{Notif, NOTIF_MAX};

/// Giờ:phút của thông báo (cục bộ), hoặc ngày/tháng nếu không phải hôm nay.
fn format_time(universal_100ns: i64) -> String {
    // `DateTime::UniversalTime` đếm 100 ns từ 1601-01-01 UTC: đúng định dạng FILETIME.
    let ft = FILETIME { dwLowDateTime: universal_100ns as u32, dwHighDateTime: (universal_100ns >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return String::new();
        }
        let now = GetLocalTime();
        if (now.wYear, now.wMonth, now.wDay) == (local.wYear, local.wMonth, local.wDay) {
            format!("{:02}:{:02}", local.wHour, local.wMinute)
        } else {
            format!("{:02}/{:02}", local.wDay, local.wMonth)
        }
    }
}

fn read_inner() -> windows::core::Result<Option<Vec<Notif>>> {
    let listener = UserNotificationListener::Current()?;
    let mut status = listener.GetAccessStatus()?;
    if status == UserNotificationListenerAccessStatus::Unspecified {
        status = listener.RequestAccessAsync()?.join()?;
    }
    if status != UserNotificationListenerAccessStatus::Allowed {
        log::line(&format!("notifications_access status={}", status.0));
        return Ok(None);
    }
    let list = listener.GetNotificationsAsync(NotificationKinds::Toast)?.join()?;
    let generic = KnownNotificationBindings::ToastGeneric()?;
    let mut out = Vec::new();
    for n in list {
        let Ok(id) = n.Id() else { continue };
        let app = n.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
        let aumid = n.AppInfo().and_then(|a| a.AppUserModelId()).map(|s| s.to_string()).unwrap_or_default();
        let time = n.CreationTime().map(|t| t.UniversalTime).unwrap_or(0);
        let mut texts: Vec<String> = Vec::new();
        if let Ok(binding) = n.Notification().and_then(|x| x.Visual()).and_then(|v| v.GetBinding(&generic)) {
            if let Ok(elems) = binding.GetTextElements() {
                for e in elems {
                    if let Ok(t) = e.Text() {
                        texts.push(t.to_string());
                    }
                }
            }
        }
        let title = if texts.is_empty() { String::new() } else { texts.remove(0) };
        out.push((time, Notif { id, app, title, body: texts.join(" "), aumid, time: format_time(time) }));
    }
    // Mới nhất trước.
    out.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(Some(out.into_iter().map(|(_, n)| n).take(NOTIF_MAX).collect()))
}

const FAKE_BASE: u32 = 0xF000_0000;

/// Id thông báo giả đã bị xoá (để lần đọc sau không sinh lại).
static FAKE_GONE: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// Danh sách thông báo (mới nhất trước); `None` = Windows không cho đọc / lỗi.
pub fn read() -> Option<Vec<Notif>> {
    // Thử tay: `WINDYPILL_FAKE_NOTIFS=N` trả N thông báo giả (id >= FAKE_BASE, xoá không gọi Windows).
    if let Some(n) = std::env::var("WINDYPILL_FAKE_NOTIFS").ok().and_then(|v| v.parse::<u32>().ok()) {
        let gone = FAKE_GONE.lock().map(|g| g.clone()).unwrap_or_default();
        return Some(
            (0..n)
                .filter(|i| !gone.contains(&(FAKE_BASE + i)))
                .map(|i| Notif {
                    id: FAKE_BASE + i,
                    app: ["Zalo", "Outlook", "Teams", "Windows"][(i % 4) as usize].to_owned(),
                    title: format!("Thông báo thử số {}", i + 1),
                    body: "Nội dung thử để kiểm tra cuộn, xoá và lật trang".to_owned(),
                    aumid: String::new(),
                    time: format!("{:02}:{:02}", 9 + i / 60, i % 60),
                })
                .collect(),
        );
    }
    match read_inner() {
        Ok(r) => r,
        Err(e) => {
            log::line(&format!("notifications_read_failed {e}"));
            None
        }
    }
}

/// Xoá thông báo `id` khỏi trung tâm thông báo (lỗi chỉ log).
pub fn dismiss(id: u32) {
    if id >= FAKE_BASE {
        if let Ok(mut g) = FAKE_GONE.lock() {
            g.push(id);
        }
        return;
    }
    let r = UserNotificationListener::Current().and_then(|l| l.RemoveNotification(id));
    if let Err(e) = r {
        log::line(&format!("notification_dismiss_failed {e}"));
    }
}

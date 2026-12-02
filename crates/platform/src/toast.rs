//! Toast Windows cho việc của chính WindyPill (hết giờ Hẹn giờ). Chạy ở luồng riêng, chỉ khi có sự kiện.
//! App không đóng gói nên cần AUMID đăng ký ở `HKCU\Software\Classes\AppUserModelId\<id>` (chỉ tên hiển thị).

use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windypill_core::log;

use crate::settings::{write_values_at, RegValue};

const AUMID: &str = "WindyPill.App";

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn show_inner(title: &str, body: &str) -> windows::core::Result<()> {
    let _ = write_values_at(
        &format!("Software\\Classes\\AppUserModelId\\{AUMID}"),
        &[("DisplayName", RegValue::Str("WindyPill".into()))],
    );
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title),
        escape(body)
    )))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&toast)
}

/// Hiện toast; lỗi chỉ ghi log (vẫn còn tiếng bíp).
pub fn show(title: &str, body: &str) {
    let (t, b) = (title.to_string(), body.to_string());
    std::thread::spawn(move || {
        if let Err(e) = show_inner(&t, &b) {
            log::line(&format!("toast_failed {e}"));
        }
    });
}

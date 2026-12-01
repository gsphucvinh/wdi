//! Mức kết nối của Wi-Fi (Ruling C5): đã nối mà có Internet không, theo Windows (NCSI) qua WinRT
//! `Windows.Networking.Connectivity`. Không poll: đọc một lần khi cần (mở bảng, island giãn, sau khi nối) và theo
//! dõi `NetworkStatusChanged` chỉ khi bảng Wi-Fi mở (`NetWatch`, Drop huỷ đăng ký).
//! `wifi_internet` gọi WinRT đồng bộ: chạy ở luồng phụ (`run_in_background`, COM MTA).

use windows::core::Result;
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler};
use windypill_core::log;

use crate::worker::guard_callback;

/// Mức của mọi profile Wi-Fi (WLAN) đang nối → có Internet không. `None`: không có Wi-Fi nào đang nối (hoặc đọc
/// lỗi). Mức cao nhất thắng; `ConstrainedInternetAccess` (cổng đăng nhập) tính là không có Internet.
pub fn wifi_internet() -> Option<bool> {
    let read = || -> Result<Option<NetworkConnectivityLevel>> {
        let mut best: Option<NetworkConnectivityLevel> = None;
        for p in NetworkInformation::GetConnectionProfiles()? {
            if !p.IsWlanConnectionProfile().unwrap_or(false) {
                continue;
            }
            let level = p.GetNetworkConnectivityLevel()?;
            if level != NetworkConnectivityLevel::None && best.is_none_or(|b| level.0 > b.0) {
                best = Some(level);
            }
        }
        Ok(best)
    };
    match read() {
        Ok(level) => level.map(|l| l == NetworkConnectivityLevel::InternetAccess),
        Err(e) => {
            log::line(&format!("net_level_failed {:#x}", e.code().0));
            None
        }
    }
}

/// Đăng ký `NetworkStatusChanged` (mạng đổi, mức kết nối đổi). `on` chạy ở luồng hệ thống (thường chỉ `post_to`).
pub struct NetWatch {
    token: i64,
}

pub fn watch(on: Box<dyn Fn() + Send + Sync>) -> Result<NetWatch> {
    let handler = NetworkStatusChangedEventHandler::new(move |_| {
        if guard_callback(|| on()).is_none() {
            log::line("net_callback_panicked");
        }
        Ok(())
    });
    let token = NetworkInformation::NetworkStatusChanged(&handler)?;
    Ok(NetWatch { token })
}

impl Drop for NetWatch {
    fn drop(&mut self) {
        if let Err(e) = NetworkInformation::RemoveNetworkStatusChanged(self.token) {
            log::line(&format!("net_unwatch_failed {:#x}", e.code().0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chỉ đọc. Chạy tay: `cargo test -p windypill-platform net -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn read_level() {
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) }
            .ok()
            .unwrap();
        let t = std::time::Instant::now();
        println!("wifi_internet={:?} in {} ms", wifi_internet(), t.elapsed().as_millis());
        let w = watch(Box::new(|| println!("changed"))).unwrap();
        drop(w);
    }
}

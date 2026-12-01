//! Radio Wi-Fi / Bluetooth (`Windows.Devices.Radios`): đọc và bật/tắt như nút trong Action Center.
//! Mọi hàm chặn (`.join()` trên thao tác WinRT): chỉ gọi ở luồng phụ (`run_in_background`, COM MTA).

use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{Error, Result, HRESULT};
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind as WinRadioKind, RadioState};
use windypill_core::log;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioKind {
    Wifi,
    Bluetooth,
}

impl RadioKind {
    fn win(self) -> WinRadioKind {
        match self {
            RadioKind::Wifi => WinRadioKind::WiFi,
            RadioKind::Bluetooth => WinRadioKind::Bluetooth,
        }
    }
}

/// `E_ACCESSDENIED`: Windows không cho đổi radio.
const E_ACCESSDENIED: HRESULT = HRESULT(0x8007_0005_u32 as i32);
/// `HRESULT_FROM_WIN32(ERROR_NOT_FOUND)`: không có radio loại đó.
const E_NOT_FOUND: HRESULT = HRESULT(0x8007_0490_u32 as i32);

/// Đã xin quyền thành công trong tiến trình này.
static ACCESS: AtomicBool = AtomicBool::new(false);

fn find(k: RadioKind) -> Result<Option<Radio>> {
    let radios = Radio::GetRadiosAsync()?.join()?;
    for i in 0..radios.Size()? {
        let r = radios.GetAt(i)?;
        if r.Kind()? == k.win() {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

/// Radio `k` đang bật? `None` = không có radio loại đó hoặc không đọc được. Tắt cứng / chế độ máy bay
/// (`Disabled`) tính là tắt.
pub fn radio_state(k: RadioKind) -> Option<bool> {
    match find(k) {
        Ok(Some(r)) => match r.State() {
            Ok(s) => Some(s == RadioState::On),
            Err(e) => {
                log::line(&format!("radio_state_failed {k:?} {e}"));
                None
            }
        },
        Ok(None) => None,
        Err(e) => {
            log::line(&format!("radio_list_failed {k:?} {e}"));
            None
        }
    }
}

/// Bật/tắt radio `k`. Xin quyền (`RequestAccessAsync`) trước lần đầu trong tiến trình.
pub fn set_radio(k: RadioKind, on: bool) -> Result<()> {
    if !ACCESS.load(Ordering::Acquire) {
        let access = Radio::RequestAccessAsync()?.join()?;
        if access != RadioAccessStatus::Allowed {
            return Err(Error::new(E_ACCESSDENIED, format!("radio access {}", access.0)));
        }
        ACCESS.store(true, Ordering::Release);
    }
    let r = find(k)?.ok_or_else(|| Error::new(E_NOT_FOUND, "no radio"))?;
    let state = if on { RadioState::On } else { RadioState::Off };
    let res = r.SetStateAsync(state)?.join()?;
    if res != RadioAccessStatus::Allowed {
        return Err(Error::new(E_ACCESSDENIED, format!("radio set {}", res.0)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chỉ đọc (không đổi radio). Chạy tay: `cargo test -p windypill-platform radios -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn read_radio_states() {
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) }
            .ok()
            .unwrap();
        for k in [RadioKind::Wifi, RadioKind::Bluetooth] {
            let t = std::time::Instant::now();
            let s = radio_state(k);
            println!("{k:?} = {s:?} in {} ms", t.elapsed().as_millis());
        }
    }
}

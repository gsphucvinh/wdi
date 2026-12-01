//! Lưu bền auto-hide gốc của người dùng ở `HKCU\Software\WindyPill`
//! (`OriginalAutoHide`, `Dirty`: DWORD 0/1), để bị kill hay tắt máy vẫn trả lại được.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegFlushKey, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
    REG_DWORD, REG_OPTION_NON_VOLATILE, RRF_RT_REG_DWORD,
};
use windypill_core::taskbar_guard::StateStore;

pub(crate) const KEY: PCWSTR = w!("Software\\WindyPill");
const ORIGINAL: PCWSTR = w!("OriginalAutoHide");
const DIRTY: PCWSTR = w!("Dirty");

pub struct RegistryStateStore;

pub(crate) fn read_dword(name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    (r == ERROR_SUCCESS).then_some(value)
}

/// Ghi các giá trị theo thứ tự rồi flush (tắt máy ngay sau đó vẫn còn trên đĩa).
/// Dừng ở giá trị đầu tiên ghi lỗi (Dirty không được ghi nếu giá trị gốc chưa ghi được).
pub(crate) fn write_dwords(values: &[(PCWSTR, u32)]) -> Result<(), String> {
    unsafe {
        let mut key = HKEY::default();
        let r = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            KEY,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if r != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyExW HKCU\\Software\\WindyPill error {}", r.0));
        }
        let mut result = Ok(());
        for &(name, v) in values {
            let r = RegSetValueExW(key, name, None, REG_DWORD, Some(&v.to_le_bytes()));
            if r != ERROR_SUCCESS {
                result = Err(format!("RegSetValueExW {} error {}", name.to_string().unwrap_or_default(), r.0));
                break;
            }
        }
        if result.is_ok() {
            let r = RegFlushKey(key);
            if r != ERROR_SUCCESS {
                result = Err(format!("RegFlushKey error {}", r.0));
            }
        }
        let _ = RegCloseKey(key);
        result
    }
}

impl StateStore for RegistryStateStore {
    fn load_dirty(&self) -> Option<bool> {
        if read_dword(DIRTY)? == 0 {
            return None;
        }
        read_dword(ORIGINAL).map(|v| v != 0)
    }

    fn save_dirty(&self, original_autohide: bool) -> Result<(), String> {
        // Giá trị gốc trước, Dirty sau: Dirty không bao giờ trỏ tới giá trị gốc chưa ghi.
        write_dwords(&[(ORIGINAL, original_autohide as u32), (DIRTY, 1)])
    }

    fn clear_dirty(&self) -> Result<(), String> {
        write_dwords(&[(DIRTY, 0)])
    }
}

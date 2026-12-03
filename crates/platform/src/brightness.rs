//! Độ sáng màn hình laptop qua `\\.\LCD` (IOCTL video, không cần quyền admin). Màn hình rời (DDC/CI) chưa làm.

use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::IO::DeviceIoControl;

const IOCTL_QUERY: u32 = 0x0023_0498;
const IOCTL_SET: u32 = 0x0023_049C;
/// `DISPLAYPOLICY_AC` / `DISPLAYPOLICY_BOTH`.
const POLICY_AC: u8 = 1;
const POLICY_BOTH: u8 = 3;

fn open() -> windows::core::Result<HANDLE> {
    unsafe {
        CreateFileW(w!(r"\\.\LCD"), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None)
    }
}

/// Phần trăm đang dùng (theo nguồn điện hiện tại); `None` khi màn hình không cho chỉnh.
pub fn read() -> Option<u8> {
    let h = open().ok()?;
    // DISPLAY_BRIGHTNESS { policy, ac, dc }.
    let mut b = [0u8; 3];
    let mut n = 0u32;
    let r = unsafe { DeviceIoControl(h, IOCTL_QUERY, None, 0, Some(b.as_mut_ptr().cast()), 3, Some(&mut n), None) };
    unsafe {
        let _ = CloseHandle(h);
    }
    r.ok()?;
    Some(if b[0] == POLICY_AC { b[1] } else { b[2] }.min(100))
}

/// Đặt độ sáng (cả khi cắm sạc lẫn dùng pin).
pub fn set(percent: u8) -> windows::core::Result<()> {
    let h = open()?;
    let p = percent.min(100);
    let b = [POLICY_BOTH, p, p];
    let mut n = 0u32;
    let r = unsafe { DeviceIoControl(h, IOCTL_SET, Some(b.as_ptr().cast()), 3, None, 0, Some(&mut n), None) };
    unsafe {
        let _ = CloseHandle(h);
    }
    r
}

//! Icon của app sở hữu một icon khay, lấy từ chính file exe (giống icon shortcut của app)
//! ở đúng cỡ pixel cần vẽ, nên luôn nét và đồng bộ giữa các app.
//! App "vỏ" (explorer, svchost, rundll32…) không có icon riêng: dùng icon khay gốc.

use std::collections::HashMap;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::SHDefExtractIconW;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetWindowThreadProcessId, HICON};
use windypill_core::image_edit::window_icon;

use crate::windows_watch::app_process_window;

/// Tiến trình chứa hộ icon của thành phần khác: icon exe của chúng không nói gì về icon khay.
const HOSTS: [&str; 9] = [
    "explorer.exe",
    "svchost.exe",
    "rundll32.exe",
    "dllhost.exe",
    "taskhostw.exe",
    "sihost.exe",
    "applicationframehost.exe",
    "runtimebroker.exe",
    "conhost.exe",
];

/// Đường dẫn exe của tiến trình sở hữu cửa sổ.
pub fn exe_of_window(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Exe của chính mình không có icon trong file. Mọi cửa sổ của nó mà danh sách app thấy được đều thuộc
/// Chỉnh ảnh (cửa sổ chỉnh, hộp chọn file, hộp báo lỗi) nên dùng chung icon vẽ sẵn: nếu chỉ một cửa sổ
/// không có icon, dashboard sẽ nạp icon mặc định và nhớ nó cho cả app.
fn is_own(path: &str) -> bool {
    path.rsplit(['\\', '/']).next().unwrap_or(path).eq_ignore_ascii_case("windypill.exe")
}

fn is_host(path: &str) -> bool {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path).to_ascii_lowercase();
    HOSTS.contains(&name.as_str())
}

fn fnv(s: &str, extra: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ extra;
    for b in s.to_ascii_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[derive(Default)]
pub struct AppIcons {
    /// (exe, cỡ px) → icon; `None` nếu exe là app vỏ hoặc không có icon.
    cache: HashMap<(String, i32), Option<(u64, HICON)>>,
    /// Cửa sổ → exe (cửa sổ khay hiếm khi đổi chủ trong một phiên).
    owners: HashMap<isize, Option<String>>,
}

impl AppIcons {
    /// `(khoá, HICON)` của icon exe sở hữu `owner`, cỡ `px`. HICON thuộc bộ nhớ đệm này.
    pub fn for_window(&mut self, owner: HWND, px: i32) -> Option<(u64, isize)> {
        // Cửa sổ UWP: exe của tiến trình app thật, không phải `ApplicationFrameHost` (app vỏ → không icon).
        let path = self.owners.entry(owner.0 as isize).or_insert_with(|| exe_of_window(app_process_window(owner))).clone()?;
        let entry = self.cache.entry((path.clone(), px)).or_insert_with(|| {
            if is_host(&path) {
                return None;
            }
            if is_own(&path) {
                let side = px.max(16) as u32;
                return crate::media_art::icon_from_pixels(&window_icon(side).px, side).map(|h| (fnv(&path, px as u64), h));
            }
            let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
            let mut large = HICON::default();
            let hr = unsafe { SHDefExtractIconW(PCWSTR(wide.as_ptr()), 0, 0, Some(&mut large), None, px as u32) };
            (hr.is_ok() && !large.is_invalid()).then(|| (fnv(&path, px as u64), large))
        });
        entry.map(|(k, h)| (k, h.0 as isize))
    }

    /// Tên file exe (chữ thường) của tiến trình sở hữu `owner`.
    pub fn exe_name(&mut self, owner: HWND) -> Option<String> {
        let path = self.owners.entry(owner.0 as isize).or_insert_with(|| exe_of_window(owner)).as_ref()?;
        Some(path.rsplit(['\\', '/']).next().unwrap_or(path).to_ascii_lowercase())
    }

    /// Quên chủ của các cửa sổ không còn trong khay, và bỏ (DestroyIcon) icon exe không còn dùng:
    /// exe không còn chủ nào trong khay, hoặc cỡ khác `px` (cỡ cũ sau khi đổi DPI).
    pub fn retain_owners(&mut self, owners: &[isize], px: i32) {
        self.owners.retain(|h, _| owners.contains(h));
        let live: Vec<&String> = self.owners.values().flatten().collect();
        self.cache.retain(|(path, size), icon| {
            let keep = *size == px && live.contains(&path);
            if !keep {
                if let Some((_, h)) = icon.take() {
                    unsafe {
                        let _ = DestroyIcon(h);
                    }
                }
            }
            keep
        });
    }
}

impl Drop for AppIcons {
    fn drop(&mut self) {
        for (_, h) in self.cache.values().flatten() {
            unsafe {
                let _ = DestroyIcon(*h);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_own;

    #[test]
    fn only_our_exe_gets_the_drawn_icon() {
        assert!(is_own(r"E:\x\target-1i\release\WindyPill.exe"));
        assert!(!is_own(r"C:\Windows\notepad.exe"));
        assert!(!is_own(r"C:\windypill.exe\other.exe"));
    }
}

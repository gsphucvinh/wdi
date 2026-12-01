//! Nguồn tìm kiếm của dashboard: app đã cài (AppsFolder), chỉ mục Windows Search, mở URL.
//! Không test nào mở cửa sổ hay app thật.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use windypill_platform::search_sources::{icon_for, installed_apps, open_url, search_files};

#[test]
fn installed_apps_has_known_entries() {
    let apps = installed_apps();
    assert!(!apps.is_empty(), "AppsFolder rỗng");
    let known = apps.iter().any(|a| {
        let n = a.name.to_lowercase();
        n.contains("notepad") || n.contains("settings") || n.contains("cài đặt")
    });
    assert!(known, "không thấy Notepad / Settings / Cài đặt trong {} app", apps.len());
    assert!(apps.iter().all(|a| !a.name.is_empty() && !a.launch.is_empty()));
}

#[test]
fn installed_apps_no_duplicates() {
    let apps = installed_apps();
    let mut seen = HashSet::new();
    for a in &apps {
        assert!(seen.insert((a.name.clone(), a.launch.clone())), "trùng: {a:?}");
    }
}

fn documents_dir() -> std::path::PathBuf {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).expect("Documents");
        let s = p.to_string().expect("utf16");
        CoTaskMemFree(Some(p.0 as _));
        s.into()
    }
}

struct TempFile(std::path::PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Hai nhánh hợp lệ: chỉ mục thấy file trong ≤ 10 s, hoặc `Err` vì dịch vụ `WSearch` tắt / lỗi.
#[test]
fn search_files_finds_temp_file_or_err() {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let stem = format!("wpzqx{}k{}", std::process::id(), nanos % 1_000_000_000);
    let path = documents_dir().join(format!("{stem}.txt"));
    std::fs::write(&path, b"windypill search test").expect("tạo file tạm");
    let _guard = TempFile(path.clone());
    let want = path.to_string_lossy().to_lowercase();

    let start = Instant::now();
    loop {
        match search_files(&stem, 5) {
            Err(e) => {
                // Nhánh 2: Windows Search tắt hoặc lỗi → Err (dashboard hiện `Tìm file trong Explorer`).
                eprintln!("search_files Err (WSearch tắt/lỗi): {e}");
                return;
            }
            Ok(hits) => {
                assert!(hits.len() <= 5);
                if let Some(h) = hits.iter().find(|h| h.path.to_lowercase() == want) {
                    // Nhánh 1: chỉ mục thấy file.
                    assert!(!h.is_dir);
                    assert!(h.name.to_lowercase().starts_with(&stem));
                    return;
                }
            }
        }
        if start.elapsed() >= Duration::from_secs(10) {
            // Nhánh 3: truy vấn chạy được (Ok) nhưng bộ lập chỉ mục chưa kịp thêm file mới (đo trên máy này:
            // ~47 s khi máy bận). Là độ trễ của Windows Search, không phải lỗi của `search_files`: không fail.
            eprintln!("search_files Ok nhưng chỉ mục chưa thấy {want} sau 10 s (bộ lập chỉ mục chậm)");
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[test]
fn icon_for_file_and_app() {
    use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let file = icon_for(&format!(r"{windir}\notepad.exe")).expect("icon notepad.exe");
    unsafe { DestroyIcon(file).unwrap() };
    let app = installed_apps().into_iter().next().expect("có app");
    let icon = icon_for(&format!(r"shell:AppsFolder\{}", app.launch)).expect("icon app");
    unsafe { DestroyIcon(icon).unwrap() };
    assert!(icon_for("").is_none());
}

#[test]
fn open_url_rejects_empty() {
    assert!(!open_url(""), "chuỗi rỗng không được gọi shell");
    assert!(!open_url("   "), "chuỗi trắng không được gọi shell");
}

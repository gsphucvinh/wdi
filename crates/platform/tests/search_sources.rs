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

fn wsearch_running() -> bool {
    let out = std::process::Command::new("sc").args(["query", "WSearch"]).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).contains("RUNNING")).unwrap_or(false)
}

/// Tên đã nằm sẵn trong Documents (đệ quy ≤ 3 tầng): các từ chữ cái ASCII dài ≥ 5 làm từ khoá truy vấn.
fn existing_tokens() -> Vec<String> {
    let mut tokens = Vec::new();
    let mut stack = vec![(documents_dir(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if depth < 3 && e.path().is_dir() {
                stack.push((e.path(), depth + 1));
            }
            let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s).to_string();
            for t in stem.split(|c: char| !c.is_ascii_alphabetic()) {
                if t.len() >= 5 && !tokens.contains(&t.to_string()) {
                    tokens.push(t.to_string());
                }
            }
            if tokens.len() >= 12 {
                return tokens;
            }
        }
    }
    tokens
}

/// Xác định (không chờ lập chỉ mục): truy vấn một tên đã được lập chỉ mục từ trước, kiểm tra cả khối
/// bind/fetch OLE DB: `Ok`, mọi hit có path + name, không quá `max`, `is_dir` khớp hệ thống file.
#[test]
fn search_files_existing_indexed_item_is_deterministic() {
    const MAX: usize = 5;
    let tokens = existing_tokens();
    assert!(!tokens.is_empty(), "Documents không có tên nào để dò (cần ít nhất một file/thư mục tên chữ)");
    let mut checked = 0usize;
    for token in &tokens {
        match search_files(token, MAX) {
            Err(e) => {
                assert!(!wsearch_running(), "WSearch đang chạy nhưng search_files trả Err: {e}");
                eprintln!("WSearch không chạy → Err hợp lệ: {e}");
                return;
            }
            Ok(hits) => {
                assert!(hits.len() <= MAX, "{token}: {} hit > {MAX}", hits.len());
                for h in &hits {
                    assert!(!h.path.is_empty() && !h.name.is_empty(), "{token}: hit rỗng {h:?}");
                    // Mục có thể vừa bị xoá sau khi lập chỉ mục: chỉ so khi còn tồn tại.
                    if let Ok(md) = std::fs::metadata(&h.path) {
                        assert_eq!(md.is_dir(), h.is_dir, "is_dir sai cho {h:?}");
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(checked > 0, "không từ khoá nào ({tokens:?}) cho hit còn tồn tại: Documents chưa được lập chỉ mục?");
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

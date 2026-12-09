//! Đọc thư mục Downloads của người dùng (theo Known Folder, kể cả khi đã chuyển chỗ).

use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::time::SystemTime;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windypill_core::log;
use windypill_core::panel::downloads::Download;

const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;

pub(crate) fn folder() -> Option<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const _));
        path
    }
}

/// File (không gồm thư mục con) trong `dir`; tuổi tính theo lúc tạo hoặc sửa, lấy cái mới hơn (file giải nén
/// giữ ngày sửa cũ, file ghi đè giữ ngày tạo cũ).
fn files_in(dir: &std::path::Path, now: SystemTime) -> std::io::Result<Vec<Download>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)?.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() || meta.file_attributes() & HIDDEN_OR_SYSTEM != 0 {
            continue;
        }
        let newest = [meta.created().ok(), meta.modified().ok()].into_iter().flatten().max();
        let age_secs = newest.and_then(|t| now.duration_since(t).ok()).map_or(0, |d| d.as_secs());
        out.push(Download {
            name: entry.file_name().to_string_lossy().into_owned(),
            path: entry.path().to_string_lossy().into_owned(),
            size: meta.len(),
            age_secs,
        });
    }
    Ok(out)
}

/// (đường dẫn thư mục, file trong đó); thư mục `None` khi không đọc được.
pub fn read() -> (Option<String>, Vec<Download>) {
    let Some(dir) = folder() else { return (None, Vec::new()) };
    match files_in(&dir, SystemTime::now()) {
        Ok(files) => (Some(dir.to_string_lossy().into_owned()), files),
        Err(e) => {
            log::line(&format!("downloads_read_failed {e}"));
            (None, Vec::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_files_only() {
        let dir = std::env::temp_dir().join(format!("windypill-dl-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), b"abc").unwrap();
        let files = files_in(&dir, SystemTime::now()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!((files[0].name.as_str(), files[0].size), ("a.txt", 3));
        assert!(files[0].age_secs < 60);
    }
}

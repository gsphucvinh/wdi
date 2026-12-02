//! Bảng đếm lượt mở app: `%LOCALAPPDATA%\WindyPill\usage.txt` (văn bản, xem `windypill_core::usage`).
//! Chỉ ở máy này; không gửi đi đâu.

use std::path::PathBuf;

fn path() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WindyPill");
    Some(dir.join("usage.txt"))
}

/// Đọc cả file; thiếu / lỗi → chuỗi rỗng.
pub fn load() -> String {
    path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default()
}

/// Ghi qua file tạm rồi đổi tên (mất điện giữa chừng không để file nửa vời).
pub fn save(text: &str) -> Result<(), String> {
    let p = path().ok_or("no LOCALAPPDATA")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

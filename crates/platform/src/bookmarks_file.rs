//! Danh sách dấu trang: `%APPDATA%\WindyPill\bookmarks.txt` (xem `windypill_core::panel::bookmarks`).

use std::path::PathBuf;

fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("WindyPill").join("bookmarks.txt"))
}

pub fn path_text() -> Option<String> {
    path().map(|p| p.to_string_lossy().into_owned())
}

/// Thiếu file → chuỗi rỗng. File có nhưng đọc lỗi (khoá, không phải UTF-8) → `None`, người gọi không được ghi đè.
pub fn load() -> Option<String> {
    match std::fs::read_to_string(path()?) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        Err(_) => None,
    }
}

/// Ghi qua file tạm rồi đổi tên.
pub fn save(text: &str) -> Result<(), String> {
    let p = path().ok_or("no APPDATA")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

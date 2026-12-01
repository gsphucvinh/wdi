//! Nhật ký spike: `%LOCALAPPDATA%\WindyPill\spike.log`, mỗi dòng `"{ms_since_start} {msg}"`.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

pub fn init() {
    START.get_or_init(Instant::now);
}

fn log_path() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WindyPill");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("spike.log"))
}

pub fn log_line(msg: &str) {
    // Test đơn vị của app không ghi vào spike.log thật.
    if cfg!(test) {
        return;
    }
    let ms = START.get_or_init(Instant::now).elapsed().as_millis();
    if let Some(path) = log_path() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{ms} {msg}");
        }
    }
}

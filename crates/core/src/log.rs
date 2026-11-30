//! Điểm ghi nhật ký chung cho mọi crate. App đặt nơi ghi (spike.log) một lần lúc khởi động;
//! chưa đặt thì `line` không làm gì (test, công cụ).

use std::sync::OnceLock;

static SINK: OnceLock<fn(&str)> = OnceLock::new();

/// Đặt nơi ghi; chỉ lần gọi đầu có tác dụng.
pub fn set_sink(f: fn(&str)) {
    let _ = SINK.set(f);
}

pub fn line(msg: &str) {
    if let Some(f) = SINK.get() {
        f(msg);
    }
}

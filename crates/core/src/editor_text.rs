//! Chữ của cửa sổ soạn chữ: chuẩn hoá xuống dòng (clipboard `\r\n`, RichEdit `\r`, đổi kiểu trên `\n`).

use crate::module::TextCase;

/// `\r\n` và `\r` thành `\n`.
pub fn to_lf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// Mọi kiểu xuống dòng thành `\r\n`.
pub fn to_crlf(s: &str) -> String {
    to_lf(s).replace('\n', "\r\n")
}

/// Đổi kiểu một đoạn chữ lấy từ RichEdit, trả về cũng dạng RichEdit (xuống dòng `\r`).
pub fn recase(s: &str, case: TextCase) -> String {
    case.apply(&to_lf(s)).replace('\n', "\r")
}

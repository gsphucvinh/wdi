//! Dán chữ thuần (thay Paste as Plain Text của PowerToys): đọc `CF_UNICODETEXT` rồi ghi lại chỉ chữ, bỏ mọi
//! định dạng khác (HTML, RTF, ảnh đi kèm). Không đọc lịch sử clipboard, không ghi ra đĩa, không log nội dung.

use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

const CF_UNICODETEXT: u32 = 13;

/// Clipboard có chữ không (rẻ, không cần mở clipboard).
pub fn has_text() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) }.is_ok()
}

/// Mở clipboard, thử lại vài lần vì app khác có thể đang giữ.
fn open() -> bool {
    for _ in 0..5 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Ghi lại clipboard chỉ còn chữ. `false` khi không có chữ hoặc clipboard bận.
pub fn to_plain() -> bool {
    if !has_text() || !open() {
        return false;
    }
    let ok = unsafe { rewrite() };
    unsafe {
        let _ = CloseClipboard();
    }
    ok
}

/// Gọi khi clipboard đã mở.
unsafe fn rewrite() -> bool {
    let Ok(h) = GetClipboardData(CF_UNICODETEXT) else { return false };
    let src = GlobalLock(HGLOBAL(h.0));
    if src.is_null() {
        return false;
    }
    let src = src as *const u16;
    let mut n = 0usize;
    while *src.add(n) != 0 {
        n += 1;
    }
    let text: Vec<u16> = std::slice::from_raw_parts(src, n + 1).to_vec();
    let _ = GlobalUnlock(HGLOBAL(h.0));

    let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2) else { return false };
    let dst = GlobalLock(mem);
    if dst.is_null() {
        let _ = GlobalFree(Some(mem));
        return false;
    }
    std::ptr::copy_nonoverlapping(text.as_ptr(), dst as *mut u16, text.len());
    let _ = GlobalUnlock(mem);

    if EmptyClipboard().is_err() {
        let _ = GlobalFree(Some(mem));
        return false;
    }
    if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0))).is_err() {
        let _ = GlobalFree(Some(mem));
        return false;
    }
    true
}

//! Clipboard chữ: đọc `CF_UNICODETEXT`, ghi lại chỉ chữ, bỏ mọi định dạng khác (HTML, RTF, ảnh đi kèm). Không đọc lịch sử clipboard, không ghi ra đĩa, không log nội dung.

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

/// Chữ đang có trong clipboard. `None` khi không có chữ (hoặc rỗng) hay clipboard bận.
pub fn get() -> Option<String> {
    if !has_text() || !open() {
        return None;
    }
    let text = unsafe { read() };
    unsafe {
        let _ = CloseClipboard();
    }
    text.filter(|t| !t.is_empty())
}

/// Ghi `text` vào clipboard (chỉ chữ). `false` khi clipboard bận.
pub fn set(text: &str) -> bool {
    if !open() {
        return false;
    }
    let ok = unsafe { put(text) };
    unsafe {
        let _ = CloseClipboard();
    }
    ok
}

/// Gọi khi clipboard đã mở.
unsafe fn read() -> Option<String> {
    let h = GetClipboardData(CF_UNICODETEXT).ok()?;
    let src = GlobalLock(HGLOBAL(h.0));
    if src.is_null() {
        return None;
    }
    let src = src as *const u16;
    let mut n = 0usize;
    while *src.add(n) != 0 {
        n += 1;
    }
    let text = String::from_utf16_lossy(std::slice::from_raw_parts(src, n));
    let _ = GlobalUnlock(HGLOBAL(h.0));
    Some(text)
}

/// Thay nội dung clipboard (đã mở) bằng `text`.
unsafe fn put(text: &str) -> bool {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    text.push(0);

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

use std::path::PathBuf;

use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GdiFlush, SelectObject, SetBkColor,
    SetTextColor, TextOutW, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, DEFAULT_CHARSET, DIB_RGB_COLORS,
    CLIP_DEFAULT_PRECIS, OUT_DEFAULT_PRECIS,
};
use windows::core::w;
use windypill_core::screen_tools::{prepare_for_ocr, Gray};
use windypill_platform::ocr::{engine, recognize_in, OcrError};

/// Chữ sáng trên nền tối, Segoe UI 16 px.
fn text_image(text: &str) -> Gray {
    let (w, h) = (320i32, 40i32);
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
        let old = SelectObject(dc, bmp.into());
        std::ptr::write_bytes(bits as *mut u8, 0x20, (w * h * 4) as usize);
        let font = CreateFontW(
            -16, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0,
            w!("Segoe UI"),
        );
        let old_font = SelectObject(dc, font.into());
        SetTextColor(dc, COLORREF(0x00EB_EBEB));
        SetBkColor(dc, COLORREF(0x0020_2020));
        let wide: Vec<u16> = text.encode_utf16().collect();
        let _ = TextOutW(dc, 8, 8, &wide);
        let _ = GdiFlush();
        let bgra = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
        SelectObject(dc, old_font);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        prepare_for_ocr(&bgra, w as u32, h as u32)
    }
}

#[test]
fn missing_folder_is_reported() {
    let dir = std::env::temp_dir().join("windypill-no-ocr-here");
    let img = Gray { w: 8, h: 8, px: vec![255; 64] };
    let exe = std::env::current_exe().unwrap();
    assert!(matches!(recognize_in(&exe, &dir, &img), Err(OcrError::Missing)));
}

#[test]
#[ignore = "cần bộ OCR: WINDYPILL_OCR_DIR = thư mục do tools\\ocr\\fetch.ps1 tạo"]
fn reads_vietnamese_on_dark_background() {
    let dir = PathBuf::from(std::env::var("WINDYPILL_OCR_DIR").expect("WINDYPILL_OCR_DIR"));
    let text = engine(&dir, &text_image("Xin chào Việt Nam 2026")).expect("engine");
    assert!(text.contains("Việt Nam"), "{text:?}");
}

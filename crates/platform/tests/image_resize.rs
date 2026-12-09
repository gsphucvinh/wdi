//! Đổi cỡ ảnh thật trong thư mục tạm.

use std::path::Path;

use windypill_core::panel::resize::SIZES;
use windypill_platform::image_resize::resize;

/// BMP 24 bit `w`×`h` một màu.
fn bmp(w: u32, h: u32) -> Vec<u8> {
    let stride = (w * 3).div_ceil(4) * 4;
    let mut out = b"BM".to_vec();
    out.extend((54 + stride * h).to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(24u16.to_le_bytes());
    out.extend([0u8; 24]);
    out.extend(std::iter::repeat_n(128u8, (stride * h) as usize));
    out
}

/// (rộng, cao) trong header PNG.
fn png_size(path: &Path) -> (u32, u32) {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[1..4], b"PNG");
    let n = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    (n(16), n(20))
}

#[test]
fn writes_smaller_copies_and_never_overwrites() {
    let dir = std::env::temp_dir().join(format!("windypill-resize-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let big = dir.join("ảnh to.bmp");
    let small = dir.join("nhỏ.bmp");
    let broken = dir.join("hỏng.jpg");
    std::fs::write(&big, bmp(2000, 1000)).unwrap();
    std::fs::write(&small, bmp(100, 100)).unwrap();
    std::fs::write(&broken, b"not a picture").unwrap();
    let files: Vec<String> = [&big, &small, &broken].iter().map(|p| p.to_string_lossy().into_owned()).collect();

    let first = resize(&files, SIZES[0]);
    let made = first[0].as_ref().expect("ảnh to được thu nhỏ");
    assert!(made.ends_with("ảnh to (nho).png"), "{made}");
    assert_eq!(png_size(Path::new(made)), (854, 427));
    assert_eq!(first[1], Err("ảnh đã nhỏ hơn cỡ chọn".to_owned()));
    assert!(first[2].is_err());

    let again = resize(&files[..1], SIZES[0]);
    assert!(again[0].as_ref().unwrap().ends_with("ảnh to (nho 2).png"));
    assert_eq!(std::fs::read(&big).unwrap(), bmp(2000, 1000), "file gốc nguyên vẹn");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// (rộng, cao) trong đoạn SOF của JPEG.
fn jpeg_size(b: &[u8]) -> (u32, u32) {
    let mut i = 2;
    while i + 9 < b.len() {
        let len = usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]]));
        if matches!(b[i + 1], 0xC0..=0xC2) {
            let n = |a: usize| u32::from(u16::from_be_bytes([b[a], b[a + 1]]));
            return (n(i + 7), n(i + 5));
        }
        i += 2 + len;
    }
    panic!("không thấy SOF");
}

#[test]
fn phone_photo_orientation_is_baked_into_the_copy() {
    let dir = std::env::temp_dir().join(format!("windypill-exif-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // WIC nhận dạng theo nội dung: BMP mang đuôi .jpg cho ra bản sao JPEG thật.
    let source = dir.join("a.jpg");
    std::fs::write(&source, bmp(2000, 1000)).unwrap();
    let first = resize(&[source.to_string_lossy().into_owned()], SIZES[2]);
    let plain = std::fs::read(first[0].as_ref().unwrap()).unwrap();
    assert_eq!(jpeg_size(&plain), (1920, 960));

    // Chèn EXIF Orientation = 6 (xoay 90°) ngay sau SOI.
    let mut tiff = vec![b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0];
    let mut app1 = vec![0xFF, 0xE1];
    app1.extend(((tiff.len() + 8) as u16).to_be_bytes());
    app1.extend(b"Exif\0\0");
    app1.append(&mut tiff);
    let mut turned = plain[..2].to_vec();
    turned.extend(app1);
    turned.extend(&plain[2..]);
    let photo = dir.join("dọc.jpg");
    std::fs::write(&photo, turned).unwrap();

    let out = resize(&[photo.to_string_lossy().into_owned()], SIZES[0]);
    let made = std::fs::read(out[0].as_ref().unwrap()).unwrap();
    assert_eq!(jpeg_size(&made), (427, 854), "ảnh ra đã dựng đứng");
    std::fs::remove_dir_all(&dir).unwrap();
}
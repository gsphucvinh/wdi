use windypill_core::screen_tools::{
    clean_text, decode_request, encode_request, prepare_for_ocr, selection, ColorHistory, Gray, PxRect, Rgb,
};

#[test]
fn formats_match_powertoys() {
    let c = Rgb { r: 0x1a, g: 0x2b, b: 0x3c };
    assert_eq!(
        (c.hex(), c.rgb(), c.hsl()),
        ("1a2b3c".to_string(), "rgb(26, 43, 60)".to_string(), "hsl(210, 40%, 17%)".to_string())
    );
    assert_eq!(Rgb { r: 255, g: 255, b: 255 }.hsl(), "hsl(0, 0%, 100%)");
}

#[test]
fn history_keeps_ten_newest_without_duplicates() {
    let mut h = ColorHistory::default();
    for i in 0..12 {
        h.push(Rgb { r: i, g: 0, b: 0 });
    }
    h.push(Rgb { r: 5, g: 0, b: 0 });
    assert_eq!(h.items().len(), 10);
    assert_eq!(h.items()[0].r, 5);
    assert_eq!(h.items().iter().filter(|c| c.r == 5).count(), 1);
}

#[test]
fn selection_normalizes_and_rejects_tiny() {
    assert_eq!(selection((10, 5), (-90, -45)), Some(PxRect { x: -90, y: -45, w: 100, h: 50 }));
    assert_eq!(selection((0, 0), (7, 100)), None);
    assert!(selection((0, 0), (8, 8)).is_some());
}

#[test]
fn ocr_image_is_doubled_and_dark_is_inverted() {
    let dark = [20u8, 20, 20, 255].repeat(16);
    let g = prepare_for_ocr(&dark, 4, 4);
    assert_eq!((g.w, g.h, g.px.len()), (8, 8, 64));
    assert!(g.px.iter().all(|&p| p == 235));
    let light = [250u8, 250, 250, 255].repeat(16);
    assert!(prepare_for_ocr(&light, 4, 4).px.iter().all(|&p| p == 250));
}

#[test]
fn request_roundtrip_and_truncated() {
    let img = Gray { w: 3, h: 2, px: vec![1, 2, 3, 4, 5, 6] };
    let b = encode_request(&img);
    assert_eq!(decode_request(&b).map(|g| (g.w, g.h, g.px)), Some((3, 2, img.px.clone())));
    assert!(decode_request(&b[..b.len() - 1]).is_none());
    assert!(decode_request(&[0xff; 8]).is_none());
}

#[test]
fn text_cleanup_keeps_line_breaks() {
    assert_eq!(clean_text("Một  \n\n Hai\n\x0c"), Some("Một\r\n Hai".to_string()));
    assert_eq!(clean_text(" \n\x0c\n"), None);
}

use windypill_core::geometry::Rect;
use windypill_core::panel::thumbs::*;

const O: (i32, i32) = (100, 200);
const FHD: (i32, i32) = (1920, 1080);

#[test]
fn three_per_row_two_rows() {
    let l = thumb_layout(&[FHD; 6], O, 1.0);
    assert_eq!(l.list_from, None);
    assert_eq!(l.rects.len(), 6);
    assert_eq!(l.rects[0], Rect { left: 100, top: 200, right: 260, bottom: 290 });
    assert_eq!(l.rects[1].left, 268);
    assert_eq!(l.rects[2].left, 436);
    assert_eq!(l.rects[3].left, 100);
    assert_eq!(l.rects[0].top, l.rects[2].top);
    // Hàng 2 dưới ảnh + tiêu đề + khe của hàng 1.
    let pitch = 90 + THUMB_TITLE_DIP as i32 + 8;
    assert_eq!(l.rects[3].top, 200 + pitch);
    assert_eq!(l.height, 2 * pitch - 8);
}

#[test]
fn seventh_becomes_list() {
    let l = thumb_layout(&[FHD; 7], O, 1.0);
    // Quá 6: hàng cuối (hàng 2) thành danh sách tiêu đề cho cửa sổ thứ 4 trở đi.
    assert_eq!(l.list_from, Some(3));
    assert_eq!(l.rects.len(), 7);
    for r in &l.rects[..3] {
        assert_eq!((r.width(), r.height()), (160, 90));
    }
    let list_top = 200 + 90 + THUMB_TITLE_DIP as i32 + 8;
    for (k, r) in l.rects[3..].iter().enumerate() {
        let top = list_top + k as i32 * THUMB_LIST_ROW_DIP as i32;
        assert_eq!(*r, Rect { left: 100, top, right: 100 + 3 * 160 + 2 * 8, bottom: top + THUMB_LIST_ROW_DIP as i32 });
    }
    assert_eq!(l.height, l.rects[6].bottom - 200);
    assert_eq!(thumb_layout(&[FHD; 3], O, 1.0).height, 90 + THUMB_TITLE_DIP as i32);
    assert_eq!(thumb_layout(&[], O, 1.0), ThumbLayout { rects: vec![], list_from: None, height: 0 });
}

#[test]
fn keeps_aspect() {
    let l = thumb_layout(&[FHD, (1000, 2000), (800, 600)], O, 1.0);
    assert_eq!((l.rects[0].width(), l.rects[0].height()), (160, 90));
    // Dọc: cao tối đa 100 DIP, rộng theo tỉ lệ, căn giữa ô 160.
    assert_eq!((l.rects[1].width(), l.rects[1].height()), (50, 100));
    assert_eq!(l.rects[1].left, 268 + 55);
    assert_eq!((l.rects[2].width(), l.rects[2].height()), (133, 100));
    // Hàng cao theo ảnh cao nhất.
    assert_eq!(l.height, 100 + THUMB_TITLE_DIP as i32);
    let l = thumb_layout(&[FHD], (0, 0), 1.5);
    assert_eq!((l.rects[0].width(), l.rects[0].height()), (240, 135));
}

#[test]
fn minimized_size_zero_gets_placeholder_rect() {
    let l = thumb_layout(&[(0, 0), (500, 0)], O, 1.0);
    assert_eq!((l.rects[0].width(), l.rects[0].height()), (160, 90));
    assert_eq!((l.rects[1].width(), l.rects[1].height()), (160, 90));
}
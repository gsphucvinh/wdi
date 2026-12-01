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
#[test]
fn long_list_is_capped_and_clipped() {
    let l = thumb_layout(&[FHD; 30], O, 1.0);
    assert_eq!(l.list_from, Some(3));
    assert_eq!(l.rects.len(), 30, "still one rect per window");
    let shown = THUMB_LIST_MAX_ROWS;
    // Năm dòng đầu của danh sách thấy được; còn lại bị cắt (ô rỗng, không vẽ, không nhận chuột).
    for r in &l.rects[3..3 + shown] {
        assert!(r.width() > 0 && r.height() == THUMB_LIST_ROW_DIP as i32);
    }
    for r in &l.rects[3 + shown..] {
        assert_eq!((r.width(), r.height()), (0, 0));
    }
    // Thêm một dòng cuối cho `+N cửa sổ khác`.
    let last = l.rects[3 + shown - 1];
    assert_eq!(l.height, last.bottom + THUMB_LIST_ROW_DIP as i32 - 200);
    assert_eq!(l.rects[3 + shown].top, l.rects[3 + shown].bottom);
    // Đúng sáu dòng thì không cần dòng `+N`.
    let l = thumb_layout(&[FHD; 3 + THUMB_LIST_MAX_ROWS + 1], O, 1.0);
    assert!(l.rects[3 + THUMB_LIST_MAX_ROWS].width() == 0, "one over the cap is hidden");
    let l = thumb_layout(&[FHD; 3 + THUMB_LIST_MAX_ROWS], O, 1.0);
    assert!(l.rects.iter().all(|r| r.width() > 0), "exactly at the cap: nothing hidden");
    assert_eq!(l.height, l.rects.last().unwrap().bottom - 200);
}

#[test]
fn strip_never_exceeds_declared_max() {
    for scale in [1.0f32, 1.25, 1.5, 2.0] {
        let cap = (THUMB_STRIP_MAX_DIP * scale).round() as i32;
        for n in 0..40usize {
            for sizes in [vec![FHD; n], vec![(1000, 3000); n], vec![(0, 0); n]] {
                let l = thumb_layout(&sizes, (0, 0), scale);
                assert!(l.height <= cap, "n {n} scale {scale}: {} > {cap}", l.height);
            }
        }
    }
}

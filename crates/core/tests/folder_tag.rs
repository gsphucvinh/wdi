use windypill_core::geometry::Rect;
use windypill_core::panel::layout::folder_tag_rect;

#[test]
fn folder_tag_hugs_top_left_and_stays_inside_the_tile() {
    for s in [1.0f32, 1.25] {
        let px = |d: f32| (d * s).round() as i32;
        let cell = Rect { left: 40, top: 50, right: 40 + px(72.0), bottom: 50 + px(72.0) };
        for text_w in [0, px(30.0), 1000] {
            let tag = folder_tag_rect(cell, text_w, s);
            assert_eq!((tag.left, tag.top), (cell.left, cell.top));
            assert_eq!(tag.bottom - tag.top, px(16.0));
            assert!(tag.right <= cell.right);
        }
        assert_eq!(folder_tag_rect(cell, 0, s).width(), px(24.0));
        assert_eq!(folder_tag_rect(cell, px(30.0), s).width(), px(30.0) + px(12.0));
        assert_eq!(folder_tag_rect(cell, 1000, s).right, cell.right);
    }
}

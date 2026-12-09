use windypill_core::ruler::*;
use windypill_core::screen_tools::Rgb;

const WHITE: Rgb = Rgb { r: 255, g: 255, b: 255 };
const NEAR_WHITE: Rgb = Rgb { r: 240, g: 240, b: 240 };
const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };

/// Ảnh 20×10: khung đen cột 3..=12, hàng 2..=6 trên nền trắng.
fn boxed(x: i32, y: i32) -> Option<Rgb> {
    if !(0..20).contains(&x) || !(0..10).contains(&y) {
        return None;
    }
    Some(if (3..=12).contains(&x) && (2..=6).contains(&y) { BLACK } else { WHITE })
}

#[test]
fn span_stops_at_contrast_edges() {
    let s = edge_span(boxed, 5, 4, TOLERANCE_DEFAULT).unwrap();
    assert_eq!(s, Span { left: 3, right: 12, top: 2, bottom: 6 });
    assert_eq!((s.width(), s.height()), (10, 5));
}

#[test]
fn span_stops_at_image_border() {
    let s = edge_span(boxed, 18, 0, TOLERANCE_DEFAULT).unwrap();
    assert_eq!((s.left, s.right, s.top, s.bottom), (0, 19, 0, 9));
    assert_eq!(edge_span(boxed, 25, 0, TOLERANCE_DEFAULT), None);
}

#[test]
fn tolerance_decides_what_is_an_edge() {
    let two = |x: i32, y: i32| (y == 0 && (0..6).contains(&x)).then(|| if x < 3 { WHITE } else { NEAR_WHITE });
    assert_eq!(edge_span(two, 0, 0, 30).unwrap().width(), 6);
    assert_eq!(edge_span(two, 0, 0, 10).unwrap().width(), 3);
}

#[test]
fn short_drag_is_a_click() {
    assert_eq!(drag_size((10, 10), (12, 13)), None);
    assert_eq!(drag_size((10, 10), (19, 10)), Some((10, 1)));
    assert_eq!(drag_size((30, 40), (10, 10)), Some((21, 31)));
}

#[test]
fn wheel_moves_tolerance_within_bounds() {
    assert_eq!(wheel_tolerance(30, true), 35);
    assert_eq!(wheel_tolerance(30, false), 25);
    assert_eq!(wheel_tolerance(0, false), 0);
    assert_eq!(wheel_tolerance(TOLERANCE_MAX, true), TOLERANCE_MAX);
}

#[test]
fn texts() {
    assert_eq!(label(120, 8), "120 × 8");
    assert_eq!(clipboard_text(120, 8), "120 x 8");
}

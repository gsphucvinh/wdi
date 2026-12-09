use windypill_core::appearance::{glass_fill, Appearance, PillColor, OPACITY_RANGE};

#[test]
fn glass_is_the_sixth_pill_colour() {
    assert_eq!(PillColor::ALL.len(), 6);
    assert_eq!(PillColor::from_index(5), PillColor::Glass);
    assert_eq!(PillColor::from_index(9), PillColor::Black);
    assert_eq!(PillColor::Glass.index(), 5);
    assert_eq!(PillColor::Glass.label(), "Kính mờ");
    assert!(PillColor::Glass.is_glass() && !PillColor::Black.is_glass());
}

/// Độ sáng tương đối (WCAG) của màu sRGB 0..=255.
fn luminance(rgb: (f32, f32, f32)) -> f32 {
    let lin = |c: f32| {
        let c = c / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(rgb.0) + 0.7152 * lin(rgb.1) + 0.0722 * lin(rgb.2)
}

#[test]
fn white_text_stays_readable_over_a_white_window() {
    let ((r, g, b), a) = glass_fill(Appearance::default().opacity);
    let over_white = |c: u8| f32::from(c) * a + 255.0 * (1.0 - a);
    let contrast = 1.05 / (luminance((over_white(r), over_white(g), over_white(b))) + 0.05);
    assert!(contrast >= 4.0, "{contrast}");
}

#[test]
fn glass_stays_see_through_and_follows_the_opacity_setting() {
    let alpha = |o| glass_fill(o).1;
    let default = Appearance::default().opacity;
    assert!(alpha(default) < default, "clearer than a solid pill");
    assert!(alpha(OPACITY_RANGE.0) < alpha(default) && alpha(default) < alpha(OPACITY_RANGE.1));
    assert!(alpha(OPACITY_RANGE.1) < 1.0);
    assert_eq!(glass_fill(f32::NAN), glass_fill(default));
}

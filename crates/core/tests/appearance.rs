use windypill_core::appearance::{dark_ink, pill_fill, Appearance, AppearanceDwords, PillColor};

#[test]
fn default_values() {
    let d = Appearance::default();
    assert!(!d.auto_hide);
    assert_eq!(d.color, PillColor::Black);
    assert_eq!(d.opacity, 0.80);
    assert_eq!(d.pill_width_dip, 128.0);
    assert_eq!(d.pill_height_dip, 26.0);
    assert_eq!(d.line_thickness_px, 4);
    assert_eq!(d.line_width_dip, 128.0);
    assert_eq!(d.clamped(), d);
}

#[test]
fn clamps_every_field_low() {
    let a = Appearance {
        auto_hide: true,
        color: PillColor::Moss,
        opacity: 0.1,
        brightness: -1.0,
        pill_width_dip: 10.0,
        pill_height_dip: 5.0,
        line_thickness_px: 0,
        line_width_dip: -3.0,
    }
    .clamped();
    assert_eq!(a.opacity, 0.5);
    assert_eq!(a.pill_width_dip, 100.0);
    assert_eq!(a.pill_height_dip, 22.0);
    assert_eq!(a.line_thickness_px, 2);
    assert_eq!(a.line_width_dip, 40.0);
    assert!(a.auto_hide);
    assert_eq!(a.color, PillColor::Moss);
}

#[test]
fn clamps_every_field_high() {
    let a = Appearance {
        opacity: 3.0,
        pill_width_dip: 999.0,
        pill_height_dip: 99.0,
        line_thickness_px: 50,
        line_width_dip: 1000.0,
        ..Appearance::default()
    }
    .clamped();
    assert_eq!(a.opacity, 1.0);
    assert_eq!(a.pill_width_dip, 200.0);
    assert_eq!(a.pill_height_dip, 34.0);
    assert_eq!(a.line_thickness_px, 8);
    assert_eq!(a.line_width_dip, 240.0);
}

#[test]
fn nan_opacity_becomes_default() {
    let a = Appearance { opacity: f32::NAN, ..Appearance::default() }.clamped();
    assert_eq!(a.opacity, 0.80);
    let a = Appearance { opacity: f32::INFINITY, ..Appearance::default() }.clamped();
    assert_eq!(a.opacity, 0.80);
}

#[test]
fn non_finite_dims_become_defaults() {
    let a = Appearance {
        pill_width_dip: f32::NAN,
        pill_height_dip: f32::INFINITY,
        line_width_dip: f32::NEG_INFINITY,
        ..Appearance::default()
    }
    .clamped();
    assert_eq!(a.pill_width_dip, 128.0);
    assert_eq!(a.pill_height_dip, 26.0);
    assert_eq!(a.line_width_dip, 128.0);
}

#[test]
fn color_index_round_trip_and_unknown() {
    for c in PillColor::ALL {
        assert_eq!(PillColor::from_index(c.index()), c);
    }
    assert_eq!(PillColor::Black.index(), 0);
    assert_eq!(PillColor::Moss.index(), 4);
    assert_eq!(PillColor::from_index(6), PillColor::Black);
    assert_eq!(PillColor::from_index(u32::MAX), PillColor::Black);
}

#[test]
fn labels() {
    let labels: Vec<_> = PillColor::ALL.iter().map(|c| c.label()).collect();
    assert_eq!(labels, ["Đen", "Than chì", "Xanh đêm", "Tím than", "Rêu", "Kính mờ"]);
}

#[test]
fn missing_registry_values_use_defaults() {
    assert_eq!(Appearance::from_registry(None, None, None, None, None, None, None, None), Appearance::default());
}

#[test]
fn registry_values_are_clamped() {
    let a = Appearance::from_registry(Some(7), Some(99), Some(500), Some(0), Some(1000), Some(0), Some(5), Some(900));
    assert_eq!(a.brightness, 1.0);
    assert!(a.auto_hide);
    assert_eq!(a.color, PillColor::Black);
    assert_eq!(a.opacity, 1.0);
    assert_eq!(a.pill_width_dip, 100.0);
    assert_eq!(a.pill_height_dip, 34.0);
    assert_eq!(a.line_thickness_px, 2);
    assert_eq!(a.line_width_dip, 40.0);
}

#[test]
fn registry_dword_round_trip() {
    let a = Appearance {
        auto_hide: true,
        color: PillColor::Navy,
        opacity: 0.65,
        brightness: 0.3,
        pill_width_dip: 150.0,
        pill_height_dip: 30.0,
        line_thickness_px: 6,
        line_width_dip: 200.0,
    };
    let d = a.to_registry();
    assert_eq!(
        d,
        AppearanceDwords {
            auto_hide: 1,
            color: 3,
            opacity_pct: 65,
            brightness_pct: 30,
            pill_width: 150,
            pill_height: 30,
            line_thickness: 6,
            line_width: 200,
        }
    );
    let back = Appearance::from_registry(
        Some(d.auto_hide),
        Some(d.color),
        Some(d.opacity_pct),
        Some(d.pill_width),
        Some(d.pill_height),
        Some(d.line_thickness),
        Some(d.line_width),
        Some(d.brightness_pct),
    );
    assert!((back.brightness - a.brightness).abs() < 1e-6);
    assert_eq!(back.auto_hide, a.auto_hide);
    assert_eq!(back.color, a.color);
    assert!((back.opacity - a.opacity).abs() < 1e-6);
    assert_eq!(back.pill_width_dip, a.pill_width_dip);
    assert_eq!(back.pill_height_dip, a.pill_height_dip);
    assert_eq!(back.line_thickness_px, a.line_thickness_px);
    assert_eq!(back.line_width_dip, a.line_width_dip);
    assert_eq!(Appearance::default().to_registry().opacity_pct, 80);
}

#[test]
fn to_registry_clamps_first() {
    let d = Appearance { opacity: f32::NAN, pill_width_dip: 5000.0, ..Appearance::default() }.to_registry();
    assert_eq!(d.opacity_pct, 80);
    assert_eq!(d.pill_width, 200);
}

#[test]
fn middle_brightness_keeps_the_theme_and_white_ink() {
    for c in PillColor::ALL {
        let (rgb, a) = pill_fill(c, 0.8, 0.5);
        if !c.is_glass() {
            assert_eq!((rgb, a), (c.rgb(), 0.8));
        }
        assert!(!dark_ink(rgb, a), "{c:?}");
    }
}

#[test]
fn bright_themes_switch_to_dark_ink_and_dark_ones_stay_white() {
    for c in PillColor::ALL {
        for opacity in [0.5, 0.8, 1.0] {
            let (rgb, a) = pill_fill(c, opacity, 1.0);
            assert!(dark_ink(rgb, a), "{c:?} {opacity}: bright");
            let (rgb, a) = pill_fill(c, opacity, 0.0);
            assert!(!dark_ink(rgb, a), "{c:?} {opacity}: dark");
        }
    }
}
#[test]
fn open_panel_shows_a_quarter_of_what_the_pill_lets_through() {
    use windypill_core::appearance::panel_alpha;
    let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} != {b}");
    near(panel_alpha(0.73, 0.0), 0.73);
    near(panel_alpha(0.73, 1.0), 0.9325);
    near(panel_alpha(0.5, 1.0), 0.875);
    near(panel_alpha(1.0, 1.0), 1.0);
    assert!(panel_alpha(0.73, 0.5) > 0.73 && panel_alpha(0.73, 0.5) < 0.9325);
    near(panel_alpha(0.73, 3.0), 0.9325);
    near(panel_alpha(0.73, f32::NAN), 0.73);
}

use windypill_core::appearance::{Appearance, AppearanceDwords, PillColor};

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
    assert_eq!(PillColor::from_index(5), PillColor::Black);
    assert_eq!(PillColor::from_index(u32::MAX), PillColor::Black);
}

#[test]
fn labels() {
    let labels: Vec<_> = PillColor::ALL.iter().map(|c| c.label()).collect();
    assert_eq!(labels, ["Đen", "Than chì", "Xanh đêm", "Tím than", "Rêu"]);
}

#[test]
fn missing_registry_values_use_defaults() {
    assert_eq!(Appearance::from_registry(None, None, None, None, None, None, None), Appearance::default());
}

#[test]
fn registry_values_are_clamped() {
    let a = Appearance::from_registry(Some(7), Some(99), Some(500), Some(0), Some(1000), Some(0), Some(5));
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
    );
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

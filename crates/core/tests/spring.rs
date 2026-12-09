use windypill_core::spring::*;
fn spec() -> SpringSpec { SpringSpec::default() }

#[test] fn starts_at_zero() { assert_eq!(spring_value(spec(), 0.0), 0.0); }

#[test]
fn progress_starts_at_from_and_ends_exactly_at_to() {
    let spec = SpringSpec::default();
    assert_eq!(spring_progress(spec, 0.2, 1.0, 0.0), (0.2, false));
    assert_eq!(spring_progress(spec, 0.2, 1.0, spec.duration_s), (1.0, true));
    assert_eq!(spring_progress(spec, 1.0, 0.0, 5.0), (0.0, true));
}

#[test]
fn progress_overshoots_a_little() {
    let spec = SpringSpec::default();
    let peak = (0..450).map(|i| spring_progress(spec, 0.0, 1.0, i as f64 / 1000.0).0).fold(0.0f32, f32::max);
    assert!(peak > 1.01 && peak < 1.06, "peak {peak}");
}

/// Khung cuối (60 Hz) không được nhảy: dashboard rộng hơn pill hơn 400 DIP nên lệch 0,25% là đã thấy.
#[test]
fn last_frame_lands_softly() {
    for (damping_ratio, duration_s) in [(0.72, 0.50), (0.92, 0.34), (0.88, 0.38), (0.7, 0.45)] {
        let spec = SpringSpec { damping_ratio, duration_s };
        let last = spring_progress(spec, 0.0, 1.0, duration_s - 1.0 / 60.0).0;
        assert!((last - 1.0).abs() < 0.0025, "{damping_ratio}: {last}");
    }
}

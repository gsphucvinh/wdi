use windypill_core::spring::*;
fn spec() -> SpringSpec { SpringSpec::default() }

#[test] fn starts_at_zero() { assert_eq!(spring_value(spec(), 0.0), 0.0); }
#[test] fn nine_segments_for_eight() { assert_eq!(spring_segments(spec(), 8).len(), 9); }
#[test] fn segments_start_at_zero() { assert!(eval_segments(&spring_segments(spec(), 8), 0.0).abs() < 1e-6); }
#[test] fn segments_end_exactly_at_one() { assert_eq!(eval_segments(&spring_segments(spec(), 8), 0.45), 1.0); }
#[test] fn overshoot_present_but_small() {
    let s = spring_segments(spec(), 8);
    let max = (0..=200).map(|i| eval_segments(&s, 0.45 * i as f64 / 200.0)).fold(f64::MIN, f64::max);
    assert!(max > 1.0 && max <= 1.05, "max = {max}");
}
#[test] fn segments_track_analytic_curve() {
    let s = spring_segments(spec(), 8);
    for i in 0..50 { let t = 0.44 * i as f64 / 49.0; assert!((eval_segments(&s, t) - spring_value(spec(), t)).abs() < 0.01, "t={t}"); }
}
#[test] fn scaled_segments_hit_target() {
    let s = scale_segments(&spring_segments(spec(), 8), 136.0, 16.0);
    assert!((eval_segments(&s, 0.0) - 136.0).abs() < 1e-3);
    assert!((eval_segments(&s, 0.45) - 16.0).abs() < 1e-3);
}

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

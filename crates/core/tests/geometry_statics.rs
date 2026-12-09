//! Đổi trạng thái toàn cục của hình học (đếm ngược, giờ kèm ngày): file riêng nên không chạy song song với test khác.

#[test]
fn countdown_widens_idle_pill_and_back() {
    use windypill_core::geometry::{set_clock_wide, set_timer_ext_dip, shape_idle_for, timer_ext_dip, TIMER_EXT_DIP};
    use windypill_core::appearance::Appearance;
    let a = Appearance::default();
    let base = shape_idle_for(&a).w;
    set_timer_ext_dip(true);
    assert_eq!(timer_ext_dip(), TIMER_EXT_DIP);
    assert!(shape_idle_for(&a).w > base);
    set_clock_wide(true);
    assert!(shape_idle_for(&a).w >= a.pill_width_dip + TIMER_EXT_DIP - 0.5, "giờ kèm ngày: vùng đồng hồ không bị co");
    set_clock_wide(false);
    set_timer_ext_dip(false);
    assert_eq!(shape_idle_for(&a).w, base);

    // Pill đang mở rộng 380 thì bật đếm ngược (438): hàng 1 bám mép đang vẽ, không nhảy sang chỗ cuối.
    use windypill_core::geometry::{expanded_w_dip, row_width_dip, set_row_floor_dip};
    set_timer_ext_dip(true);
    assert_eq!(row_width_dip(380.0), expanded_w_dip());
    set_row_floor_dip(Some(380.0));
    assert_eq!(row_width_dip(380.0), 380.0);
    assert_eq!(row_width_dip(400.0), 400.0);
    set_row_floor_dip(None);
    assert_eq!(row_width_dip(380.0), expanded_w_dip());
    set_timer_ext_dip(false);
}
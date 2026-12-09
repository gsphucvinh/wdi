//! Đồng hồ ở tâm viên thuốc khi mở. File riêng (một test) vì phải đặt trạng thái hình học toàn cục.

use windypill_core::geometry::{
    app_pitch, apps_region, badge_ext_for, clock_rect_for, countdown_rect, pill_rect, row_width_dip, expanded_w_dip, set_badge_ext_dip, set_clock_wide, set_timer_ext_dip,
    shape_expanded, shape_idle_for, shape_panel, sys_icon_slot_w, APPS_VISIBLE, APP_ICON_GAP_DIP, CLOCK_HALF_DIP, CLOCK_HALF_WIDE_DIP,
    DASHBOARD_WIDTH_DIP, Shape,
};
use windypill_core::appearance::Appearance;

#[test]
fn open_clock_stays_at_pill_centre_and_clear_of_both_groups() {
    for s in [1.0, 1.25, 1.5] {
        for badges in [0, 1, 3] {
            for timer in [false, true] {
                for wide in [false, true] {
                    set_badge_ext_dip(badge_ext_for(badges));
                    set_timer_ext_dip(timer);
                    set_clock_wide(wide);
                    let case = format!("scale={s} badges={badges} timer={timer} wide={wide}");
                    let idle = shape_idle_for(&Appearance::default());
                    let half = if wide { CLOCK_HALF_WIDE_DIP } else { CLOCK_HALF_DIP } * s;
                    for open in [shape_expanded(), Shape { w: DASHBOARD_WIDTH_DIP, ..shape_panel(100.0) }] {
                        let pill = pill_rect(open, s, false).0;
                        let clock = clock_rect_for(idle, open, s);
                        let cx = (clock.left + clock.right) / 2.0;
                        assert!((cx - (pill.left + pill.right) / 2.0).abs() <= 1.0, "{case}: lệch tâm {cx}");
                        // Bên trái đủ chỗ cho 5 icon app; bên phải 4 icon hệ thống không đè chữ giờ / đếm ngược.
                        let region = apps_region(idle, open, s);
                        let five = APPS_VISIBLE as i32 * app_pitch(s) - (APP_ICON_GAP_DIP * s).round() as i32;
                        assert!(region.width() >= five && (region.right as f32) <= cx - half, "{case}: {region:?}");
                        // Đúng bề rộng hàng 1 mà khung vẽ dùng.
                        let row_w = row_width_dip(open.w);
                        let sys_left = sys_icon_slot_w(0, 4, s, row_w).left as f32;
                        let sys_right = sys_icon_slot_w(3, 4, s, row_w).right as f32;
                        assert!(sys_right <= pill.right && region.left as f32 >= pill.left, "{case}: tràn mép {sys_right} > {}", pill.right);
                        assert!(open.w + 0.5 >= expanded_w_dip(), "{case}: cụm app không nhận chuột");
                        let used = if timer { countdown_rect(idle, open, s).right } else { cx + half };
                        assert!(used <= sys_left, "{case}: {used} > {sys_left}");
                    }
                }
            }
        }
    }
}

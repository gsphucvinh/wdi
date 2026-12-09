use windypill_core::appearance::Appearance;
use windypill_core::auto_hide::{Activity, AutoHide, Cmd};
use windypill_core::geometry::*;
use windypill_core::island_anim::{clock_alpha, pill_alpha};

const IDLE: Activity = Activity { pointer: false, open: false, text_focus: false, dragging: false, menu_open: false, recording: false };
const POINTER: Activity = Activity { pointer: true, ..IDLE };

/// Island đang hiện, ở idle, không tương tác.
fn shown(auto_hide: bool) -> (AutoHide, Vec<Cmd>) {
    let mut m = AutoHide::new(auto_hide);
    let mut c = m.set_visible(true);
    c.extend(m.observe(false, false, IDLE));
    (m, c)
}

/// Island (giả) làm theo lệnh rồi báo lại trạng thái: vào/rời vạch.
fn follow(m: &mut AutoHide, cmds: &[Cmd], a: Activity) -> Vec<Cmd> {
    let line = if cmds.contains(&Cmd::EnterLine) {
        true
    } else if cmds.contains(&Cmd::LeaveLine) {
        false
    } else {
        m.is_line()
    };
    m.observe(line, false, a)
}

/// Đưa về vạch qua timer 2 s.
fn to_line(m: &mut AutoHide) {
    assert!(m.collapse_armed());
    let c = m.collapse_elapsed();
    assert_eq!(c, vec![Cmd::EnterLine]);
    assert!(follow(m, &c, IDLE).is_empty());
    assert!(m.is_line());
}

#[test]
fn idle_collapses_after_two_seconds_without_interaction() {
    let (mut m, c) = shown(true);
    assert_eq!(c, vec![Cmd::ArmCollapse]);
    assert_eq!(m.collapse_elapsed(), vec![Cmd::EnterLine]);
    assert!(m.is_line() && !m.collapse_armed());
}

#[test]
fn no_line_when_auto_hide_off() {
    let (mut m, c) = shown(false);
    assert!(c.is_empty());
    // Timer lạc (không đặt): bỏ qua.
    assert!(m.collapse_elapsed().is_empty());
    assert!(!m.is_line());
}

#[test]
fn interaction_cancels_and_rearms_when_it_ends() {
    let (mut m, _) = shown(true);
    assert_eq!(m.observe(false, false, POINTER), vec![Cmd::CancelCollapse]);
    // Timer đã huỷ mà WM_TIMER vẫn tới: không thu.
    assert!(m.collapse_elapsed().is_empty());
    assert!(!m.is_line());
    // Tương tác kết thúc: đếm lại 2 s từ đầu.
    assert_eq!(m.observe(false, false, IDLE), vec![Cmd::ArmCollapse]);
    // Không đổi gì: không đặt lại.
    assert!(m.observe(false, false, IDLE).is_empty());
    assert_eq!(m.collapse_elapsed(), vec![Cmd::EnterLine]);
}

#[test]
fn panel_text_field_drag_and_menu_block_collapse() {
    for a in [
        Activity { open: true, ..IDLE },
        Activity { text_focus: true, ..IDLE },
        Activity { dragging: true, ..IDLE },
        Activity { menu_open: true, ..IDLE },
        POINTER,
    ] {
        let (mut m, _) = shown(true);
        assert_eq!(m.observe(false, false, a), vec![Cmd::CancelCollapse], "{a:?}");
        assert!(m.collapse_elapsed().is_empty(), "{a:?}");
        assert!(!m.is_line(), "{a:?}");
        assert_eq!(m.observe(false, false, IDLE), vec![Cmd::ArmCollapse], "{a:?}");
    }
}

#[test]
fn resting_on_line_300ms_reveals_idle() {
    let (mut m, _) = shown(true);
    to_line(&mut m);
    assert_eq!(m.observe(true, true, POINTER), vec![Cmd::ArmReveal]);
    // Chuột di chuyển trên vạch: không đặt lại.
    assert!(m.observe(true, true, POINTER).is_empty());
    assert_eq!(m.reveal_elapsed(), vec![Cmd::LeaveLine]);
    assert!(!m.is_line());
    // Chuột vẫn ở trên viên thuốc: không đếm 2 s.
    assert!(m.observe(false, false, POINTER).is_empty());
    // Rời: đếm 2 s.
    assert_eq!(m.observe(false, false, IDLE), vec![Cmd::ArmCollapse]);
}

#[test]
fn leaving_the_line_before_300ms_keeps_line() {
    let (mut m, _) = shown(true);
    to_line(&mut m);
    assert_eq!(m.observe(true, true, POINTER), vec![Cmd::ArmReveal]);
    assert_eq!(m.observe(true, false, IDLE), vec![Cmd::CancelReveal]);
    // WM_TIMER lạc sau khi huỷ: vẫn là vạch.
    assert!(m.reveal_elapsed().is_empty());
    assert!(m.is_line() && !m.collapse_armed());
}

#[test]
fn turning_auto_hide_off_on_line_reveals_immediately() {
    let (mut m, _) = shown(true);
    to_line(&mut m);
    assert_eq!(m.set_auto_hide(false), vec![Cmd::LeaveLine]);
    assert!(follow(&mut m, &[Cmd::LeaveLine], IDLE).is_empty());
    assert!(!m.is_line() && !m.collapse_armed());
    // Bật lại: đếm 2 s.
    assert_eq!(m.set_auto_hide(true), vec![Cmd::ArmCollapse]);
}

#[test]
fn turning_auto_hide_off_while_counting_cancels() {
    let (mut m, _) = shown(true);
    assert_eq!(m.set_auto_hide(false), vec![Cmd::CancelCollapse]);
}

#[test]
fn fullscreen_enters_line_immediately_even_without_auto_hide() {
    let (mut m, _) = shown(false);
    assert_eq!(m.set_fullscreen(true), vec![Cmd::EnterLine]);
    assert!(m.is_line());
    // Cả khi đang tương tác (bảng mở): vẫn vào vạch.
    let (mut m, _) = shown(false);
    m.observe(false, false, Activity { open: true, text_focus: true, ..IDLE });
    assert_eq!(m.set_fullscreen(true), vec![Cmd::EnterLine]);
}

#[test]
fn during_fullscreen_auto_hide_rules_apply() {
    let (mut m, _) = shown(false);
    let c = m.set_fullscreen(true);
    follow(&mut m, &c, IDLE);
    // Rê 300 ms → idle.
    assert_eq!(m.observe(true, true, POINTER), vec![Cmd::ArmReveal]);
    let c = m.reveal_elapsed();
    assert_eq!(c, vec![Cmd::LeaveLine]);
    assert!(follow(&mut m, &c, POINTER).is_empty());
    // Hết tương tác 2 s → vạch.
    assert_eq!(m.observe(false, false, IDLE), vec![Cmd::ArmCollapse]);
    assert_eq!(m.collapse_elapsed(), vec![Cmd::EnterLine]);
}

#[test]
fn fullscreen_ends_without_auto_hide_returns_to_idle() {
    let (mut m, _) = shown(false);
    m.set_fullscreen(true);
    assert_eq!(m.set_fullscreen(false), vec![Cmd::LeaveLine]);
    assert!(!m.is_line() && !m.collapse_armed());
    // Đang ở idle (đã rê ra) với timer 2 s chạy: hết toàn màn hình thì huỷ.
    let (mut m, _) = shown(false);
    let c = m.set_fullscreen(true);
    follow(&mut m, &c, IDLE);
    m.observe(true, true, POINTER);
    let c = m.reveal_elapsed();
    follow(&mut m, &c, IDLE);
    assert!(m.collapse_armed());
    assert_eq!(m.set_fullscreen(false), vec![Cmd::CancelCollapse]);
}

#[test]
fn fullscreen_ends_with_auto_hide_keeps_line() {
    let (mut m, _) = shown(true);
    let c = m.set_fullscreen(true);
    assert_eq!(c, vec![Cmd::EnterLine, Cmd::CancelCollapse]);
    follow(&mut m, &c, IDLE);
    assert!(m.set_fullscreen(false).is_empty());
    assert!(m.is_line());
}

#[test]
fn hidden_island_stops_timers_and_ignores_fullscreen() {
    let (mut m, _) = shown(true);
    assert_eq!(m.set_visible(false), vec![Cmd::CancelCollapse]);
    assert!(m.set_fullscreen(true).is_empty());
    assert!(!m.is_line());
    m.set_fullscreen(false);
    // Hiện lại: idle, đếm 2 s.
    assert_eq!(m.set_visible(true), vec![Cmd::ArmCollapse]);
    // Ẩn khi đang ở vạch (` + Space): về idle, timer hiện lại tắt.
    to_line(&mut m);
    m.observe(true, true, POINTER);
    assert!(m.reveal_armed());
    assert_eq!(m.set_visible(false), vec![Cmd::CancelReveal]);
    assert!(!m.is_line());
}

#[test]
fn island_leaving_line_on_its_own_is_observed() {
    // App mở rộng thẳng từ vạch (vd. set_state): máy nhận ra qua observe.
    let (mut m, _) = shown(true);
    to_line(&mut m);
    assert!(m.observe(false, false, Activity { open: true, ..IDLE }).is_empty());
    assert!(!m.is_line());
    assert_eq!(m.observe(false, false, IDLE), vec![Cmd::ArmCollapse]);
}

#[test]
fn line_shape_geometry() {
    let a = Appearance::default();
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let s = shape_line(&a, scale);
        let (r, rad) = pill_rect(s, scale, true);
        assert_eq!(r.top, 0.0, "scale {scale}");
        assert_eq!(r.height(), 4.0, "thickness is physical px at scale {scale}");
        assert!((rad - 2.0).abs() < 1e-4, "radius = half height at scale {scale}");
        assert!((r.width() - (128.0 * scale).round()).abs() <= 1.0, "scale {scale}");
        // Căn giữa ngang như viên thuốc idle.
        let (idle, _) = pill_at(0.0, scale);
        assert!(((r.left + r.right) - (idle.left + idle.right)).abs() <= 1.0, "scale {scale}");
    }
    let thick = Appearance { line_thickness_px: 8, line_width_dip: 200.0, ..a };
    let (r, rad) = pill_rect(shape_line(&thick, 1.5), 1.5, true);
    assert_eq!((r.top, r.height(), r.width()), (0.0, 8.0, 300.0));
    assert!((rad - 4.0).abs() < 1e-4);
}

#[test]
fn line_moves_from_top_edge_to_idle_position() {
    let line = shape_line(&Appearance::default(), 1.25);
    let idle = shape_idle();
    let top = |t: f32| pill_rect(lerp_shape(line, idle, t), 1.25, false).0.top;
    assert_eq!(top(0.0), 0.0);
    assert_eq!(top(1.0), 4.0);
    assert!(top(0.5) > 0.0 && top(0.5) < 4.0);
    // Spring vượt 1 hay dưới 0: không vượt mép trên, không xuống quá vị trí idle.
    assert_eq!(top(1.05), 4.0);
    assert_eq!(top(-0.05), 0.0);
}

#[test]
fn line_hit_test_is_only_the_line() {
    let s = shape_line(&Appearance::default(), 1.0);
    let (r, _) = pill_rect(s, 1.0, true);
    let cx = ((r.left + r.right) / 2.0) as i32;
    assert_eq!(hit_test_shown(cx, 0, PillState::Line, s, 1.0, &[], 0, None), Hit::Pill);
    assert_eq!(hit_test_shown(cx, 3, PillState::Line, s, 1.0, &[], 0, None), Hit::Pill);
    // Dưới vạch (chỗ viên thuốc idle sẽ ở): không trúng.
    assert_eq!(hit_test_shown(cx, 10, PillState::Line, s, 1.0, &[], 0, None), Hit::Transparent);
    assert_eq!(hit_test_shown(r.left as i32 - 5, 1, PillState::Line, s, 1.0, &[], 0, None), Hit::Transparent);
    // Vùng nhận chuột (cửa sổ) chỉ cao vài px.
    let (region, _) = input_region(s, 1.0);
    assert_eq!(region.top, 0);
    assert!(region.bottom <= 6, "{region:?}");
}

#[test]
fn line_has_no_text_no_shadow() {
    let line = shape_line(&Appearance::default(), 1.0);
    assert_eq!(clock_alpha(line), 0.0);
    assert_eq!(pill_alpha(line), 0.0);
    assert_eq!(clock_alpha(shape_idle()), 1.0);
    assert_eq!(pill_alpha(shape_idle()), 1.0);
    // Vào vạch bị huỷ ngay (hình mới đi 2%): đồng hồ gần như không đổi.
    assert!(clock_alpha(lerp_shape(shape_idle(), line, 0.02)) > 0.99);
}

#[test]
fn recording_keeps_the_pill_visible() {
    assert!(Activity { recording: true, ..IDLE }.busy());
}

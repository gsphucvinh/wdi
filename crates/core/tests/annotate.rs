use windypill_core::annotate::*;
use windypill_core::image_edit::*;

fn white(w: u32, h: u32) -> Picture {
    Picture::new(w, h, vec![255; (w * h * 4) as usize]).unwrap()
}

fn pixel(p: &Picture, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * p.w + x) * 4) as usize;
    [p.px[i], p.px[i + 1], p.px[i + 2], p.px[i + 3]]
}

/// Chữ giả: mỗi ký tự rộng 8 điểm, cao `px`, phủ kín.
fn fake_text() -> Rasterizer {
    Box::new(|text: &str, px: f32| {
        let (w, h) = (text.chars().count() as u32 * 8, px as u32);
        Some(Coverage { w, h, a: vec![255; (w * h) as usize] })
    })
}

fn editor() -> Editor {
    let mut e = Editor::new(white(100, 100));
    e.set_rasterizer(fake_text());
    e
}

fn draw(e: &mut Editor, from: (f32, f32), to: (f32, f32)) {
    e.drag_start(from, 2.0);
    e.drag_to(to);
    e.drag_end();
}

/// Đỏ trong PALETTE[0] = #FF3B30, điểm BGRA.
const RED: [u8; 4] = [0x30, 0x3B, 0xFF, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

#[test]
fn a_pen_stroke_paints_the_picture_and_can_be_undone() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Pen));
    e.command(Cmd::Size(8));
    draw(&mut e, (10.0, 50.0), (90.0, 50.0));
    assert_eq!(pixel(e.picture(), 50, 50), RED);
    assert_eq!(pixel(e.picture(), 50, 20), WHITE);
    assert!(e.dirty());
    e.command(Cmd::Undo);
    assert_eq!(pixel(e.picture(), 50, 50), WHITE);
    assert!(!e.dirty());
    e.command(Cmd::Redo);
    assert_eq!(pixel(e.picture(), 50, 50), RED);
}

#[test]
fn a_frame_draws_only_its_outline() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (20.0, 20.0), (80.0, 80.0));
    assert_eq!(pixel(e.picture(), 50, 20), RED);
    assert_eq!(pixel(e.picture(), 20, 50), RED);
    assert_eq!(pixel(e.picture(), 50, 50), WHITE, "inside stays untouched");
}

#[test]
fn an_ellipse_touches_the_four_sides_but_not_the_corners() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Ellipse));
    draw(&mut e, (10.0, 10.0), (90.0, 90.0));
    assert_eq!(pixel(e.picture(), 50, 10), RED);
    assert_eq!(pixel(e.picture(), 90, 50), RED);
    assert_eq!(pixel(e.picture(), 11, 11), WHITE);
    assert_eq!(pixel(e.picture(), 50, 50), WHITE);
}

#[test]
fn an_arrow_has_a_shaft_and_a_head_at_the_end() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Arrow));
    e.command(Cmd::Size(8));
    draw(&mut e, (10.0, 50.0), (90.0, 50.0));
    assert_eq!(pixel(e.picture(), 50, 50), RED, "shaft");
    assert_eq!(pixel(e.picture(), 90, 50), RED, "tip");
    let beside_tip = (60..90).any(|x| pixel(e.picture(), x, 44) == RED);
    assert!(beside_tip, "head spreads sideways near the tip");
    assert_eq!(pixel(e.picture(), 20, 44), WHITE, "tail has no head");
}

#[test]
fn a_highlight_is_see_through() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Highlight));
    e.command(Cmd::Color(1));
    draw(&mut e, (10.0, 50.0), (90.0, 50.0));
    let p = pixel(e.picture(), 50, 50);
    assert_ne!(p, WHITE);
    assert_ne!(p, [0x0A, 0xD6, 0xFF, 255], "not the solid colour");
    assert_eq!(p[3], 255);
}

#[test]
fn blur_flattens_a_region_into_blocks() {
    let mut px = Vec::new();
    for y in 0..100u32 {
        for x in 0..100u32 {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            px.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let mut e = Editor::new(Picture::new(100, 100, px).unwrap());
    e.command(Cmd::Tool(Tool::Blur));
    draw(&mut e, (0.0, 0.0), (40.0, 40.0));
    let a = pixel(e.picture(), 1, 1);
    assert_eq!(a, pixel(e.picture(), 2, 1), "one block shares one colour");
    assert_ne!(a[0], 0);
    assert_ne!(a[0], 255);
    assert_eq!(pixel(e.picture(), 60, 60)[0] == 0 || pixel(e.picture(), 60, 60)[0] == 255, true, "outside is intact");
}

#[test]
fn numbers_count_up_and_reuse_the_smallest_free_one() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Number));
    e.command(Cmd::Size(20));
    for x in [20.0, 50.0, 80.0] {
        draw(&mut e, (x, 50.0), (x, 50.0));
    }
    let numbers = |e: &Editor| -> Vec<u32> {
        e.notes().iter().filter_map(|n| if let Shape::Number { n, .. } = n.shape { Some(n) } else { None }).collect()
    };
    assert_eq!(numbers(&e), vec![1, 2, 3]);
    assert_eq!(pixel(e.picture(), 60, 50), RED, "disc is painted");
    // Bỏ số 2 rồi đặt tiếp: được số 2 chứ không phải 4.
    e.command(Cmd::Tool(Tool::Number)); // tắt công cụ → chế độ chọn
    draw(&mut e, (50.0, 50.0), (50.0, 50.0));
    assert!(e.has_selection());
    e.command(Cmd::Delete);
    e.command(Cmd::Tool(Tool::Number));
    draw(&mut e, (50.0, 80.0), (50.0, 80.0));
    let mut now = numbers(&e);
    now.sort_unstable();
    assert_eq!(now, vec![1, 2, 3]);
}

#[test]
fn a_click_without_dragging_places_no_shape_and_no_undo_step() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (30.0, 30.0), (30.0, 30.0));
    assert!(e.notes().is_empty());
    assert!(!e.can_undo());
    assert!(!e.dirty());
}

#[test]
fn placed_notes_can_be_selected_moved_and_deleted() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (20.0, 20.0), (60.0, 60.0));
    e.command(Cmd::Tool(Tool::Rect)); // tắt công cụ → chế độ chọn
    assert_eq!(e.mode(), Mode::View);
    // Bấm vào ruột khung cũng chọn được; kéo sang phải 20 điểm.
    draw(&mut e, (40.0, 40.0), (60.0, 40.0));
    assert_eq!(pixel(e.picture(), 30, 20), WHITE, "left part of the old top edge is empty");
    assert_eq!(pixel(e.picture(), 70, 20), RED, "frame now spans 40..80");
    assert!(e.has_selection());
    assert!(e.outline().is_some());
    e.key(Key::Delete);
    assert!(e.notes().is_empty());
    assert_eq!(pixel(e.picture(), 70, 20), WHITE);
    e.command(Cmd::Undo);
    assert_eq!(e.notes().len(), 1, "deleting is one undo step");
    assert_eq!(pixel(e.picture(), 70, 20), RED);
    e.command(Cmd::Undo);
    assert_eq!(pixel(e.picture(), 70, 20), WHITE, "moving is another");
    assert_eq!(pixel(e.picture(), 30, 20), RED);
    e.command(Cmd::Undo);
    assert!(e.notes().is_empty());
}

#[test]
fn clicking_empty_space_deselects() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (20.0, 20.0), (60.0, 60.0));
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (40.0, 40.0), (40.0, 40.0));
    assert!(e.has_selection());
    draw(&mut e, (90.0, 90.0), (90.0, 90.0));
    assert!(!e.has_selection());
    e.command(Cmd::Undo);
    assert!(e.notes().is_empty(), "selecting made no undo step: one undo removes the frame");
}

#[test]
fn picking_a_colour_recolours_the_selected_note_only() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (20.0, 20.0), (60.0, 60.0));
    e.command(Cmd::Color(3)); // chưa chọn gì: chỉ đổi màu cho lần vẽ sau
    assert_eq!(pixel(e.picture(), 40, 20), RED);
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (40.0, 40.0), (40.0, 40.0));
    e.command(Cmd::Color(2));
    assert_eq!(pixel(e.picture(), 40, 20), [0x58, 0xD1, 0x30, 255]);
    assert_eq!(e.color(), 2);
}

#[test]
fn typing_text_places_it_and_enter_commits() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Text));
    e.drag_start((10.0, 10.0), 2.0);
    e.drag_end();
    assert!(e.typing());
    for c in "Chào".chars() {
        e.type_char(c);
    }
    e.prepare();
    assert_eq!(pixel(e.picture(), 12, 12), RED, "glyph area is painted");
    e.key(Key::Backspace);
    e.type_char('o');
    assert!(e.caret().is_some());
    e.key(Key::Enter);
    assert!(!e.typing());
    assert_eq!(e.notes().len(), 1);
    match &e.notes()[0].shape {
        Shape::Text { text, .. } => assert_eq!(text, "Chào"),
        _ => panic!("not a text note"),
    }
    e.command(Cmd::Undo);
    assert!(e.notes().is_empty());
}

#[test]
fn shortcuts_do_not_fire_while_typing_and_empty_text_vanishes() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Text));
    e.drag_start((10.0, 10.0), 2.0);
    e.drag_end();
    assert_eq!(e.key(Key::Escape), None, "Esc ends typing, never closes");
    assert!(!e.typing());
    assert!(e.notes().is_empty());
    assert!(!e.can_undo());
    assert_eq!(e.mode(), Mode::Note(Tool::Text), "tool stays on");
    assert_eq!(e.key(Key::Escape), None);
    assert_eq!(e.mode(), Mode::View);
    assert_eq!(e.key(Key::Escape), Some(Effect::Close));
}

#[test]
fn changing_geometry_bakes_the_notes_in_and_undo_brings_them_back() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (0.0, 0.0), (50.0, 50.0));
    e.command(Cmd::FlipHorizontal);
    assert!(e.notes().is_empty(), "now part of the picture");
    assert_eq!(pixel(e.picture(), 99, 25), RED, "flipped to the right edge");
    e.command(Cmd::Undo);
    assert_eq!(e.notes().len(), 1);
    assert_eq!(pixel(e.picture(), 0, 25), RED);
}

#[test]
fn the_note_row_fits_in_every_state() {
    let mut e = editor();
    for step in 0..3 {
        if step == 1 {
            e.command(Cmd::Tool(Tool::Rect));
            draw(&mut e, (10.0, 10.0), (40.0, 40.0));
            e.command(Cmd::Tool(Tool::Rect));
            draw(&mut e, (20.0, 20.0), (20.0, 20.0));
            assert!(e.has_selection());
        }
        if step == 2 {
            e.command(Cmd::Tool(Tool::Pen));
        }
        let all = buttons(&e, MIN_WIDTH);
        assert!(all.iter().any(|b| b.cmd == Cmd::Tool(Tool::Pen)));
        for (i, a) in all.iter().enumerate() {
            assert!(a.x >= 0.0 && a.x + a.w <= MIN_WIDTH, "{:?} fits", a.cmd);
            for b in &all[i + 1..] {
                let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{:?} overlaps {:?}", a.cmd, b.cmd);
            }
        }
    }
    let delete = buttons(&e, MIN_WIDTH).into_iter().any(|b| b.cmd == Cmd::Delete);
    assert!(!delete, "no Delete button without a selection");
}

#[test]
fn a_shared_base_is_not_copied_per_undo_step() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Pen));
    for i in 0..20 {
        draw(&mut e, (5.0, 5.0 + i as f32), (90.0, 5.0 + i as f32));
    }
    for _ in 0..20 {
        e.command(Cmd::Undo);
    }
    assert!(e.notes().is_empty());
    assert!(!e.dirty());
}

#[test]
fn big_pictures_start_with_bigger_sizes() {
    assert_eq!(unit(800, 600), 1.0);
    let small = Editor::new(white(100, 100));
    let big = Editor::new(white(4000, 100));
    assert_eq!(small.size(), Some(4));
    assert_eq!(big.size(), Some(16));
}

#[test]
fn the_eraser_removes_whole_notes_it_touches() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (5.0, 5.0), (30.0, 30.0));
    draw(&mut e, (60.0, 60.0), (90.0, 90.0));
    e.command(Cmd::Tool(Tool::Eraser));
    draw(&mut e, (1.0, 15.0), (15.0, 15.0));
    assert_eq!(e.notes().len(), 1);
    assert_eq!(pixel(e.picture(), 15, 5), WHITE);
    assert_eq!(pixel(e.picture(), 75, 60), RED);
    e.command(Cmd::Undo);
    assert_eq!(e.notes().len(), 2);
}

#[test]
fn the_eraser_can_rub_out_part_of_a_stroke_and_the_gap_moves_with_it() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Pen));
    e.command(Cmd::Size(8));
    draw(&mut e, (10.0, 50.0), (90.0, 50.0));
    e.command(Cmd::Tool(Tool::Eraser));
    e.command(Cmd::EraseWhole(false));
    e.command(Cmd::Size(20));
    draw(&mut e, (50.0, 30.0), (50.0, 70.0));
    assert_eq!(e.notes().len(), 1);
    assert_eq!(pixel(e.picture(), 50, 50), WHITE, "rubbed out");
    assert_eq!(pixel(e.picture(), 20, 50), RED, "the rest stays");
    e.command(Cmd::Select);
    draw(&mut e, (20.0, 50.0), (20.0, 70.0));
    assert_eq!(pixel(e.picture(), 50, 70), WHITE);
    assert_eq!(pixel(e.picture(), 20, 70), RED);
    e.command(Cmd::Undo);
    e.command(Cmd::Undo);
    assert_eq!(pixel(e.picture(), 50, 50), RED, "erasing is one undo step");
}

#[test]
fn erasing_a_blur_shows_the_original_again() {
    let mut px = Vec::new();
    for y in 0..100u32 {
        for x in 0..100u32 {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            px.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let mut e = Editor::new(Picture::new(100, 100, px).unwrap());
    e.command(Cmd::Tool(Tool::Blur));
    draw(&mut e, (0.0, 0.0), (40.0, 40.0));
    e.command(Cmd::Tool(Tool::Eraser));
    e.command(Cmd::EraseWhole(false));
    e.command(Cmd::Size(10));
    draw(&mut e, (20.0, 20.0), (20.0, 20.0));
    assert_eq!(pixel(e.picture(), 20, 20)[0], 0, "original checker is back");
    assert_ne!(pixel(e.picture(), 2, 2)[0], 0, "the rest stays blurred");
}

#[test]
fn clear_all_removes_every_note_in_one_step() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (5.0, 5.0), (30.0, 30.0));
    draw(&mut e, (60.0, 60.0), (90.0, 90.0));
    e.command(Cmd::ClearAll);
    assert!(e.notes().is_empty());
    e.command(Cmd::Undo);
    assert_eq!(e.notes().len(), 2);
}

#[test]
fn dragging_a_corner_resizes_the_selected_note() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (20.0, 20.0), (60.0, 60.0));
    e.command(Cmd::Select);
    draw(&mut e, (40.0, 40.0), (40.0, 40.0));
    let corner = e.handles(2.0).unwrap().corners.unwrap()[2];
    draw(&mut e, corner, (corner.0 + 20.0, corner.1 + 20.0));
    assert_eq!(pixel(e.picture(), 80, 50), RED, "right edge moved out");
    assert_eq!(pixel(e.picture(), 20, 50), RED, "left edge stayed");
    assert_eq!(pixel(e.picture(), 60, 50), WHITE);
    e.command(Cmd::Undo);
    assert_eq!(pixel(e.picture(), 60, 50), RED);
}

#[test]
fn an_arrow_is_reshaped_by_its_ends() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Arrow));
    draw(&mut e, (10.0, 50.0), (90.0, 50.0));
    e.command(Cmd::Select);
    draw(&mut e, (40.0, 50.0), (40.0, 50.0));
    let ends = e.handles(3.0).unwrap().ends.unwrap();
    draw(&mut e, ends[1], (50.0, 90.0));
    assert_eq!(pixel(e.picture(), 30, 70), RED);
    assert_eq!(pixel(e.picture(), 60, 50), WHITE);
}

#[test]
fn the_round_knob_rotates_a_note() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (30.0, 45.0), (70.0, 55.0));
    e.command(Cmd::Select);
    draw(&mut e, (50.0, 50.0), (50.0, 50.0));
    let (knob, _) = e.handles(2.0).unwrap().rotate.unwrap();
    draw(&mut e, knob, (80.0, 50.0));
    assert!((e.notes()[0].angle - std::f32::consts::FRAC_PI_2).abs() < 0.01);
    assert_eq!(pixel(e.picture(), 50, 30), RED, "now standing upright");
    assert_eq!(pixel(e.picture(), 30, 50), WHITE);
    assert!(e.notes()[0].hit((50.0, 35.0), 1.0), "clicks follow the rotation");
}

#[test]
fn shift_makes_squares_and_straight_lines() {
    let mut e = editor();
    e.set_shift(true);
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (10.0, 10.0), (60.0, 30.0));
    assert_eq!(e.notes()[0].frame(), (10.0, 10.0, 60.0, 60.0));
    e.command(Cmd::Tool(Tool::Pen));
    e.drag_start((10.0, 80.0), 2.0);
    e.drag_to((40.0, 95.0));
    e.drag_to((90.0, 84.0));
    e.drag_end();
    let f = e.notes()[1].frame();
    assert!((f.3 - f.1) < 0.01, "pen snaps to horizontal");
    e.command(Cmd::Tool(Tool::Arrow));
    draw(&mut e, (10.0, 10.0), (50.0, 46.0));
    let (a, b) = e.notes()[2].ends().unwrap();
    assert!(((b.0 - a.0) - (b.1 - a.1)).abs() < 0.01, "45 degrees");
}

#[test]
fn arrow_keys_change_the_thickness_while_drawing() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    e.drag_start((20.0, 20.0), 2.0);
    e.drag_to((60.0, 60.0));
    e.key(Key::Up);
    e.key(Key::Up);
    e.key(Key::Up);
    e.key(Key::Down);
    e.drag_to((70.0, 70.0));
    e.drag_end();
    assert_eq!(e.notes()[0].size, 6);
    assert_eq!(e.size(), Some(6), "the next shape uses it too");
    e.command(Cmd::Undo);
    assert!(e.notes().is_empty(), "still one undo step");
}

#[test]
fn sizes_can_be_typed_and_stay_within_limits() {
    let mut e = editor();
    e.command(Cmd::SizeField);
    e.key(Key::Digit(1));
    e.key(Key::Digit(5));
    e.key(Key::Enter);
    assert_eq!(e.size(), Some(15));
    e.command(Cmd::Size(500));
    assert_eq!(e.size(), Some(100));
    e.command(Cmd::Size(0));
    assert_eq!(e.size(), Some(1), "hair-thin lines are allowed");
    e.command(Cmd::Tool(Tool::Text));
    e.command(Cmd::Size(1));
    assert_eq!(e.size(), Some(8), "smallest text");
    e.command(Cmd::SizeField);
    assert_eq!(e.key(Key::Escape), None, "Esc only cancels typing the number");
    assert_eq!(e.mode(), Mode::Note(Tool::Text));
}

/// Logo xanh lá đặc, cỡ `w`×`h`.
fn logo(w: u32, h: u32, alpha: u8) -> Picture {
    Picture::new(w, h, [0, 255, 0, alpha].repeat((w * h) as usize)).unwrap()
}

#[test]
fn a_placed_picture_is_selected_and_keeps_its_transparency() {
    let mut e = editor();
    e.place_image(logo(10, 10, 255));
    assert!(e.has_selection());
    assert_eq!(e.mode(), Mode::View);
    assert_eq!(pixel(e.picture(), 50, 50), [0, 255, 0, 255]);
    assert_eq!(pixel(e.picture(), 30, 30), WHITE);
    for _ in 0..5 {
        e.command(Cmd::Opacity(-1));
    }
    assert_eq!(e.opacity(), Some(50));
    let p = pixel(e.picture(), 50, 50);
    assert!(p[0] > 110 && p[0] < 145 && p[1] == 255, "half see-through: {p:?}");
    let mut clear = editor();
    clear.place_image(logo(10, 10, 0));
    assert_eq!(pixel(clear.picture(), 50, 50), WHITE);
}

#[test]
fn a_big_picture_is_shrunk_and_resizing_keeps_its_shape() {
    let mut e = editor();
    e.place_image(logo(400, 200, 255));
    let f = e.notes()[0].frame();
    assert_eq!((f.2 - f.0, f.3 - f.1), (40.0, 20.0));
    let corner = e.handles(2.0).unwrap().corners.unwrap()[2];
    draw(&mut e, corner, (corner.0 + 20.0, corner.1));
    let f = e.notes()[0].frame();
    assert!(((f.2 - f.0) / (f.3 - f.1) - 2.0).abs() < 0.01);
    assert!(f.2 - f.0 > 55.0);
}

#[test]
fn the_buttons_fit_with_a_picture_selected_and_with_the_eraser() {
    let mut with_image = editor();
    with_image.place_image(logo(10, 10, 255));
    let mut erasing = editor();
    erasing.command(Cmd::Tool(Tool::Eraser));
    erasing.command(Cmd::EraseWhole(false));
    for e in [&with_image, &erasing] {
        let all = buttons(e, MIN_WIDTH);
        for (i, a) in all.iter().enumerate() {
            assert!(a.x >= 0.0 && a.x + a.w <= MIN_WIDTH, "{:?} fits", a.cmd);
            for b in &all[i + 1..] {
                let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{:?} overlaps {:?}", a.cmd, b.cmd);
            }
        }
    }
}

#[test]
fn the_window_icon_has_rounded_corners_and_a_white_glyph() {
    let icon = window_icon(32);
    assert_eq!((icon.w, icon.h), (32, 32));
    assert_eq!(pixel(&icon, 0, 0)[3], 0);
    assert_eq!(pixel(&icon, 16, 16)[3], 255);
    assert!(icon.px.chunks(4).any(|p| p == [255, 255, 255, 255]));
}
#[test]
fn the_eraser_drops_a_whole_number_label_and_its_number_is_reused() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Number));
    e.command(Cmd::Size(20));
    for x in [20.0, 50.0, 80.0] {
        draw(&mut e, (x, 50.0), (x, 50.0));
    }
    e.command(Cmd::Tool(Tool::Eraser));
    e.command(Cmd::EraseWhole(false));
    e.command(Cmd::Size(4));
    // Chỉ quẹt mép nhãn thứ ba.
    draw(&mut e, (92.0, 30.0), (92.0, 70.0));
    assert_eq!(e.notes().len(), 2, "the label is gone, not half erased");
    assert!(e.notes().iter().all(|n| n.holes.is_empty()));
    assert_eq!(pixel(e.picture(), 80, 50), WHITE);
    e.command(Cmd::Tool(Tool::Number));
    draw(&mut e, (50.0, 85.0), (50.0, 85.0));
    assert!(matches!(e.notes()[2].shape, Shape::Number { n: 3, .. }));
}

#[test]
fn options_open_beside_the_active_tool_on_the_same_row() {
    let mut e = editor();
    assert!(!buttons(&e, MIN_WIDTH).iter().any(|b| matches!(b.cmd, Cmd::Color(_) | Cmd::Size(_))), "nothing selected, nothing to tune");
    e.command(Cmd::Tool(Tool::Pen));
    let all = buttons(&e, MIN_WIDTH);
    let find = |cmd| all.iter().find(|b| b.cmd == cmd).unwrap();
    let (pen, arrow) = (find(Cmd::Tool(Tool::Pen)), find(Cmd::Tool(Tool::Arrow)));
    for cmd in [Cmd::Color(0), Cmd::SizeField, Cmd::Size(24)] {
        let b = find(cmd);
        assert_eq!(b.y, pen.y);
        assert!(b.x > pen.x && b.x < arrow.x, "{cmd:?} sits between the pen and the next tool");
    }
    assert_eq!(find(Cmd::Size(3)).label, "3px");
    assert!(pen.w > arrow.w, "only the active tool shows its name");
}

#[test]
fn every_tool_fits_the_narrowest_window() {
    let tools = [Tool::Pen, Tool::Arrow, Tool::Rect, Tool::Ellipse, Tool::Highlight, Tool::Text, Tool::Number, Tool::Blur, Tool::Eraser];
    for tool in tools {
        let mut e = editor();
        e.command(Cmd::Tool(tool));
        if tool == Tool::Eraser {
            e.command(Cmd::EraseWhole(false));
        }
        for b in buttons(&e, MIN_WIDTH).iter().filter(|b| b.y > TOOLBAR_H) {
            assert!(b.x + b.w <= MIN_WIDTH, "{tool:?}: {:?} ends at {}", b.cmd, b.x + b.w);
        }
    }
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    draw(&mut e, (10.0, 10.0), (60.0, 60.0));
    e.command(Cmd::Select);
    draw(&mut e, (30.0, 30.0), (30.0, 30.0));
    assert!(buttons(&e, MIN_WIDTH).iter().all(|b| b.x + b.w <= MIN_WIDTH));
}

#[test]
fn only_the_active_tool_and_its_options_form_the_open_group() {
    let mut e = editor();
    e.command(Cmd::Tool(Tool::Rect));
    let all = buttons(&e, MIN_WIDTH);
    let group: Vec<&Button> = all.iter().filter(|b| b.group).collect();
    assert_eq!(group[0].cmd, Cmd::Tool(Tool::Rect), "the group starts with its tool");
    assert!(group.iter().any(|b| b.cmd == Cmd::Color(0)));
    assert!(!group.iter().any(|b| matches!(b.cmd, Cmd::Tool(Tool::Pen) | Cmd::Tool(Tool::Ellipse))));
    let dividers = group.iter().filter(|b| b.divider).count();
    assert_eq!(dividers, 2, "colours and size are separate clusters");
    let sizes: Vec<u8> = group.iter().filter(|b| matches!(b.cmd, Cmd::Size(_))).map(|b| b.segment).collect();
    assert!(sizes.iter().all(|&s| s == sizes[0] && s != 0), "presets share one background");
}

#[test]
fn the_options_grow_out_of_their_tool() {
    let mut e = editor();
    let closed = buttons(&e, MIN_WIDTH);
    e.command(Cmd::Tool(Tool::Rect));
    let open = buttons(&e, MIN_WIDTH);
    let x = |list: &[Button], cmd| list.iter().find(|b| b.cmd == cmd).unwrap().x;
    let width = |t: f32| {
        let (_, span) = tween(&closed, &open, t);
        let (l, r) = span.unwrap();
        r - l
    };
    assert!(width(0.0) < width(0.5) && width(0.5) < width(1.0), "grows");
    let blur = Cmd::Tool(Tool::Blur);
    let (start, _) = tween(&closed, &open, 0.0);
    let (middle, _) = tween(&closed, &open, 0.4);
    let (done, _) = tween(&closed, &open, 1.0);
    assert_eq!(x(&start, blur), x(&closed, blur), "later tools start where they were");
    assert!(x(&middle, blur) > x(&closed, blur) && x(&middle, blur) < x(&open, blur));
    assert_eq!(x(&done, blur), x(&open, blur));
    assert_eq!(x(&done, Cmd::Color(0)), x(&open, Cmd::Color(0)));
}

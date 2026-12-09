use windypill_core::image_edit::*;

/// Ảnh `w`×`h`, mỗi điểm mang toạ độ của nó trong hai kênh đầu.
fn grid(w: u32, h: u32) -> Picture {
    let px = (0..h).flat_map(|y| (0..w).flat_map(move |x| [x as u8, y as u8, 0, 255])).collect();
    Picture::new(w, h, px).unwrap()
}

fn at(p: &Picture, x: u32, y: u32) -> (u8, u8) {
    let i = ((y * p.w + x) * 4) as usize;
    (p.px[i], p.px[i + 1])
}

#[test]
fn rejects_a_buffer_of_the_wrong_size() {
    assert!(Picture::new(2, 2, vec![0; 15]).is_none());
    assert!(Picture::new(0, 2, Vec::new()).is_none());
}

#[test]
fn crop_rotate_and_flip_move_the_right_pixels() {
    let p = grid(4, 3);
    let c = p.crop(1, 1, 2, 2);
    assert_eq!((c.w, c.h, at(&c, 0, 0), at(&c, 1, 1)), (2, 2, (1, 1), (2, 2)));
    let r = p.rotate_right();
    assert_eq!((r.w, r.h, at(&r, 0, 0), at(&r, 2, 0)), (3, 4, (0, 2), (0, 0)));
    let l = p.rotate_left();
    assert_eq!((l.w, l.h, at(&l, 0, 0)), (3, 4, (3, 0)));
    assert_eq!(at(&p.flip_horizontal(), 0, 0), (3, 0));
    assert_eq!(at(&p.flip_vertical(), 0, 0), (0, 2));
}

#[test]
fn resizing_averages_when_shrinking() {
    let p = Picture::new(2, 1, vec![0, 0, 0, 255, 200, 100, 50, 255]).unwrap();
    let s = p.resized(1, 1);
    assert_eq!(s.px, vec![100, 50, 25, 255]);
    let big = p.resized(4, 2);
    assert_eq!((big.w, big.h, big.px.len()), (4, 2, 32));
}

#[test]
fn view_fits_without_enlarging_and_zooms_around_the_cursor() {
    let mut v = View::default();
    let canvas = (800.0, 600.0);
    assert_eq!(v.scale(canvas, (400, 300)), 1.0);
    assert_eq!(v.scale(canvas, (1600, 600)), 0.5);
    let before = v.to_image((100.0, 100.0), canvas, (1600, 600));
    v.zoom_at((100.0, 100.0), 2.0, canvas, (1600, 600));
    let after = v.to_image((100.0, 100.0), canvas, (1600, 600));
    assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01);
    assert_eq!(v.scale(canvas, (1600, 600)), 1.0);
}

fn editor(w: u32, h: u32) -> Editor {
    Editor::new(grid(w, h))
}

fn size(e: &Editor) -> (u32, u32) {
    (e.picture().w, e.picture().h)
}

#[test]
fn edits_can_be_undone_and_redone() {
    let mut e = editor(4, 3);
    assert!(!e.dirty());
    e.command(Cmd::RotateRight);
    assert_eq!(size(&e), (3, 4));
    assert!(e.dirty());
    e.command(Cmd::Undo);
    assert_eq!(size(&e), (4, 3));
    assert!(!e.dirty(), "back to what was opened");
    e.command(Cmd::Redo);
    assert_eq!(size(&e), (3, 4));
}

#[test]
fn copying_or_saving_clears_the_warning_until_the_next_edit() {
    let mut e = editor(4, 3);
    e.command(Cmd::FlipHorizontal);
    assert_eq!(e.command(Cmd::Copy), Some(Effect::Copy));
    assert!(e.dirty(), "nothing is exported until the app says so");
    e.exported();
    assert!(!e.dirty());
    e.command(Cmd::FlipVertical);
    assert!(e.dirty());
}

#[test]
fn cropping_drags_a_box_then_enter_cuts_it() {
    let mut e = editor(100, 80);
    e.command(Cmd::Crop);
    assert_eq!(e.mode(), Mode::Crop);
    assert_eq!(e.selection(), Some((0.0, 0.0, 100.0, 80.0)));
    // Kéo góc trên trái vào, rồi góc dưới phải.
    e.drag_start((0.0, 0.0), 4.0);
    e.drag_to((10.0, 20.0));
    e.drag_end();
    e.drag_start((100.0, 80.0), 4.0);
    e.drag_to((60.0, 50.0));
    e.drag_end();
    assert_eq!(e.selection(), Some((10.0, 20.0, 60.0, 50.0)));
    assert_eq!(e.key(Key::Enter), None);
    assert_eq!((size(&e), e.mode()), ((50, 30), Mode::View));
    assert_eq!(at(e.picture(), 0, 0), (10, 20));
}

#[test]
fn dragging_inside_moves_the_box_and_stays_in_the_picture() {
    let mut e = editor(100, 80);
    e.command(Cmd::Crop);
    e.drag_start((100.0, 80.0), 4.0);
    e.drag_to((40.0, 40.0));
    e.drag_end();
    e.drag_start((20.0, 20.0), 4.0);
    e.drag_to((500.0, 20.0));
    e.drag_end();
    assert_eq!(e.selection(), Some((60.0, 0.0, 100.0, 40.0)));
}

#[test]
fn a_ratio_keeps_the_box_in_shape() {
    let mut e = editor(160, 90);
    e.command(Cmd::Crop);
    e.command(Cmd::Ratio(Ratio::Square));
    let (l, t, r, b) = e.selection().unwrap();
    assert_eq!((r - l, b - t), (90.0, 90.0));
    e.drag_start((r, b), 4.0);
    e.drag_to((l + 30.0, t + 70.0));
    e.drag_end();
    let (l, t, r, b) = e.selection().unwrap();
    assert!((r - l - (b - t)).abs() < 0.01, "still square");
}

#[test]
fn wide_ratios_turn_with_a_portrait_picture() {
    let mut e = editor(90, 160);
    e.command(Cmd::Crop);
    e.command(Cmd::Ratio(Ratio::Wide));
    let (l, t, r, b) = e.selection().unwrap();
    assert!(((r - l) / (b - t) - 9.0 / 16.0).abs() < 0.01);
}

#[test]
fn escape_leaves_the_mode_before_closing_the_window() {
    let mut e = editor(10, 10);
    e.command(Cmd::Crop);
    assert_eq!(e.key(Key::Escape), None);
    assert_eq!(e.mode(), Mode::View);
    assert_eq!(e.key(Key::Escape), Some(Effect::Close));
}

#[test]
fn typing_a_width_keeps_the_proportion() {
    let mut e = editor(200, 100);
    e.command(Cmd::Resize);
    assert_eq!(e.fields(), ("200", "100"));
    for _ in 0..3 {
        e.key(Key::Backspace);
    }
    e.key(Key::Digit(5));
    e.key(Key::Digit(0));
    assert_eq!(e.fields(), ("50", "25"));
    e.key(Key::Tab);
    e.key(Key::Backspace);
    e.key(Key::Backspace);
    e.key(Key::Digit(1));
    e.key(Key::Digit(0));
    assert_eq!(e.fields(), ("20", "10"));
    e.key(Key::Enter);
    assert_eq!(size(&e), (20, 10));
}

#[test]
fn percent_and_presets_fill_the_fields() {
    let mut e = editor(4000, 3000);
    e.command(Cmd::Resize);
    e.command(Cmd::Percent(25));
    assert_eq!(e.fields(), ("1000", "750"));
    e.command(Cmd::Preset(0));
    assert_eq!(e.fields(), ("640", "480"));
    let mut small = editor(100, 50);
    small.command(Cmd::Resize);
    small.command(Cmd::Preset(2));
    assert_eq!(small.fields(), ("100", "50"), "presets never enlarge");
}

#[test]
fn an_empty_or_unchanged_size_changes_nothing() {
    let mut e = editor(20, 10);
    e.command(Cmd::Resize);
    e.command(Cmd::ApplyResize);
    assert!(!e.dirty());
    e.command(Cmd::Resize);
    e.key(Key::Backspace);
    e.key(Key::Backspace);
    e.command(Cmd::ApplyResize);
    assert_eq!((size(&e), e.dirty()), ((20, 10), false));
}

#[test]
fn buttons_follow_the_mode_and_never_overlap() {
    let mut e = editor(20, 10);
    let find = |e: &Editor, cmd| buttons(e, 760.0).into_iter().find(|b| b.cmd == cmd);
    assert!(!find(&e, Cmd::Undo).unwrap().enabled);
    assert!(find(&e, Cmd::ApplyCrop).is_none());
    e.command(Cmd::Crop);
    assert!(find(&e, Cmd::ApplyCrop).is_some());
    assert!(find(&e, Cmd::Crop).unwrap().active);
    for mode in [Cmd::Crop, Cmd::Resize] {
        let mut e = editor(20, 10);
        e.command(mode);
        let all = buttons(&e, MIN_WIDTH);
        for (i, a) in all.iter().enumerate() {
            assert!(a.x >= 0.0 && a.x + a.w <= MIN_WIDTH, "{} fits", a.label);
            for b in &all[i + 1..] {
                let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{} overlaps {}", a.label, b.label);
            }
        }
    }
}

#[test]
fn new_files_never_replace_existing_ones() {
    assert_eq!(copy_name("anh", "jpg", |_| false), Some("anh-sua.jpg".to_owned()));
    let taken = |n: &str| n == "anh-sua.jpg" || n == "anh-sua 2.jpg";
    assert_eq!(copy_name("anh", "jpg", taken), Some("anh-sua 3.jpg".to_owned()));
    assert_eq!(copy_name("anh", "jpg", |_| true), None);
    assert_eq!(clip_stem((2026, 12, 9), (0, 41, 5)), "Anh 2026-12-09 00.41.05");
}

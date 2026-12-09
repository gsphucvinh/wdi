use windypill_core::panel::resize::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};

#[test]
fn fits_inside_the_box_in_either_orientation_and_never_enlarges() {
    assert_eq!(fit(4000, 3000, SIZES[0]), Some((640, 480)));
    assert_eq!(fit(3000, 4000, SIZES[0]), Some((480, 640)));
    assert_eq!(fit(1920, 1080, SIZES[2]), None);
    assert_eq!(fit(800, 400, SIZES[0]), None);
    assert_eq!(fit(0, 0, SIZES[0]), None);
}

#[test]
fn only_pictures_are_kept_from_the_clipboard() {
    assert!(is_image("C:\\a\\x.JPG"));
    assert!(!is_image("C:\\a.png\\readme"));
    let mut m = ResizeModel::new(vec!["a.txt".into(), "b.mp4".into()]);
    assert_eq!(buttons(&m), vec!["Chọn file…"]);
    assert!(m.input(PanelInput::Click(size_id(0))).is_empty());
    assert!(m.input(PanelInput::Click(EDIT)).is_empty());
    assert_eq!(m.input(PanelInput::Click(PICK)), vec![Action::PickImages, Action::Close]);
}

fn buttons(m: &ResizeModel) -> Vec<String> {
    m.rows()
        .into_iter()
        .flat_map(|r| match r {
            Row::Actions(b) => b.into_iter().map(|b| b.label).collect(),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn a_copied_picture_or_one_file_opens_the_editor() {
    let mut clip = ResizeModel::new(Vec::new()).with_image(Some((1920, 1080)));
    assert_eq!(buttons(&clip), vec!["Chỉnh ảnh vừa copy", "Chọn file…"]);
    assert!(clip.rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text.contains("1920×1080"))));
    assert_eq!(clip.input(PanelInput::Click(EDIT)), vec![Action::EditImage(None), Action::Close]);

    let mut one = ResizeModel::new(vec!["C:\\a\\x.png".into()]).with_image(Some((10, 10)));
    assert_eq!(buttons(&one), vec!["Chỉnh x.png", "Chọn file…"]);
    assert_eq!(one.input(PanelInput::Click(EDIT)), vec![Action::EditImage(Some("C:\\a\\x.png".into())), Action::Close]);

    let long = ResizeModel::new(vec![format!("C:\\{}.png", "ả".repeat(60))]);
    assert_eq!(buttons(&long)[0], format!("Chỉnh {}…", "ả".repeat(28)));
}

#[test]
fn one_job_at_a_time_then_the_result() {
    let mut m = ResizeModel::new(vec!["C:\\a.png".into(), "C:\\b.jpg".into()]);
    let a = m.input(PanelInput::Click(size_id(1)));
    assert_eq!(a, vec![Action::ResizeImages { files: vec!["C:\\a.png".into(), "C:\\b.jpg".into()], size: SIZES[1] }]);
    assert!(m.holds_open());
    assert!(m.input(PanelInput::Click(size_id(1))).is_empty(), "đang chạy thì không nhận thêm");
    let done: Vec<Result<String, String>> = vec![Ok("C:\\a (vua).png".into()), Err("ảnh đã nhỏ hơn cỡ chọn".into())];
    m.posted(TAG_DONE, Box::new(done));
    assert!(!m.holds_open());
    assert!(m.rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text == "Đã tạo 1 ảnh")));
    assert_eq!(m.input(PanelInput::Click(SHOW)), vec![Action::OpenPath { path: "C:\\a (vua).png".into(), reveal: true }, Action::Close]);
}

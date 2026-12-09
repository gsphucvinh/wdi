use windypill_core::panel::shelf::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};

fn item(path: &str, exists: bool) -> ShelfItem {
    ShelfItem { path: path.to_owned(), exists }
}

#[test]
fn new_files_go_on_top_without_duplicates_and_the_oldest_fall_off() {
    let mut list = vec!["C:\\a.txt".to_owned(), "C:\\b.txt".to_owned()];
    add_paths(&mut list, vec!["c:\\A.TXT".to_owned(), "C:\\c.txt".to_owned()]);
    assert_eq!(list, vec!["C:\\c.txt", "c:\\A.TXT", "C:\\b.txt"]);
    let many: Vec<String> = (0..30).map(|i| format!("C:\\{i}.txt")).collect();
    add_paths(&mut list, many);
    assert_eq!(list.len(), MAX_ITEMS);
    assert_eq!(list[0], "C:\\29.txt");
}

#[test]
fn rows_list_names_and_an_empty_shelf_says_where_to_drop() {
    let empty = ShelfModel::new(Vec::new());
    assert!(empty.rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text == "Kéo file vào đây")));
    let m = ShelfModel::new(vec![item("C:\\d\\a.txt", true), item("C:\\d\\gone.png", false)]);
    let names: Vec<String> = m
        .rows()
        .into_iter()
        .filter_map(|r| match r {
            Row::Item { title, enabled, .. } => Some(format!("{title}:{enabled}")),
            _ => None,
        })
        .collect();
    assert_eq!(names, vec!["a.txt:true", "gone.png:false"]);
}

#[test]
fn click_opens_secondary_reveals_and_missing_files_do_nothing() {
    let mut m = ShelfModel::new(vec![item("C:\\d\\a.txt", true), item("C:\\d\\gone.png", false)]);
    assert_eq!(m.input(PanelInput::Click(item_id(0))), vec![Action::OpenPath { path: "C:\\d\\a.txt".to_owned(), reveal: false }, Action::Close]);
    assert_eq!(m.input(PanelInput::Secondary(item_id(0))), vec![Action::OpenPath { path: "C:\\d\\a.txt".to_owned(), reveal: true }, Action::Close]);
    assert!(m.input(PanelInput::Click(item_id(1))).is_empty());
    assert!(m.input(PanelInput::Click(item_id(9))).is_empty());
}

#[test]
fn removing_and_clearing_update_the_list_and_tell_the_app() {
    let mut m = ShelfModel::new(vec![item("C:\\a", true), item("C:\\b", true)]);
    assert_eq!(m.input(PanelInput::Click(remove_id(0))), vec![Action::ShelfRemove("C:\\a".to_owned())]);
    assert_eq!(m.drag_paths(item_id(0)), Some(vec!["C:\\b".to_owned()]));
    assert_eq!(m.input(PanelInput::Click(CLEAR)), vec![Action::ShelfClear]);
    assert_eq!(m.drag_paths(item_id(0)), None);
}

#[test]
fn only_existing_files_can_be_dragged_out_and_the_app_can_refresh_the_list() {
    let mut m = ShelfModel::new(vec![item("C:\\a", true), item("C:\\gone", false)]);
    assert_eq!(m.drag_paths(item_id(0)), Some(vec!["C:\\a".to_owned()]));
    assert_eq!(m.drag_paths(item_id(1)), None);
    assert_eq!(m.drag_paths(CLEAR), None);
    m.posted(TAG_ITEMS, Box::new(vec![item("C:\\x", true), item("C:\\y", true), item("C:\\z", true)]));
    assert_eq!(m.rows().iter().filter(|r| matches!(r, Row::Item { .. })).count(), 3);
}

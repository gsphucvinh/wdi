use windypill_core::panel::cliphist::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};

#[test]
fn shows_the_first_line_and_copies_the_whole_text() {
    let mut m = ClipHistoryModel::new();
    assert!(m.input(PanelInput::Click(item_id(0))).is_empty());
    let long = "x".repeat(80);
    let items = vec!["\n  dòng một \ndòng hai".to_owned(), long.clone()];
    m.posted(TAG_ITEMS, Box::new(ClipHistory::Items(items.clone())));
    let titles: Vec<(String, Option<String>)> = m
        .rows()
        .into_iter()
        .filter_map(|r| match r {
            Row::Item { title, subtitle, .. } => Some((title, subtitle)),
            _ => None,
        })
        .collect();
    assert_eq!(titles[0], ("dòng một".to_owned(), Some("3 dòng".to_owned())));
    assert_eq!(titles[1], (format!("{}…", "x".repeat(60)), None));
    assert_eq!(m.input(PanelInput::Click(item_id(0))), vec![Action::CopyClip(items[0].clone()), Action::Close]);
}

#[test]
fn copied_text_never_appears_in_debug_output() {
    assert!(!format!("{:?}", Action::CopyClip("mật khẩu".into())).contains("mật"));
}

#[test]
fn disabled_history_offers_the_settings_page() {
    let mut m = ClipHistoryModel::new();
    m.posted(TAG_ITEMS, Box::new(ClipHistory::Disabled));
    assert_eq!(m.input(PanelInput::Click(SETTINGS)), vec![Action::OpenSettings("ms-settings:clipboard"), Action::Close]);
}

use windypill_core::panel::bookmarks::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};

fn titles(m: &BookmarksModel) -> Vec<String> {
    m.rows().into_iter().filter_map(|r| if let Row::Item { title, .. } = r { Some(title) } else { None }).collect()
}

fn saved(actions: &[Action]) -> &str {
    match actions.first() {
        Some(Action::SaveBookmarks(t)) => t,
        other => panic!("không ghi file: {other:?}"),
    }
}

#[test]
fn only_web_and_paths_are_accepted() {
    assert_eq!(clean_target("  https://claude.ai/code  ").as_deref(), Some("https://claude.ai/code"));
    assert_eq!(clean_target("\"E:\\Claude Code\\WDI\"").as_deref(), Some("E:\\Claude Code\\WDI"));
    assert_eq!(clean_target("\\\\nas\\share").as_deref(), Some("\\\\nas\\share"));
    for bad in ["calc.exe", "ms-settings:display", "javascript:alert(1)", "https://", "https://a b", "a\nhttps://x.vn", ""] {
        assert_eq!(clean_target(bad), None, "{bad}");
    }
}

#[test]
fn names_come_from_host_or_last_folder() {
    assert_eq!(default_name("https://www.youtube.com/watch?v=1"), "youtube.com");
    assert_eq!(default_name("E:\\Claude Code\\WDI\\"), "WDI");
}

#[test]
fn parse_keeps_names_and_skips_comments_and_commands() {
    let list = parse("# của tôi\nViệc | https://x.vn/a\n\nformat c:\nE:\\Data\n");
    assert_eq!(list.len(), 2);
    assert_eq!((list[0].name.as_str(), list[0].line), ("Việc", 1));
    assert_eq!((list[1].name.as_str(), list[1].line), ("Data", 4));
}

#[test]
fn add_from_clipboard_appends_once() {
    let mut m = BookmarksModel::new(Some("# ghi chú".to_owned()), None);
    assert_eq!(m.input(PanelInput::Click(ADD)), vec![Action::BookmarkFromClipboard]);
    let a = m.posted(TAG_CLIPBOARD, Box::new(Some("https://github.com".to_owned())));
    assert_eq!(saved(&a), "# ghi chú\ngithub.com | https://github.com\n");
    assert_eq!(titles(&m), ["github.com"]);
    assert!(m.posted(TAG_CLIPBOARD, Box::new(Some("https://github.com".to_owned()))).is_empty(), "trùng");
    assert!(m.posted(TAG_CLIPBOARD, Box::new(None::<String>)).is_empty());
    assert!(m.rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text.starts_with("Clipboard"))));
}

#[test]
fn list_is_capped() {
    let mut m = BookmarksModel::new(Some((0..MAX_ITEMS).map(|i| format!("https://a.vn/{i}\n")).collect()), None);
    assert!(m.posted(TAG_CLIPBOARD, Box::new(Some("https://b.vn".to_owned()))).is_empty());
    assert_eq!(titles(&m).len(), MAX_ITEMS);
}

#[test]
fn delete_needs_two_clicks_and_keeps_comments() {
    let mut m = BookmarksModel::new(Some("# giữ\nA | https://a.vn\nB | https://b.vn\n".to_owned()), None);
    assert!(m.input(PanelInput::Click(delete_id(0))).is_empty());
    // Bấm chỗ khác thì huỷ xác nhận.
    m.input(PanelInput::Click(delete_id(1)));
    assert!(m.input(PanelInput::Click(delete_id(0))).is_empty());
    let a = m.input(PanelInput::Click(delete_id(0)));
    assert_eq!(saved(&a), "# giữ\nB | https://b.vn\n");
    assert_eq!(titles(&m), ["B"]);
}

#[test]
fn clicking_opens_web_or_path_then_closes() {
    let mut m = BookmarksModel::new(Some("https://a.vn\nE:\\Data\n".to_owned()), Some("C:\\b.txt".to_owned()));
    assert_eq!(m.input(PanelInput::Click(open_id(0))), vec![Action::OpenUrl("https://a.vn".to_owned()), Action::Close]);
    assert_eq!(
        m.input(PanelInput::Click(open_id(1))),
        vec![Action::OpenPath { path: "E:\\Data".to_owned(), reveal: false }, Action::Close]
    );
    let edit = m.input(PanelInput::Click(EDIT));
    assert_eq!(edit.len(), 3);
}

#[test]
fn unreadable_file_is_never_overwritten() {
    let mut m = BookmarksModel::new(None, Some("C:\\b.txt".to_owned()));
    assert!(m.input(PanelInput::Click(ADD)).is_empty());
    assert!(m.input(PanelInput::Click(EDIT)).is_empty());
    assert!(m.posted(TAG_CLIPBOARD, Box::new(Some("https://a.vn".to_owned()))).is_empty());
}

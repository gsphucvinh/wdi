use windypill_core::panel::downloads::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};

fn f(name: &str, age: u64) -> Download {
    Download { name: name.to_owned(), path: format!("C:\\d\\{name}"), size: 10, age_secs: age }
}

#[test]
fn partial_and_system_files_are_hidden_and_newest_come_first() {
    let list = newest(vec![
        f("cũ.pdf", 500),
        f("dở.zip.crdownload", 1),
        f("desktop.ini", 2),
        f("~$bao-cao.docx", 3),
        f("mới.png", 5),
        f("X.PART", 0),
    ]);
    assert_eq!(list.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), vec!["mới.png", "cũ.pdf"]);
}

#[test]
fn at_most_eight() {
    let list = newest((0..30).map(|i| f(&format!("{i}.txt"), i)).collect());
    assert_eq!(list.len(), MAX_FILES);
    assert_eq!(list[0].name, "0.txt");
}

#[test]
fn age_and_size_texts() {
    assert_eq!(age_text(30), "vừa xong");
    assert_eq!(age_text(125), "2 phút");
    assert_eq!(age_text(7200), "2 giờ");
    assert_eq!(age_text(200_000), "2 ngày");
    assert_eq!(size_text(512), "512 B");
    assert_eq!(size_text(34 * 1024 + 5), "34 KB");
    assert_eq!(size_text(1_258_291), "1,2 MB");
    assert_eq!(size_text(3_650_722_201), "3,4 GB");
}

#[test]
fn click_opens_and_button_reveals() {
    let mut m = DownloadsModel::new(Some("C:\\d".to_owned()), vec![f("a.txt", 1)]);
    let open = |path: &str, reveal| vec![Action::OpenPath { path: path.to_owned(), reveal }, Action::Close];
    assert_eq!(m.input(PanelInput::Click(file_id(0))), open("C:\\d\\a.txt", false));
    assert_eq!(m.input(PanelInput::Click(reveal_id(0))), open("C:\\d\\a.txt", true));
    assert_eq!(m.input(PanelInput::Click(FOLDER)), open("C:\\d", false));
    assert!(m.input(PanelInput::Click(file_id(5))).is_empty());
}

#[test]
fn unreadable_folder_shows_error_without_links() {
    let m = DownloadsModel::new(None, Vec::new());
    assert!(m.rows().iter().all(|r| !matches!(r, Row::Link { .. } | Row::Item { .. })));
}

use windypill_core::panel::mediadl::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, EditKey, PanelInput, PanelModel};

fn typed(m: &mut MediaDlModel, s: &str) {
    m.input(PanelInput::Paste(s.to_owned()));
}

fn texts(m: &MediaDlModel) -> Vec<String> {
    m.rows()
        .into_iter()
        .flat_map(|r| match r {
            Row::Status { text, .. } => vec![text],
            Row::Link { title, .. } => vec![title],
            Row::Actions(b) => b.into_iter().map(|b| b.label).collect(),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn only_plain_web_links_are_accepted() {
    assert!(is_url("https://youtu.be/abc"));
    assert!(is_url("http://example.com/v?x=1"));
    assert!(!is_url("--exec calc"));
    assert!(!is_url("file:///C:/x"));
    assert!(!is_url("https://a.com/x y"));
    assert!(!is_url("youtube.com/x"));
    assert!(!is_url(""));
}

#[test]
fn without_ytdlp_the_panel_points_at_the_tools_folder_and_downloads_nothing() {
    let mut m = MediaDlModel::new(false, "C:\\app\\tools", DlState::Idle, None);
    assert!(texts(&m).contains(&"Thiếu yt-dlp.exe".to_owned()));
    assert_eq!(
        m.input(PanelInput::Click(TOOLS)),
        vec![Action::OpenPath { path: "C:\\app\\tools".to_owned(), reveal: false }, Action::Close]
    );
    typed(&mut m, "https://a.com/v");
    assert!(m.input(PanelInput::Click(VIDEO)).is_empty());
}

#[test]
fn a_valid_link_downloads_video_or_audio_and_enter_means_video() {
    let mut m = MediaDlModel::new(true, "T", DlState::Idle, Some("https://a.com/v".to_owned()));
    assert_eq!(
        m.input(PanelInput::Click(AUDIO)),
        vec![Action::MediaDownload { url: "https://a.com/v".to_owned(), audio: true }]
    );
    assert_eq!(
        m.input(PanelInput::Key(EditKey::Enter)),
        vec![Action::MediaDownload { url: "https://a.com/v".to_owned(), audio: false }]
    );
}

#[test]
fn a_bad_link_downloads_nothing() {
    let mut m = MediaDlModel::new(true, "T", DlState::Idle, None);
    typed(&mut m, "--no-playlist");
    assert!(m.input(PanelInput::Click(VIDEO)).is_empty());
    assert!(m.input(PanelInput::Key(EditKey::Enter)).is_empty());
}

#[test]
fn while_running_it_shows_percent_and_stop_and_refuses_a_second_download() {
    let mut m = MediaDlModel::new(true, "T", DlState::Running(Some(42)), Some("https://a.com/v".to_owned()));
    assert!(texts(&m).contains(&"Đang tải 42%".to_owned()));
    assert!(texts(&m).contains(&"Dừng".to_owned()));
    assert!(m.input(PanelInput::Click(VIDEO)).is_empty());
    assert_eq!(m.input(PanelInput::Click(STOP)), vec![Action::MediaCancel]);
    assert!(m.holds_open());
}

#[test]
fn state_updates_arrive_from_the_app() {
    let mut m = MediaDlModel::new(true, "T", DlState::Idle, None);
    m.posted(TAG_STATE, Box::new(DlState::Done(Some("C:\\v\\a.mp4".to_owned()))));
    assert!(texts(&m).contains(&"Đã tải".to_owned()));
    assert_eq!(
        m.input(PanelInput::Click(SHOW)),
        vec![Action::OpenPath { path: "C:\\v\\a.mp4".to_owned(), reveal: true }, Action::Close]
    );
    m.posted(TAG_STATE, Box::new(DlState::Failed));
    assert!(texts(&m).contains(&"Tải lỗi".to_owned()));
}

#[test]
fn percent_is_read_from_ytdlp_progress_lines() {
    assert_eq!(parse_percent("[download]  45.3% of 10.00MiB at 1.00MiB/s ETA 00:05"), Some(45));
    assert_eq!(parse_percent("[download] 100% of 10.00MiB in 00:09"), Some(100));
    assert_eq!(parse_percent("[youtube] Extracting URL"), None);
    assert_eq!(parse_percent("[download] Destination: a.mp4"), None);
}

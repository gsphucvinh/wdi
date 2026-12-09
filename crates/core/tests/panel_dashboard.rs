use std::any::Any;

use windypill_core::panel::layout::DropSpot;
use windypill_core::panel::widgets::BoardCell;
use windypill_core::app_list::{AppEntry, SwitchCmd, WinView};
use windypill_core::module::search::{FileHit, InstalledApp};
use windypill_core::module::{Cmd, MediaCmd, ModuleLayout, SnapshotFill, SysSnapshot, TileCmd, BLUETOOTH, CLOCK, WIFI};
use windypill_core::panel::back::{WithBack, BACK_ID};
use windypill_core::panel::customize::CustomizeModel;
use windypill_core::panel::dashboard::*;
use windypill_core::panel::widgets::{Row, Tone};
use windypill_core::panel::{Action, EditKey, PanelInput, PanelKind, PanelModel, PowerMode, WidgetId};
use windypill_core::appearance::Appearance;

fn snapshot() -> SysSnapshot {
    SysSnapshot {
        wifi_radio: Some(true),
        ssid: Some("Home".into()),
        bt_present: true,
        bt_radio: Some(true),
        bt_device: None,
        volume: Some((65, false)),
        battery: Some((82, true)),
        power_mode: Some(PowerMode::Balanced),
        date: (2, 1, 12),
        ..SysSnapshot::default()
    }
}

fn app(key: &str, name: &str, wins: &[(isize, &str)], active: bool) -> AppEntry {
    AppEntry {
        app_key: key.into(),
        app_name: name.into(),
        windows: wins.iter().map(|(w, t)| WinView { wid: *w, title: (*t).into(), minimized: false }).collect(),
        active,
        flashing: false,
    }
}

fn three_apps() -> Vec<AppEntry> {
    vec![
        app("code", "Visual Studio Code", &[(1, "main.rs - WindyPill")], false),
        app("chrome", "Chrome", &[(2, "Tin tức"), (3, "Wiki - Chrome")], false),
        app("notes", "Notepad", &[(4, "ghi chú")], true),
    ]
}

fn model_with(apps: Vec<AppEntry>, footer: bool, focus: bool, hotkey_failed: bool) -> DashboardModel {
    DashboardModel::new(snapshot(), ModuleLayout::default_core(), apps, footer, focus, hotkey_failed)
}

fn model() -> DashboardModel {
    model_with(three_apps(), true, true, false)
}

fn ty(m: &mut DashboardModel, s: &str) -> Vec<Action> {
    s.chars().flat_map(|c| m.input(PanelInput::Char(c))).collect()
}

fn strip(m: &DashboardModel) -> (Vec<windypill_core::panel::widgets::AppCell>, Option<(WidgetId, usize)>) {
    m.rows()
        .into_iter()
        .find_map(|r| if let Row::AppStrip { apps, more } = r { Some((apps, more)) } else { None })
        .expect("no AppStrip")
}

fn tiles(m: &DashboardModel) -> (Vec<windypill_core::panel::widgets::Tile>, Option<WidgetId>) {
    m.rows()
        .into_iter()
        .find_map(|r| match r {
            Row::TileGrid { tiles, plus } => Some((tiles, plus)),
            Row::Board { cells, plus } => {
                let tiles = cells.into_iter().flat_map(|c| match c {
                    BoardCell::Tool(t) => vec![t],
                    BoardCell::Group(_) => vec![],
                });
                Some((tiles.collect(), plus))
            }
            _ => None,
        })
        .expect("no tools grid")
}

fn headers(m: &DashboardModel) -> Vec<String> {
    m.rows().into_iter().filter_map(|r| if let Row::Header { title, .. } = r { Some(title) } else { None }).collect()
}

fn results(m: &DashboardModel) -> Vec<(WidgetId, String, bool)> {
    m.rows()
        .into_iter()
        .filter_map(|r| if let Row::Result { id, title, selected, .. } = r { Some((id, title, selected)) } else { None })
        .collect()
}

fn selected_title(m: &DashboardModel) -> String {
    results(m).into_iter().find(|r| r.2).map(|r| r.1).unwrap_or_default()
}

fn status(m: &DashboardModel) -> Option<(String, Tone)> {
    m.rows().into_iter().find_map(|r| if let Row::Status { text, tone } = r { Some((text, tone)) } else { None })
}

fn footer(m: &DashboardModel) -> Option<(Vec<WidgetId>, Vec<WidgetId>)> {
    m.rows().into_iter().find_map(|r| {
        if let Row::Footer { left, right } = r {
            Some((left.iter().map(|x| x.0).collect(), right.iter().map(|x| x.0).collect()))
        } else {
            None
        }
    })
}

fn installed() -> Vec<InstalledApp> {
    vec![InstalledApp { name: "Notepad".into(), launch: "Microsoft.Notepad_8wekyb3d8bbwe!App".into() }]
}

fn post(m: &mut DashboardModel, tag: u32, payload: impl Any + Send) -> Vec<Action> {
    m.posted(tag, Box::new(payload))
}

#[test]
fn opens_on_page_one() {
    let m = model();
    assert_eq!(m.kind(), PanelKind::Dashboard);
    assert_eq!(m.page(), 0);
    assert_eq!(m.focused_input(), Some(SEARCH));
    let rows = m.rows();
    let Row::Search { placeholder, display, focused, .. } = &rows[0] else { panic!("{:?}", rows[0]) };
    assert_eq!(placeholder, "Tìm app, file, web");
    assert!(display.is_empty() && *focused);
    let (apps, more) = strip(&m);
    assert_eq!(apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["Visual Studio Code", "Chrome", "Notepad"]);
    assert_eq!(apps[1].count, 2);
    assert!(apps[2].active && !apps[0].active);
    assert_eq!(more, None);
    assert!(matches!(rows.last(), Some(Row::Footer { .. })));
    assert!(!m.holds_open());
    // Mở không focus ô tìm (bấm viên thuốc): chưa nhận phím.
    assert_eq!(model_with(three_apps(), true, false, false).focused_input(), None);
}

#[test]
fn page_wheel_bounds() {
    let mut m = model();
    // Vòng tròn: lăn ngược từ trang đầu về trang cuối (Thông báo, xin đọc thông báo).
    assert_eq!(m.input(PanelInput::Page(-1)), vec![Action::LoadAi]);
    assert_eq!(m.page(), 4);
    m.input(PanelInput::Page(1));
    assert_eq!(m.page(), 0);
    m.input(PanelInput::Page(1));
    assert_eq!(m.page(), 1);
    assert!(tiles(&m).0.len() == 27);
    // Trang 3 = Thông báo: vào trang thì xin đọc thông báo; lăn tiếp thì về trang đầu.
    assert_eq!(m.input(PanelInput::Page(1)), vec![Action::ReadFill]);
    assert_eq!(m.page(), 2);
    assert_eq!(m.input(PanelInput::Page(1)), vec![Action::LoadNotifications]);
    assert_eq!(m.page(), 3);
    m.input(PanelInput::Page(1));
    m.input(PanelInput::Page(1));
    assert_eq!(m.page(), 0);
    m.input(PanelInput::Page(-1));
    assert_eq!(m.page(), 4);
    // Chấm bấm nhảy: chênh lệch.
    m.input(PanelInput::Page(-4));
    assert_eq!(m.page(), 0);
    // Không lật khi đang ở màn kết quả.
    ty(&mut m, "a");
    m.input(PanelInput::Page(1));
    assert_eq!(m.page(), 0);
}

fn notif(id: u32, aumid: &str) -> Notif {
    Notif { id, app: "Zalo".into(), title: "Tin".into(), body: "nội dung".into(), aumid: aumid.into(), time: "10:00".into() }
}

fn notif_model() -> DashboardModel {
    let mut m = model();
    m.input(PanelInput::Page(-2));
    post(&mut m, TAG_NOTIFS, Some(vec![notif(7, "Zalo!App"), notif(8, ""), notif(9, "X!App")]));
    m
}

#[test]
fn notification_row_opens_app_and_dismisses() {
    let mut m = notif_model();
    assert_eq!(
        m.input(PanelInput::Click(WidgetId(NOTIF_BASE))),
        vec![Action::DismissNotification(7), Action::Launch("Zalo!App".into()), Action::Close]
    );
    // Không biết mở app nào: thông báo ở lại, không mất oan.
    assert!(m.input(PanelInput::Click(WidgetId(NOTIF_BASE))).is_empty());
    assert_eq!(m.input(PanelInput::Click(WidgetId(NOTIF_DEL_BASE))), vec![Action::DismissNotification(8)]);
}

/// Thông báo không có mã mở nhưng app đó đang chạy: chuyển tới cửa sổ của nó.
#[test]
fn notification_without_aumid_goes_to_the_running_app() {
    let mut m = model_with(vec![app("c:\\zalo.exe", "Zalo", &[(5, "Zalo")], false)], true, true, false);
    m.input(PanelInput::Page(-2));
    post(&mut m, TAG_NOTIFS, Some(vec![notif(8, "")]));
    assert_eq!(
        m.input(PanelInput::Click(WidgetId(NOTIF_BASE))),
        vec![Action::DismissNotification(8), Action::Switch(SwitchCmd::Activate(5)), Action::Close]
    );
}

#[test]
fn notification_delete_button_only_dismisses() {
    let mut m = notif_model();
    assert_eq!(m.input(PanelInput::Click(WidgetId(NOTIF_DEL_BASE + 2))), vec![Action::DismissNotification(9)]);
}

#[test]
fn notification_clear_all_dismisses_every_one() {
    let mut m = notif_model();
    let label = |m: &DashboardModel| m.rows().into_iter().find_map(|r| if let Row::HeaderAction { button, .. } = r { Some(button.label) } else { None });
    // Lần một chỉ hỏi lại; bấm chỗ khác thì thôi.
    assert!(m.input(PanelInput::Click(NOTIF_CLEAR)).is_empty());
    assert_eq!(label(&m).as_deref(), Some("Xoá?"));
    m.input(PanelInput::Click(SEARCH));
    assert_eq!(label(&m).as_deref(), Some("Xoá tất cả"));
    assert!(m.input(PanelInput::Click(NOTIF_CLEAR)).is_empty());
    assert_eq!(
        m.input(PanelInput::Click(NOTIF_CLEAR)),
        vec![Action::DismissNotification(7), Action::DismissNotification(8), Action::DismissNotification(9)]
    );
    assert!(m.input(PanelInput::Click(NOTIF_CLEAR)).is_empty());
}

#[test]
fn app_click_switches_and_closes() {
    let mut m = model();
    // Một cửa sổ, không foreground → đưa lên.
    assert_eq!(m.input(PanelInput::Click(app_id(0))), vec![Action::Switch(SwitchCmd::Activate(1)), Action::Close]);
    // Nhiều cửa sổ → cửa sổ dùng gần nhất (đầu danh sách).
    assert_eq!(m.input(PanelInput::Click(app_id(1))), vec![Action::Switch(SwitchCmd::Activate(2)), Action::Close]);
    // Một cửa sổ đang foreground → thu nhỏ.
    assert_eq!(m.input(PanelInput::Click(app_id(2))), vec![Action::Switch(SwitchCmd::Minimize(4)), Action::Close]);
}

#[test]
fn more_cell_opens_list_and_back() {
    let apps: Vec<AppEntry> = (0..16).map(|i| app(&format!("a{i}"), &format!("App {i}"), &[(100 + i, "t")], false)).collect();
    let mut m = model_with(apps, true, true, false);
    // Sức chứa 14, ô cuối là `⋯ +N` nên hiện 13 app, còn 3.
    let (shown, more) = strip(&m);
    assert_eq!(shown.len(), 13);
    assert_eq!(more, Some((MORE, 3)));
    assert!(m.input(PanelInput::Click(MORE)).is_empty());
    assert_eq!(m.screen(), Screen::MoreApps);
    let rows = m.rows();
    assert!(matches!(&rows[0], Row::Link { id, .. } if *id == PAGE_BACK));
    let listed: Vec<(WidgetId, String)> = results(&m).into_iter().map(|r| (r.0, r.1)).collect();
    assert_eq!(listed, vec![(app_id(13), "App 13".into()), (app_id(14), "App 14".into()), (app_id(15), "App 15".into())]);
    // Bấm một hàng trong danh sách = bấm app.
    assert_eq!(m.input(PanelInput::Click(app_id(14))), vec![Action::Switch(SwitchCmd::Activate(114)), Action::Close]);
    m.input(PanelInput::Click(PAGE_BACK));
    assert_eq!(m.screen(), Screen::Page);
    assert_eq!(m.page(), 0);
}

#[test]
fn hover_shows_and_hides_thumbs() {
    let mut m = model();
    assert!(!m.holds_open());
    assert_eq!(m.input(PanelInput::Hover(Some(app_id(1)))), vec![Action::ShowThumbs(vec![2, 3])]);
    assert!(m.holds_open());
    // Cùng app: không phát lại.
    assert!(m.input(PanelInput::Hover(Some(app_id(1)))).is_empty());
    // Rê sang thumbnail (đi từ icon xuống dải) không tắt dải.
    assert!(m.input(PanelInput::Hover(Some(WidgetId(THUMB_BASE)))).is_empty());
    assert!(m.holds_open());
    // Thumbnail: bấm → đưa lên; bấm × → đóng cửa sổ đó.
    assert_eq!(m.input(PanelInput::Click(WidgetId(THUMB_CLOSE_BASE + 1))), vec![Action::CloseWindow(3)]);
    assert_eq!(m.input(PanelInput::Click(WidgetId(THUMB_BASE))), vec![Action::Switch(SwitchCmd::Activate(2)), Action::Close]);
    // Sang app khác thay dải.
    assert_eq!(m.input(PanelInput::Hover(Some(app_id(0)))), vec![Action::ShowThumbs(vec![1])]);
    assert_eq!(m.input(PanelInput::Hover(None)), vec![Action::HideThumbs]);
    assert!(!m.holds_open());
    assert!(m.input(PanelInput::Hover(None)).is_empty());
    // Đổi màn → ẩn dải.
    m.input(PanelInput::Hover(Some(app_id(0))));
    assert_eq!(m.input(PanelInput::Page(1)), vec![Action::HideThumbs]);
    assert!(!m.holds_open());
}

#[test]
fn typing_lists_windows_before_commands() {
    let mut m = model();
    ty(&mut m, "wi");
    assert!(m.holds_open());
    assert_eq!(m.screen(), Screen::Results);
    let h = headers(&m);
    let pos = |t: &str| h.iter().position(|x| x == t).unwrap_or_else(|| panic!("thiếu nhóm {t}: {h:?}"));
    // "Wiki - Chrome" là cửa sổ; "Tắt Wi-Fi" là lệnh.
    assert!(pos("Cửa sổ đang mở") < pos("Cài đặt"));
    assert!(pos("Cài đặt") < pos("Lệnh"));
    assert!(pos("Lệnh") < pos("File"));
    assert!(pos("File") < pos("Web"));
    assert_eq!(h.last().map(String::as_str), Some("Web"));
    let r = results(&m);
    assert_eq!(r[0].1, "Wiki - Chrome");
    assert!(r[0].2, "hàng đầu được chọn sẵn");
    assert!(r.iter().any(|x| x.1 == "Tắt Wi-Fi"));
    assert_eq!(r.last().unwrap().1, "Tìm trên Google: wi");
    // Nhóm File đang tìm.
    assert!(r.iter().any(|x| x.1 == "Đang tìm…"));
}

#[test]
fn enter_on_window_activates() {
    let mut m = model();
    ty(&mut m, "wiki");
    assert_eq!(selected_title(&m), "Wiki - Chrome");
    assert_eq!(no_usage(m.input(PanelInput::Key(EditKey::Enter))), vec![Action::Switch(SwitchCmd::Activate(3)), Action::Close]);
    // Bấm cũng vậy.
    let id = results(&m)[0].0;
    assert_eq!(no_usage(m.input(PanelInput::Click(id))), vec![Action::Switch(SwitchCmd::Activate(3)), Action::Close]);
}

#[test]
fn first_char_loads_apps_once() {
    let mut m = model();
    let a = m.input(PanelInput::Char('n'));
    assert_eq!(a.first(), Some(&Action::LoadApps));
    assert_eq!(a.iter().filter(|x| **x == Action::LoadApps).count(), 1);
    let b = m.input(PanelInput::Char('o'));
    assert!(!b.contains(&Action::LoadApps));
    // Xoá hết rồi gõ lại: vẫn một lần mỗi lần mở.
    m.input(PanelInput::Key(EditKey::Backspace));
    m.input(PanelInput::Key(EditKey::Backspace));
    let c = m.input(PanelInput::Char('x'));
    assert!(!c.contains(&Action::LoadApps));
    // Danh sách về thì app hiện trong kết quả.
    let mut m = model();
    ty(&mut m, "note");
    assert!(!results(&m).iter().any(|r| r.1 == "Notepad"));
    m.input(PanelInput::InstalledApps(installed()));
    assert!(results(&m).iter().any(|r| r.1 == "Notepad"));
}

#[test]
fn query_change_requests_files_with_new_seq() {
    let mut m = model();
    let a = m.input(PanelInput::Char('a'));
    assert!(a.contains(&Action::SearchFiles { seq: 1, query: "a".into() }));
    let b = m.input(PanelInput::Char('b'));
    assert_eq!(b, vec![Action::SearchFiles { seq: 2, query: "ab".into() }]);
    // Nhóm File Pending sau mỗi lần đổi.
    m.input(PanelInput::Files { seq: 2, result: Some(vec![]) });
    assert!(!results(&m).iter().any(|r| r.1 == "Đang tìm…"));
    let c = m.input(PanelInput::Char('c'));
    assert_eq!(c, vec![Action::SearchFiles { seq: 3, query: "abc".into() }]);
    assert!(results(&m).iter().any(|r| r.1 == "Đang tìm…"));
    // Di chuyển con trỏ không phải đổi chữ.
    assert!(m.input(PanelInput::Key(EditKey::Left)).is_empty());
}

#[test]
fn stale_file_results_ignored() {
    let mut m = model();
    ty(&mut m, "rep");
    let old = FileHit { path: r"C:\a\report.docx".into(), name: "report.docx".into(), is_dir: false };
    m.input(PanelInput::Char('o'));
    // Kết quả của lượt cũ (seq 3) về sau khi gõ tiếp (seq 4): bỏ.
    m.input(PanelInput::Files { seq: 3, result: Some(vec![old.clone()]) });
    assert!(!results(&m).iter().any(|r| r.1 == "report.docx"));
    assert!(results(&m).iter().any(|r| r.1 == "Đang tìm…"));
    m.input(PanelInput::Files { seq: 4, result: Some(vec![old]) });
    assert!(results(&m).iter().any(|r| r.1 == "report.docx"));
    // Windows Search lỗi / tắt → hàng Explorer.
    let mut m = model();
    ty(&mut m, "rep");
    m.input(PanelInput::Files { seq: 3, result: None });
    assert!(results(&m).iter().any(|r| r.1 == "Tìm file trong Explorer"));
}

#[test]
fn tab_switches_web_engine() {
    let mut m = model();
    ty(&mut m, "mèo");
    assert_eq!(results(&m).last().unwrap().1, "Tìm trên Google: mèo");
    assert!(m.input(PanelInput::Key(EditKey::Tab)).is_empty());
    assert_eq!(results(&m).last().unwrap().1, "Tìm trên YouTube: mèo");
    // Chọn hàng Web (↓ tới cuối): Enter mở URL.
    for _ in 0..20 {
        m.input(PanelInput::Key(EditKey::Down));
    }
    assert_eq!(selected_title(&m), "Tìm trên YouTube: mèo");
    assert_eq!(
        m.input(PanelInput::Key(EditKey::Enter)),
        vec![Action::OpenUrl("https://www.youtube.com/results?search_query=m%C3%A8o".into()), Action::Close]
    );
    m.input(PanelInput::Key(EditKey::Tab));
    assert_eq!(results(&m).last().unwrap().1, "Tìm trên Google: mèo");
}

#[test]
fn enter_on_app_launches_and_closes() {
    let mut m = model();
    ty(&mut m, "notepad");
    m.input(PanelInput::InstalledApps(installed()));
    // Cửa sổ "Notepad" (ghi chú) đứng trước; xuống một hàng tới App.
    m.input(PanelInput::Key(EditKey::Down));
    assert_eq!(selected_title(&m), "Notepad");
    assert_eq!(
        no_usage(m.input(PanelInput::Key(EditKey::Enter))),
        vec![Action::Launch("Microsoft.Notepad_8wekyb3d8bbwe!App".into()), Action::Close]
    );
}

#[test]
fn usage_saved_on_launch() {
    let mut m = model();
    ty(&mut m, "notepad");
    m.input(PanelInput::InstalledApps(installed()));
    m.input(PanelInput::Key(EditKey::Down));
    let acts = m.input(PanelInput::Key(EditKey::Enter));
    let saved = acts.iter().find_map(|a| if let Action::SaveUsage(t) = a { Some(t.clone()) } else { None });
    assert_eq!(saved.as_deref(), Some("1\tMicrosoft.Notepad_8wekyb3d8bbwe!App\n"));
}

#[test]
fn ctrl_enter_on_file_reveals() {
    let mut m = model();
    ty(&mut m, "rep");
    let hit = FileHit { path: r"C:\a\report.docx".into(), name: "report.docx".into(), is_dir: false };
    m.input(PanelInput::Files { seq: 3, result: Some(vec![hit]) });
    for _ in 0..20 {
        if selected_title(&m) == "report.docx" {
            break;
        }
        m.input(PanelInput::Key(EditKey::Down));
    }
    assert_eq!(selected_title(&m), "report.docx");
    assert_eq!(
        m.input(PanelInput::Key(EditKey::CtrlEnter)),
        vec![Action::OpenPath { path: r"C:\a\report.docx".into(), reveal: true }, Action::Close]
    );
    assert_eq!(
        m.input(PanelInput::Key(EditKey::Enter)),
        vec![Action::OpenPath { path: r"C:\a\report.docx".into(), reveal: false }, Action::Close]
    );
}

#[test]
fn files_fallback_opens_search_ms() {
    let mut m = model();
    ty(&mut m, "bao cao");
    // Mỗi ký tự một lượt: sau 7 ký tự `seq` là 7.
    m.input(PanelInput::Files { seq: 7, result: None });
    for _ in 0..20 {
        if selected_title(&m) == "Tìm file trong Explorer" {
            break;
        }
        m.input(PanelInput::Key(EditKey::Down));
    }
    assert_eq!(
        m.input(PanelInput::Key(EditKey::Enter)),
        vec![Action::OpenUrl("search-ms:query=bao cao".into()), Action::Close]
    );
}

#[test]
fn enter_on_setting_opens_uri() {
    let mut m = model();
    ty(&mut m, "airplane");
    assert_eq!(selected_title(&m), "Chế độ máy bay");
    assert_eq!(
        m.input(PanelInput::Key(EditKey::Enter)),
        vec![Action::OpenSettings("ms-settings:network-airplanemode"), Action::Close]
    );
}

#[test]
fn paste_fills_query() {
    let mut m = model();
    let a = m.input(PanelInput::Paste("báo cáo\r\n".into()));
    assert_eq!(m.query(), "báo cáo");
    assert!(a.contains(&Action::LoadApps));
    assert!(a.contains(&Action::SearchFiles { seq: 1, query: "báo cáo".into() }));
    assert_eq!(m.screen(), Screen::Results);
}

#[test]
fn escape_steps() {
    let mut m = model();
    ty(&mut m, "abc");
    assert!(m.input(PanelInput::Key(EditKey::Escape)).is_empty());
    assert_eq!(m.query(), "");
    assert_eq!(m.screen(), Screen::Page);
    assert!(!m.holds_open());
    // Màn phụ → về trang.
    m.input(PanelInput::Click(FOOT_TRAY));
    assert_eq!(m.screen(), Screen::Tray);
    assert!(m.input(PanelInput::Key(EditKey::Escape)).is_empty());
    assert_eq!(m.screen(), Screen::Page);
    // Trang → đóng.
    assert_eq!(m.input(PanelInput::Key(EditKey::Escape)), vec![Action::Close]);
}

#[test]
fn selection_resets_when_results_change() {
    let mut m = model();
    ty(&mut m, "w");
    m.input(PanelInput::Key(EditKey::Down));
    m.input(PanelInput::Key(EditKey::Down));
    let moved = selected_title(&m);
    assert_ne!(moved, results(&m)[0].1);
    m.input(PanelInput::Char('i'));
    assert!(results(&m)[0].2, "đổi chữ → chọn lại hàng đầu");
    // Không có hàng Đang tìm… nhận chọn: ↑↓ bỏ qua nó.
    for _ in 0..30 {
        m.input(PanelInput::Key(EditKey::Down));
    }
    assert_ne!(selected_title(&m), "Đang tìm…");
    // Kết quả về muộn giữ hàng đang chọn nếu còn.
    let before = selected_title(&m);
    m.input(PanelInput::InstalledApps(vec![]));
    assert_eq!(selected_title(&m), before);
    // Chữ chỉ có khoảng trắng: không có kết quả, không tìm file.
    let mut m = model();
    assert!(m.input(PanelInput::Char(' ')).is_empty());
    assert_eq!(m.screen(), Screen::Page);
}

#[test]
fn tile_click_opens_panel() {
    let mut m = model();
    m.input(PanelInput::Page(1));
    let (t, plus) = tiles(&m);
    assert_eq!(plus, None);
    let subs: Vec<(&str, &str)> = t.iter().map(|x| (x.title.as_str(), x.subtitle.as_str())).collect();
    assert_eq!(
        subs,
        vec![
            ("Wi-Fi", "Home"),
            ("Bluetooth", "Bật"),
            ("Âm lượng", "65%"),
            ("Pin", "82% · Đang sạc"),
            ("Đồng hồ", "Thứ Ba, 1/12"),
            ("Nhạc", "Không có nhạc"),
            ("Hẹn giờ", ""),
            ("Giữ máy thức", ""),
            ("Text Transform", ""),
            ("Chụp màn hình", ""),
            ("Độ sáng", "…"),
            ("Audio out", "…"),
            ("Audio in", "…"),
            ("Image to text", "Thiếu bộ OCR"),
            ("Lấy màu", ""),
            ("Hẹn tắt máy", ""),
            ("Thước đo", ""),
            ("Tải xuống", ""),
            ("Claude", ""),
            ("Dấu trang", ""),
            ("Bấm giờ", ""),
            ("Ghi âm", ""),
            ("Chỉnh ảnh", ""), ("Quay màn hình", ""), ("Clipboard", ""), ("Kệ file", ""), ("Tải media", ""),
        ]
    );
    assert_eq!(m.input(PanelInput::Click(tile_id(0))), vec![Action::OpenPanel(PanelKind::Network)]);
    assert_eq!(m.input(PanelInput::Click(tile_id(1))), vec![Action::OpenPanel(PanelKind::Bluetooth)]);
    assert_eq!(m.input(PanelInput::Click(tile_id(2))), vec![Action::OpenPanel(PanelKind::Volume)]);
    assert_eq!(m.input(PanelInput::Click(tile_id(3))), vec![Action::OpenPanel(PanelKind::Battery)]);
    assert_eq!(m.input(PanelInput::Click(tile_id(4))), vec![Action::OpenPanel(PanelKind::Calendar)]);
}

#[test]
fn quick_ok_closes() {
    let mut m = model();
    ty(&mut m, "tat wifi");
    assert_eq!(selected_title(&m), "Tắt Wi-Fi");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)), vec![Action::Quick(Cmd::WifiRadio(false))]);
    assert_eq!(status(&m), Some(("Đang thực hiện…".into(), Tone::Busy)));
    assert!(m.holds_open());
    // Nhấn Enter lần nữa khi đang chạy: không chạy đôi.
    assert!(m.input(PanelInput::Key(EditKey::Enter)).is_empty());
    assert_eq!(post(&mut m, TAG_QUICK, Ok::<(), String>(())), vec![Action::Close]);
}

#[test]
fn quick_fail_notice_counts_down() {
    let mut m = model();
    ty(&mut m, "tat wifi");
    m.input(PanelInput::Key(EditKey::Enter));
    assert!(post(&mut m, TAG_QUICK, Err::<(), String>("x".into())).is_empty());
    assert_eq!(status(&m), Some(("Không thực hiện được · 3".into(), Tone::Error)));
    m.arm(1000);
    assert_eq!(m.deadline(), Some(2000));
    m.tick(2000);
    assert_eq!(status(&m).unwrap().0, "Không thực hiện được · 2");
    m.tick(3000);
    assert_eq!(status(&m).unwrap().0, "Không thực hiện được · 1");
    m.tick(4000);
    assert_eq!(status(&m), None);
    assert_eq!(m.deadline(), None);
    // Thử lại được.
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)), vec![Action::Quick(Cmd::WifiRadio(false))]);
    // Worker panic = lỗi.
    assert!(m.worker_failed(TAG_QUICK).is_empty());
    assert_eq!(status(&m).unwrap().0, "Không thực hiện được · 3");
    // Lệnh "Mở Wi-Fi" mở bảng, không phải lệnh nhanh.
    let mut m = model();
    ty(&mut m, "mo wi-fi");
    assert_eq!(selected_title(&m), "Mở Wi-Fi");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)), vec![Action::OpenPanel(PanelKind::Network)]);
}

#[test]
fn secondary_tile_menu_and_unpin_saves() {
    let mut m = model();
    m.input(PanelInput::Page(1));
    assert_eq!(
        m.input(PanelInput::Secondary(tile_id(0))),
        vec![Action::TileMenu { module: WIFI, groups: vec![], member: None }]
    );
    assert_eq!(
        m.input(PanelInput::Secondary(tile_id(4))),
        vec![Action::TileMenu { module: CLOCK, groups: vec![], member: None }]
    );
    // Kéo Pin tới trước Âm lượng.
    let a = m.input(PanelInput::Drop { src: tile_id(3), to: DropSpot::Before(tile_id(2)) });
    assert!(matches!(a.as_slice(), [Action::SaveBoard(_)]));
    assert_eq!(tiles(&m).0.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), vec!["Wi-Fi", "Bluetooth", "Pin", "Âm lượng", "Đồng hồ", "Nhạc", "Hẹn giờ", "Giữ máy thức", "Text Transform", "Chụp màn hình", "Độ sáng", "Audio out", "Audio in", "Image to text", "Lấy màu", "Hẹn tắt máy", "Thước đo", "Tải xuống", "Claude", "Dấu trang", "Bấm giờ", "Ghi âm", "Chỉnh ảnh", "Quay màn hình", "Clipboard", "Kệ file", "Tải media"]);
    let mut expect = ModuleLayout::default_core();
    // Bỏ ghim Bluetooth: ô biến mất, ô `+` hiện.
    m.input(PanelInput::Secondary(tile_id(1)));
    let a = m.input(PanelInput::TileMenuPick(TileCmd::Unpin));
    expect.unpin(BLUETOOTH);
    assert!(matches!(a.as_slice(), [Action::SaveModules(l), Action::SaveBoard(_)] if *l == expect));
    let (t, plus) = tiles(&m);
    assert_eq!(t.len(), 26);
    assert_eq!(plus, Some(PLUS));
    // Thả lên chính mình: không có gì để lưu.
    assert!(m.input(PanelInput::Drop { src: tile_id(0), to: DropSpot::Onto(tile_id(0)) }).is_empty());
    // Chọn menu khi không có ô đích (menu đã dùng): bỏ qua.
    assert!(m.input(PanelInput::TileMenuPick(TileCmd::Unpin)).is_empty());
    assert_eq!(tiles(&m).0.len(), 26);
}

#[test]
fn add_tiles_screen_pins_hidden() {
    let mut layout = ModuleLayout::default_core();
    layout.unpin(BLUETOOTH);
    let mut m = DashboardModel::new(snapshot(), layout.clone(), three_apps(), true, true, false);
    m.input(PanelInput::Page(1));
    assert_eq!(tiles(&m).1, Some(PLUS));
    m.input(PanelInput::Click(PLUS));
    assert_eq!(m.screen(), Screen::AddTiles);
    let rows = m.rows();
    assert!(matches!(&rows[0], Row::Link { id, .. } if *id == PAGE_BACK));
    let items: Vec<(WidgetId, String)> = rows
        .iter()
        .filter_map(|r| if let Row::Item { id, title, .. } = r { Some((*id, title.clone())) } else { None })
        .collect();
    assert_eq!(items, vec![(add_id(0), "Bluetooth".to_owned())]);
    let a = m.input(PanelInput::Click(add_id(0)));
    layout.pin(BLUETOOTH);
    assert!(matches!(a.as_slice(), [Action::SaveModules(l), Action::SaveBoard(_)] if *l == layout));
    assert_eq!(m.screen(), Screen::Page);
    assert_eq!(m.page(), 1);
    let (t, plus) = tiles(&m);
    assert_eq!(t.last().unwrap().title, "Bluetooth");
    assert_eq!(plus, None);
    // Máy không có Bluetooth: ô ẩn không có trong danh sách ghim lại.
    let mut snap = snapshot();
    snap.bt_present = false;
    let mut l = ModuleLayout::default_core();
    l.unpin(BLUETOOTH);
    let mut m = DashboardModel::new(snap, l, vec![], true, true, false);
    m.input(PanelInput::Page(1));
    assert_eq!(tiles(&m).1, None);
}

#[test]
fn footer_buttons_emit_actions() {
    let mut m = model();
    let (left, right) = footer(&m).unwrap();
    assert_eq!(left, vec![FOOT_SETTINGS, FOOT_TRAY, FOOT_POWER, FOOT_LANG]);
    assert_eq!(right, vec![FOOT_START]);
    assert_eq!(m.input(PanelInput::Click(FOOT_LANG)), vec![Action::SwitchLanguage]);
    assert_eq!(m.input(PanelInput::Secondary(FOOT_LANG)), vec![Action::OpenSettings("ms-settings:regionlanguage")]);
    assert_eq!(m.input(PanelInput::Click(FOOT_SETTINGS)), vec![Action::OpenCustomize]);
    assert_eq!(m.input(PanelInput::Click(FOOT_POWER)), vec![Action::PowerMenu]);
    assert_eq!(m.input(PanelInput::Click(FOOT_START)), vec![Action::OpenStart]);
    assert!(m.input(PanelInput::Click(FOOT_TRAY)).is_empty());
    assert_eq!(m.screen(), Screen::Tray);
    let rows = m.rows();
    assert!(matches!(&rows[0], Row::Link { id, .. } if *id == PAGE_BACK));
    assert!(rows.iter().any(|r| matches!(r, Row::TrayGrid)));
    assert!(matches!(rows.last(), Some(Row::Footer { .. })));
    m.input(PanelInput::Click(PAGE_BACK));
    assert_eq!(m.screen(), Screen::Page);
}

#[test]
fn footer_hidden_has_no_footer_row() {
    let m = model_with(three_apps(), false, true, false);
    assert!(footer(&m).is_none());
    let mut m = m;
    m.input(PanelInput::Page(1));
    assert!(footer(&m).is_none());
}

#[test]
fn hotkey_failed_status_counts_down() {
    let mut m = model_with(three_apps(), true, true, true);
    assert_eq!(status(&m), Some(("Alt+Space đang bị app khác dùng · 3".into(), Tone::Error)));
    assert_eq!(m.deadline(), None, "chưa gắn mốc");
    m.arm(500);
    assert_eq!(m.deadline(), Some(1500));
    m.tick(1500);
    assert_eq!(status(&m).unwrap().0, "Alt+Space đang bị app khác dùng · 2");
    m.tick(2500);
    m.tick(3500);
    assert_eq!(status(&m), None);
    assert_eq!(m.deadline(), None);
    assert!(!model().rows().iter().any(|r| matches!(r, Row::Status { .. })));
}

#[test]
fn fill_updates_subtitles() {
    let mut snap = snapshot();
    snap.wifi_radio = None;
    snap.ssid = None;
    snap.bt_radio = None;
    snap.volume = None;
    let mut m = DashboardModel::new(snap, ModuleLayout::default_core(), vec![], true, true, false);
    m.input(PanelInput::Page(1));
    let subs = |m: &DashboardModel| tiles(m).0.iter().map(|t| t.subtitle.clone()).collect::<Vec<_>>();
    assert_eq!(subs(&m)[..3], ["…", "…", "…"]);
    let fill = SnapshotFill {
        wifi_radio: Some(true),
        ssid: Some("Cafe".into()),
        bt_radio: Some(false),
        bt_device: None,
        volume: Some((30, false)),
        power_mode: Some(PowerMode::Saver),
        ..SnapshotFill::default()
    };
    assert!(post(&mut m, TAG_FILL, fill).is_empty());
    assert_eq!(subs(&m)[..3], ["Cafe", "Tắt", "30%"]);
    // Payload sai kiểu: bỏ qua.
    assert!(post(&mut m, TAG_FILL, 5u8).is_empty());
    assert_eq!(subs(&m)[0], "Cafe");
}

#[test]
fn windows_update_refreshes_strip() {
    let mut m = model();
    m.input(PanelInput::Hover(Some(app_id(1))));
    let next = vec![
        app("code", "Visual Studio Code", &[(1, "main.rs")], true),
        app("chrome", "Chrome", &[(2, "Tin tức"), (3, "Wiki"), (5, "Mới")], false),
    ];
    // Dải thumbnail đang hiện cho Chrome: cập nhật danh sách cửa sổ của nó.
    assert_eq!(m.input(PanelInput::Windows(next)), vec![Action::ShowThumbs(vec![2, 3, 5])]);
    let (apps, _) = strip(&m);
    assert_eq!(apps.len(), 2);
    assert!(apps[0].active);
    assert_eq!(apps[1].count, 3);
    // App đang xem thumbnail biến mất: tắt dải.
    let only = vec![app("code", "Visual Studio Code", &[(1, "main.rs")], true)];
    assert_eq!(m.input(PanelInput::Windows(only.clone())), vec![Action::HideThumbs]);
    assert!(!m.holds_open());
    // Cùng nội dung: không phát lại.
    assert!(m.input(PanelInput::Windows(only)).is_empty());
    // Danh sách `⋯` thu lại hết cỡ thì quay về trang.
    let many: Vec<AppEntry> = (0..16).map(|i| app(&format!("a{i}"), "x", &[(i, "t")], false)).collect();
    let mut m = model_with(many, true, true, false);
    m.input(PanelInput::Click(MORE));
    assert_eq!(m.screen(), Screen::MoreApps);
    m.input(PanelInput::Windows(three_apps()));
    assert_eq!(m.screen(), Screen::Page);
}

#[test]
fn back_wrapper_prepends_link_and_returns_open_dashboard() {
    let mut w = WithBack::new(Box::new(CustomizeModel::new(Appearance::default())));
    assert_eq!(w.kind(), PanelKind::Customize);
    let rows = w.rows();
    assert!(matches!(&rows[0], Row::Link { id, title, .. } if *id == BACK_ID && title == "Quay lại"));
    assert_eq!(rows.len(), CustomizeModel::new(Appearance::default()).rows().len() + 1);
    assert_eq!(w.input(PanelInput::Click(BACK_ID)), vec![Action::OpenDashboard]);
    // Còn lại chuyển cho bảng bên trong.
    let a = w.input(PanelInput::Click(windypill_core::panel::customize::OPACITY));
    assert!(a.is_empty());
    let a = w.input(PanelInput::Slide(windypill_core::panel::customize::PILL_WIDTH, 1.0));
    assert!(matches!(a.as_slice(), [Action::PreviewAppearance(_)]));
    assert!(w.on_close().iter().any(|a| matches!(a, Action::SaveAppearance(_))));
}

#[test]
fn search_field_takes_telex_backspace() {
    let mut m = model();
    // EVKey/Telex: gõ `a`, `s` → hook gửi Backspace rồi `á`.
    ty(&mut m, "ta");
    m.input(PanelInput::Key(EditKey::Backspace));
    m.input(PanelInput::Char('á'));
    assert_eq!(m.query(), "tá");
    // Dấu tiếng Việt khớp không dấu.
    let Row::Search { display, cursor, .. } = m.rows().remove(0) else { panic!() };
    assert_eq!((display.as_str(), cursor), ("tá", 2));
    ty(&mut m, "t");
    assert_eq!(m.query(), "tát");
    assert!(results(&m).iter().any(|r| r.1 == "Tắt tiếng"));
}

#[test]
fn late_files_keep_moved_selection_else_first() {
    let hit = FileHit { path: r"C:\a\report.docx".into(), name: "report.docx".into(), is_dir: false };
    // Chưa dùng ↑/↓: file về thì hàng đầu là file (không kẹt ở hàng Web).
    let mut m = model();
    ty(&mut m, "rep");
    assert_eq!(selected_title(&m), "Tìm trên Google: rep");
    m.input(PanelInput::Files { seq: 3, result: Some(vec![hit.clone()]) });
    assert_eq!(selected_title(&m), "report.docx");
    // Đã dùng ↑/↓: file về muộn không lấy mất hàng đang chọn.
    let mut m = model();
    ty(&mut m, "wi");
    m.input(PanelInput::Key(EditKey::Down));
    let chosen = selected_title(&m);
    assert_ne!(chosen, results(&m)[0].1);
    let wiki = FileHit { path: r"C:\a\wiki.txt".into(), name: "wiki.txt".into(), is_dir: false };
    m.input(PanelInput::Files { seq: 2, result: Some(vec![wiki]) });
    assert!(results(&m).iter().any(|r| r.1 == "wiki.txt"));
    assert_eq!(selected_title(&m), chosen);
}
#[test]
fn typing_after_hover_hides_thumbs() {
    let mut m = model();
    assert_eq!(m.input(PanelInput::Hover(Some(app_id(1)))), vec![Action::ShowThumbs(vec![2, 3])]);
    let a = m.input(PanelInput::Char('a'));
    assert!(a.contains(&Action::HideThumbs), "{a:?}");
    assert_eq!(a.iter().filter(|x| **x == Action::HideThumbs).count(), 1);
    assert_eq!(m.screen(), Screen::Results);
    // Dải đã huỷ: không còn giữ mở vì thumbnail, và gõ tiếp không phát HideThumbs lần nữa.
    assert!(!m.input(PanelInput::Char('b')).contains(&Action::HideThumbs));
    // Vào khay / màn phụ từ dải đang hiện cũng huỷ.
    let mut m = model();
    m.input(PanelInput::Hover(Some(app_id(0))));
    assert_eq!(m.input(PanelInput::Click(FOOT_TRAY)), vec![Action::HideThumbs]);
}

#[test]
fn results_tray_back_returns_to_results() {
    let mut m = model();
    ty(&mut m, "wi");
    m.input(PanelInput::Files { seq: 2, result: Some(vec![]) });
    m.input(PanelInput::Click(FOOT_TRAY));
    assert_eq!(m.screen(), Screen::Tray);
    let a = m.input(PanelInput::Click(PAGE_BACK));
    assert_eq!(m.screen(), Screen::Results);
    assert_eq!(m.query(), "wi");
    // File đang Pending lại: hỏi lượt mới, kết quả cũ (seq 2) bị bỏ.
    assert_eq!(a, vec![Action::SearchFiles { seq: 3, query: "wi".into() }]);
    m.input(PanelInput::Files { seq: 2, result: Some(vec![]) });
    assert!(results(&m).iter().any(|r| r.1 == "Đang tìm…"));
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)).last(), Some(&Action::Close));
}
#[test]
fn page_dots_follow_the_page() {
    let mut m = model();
    // Qua trait object, như app giữ model: Task 9 đọc `page_dots()` rồi đưa cho `Island::set_page`.
    assert_eq!(PanelModel::page_dots(&m), Some((0, PAGES as usize)));
    m.input(PanelInput::Page(1));
    assert_eq!(PanelModel::page_dots(&m), Some((1, PAGES as usize)));
    // Bảng không phân trang: mặc định không có.
    let c = CustomizeModel::new(Appearance::default());
    assert_eq!(PanelModel::page_dots(&c), None);
}

#[test]
fn start_on_tray_shows_the_tray_grid_even_with_footer_off() {
    let mut m = DashboardModel::new(snapshot(), ModuleLayout::default_core(), vec![], false, false, false).start_on_tray();
    assert_eq!(m.screen(), Screen::Tray);
    let rows = m.rows();
    assert!(rows.iter().any(|r| matches!(r, Row::TrayGrid)));
    assert!(!rows.iter().any(|r| matches!(r, Row::Footer { .. })), "footer is off");
    assert_eq!(m.focused_input(), None);
    // Esc về trang 1, rồi Esc nữa đóng.
    assert!(m.input(PanelInput::Key(EditKey::Escape)).is_empty());
    assert_eq!(m.screen(), Screen::Page);
    assert_eq!(m.input(PanelInput::Key(EditKey::Escape)), vec![Action::Close]);
}

#[test]
fn badge_apps_match_by_aumid_or_name_newest_first() {
    let mk = |id, app: &str, aumid: &str| Notif { id, app: app.into(), title: String::new(), body: String::new(), aumid: aumid.into(), time: String::new() };
    // Mới nhất trước: Outlook (2 thông báo) rồi Zalo (1); Teams không có cửa sổ nên không xuất hiện.
    let notifs = vec![mk(1, "Outlook", ""), mk(2, "Teams", "T!App"), mk(3, "Zalo", ""), mk(4, "Outlook", "")];
    let apps = vec![
        ("C:\\zalo.exe".to_owned(), "Zalo".to_owned()),
        ("C:\\outlook.exe".to_owned(), "Outlook".to_owned()),
        ("C:\\notepad.exe".to_owned(), "Notepad".to_owned()),
    ];
    assert_eq!(badge_apps(&notifs, &apps), vec![(1, 2), (0, 1)]);
    assert_eq!(badge_count(&notifs, "x", "Outlook"), 2);
    assert_eq!(badge_count(&notifs, "t!app", "Khac"), 1, "AUMID so khớp không phân biệt hoa thường");
    assert!(badge_apps(&[], &apps).is_empty());
}

/// Bỏ lệnh lưu bảng đếm lượt mở (kiểm riêng ở `usage_saved_on_launch`).
fn no_usage(v: Vec<Action>) -> Vec<Action> {
    v.into_iter().filter(|a| !matches!(a, Action::SaveUsage(_))).collect()
}

fn media_snapshot(playing: bool) -> SysSnapshot {
    use windypill_core::module::MediaInfo;
    SysSnapshot { media: Some(MediaInfo { title: "Song".into(), artist: "Band".into(), playing, art: None }), ..snapshot() }
}

#[test]
fn media_tile_toggles_play_and_stays_open() {
    let mut m = DashboardModel::new(media_snapshot(true), ModuleLayout::default_core(), three_apps(), true, true, false);
    m.input(PanelInput::Page(1));
    assert_eq!(tiles(&m).0[5].subtitle, "Song · Band");
    assert_eq!(m.input(PanelInput::Click(tile_id(5))), vec![Action::Media(MediaCmd::PlayPause)]);
    // Không có app nhạc: chạm ô không làm gì.
    let mut m = model();
    m.input(PanelInput::Page(1));
    assert!(m.input(PanelInput::Click(tile_id(5))).is_empty());
}

#[test]
fn media_commands_from_search() {
    let mut m = DashboardModel::new(media_snapshot(false), ModuleLayout::default_core(), three_apps(), true, true, false);
    ty(&mut m, "bai sau");
    assert_eq!(selected_title(&m), "Nhạc: Bài sau");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)), vec![Action::Media(MediaCmd::Next), Action::Close]);
}

#[test]
fn timer_tile_starts_default_then_cancels() {
    let mut m = model();
    m.input(PanelInput::Page(1));
    assert_eq!(m.input(PanelInput::Click(tile_id(6))), vec![Action::SetTimer(Some(25))]);
    assert_eq!(tiles(&m).0[6].subtitle, "Còn 25:00");
    assert_eq!(m.input(PanelInput::Click(tile_id(6))), vec![Action::SetTimer(None)]);
    assert_eq!(tiles(&m).0[6].subtitle, "");
}

#[test]
fn timer_command_from_search_closes() {
    let mut m = model();
    ty(&mut m, "hen gio 10");
    assert_eq!(selected_title(&m), "Hẹn giờ 10 phút");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)), vec![Action::SetTimer(Some(10)), Action::Close]);
}

// ---- 1d: trang Nhạc, thứ tự trang, phím mũi tên, đếm ngược ----

fn press(m: &mut DashboardModel, k: EditKey) -> Vec<Action> {
    m.input(PanelInput::Key(k))
}

#[test]
fn music_page_has_track_and_transport_buttons() {
    let mut m = DashboardModel::new(media_snapshot(true), ModuleLayout::default_core(), three_apps(), true, true, false);
    m.input(PanelInput::Page(2));
    assert_eq!(m.page_kind(), PageKind::Music);
    let rows = m.rows();
    assert!(rows.iter().any(|r| matches!(r, Row::Track { id, .. } if *id == MUSIC_TRACK)));
    let Some(Row::Actions(b)) = rows.iter().find(|r| matches!(r, Row::Actions(_))) else { panic!("no transport row") };
    assert_eq!(b.iter().map(|x| x.id).collect::<Vec<_>>(), vec![MUSIC_PREV, MUSIC_PLAY, MUSIC_NEXT]);
    assert!(b.iter().all(|x| x.label.starts_with("<svg")), "nút Nhạc là icon, không chữ");
    assert_eq!(b[1].label, windypill_core::glyphs::pause_svg(), "đang phát → nút Dừng");
    assert_eq!(m.input(PanelInput::Click(MUSIC_NEXT)), vec![Action::Media(MediaCmd::Next)]);
    assert_eq!(m.input(PanelInput::Click(MUSIC_PREV)), vec![Action::Media(MediaCmd::Prev)]);
    assert_eq!(m.input(PanelInput::Click(MUSIC_PLAY)), vec![Action::Media(MediaCmd::PlayPause)]);
}

#[test]
fn music_page_without_player_says_so_and_ignores_buttons() {
    let mut m = DashboardModel::new(SysSnapshot::default(), ModuleLayout::default_core(), vec![], true, true, false);
    m.input(PanelInput::Page(2));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text.contains("Không có nhạc"))));
    assert!(m.input(PanelInput::Click(MUSIC_PLAY)).is_empty());
}

#[test]
fn page_order_is_normalised_and_used() {
    use windypill_core::panel::dashboard::{normalize_page_order, parse_page_order, serialize_page_order};
    assert_eq!(normalize_page_order(&[PageKind::Notifs, PageKind::Apps, PageKind::Notifs]), vec![
        PageKind::Apps,
        PageKind::Notifs,
        PageKind::Tiles,
        PageKind::Music,
        PageKind::Ai
    ]);
    assert_eq!(parse_page_order("music,x,tiles"), vec![PageKind::Apps, PageKind::Music, PageKind::Tiles, PageKind::Notifs, PageKind::Ai]);
    assert_eq!(parse_page_order(""), PageKind::DEFAULT_ORDER.to_vec());
    assert_eq!(serialize_page_order(&parse_page_order("notifs,music")), "notifs,music,tiles,ai");
    let mut m = model().with_page_order(&parse_page_order("notifs,tiles,music"));
    assert_eq!(m.input(PanelInput::Page(1)), vec![Action::LoadNotifications]);
    assert_eq!(m.page_kind(), PageKind::Notifs);
    assert_eq!(m.page_of(PageKind::Music), 3);
}

#[test]
fn arrow_keys_flip_pages_when_search_is_empty() {
    let mut m = model();
    press(&mut m, EditKey::Right);
    assert_eq!(m.page(), 1);
    press(&mut m, EditKey::Down);
    assert_eq!(m.page(), 2);
    press(&mut m, EditKey::Up);
    press(&mut m, EditKey::Left);
    assert_eq!(m.page(), 0);
    press(&mut m, EditKey::Left);
    assert_eq!(m.page(), 4, "vòng tròn");
    // Trang Thông báo: lên/xuống cuộn danh sách, không lật trang.
    assert_eq!(m.input(PanelInput::Key(EditKey::Down)), vec![Action::ScrollPanel(1)]);
    assert_eq!(m.input(PanelInput::Key(EditKey::Up)), vec![Action::ScrollPanel(-1)]);
    assert_eq!(m.page(), 4);
}

#[test]
fn arrow_keys_edit_the_search_when_it_has_text() {
    let mut m = model();
    ty(&mut m, "ab");
    press(&mut m, EditKey::Left);
    assert_eq!(m.page(), 0, "có chữ: ← di con trỏ, không lật trang");
    ty(&mut m, "x");
    assert_eq!(m.query(), "axb");
}

#[test]
fn timer_countdown_reaches_the_tile() {
    use windypill_core::module::countdown_text;
    assert_eq!(countdown_text(59), "00:59");
    assert_eq!(countdown_text(25 * 60), "25:00");
    assert_eq!(countdown_text(3725), "1:02:05");
    let mut m = model();
    m.input(PanelInput::Page(1));
    m.input(PanelInput::Click(tile_id(6)));
    post(&mut m, TAG_TIMER, Some(90u32));
    assert_eq!(tiles(&m).0[6].subtitle, "Còn 01:30");
    post(&mut m, TAG_TIMER, None::<u32>);
    assert_eq!(tiles(&m).0[6].subtitle, "");
}

#[test]
fn text_transform_sheet_sends_case_and_closes() {
    use windypill_core::module::{ClipState, TextCase};
    let open = |m: &mut DashboardModel| {
        m.input(PanelInput::Page(1));
        let idx = tiles(m).0.iter().position(|t| t.title == "Text Transform").unwrap();
        // Bấm ô: mở màn bốn nút, chưa làm gì với clipboard.
        assert!(m.input(PanelInput::Click(tile_id(idx))).is_empty());
        assert_eq!(m.screen(), Screen::TextFx);
    };
    let buttons = |m: &DashboardModel| m.rows().into_iter().find_map(|r| if let Row::Actions(b) = r { Some(b) } else { None }).unwrap();
    let mut m = model();
    open(&mut m);
    assert_eq!(buttons(&m).iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), vec!["ABC", "abc", "Abc Abc", "Abc."]);
    assert!(buttons(&m).iter().all(|b| b.enabled));
    // Chọn kiểu: gửi hành động rồi thu dashboard (cửa sổ soạn chữ là phản hồi).
    assert_eq!(m.input(PanelInput::Click(TF_UPPER)), vec![Action::TransformClipboard(TextCase::Upper), Action::Close]);
    // Clipboard trống: nút mờ kèm dòng báo, bấm không làm gì.
    let mut m = DashboardModel::new(SysSnapshot { clip: ClipState::NoText, ..snapshot() }, ModuleLayout::default_core(), three_apps(), true, true, false);
    open(&mut m);
    assert!(buttons(&m).iter().all(|b| !b.enabled));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text.contains("không có chữ"))));
    assert!(m.input(PanelInput::Click(TF_LOWER)).is_empty());
    assert_eq!(m.screen(), Screen::TextFx);
}

#[test]
fn text_case_handles_vietnamese_and_words() {
    use windypill_core::module::TextCase;
    assert_eq!(TextCase::Upper.apply("xin chào ơn"), "XIN CHÀO ƠN");
    assert_eq!(TextCase::Lower.apply("XIN CHÀO"), "xin chào");
    assert_eq!(TextCase::Title.apply("hELLO wORLD, don't đi nhé"), "Hello World, Don't Đi Nhé");
    assert_eq!(TextCase::Title.apply("3rd place"), "3rd Place");
    assert_eq!(TextCase::Sentence.apply("tôi là a. tôi 10 tuổi"), "Tôi là a. Tôi 10 tuổi");
    assert_eq!(TextCase::Sentence.apply("xin chào! bạn khoẻ không? ok\ndòng mới, giữ NGUYÊN 3.5 nhé"), "Xin chào! Bạn khoẻ không? Ok\nDòng mới, giữ NGUYÊN 3.5 nhé");
}
#[test]
fn dashboard_tags_are_distinct() {
    let tags = [TAG_FILL, TAG_QUICK, TAG_APPS, TAG_FILES, TAG_NOTIFS, TAG_TIMER];
    for (i, a) in tags.iter().enumerate() {
        assert!(!tags[i + 1..].contains(a), "tag trùng: {a:#x}");
    }
}
#[test]
fn pill_cluster_hover_shows_thumbs_on_any_page() {
    let mut m = model();
    m.input(PanelInput::Page(1));
    assert_eq!(m.page_kind(), PageKind::Tiles);
    // Icon app thứ 2 ở cụm trái hàng 1: dải thumbnail các cửa sổ của Chrome, dù đang ở trang Tiện ích.
    assert_eq!(m.input(PanelInput::Hover(Some(cluster_id(1)))), vec![Action::ShowThumbs(vec![2, 3])]);
    assert!(m.input(PanelInput::Hover(Some(thumb_id(0)))).is_empty(), "rê xuống dải thì giữ");
    assert_eq!(m.input(PanelInput::Hover(None)), vec![Action::HideThumbs]);
}

#[test]
fn screenshot_brightness_and_audio_tiles() {
    use windypill_core::module::SnapshotFill;
    use windypill_core::panel::dashboard::device_row_id;
    use windypill_core::panel::volume::OutputDevice;
    let mut m = model();
    m.input(PanelInput::Page(1));
    let at = |m: &DashboardModel, name: &str| tiles(m).0.iter().position(|t| t.title == name).unwrap();
    let sub = |m: &DashboardModel, name: &str| tiles(m).0[at(m, name)].subtitle.clone();
    let click = |m: &mut DashboardModel, name: &str| {
        let i = at(m, name);
        m.input(PanelInput::Click(tile_id(i)))
    };
    // Chụp: mở công cụ rồi thu dashboard.
    assert_eq!(click(&mut m, "Chụp màn hình"), vec![Action::Screenshot, Action::Close]);
    // Chưa đọc xong: ô độ sáng và đầu ra không làm gì.
    assert!(click(&mut m, "Độ sáng").is_empty());
    assert!(click(&mut m, "Audio out").is_empty());
    let dev = |id: &str, is_default| OutputDevice { id: id.into(), name: id.to_uppercase(), is_default };
    m.posted(
        windypill_core::panel::dashboard::TAG_FILL,
        Box::new(SnapshotFill {
            outputs: vec![dev("a", false), dev("b", true)],
            inputs: vec![dev("mic", true)],
            brightness: Some(70),
            ..Default::default()
        }),
    );
    assert_eq!(sub(&m, "Độ sáng"), "70%");
    assert_eq!(click(&mut m, "Độ sáng"), vec![Action::OpenPanel(PanelKind::Brightness)]);
    // Bấm ô: mở danh sách, thiết bị đang dùng được đánh dấu; chọn cái khác thì đổi và về trang ô.
    assert!(click(&mut m, "Audio out").is_empty());
    assert_eq!(m.screen(), Screen::Devices(false));
    let marks: Vec<(String, bool)> = m
        .rows()
        .into_iter()
        .filter_map(|r| if let Row::Item { title, selected, .. } = r { Some((title, selected)) } else { None })
        .collect();
    assert_eq!(marks, vec![("A".to_string(), false), ("B".to_string(), true)]);
    assert_eq!(m.input(PanelInput::Click(device_row_id(0))), vec![Action::SwitchDevice("a".into())]);
    assert_eq!(m.screen(), Screen::Page);
    assert_eq!(sub(&m, "Audio out"), "A");
    // Một micro: vẫn mở được danh sách; bấm cái đang dùng chỉ quay về.
    click(&mut m, "Audio in");
    assert_eq!(m.screen(), Screen::Devices(true));
    assert!(m.input(PanelInput::Click(device_row_id(0))).is_empty());
    assert_eq!(m.screen(), Screen::Page);
    assert_eq!(sub(&m, "Audio in"), "MIC");
}
#[test]
fn brightness_panel_slider_and_wheel() {
    use windypill_core::panel::brightness::{BrightnessModel, ICON, SLIDER};
    use windypill_core::panel::PanelModel;
    let mut m = BrightnessModel::new(Some(50));
    assert_eq!(m.input(PanelInput::Slide(SLIDER, 0.8)), vec![Action::SetBrightness(80)]);
    assert_eq!(m.input(PanelInput::Wheel(ICON, -120)), vec![Action::SetBrightness(78)]);
    // Delta nhỏ của touchpad cộng dồn.
    assert!(m.input(PanelInput::Wheel(SLIDER, 12)).is_empty());
    assert_eq!(m.input(PanelInput::Wheel(SLIDER, 24)), vec![Action::SetBrightness(79)]);
    assert!(BrightnessModel::new(None).input(PanelInput::Slide(SLIDER, 0.5)).is_empty());
}

#[test]
fn folders_create_open_menu_and_drag() {
    use windypill_core::module::{GroupCmd, TileCmd};
    use windypill_core::panel::dashboard::{group_id, GROUP_NAME};
    use windypill_core::panel::widgets::BOARD_BG;
    let mut m = model();
    m.input(PanelInput::Page(1));
    let folders = |m: &DashboardModel| {
        m.rows()
            .into_iter()
            .find_map(|r| match r {
                Row::Board { cells, .. } => Some(cells),
                _ => None,
            })
            .unwrap()
            .into_iter()
            .filter_map(|c| match c {
                BoardCell::Group(g) => Some(g),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let total = tiles(&m).0.len();
    // Thả Bluetooth lên giữa Wi-Fi: folder mới tại chỗ đó, mở ô gõ tên; Esc giữ tên mặc định.
    let a = m.input(PanelInput::Drop { src: tile_id(1), to: DropSpot::Onto(tile_id(0)) });
    assert!(matches!(a.as_slice(), [Action::SaveBoard(_)]));
    assert_eq!(m.focused_input(), Some(GROUP_NAME));
    m.input(PanelInput::Key(EditKey::Escape));
    let g = &folders(&m)[0];
    assert_eq!((g.name.as_str(), g.icons.len()), ("Nhóm 1", 2));
    assert_eq!(tiles(&m).0.len(), total - 2);
    for _ in 0..3 {
        m.input(PanelInput::Drop { src: tile_id(0), to: DropSpot::Onto(group_id(0)) });
    }
    // Năm tiện ích bên trong, folder chỉ vẽ bốn icon.
    assert_eq!((folders(&m)[0].icons.len(), tiles(&m).0.len()), (4, total - 5));
    assert_eq!(m.input(PanelInput::Secondary(group_id(0))), vec![Action::GroupMenu]);
    // Mở folder: đủ 5 ô; kéo một ô lên nút quay lại = ra khỏi folder.
    m.input(PanelInput::Click(group_id(0)));
    assert_eq!(m.screen(), Screen::Group(0));
    assert_eq!(tiles(&m).0.len(), 5);
    m.input(PanelInput::Drop { src: tile_id(0), to: DropSpot::Out });
    assert_eq!(tiles(&m).0.len(), 4);
    m.input(PanelInput::Click(PAGE_BACK));
    // Chuột phải vùng trống: folder rỗng mới, đặt tên.
    assert_eq!(m.input(PanelInput::Secondary(BOARD_BG)), vec![Action::BoardMenu]);
    m.input(PanelInput::GroupMenuPick(GroupCmd::New));
    m.input(PanelInput::Paste("Marketing".into()));
    m.input(PanelInput::Key(EditKey::Enter));
    assert_eq!(folders(&m).iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), vec!["Nhóm 1", "Marketing"]);
    // Ô lẻ chuyển vào folder qua menu, rồi giải tán: ô về lưới.
    let loose = tiles(&m).0.len();
    m.input(PanelInput::Secondary(tile_id(loose - 1)));
    m.input(PanelInput::TileMenuPick(TileCmd::Group(1)));
    assert_eq!(folders(&m)[1].icons.len(), 1);
    m.input(PanelInput::Secondary(group_id(1)));
    m.input(PanelInput::GroupMenuPick(GroupCmd::Delete));
    assert_eq!(folders(&m).len(), 1);
    assert_eq!(tiles(&m).0.len(), loose);
}

#[test]
fn tool_board_store_and_sync() {
    use windypill_core::module::{ToolBoard, AUDIO_IN, AUDIO_OUT, BATTERY, WIFI};
    // Bản có cỡ nhóm (`Tên=W=ids`) vẫn đọc được.
    let b = ToolBoard::parse("wifi;zzz;A=W=audioout,zzz,audioin;A=battery;wifi;=pin;Trống=S=");
    assert_eq!(b.serialize(), "wifi;A=audioout,audioin;Trống=");
    assert_eq!(ToolBoard::parse(&b.serialize()), b);
    // Bản `ToolGroups` cũ: ô lẻ đứng trước nhóm; ô bỏ ghim rời nhóm, không trùng.
    let mut old = ToolBoard::parse_legacy("Audio=audioout,audioin");
    old.sync(&[WIFI, AUDIO_OUT, BATTERY]);
    assert_eq!(old.serialize(), "wifi;battery;Audio=audioout");
    old.sync(&[WIFI, AUDIO_OUT, BATTERY, AUDIO_IN]);
    assert_eq!(old.serialize(), "wifi;battery;Audio=audioout;audioin");
}

#[test]
fn board_grid_drop_spots_and_motion() {
    use windypill_core::geometry::Rect;
    use windypill_core::panel::layout::{board_motion, layout_dashboard, zoom_between, Motion, PanelLayout};
    use windypill_core::panel::widgets::{GroupCell, Tile, Tone};
    let t = |n: usize, name: &str| BoardCell::Tool(Tile { id: tile_id(n), icon: String::new(), title: name.into(), subtitle: String::new(), live: false });
    let folder = |id: u32, name: &str, n: usize| {
        BoardCell::Group(GroupCell { id: WidgetId(id), name: name.into(), icons: vec!["x".into(); n], live: false })
    };
    let board = |cells: Vec<BoardCell>| {
        let rows = vec![Row::Board { cells, plus: None }];
        let l = layout_dashboard(&rows, 520, 1.0, 0, 320);
        (rows, l)
    };
    let old = board(vec![folder(900, "A", 1), t(0, "b"), t(1, "c")]);
    let rect = |l: &PanelLayout, id| l.rect_of(id).unwrap();
    let (a, b, c) = (rect(&old.1, WidgetId(900)), rect(&old.1, tile_id(0)), rect(&old.1, tile_id(1)));
    // Folder cũng chỉ một ô như tiện ích.
    assert_eq!((a.height(), a.top), (b.height(), b.top));
    assert!((a.width() - b.width()).abs() <= 1);
    let mid = |r: Rect| ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let drop = |p: (i32, i32), src| old.1.drop_at(p.0, p.1, 0, src, 1.0);
    assert_eq!(drop(mid(c), tile_id(0)), Some(DropSpot::Onto(tile_id(1))));
    assert_eq!(drop(mid(a), tile_id(0)), Some(DropSpot::Onto(WidgetId(900))));
    assert_eq!(drop((a.left + 2, mid(a).1), tile_id(0)), Some(DropSpot::Before(WidgetId(900))));
    assert_eq!(drop((c.right - 2, mid(c).1), tile_id(0)), Some(DropSpot::After(tile_id(1))));
    // Folder chỉ đổi chỗ, không lồng vào đâu.
    assert_eq!(drop((mid(c).0 + 5, mid(c).1), WidgetId(900)), Some(DropSpot::After(tile_id(1))));
    assert_eq!(drop(mid(a), WidgetId(900)), None);
    assert_eq!(drop((450, mid(c).1), tile_id(0)), Some(DropSpot::End));
    assert_eq!(drop((10, 400), tile_id(0)), None);
    // "b" vào folder: folder nảy, "c" trượt sang chỗ của "b", folder mới hiện ra.
    let new = board(vec![folder(900, "A", 2), t(0, "c"), folder(901, "B", 0)]);
    assert_eq!(
        board_motion((&old.0, &old.1), (&new.0, &new.1)),
        vec![(WidgetId(900), Motion::Pulse), (tile_id(0), Motion::Slide(c.left - b.left, 0)), (WidgetId(901), Motion::Pop)]
    );
    assert!(board_motion((&old.0, &old.1), (&old.0, &old.1)).is_empty());
    // Mở / đóng folder: phóng quanh tâm folder đó; không tính là ô đổi chỗ.
    let sub = vec![
        Row::Link { id: PAGE_BACK, icon: String::new(), title: "Tiện ích".into() },
        Row::Header { title: "A".into(), toggle: None },
        Row::Status { text: "x".into(), tone: Tone::Normal },
    ];
    let sl = layout_dashboard(&sub, 520, 1.0, 0, 320);
    assert_eq!(zoom_between((&old.0, &old.1, 0), (&sub, &sl, 0)), Some((true, mid(a))));
    assert_eq!(zoom_between((&sub, &sl, 0), (&old.0, &old.1, 0)), Some((false, mid(a))));
    assert_eq!(zoom_between((&old.0, &old.1, 0), (&new.0, &new.1, 0)), None);
    assert!(board_motion((&old.0, &old.1), (&sub, &sl)).is_empty());
}

#[test]
fn ocr_and_color_tiles_act() {
    let click = |m: &mut DashboardModel, name: &str| {
        let i = tiles(m).0.iter().position(|t| t.title == name).unwrap();
        m.input(PanelInput::Click(tile_id(i)))
    };
    let mut m = model();
    m.input(PanelInput::Page(1));
    assert!(click(&mut m, "Image to text").is_empty());
    assert_eq!(click(&mut m, "Lấy màu"), vec![Action::OpenPanel(PanelKind::Colors)]);
    let ready = SysSnapshot { ocr_ready: true, ..snapshot() };
    let mut m = DashboardModel::new(ready, ModuleLayout::default_core(), Vec::new(), true, true, false);
    m.input(PanelInput::Page(1));
    assert_eq!(click(&mut m, "Image to text"), vec![Action::Ocr, Action::Close]);
    let mut m = model();
    ty(&mut m, "lay mau");
    assert_eq!(selected_title(&m), "Lấy màu");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)), vec![Action::PickColor, Action::Close]);
}
#[test]
fn apps_with_notifications_lead_the_cluster() {
    use windypill_core::panel::dashboard::cluster_order;
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(cluster_order(&s(&["a", "b", "c", "d"]), &s(&["c", "a"])), vec![2, 0, 1, 3]);
    assert_eq!(cluster_order(&s(&["a", "b"]), &s(&["gone"])), vec![0, 1]);
    assert_eq!(cluster_order(&s(&[]), &s(&["a"])), Vec::<usize>::new());
}

#[test]
fn case_command_reaches_the_app_even_when_the_clipboard_looked_empty() {
    use windypill_core::module::{ClipState, TextCase};
    let snap = SysSnapshot { clip: ClipState::NoText, ..snapshot() };
    let mut m = DashboardModel::new(snap, ModuleLayout::default_core(), vec![], true, true, false);
    ty(&mut m, "UPPERCASE");
    // App đọc clipboard lúc đó và tự báo "Clipboard không có chữ"; dashboard không được đóng im lặng.
    assert_eq!(no_usage(m.input(PanelInput::Key(EditKey::Enter))), vec![Action::TransformClipboard(TextCase::Upper), Action::Close]);
}

/// Quay lại từ một tool: về đúng trang hoặc nhóm đã mở nó, kể cả khi thứ tự trang vừa đổi.
#[test]
fn returns_to_the_place_a_tool_was_opened_from() {
    let mut m = model();
    m.input(PanelInput::Page(1));
    let at = m.place().unwrap();
    assert_eq!(at, Place { page: PageKind::Tiles, group: None });
    let order = [PageKind::Apps, PageKind::Ai, PageKind::Notifs, PageKind::Tiles, PageKind::Music];
    assert_eq!(model().with_page_order(&order).start_at(at).page_kind(), PageKind::Tiles);
    // Nhóm đã bị xoá trong lúc đó: về trang Tiện ích.
    let gone = model().start_at(Place { page: PageKind::Tiles, group: Some(9) });
    assert_eq!((gone.screen(), gone.page_kind()), (Screen::Page, PageKind::Tiles));
    // Trang cần đọc dữ liệu thì app đọc khi mở.
    assert_eq!(Place { page: PageKind::Notifs, group: None }.load(), Some(Action::LoadNotifications));
    assert_eq!(Place { page: PageKind::Ai, group: None }.load(), Some(Action::LoadAi));
    assert_eq!(at.load(), None);
}

/// Cụm icon trên hàng 1 xếp app có thông báo lên đầu: icon thứ i của cụm phải ra đúng app, không phải app thứ i của
/// danh sách cửa sổ.
#[test]
fn cluster_icon_maps_to_the_app_it_shows() {
    let apps = three_apps();
    let shown: Vec<String> = ["notes", "code", "chrome"].map(String::from).to_vec();
    assert_eq!(cluster_to_list(cluster_id(0), &shown, &apps), cluster_id(2));
    assert_eq!(cluster_to_list(cluster_id(2), &shown, &apps), cluster_id(1));
    // Widget khác giữ nguyên; app vừa đóng không trỏ sang app khác.
    assert_eq!(cluster_to_list(app_id(1), &shown, &apps), app_id(1));
    let mut m = model();
    let gone = cluster_to_list(cluster_id(0), &["dead".to_owned()], &apps);
    assert!(m.input(PanelInput::Hover(Some(gone))).is_empty());
}

/// Alt+Shift+Space lần hai thu dashboard: nhận ra cả lưới lẫn bên trong nhóm.
#[test]
fn tools_page_is_recognised() {
    use windypill_core::panel::widgets::shows_tools;
    let mut m = model();
    assert!(!shows_tools(&m.rows()));
    m.input(PanelInput::ShowTools);
    assert!(shows_tools(&m.rows()));
}

use windypill_core::module::search::{
    build_results, web_url, FileHit, FileState, Group, InstalledApp, SearchItem, Target, WebEngine,
    SETTINGS,
};
use windypill_core::module::{
    commands, fold, rank, tile, title, Cmd, CommandSpec, SnapshotFill, SysSnapshot, BATTERY,
    BLUETOOTH, CLOCK, CORE, VOLUME, WIFI,
};
use windypill_core::panel::PowerMode;

fn sub(id: windypill_core::module::ModuleId, s: &SysSnapshot) -> String {
    tile(id, s).expect("tile").subtitle
}

fn full() -> SysSnapshot {
    SysSnapshot {
        wifi_radio: Some(true),
        ssid: Some("Nhà".into()),
        bt_present: true,
        bt_radio: Some(true),
        bt_device: None,
        volume: Some((65, false)),
        battery: Some((82, true)),
        power_mode: Some(PowerMode::Balanced),
        date: (2, 1, 12),
        mic_muted: Some(false),
        ..SysSnapshot::default()
    }
}

#[test]
fn fold_strips_diacritics() {
    assert_eq!(fold("Âm lượng"), "amluong");
    assert_eq!(fold("Wi-Fi"), "wifi");
    assert_eq!(fold("Đồng hồ"), "dongho");
    assert_eq!(fold("Cập nhật  WINDOWS"), "capnhatwindows");
    assert_eq!(fold("ỳỹỷýỵ ÚỨ"), "yyyyyuu");
}

#[test]
fn fold_drops_combining_marks() {
    assert_eq!(fold("A\u{0300}m"), "am");
    assert_eq!(fold("e\u{0302}\u{0301}"), "e");
    assert_eq!(fold("Âm lu\u{031B}o\u{031B}\u{0323}ng"), "amluong");
}

#[test]
fn tile_subtitles() {
    let mut s = full();
    assert_eq!(sub(WIFI, &s), "Nhà");
    s.ssid = None;
    assert_eq!(sub(WIFI, &s), "Chưa kết nối");
    s.wifi_radio = Some(false);
    assert_eq!(sub(WIFI, &s), "Tắt");
    s.wifi_radio = None;
    assert_eq!(sub(WIFI, &s), "…");

    assert_eq!(sub(VOLUME, &s), "65%");
    s.volume = Some((65, true));
    assert_eq!(sub(VOLUME, &s), "Tắt tiếng");
    s.volume = None;
    assert_eq!(sub(VOLUME, &s), "…");

    assert_eq!(sub(BATTERY, &s), "82% · Đang sạc");
    s.battery = Some((82, false));
    assert_eq!(sub(BATTERY, &s), "82%");

    assert_eq!(sub(CLOCK, &s), "Thứ Ba, 1/12");
    s.date = (0, 7, 12);
    assert_eq!(sub(CLOCK, &s), "Chủ nhật, 7/12");

    assert_eq!(sub(BLUETOOTH, &s), "Bật");
    s.bt_device = Some("AirPods".into());
    assert_eq!(sub(BLUETOOTH, &s), "AirPods");
    s.bt_radio = Some(false);
    s.bt_device = None;
    assert_eq!(sub(BLUETOOTH, &s), "Tắt");
    s.bt_radio = None;
    assert_eq!(sub(BLUETOOTH, &s), "…");

    let t = tile(WIFI, &full()).unwrap();
    assert_eq!(t.module, WIFI);
    assert_eq!(t.title, "Wi-Fi");
    assert!(t.icon.starts_with("<svg"));
    for id in CORE {
        assert!(tile(id, &full()).unwrap().icon.starts_with("<svg"));
    }
    assert_eq!(title(VOLUME), "Âm lượng");
    assert_eq!(title(CLOCK), "Đồng hồ");
}

#[test]
fn tiles_absent_without_hardware() {
    let mut s = full();
    s.bt_present = false;
    s.battery = None;
    assert!(tile(BLUETOOTH, &s).is_none());
    assert!(tile(BATTERY, &s).is_none());
    assert!(commands(BLUETOOTH, &s).is_empty());
    assert!(commands(BATTERY, &s).is_empty());
    assert!(tile(WIFI, &s).is_some());
    assert!(tile(CLOCK, &SysSnapshot::default()).is_some());
}

fn cmds(id: windypill_core::module::ModuleId, s: &SysSnapshot) -> Vec<(Cmd, String)> {
    commands(id, s).into_iter().map(|c| (c.cmd, c.title)).collect()
}

#[test]
fn commands_follow_state() {
    let mut s = full();
    for id in CORE {
        let list = commands(id, &s);
        assert_eq!(list[0].cmd, Cmd::Open(id));
        let open = match id.0 {
            "screenshot" => title(id).to_string(),
            "ocr" => "Image to text".to_string(),
            "pickcolor" => "Lịch sử màu".to_string(),
            "ruler" => "Thước đo".to_string(),
            _ => format!("Mở {}", title(id)),
        };
        assert_eq!(list[0].title, open);
        assert!(list.iter().all(|c| c.module_title == title(id)));
    }
    assert_eq!(
        cmds(WIFI, &s)[1..],
        [(Cmd::WifiRadio(false), "Tắt Wi-Fi".to_string())]
    );
    s.wifi_radio = Some(false);
    assert_eq!(
        cmds(WIFI, &s)[1..],
        [(Cmd::WifiRadio(true), "Bật Wi-Fi".to_string())]
    );
    s.wifi_radio = None;
    assert_eq!(cmds(WIFI, &s).len(), 1);

    assert_eq!(
        cmds(BLUETOOTH, &s)[1..],
        [(Cmd::BtRadio(false), "Tắt Bluetooth".to_string())]
    );
    s.bt_radio = Some(false);
    assert_eq!(
        cmds(BLUETOOTH, &s)[1..],
        [(Cmd::BtRadio(true), "Bật Bluetooth".to_string())]
    );

    assert_eq!(
        cmds(VOLUME, &s)[1..],
        [(Cmd::Mute(true), "Tắt tiếng".to_string())]
    );
    s.volume = Some((10, true));
    assert_eq!(
        cmds(VOLUME, &s)[1..],
        [(Cmd::Mute(false), "Bật tiếng".to_string())]
    );

    assert_eq!(
        cmds(BATTERY, &s)[1..],
        [
            (Cmd::Power(PowerMode::Saver), "Chế độ pin: Tiết kiệm".to_string()),
            (
                Cmd::Power(PowerMode::Performance),
                "Chế độ pin: Hiệu suất".to_string()
            ),
        ]
    );
    s.power_mode = None;
    assert_eq!(cmds(BATTERY, &s).len(), 4);

    assert_eq!(cmds(CLOCK, &s).len(), 1);
}

#[test]
fn snapshot_apply_replaces_filled_fields() {
    let mut s = SysSnapshot {
        bt_present: true,
        battery: Some((50, false)),
        date: (1, 2, 3),
        ssid: Some("cũ".into()),
        ..Default::default()
    };
    s.apply(SnapshotFill {
        wifi_radio: Some(true),
        ssid: None,
        bt_radio: Some(false),
        bt_device: None,
        volume: Some((30, false)),
        power_mode: Some(PowerMode::Saver),
        media: None,
        mic_muted: Some(false),
        ..Default::default()
    });
    assert_eq!(s.wifi_radio, Some(true));
    assert_eq!(s.ssid, None);
    assert_eq!(s.bt_radio, Some(false));
    assert_eq!(s.volume, Some((30, false)));
    assert_eq!(s.power_mode, Some(PowerMode::Saver));
    assert!(s.bt_present);
    assert_eq!(s.battery, Some((50, false)));
    assert_eq!(s.date, (1, 2, 3));
}

#[test]
fn rank_prefix_contains_secondary() {
    assert_eq!(rank(&fold("mo wi"), "Mở Wi-Fi", "Wi-Fi"), Some(0));
    assert_eq!(rank(&fold("wifi"), "Tắt Wi-Fi", "Wi-Fi"), Some(1));
    assert_eq!(rank(&fold("am luong"), "Tắt tiếng", "Âm lượng"), Some(2));
    assert_eq!(rank(&fold("xyz"), "Tắt tiếng", "Âm lượng"), None);
    assert_eq!(rank("", "Tắt tiếng", "Âm lượng"), None);
}

fn setting_hit(q: &str) -> Vec<&'static str> {
    let q = fold(q);
    SETTINGS
        .iter()
        .filter(|p| rank(&q, p.title, p.keywords).is_some())
        .map(|p| p.title)
        .collect()
}

#[test]
fn settings_match_vietnamese_keywords() {
    assert!(SETTINGS.len() >= 35, "{}", SETTINGS.len());
    assert!(SETTINGS.iter().all(|p| p.uri.starts_with("ms-settings:")));
    assert!(setting_hit("do sang").contains(&"Màn hình"));
    assert!(setting_hit("cap nhat").contains(&"Cập nhật Windows"));
    let display = SETTINGS.iter().find(|p| p.title == "Màn hình").unwrap();
    assert_eq!(display.uri, "ms-settings:display");
    let update = SETTINGS.iter().find(|p| p.title == "Cập nhật Windows").unwrap();
    assert_eq!(update.uri, "ms-settings:windowsupdate");
}

#[test]
fn web_url_encodes_vietnamese() {
    assert_eq!(
        web_url(WebEngine::Google, "âm nhạc"),
        "https://www.google.com/search?q=%C3%A2m%20nh%E1%BA%A1c"
    );
    assert_eq!(
        web_url(WebEngine::YouTube, "a&b=c"),
        "https://www.youtube.com/results?search_query=a%26b%3Dc"
    );
}

fn groups(r: &[(Group, Vec<SearchItem>)]) -> Vec<Group> {
    r.iter().map(|(g, _)| *g).collect()
}

#[test]
fn build_results_group_order_and_caps() {
    let windows: Vec<(isize, String, String)> = (0..7)
        .map(|i| (i as isize, format!("Wi-Fi notes {i}"), "Notepad".to_string()))
        .collect();
    let apps: Vec<InstalledApp> = (0..7)
        .map(|i| InstalledApp {
            name: format!("WiFi Tool {i}"),
            launch: format!("app{i}"),
        })
        .collect();
    let cmds: Vec<CommandSpec> = CORE.iter().flat_map(|id| commands(*id, &full())).collect();
    let files = FileState::Done(
        (0..8)
            .map(|i| FileHit {
                path: format!("C:\\wifi{i}.txt"),
                name: format!("wifi{i}.txt"),
                is_dir: false,
            })
            .collect(),
    );
    let r = build_results("wifi", &windows, &apps, &cmds, &files, WebEngine::Google);
    assert_eq!(
        groups(&r),
        vec![
            Group::Windows,
            Group::Apps,
            Group::Settings,
            Group::Commands,
            Group::Files,
            Group::Web
        ]
    );
    let lens: Vec<usize> = r.iter().map(|(_, v)| v.len()).collect();
    assert_eq!(lens[0], 5);
    assert_eq!(lens[1], 5);
    assert!(lens[2] >= 1 && lens[2] <= 3);
    assert_eq!(lens[3], 2); // Mở Wi-Fi, Tắt Wi-Fi
    assert_eq!(lens[4], 5);
    assert_eq!(lens[5], 1);
    assert_eq!(r[0].1[0].target, Target::Window(0));
    assert_eq!(r[1].1[0].target, Target::App("app0".into()));
    // Prefix match ranks before contains: "Mở Wi-Fi" vs "Tắt Wi-Fi" are both contains here,
    // so order follows input.
    assert_eq!(r[3].1[0].target, Target::Command(Cmd::Open(WIFI)));
    assert_eq!(r[5].1[0].title, "Tìm trên Google: wifi");
    assert_eq!(r[5].1[0].target, Target::Web(WebEngine::Google));
}

#[test]
fn build_results_prefix_before_contains() {
    let windows = vec![
        (1isize, "Ghi chú Chrome".to_string(), "Notepad".to_string()),
        (2isize, "Trang chủ".to_string(), "Chrome".to_string()),
        (3isize, "Chrome – Google".to_string(), "Chrome".to_string()),
    ];
    let r = build_results("chrome", &windows, &[], &[], &FileState::Done(vec![]), WebEngine::YouTube);
    let order: Vec<Target> = r[0].1.iter().map(|i| i.target.clone()).collect();
    assert_eq!(
        order,
        vec![Target::Window(3), Target::Window(1), Target::Window(2)]
    );
    assert_eq!(r.last().unwrap().1[0].title, "Tìm trên YouTube: chrome");
}

#[test]
fn build_results_web_always_present() {
    let r = build_results(
        "qqqzzz",
        &[(1, "Notepad".into(), "Notepad".into())],
        &[InstalledApp { name: "Paint".into(), launch: "p".into() }],
        &commands(WIFI, &full()),
        &FileState::Done(vec![]),
        WebEngine::Google,
    );
    assert_eq!(groups(&r), vec![Group::Web]);
    assert_eq!(r[0].1.len(), 1);
}

#[test]
fn build_results_files_pending_and_failed() {
    let r = build_results("abc", &[], &[], &[], &FileState::Pending, WebEngine::Google);
    assert_eq!(groups(&r), vec![Group::Files, Group::Web]);
    let pending = &r[0].1;
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].title, "Đang tìm…");
    assert_eq!(pending[0].target, Target::Pending);
    assert!(!pending[0].selectable());
    assert!(r[1].1[0].selectable());

    let r = build_results("abc", &[], &[], &[], &FileState::Failed, WebEngine::Google);
    assert_eq!(groups(&r), vec![Group::Files, Group::Web]);
    assert_eq!(r[0].1.len(), 1);
    assert_eq!(r[0].1[0].title, "Tìm file trong Explorer");
    assert_eq!(r[0].1[0].target, Target::FilesFallback);
    assert!(r[0].1[0].selectable());

    let r = build_results(
        "abc",
        &[],
        &[],
        &[],
        &FileState::Done(vec![FileHit {
            path: "D:\\x\\abc".into(),
            name: "abc".into(),
            is_dir: true,
        }]),
        WebEngine::Google,
    );
    assert_eq!(
        r[0].1[0].target,
        Target::File { path: "D:\\x\\abc".into(), is_dir: true }
    );
}

#[test]
fn build_results_empty_query_is_empty() {
    let r = build_results("  - ", &[], &[], &[], &FileState::Pending, WebEngine::Google);
    assert!(r.is_empty());
}

fn app_names(q: &str, names: &[&str]) -> Vec<String> {
    let apps: Vec<InstalledApp> =
        names.iter().map(|n| InstalledApp { name: (*n).to_owned(), launch: format!("x!{n}") }).collect();
    let r = build_results(q, &[], &apps, &[], &FileState::Done(vec![]), WebEngine::Google);
    r.into_iter()
        .filter(|(g, _)| *g == Group::Apps)
        .flat_map(|(_, items)| items.into_iter().map(|i| i.title))
        .collect()
}

const APPS: &[&str] = &["Visual Studio Code", "Visual Studio 2022", "Windows PowerShell", "Adobe Photoshop", "Microsoft Word", "Google Chrome", "Notepad"];

#[test]
fn smart_alias_and_initials() {
    assert_eq!(app_names("vs code", APPS)[0], "Visual Studio Code");
    assert_eq!(app_names("vscode", APPS)[0], "Visual Studio Code");
    assert_eq!(app_names("vsc", APPS)[0], "Visual Studio Code");
    let ps = app_names("ps", APPS);
    assert!(ps.contains(&"Windows PowerShell".to_owned()) && ps.contains(&"Adobe Photoshop".to_owned()));
}

#[test]
fn smart_any_order_and_typos() {
    assert_eq!(app_names("code studio", APPS), vec!["Visual Studio Code"]);
    assert_eq!(app_names("chorme", APPS), vec!["Google Chrome"]);
    assert!(app_names("nodepad", APPS).contains(&"Notepad".to_owned()));
    assert!(app_names("xyzq", APPS).is_empty());
}

#[test]
fn smart_exact_prefix_still_first() {
    assert_eq!(app_names("word", APPS)[0], "Microsoft Word");
    assert_eq!(app_names("note", APPS)[0], "Notepad");
}

#[test]
fn usage_breaks_ties_within_same_rank_only() {
    use windypill_core::module::search::build_results_with_usage;
    use windypill_core::usage::Usage;
    let apps: Vec<InstalledApp> = ["Chrome Beta", "Chrome Canary", "Calculator"]
        .iter()
        .map(|n| InstalledApp { name: (*n).into(), launch: format!("l:{n}") })
        .collect();
    let names = |u: &Usage| -> Vec<String> {
        let r = build_results_with_usage("chrome", &[], &apps, &[], &FileState::Done(vec![]), WebEngine::Google, u);
        r.iter().find(|(g, _)| *g == Group::Apps).unwrap().1.iter().map(|i| i.title.clone()).collect()
    };
    assert_eq!(names(&Usage::new()), ["Chrome Beta", "Chrome Canary"]);
    let mut u = Usage::new();
    u.bump("l:Chrome Canary");
    assert_eq!(names(&u), ["Chrome Canary", "Chrome Beta"]);
    // Hạng khớp tốt hơn vẫn thắng số lần dùng: "ca" đầu tên Calculator/Canary (hạng 0) trước "Chrome" (không chứa).
    let mut u = Usage::new();
    for _ in 0..9 {
        u.bump("l:Chrome Beta");
    }
    let r = build_results_with_usage("calc", &[], &apps, &[], &FileState::Done(vec![]), WebEngine::Google, &u);
    assert_eq!(r.iter().find(|(g, _)| *g == Group::Apps).unwrap().1[0].title, "Calculator");
}

#[test]
fn ocr_and_color_tiles_and_commands() {
    use windypill_core::module::{OCR, PICKCOLOR};
    let mut s = full();
    s.ocr_ready = true;
    let t = tile(OCR, &s).unwrap();
    assert_eq!((t.title.as_str(), t.subtitle.as_str()), ("Image to text", ""));
    assert_eq!(cmds(OCR, &s), vec![(Cmd::Open(OCR), "Image to text".to_string())]);
    // Tên cũ, tên mới và "ocr" đều tìm ra lệnh.
    for q in ["trich chu", "ocr", "image"] {
        let r = build_results(q, &[], &[], &commands(OCR, &s), &FileState::Done(vec![]), WebEngine::Google);
        let found = r.iter().find(|(g, _)| *g == Group::Commands).map(|(_, i)| i[0].target.clone());
        assert_eq!(found, Some(Target::Command(Cmd::Open(OCR))), "{q}");
    }
    s.ocr_ready = false;
    let t = tile(OCR, &s).unwrap();
    assert_eq!(t.subtitle, "Thiếu bộ OCR");
    assert!(t.icon.contains("opacity=\"0.4\""));
    assert_eq!(
        cmds(PICKCOLOR, &s),
        vec![(Cmd::Open(PICKCOLOR), "Lịch sử màu".to_string()), (Cmd::PickColor, "Lấy màu".to_string())]
    );
}
use windypill_core::panel::bluetooth::{
    kind_from_cod, BluetoothModel, BtDevice, BtKind, PairOutcome, PairPrompt, ADD, BACK, PIN_INPUT, RADIO, SETTINGS,
    SETTINGS_URI, TAG_FOUND, TAG_OP, TAG_PAIR_RESULT, TAG_RADIO,
};
use windypill_core::panel::widgets::{Button, Row, Tone};
use windypill_core::panel::{Action, EditKey, PanelInput, PanelKind, PanelModel, WidgetId};

fn dev(id: &str, name: &str, kind: BtKind, connected: bool) -> BtDevice {
    BtDevice { id: id.into(), name: name.into(), kind, connected }
}

fn paired() -> Vec<BtDevice> {
    vec![
        dev("bt#headset", "WH-1000XM4", BtKind::Audio, true),
        dev("bt#phone", "Pixel 7", BtKind::Phone, false),
        dev("bt#buds", "Galaxy Buds", BtKind::Audio, false),
    ]
}

fn ready(can_connect_audio: bool) -> BluetoothModel {
    let mut m = BluetoothModel::new(can_connect_audio);
    m.set_radio(Some(true));
    m.set_paired(paired());
    m
}

fn item(rows: &[Row], title: &str) -> (WidgetId, Option<String>, Option<Button>, bool) {
    rows.iter()
        .find_map(|r| match r {
            Row::Item { id, title: t, subtitle, trailing, enabled, .. } if t == title => {
                Some((*id, subtitle.clone(), trailing.clone(), *enabled))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no item {title}: {rows:?}"))
}

/// Bấm nút `label` đang hiện (dải nút / hàng nút).
fn press(m: &mut BluetoothModel, label: &str) -> Vec<Action> {
    let id = button(&m.rows(), label);
    click(m, id)
}

fn click(m: &mut BluetoothModel, id: WidgetId) -> Vec<Action> {
    m.input(PanelInput::Click(id))
}

fn status_texts(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter_map(|r| match r {
            Row::Status { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn action_buttons(rows: &[Row]) -> Vec<Button> {
    rows.iter()
        .filter_map(|r| match r {
            Row::Actions(b) => Some(b.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

fn button(rows: &[Row], label: &str) -> WidgetId {
    action_buttons(rows).into_iter().find(|b| b.label == label).unwrap_or_else(|| panic!("no {label}: {rows:?}")).id
}

#[test]
fn cod_kinds() {
    assert_eq!(kind_from_cod(0x240404), BtKind::Audio);
    assert_eq!(kind_from_cod(0x002580), BtKind::Input);
    assert_eq!(kind_from_cod(0x5a020c), BtKind::Phone);
    assert_eq!(kind_from_cod(0), BtKind::Other);
}

#[test]
fn rows_paired() {
    let m = ready(true);
    assert_eq!(m.kind(), PanelKind::Bluetooth);
    let rows = m.rows();
    assert_eq!(rows[0], Row::Header { title: "Bluetooth".into(), toggle: Some((RADIO, true)) });
    let (_, sub, btn, _) = item(&rows, "WH-1000XM4");
    // Không còn nút "Nối"/"Ngắt" cuối hàng: thao tác nằm trong dải nút.
    assert_eq!(btn, None);
    assert_eq!(sub.as_deref(), Some("Đã kết nối"));
    assert_eq!(item(&rows, "Pixel 7").2, None);
    assert_eq!(item(&rows, "Galaxy Buds").2, None);
    assert!(action_buttons(&rows).is_empty(), "no strip until a row is clicked");
    let n = rows.len();
    assert!(matches!(&rows[n - 2], Row::Link { id, title, .. } if *id == ADD && title == "＋ Thêm thiết bị"), "{rows:?}");
    assert!(matches!(&rows[n - 1], Row::Link { id, title, .. } if *id == SETTINGS && title == "Cài đặt Bluetooth"));
    assert!(!m.holds_open());
    assert_eq!(m.focused_input(), None);
}

fn row_id(m: &BluetoothModel, title: &str) -> WidgetId {
    item(&m.rows(), title).0
}

fn selected(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter_map(|r| match r {
            Row::Item { title, selected: true, .. } => Some(title.clone()),
            _ => None,
        })
        .collect()
}

/// Nhãn dải nút ngay dưới hàng `title` (rỗng nếu không có).
fn strip_under(rows: &[Row], title: &str) -> Vec<(String, bool)> {
    let i = rows.iter().position(|r| matches!(r, Row::Item { title: t, .. } if t == title)).unwrap();
    for r in &rows[i + 1..] {
        match r {
            Row::Actions(b) => return b.iter().map(|b| (b.label.clone(), b.enabled)).collect(),
            Row::Status { .. } => continue,
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

/// Mở dải của `title` rồi bấm nút `label` trong dải.
fn strip_click(m: &mut BluetoothModel, title: &str, label: &str) -> Vec<Action> {
    let id = row_id(m, title);
    if !selected(&m.rows()).contains(&title.to_owned()) {
        assert_eq!(click(m, id), vec![], "row click never acts");
    }
    let b = button(&m.rows(), label);
    click(m, b)
}

fn labels(v: &[(&str, bool)]) -> Vec<(String, bool)> {
    v.iter().map(|(l, e)| ((*l).to_owned(), *e)).collect()
}

#[test]
fn row_click_opens_one_strip_per_kind() {
    let mut m = ready(true);
    let h = row_id(&m, "WH-1000XM4");
    assert_eq!(click(&mut m, h), vec![]);
    let rows = m.rows();
    assert_eq!(selected(&rows), vec!["WH-1000XM4".to_owned()]);
    assert_eq!(strip_under(&rows, "WH-1000XM4"), labels(&[("Ngắt kết nối", true), ("Quên thiết bị", true)]));
    // Hàng khác: dải chuyển sang (chỉ một dải).
    let b = row_id(&m, "Galaxy Buds");
    click(&mut m, b);
    let rows = m.rows();
    assert_eq!(selected(&rows), vec!["Galaxy Buds".to_owned()]);
    assert_eq!(action_buttons(&rows).len(), 2);
    assert_eq!(strip_under(&rows, "Galaxy Buds"), labels(&[("Kết nối", true), ("Quên thiết bị", true)]));
    // Thiết bị khác (điện thoại) chưa nối: Quên + Cài đặt.
    let p = row_id(&m, "Pixel 7");
    click(&mut m, p);
    assert_eq!(strip_under(&m.rows(), "Pixel 7"), labels(&[("Quên thiết bị", true), ("Cài đặt Bluetooth", true)]));
    // Bấm lại → đóng.
    click(&mut m, p);
    assert!(selected(&m.rows()).is_empty());
    assert!(action_buttons(&m.rows()).is_empty());
}

#[test]
fn connected_non_audio_only_forget() {
    let mut m = BluetoothModel::new(true);
    m.set_radio(Some(true));
    m.set_paired(vec![dev("bt#kb", "MX Keys", BtKind::Input, true)]);
    let id = row_id(&m, "MX Keys");
    click(&mut m, id);
    assert_eq!(strip_under(&m.rows(), "MX Keys"), labels(&[("Quên thiết bị", true)]));
}

#[test]
fn non_audio_settings_button_opens_settings() {
    let mut m = ready(true);
    assert_eq!(strip_click(&mut m, "Pixel 7", "Cài đặt Bluetooth"), vec![Action::OpenSettings(SETTINGS_URI)]);
}

#[test]
fn audio_connect_disconnect() {
    let mut m = ready(true);
    assert_eq!(strip_click(&mut m, "Galaxy Buds", "Kết nối"), vec![Action::BtConnect("bt#buds".into())]);
    assert!(status_texts(&m.rows()).contains(&"Đang kết nối…".to_owned()));
    assert!(strip_under(&m.rows(), "Galaxy Buds").is_empty(), "busy line replaces the strip");
    // Xong: đánh dấu nối, đóng dải, xin đọc lại danh sách (trạng thái thật).
    assert_eq!(m.posted(TAG_OP, Box::new(("bt#buds".to_owned(), true))), vec![Action::BtRefreshPaired]);
    let rows = m.rows();
    assert_eq!(item(&rows, "Galaxy Buds").1.as_deref(), Some("Đã kết nối"));
    assert!(selected(&rows).is_empty());
    assert!(!status_texts(&rows).iter().any(|t| t.starts_with("Đang")));

    assert_eq!(strip_click(&mut m, "WH-1000XM4", "Ngắt kết nối"), vec![Action::BtDisconnect("bt#headset".into())]);
    assert!(status_texts(&m.rows()).contains(&"Đang ngắt kết nối…".to_owned()));
    assert_eq!(m.posted(TAG_OP, Box::new(("bt#headset".to_owned(), true))), vec![Action::BtRefreshPaired]);
    assert_eq!(item(&m.rows(), "WH-1000XM4").1, None);

    // Lớp hệ thống không nối được: "Kết nối" mở Settings.
    let mut s = ready(false);
    assert_eq!(strip_click(&mut s, "Galaxy Buds", "Kết nối"), vec![Action::OpenSettings("ms-settings:bluetooth")]);
    assert_eq!(click(&mut s, SETTINGS), vec![Action::OpenSettings(SETTINGS_URI)]);
    assert_eq!(SETTINGS_URI, "ms-settings:bluetooth");
}

#[test]
fn forget_device() {
    let mut m = ready(true);
    assert_eq!(strip_click(&mut m, "Pixel 7", "Quên thiết bị"), vec![Action::BtForget("bt#phone".into())]);
    assert!(status_texts(&m.rows()).contains(&"Đang quên thiết bị…".to_owned()));
    assert_eq!(m.posted(TAG_OP, Box::new(("bt#phone".to_owned(), true))), vec![Action::BtRefreshPaired]);
    let rows = m.rows();
    assert!(!rows.iter().any(|r| matches!(r, Row::Item { title, .. } if title == "Pixel 7")), "{rows:?}");
    assert!(action_buttons(&rows).is_empty());
    // Tai nghe đang nối cũng quên được (không hỏi xác nhận).
    assert_eq!(strip_click(&mut m, "WH-1000XM4", "Quên thiết bị"), vec![Action::BtForget("bt#headset".into())]);
    // Lỗi: dòng đỏ, dải mở lại, thiết bị còn.
    assert_eq!(m.posted(TAG_OP, Box::new(("bt#headset".to_owned(), false))), vec![]);
    let rows = m.rows();
    assert!(rows.contains(&Row::Status { text: "Không quên được thiết bị".into(), tone: Tone::Error }), "{rows:?}");
    assert_eq!(strip_under(&rows, "WH-1000XM4"), labels(&[("Ngắt kết nối", true), ("Quên thiết bị", true)]));
    // Danh sách đọc lại không còn hàng đang mở: dải và lỗi bỏ.
    m.set_paired(vec![dev("bt#buds", "Galaxy Buds", BtKind::Audio, false)]);
    let rows = m.rows();
    assert!(action_buttons(&rows).is_empty() && selected(&rows).is_empty());
    assert!(!status_texts(&rows).iter().any(|t| t.starts_with("Không")));
}

#[test]
fn busy_ignores_repeat() {
    let mut m = ready(true);
    assert_eq!(strip_click(&mut m, "Galaxy Buds", "Kết nối"), vec![Action::BtConnect("bt#buds".into())]);
    // Một thao tác một lúc: dải của thiết bị khác bị khoá, bấm không làm gì.
    let h = row_id(&m, "WH-1000XM4");
    click(&mut m, h);
    assert_eq!(strip_under(&m.rows(), "WH-1000XM4"), labels(&[("Ngắt kết nối", false), ("Quên thiết bị", false)]));
    assert_eq!(press(&mut m, "Ngắt kết nối"), vec![]);
    assert_eq!(press(&mut m, "Quên thiết bị"), vec![]);
    // Dòng bận của thiết bị đang chạy vẫn hiện.
    assert!(status_texts(&m.rows()).contains(&"Đang kết nối…".to_owned()));
    // Kết quả của id khác không gỡ trạng thái bận.
    assert_eq!(m.posted(TAG_OP, Box::new(("bt#phone".to_owned(), true))), vec![]);
    assert_eq!(press(&mut m, "Ngắt kết nối"), vec![]);
    // Thất bại: dòng lỗi đỏ ngắn dưới thiết bị, dải của nó mở lại, hết bận.
    m.op_done("bt#buds", false);
    let rows = m.rows();
    assert!(rows.contains(&Row::Status { text: "Không kết nối được".into(), tone: Tone::Error }), "{rows:?}");
    assert_eq!(selected(&rows), vec!["Galaxy Buds".to_owned()]);
    assert_eq!(strip_under(&rows, "Galaxy Buds"), labels(&[("Kết nối", true), ("Quên thiết bị", true)]));
    assert_eq!(press(&mut m, "Kết nối"), vec![Action::BtConnect("bt#buds".into())]);
    assert!(!status_texts(&m.rows()).iter().any(|t| t.starts_with("Không")), "new attempt clears the error");
    // Ngắt thất bại.
    m.op_done("bt#buds", true);
    strip_click(&mut m, "Galaxy Buds", "Ngắt kết nối");
    m.op_done("bt#buds", false);
    assert!(m.rows().contains(&Row::Status { text: "Không ngắt kết nối được".into(), tone: Tone::Error }));
}

#[test]
fn op_worker_failure_ends_busy() {
    let mut m = ready(true);
    strip_click(&mut m, "Pixel 7", "Quên thiết bị");
    assert_eq!(m.worker_failed(TAG_OP), vec![]);
    let rows = m.rows();
    assert!(rows.contains(&Row::Status { text: "Không quên được thiết bị".into(), tone: Tone::Error }), "{rows:?}");
    item(&rows, "Pixel 7");
}

#[test]
fn no_old_wording() {
    let mut text = String::new();
    for (title, label) in [("Galaxy Buds", "Kết nối"), ("WH-1000XM4", "Ngắt kết nối")] {
        let mut m = ready(true);
        strip_click(&mut m, title, label);
        text += &format!("{:?}", m.rows());
        let id = match label {
            "Kết nối" => "bt#buds",
            _ => "bt#headset",
        };
        m.op_done(id, false);
        text += &format!("{:?}", m.rows());
    }
    for old in ["Đang nối", "Đang ngắt…", "\"Ngắt\"", "\"Nối\"", "Không nối được", "Không ngắt được"] {
        assert!(!text.contains(old), "old wording {old}: {text}");
    }
}

#[test]
fn add_device_flow() {
    let mut m = ready(true);
    assert_eq!(click(&mut m, ADD), vec![Action::BtStartDiscovery]);
    assert!(m.holds_open());
    assert!(status_texts(&m.rows()).iter().any(|t| t.contains("Đang tìm")));

    m.found(dev("bt#kb", "MX Keys", BtKind::Input, false));
    m.found(dev("bt#tv", "Sony TV", BtKind::Other, false));
    m.found(dev("bt#tv", "Sony Bravia", BtKind::Other, false)); // cập nhật tên, không thêm hàng
    // Thiết bị đã ghép đôi không hiện trong danh sách tìm thấy.
    m.found(dev("bt#phone", "Pixel 7", BtKind::Phone, false));
    let rows = m.rows();
    assert_eq!(rows.iter().filter(|r| matches!(r, Row::Item { .. })).count(), 2, "{rows:?}");
    let (kb, ..) = item(&rows, "MX Keys");
    let (tv, ..) = item(&rows, "Sony Bravia");
    m.lost("bt#tv");
    assert!(!m.rows().iter().any(|r| matches!(r, Row::Item { title, .. } if title == "Sony Bravia")));
    // Id của hàng ổn định khi danh sách đổi: hàng đã mất không còn bấm được.
    assert_eq!(click(&mut m, tv), vec![]);

    assert_eq!(click(&mut m, kb), vec![Action::BtPair("bt#kb".into())]);
    assert!(m.holds_open());
    assert!(m.holds_open_without_focus());
    assert_eq!(click(&mut m, kb), vec![], "pair twice");

    // ProvidePin: ô nhập PIN, Enter gửi PIN rồi ô nhập rỗng.
    m.prompt("bt#kb", PairPrompt::ProvidePin);
    assert_eq!(m.focused_input(), Some(PIN_INPUT));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Input { id, .. } if *id == PIN_INPUT)));
    for c in "0000".chars() {
        m.input(PanelInput::Char(c));
    }
    let out = m.input(PanelInput::Key(EditKey::Enter));
    assert_eq!(out, vec![Action::BtPairRespond { accept: true, pin: Some("0000".into()) }]);
    assert!(!format!("{out:?}").contains("0000"));
    assert_eq!(m.focused_input(), None);
    assert!(m.holds_open_without_focus(), "still pairing until result");

    // ConfirmPinMatch: mã trong dòng trạng thái, hai nút.
    m.prompt("bt#kb", PairPrompt::ConfirmPinMatch("123456".into()));
    let rows = m.rows();
    assert!(status_texts(&rows).iter().any(|t| t.contains("123456")), "{rows:?}");
    let labels: Vec<String> = action_buttons(&rows).into_iter().map(|b| b.label).collect();
    assert_eq!(labels, vec!["Đồng ý".to_owned(), "Huỷ".to_owned()]);
    assert!(!format!("{:?}", PairPrompt::ConfirmPinMatch("123456".into())).contains("123456"));
    let cancel = button(&rows, "Huỷ");
    assert_eq!(click(&mut m, cancel), vec![Action::BtPairRespond { accept: false, pin: None }]);
    assert!(!m.holds_open_without_focus());
    assert!(m.holds_open(), "still on the add screen");

    // Ghép lại, đồng ý, thành công → về danh sách, hết giữ bảng, dừng tìm.
    assert_eq!(click(&mut m, kb), vec![Action::BtPair("bt#kb".into())]);
    m.prompt("bt#kb", PairPrompt::ConfirmOnly);
    let ok = button(&m.rows(), "Đồng ý");
    assert_eq!(click(&mut m, ok), vec![Action::BtPairRespond { accept: true, pin: None }]);
    let out = m.posted(TAG_PAIR_RESULT, Box::new(("bt#kb".to_owned(), PairOutcome::Paired)));
    assert_eq!(out, vec![Action::BtStopDiscovery]);
    assert!(!m.holds_open());
    assert!(!m.holds_open_without_focus());
    let rows = m.rows();
    assert!(matches!(&rows[0], Row::Header { title, .. } if title == "Bluetooth"));
    item(&rows, "MX Keys");
}

#[test]
fn add_device_back_and_failure() {
    let mut m = ready(true);
    click(&mut m, ADD);
    m.found(dev("bt#kb", "MX Keys", BtKind::Input, false));
    let (kb, ..) = item(&m.rows(), "MX Keys");
    click(&mut m, kb);
    m.pair_result("bt#kb", PairOutcome::Failed("timeout".into()));
    assert!(m.holds_open(), "failure stays on the add screen");
    assert!(!m.holds_open_without_focus());
    assert!(status_texts(&m.rows()).iter().any(|t| t.contains("MX Keys")));
    // Đang ghép đôi mà bấm Quay lại: huỷ ghép đôi rồi dừng tìm.
    click(&mut m, kb);
    m.prompt("bt#kb", PairPrompt::ProvidePin);
    m.input(PanelInput::Char('1'));
    assert_eq!(
        click(&mut m, BACK),
        vec![Action::BtPairRespond { accept: false, pin: None }, Action::BtStopDiscovery]
    );
    assert!(!m.holds_open());
    assert_eq!(m.focused_input(), None);
}

#[test]
fn pairing_hold_survives_refused_focus() {
    // Ruling M7: holds_open_without_focus() đúng suốt lúc ghép đôi, kể cả khi đang chờ PIN (ô nhập có focus).
    let mut m = ready(true);
    click(&mut m, ADD);
    assert!(!m.holds_open_without_focus(), "searching only");
    m.found(dev("bt#kb", "MX Keys", BtKind::Input, false));
    let (kb, ..) = item(&m.rows(), "MX Keys");
    click(&mut m, kb);
    m.prompt("bt#kb", PairPrompt::ProvidePin);
    assert!(m.focused_input().is_some());
    assert!(m.holds_open() && m.holds_open_without_focus());
}

#[test]
fn radio_off_leaves_add_screen() {
    let mut m = ready(true);
    click(&mut m, ADD);
    let out = m.posted(TAG_RADIO, Box::new(Some(false)));
    assert_eq!(out, vec![Action::BtStopDiscovery]);
    assert!(!m.holds_open());
    let rows = m.rows();
    assert_eq!(rows[0], Row::Header { title: "Bluetooth".into(), toggle: Some((RADIO, false)) });
    assert!(!rows.iter().any(|r| matches!(r, Row::Item { .. } | Row::Link { id: ADD, .. })));
    assert_eq!(click(&mut m, RADIO), vec![Action::BtSetRadio(true)]);
    assert!(m.rows().iter().any(|r| matches!(r, Row::Link { id: ADD, .. })));
}

#[test]
fn no_adapter_status() {
    let mut m = ready(true);
    m.set_radio(None);
    let rows = m.rows();
    assert_eq!(rows[0], Row::Status { text: "Không tìm thấy Bluetooth".into(), tone: Tone::Normal });
    assert!(!rows.iter().any(|r| matches!(r, Row::Item { .. })));
    assert!(matches!(rows.last(), Some(Row::Link { id, .. }) if *id == SETTINGS));
    assert_eq!(click(&mut m, ADD), vec![]);
}

fn pairing_kb() -> (BluetoothModel, WidgetId) {
    let mut m = ready(true);
    click(&mut m, ADD);
    m.found(dev("bt#kb", "MX Keys", BtKind::Input, false));
    let (kb, ..) = item(&m.rows(), "MX Keys");
    assert_eq!(click(&mut m, kb), vec![Action::BtPair("bt#kb".into())]);
    (m, kb)
}

#[test]
fn pair_worker_failure_ends_pairing() {
    let (mut m, _) = pairing_kb();
    m.prompt("bt#kb", PairPrompt::ProvidePin);
    m.input(PanelInput::Char('1'));
    assert_eq!(m.worker_failed(TAG_PAIR_RESULT), vec![]);
    assert!(!m.holds_open_without_focus(), "hold ends");
    assert_eq!(m.focused_input(), None, "PIN field gone");
    assert!(status_texts(&m.rows()).iter().any(|t| t.contains("MX Keys")), "error status");
    // PIN đã xoá: ghép lại rồi hỏi PIN, ô nhập rỗng (nút gửi tắt).
    let (kb, ..) = item(&m.rows(), "MX Keys");
    click(&mut m, kb);
    m.prompt("bt#kb", PairPrompt::ProvidePin);
    let rows = m.rows();
    assert!(rows.iter().any(|r| matches!(r, Row::Input { display, submit, .. } if display.is_empty() && !submit.enabled)));
}

#[test]
fn radio_off_keeps_busy_until_op_done() {
    let mut m = ready(true);
    assert_eq!(strip_click(&mut m, "Galaxy Buds", "Kết nối"), vec![Action::BtConnect("bt#buds".into())]);
    m.posted(TAG_RADIO, Box::new(Some(false)));
    m.posted(TAG_RADIO, Box::new(Some(true)));
    // Việc nối vẫn chạy: không cho thao tác khác.
    assert!(status_texts(&m.rows()).contains(&"Đang kết nối…".to_owned()));
    let h = row_id(&m, "WH-1000XM4");
    click(&mut m, h);
    assert_eq!(press(&mut m, "Quên thiết bị"), vec![]);
    // Bấm tắt radio cũng không gỡ bận.
    assert_eq!(click(&mut m, RADIO), vec![Action::BtSetRadio(false)]);
    assert_eq!(click(&mut m, RADIO), vec![Action::BtSetRadio(true)]);
    let b = row_id(&m, "Galaxy Buds");
    click(&mut m, b);
    assert!(strip_under(&m.rows(), "Galaxy Buds").is_empty(), "still busy");
    m.op_done("bt#buds", false);
    assert_eq!(press(&mut m, "Kết nối"), vec![Action::BtConnect("bt#buds".into())]);
}

#[test]
fn radio_lost_while_pairing_cancels_and_stops() {
    let (mut m, _) = pairing_kb();
    let out = m.posted(TAG_RADIO, Box::new(None::<bool>));
    assert_eq!(out, vec![Action::BtPairRespond { accept: false, pin: None }, Action::BtStopDiscovery]);
    assert!(!m.holds_open());
    assert!(!m.holds_open_without_focus());
}

#[test]
fn discovery_failure_shows_status_and_releases_hold() {
    let mut m = ready(true);
    assert_eq!(click(&mut m, ADD), vec![Action::BtStartDiscovery]);
    assert!(m.holds_open());
    assert_eq!(m.worker_failed(TAG_FOUND), vec![Action::BtStopDiscovery]);
    assert!(!m.holds_open(), "failed search must not hold the panel");
    let rows = m.rows();
    assert!(rows.contains(&Row::Status { text: "Không tìm được thiết bị".into(), tone: Tone::Error }), "{rows:?}");
    assert!(!status_texts(&rows).iter().any(|t| t.contains("Đang tìm")));
    // Quay lại rồi thêm lại: tìm lại, giữ bảng.
    assert_eq!(click(&mut m, BACK), vec![Action::BtStopDiscovery]);
    assert_eq!(click(&mut m, ADD), vec![Action::BtStartDiscovery]);
    assert!(m.holds_open());
    assert!(status_texts(&m.rows()).iter().any(|t| t.contains("Đang tìm")));
    // Ngoài màn thêm thiết bị: bỏ qua.
    click(&mut m, BACK);
    assert_eq!(m.worker_failed(TAG_FOUND), vec![]);
    assert!(!m.holds_open());
}

#[test]
fn loading_then_empty() {
    let m = BluetoothModel::new(true);
    assert_eq!(status_texts(&m.rows()), vec!["Đang đọc Bluetooth…".to_owned()]);
    let mut m = BluetoothModel::new(true);
    m.set_radio(Some(true));
    m.set_paired(Vec::new());
    assert!(status_texts(&m.rows()).iter().any(|t| t == "Chưa ghép đôi thiết bị nào"));
}

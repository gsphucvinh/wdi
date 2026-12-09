use windypill_core::panel::bluetooth::{
    kind_from_cod, BluetoothModel, BtDevice, BtKind, FORGET, RADIO, SETTINGS, SETTINGS_URI, TAG_OP, TAG_RADIO,
};
use windypill_core::panel::widgets::{Button, Row, Tone};
use windypill_core::panel::{Action, PanelInput, PanelKind, PanelModel, WidgetId};

/// Dòng lỗi đỏ đang đếm ngược.
fn err(text: &str, left: u8) -> Row {
    Row::Status { text: format!("{text} · {left}"), tone: Tone::Error }
}

/// Cho đồng hồ chạy qua hết đếm ngược (gắn mốc ở `t0`, tick từng giây tới khi model hết hạn).
fn run_out(m: &mut BluetoothModel, t0: u64) -> Vec<Action> {
    m.arm(t0);
    let mut out = Vec::new();
    let mut now = t0;
    while let Some(d) = m.deadline() {
        assert!(d > now || d == now, "deadline never goes backwards");
        now = d;
        out.extend(m.tick(now));
        m.arm(now);
        assert!(now - t0 <= 10_000, "countdown must end");
    }
    out
}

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
    // Ruling C2: không còn "＋ Thêm thiết bị"; vạch ngăn rồi "Cài đặt Bluetooth".
    assert_eq!(rows[n - 2], Row::Separator, "{rows:?}");
    assert!(matches!(&rows[n - 1], Row::Link { id, title, .. } if *id == SETTINGS && title == "Cài đặt Bluetooth"));
    assert_eq!(rows.iter().filter(|r| matches!(r, Row::Link { .. })).count(), 1, "{rows:?}");
    assert!(!format!("{rows:?}").contains("Thêm thiết bị"));
    assert!(!m.holds_open());
    assert_eq!(m.focused_input(), None);
    assert_eq!(m.deadline(), None, "idle: no timer");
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
    // Lần một chỉ hỏi lại; bấm chỗ khác thì thôi.
    assert!(strip_click(&mut m, "Pixel 7", "Quên thiết bị").is_empty());
    assert!(strip_under(&m.rows(), "Pixel 7").iter().any(|b| b.0 == "Quên?"));
    click(&mut m, WidgetId(9_999));
    assert!(strip_under(&m.rows(), "Pixel 7").iter().any(|b| b.0 == "Quên thiết bị"));
    assert!(click(&mut m, FORGET).is_empty());
    assert_eq!(click(&mut m, FORGET), vec![Action::BtForget("bt#phone".into())]);
    assert!(status_texts(&m.rows()).contains(&"Đang quên thiết bị…".to_owned()));
    assert_eq!(m.posted(TAG_OP, Box::new(("bt#phone".to_owned(), true))), vec![Action::BtRefreshPaired]);
    let rows = m.rows();
    assert!(!rows.iter().any(|r| matches!(r, Row::Item { title, .. } if title == "Pixel 7")), "{rows:?}");
    assert!(action_buttons(&rows).is_empty());
    // Tai nghe đang nối cũng quên được.
    assert!(strip_click(&mut m, "WH-1000XM4", "Quên thiết bị").is_empty());
    assert_eq!(click(&mut m, FORGET), vec![Action::BtForget("bt#headset".into())]);
    // Lỗi: dòng đỏ đếm ngược (dải ẩn), thiết bị còn; hết đếm thì dải hiện lại.
    assert_eq!(m.posted(TAG_OP, Box::new(("bt#headset".to_owned(), false))), vec![]);
    let rows = m.rows();
    assert!(rows.contains(&err("Không quên được thiết bị", 3)), "{rows:?}");
    assert!(strip_under(&rows, "WH-1000XM4").is_empty(), "{rows:?}");
    assert_eq!(selected(&rows), vec!["WH-1000XM4".to_owned()]);
    assert_eq!(run_out(&mut m, 0), vec![]);
    assert_eq!(strip_under(&m.rows(), "WH-1000XM4"), labels(&[("Ngắt kết nối", true), ("Quên thiết bị", true)]));
    // Lỗi mới rồi danh sách đọc lại không còn hàng đang mở: dải và lỗi bỏ, không còn hạn.
    strip_click(&mut m, "WH-1000XM4", "Quên thiết bị");
    click(&mut m, FORGET);
    m.op_done("bt#headset", false);
    m.set_paired(vec![dev("bt#buds", "Galaxy Buds", BtKind::Audio, false)]);
    let rows = m.rows();
    assert!(action_buttons(&rows).is_empty() && selected(&rows).is_empty());
    assert!(!status_texts(&rows).iter().any(|t| t.starts_with("Không")));
    m.arm(0);
    assert_eq!(m.deadline(), None);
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
    // Thất bại: dòng lỗi đỏ ngắn dưới thiết bị đếm ngược 3 → 2 → 1 rồi mất; dải của nó hiện lại; hết bận.
    m.op_done("bt#buds", false);
    let rows = m.rows();
    assert!(rows.contains(&err("Không kết nối được", 3)), "{rows:?}");
    assert_eq!(selected(&rows), vec!["Galaxy Buds".to_owned()]);
    assert!(strip_under(&rows, "Galaxy Buds").is_empty(), "error replaces the strip while counting");
    m.arm(5_000);
    assert_eq!(m.deadline(), Some(6_000));
    assert_eq!(m.tick(5_999), vec![], "early tick: nothing");
    assert!(m.rows().contains(&err("Không kết nối được", 3)));
    m.tick(6_000);
    m.arm(6_000);
    assert!(m.rows().contains(&err("Không kết nối được", 2)));
    assert_eq!(m.deadline(), Some(7_000));
    m.tick(7_000);
    assert!(m.rows().contains(&err("Không kết nối được", 1)));
    m.tick(8_000);
    let rows = m.rows();
    assert!(!status_texts(&rows).iter().any(|t| t.starts_with("Không")), "{rows:?}");
    assert_eq!(m.deadline(), None, "no timer once the error is gone");
    assert_eq!(strip_under(&rows, "Galaxy Buds"), labels(&[("Kết nối", true), ("Quên thiết bị", true)]));
    assert_eq!(press(&mut m, "Kết nối"), vec![Action::BtConnect("bt#buds".into())]);
    // Ngắt thất bại.
    m.op_done("bt#buds", true);
    strip_click(&mut m, "Galaxy Buds", "Ngắt kết nối");
    m.op_done("bt#buds", false);
    assert!(m.rows().contains(&err("Không ngắt kết nối được", 3)));
}

#[test]
fn user_action_clears_error_at_once() {
    let mut m = ready(true);
    strip_click(&mut m, "Galaxy Buds", "Kết nối");
    m.op_done("bt#buds", false);
    m.arm(0);
    // Bấm chính hàng lỗi: chỉ xoá lỗi (dải hiện lại ngay, hàng vẫn mở), không còn hạn.
    let b = row_id(&m, "Galaxy Buds");
    assert_eq!(click(&mut m, b), vec![]);
    let rows = m.rows();
    assert!(!status_texts(&rows).iter().any(|t| t.starts_with("Không")), "{rows:?}");
    assert_eq!(strip_under(&rows, "Galaxy Buds"), labels(&[("Kết nối", true), ("Quên thiết bị", true)]));
    assert_eq!(m.deadline(), None);
    // Lỗi khác, rồi bấm hàng khác: lỗi mất, hàng kia mở.
    press(&mut m, "Kết nối");
    m.op_done("bt#buds", false);
    let p = row_id(&m, "Pixel 7");
    click(&mut m, p);
    let rows = m.rows();
    assert!(!status_texts(&rows).iter().any(|t| t.starts_with("Không")), "{rows:?}");
    assert_eq!(selected(&rows), vec!["Pixel 7".to_owned()]);
    // Lỗi rồi gạt radio: lỗi mất.
    strip_click(&mut m, "Galaxy Buds", "Kết nối");
    m.op_done("bt#buds", false);
    assert_eq!(click(&mut m, RADIO), vec![Action::BtSetRadio(false)]);
    assert!(!status_texts(&m.rows()).iter().any(|t| t.starts_with("Không")));
}

#[test]
fn radio_off_hides_list() {
    let mut m = ready(true);
    let out = m.posted(TAG_RADIO, Box::new(Some(false)));
    assert_eq!(out, vec![]);
    let rows = m.rows();
    assert_eq!(rows[0], Row::Header { title: "Bluetooth".into(), toggle: Some((RADIO, false)) });
    assert!(!rows.iter().any(|r| matches!(r, Row::Item { .. })));
    assert_eq!(click(&mut m, RADIO), vec![Action::BtSetRadio(true)]);
    assert!(m.rows().iter().any(|r| matches!(r, Row::Item { .. })));
}

#[test]
fn no_adapter_status() {
    let mut m = ready(true);
    m.set_radio(None);
    let rows = m.rows();
    assert_eq!(rows[0], Row::Status { text: "Không tìm thấy Bluetooth".into(), tone: Tone::Normal });
    assert!(!rows.iter().any(|r| matches!(r, Row::Item { .. })));
    assert!(matches!(rows.last(), Some(Row::Link { id, .. }) if *id == SETTINGS));
}

#[test]
fn op_worker_failure_ends_busy() {
    let mut m = ready(true);
    strip_click(&mut m, "Pixel 7", "Quên thiết bị");
    click(&mut m, FORGET);
    assert_eq!(m.worker_failed(TAG_OP), vec![]);
    let rows = m.rows();
    assert!(rows.contains(&err("Không quên được thiết bị", 3)), "{rows:?}");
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
    run_out(&mut m, 0);
    assert_eq!(press(&mut m, "Kết nối"), vec![Action::BtConnect("bt#buds".into())]);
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

#[test]
fn failed_reads_do_not_stay_loading() {
    use windypill_core::panel::bluetooth::TAG_PAIRED;
    // Việc đọc radio hỏng khi chưa có giá trị: "Không tìm thấy Bluetooth", không kẹt "Đang đọc…".
    let mut m = BluetoothModel::new(true);
    m.worker_failed(TAG_RADIO);
    assert_eq!(status_texts(&m.rows()), vec!["Không tìm thấy Bluetooth".to_owned()]);
    // Đọc danh sách hỏng: danh sách rỗng.
    let mut m = BluetoothModel::new(true);
    m.set_radio(Some(true));
    m.worker_failed(TAG_PAIRED);
    assert!(status_texts(&m.rows()).iter().any(|t| t == "Chưa ghép đôi thiết bị nào"));
    // Giá trị đã biết: giữ nguyên.
    let mut m = ready(true);
    m.worker_failed(TAG_RADIO);
    m.worker_failed(TAG_PAIRED);
    assert_eq!(format!("{:?}", m.rows()), format!("{:?}", ready(true).rows()));
}

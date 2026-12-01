use windypill_core::panel::widgets::{Button, Row, Tone};
use windypill_core::panel::wifi::{
    classify_reason, merge_networks, net_id, profile_xml, ConnectOutcome, LinkState, Network, RawNetwork, WifiModel,
    WifiUpdate, CANCEL, CONNECT, DISCONNECT, FORGET, INPUT, OPEN_SETTINGS, REASON_NETWORK_NOT_AVAILABLE, SETTINGS,
    SETTINGS_URI, SUBMIT, TAG_RADIO, TAG_UPDATE, TOGGLE,
};
use windypill_core::panel::{Action, EditKey, PanelInput, PanelKind, PanelModel, WidgetId, WifiAuth};

fn raw(ssid: &[u8], signal: u8, auth: WifiAuth, connected: bool, profile: Option<&str>) -> RawNetwork {
    RawNetwork { ssid: ssid.to_vec(), signal, auth, connected, profile: profile.map(str::to_owned) }
}

fn net(ssid: &[u8], signal: u8, auth: WifiAuth, connected: bool, profile: Option<&str>) -> Network {
    Network {
        ssid: ssid.to_vec(),
        name: String::from_utf8_lossy(ssid).into_owned(),
        signal,
        auth,
        connected,
        profile: profile.map(str::to_owned),
    }
}

/// Bảng có sóng: A đang nối, B đã lưu, C mới (WPA2), D mở, E doanh nghiệp.
fn model() -> WifiModel {
    let mut m = WifiModel::new();
    m.set_radio(Some(true));
    m.set_networks(vec![
        net(b"A", 90, WifiAuth::Wpa2Psk, true, Some("A")),
        net(b"B", 70, WifiAuth::Wpa2Psk, false, Some("B")),
        net(b"C", 60, WifiAuth::Wpa2Psk, false, None),
        net(b"D", 50, WifiAuth::Open, false, None),
        net(b"E", 40, WifiAuth::Enterprise, false, None),
    ]);
    m
}

fn titles(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter_map(|r| match r {
            Row::Item { title, .. } => Some(title.clone()),
            _ => None,
        })
        .collect()
}

/// Vị trí hàng Item có tiêu đề `name`.
fn item_pos(rows: &[Row], name: &str) -> usize {
    rows.iter().position(|r| matches!(r, Row::Item { title, .. } if title == name)).expect(name)
}

fn statuses(rows: &[Row]) -> Vec<(String, Tone)> {
    rows.iter()
        .filter_map(|r| match r {
            Row::Status { text, tone } => Some((text.clone(), *tone)),
            _ => None,
        })
        .collect()
}

fn input_row(rows: &[Row]) -> Option<(usize, String, bool)> {
    rows.iter().enumerate().find_map(|(i, r)| match r {
        Row::Input { display, submit, .. } => Some((i, display.clone(), submit.enabled)),
        _ => None,
    })
}

/// Các dải nút (hàng `Actions`) đang hiện: (vị trí, nút).
fn strips(rows: &[Row]) -> Vec<(usize, Vec<Button>)> {
    rows.iter()
        .enumerate()
        .filter_map(|(i, r)| match r {
            Row::Actions(b) => Some((i, b.clone())),
            _ => None,
        })
        .collect()
}

/// Dải nút duy nhất: nhãn và id.
fn strip(rows: &[Row]) -> Vec<(String, WidgetId)> {
    let s = strips(rows);
    assert_eq!(s.len(), 1, "exactly one strip: {rows:?}");
    s[0].1.iter().map(|b| (b.label.clone(), b.id)).collect()
}

fn busy(m: &WifiModel) -> bool {
    statuses(&m.rows()).iter().any(|(_, t)| *t == Tone::Busy)
}

fn type_str(m: &mut WifiModel, s: &str) {
    for c in s.chars() {
        assert!(m.input(PanelInput::Char(c)).is_empty());
    }
}

fn click(m: &mut WifiModel, id: WidgetId) -> Vec<Action> {
    m.input(PanelInput::Click(id))
}

/// Mở dải nút của mạng thứ `i` rồi bấm `button`.
fn strip_click(m: &mut WifiModel, i: usize, button: WidgetId) -> Vec<Action> {
    assert!(click(m, net_id(i)).is_empty(), "clicking a row never connects");
    click(m, button)
}

#[test]
fn merge_rules() {
    let v = merge_networks(vec![
        raw(b"Weak", 95, WifiAuth::Wpa2Psk, false, None),
        raw(b"Nha_Bill", 40, WifiAuth::Wpa2Psk, false, None),
        raw(b"", 99, WifiAuth::Open, false, None),
        raw(&[0xff, 0x41], 30, WifiAuth::Open, false, None),
        raw(b"Nha_Bill", 80, WifiAuth::Wpa2Psk, false, None),
        raw(b"Saved", 20, WifiAuth::Wpa2Psk, false, Some("Saved")),
        raw(b"Cafe", 10, WifiAuth::Open, true, Some("Cafe")),
    ]);
    let names: Vec<&str> = v.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, vec!["Cafe", "Saved", "Weak", "Nha_Bill", "\u{FFFD}A"]);
    let nha = v.iter().find(|n| n.ssid == b"Nha_Bill").unwrap();
    assert_eq!(nha.signal, 80);
    assert_eq!(v.iter().filter(|n| n.ssid == b"Nha_Bill").count(), 1);
    assert!(v.iter().all(|n| !n.ssid.is_empty()), "hidden networks dropped");
}

#[test]
fn merge_keeps_profile_and_connected_from_any_entry() {
    // Windows liệt kê mạng có profile hai lần: một mục mang profile, một mục không.
    let v = merge_networks(vec![
        raw(b"Nha", 50, WifiAuth::Wpa2Psk, false, None),
        raw(b"Nha", 70, WifiAuth::Wpa2Psk, true, Some("Nha")),
    ]);
    assert_eq!(v, vec![net(b"Nha", 70, WifiAuth::Wpa2Psk, true, Some("Nha"))]);
}

#[test]
fn profile_xml_escapes() {
    let x = profile_xml(b"Nha & <Bill>", WifiAuth::Wpa2Psk, Some("p\"w'd&<>")).unwrap();
    for part in [
        "<name>Nha &amp; &lt;Bill&gt;</name>",
        "<hex>4E68612026203C42696C6C3E</hex>",
        "<authentication>WPA2PSK</authentication>",
        "<encryption>AES</encryption>",
        "<keyMaterial>p&quot;w&apos;d&amp;&lt;&gt;</keyMaterial>",
        "<connectionMode>auto</connectionMode>",
    ] {
        assert!(x.contains(part), "missing {part}");
    }
    let sae = profile_xml(b"X", WifiAuth::Wpa3Sae, Some("12345678")).unwrap();
    assert!(sae.contains("<authentication>WPA3SAE</authentication>"));
    let open = profile_xml(b"X", WifiAuth::Open, None).unwrap();
    assert!(open.contains("<authentication>open</authentication>"));
    assert!(open.contains("<encryption>none</encryption>"));
    assert!(!open.contains("sharedKey"));
    assert_eq!(profile_xml(b"X", WifiAuth::Enterprise, Some("12345678")), None);
    assert_eq!(profile_xml(b"X", WifiAuth::Other, Some("12345678")), None);
    assert_eq!(profile_xml(b"X", WifiAuth::Wpa2Psk, None), None, "secured network needs a password");
}

#[test]
fn profile_xml_drops_xml_illegal_controls() {
    let x = profile_xml(b"a\x01b", WifiAuth::Open, None).unwrap();
    assert!(x.contains("<name>a?b</name>"));
    assert!(x.contains("<hex>610162</hex>"));
}

#[test]
fn reason_classes() {
    assert_eq!(classify_reason(0), ConnectOutcome::Connected);
    assert_eq!(classify_reason(0x48000), ConnectOutcome::WrongPassword);
    assert_eq!(classify_reason(0x48014), ConnectOutcome::WrongPassword);
    assert_eq!(classify_reason(0x4FFFF), ConnectOutcome::WrongPassword);
    assert_eq!(classify_reason(0x47FFF), ConnectOutcome::Failed(0x47FFF));
    assert_eq!(classify_reason(0x50000), ConnectOutcome::Failed(0x50000));
    assert_eq!(classify_reason(0x30005), ConnectOutcome::Failed(0x30005));
    // Mã Windows gửi khi nối tay bằng profile sai mật khẩu (nhật ký WLAN-AutoConfig của Bill, 8002 ReasonCode=163851).
    assert_eq!(REASON_NETWORK_NOT_AVAILABLE, 163_851);
    assert_eq!(classify_reason(REASON_NETWORK_NOT_AVAILABLE), ConnectOutcome::Failed(0x2800B));
}

#[test]
fn row_click_opens_one_strip_per_state() {
    let mut m = model();
    assert_eq!(m.kind(), PanelKind::Network);
    assert!(strips(&m.rows()).is_empty(), "no strip until a row is clicked");
    // Đang nối: Ngắt kết nối, Quên.
    assert!(click(&mut m, net_id(0)).is_empty());
    let rows = m.rows();
    assert_eq!(strips(&rows)[0].0, item_pos(&rows, "A") + 1, "strip right under its row");
    assert!(matches!(&rows[item_pos(&rows, "A")], Row::Item { selected: true, trailing: None, .. }));
    assert_eq!(strip(&rows), vec![("Ngắt kết nối".into(), DISCONNECT), ("Quên".into(), FORGET)]);
    // Đã lưu: Kết nối, Quên (bấm hàng khác: chuyển dải).
    assert!(click(&mut m, net_id(1)).is_empty());
    let rows = m.rows();
    assert_eq!(strips(&rows)[0].0, item_pos(&rows, "B") + 1);
    assert_eq!(strip(&rows), vec![("Kết nối".into(), CONNECT), ("Quên".into(), FORGET)]);
    // Mới có khoá, mở: chỉ Kết nối.
    assert!(click(&mut m, net_id(2)).is_empty());
    assert_eq!(strip(&m.rows()), vec![("Kết nối".into(), CONNECT)]);
    assert!(input_row(&m.rows()).is_none(), "password box only after Kết nối");
    assert!(click(&mut m, net_id(3)).is_empty());
    assert_eq!(strip(&m.rows()), vec![("Kết nối".into(), CONNECT)]);
    // Doanh nghiệp: Mở Cài đặt.
    assert!(click(&mut m, net_id(4)).is_empty());
    assert_eq!(strip(&m.rows()), vec![("Mở Cài đặt".into(), OPEN_SETTINGS)]);
    assert_eq!(click(&mut m, OPEN_SETTINGS), vec![Action::OpenSettings(SETTINGS_URI)]);
    // Bấm lại hàng đang mở: đóng.
    assert!(click(&mut m, net_id(4)).is_empty());
    assert!(strips(&m.rows()).is_empty());
}

#[test]
fn connect_saved_shows_connecting_with_cancel() {
    let mut m = model();
    assert_eq!(strip_click(&mut m, 1, CONNECT), vec![Action::WifiConnectSaved { profile: "B".into() }]);
    let rows = m.rows();
    let b = item_pos(&rows, "B");
    assert_eq!(rows[b + 1], Row::Status { text: "Đang kết nối…".into(), tone: Tone::Busy });
    assert_eq!(strips(&rows)[0].0, b + 2);
    assert_eq!(strip(&rows), vec![("Huỷ".into(), CANCEL)]);
}

#[test]
fn connect_new_secured_opens_password_box() {
    let mut m = model();
    assert!(strip_click(&mut m, 2, CONNECT).is_empty());
    let rows = m.rows();
    let (i, display, enabled) = input_row(&rows).expect("input row");
    assert_eq!(i, item_pos(&rows, "C") + 1);
    assert_eq!(display, "");
    assert!(!enabled);
    assert!(strips(&rows).is_empty(), "the box has its own Kết nối button");
    assert!(matches!(&rows[i], Row::Input { submit, .. } if submit.label == "Kết nối" && submit.id == SUBMIT));
    assert_eq!(m.focused_input(), Some(INPUT));
    assert!(m.holds_open());
    // Bấm lại hàng: đóng cả ô nhập.
    assert!(click(&mut m, net_id(2)).is_empty());
    assert!(input_row(&m.rows()).is_none());
    assert_eq!(m.focused_input(), None);
    assert!(!m.holds_open());
}

#[test]
fn switching_rows_closes_password_box() {
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "abc");
    assert!(click(&mut m, net_id(1)).is_empty());
    assert!(input_row(&m.rows()).is_none());
    assert_eq!(m.focused_input(), None);
    assert_eq!(strip(&m.rows()), vec![("Kết nối".into(), CONNECT), ("Quên".into(), FORGET)]);
}

#[test]
fn submit_password() {
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "1234567");
    assert!(!input_row(&m.rows()).unwrap().2, "7 chars: Kết nối disabled");
    assert!(m.input(PanelInput::Key(EditKey::Enter)).is_empty());
    assert!(click(&mut m, SUBMIT).is_empty());
    type_str(&mut m, "8");
    let (_, display, enabled) = input_row(&m.rows()).unwrap();
    assert_eq!(display, "••••••••");
    assert!(enabled);
    assert_eq!(
        m.input(PanelInput::Key(EditKey::Enter)),
        vec![Action::WifiConnectNew { ssid: b"C".to_vec(), auth: WifiAuth::Wpa2Psk, password: Some("12345678".into()) }]
    );
    let rows = m.rows();
    assert!(input_row(&rows).is_none());
    assert_eq!(m.focused_input(), None);
    assert!(statuses(&rows).contains(&("Đang kết nối…".into(), Tone::Busy)));
    assert_eq!(strip(&rows), vec![("Huỷ".into(), CANCEL)]);
}

#[test]
fn submit_button_and_paste() {
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    m.input(PanelInput::Paste("abcdefgh\r\n".into()));
    assert_eq!(
        click(&mut m, SUBMIT),
        vec![Action::WifiConnectNew { ssid: b"C".to_vec(), auth: WifiAuth::Wpa2Psk, password: Some("abcdefgh".into()) }]
    );
}

#[test]
fn open_network_connects_directly() {
    let mut m = model();
    assert_eq!(
        strip_click(&mut m, 3, CONNECT),
        vec![Action::WifiConnectNew { ssid: b"D".to_vec(), auth: WifiAuth::Open, password: None }]
    );
}

#[test]
fn connect_ignored_while_busy() {
    let mut m = model();
    assert_eq!(strip_click(&mut m, 1, CONNECT).len(), 1);
    // Mạng khác: dải nút vẫn mở được, nhưng Kết nối bị khoá.
    assert!(click(&mut m, net_id(3)).is_empty());
    let rows = m.rows();
    let d = strips(&rows).into_iter().find(|(i, _)| *i == item_pos(&rows, "D") + 1).expect("D strip");
    assert!(!d.1[0].enabled, "Kết nối disabled while busy");
    assert!(click(&mut m, CONNECT).is_empty(), "other network while busy");
    assert!(input_row(&m.rows()).is_none());
    // Xong (lỗi) thì nối lại được.
    m.connect_result(b"B", ConnectOutcome::Failed(5));
    assert!(!busy(&m));
    assert!(click(&mut m, net_id(3)).is_empty());
    assert_eq!(click(&mut m, CONNECT), vec![Action::WifiConnectNew {
        ssid: b"D".to_vec(),
        auth: WifiAuth::Open,
        password: None
    }]);
}

#[test]
fn wrong_password_reopens() {
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "wrongpass");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)).len(), 1);
    m.connect_result(b"C", ConnectOutcome::WrongPassword);
    let rows = m.rows();
    assert!(statuses(&rows).contains(&("Sai mật khẩu".into(), Tone::Error)));
    let (i, display, _) = input_row(&rows).expect("input reopened");
    assert_eq!(i, item_pos(&rows, "C") + 1);
    assert_eq!(display, "");
    assert_eq!(m.focused_input(), Some(INPUT));
    assert!(!busy(&m));
    // Thử lại được ngay.
    type_str(&mut m, "rightpass");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)).len(), 1);
    assert!(!statuses(&m.rows()).iter().any(|(_, t)| *t == Tone::Error), "error cleared on retry");
}

/// Nguyên nhân kẹt (nhật ký WLAN của Bill): nối tay mạng mới sai mật khẩu, Windows thử ~18 s rồi kết thúc bằng
/// "The specific network is not available" (0x2800B), không phải mã MSMSEC. Mạng mới có mật khẩu: vẫn mở lại ô
/// mật khẩu (profile vừa tạo bị xoá ở lớp app), không coi như mạng đã lưu.
#[test]
fn new_network_failure_not_available_reopens_password() {
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "wrongpass");
    m.input(PanelInput::Key(EditKey::Enter));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Started(b"C".to_vec())));
    m.posted(
        TAG_UPDATE,
        Box::new(WifiUpdate::Connect(b"C".to_vec(), classify_reason(REASON_NETWORK_NOT_AVAILABLE))),
    );
    let rows = m.rows();
    assert!(!busy(&m));
    assert!(statuses(&rows).contains(&("Không kết nối được — kiểm tra mật khẩu".into(), Tone::Error)), "{rows:?}");
    let (i, display, _) = input_row(&rows).expect("password box reopened");
    assert_eq!(i, item_pos(&rows, "C") + 1);
    assert_eq!(display, "");
    assert_eq!(m.focused_input(), Some(INPUT));
}

#[test]
fn saved_network_failure_offers_forget() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    click(&mut m, net_id(1)); // đóng dải (dải Huỷ vẫn hiện khi đang nối)
    m.connect_result(b"B", ConnectOutcome::WrongPassword);
    let rows = m.rows();
    assert!(!busy(&m));
    assert!(statuses(&rows).contains(&("Sai mật khẩu — bấm Quên để nhập lại".into(), Tone::Error)), "{rows:?}");
    assert!(input_row(&rows).is_none(), "saved network: no password box until it is forgotten");
    assert_eq!(strip(&rows), vec![("Kết nối".into(), CONNECT), ("Quên".into(), FORGET)]);
    m.connect_result(b"B", ConnectOutcome::Failed(0x30005));
    // Không đang nối: kết quả muộn không đổi gì.
    assert!(statuses(&m.rows()).contains(&("Sai mật khẩu — bấm Quên để nhập lại".into(), Tone::Error)));
}

#[test]
fn failed_and_connected_results() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    m.connect_result(b"B", ConnectOutcome::Failed(0x30005));
    let st = statuses(&m.rows());
    assert_eq!(st, vec![("Không kết nối được".into(), Tone::Error)]);
    assert!(input_row(&m.rows()).is_none(), "saved network failing for other reasons: no password box");
    click(&mut m, CONNECT);
    m.connect_result(b"B", ConnectOutcome::Connected);
    assert!(statuses(&m.rows()).is_empty());
    assert!(strips(&m.rows()).is_empty(), "settled: strip closes");
    // Kết quả của mạng mình không nối (Windows tự nối mạng khác): không đổi gì khi thất bại.
    m.connect_result(b"Z", ConnectOutcome::WrongPassword);
    assert!(statuses(&m.rows()).is_empty());
    assert!(input_row(&m.rows()).is_none());
}

#[test]
fn request_failed_clears_busy() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::RequestFailed(87)));
    let st = statuses(&m.rows());
    assert_eq!(st, vec![("Không kết nối được".into(), Tone::Error)]);
    assert_eq!(click(&mut m, CONNECT).len(), 1, "not busy any more");
}

#[test]
fn cancel_ends_attempt_and_ignores_its_late_result() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    assert_eq!(click(&mut m, CANCEL), vec![Action::WifiCancel { ssid: b"B".to_vec() }]);
    assert!(!busy(&m));
    assert!(statuses(&m.rows()).is_empty(), "cancel is not an error");
    // Thử lại ngay; kết quả "đã huỷ" của lượt cũ tới sau (trước khi lượt mới bắt đầu): bỏ.
    assert_eq!(click(&mut m, CONNECT).len(), 1);
    m.connect_result(b"B", ConnectOutcome::Failed(0x38001));
    assert!(busy(&m), "stale cancelled result does not end the new attempt");
    // Lượt mới đã bắt đầu: kết quả của nó được tính.
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Started(b"B".to_vec())));
    m.connect_result(b"B", ConnectOutcome::Failed(0x2800B));
    assert!(!busy(&m));
    assert!(statuses(&m.rows()).iter().any(|(_, t)| *t == Tone::Error));
}

#[test]
fn cancel_new_network() {
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "12345678");
    m.input(PanelInput::Key(EditKey::Enter));
    assert_eq!(click(&mut m, CANCEL), vec![Action::WifiCancel { ssid: b"C".to_vec() }]);
    assert!(!busy(&m));
    assert!(click(&mut m, CANCEL).is_empty(), "nothing to cancel");
}

#[test]
fn forget_saved_and_connected() {
    let mut m = model();
    assert_eq!(strip_click(&mut m, 1, FORGET), vec![Action::WifiForget { profile: "B".into() }]);
    // Như chưa lưu: chỉ còn Kết nối (dải vẫn mở).
    assert_eq!(strip(&m.rows()), vec![("Kết nối".into(), CONNECT)]);
    assert!(click(&mut m, CONNECT).is_empty(), "now asks for a password");
    assert!(input_row(&m.rows()).is_some());
    // Quên mạng đang nối: Windows tự ngắt.
    assert_eq!(strip_click(&mut m, 0, FORGET), vec![Action::WifiForget { profile: "A".into() }]);
    let rows = m.rows();
    assert!(matches!(&rows[item_pos(&rows, "A")], Row::Item { subtitle: None, .. }));
    assert_eq!(strip(&rows), vec![("Kết nối".into(), CONNECT)]);
}

#[test]
fn disconnect_from_strip() {
    let mut m = model();
    let rows = m.rows();
    match &rows[item_pos(&rows, "A")] {
        Row::Item { subtitle, trailing, .. } => {
            assert_eq!(subtitle.as_deref(), Some("Đã kết nối"));
            assert!(trailing.is_none(), "disconnect lives in the strip");
        }
        r => panic!("{r:?}"),
    }
    assert_eq!(strip_click(&mut m, 0, DISCONNECT), vec![Action::WifiDisconnect]);
    m.disconnected();
    assert!(click(&mut m, DISCONNECT).is_empty(), "nothing connected");
}

#[test]
fn toggle_radio() {
    let mut m = model();
    assert_eq!(m.rows()[0], Row::Header { title: "Wi-Fi".into(), toggle: Some((TOGGLE, true)) });
    assert_eq!(click(&mut m, TOGGLE), vec![Action::WifiSetRadio(false)]);
    // Tắt (lạc quan): chỉ còn Header, trạng thái, Settings.
    let rows = m.rows();
    assert_eq!(rows[0], Row::Header { title: "Wi-Fi".into(), toggle: Some((TOGGLE, false)) });
    assert!(titles(&rows).is_empty());
    assert_eq!(statuses(&rows), vec![("Wi-Fi đang tắt".into(), Tone::Normal)]);
    assert!(click(&mut m, net_id(1)).is_empty());
    assert!(click(&mut m, CONNECT).is_empty());
    // Bật lại.
    assert_eq!(click(&mut m, TOGGLE), vec![Action::WifiSetRadio(true)]);
}

/// Lưới an toàn (R4): lượt nối đã bắt đầu mà giao diện không còn đang nối → thoát "Đang kết nối…".
#[test]
fn link_state_ends_stuck_attempt() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    // Chưa thấy lượt nối bắt đầu: trạng thái rảnh có thể là trước khi Windows nhận lệnh → bỏ.
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Link(LinkState::Idle)));
    assert!(busy(&m));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Started(b"B".to_vec())));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Link(LinkState::Busy)));
    assert!(busy(&m));
    // Nối vào mạng khác (Windows tự nối): chưa kết luận.
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Link(LinkState::Connected(b"A".to_vec()))));
    assert!(busy(&m));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Link(LinkState::Idle)));
    assert!(!busy(&m));
    assert_eq!(statuses(&m.rows()), vec![("Không kết nối được".into(), Tone::Error)]);
    // Đã nối đúng mạng đang chờ: coi như nối được.
    click(&mut m, CONNECT);
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Started(b"B".to_vec())));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Link(LinkState::Connected(b"B".to_vec()))));
    assert!(!busy(&m));
    assert!(statuses(&m.rows()).is_empty());
    let rows = m.rows();
    assert!(matches!(&rows[item_pos(&rows, "B")], Row::Item { subtitle: Some(s), .. } if s == "Đã kết nối"));
}

fn connect(ssid: &[u8], o: ConnectOutcome) -> Box<WifiUpdate> {
    Box::new(WifiUpdate::Connect(ssid.to_vec(), o))
}

/// Profile vừa tạo chỉ bị xoá khi model nhận thất bại đó là của lượt đang chờ (lớp app làm theo `WifiDropCreated`):
/// kết quả "đã huỷ" muộn của lượt trước không được xoá profile của lượt mới.
#[test]
fn created_profile_dropped_only_for_counted_failures() {
    let mut m = model();
    // Mạng mở D: Kết nối → Huỷ → Kết nối lại ngay → "đã huỷ" của lượt cũ tới.
    strip_click(&mut m, 3, CONNECT);
    assert_eq!(click(&mut m, CANCEL), vec![Action::WifiCancel { ssid: b"D".to_vec() }]);
    assert_eq!(click(&mut m, CONNECT).len(), 1);
    assert!(m.posted(TAG_UPDATE, connect(b"D", ConnectOutcome::Failed(0x38001))).is_empty(), "stale: keep profile");
    assert!(busy(&m));
    // Lượt mới bắt đầu rồi thất bại: xoá profile của nó.
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Started(b"D".to_vec())));
    assert_eq!(
        m.posted(TAG_UPDATE, connect(b"D", ConnectOutcome::Failed(0x2800B))),
        vec![Action::WifiDropCreated { ssid: b"D".to_vec() }]
    );
    // Mạng đã lưu thất bại: không có profile mới để xoá.
    strip_click(&mut m, 1, CONNECT);
    assert!(m.posted(TAG_UPDATE, connect(b"B", ConnectOutcome::WrongPassword)).is_empty());
    // Kết quả của mạng khác (Windows tự nối): không xoá gì.
    assert!(m.posted(TAG_UPDATE, connect(b"Z", ConnectOutcome::Failed(1))).is_empty());
}

#[test]
fn drop_created_uses_attempt_ssid() {
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "12345678");
    m.input(PanelInput::Key(EditKey::Enter));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Started(b"C".to_vec())));
    // Thất bại không mang SSID: profile cần xoá là của lượt đang chờ (C).
    assert_eq!(
        m.posted(TAG_UPDATE, connect(b"", ConnectOutcome::Failed(1))),
        vec![Action::WifiDropCreated { ssid: b"C".to_vec() }]
    );
    // Lưới an toàn và lệnh bị từ chối cũng xoá.
    strip_click(&mut m, 3, CONNECT);
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Started(b"D".to_vec())));
    assert_eq!(
        m.posted(TAG_UPDATE, Box::new(WifiUpdate::Link(LinkState::Idle))),
        vec![Action::WifiDropCreated { ssid: b"D".to_vec() }]
    );
    assert_eq!(click(&mut m, CONNECT).len(), 1, "strip of D stays open after the failure");
    assert_eq!(
        m.posted(TAG_UPDATE, Box::new(WifiUpdate::RequestFailed(5))),
        vec![Action::WifiDropCreated { ssid: b"D".to_vec() }]
    );
}

#[test]
fn failure_without_ssid_after_start_counts() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    m.connect_result(b"", ConnectOutcome::Failed(1));
    assert!(busy(&m), "not started yet: an SSID-less result could be anything");
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Started(b"B".to_vec())));
    m.connect_result(b"", ConnectOutcome::Failed(1));
    assert!(!busy(&m));
}

#[test]
fn no_old_wording() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    let mut text = format!("{:?}", m.rows());
    let mut m2 = model();
    strip_click(&mut m2, 2, CONNECT);
    text += &format!("{:?}", m2.rows());
    for old in ["Đang nối", "\"Ngắt\"", "\"Nối\"", "Không nối được"] {
        assert!(!text.contains(old), "old wording {old}: {text}");
    }
}

#[test]
fn radio_readback_on_scans() {
    let mut m = WifiModel::new();
    m.set_radio(Some(false));
    assert_eq!(m.posted(TAG_RADIO, Box::new(WifiUpdate::Radio(Some(true)))), vec![Action::WifiScan]);
    assert_eq!(statuses(&m.rows()), vec![("Đang tìm mạng…".into(), Tone::Busy)]);
    // Đã bật rồi: không quét lại.
    assert!(m.posted(TAG_RADIO, Box::new(WifiUpdate::Radio(Some(true)))).is_empty());
    // Hỏng việc đọc radio: ẩn nút gạt, vẫn hiện danh sách.
    m.worker_failed(TAG_RADIO);
    assert_eq!(m.rows()[0], Row::Header { title: "Wi-Fi".into(), toggle: None });
}

#[test]
fn scanning_and_empty_states() {
    let mut m = WifiModel::new();
    // Chưa biết radio: không nút gạt.
    assert_eq!(m.rows()[0], Row::Header { title: "Wi-Fi".into(), toggle: None });
    m.set_radio(Some(true));
    m.set_scanning(true);
    assert_eq!(statuses(&m.rows()), vec![("Đang tìm mạng…".into(), Tone::Busy)]);
    m.set_scanning(false);
    assert_eq!(statuses(&m.rows()), vec![("Không thấy mạng nào".into(), Tone::Normal)]);
    // Có danh sách thì không thêm dòng quét (chiều cao không nhảy).
    m.set_scanning(true);
    m.set_networks(vec![net(b"A", 90, WifiAuth::Open, false, None)]);
    assert!(statuses(&m.rows()).is_empty());
    assert_eq!(titles(&m.rows()), vec!["A"]);
}

#[test]
fn network_vanishing_closes_its_input_and_strip() {
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "abc");
    m.set_networks(vec![net(b"A", 90, WifiAuth::Wpa2Psk, true, Some("A"))]);
    assert!(input_row(&m.rows()).is_none());
    assert!(strips(&m.rows()).is_empty());
    assert_eq!(m.focused_input(), None);
    assert!(!m.holds_open());
}

#[test]
fn connecting_network_vanishing_keeps_status_and_cancel() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    m.set_networks(vec![net(b"A", 90, WifiAuth::Wpa2Psk, true, Some("A"))]);
    let rows = m.rows();
    assert!(statuses(&rows).contains(&("Đang kết nối…".into(), Tone::Busy)));
    assert_eq!(strip(&rows), vec![("Huỷ".into(), CANCEL)]);
    assert_eq!(click(&mut m, CANCEL), vec![Action::WifiCancel { ssid: b"B".to_vec() }]);
}

#[test]
fn updates_via_posted() {
    let mut m = WifiModel::new();
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Radio(Some(true))));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Networks(vec![net(b"Q", 10, WifiAuth::Open, false, None)])));
    assert_eq!(titles(&m.rows()), vec!["Q"]);
    assert_eq!(m.rows()[0], Row::Header { title: "Wi-Fi".into(), toggle: Some((TOGGLE, true)) });
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Scanning(true)));
    // Có danh sách: đang quét không thêm hàng.
    assert!(statuses(&m.rows()).is_empty());
    // Nối Q (mở), rồi Windows báo nối được: dấu "Đã kết nối", hết "Đang kết nối…".
    assert_eq!(strip_click(&mut m, 0, CONNECT).len(), 1);
    assert!(statuses(&m.rows()).contains(&("Đang kết nối…".into(), Tone::Busy)));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Connect(b"Q".to_vec(), ConnectOutcome::Connected)));
    assert!(statuses(&m.rows()).is_empty());
    assert!(matches!(&m.rows()[1], Row::Item { subtitle: Some(s), .. } if s == "Đã kết nối"));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Disconnected));
    assert!(matches!(&m.rows()[1], Row::Item { subtitle: None, .. }));
    // Payload lạ / tag lạ: bỏ qua, không đổi gì.
    let before = format!("{:?}", m.rows());
    assert!(m.posted(TAG_UPDATE, Box::new(5u8)).is_empty());
    assert!(m.posted(0x0999, Box::new(WifiUpdate::Radio(Some(false)))).is_empty());
    assert_eq!(format!("{:?}", m.rows()), before);
}

#[test]
fn no_adapter_status() {
    let mut m = model();
    m.set_radio(None);
    let rows = m.rows();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0], Row::Status { text: "Không tìm thấy bộ Wi-Fi".into(), tone: Tone::Normal });
    assert!(matches!(&rows[1], Row::Link { id, title, .. } if *id == SETTINGS && title == "Cài đặt mạng"));
    assert!(click(&mut m, net_id(1)).is_empty());
    assert!(click(&mut m, TOGGLE).is_empty());
    assert_eq!(click(&mut m, SETTINGS), vec![Action::OpenSettings(SETTINGS_URI)]);
}

#[test]
fn rows_end_with_settings_link() {
    let rows = model().rows();
    assert_eq!(rows[rows.len() - 2], Row::Separator);
    assert!(matches!(&rows[rows.len() - 1], Row::Link { id, title, .. } if *id == SETTINGS && title == "Cài đặt mạng"));
    assert_eq!(titles(&rows), vec!["A", "B", "C", "D", "E"]);
}

#[test]
fn action_debug_redacts_password() {
    let a = Action::WifiConnectNew { ssid: b"C".to_vec(), auth: WifiAuth::Wpa2Psk, password: Some("secret123".into()) };
    let s = format!("{a:?}");
    assert!(!s.contains("secret123"), "{s}");
    assert!(s.contains("WifiConnectNew"));
    let p = format!("{:?}", Action::BtPairRespond { accept: true, pin: Some("1234".into()) });
    assert!(!p.contains("1234"), "{p}");
}

#[test]
fn model_debug_free_of_password() {
    // Hàng Input in ra cũng không lộ mật khẩu (Debug của Row che display), kể cả khi bấm hiện.
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "hunter22");
    m.input(PanelInput::Click(windypill_core::panel::wifi::REVEAL));
    let rows = m.rows();
    assert_eq!(input_row(&rows).unwrap().1, "hunter22", "reveal shows the text");
    assert!(!format!("{rows:?}").contains("hunter22"));
}

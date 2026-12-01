use windypill_core::panel::widgets::{Row, Tone};
use windypill_core::panel::wifi::{
    classify_reason, merge_networks, net_id, profile_xml, ConnectOutcome, Network, RawNetwork, WifiModel, WifiUpdate,
    DISCONNECT, INPUT, SETTINGS, SETTINGS_URI, SUBMIT, TAG_RADIO, TAG_UPDATE, TOGGLE,
};
use windypill_core::panel::{Action, EditKey, PanelInput, PanelKind, PanelModel, WifiAuth};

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

fn type_str(m: &mut WifiModel, s: &str) {
    for c in s.chars() {
        assert!(m.input(PanelInput::Char(c)).is_empty());
    }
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
}

#[test]
fn click_saved_connects() {
    let mut m = model();
    assert_eq!(m.kind(), PanelKind::Network);
    assert_eq!(m.input(PanelInput::Click(net_id(1))), vec![Action::WifiConnectSaved { profile: "B".into() }]);
    let rows = m.rows();
    let b = item_pos(&rows, "B");
    assert_eq!(rows[b + 1], Row::Status { text: "Đang nối…".into(), tone: Tone::Busy });
}

#[test]
fn click_new_secured_opens_input() {
    let mut m = model();
    assert!(m.input(PanelInput::Click(net_id(2))).is_empty());
    let rows = m.rows();
    let (i, display, enabled) = input_row(&rows).expect("input row");
    assert_eq!(i, item_pos(&rows, "C") + 1);
    assert_eq!(display, "");
    assert!(!enabled);
    assert_eq!(m.focused_input(), Some(INPUT));
    assert!(m.holds_open());
    // Bấm lại mạng đó: đóng ô nhập.
    assert!(m.input(PanelInput::Click(net_id(2))).is_empty());
    assert!(input_row(&m.rows()).is_none());
    assert_eq!(m.focused_input(), None);
    assert!(!m.holds_open());
}

#[test]
fn submit_password() {
    let mut m = model();
    m.input(PanelInput::Click(net_id(2)));
    type_str(&mut m, "1234567");
    assert!(!input_row(&m.rows()).unwrap().2, "7 chars: Nối disabled");
    assert!(m.input(PanelInput::Key(EditKey::Enter)).is_empty());
    assert!(m.input(PanelInput::Click(SUBMIT)).is_empty());
    type_str(&mut m, "8");
    let (_, display, enabled) = input_row(&m.rows()).unwrap();
    assert_eq!(display, "••••••••");
    assert!(enabled);
    assert_eq!(
        m.input(PanelInput::Key(EditKey::Enter)),
        vec![Action::WifiConnectNew { ssid: b"C".to_vec(), auth: WifiAuth::Wpa2Psk, password: Some("12345678".into()) }]
    );
    // Ô nhập rỗng (đóng lại), mạng đang nối.
    let rows = m.rows();
    assert!(input_row(&rows).map_or(true, |(_, d, _)| d.is_empty()));
    assert_eq!(m.focused_input(), None);
    assert!(statuses(&rows).contains(&("Đang nối…".into(), Tone::Busy)));
}

#[test]
fn submit_button_and_paste() {
    let mut m = model();
    m.input(PanelInput::Click(net_id(2)));
    m.input(PanelInput::Paste("abcdefgh\r\n".into()));
    assert_eq!(
        m.input(PanelInput::Click(SUBMIT)),
        vec![Action::WifiConnectNew { ssid: b"C".to_vec(), auth: WifiAuth::Wpa2Psk, password: Some("abcdefgh".into()) }]
    );
}

#[test]
fn connect_ignored_while_busy() {
    let mut m = model();
    assert_eq!(m.input(PanelInput::Click(net_id(1))).len(), 1);
    assert!(m.input(PanelInput::Click(net_id(3))).is_empty(), "other network while busy");
    assert!(m.input(PanelInput::Click(net_id(1))).is_empty(), "same network again");
    assert!(m.input(PanelInput::Click(net_id(2))).is_empty(), "no password box while busy");
    assert!(input_row(&m.rows()).is_none());
    // Xong (lỗi) thì nối lại được.
    m.connect_result(b"B", ConnectOutcome::Failed(5));
    assert_eq!(m.input(PanelInput::Click(net_id(3))), vec![Action::WifiConnectNew {
        ssid: b"D".to_vec(),
        auth: WifiAuth::Open,
        password: None
    }]);
}

#[test]
fn wrong_password_reopens() {
    let mut m = model();
    m.input(PanelInput::Click(net_id(2)));
    type_str(&mut m, "wrongpass");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)).len(), 1);
    m.connect_result(b"C", ConnectOutcome::WrongPassword);
    let rows = m.rows();
    assert!(statuses(&rows).contains(&("Sai mật khẩu".into(), Tone::Error)));
    let (i, display, _) = input_row(&rows).expect("input reopened");
    assert_eq!(i, item_pos(&rows, "C") + 1);
    assert_eq!(display, "");
    assert_eq!(m.focused_input(), Some(INPUT));
    assert!(!statuses(&rows).iter().any(|(_, t)| *t == Tone::Busy));
    // Thử lại được ngay.
    type_str(&mut m, "rightpass");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)).len(), 1);
    assert!(!statuses(&m.rows()).iter().any(|(_, t)| *t == Tone::Error), "error cleared on retry");
}

#[test]
fn failed_and_connected_results() {
    let mut m = model();
    m.input(PanelInput::Click(net_id(1)));
    m.connect_result(b"B", ConnectOutcome::Failed(0x30005));
    let st = statuses(&m.rows());
    assert_eq!(st.len(), 1);
    assert_eq!(st[0].1, Tone::Error);
    assert!(input_row(&m.rows()).is_none(), "saved network failing for other reasons: no password box");
    m.input(PanelInput::Click(net_id(1)));
    m.connect_result(b"B", ConnectOutcome::Connected);
    assert!(statuses(&m.rows()).is_empty());
    // Kết quả của mạng mình không nối (Windows tự nối mạng khác): không đổi gì khi thất bại.
    m.connect_result(b"Z", ConnectOutcome::WrongPassword);
    assert!(statuses(&m.rows()).is_empty());
    assert!(input_row(&m.rows()).is_none());
}

#[test]
fn request_failed_clears_busy() {
    let mut m = model();
    m.input(PanelInput::Click(net_id(1)));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::RequestFailed(87)));
    let st = statuses(&m.rows());
    assert_eq!(st.len(), 1);
    assert_eq!(st[0].1, Tone::Error);
    assert_eq!(m.input(PanelInput::Click(net_id(1))).len(), 1, "not busy any more");
}

#[test]
fn open_network_connects() {
    let mut m = model();
    assert_eq!(
        m.input(PanelInput::Click(net_id(3))),
        vec![Action::WifiConnectNew { ssid: b"D".to_vec(), auth: WifiAuth::Open, password: None }]
    );
}

#[test]
fn enterprise_goes_to_settings() {
    let mut m = model();
    assert_eq!(m.input(PanelInput::Click(net_id(4))), vec![Action::OpenSettings("ms-settings:network-wifi")]);
    assert_eq!(SETTINGS_URI, "ms-settings:network-wifi");
    assert_eq!(m.input(PanelInput::Click(SETTINGS)), vec![Action::OpenSettings(SETTINGS_URI)]);
}

#[test]
fn disconnect_and_toggle() {
    let mut m = model();
    let rows = m.rows();
    match &rows[item_pos(&rows, "A")] {
        Row::Item { subtitle, trailing: Some(b), .. } => {
            assert_eq!(subtitle.as_deref(), Some("Đã kết nối"));
            assert_eq!(b.id, DISCONNECT);
            assert_eq!(b.label, "Ngắt");
        }
        r => panic!("{r:?}"),
    }
    assert_eq!(rows[0], Row::Header { title: "Wi-Fi".into(), toggle: Some((TOGGLE, true)) });
    assert_eq!(m.input(PanelInput::Click(DISCONNECT)), vec![Action::WifiDisconnect]);
    assert!(m.input(PanelInput::Click(net_id(0))).is_empty(), "clicking the connected network does nothing");
    assert_eq!(m.input(PanelInput::Click(TOGGLE)), vec![Action::WifiSetRadio(false)]);
    // Tắt (lạc quan): chỉ còn Header, trạng thái, Settings.
    let rows = m.rows();
    assert_eq!(rows[0], Row::Header { title: "Wi-Fi".into(), toggle: Some((TOGGLE, false)) });
    assert!(titles(&rows).is_empty());
    assert_eq!(statuses(&rows), vec![("Wi-Fi đang tắt".into(), Tone::Normal)]);
    assert!(m.input(PanelInput::Click(net_id(1))).is_empty());
    // Bật lại.
    assert_eq!(m.input(PanelInput::Click(TOGGLE)), vec![Action::WifiSetRadio(true)]);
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
fn network_vanishing_closes_its_input() {
    let mut m = model();
    m.input(PanelInput::Click(net_id(2)));
    type_str(&mut m, "abc");
    m.set_networks(vec![net(b"A", 90, WifiAuth::Wpa2Psk, true, Some("A"))]);
    assert!(input_row(&m.rows()).is_none());
    assert_eq!(m.focused_input(), None);
    assert!(!m.holds_open());
}

#[test]
fn disconnected_clears_connected_mark() {
    let mut m = model();
    m.disconnected();
    let rows = m.rows();
    assert!(rows.iter().all(|r| !matches!(r, Row::Item { trailing: Some(_), .. })));
    assert!(m.input(PanelInput::Click(DISCONNECT)).is_empty());
}

#[test]
fn updates_via_posted() {
    let mut m = WifiModel::new();
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Radio(Some(true))));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Networks(vec![net(b"Q", 10, WifiAuth::Open, false, None)])));
    assert_eq!(titles(&m.rows()), vec!["Q"]);
    assert_eq!(m.rows()[0], Row::Header { title: "Wi-Fi".into(), toggle: Some((TOGGLE, true)) });
    let has_disconnect = |m: &WifiModel| {
        m.rows().iter().any(|r| matches!(r, Row::Item { trailing: Some(b), .. } if b.id == DISCONNECT))
    };
    assert!(!has_disconnect(&m));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Scanning(true)));
    // Có danh sách: đang quét không thêm hàng.
    assert!(statuses(&m.rows()).is_empty());
    // Bấm nối Q (mở), rồi Windows báo nối được: dấu "Đã kết nối" + nút "Ngắt", hết "Đang nối…".
    assert_eq!(m.input(PanelInput::Click(net_id(0))).len(), 1);
    assert!(statuses(&m.rows()).contains(&("Đang nối…".into(), Tone::Busy)));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Connect(b"Q".to_vec(), ConnectOutcome::Connected)));
    assert!(has_disconnect(&m));
    assert!(statuses(&m.rows()).is_empty());
    assert!(matches!(&m.rows()[1], Row::Item { subtitle: Some(s), .. } if s == "Đã kết nối"));
    m.posted(TAG_UPDATE, Box::new(WifiUpdate::Disconnected));
    assert!(!has_disconnect(&m));
    assert!(m.input(PanelInput::Click(DISCONNECT)).is_empty());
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
    assert!(m.input(PanelInput::Click(net_id(1))).is_empty());
    assert!(m.input(PanelInput::Click(TOGGLE)).is_empty());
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
    m.input(PanelInput::Click(net_id(2)));
    type_str(&mut m, "hunter22");
    m.input(PanelInput::Click(windypill_core::panel::wifi::REVEAL));
    let rows = m.rows();
    assert_eq!(input_row(&rows).unwrap().1, "hunter22", "reveal shows the text");
    assert!(!format!("{rows:?}").contains("hunter22"));
}

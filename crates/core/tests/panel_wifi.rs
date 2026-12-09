use windypill_core::panel::widgets::{Button, Row, Tone};
use windypill_core::panel::wifi::{
    auth_phase, classify_reason, merge_networks, net_id, profile_xml, ConnectOutcome, LinkState, Network, RawNetwork,
    WifiModel, WifiUpdate, CANCEL, CONNECT, CONNECT_TIMEOUT_MS, DISCONNECT, FORGET, INPUT, OPEN_SETTINGS,
    REASON_NETWORK_NOT_AVAILABLE, SETTINGS, SETTINGS_URI, SUBMIT, TAG_INTERNET, TAG_RADIO, TAG_UPDATE, TOGGLE,
    timeout_disconnects,
};
use windypill_core::panel::{Action, EditKey, PanelInput, PanelKind, PanelModel, WidgetId, WifiAuth};

/// Dòng lỗi đỏ đang đếm ngược (Ruling C1).
fn err(text: &str, left: u8) -> (String, Tone) {
    (format!("{text} · {left}"), Tone::Error)
}

/// Cho đồng hồ chạy (gắn mốc ở `t0`) tới khi model không còn hạn nào; trả mọi lệnh phát ra.
fn run_out(m: &mut WifiModel, t0: u64) -> Vec<Action> {
    m.arm(t0);
    let mut out = Vec::new();
    while let Some(d) = m.deadline() {
        assert!(d >= t0 && d - t0 <= 60_000, "deadline {d}");
        out.extend(m.tick(d));
        m.arm(d);
    }
    out
}

fn update(m: &mut WifiModel, u: WifiUpdate) -> Vec<Action> {
    m.posted(TAG_UPDATE, Box::new(u))
}

/// Gõ mật khẩu cho mạng mới có khoá C rồi gửi; Windows bắt đầu lượt nối.
fn submit_c(m: &mut WifiModel) {
    strip_click(m, 2, CONNECT);
    type_str(m, "wrongpass");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)).len(), 1);
    update(m, WifiUpdate::Started(b"C".to_vec()));
}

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
    // Ruling C5: chỉ nhóm khoá / 4-way handshake là "sai mật khẩu" (PSK mismatch, hết giờ bắt tay, khoá sai dạng).
    assert_eq!(classify_reason(0x48014), ConnectOutcome::WrongPassword);
    assert_eq!(classify_reason(0x48005), ConnectOutcome::WrongPassword);
    assert_eq!(classify_reason(0x48012), ConnectOutcome::WrongPassword);
    assert_eq!(classify_reason(0x48000), ConnectOutcome::Failed(0x48000));
    assert_eq!(classify_reason(0x48011), ConnectOutcome::Failed(0x48011), "MSMSEC cancelled is not a key error");
    assert_eq!(classify_reason(0x4FFFF), ConnectOutcome::Failed(0x4FFFF));
    assert_eq!(classify_reason(0x47FFF), ConnectOutcome::Failed(0x47FFF));
    // Pha xác thực: dải MSMSEC khi nối và lỗi bảo mật của MSM; không phải "không thấy mạng" hay "người dùng huỷ".
    for c in [0x48014, 0x48000, 0x4FFFF, 0x38004, 0x38005, 0x38006, 0x38007] {
        assert!(auth_phase(c), "{c:#x}");
    }
    for c in [0, 0x2800B, 0x38001, 0x38002, 0x47FFF, 0x50000] {
        assert!(!auth_phase(c), "{c:#x}");
    }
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
    assert!(statuses(&rows).contains(&err("Sai mật khẩu", 3)), "{rows:?}");
    // Trong lúc đếm: chỉ dòng lỗi dưới mạng (không ô nhập, không dải).
    assert!(input_row(&rows).is_none() && strips(&rows).is_empty(), "{rows:?}");
    assert_eq!(m.focused_input(), None);
    assert!(!busy(&m));
    assert_eq!(run_out(&mut m, 0), vec![]);
    let rows = m.rows();
    assert!(statuses(&rows).is_empty(), "{rows:?}");
    let (i, display, _) = input_row(&rows).expect("input reopened");
    assert_eq!(i, item_pos(&rows, "C") + 1);
    assert_eq!(display, "");
    assert_eq!(m.focused_input(), Some(INPUT));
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
    assert!(statuses(&rows).contains(&err("Không kết nối được, kiểm tra mật khẩu", 3)), "{rows:?}");
    run_out(&mut m, 0);
    let rows = m.rows();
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
    // Ruling C5: mạng đã lưu (khoá từng dùng được) không bao giờ báo "sai mật khẩu".
    assert_eq!(statuses(&rows), vec![err("Không kết nối được", 3)], "{rows:?}");
    assert!(!format!("{rows:?}").contains("mật khẩu"));
    assert!(input_row(&rows).is_none(), "saved network: no password box until it is forgotten");
    run_out(&mut m, 0);
    let rows = m.rows();
    assert_eq!(strip(&rows), vec![("Kết nối".into(), CONNECT), ("Quên".into(), FORGET)]);
    m.connect_result(b"B", ConnectOutcome::Failed(0x30005));
    // Không đang nối: kết quả muộn không đổi gì.
    assert!(statuses(&m.rows()).is_empty());
}

#[test]
fn failed_and_connected_results() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    m.connect_result(b"B", ConnectOutcome::Failed(0x30005));
    let st = statuses(&m.rows());
    assert_eq!(st, vec![err("Không kết nối được", 3)]);
    assert!(input_row(&m.rows()).is_none(), "saved network failing for other reasons: no password box");
    // Thao tác mới xoá lỗi ngay và chạy luôn.
    assert_eq!(click(&mut m, CONNECT), vec![Action::WifiConnectSaved { profile: "B".into() }]);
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
    assert_eq!(st, vec![err("Không kết nối được", 3)]);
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
    // Lần một chỉ hỏi lại; bấm chỗ khác thì thôi.
    assert!(strip_click(&mut m, 1, FORGET).is_empty());
    assert_eq!(strip(&m.rows()), vec![("Kết nối".into(), CONNECT), ("Quên?".into(), FORGET)]);
    click(&mut m, WidgetId(9_999));
    assert_eq!(strip(&m.rows()), vec![("Kết nối".into(), CONNECT), ("Quên".into(), FORGET)]);
    assert!(click(&mut m, FORGET).is_empty());
    assert_eq!(click(&mut m, FORGET), vec![Action::WifiForget { profile: "B".into() }]);
    // Như chưa lưu: chỉ còn Kết nối (dải vẫn mở).
    assert_eq!(strip(&m.rows()), vec![("Kết nối".into(), CONNECT)]);
    assert!(click(&mut m, CONNECT).is_empty(), "now asks for a password");
    assert!(input_row(&m.rows()).is_some());
    // Quên mạng đang nối: Windows tự ngắt.
    assert!(strip_click(&mut m, 0, FORGET).is_empty());
    assert_eq!(click(&mut m, FORGET), vec![Action::WifiForget { profile: "A".into() }]);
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
    assert_eq!(statuses(&m.rows()), vec![err("Không kết nối được", 3)]);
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
}

#[test]
fn idle_model_needs_no_timer() {
    let mut m = model();
    m.arm(0);
    assert_eq!(m.deadline(), None);
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "abc");
    m.arm(0);
    assert_eq!(m.deadline(), None, "typing a password is not a timed state");
}

/// Ruling C3: lượt nối chưa có kết quả sau 20 s → ngắt (+ xoá profile vừa tạo: `WifiCancel`), lỗi đếm ngược, rồi trả
/// dải nút.
#[test]
fn connect_times_out_after_20s() {
    assert_eq!(CONNECT_TIMEOUT_MS, 20_000);
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    m.arm(1_000);
    assert_eq!(m.deadline(), Some(21_000));
    // Thông báo WLAN (không kết luận) không kéo dài hạn.
    update(&mut m, WifiUpdate::Started(b"B".to_vec()));
    update(&mut m, WifiUpdate::Link(LinkState::Busy));
    m.arm(15_000);
    assert_eq!(m.deadline(), Some(21_000));
    assert_eq!(m.tick(20_999), vec![]);
    assert!(busy(&m));
    assert_eq!(m.tick(21_000), vec![Action::WifiTimedOut { ssid: b"B".to_vec() }]);
    assert!(!busy(&m));
    assert_eq!(statuses(&m.rows()), vec![err("Không kết nối được", 3)]);
    // Kết quả muộn của lượt đã hết giờ: bỏ (như sau Huỷ).
    assert!(update(&mut m, WifiUpdate::Connect(b"B".to_vec(), ConnectOutcome::Failed(0x38001))).is_empty());
    assert_eq!(statuses(&m.rows()), vec![err("Không kết nối được", 3)]);
    m.arm(21_000);
    assert_eq!(m.deadline(), Some(22_000), "only the error countdown is left");
    assert_eq!(run_out(&mut m, 21_000), vec![]);
    let rows = m.rows();
    assert_eq!(strip(&rows), vec![("Kết nối".into(), CONNECT), ("Quên".into(), FORGET)]);
    assert_eq!(m.deadline(), None, "no timer once settled");
    // Thử lại ngay sau hết giờ: "đã huỷ" muộn của lượt cũ không tính cho lượt mới.
    assert_eq!(click(&mut m, CONNECT).len(), 1);
    update(&mut m, WifiUpdate::Connect(b"B".to_vec(), ConnectOutcome::Failed(0x38001)));
    assert!(busy(&m));
}

#[test]
fn timeout_on_new_secured_network_reopens_password() {
    let mut m = model();
    submit_c(&mut m);
    m.arm(0);
    assert_eq!(m.tick(CONNECT_TIMEOUT_MS), vec![Action::WifiTimedOut { ssid: b"C".to_vec() }]);
    assert_eq!(statuses(&m.rows()), vec![err("Không kết nối được, kiểm tra mật khẩu", 3)]);
    run_out(&mut m, CONNECT_TIMEOUT_MS);
    let (_, display, _) = input_row(&m.rows()).expect("password box back");
    assert_eq!(display, "");
    assert_eq!(m.focused_input(), Some(INPUT));
}

#[test]
fn result_before_timeout_cancels_it() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    m.arm(0);
    assert!(m.deadline().is_some());
    update(&mut m, WifiUpdate::Connect(b"B".to_vec(), ConnectOutcome::Connected));
    m.arm(100);
    assert_eq!(m.deadline(), None);
    assert!(m.tick(CONNECT_TIMEOUT_MS).is_empty());
    assert!(statuses(&m.rows()).is_empty());
}

/// C4: Windows báo "PSK mismatch suspected" (0x48014) ngay lần bắt tay đầu (~3 s) nhưng chỉ kết thúc lượt nối sau
/// ~18 s bằng 0x2800B. Mạng mới có khoá: dừng ngay ở lần báo đầu, "Sai mật khẩu".
#[test]
fn new_network_wrong_key_fails_at_first_handshake() {
    let mut m = model();
    strip_click(&mut m, 2, CONNECT);
    type_str(&mut m, "wrongpass");
    m.input(PanelInput::Key(EditKey::Enter));
    // Trước khi lượt bắt đầu: có thể là của lượt trước → bỏ.
    assert!(update(&mut m, WifiUpdate::AuthFailed(b"C".to_vec(), 0x48014)).is_empty());
    assert!(busy(&m));
    update(&mut m, WifiUpdate::Started(b"C".to_vec()));
    // Mạng khác: bỏ.
    assert!(update(&mut m, WifiUpdate::AuthFailed(b"Z".to_vec(), 0x48014)).is_empty());
    assert_eq!(
        update(&mut m, WifiUpdate::AuthFailed(b"C".to_vec(), 0x48014)),
        vec![Action::WifiCancel { ssid: b"C".to_vec() }]
    );
    assert!(!busy(&m));
    assert_eq!(statuses(&m.rows()), vec![err("Sai mật khẩu", 3)]);
    // "Đã huỷ" của chính lượt đó tới sau: bỏ.
    assert!(update(&mut m, WifiUpdate::Connect(b"C".to_vec(), ConnectOutcome::Failed(0x38001))).is_empty());
    assert_eq!(statuses(&m.rows()), vec![err("Sai mật khẩu", 3)]);
    m.arm(0);
    assert_eq!(m.deadline(), Some(1_000), "no connect timeout left, only the countdown");
}

/// Review M1: hết giờ chỉ ngắt khi giao diện còn bận với mạng đích (đang dò / liên kết / xác thực, hoặc đã nối đúng
/// SSID đó); rảnh hoặc đã về mạng khác (Windows tự nối lại mạng cũ) → không ngắt.
#[test]
fn timeout_disconnects_only_when_busy_with_target() {
    assert!(timeout_disconnects(&LinkState::Busy, b"C"));
    assert!(timeout_disconnects(&LinkState::Connected(b"C".to_vec()), b"C"));
    assert!(!timeout_disconnects(&LinkState::Connected(b"Old".to_vec()), b"C"));
    assert!(!timeout_disconnects(&LinkState::Idle, b"C"));
}

/// Review M2: sau khi bảng dừng một lượt (sai khoá / Huỷ), thông báo ngắt muộn của lượt cũ có thể tới sau
/// `connection_start` của lượt thử lại. Lượt sau-huỷ chỉ tính `AuthFailed` khi đã thấy MSM `associating` của chính nó.
#[test]
fn late_auth_failure_of_stopped_attempt_does_not_stop_retry() {
    let mut m = model();
    submit_c(&mut m);
    assert_eq!(
        update(&mut m, WifiUpdate::AuthFailed(b"C".to_vec(), 0x48014)),
        vec![Action::WifiCancel { ssid: b"C".to_vec() }]
    );
    run_out(&mut m, 0);
    assert!(input_row(&m.rows()).is_some(), "password box back");
    type_str(&mut m, "rightpass");
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)).len(), 1);
    update(&mut m, WifiUpdate::Started(b"C".to_vec()));
    // Ngắt muộn của lượt đã dừng (trước khi lượt mới tự liên kết): bỏ, lượt mới vẫn chạy.
    assert!(update(&mut m, WifiUpdate::AuthFailed(b"C".to_vec(), 0x48014)).is_empty());
    assert!(busy(&m));
    assert!(!statuses(&m.rows()).iter().any(|(_, t)| *t == Tone::Error), "no error shown");
    // Lượt mới đã liên kết: lần bắt tay hỏng sau đó là của nó.
    assert!(update(&mut m, WifiUpdate::Associating(b"C".to_vec())).is_empty());
    assert_eq!(
        update(&mut m, WifiUpdate::AuthFailed(b"C".to_vec(), 0x48014)),
        vec![Action::WifiCancel { ssid: b"C".to_vec() }]
    );
    assert_eq!(statuses(&m.rows()), vec![err("Sai mật khẩu", 3)]);

    // Lượt đầu (không sau huỷ): không cần `associating`.
    let mut m = model();
    submit_c(&mut m);
    assert_eq!(update(&mut m, WifiUpdate::AuthFailed(b"C".to_vec(), 0x48014)).len(), 1);
}

#[test]
fn saved_network_auth_hint_does_not_say_wrong_password() {
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    update(&mut m, WifiUpdate::Started(b"B".to_vec()));
    // Mạng đã lưu: không dừng sớm theo gợi ý, chờ kết quả / hết giờ.
    assert!(update(&mut m, WifiUpdate::AuthFailed(b"B".to_vec(), 0x48014)).is_empty());
    assert!(busy(&m));
    update(&mut m, WifiUpdate::Connect(b"B".to_vec(), classify_reason(REASON_NETWORK_NOT_AVAILABLE)));
    assert_eq!(statuses(&m.rows()), vec![err("Không kết nối được", 3)]);
}

#[test]
fn new_network_auth_phase_failure_says_wrong_password() {
    // Lỗi pha xác thực không thuộc nhóm khoá (vd. 0x38006 security failure): chưa dừng; kết thúc 0x2800B → vẫn là
    // "Sai mật khẩu" vì mạng mới có khoá đã thất bại ở pha xác thực (Ruling C5).
    let mut m = model();
    submit_c(&mut m);
    assert!(update(&mut m, WifiUpdate::AuthFailed(b"C".to_vec(), 0x38006)).is_empty());
    assert!(busy(&m));
    let out = update(&mut m, WifiUpdate::Connect(b"C".to_vec(), classify_reason(REASON_NETWORK_NOT_AVAILABLE)));
    assert_eq!(out, vec![Action::WifiDropCreated { ssid: b"C".to_vec() }]);
    assert_eq!(statuses(&m.rows()), vec![err("Sai mật khẩu", 3)]);
    // Không phải pha xác thực (vd. không thấy mạng): bỏ qua gợi ý.
    let mut m = model();
    submit_c(&mut m);
    assert!(update(&mut m, WifiUpdate::AuthFailed(b"C".to_vec(), 0x2800B)).is_empty());
    update(&mut m, WifiUpdate::Connect(b"C".to_vec(), ConnectOutcome::Failed(0x2800B)));
    assert_eq!(statuses(&m.rows()), vec![err("Không kết nối được, kiểm tra mật khẩu", 3)]);
}

#[test]
fn user_action_dismisses_error() {
    let mut m = model();
    submit_c(&mut m);
    update(&mut m, WifiUpdate::Connect(b"C".to_vec(), ConnectOutcome::WrongPassword));
    m.arm(0);
    // Bấm chính hàng lỗi: chỉ tắt lỗi, ô mật khẩu mở lại ngay (rỗng).
    assert!(click(&mut m, net_id(2)).is_empty());
    let rows = m.rows();
    assert!(statuses(&rows).is_empty(), "{rows:?}");
    assert_eq!(input_row(&rows).expect("box").1, "");
    assert_eq!(m.deadline(), None);
    // Lỗi trên mạng đã lưu rồi bấm hàng khác: lỗi mất, hàng kia mở.
    strip_click(&mut m, 1, CONNECT);
    update(&mut m, WifiUpdate::Connect(b"B".to_vec(), ConnectOutcome::Failed(1)));
    assert!(click(&mut m, net_id(3)).is_empty());
    let rows = m.rows();
    assert!(statuses(&rows).is_empty());
    assert_eq!(strip(&rows), vec![("Kết nối".into(), CONNECT)]);
}

/// Ruling C5: đã nối nhưng Windows báo không có Internet → phụ đề "Đã kết nối · Không có Internet".
#[test]
fn connected_without_internet_subtitle() {
    let subtitle = |m: &WifiModel| match &m.rows()[item_pos(&m.rows(), "A")] {
        Row::Item { subtitle, .. } => subtitle.clone(),
        r => panic!("{r:?}"),
    };
    let mut m = model();
    assert_eq!(subtitle(&m).as_deref(), Some("Đã kết nối"), "unknown yet: plain");
    assert!(m.posted(TAG_INTERNET, Box::new(WifiUpdate::Internet(Some(false)))).is_empty());
    assert_eq!(subtitle(&m).as_deref(), Some("Đã kết nối · Không có Internet"));
    m.posted(TAG_INTERNET, Box::new(WifiUpdate::Internet(Some(true))));
    assert_eq!(subtitle(&m).as_deref(), Some("Đã kết nối"));
    m.posted(TAG_INTERNET, Box::new(WifiUpdate::Internet(Some(false))));
    // Nối mạng khác: chưa biết lại (Windows cần vài giây) → "Đã kết nối" tới khi có tin mới.
    strip_click(&mut m, 1, CONNECT);
    update(&mut m, WifiUpdate::Connect(b"B".to_vec(), ConnectOutcome::Connected));
    let rows = m.rows();
    assert!(matches!(&rows[item_pos(&rows, "B")], Row::Item { subtitle: Some(s), .. } if s == "Đã kết nối"));
    update(&mut m, WifiUpdate::Internet(Some(false)));
    let rows = m.rows();
    assert!(matches!(&rows[item_pos(&rows, "B")], Row::Item { subtitle: Some(s), .. } if s.ends_with("Không có Internet")));
    update(&mut m, WifiUpdate::Disconnected);
    assert!(!format!("{:?}", m.rows()).contains("Internet"));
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

#[test]
fn new_network_attempt_holds_panel_open_until_result() {
    // Review I1: rời chuột khi đang nối mạng mới không đóng bảng (tối đa CONNECT_TIMEOUT_MS).
    let mut m = model();
    submit_c(&mut m);
    assert_eq!(m.focused_input(), None);
    assert!(m.holds_open(), "pending NewSecured holds");
    update(&mut m, WifiUpdate::Connect(b"C".to_vec(), ConnectOutcome::Connected));
    assert!(!m.holds_open(), "result ends the hold");
    // Mạng mở mới cũng giữ; hết giờ thì thả.
    let mut m = model();
    assert_eq!(strip_click(&mut m, 3, CONNECT).len(), 1);
    assert!(m.holds_open(), "pending NewOpen holds");
    run_out(&mut m, 0);
    assert!(!m.holds_open(), "timeout ends the hold");
    // Mạng đã lưu: không giữ.
    let mut m = model();
    assert_eq!(strip_click(&mut m, 1, CONNECT).len(), 1);
    assert!(!m.holds_open(), "Saved attempt does not hold");
}

#[test]
fn closing_mid_new_attempt_cancels_it() {
    let mut m = model();
    submit_c(&mut m);
    assert_eq!(m.on_close(), vec![Action::WifiCancel { ssid: b"C".to_vec() }]);
    // Mạng đã lưu: để Windows nối tiếp, không lệnh nào.
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    assert!(m.on_close().is_empty());
    // Không có lượt nào: không lệnh.
    assert!(model().on_close().is_empty());
}

#[test]
fn radio_off_mid_new_attempt_drops_created_profile() {
    // Người dùng tắt radio: xoá profile vừa tạo trước lệnh tắt.
    let mut m = model();
    submit_c(&mut m);
    assert_eq!(
        click(&mut m, TOGGLE),
        vec![Action::WifiDropCreated { ssid: b"C".to_vec() }, Action::WifiSetRadio(false)]
    );
    assert!(!busy(&m));
    // Radio tắt từ ngoài (đọc lại): cũng xoá.
    let mut m = model();
    assert_eq!(strip_click(&mut m, 3, CONNECT).len(), 1);
    assert_eq!(
        m.posted(TAG_RADIO, Box::new(WifiUpdate::Radio(Some(false)))),
        vec![Action::WifiDropCreated { ssid: b"D".to_vec() }]
    );
    assert!(!m.holds_open());
    // Lượt mạng đã lưu: không xoá gì.
    let mut m = model();
    strip_click(&mut m, 1, CONNECT);
    assert_eq!(click(&mut m, TOGGLE), vec![Action::WifiSetRadio(false)]);
}

/// Bảng mở từ dashboard: Esc khi đang gõ mật khẩu chỉ đóng ô nhập, Esc lần nữa mới quay lại.
#[test]
fn escape_leaves_the_password_first_then_goes_back() {
    use windypill_core::panel::back::WithBack;
    let mut w = WithBack::new(Box::new(model()));
    w.input(PanelInput::Click(net_id(2)));
    w.input(PanelInput::Click(CONNECT));
    assert_eq!(w.focused_input(), Some(INPUT));
    assert!(w.input(PanelInput::Key(EditKey::Escape)).is_empty());
    assert_eq!(w.focused_input(), None);
    assert_eq!(w.input(PanelInput::Key(EditKey::Escape)), vec![Action::OpenDashboard]);
}

use windypill_core::tray_proto::*;
fn zalo() -> TrayIconData {
    TrayIconData { owner_hwnd: 0x1234, uid: 7, flags: NIF_MESSAGE | NIF_ICON | NIF_TIP, callback_message: 0x8001,
        icon: 0xABCD, tip: Some("Zalo".into()), version: 0, guid: None, info_title: None, info_text: None }
}

#[test] fn parses_add() {
    let (m, d) = parse_tray_copydata(SH_TRAY_DATA, &fixture_bytes(0, &zalo())).unwrap();
    assert_eq!(m, TrayMessage::Add); assert_eq!(d, zalo());
}
#[test] fn rejects_wrong_signature() { let mut b = fixture_bytes(0, &zalo()); b[0] ^= 0xFF; assert!(parse_tray_copydata(SH_TRAY_DATA, &b).is_none()); }
#[test] fn rejects_other_dwdata() { assert!(parse_tray_copydata(0, &fixture_bytes(0, &zalo())).is_none()); }
#[test] fn rejects_truncated() { assert!(parse_tray_copydata(SH_TRAY_DATA, &fixture_bytes(0, &zalo())[..20]).is_none()); }
#[test] fn tip_ignored_without_flag() {
    let mut d = zalo(); d.flags = NIF_MESSAGE | NIF_ICON;
    let (_, p) = parse_tray_copydata(SH_TRAY_DATA, &fixture_bytes(0, &d)).unwrap();
    assert_eq!(p.tip, None);
}
#[test] fn modify_tip_keeps_icon() {
    let mut s = TrayState::default(); s.apply(TrayMessage::Add, zalo());
    let mut m = zalo(); m.flags = NIF_TIP; m.tip = Some("Zalo (3)".into()); m.icon = 0;
    assert!(s.apply(TrayMessage::Modify, m));
    assert_eq!(s.icons[0].data.icon, 0xABCD); assert_eq!(s.icons[0].data.tip.as_deref(), Some("Zalo (3)"));
}
// App đã đăng ký với Explorer trước khi WindyPill chạy: sau TaskbarCreated chỉ gửi NIM_MODIFY.
#[test] fn modify_unknown_with_icon_is_added() {
    let mut s = TrayState::default();
    assert!(s.apply(TrayMessage::Modify, zalo()));
    assert_eq!(s.icons.len(), 1);
}
#[test] fn modify_unknown_without_icon_is_ignored() {
    let mut s = TrayState::default(); let mut m = zalo(); m.flags = NIF_TIP;
    assert!(!s.apply(TrayMessage::Modify, m));
    assert!(s.icons.is_empty());
}
#[test] fn ownerless_packet_is_ignored() {
    let mut s = TrayState::default(); let mut m = zalo(); m.owner_hwnd = 0; m.uid = 0; m.icon = 0;
    assert!(!s.apply(TrayMessage::Modify, m.clone()));
    assert!(!s.apply(TrayMessage::Add, m));
    assert!(s.icons.is_empty());
}
#[test] fn delete_removes() { let mut s = TrayState::default(); s.apply(TrayMessage::Add, zalo()); s.apply(TrayMessage::Delete, zalo()); assert!(s.icons.is_empty()); }
#[test] fn duplicate_add_is_modify() { let mut s = TrayState::default(); s.apply(TrayMessage::Add, zalo()); s.apply(TrayMessage::Add, zalo()); assert_eq!(s.icons.len(), 1); }
#[test] fn guid_identity_wins_over_hwnd() {
    let mut a = zalo(); a.flags |= NIF_GUID; a.guid = Some([9; 16]);
    let mut b = a.clone(); b.owner_hwnd = 0x9999; b.uid = 1;
    let mut s = TrayState::default(); s.apply(TrayMessage::Add, a); s.apply(TrayMessage::Modify, b);
    assert_eq!(s.icons.len(), 1); assert_eq!(s.icons[0].data.owner_hwnd, 0x9999);
}
#[test] fn v4_callback_packs_coords_and_uid() { assert_eq!(callback_params(4, 7, 0x007B, 50, 100), (0x0064_0032, 0x0007_007B)); }
#[test] fn legacy_callback() { assert_eq!(callback_params(0, 7, 0x0202, 50, 100), (7, 0x0202)); }
#[test] fn v4_negative_x() { assert_eq!(callback_params(4, 7, 0x0202, -10, 5).0 & 0xFFFF, 0xFFF6); }
#[test] fn click_sequences() {
    assert_eq!(click_sequence(4, MouseButton::Right), vec![0x0204, 0x0205, 0x007B]);
    assert_eq!(click_sequence(4, MouseButton::Left), vec![0x0201, 0x0202, 0x0400]);
    assert_eq!(click_sequence(0, MouseButton::Left), vec![0x0201, 0x0202]);
}
// Gói khay không chuyển cho Explorer: Explorer xếp lại khay sẽ hiện và đẩy taskbar của nó lên
// trên cửa sổ khay của WindyPill, khiến NIM_ADD ngay sau đó của app đi lạc sang Explorer.
#[test] fn routing() {
    assert_eq!(route_copydata(1), CopyDataRoute::ParseOnly);
    assert_eq!(route_copydata(0), CopyDataRoute::ForwardOnly);
    assert_eq!(route_copydata(3), CopyDataRoute::ForwardOnly);
}

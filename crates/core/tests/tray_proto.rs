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

fn other() -> TrayIconData { let mut d = zalo(); d.owner_hwnd = 0x5678; d.uid = 1; d.icon = 0xBEEF; d }

// I1: mỗi icon có id ổn định, khác nhau, không đổi khi Modify.
#[test] fn ids_are_stable_and_distinct() {
    let mut s = TrayState::default();
    s.apply(TrayMessage::Add, zalo()); s.apply(TrayMessage::Add, other());
    let (a, b) = (s.icons[0].id, s.icons[1].id);
    assert_ne!(a, 0); assert_ne!(b, 0); assert_ne!(a, b);
    let mut m = zalo(); m.flags = NIF_TIP; m.tip = Some("x".into());
    s.apply(TrayMessage::Modify, m);
    let mut m = zalo(); m.icon = 0x1111;
    s.apply(TrayMessage::Modify, m);
    assert_eq!(s.icons[0].id, a);
    assert_eq!(s.get(a).map(|i| i.data.owner_hwnd), Some(0x1234));
    assert_eq!(s.get(b).map(|i| i.data.owner_hwnd), Some(0x5678));
    assert!(s.get(9999).is_none());
}
#[test] fn readd_after_delete_gets_new_id() {
    let mut s = TrayState::default();
    s.apply(TrayMessage::Add, zalo()); let a = s.icons[0].id;
    s.apply(TrayMessage::Delete, zalo()); s.apply(TrayMessage::Add, zalo());
    assert_ne!(s.icons[0].id, a);
}
// I2: NIF_ICON tăng generation (ảnh mới, kể cả cùng giá trị handle); chỉ đổi tip thì không.
#[test] fn icon_packets_bump_generation() {
    let mut s = TrayState::default(); s.apply(TrayMessage::Add, zalo());
    let g0 = s.icons[0].generation;
    let mut m = zalo(); m.flags = NIF_TIP; m.tip = Some("y".into());
    s.apply(TrayMessage::Modify, m);
    assert_eq!(s.icons[0].generation, g0);
    assert!(s.apply(TrayMessage::Modify, zalo()), "same handle value is still a new image");
    assert_eq!(s.icons[0].generation, g0 + 1);
}
// I2b: icon của cửa sổ đã chết bị bỏ.
#[test] fn retain_alive_drops_dead_owners() {
    let mut s = TrayState::default();
    s.apply(TrayMessage::Add, zalo()); s.apply(TrayMessage::Add, other());
    let keep = s.icons[1].id;
    assert!(s.retain_alive(|owner| owner != 0x1234));
    assert_eq!(s.icons.len(), 1); assert_eq!(s.icons[0].id, keep);
    assert!(!s.retain_alive(|_| true));
}

// I2: bản sao HICON thuộc khay; chép khi generation đổi, huỷ khi thay/xoá/bỏ.
#[test] fn icon_copies_follow_state() {
    let mut s = TrayState::default();
    let mut copies: IconCopies<u32> = IconCopies::default();
    let (mut copied, mut destroyed) = (Vec::new(), Vec::new());
    s.apply(TrayMessage::Add, zalo()); s.apply(TrayMessage::Add, other());
    let (a, b) = (s.icons[0].id, s.icons[1].id);
    copies.sync(&s, |h| { copied.push(h); Some(h + 1) }, |h| destroyed.push(h));
    assert_eq!(copied, vec![0xABCD, 0xBEEF]); assert!(destroyed.is_empty());
    assert_eq!(copies.get(a), Some(0xABCE)); assert_eq!(copies.get(b), Some(0xBEF0));
    // Không đổi gì: không chép lại.
    copies.sync(&s, |h| { copied.push(h); Some(h + 1) }, |h| destroyed.push(h));
    assert_eq!(copied.len(), 2);
    // Ảnh mới: chép bản mới, huỷ bản cũ.
    let mut m = zalo(); m.icon = 0x2000; s.apply(TrayMessage::Modify, m);
    copies.sync(&s, |h| { copied.push(h); Some(h + 1) }, |h| destroyed.push(h));
    assert_eq!(copies.get(a), Some(0x2001)); assert_eq!(destroyed, vec![0xABCE]);
    // Xoá: huỷ bản sao.
    s.apply(TrayMessage::Delete, other());
    copies.sync(&s, |h| Some(h), |h| destroyed.push(h));
    assert_eq!(copies.get(b), None); assert_eq!(destroyed, vec![0xABCE, 0xBEF0]);
    // Chép thất bại: không có bản sao, không huỷ gì.
    let mut m = zalo(); m.icon = 0; s.apply(TrayMessage::Modify, m);
    copies.sync(&s, |_| None, |h| destroyed.push(h));
    assert_eq!(copies.get(a), None); assert_eq!(destroyed, vec![0xABCE, 0xBEF0, 0x2001]);
    // Dọn hết.
    s.apply(TrayMessage::Add, other()); copies.sync(&s, |h| Some(h), |_| {});
    copies.clear(|h| destroyed.push(h));
    assert_eq!(destroyed.last(), Some(&0xBEEF));
}

// I8: message không tự xử lý chuyển cho Explorer, trừ message quản lý cửa sổ và TaskbarCreated.
#[test] fn forward_policy() {
    const TC: u32 = 0xC0F0;
    for m in [0x0111 /*WM_COMMAND*/, 0x0400 + 436 /*WM_USER+436*/, 0x0400, 0x7FFF, 0x8000, 0xC123] {
        assert!(forward_to_explorer(m, TC), "{m:#x}");
    }
    for m in [TC, 0x004A /*WM_COPYDATA*/, 0x0081, 0x0082, 0x0001, 0x0002, 0x0010, 0x0046, 0x0047, 0x0113,
              0x001A /*WM_SETTINGCHANGE*/, 0x007E, 0x0011, 0x0016, 0x0219, 0x0218, 0x031A, 0x0000] {
        assert!(!forward_to_explorer(m, TC), "{m:#x}");
    }
}

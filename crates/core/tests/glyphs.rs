use windypill_core::glyphs::*;
use windypill_core::panel::bluetooth::BtKind;

fn well_formed(s: &str) {
    assert!(s.starts_with("<svg") && s.ends_with("</svg>"));
    assert!(s.contains(r#"viewBox="0 0 24 24""#));
    assert_eq!(s.matches('<').count(), s.matches('>').count());
}

#[test] fn volume_levels() {
    let low = volume_svg(0.3, false);
    let high = volume_svg(0.9, false);
    well_formed(&low);
    assert!(low.contains(r#"opacity="0.32""#));
    assert!(!high.contains(r#"opacity="0.32""#));
    assert!(volume_svg(0.8, true).contains("m16.5 9.5 5 5"));
    assert!(volume_svg(0.0, false).contains("m16.5 9.5 5 5"));
}
#[test] fn network_variants() {
    well_formed(&network_svg(Net::Ethernet));
    let w1 = network_svg(Net::Wifi(1));
    assert_eq!(w1.matches(r#"opacity="0.32""#).count(), 2);
    assert_eq!(network_svg(Net::Wifi(3)).matches(r#"opacity="0.32""#).count(), 0);
    let off = network_svg(Net::Offline);
    well_formed(&off);
    assert!(off.contains("m2 2 20 20"));
    // Không có Internet: cùng quạt sóng, thêm chấm than (một nét + một chấm), không gạch chéo.
    let ok = network_svg(Net::Wifi(2));
    let bang = network_svg(Net::WifiNoInternet(2));
    well_formed(&bang);
    assert!(bang.contains("M21 13.5v3.8") && !ok.contains("M21 13.5v3.8"));
    assert_eq!(bang.matches(r#"opacity="0.32""#).count(), ok.matches(r#"opacity="0.32""#).count());
    assert!(!bang.contains("m2 2 20 20"));
}
#[test] fn leaf_well_formed() {
    well_formed(&leaf_svg());
}
#[test] fn glyph_states() {
    for g in [BtGlyph::Off, BtGlyph::On, BtGlyph::Connected] {
        well_formed(&bluetooth_svg(g));
    }
    assert!(bluetooth_svg(BtGlyph::Off).contains("m2 2 20 20"));
    assert!(!bluetooth_svg(BtGlyph::On).contains("m2 2 20 20"));
    assert!(bluetooth_svg(BtGlyph::Connected).contains("M18 12h3"));
    assert!(!bluetooth_svg(BtGlyph::On).contains("M18 12h3"));
    for k in [BtKind::Audio, BtKind::Input, BtKind::Phone, BtKind::Other] {
        well_formed(&bt_device_svg(k));
    }
}
#[test] fn battery_variants() {
    well_formed(&battery_svg(50, false));
    assert!(battery_svg(10, false).contains("#ff453a"));
    assert!(!battery_svg(10, true).contains("#ff453a"));
    assert!(battery_svg(80, true).contains("m11 7-3 5h4l-3 5"));
    assert!(battery_svg(100, false).contains(r#"width="11.00""#));
}

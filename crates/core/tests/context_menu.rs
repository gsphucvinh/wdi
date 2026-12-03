use windypill_core::context_menu::{island_menu, MenuCmd, MenuEntry, MenuState};

fn items(s: MenuState) -> Vec<(MenuCmd, bool, bool)> {
    island_menu(s)
        .into_iter()
        .filter_map(|e| match e {
            MenuEntry::Item { cmd, enabled, checked } => Some((cmd, enabled, checked)),
            MenuEntry::Separator => None,
        })
        .collect()
}

#[test]
fn six_items_in_spec_order_with_footer_on() {
    let got: Vec<MenuCmd> = items(MenuState { auto_hide: false, quick_customize: false, footer: true }).iter().map(|i| i.0).collect();
    let six: Vec<MenuCmd> = MenuCmd::ALL.into_iter().filter(|c| *c != MenuCmd::Tray).collect();
    assert_eq!(six.len(), 6);
    assert_eq!(got, six);
}

#[test]
fn tray_item_only_when_footer_off() {
    let on = items(MenuState { auto_hide: false, quick_customize: true, footer: true });
    assert!(on.iter().all(|i| i.0 != MenuCmd::Tray), "footer on: the tray lives in the footer");
    let off = items(MenuState { auto_hide: false, quick_customize: true, footer: false });
    let tray = off.iter().find(|i| i.0 == MenuCmd::Tray).expect("footer off: tray item present");
    assert!(tray.1 && !tray.2, "enabled, no tick");
    // Đứng ngay sau Tuỳ chỉnh nhanh (nhóm thiết lập), trước Cài đặt.
    let pos = |c: MenuCmd| off.iter().position(|i| i.0 == c).unwrap();
    assert_eq!(pos(MenuCmd::Tray), pos(MenuCmd::QuickCustomize) + 1);
    assert_eq!(MenuCmd::Tray.label(), "App chạy nền");
}

#[test]
fn labels_match_spec() {
    assert_eq!(MenuCmd::TaskManager.label(), "Mở Task Manager");
    assert_eq!(MenuCmd::QuickCustomize.label(), "Tuỳ chỉnh nhanh…");
    assert_eq!(MenuCmd::AutoHide.label(), "Tự động ẩn\tWin + `");
    assert_eq!(MenuCmd::Settings.label(), "Cài đặt WindyPill (sắp có)");
    assert_eq!(MenuCmd::HideIsland.label(), "Ẩn\tAlt + `");
    assert_eq!(MenuCmd::Quit.label(), "Thoát và trả taskbar");
}

#[test]
fn auto_hide_tick_follows_state() {
    for on in [false, true] {
        let it = items(MenuState { auto_hide: on, quick_customize: false, footer: true });
        let auto = it.iter().find(|i| i.0 == MenuCmd::AutoHide).unwrap();
        assert!(auto.1 && auto.2 == on);
        assert!(it.iter().filter(|i| i.0 != MenuCmd::AutoHide).all(|i| !i.2), "only Tự động ẩn has a tick");
    }
}

#[test]
fn settings_greyed_quick_customize_until_available() {
    for q in [false, true] {
        let it = items(MenuState { auto_hide: false, quick_customize: q, footer: true });
        let en = |c: MenuCmd| it.iter().find(|i| i.0 == c).unwrap().1;
        assert!(!en(MenuCmd::Settings));
        assert_eq!(en(MenuCmd::QuickCustomize), q);
        assert!(en(MenuCmd::TaskManager) && en(MenuCmd::HideIsland) && en(MenuCmd::Quit));
    }
}

#[test]
fn ids_round_trip_and_never_zero() {
    for c in MenuCmd::ALL {
        assert_ne!(c.id(), 0);
        assert_eq!(MenuCmd::from_id(c.id()), Some(c));
    }
    assert_eq!(MenuCmd::from_id(0), None);
    assert_eq!(MenuCmd::from_id(99), None);
}

#[test]
fn separators_never_lead_trail_or_double() {
    let m = island_menu(MenuState { auto_hide: true, quick_customize: true, footer: true });
    assert!(m.first() != Some(&MenuEntry::Separator) && m.last() != Some(&MenuEntry::Separator));
    assert!(m.windows(2).all(|w| !(w[0] == MenuEntry::Separator && w[1] == MenuEntry::Separator)));
}

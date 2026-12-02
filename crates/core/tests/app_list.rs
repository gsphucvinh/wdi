use windypill_core::app_list::{AppList, SwitchCmd, WinEvent, WinInfo, Wid};

fn win(wid: Wid, app: &str, title: &str) -> WinInfo {
    WinInfo {
        wid,
        app_key: app.to_string(),
        app_name: app.to_uppercase(),
        title: title.to_string(),
    }
}

fn keys(list: &AppList) -> Vec<String> {
    list.apps().into_iter().map(|a| a.app_key).collect()
}

fn wids(list: &AppList, app: &str) -> Vec<Wid> {
    list.apps()
        .into_iter()
        .find(|a| a.app_key == app)
        .map(|a| a.windows.into_iter().map(|w| w.wid).collect())
        .unwrap_or_default()
}

#[test]
fn seed_orders_bottom_of_zorder_first() {
    let mut l = AppList::new();
    // z-order, top first: c is on top, a at the bottom (oldest).
    l.apply(WinEvent::Seed(vec![win(3, "c", "C"), win(2, "b", "B"), win(1, "a", "A")]));
    assert_eq!(keys(&l), vec!["a", "b", "c"]);
}

#[test]
fn groups_by_app_key_with_count() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(3, "a", "A2"), win(2, "b", "B"), win(1, "a", "A1")]));
    let apps = l.apps();
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].app_key, "a");
    assert_eq!(apps[0].app_name, "A");
    assert_eq!(apps[0].windows.len(), 2);
    assert_eq!(apps[1].windows.len(), 1);
    // Seed MRU follows z-order: top (3) is more recent than 1.
    assert_eq!(wids(&l, "a"), vec![3, 1]);
}

#[test]
fn created_goes_last() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(2, "b", "B"), win(1, "a", "A")]));
    l.apply(WinEvent::Created(win(9, "z", "Z")));
    assert_eq!(keys(&l), vec!["a", "b", "z"]);
    // A new window of an existing app does not move that app.
    l.apply(WinEvent::Created(win(10, "a", "A again")));
    assert_eq!(keys(&l), vec!["a", "b", "z"]);
}

#[test]
fn order_kept_when_first_window_closes() {
    let mut l = AppList::new();
    l.apply(WinEvent::Created(win(1, "a", "w1")));
    l.apply(WinEvent::Created(win(2, "a", "w2")));
    l.apply(WinEvent::Created(win(3, "b", "B")));
    l.apply(WinEvent::Destroyed(1));
    assert_eq!(keys(&l), vec!["a", "b"]);
    assert_eq!(wids(&l, "a"), vec![2]);
}

#[test]
fn app_disappears_when_last_window_closes() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(3, "c", "C"), win(2, "b", "B"), win(1, "a", "A")]));
    l.apply(WinEvent::Destroyed(2));
    assert_eq!(keys(&l), vec!["a", "c"]);
}

#[test]
fn rename_keeps_order() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(2, "b", "B"), win(1, "a", "A")]));
    l.apply(WinEvent::Renamed(1, "New title".into()));
    assert_eq!(keys(&l), vec!["a", "b"]);
    assert_eq!(l.apps()[0].windows[0].title, "New title");
    assert!(l.windows().contains(&(1, "New title".to_string(), "A".to_string())));
}

#[test]
fn activated_sets_active_and_mru() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(3, "b", "B"), win(2, "a", "A2"), win(1, "a", "A1")]));
    l.apply(WinEvent::Activated(Some(1)));
    let apps = l.apps();
    assert!(apps[0].active);
    assert!(!apps[1].active);
    assert_eq!(wids(&l, "a"), vec![1, 2]);
    // Order of apps never changes with activation.
    assert_eq!(keys(&l), vec!["a", "b"]);
    l.apply(WinEvent::Activated(Some(3)));
    let apps = l.apps();
    assert!(!apps[0].active);
    assert!(apps[1].active);
    l.apply(WinEvent::Activated(None));
    assert!(l.apps().iter().all(|a| !a.active));
}

#[test]
fn flash_sets_until_activated() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(3, "b", "B"), win(2, "a", "A2"), win(1, "a", "A1")]));
    l.apply(WinEvent::Flash(1));
    assert!(l.apps()[0].flashing);
    assert!(!l.apps()[1].flashing);
    // Activating another app does not clear it.
    l.apply(WinEvent::Activated(Some(3)));
    assert!(l.apps()[0].flashing);
    // Activating any window of the flashing app clears it.
    l.apply(WinEvent::Activated(Some(2)));
    assert!(!l.apps()[0].flashing);
}

#[test]
fn click_single_inactive_activates() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(2, "b", "B"), win(1, "a", "A")]));
    l.apply(WinEvent::Activated(Some(2)));
    assert_eq!(l.click("a"), Some(SwitchCmd::Activate(1)));
}

#[test]
fn click_single_active_minimizes() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(2, "b", "B"), win(1, "a", "A")]));
    l.apply(WinEvent::Activated(Some(1)));
    assert_eq!(l.click("a"), Some(SwitchCmd::Minimize(1)));
}

#[test]
fn click_multi_activates_mru() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(3, "b", "B"), win(2, "a", "A2"), win(1, "a", "A1")]));
    // Seed MRU: 2 above 1.
    assert_eq!(l.click("a"), Some(SwitchCmd::Activate(2)));
    l.apply(WinEvent::Activated(Some(1)));
    // Active and multi-window: still Activate the MRU window, never Minimize.
    assert_eq!(l.click("a"), Some(SwitchCmd::Activate(1)));
    l.apply(WinEvent::Activated(Some(2)));
    assert_eq!(l.click("a"), Some(SwitchCmd::Activate(2)));
    assert_eq!(l.click("nope"), None);
}

#[test]
fn unknown_wid_events_ignored() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(2, "b", "B"), win(1, "a", "A")]));
    l.apply(WinEvent::Activated(Some(1)));
    l.apply(WinEvent::Flash(2));
    let before = l.apps();
    let before_windows = l.windows();
    assert!(before[0].active);
    l.apply(WinEvent::Destroyed(99));
    l.apply(WinEvent::Renamed(99, "x".into()));
    l.apply(WinEvent::Flash(99));
    l.apply(WinEvent::Minimized(99, true));
    l.apply(WinEvent::Created(win(1, "z", "dup")));
    assert_eq!(l.apps(), before);
    assert_eq!(l.windows(), before_windows);
}

#[test]
fn activated_unknown_clears_active() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(3, "b", "B"), win(2, "a", "A2"), win(1, "a", "A1")]));
    l.apply(WinEvent::Activated(Some(1)));
    l.apply(WinEvent::Flash(3));
    let windows_before = l.windows();
    assert!(l.apps()[0].active);
    l.apply(WinEvent::Activated(Some(99)));
    let apps = l.apps();
    assert!(apps.iter().all(|a| !a.active));
    // MRU and flashing untouched.
    assert_eq!(l.windows(), windows_before);
    assert_eq!(wids(&l, "a"), vec![1, 2]);
    assert!(apps[1].flashing);
}

#[test]
fn windows_returns_mru_first() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(3, "c", "C"), win(2, "b", "B"), win(1, "a", "A")]));
    let order = |l: &AppList| l.windows().into_iter().map(|w| w.0).collect::<Vec<_>>();
    assert_eq!(order(&l), vec![3, 2, 1]);
    l.apply(WinEvent::Activated(Some(1)));
    assert_eq!(order(&l), vec![1, 3, 2]);
    l.apply(WinEvent::Created(win(4, "d", "D")));
    assert_eq!(order(&l), vec![1, 3, 2, 4]);
    l.apply(WinEvent::Activated(Some(4)));
    assert_eq!(order(&l), vec![4, 1, 3, 2]);
    assert_eq!(l.windows()[0], (4, "D".to_string(), "D".to_string()));
}

#[test]
fn minimized_flag_tracked() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(1, "a", "A")]));
    l.apply(WinEvent::Minimized(1, true));
    assert!(l.apps()[0].windows[0].minimized);
    l.apply(WinEvent::Minimized(1, false));
    assert!(!l.apps()[0].windows[0].minimized);
}

#[test]
fn seed_merge_keeps_order_and_flags() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(3, "c", "C"), win(2, "b", "B"), win(1, "a", "A")]));
    l.apply(WinEvent::Activated(Some(3)));
    l.apply(WinEvent::Flash(2));
    l.apply(WinEvent::Minimized(1, true));
    // Re-seed with a very different z-order: nothing may move or reset.
    l.apply(WinEvent::Seed(vec![win(1, "a", "A"), win(2, "b", "B"), win(3, "c", "C")]));
    assert_eq!(keys(&l), vec!["a", "b", "c"]);
    let apps = l.apps();
    assert!(apps[2].active);
    assert!(apps[1].flashing);
    assert!(apps[0].windows[0].minimized);
}

#[test]
fn seed_merge_drops_missing_and_appends_new() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(3, "c", "C"), win(2, "b", "B"), win(1, "a", "A")]));
    l.apply(WinEvent::Activated(Some(2)));
    // b is gone from the seed, d and e are new (e on top of d in z-order).
    l.apply(WinEvent::Seed(vec![
        win(5, "e", "E"),
        win(4, "d", "D"),
        win(1, "a", "A"),
        win(3, "c", "C"),
    ]));
    assert_eq!(keys(&l), vec!["a", "c", "d", "e"]);
    assert!(l.apps().iter().all(|a| !a.active));
}

#[test]
fn seed_replaces_whole_list() {
    let mut l = AppList::new();
    l.apply(WinEvent::Seed(vec![win(2, "b", "B"), win(1, "a", "A")]));
    l.apply(WinEvent::Activated(Some(1)));
    l.apply(WinEvent::Seed(vec![win(5, "c", "C")]));
    assert_eq!(keys(&l), vec!["c"]);
    assert!(!l.apps()[0].active);
    l.apply(WinEvent::Created(win(6, "d", "D")));
    assert_eq!(keys(&l), vec!["c", "d"]);
}

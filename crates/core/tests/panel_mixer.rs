use windypill_core::panel::volume::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};

fn app(key: &str, level: f32, muted: bool) -> AppVolume {
    AppVolume { key: key.to_owned(), name: app_display_name(key), level, muted }
}

fn model() -> VolumeModel {
    VolumeModel::new(0.5, false, Vec::new()).with_apps(vec![app("c:\\a\\spotify.exe", 0.8, false), app("c:\\b\\zalo.exe", 0.3, true)])
}

#[test]
fn display_names_come_from_the_exe() {
    assert_eq!(app_display_name("c:\\program files\\spotify.exe"), "Spotify");
    assert_eq!(app_display_name(SYSTEM_SOUNDS_KEY), "Âm thanh hệ thống");
}

#[test]
fn every_app_gets_a_name_and_a_slider() {
    let rows = model().rows();
    assert!(rows.iter().any(|r| matches!(r, Row::Status { text, .. } if text == "Spotify · 80%")));
    assert!(rows.iter().any(|r| matches!(r, Row::Status { text, .. } if text == "Zalo · Tắt tiếng")));
    assert_eq!(rows.iter().filter(|r| matches!(r, Row::Slider { .. })).count(), 3);
}

#[test]
fn sliding_an_app_sets_only_that_app() {
    let mut m = model();
    assert_eq!(
        m.input(PanelInput::Slide(app_slider_id(0), 0.2)),
        vec![Action::SetAppVolume { app: "c:\\a\\spotify.exe".to_owned(), level: 0.2 }]
    );
    // Kéo app đang tắt tiếng: bật lại trước.
    assert_eq!(
        m.input(PanelInput::Slide(app_slider_id(1), 0.6)),
        vec![
            Action::SetAppMute { app: "c:\\b\\zalo.exe".to_owned(), muted: false },
            Action::SetAppVolume { app: "c:\\b\\zalo.exe".to_owned(), level: 0.6 },
        ]
    );
}

#[test]
fn app_icon_toggles_mute_and_wheel_steps_two_percent() {
    let mut m = model();
    assert_eq!(
        m.input(PanelInput::Click(app_mute_id(0))),
        vec![Action::SetAppMute { app: "c:\\a\\spotify.exe".to_owned(), muted: true }]
    );
    let a = m.input(PanelInput::Wheel(app_slider_id(0), -120));
    assert!(matches!(a.as_slice(), [Action::SetAppVolume { level, .. }] if (level - 0.78).abs() < 1e-6));
}

#[test]
fn unknown_app_row_is_ignored_and_master_still_works() {
    let mut m = model();
    assert!(m.input(PanelInput::Slide(app_slider_id(9), 0.2)).is_empty());
    assert!(m.input(PanelInput::Click(app_mute_id(9))).is_empty());
    assert_eq!(m.input(PanelInput::Slide(SLIDER, 0.1)), vec![Action::SetVolume(0.1)]);
}

#[test]
fn no_apps_means_no_section() {
    let rows = VolumeModel::new(0.5, false, Vec::new()).rows();
    assert!(!rows.iter().any(|r| matches!(r, Row::Header { title, .. } if title == "Theo app")));
}

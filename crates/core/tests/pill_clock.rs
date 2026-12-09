use windypill_core::panel::shutdown::{self, ShutdownModel};
use windypill_core::panel::timer::{TimerModel, CANCEL, TAG_STATE};
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelKind, PanelModel};
use windypill_core::pill_clock::{badge_text, PillTool};

const ALL: [PillTool; 5] =
    [PillTool::ScreenRecorder, PillTool::Recorder, PillTool::Shutdown, PillTool::Timer, PillTool::Stopwatch];

#[test]
fn recording_wins_then_shutdown_then_clocks() {
    assert_eq!(PillTool::pick(true, true, true, true, true), Some(PillTool::ScreenRecorder));
    assert_eq!(PillTool::pick(false, true, true, true, true), Some(PillTool::Recorder));
    assert_eq!(PillTool::pick(false, false, true, true, true), Some(PillTool::Shutdown));
    assert_eq!(PillTool::pick(false, false, false, true, true), Some(PillTool::Timer));
    assert_eq!(PillTool::pick(false, false, false, false, true), Some(PillTool::Stopwatch));
    assert_eq!(PillTool::pick(false, false, false, false, false), None);
}

#[test]
fn each_tool_opens_its_own_panel() {
    let kinds: Vec<PanelKind> = ALL.iter().map(|t| t.panel()).collect();
    assert_eq!(kinds, [PanelKind::ScreenRecorder, PanelKind::Recorder, PanelKind::Shutdown, PanelKind::Timer, PanelKind::Stopwatch]);
}

#[test]
fn each_tool_looks_different() {
    for (i, a) in ALL.iter().enumerate() {
        for b in &ALL[i + 1..] {
            assert_ne!(a.icon_svg(), b.icon_svg());
            assert_ne!(a.rgb(), b.rgb());
        }
    }
}

/// Độ tương phản WCAG giữa hai màu.
fn contrast(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
    let lum = |(r, g, b): (u8, u8, u8)| {
        let lin = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn badge_text_contrasts_with_its_own_colour_on_any_theme() {
    for t in ALL {
        assert!(contrast(t.rgb(), t.ink()) >= 4.0, "{t:?}: {}", contrast(t.rgb(), t.ink()));
        let (r, g, b) = t.ink();
        assert!(t.icon_svg().contains(&format!("stroke=\"#{r:02X}{g:02X}{b:02X}\"")), "{t:?} icon uses the badge ink");
    }
}

#[test]
fn hours_are_short_enough_for_the_badge() {
    assert_eq!(badge_text(59), "00:59");
    assert_eq!(badge_text(3599), "59:59");
    assert_eq!(badge_text(3600), "1g00p");
    assert_eq!(badge_text(7 * 3600 + 5 * 60 + 30), "7g05p");
    assert_eq!(badge_text(10 * 3600 + 5 * 60), "10g");
    assert_eq!(badge_text(24 * 3600), "24g");
}

fn value(m: &dyn PanelModel) -> String {
    m.rows().into_iter().find_map(|r| match r { Row::BigValue { value, .. } => Some(value), _ => None }).unwrap()
}

#[test]
fn timer_panel_follows_the_app_and_cancels() {
    let mut m = TimerModel::new(Some(90));
    assert_eq!(m.kind(), PanelKind::Timer);
    assert_eq!(value(&m), "01:30");
    m.posted(TAG_STATE, Box::new(Some(59u32)));
    assert_eq!(value(&m), "00:59");
    assert_eq!(m.input(PanelInput::Click(CANCEL)), vec![Action::SetTimer(None), Action::Close]);
}

#[test]
fn finished_timer_has_nothing_to_cancel() {
    let mut m = TimerModel::new(Some(5));
    m.posted(TAG_STATE, Box::new(None::<u32>));
    assert_eq!(value(&m), "00:00");
    assert!(m.input(PanelInput::Click(CANCEL)).is_empty());
}

#[test]
fn shutdown_panel_counts_down_and_cancels_the_plan() {
    let mut m = ShutdownModel::new(Some(1800), (23, 5));
    assert_eq!(m.kind(), PanelKind::Shutdown);
    assert_eq!(value(&m), "30:00");
    assert!(m.rows().iter().any(|r| matches!(r, Row::BigValue { caption, .. } if caption.contains("23:05"))));
    assert_eq!(m.input(PanelInput::Click(shutdown::CANCEL)), vec![Action::ScheduleShutdown(None), Action::Close]);
    m.posted(shutdown::TAG_STATE, Box::new(None::<u32>));
    assert!(m.input(PanelInput::Click(shutdown::CANCEL)).is_empty());
}

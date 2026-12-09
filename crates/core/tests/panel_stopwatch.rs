use windypill_core::panel::stopwatch::*;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};
use windypill_core::stopwatch::*;

fn big(m: &StopwatchModel) -> String {
    m.rows().into_iter().find_map(|r| if let Row::BigValue { value, .. } = r { Some(value) } else { None }).unwrap()
}

#[test]
fn pause_keeps_time_and_resume_adds() {
    let mut w = Stopwatch::default();
    assert!(!w.running());
    w.apply(StopwatchCmd::Toggle, 1_000);
    assert_eq!(w.elapsed(4_500), 3_500);
    w.apply(StopwatchCmd::Toggle, 5_000);
    assert_eq!(w.elapsed(60_000), 4_000);
    w.apply(StopwatchCmd::Toggle, 100_000);
    assert_eq!(w.elapsed(101_000), 5_000);
    w.apply(StopwatchCmd::Reset, 101_000);
    assert_eq!(w, Stopwatch::default());
}

#[test]
fn laps_give_split_and_total_newest_first() {
    let mut w = Stopwatch::default();
    w.apply(StopwatchCmd::Lap, 0);
    assert_eq!(w.laps().count(), 0, "chưa chạy thì không ghi vòng");
    w.apply(StopwatchCmd::Toggle, 0);
    w.apply(StopwatchCmd::Lap, 2_000);
    w.apply(StopwatchCmd::Lap, 5_300);
    assert_eq!(w.laps().collect::<Vec<_>>(), [(2, 3_300, 5_300), (1, 2_000, 2_000)]);
    assert_eq!(precise(12_345), "00:12,3");
}

#[test]
fn panel_asks_the_app_and_ticks_only_while_running() {
    let mut m = StopwatchModel::new(Stopwatch::default(), 10_000);
    assert_eq!(m.deadline(), None, "đứng yên: không timer");
    assert_eq!(m.input(PanelInput::Click(TOGGLE)), vec![Action::Stopwatch(StopwatchCmd::Toggle)]);
    assert!(m.input(PanelInput::Click(LAP)).is_empty());
    let mut w = Stopwatch::default();
    w.apply(StopwatchCmd::Toggle, 10_000);
    m.posted(TAG_STATE, Box::new((w, 10_250_u64)));
    assert_eq!(m.deadline(), Some(11_000));
    m.tick(11_004);
    assert_eq!(big(&m), "00:01");
    assert_eq!(m.deadline(), Some(12_000));
}

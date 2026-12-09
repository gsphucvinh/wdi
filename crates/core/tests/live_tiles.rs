use windypill_core::module::{is_running, SysSnapshot, TimerInfo, AWAKE, RECORDER, SCREENREC, SHUTDOWN, STOPWATCH, TIMER, WIFI};
use windypill_core::panel::widgets::{heartbeat, BoardCell, Row, Tile, HEARTBEAT_MS};
use windypill_core::panel::WidgetId;

#[test]
fn only_background_tools_count_as_running() {
    let idle = SysSnapshot::default();
    let busy = SysSnapshot {
        timer: Some(TimerInfo { minutes: 5, ends_at: None, remaining_secs: Some(10) }),
        shutdown_at: Some((23, 0)),
        stopwatch_on: true,
        recording: true,
        screen_recording: true,
        awake: true,
        ..SysSnapshot::default()
    };
    for id in [TIMER, SHUTDOWN, STOPWATCH, RECORDER, SCREENREC, AWAKE] {
        assert!(!is_running(id, &idle), "{id:?}");
        assert!(is_running(id, &busy), "{id:?}");
    }
    assert!(!is_running(WIFI, &busy));
}

#[test]
fn heartbeat_beats_twice_then_rests() {
    assert_eq!(heartbeat(0), 0.0);
    assert!(heartbeat(140) > 0.9);
    assert!(heartbeat(470) > 0.5 && heartbeat(470) < 0.7);
    for ms in 660..HEARTBEAT_MS {
        assert_eq!(heartbeat(ms), 0.0, "{ms}");
    }
    assert_eq!(heartbeat(HEARTBEAT_MS + 140), heartbeat(140));
    assert!((0..HEARTBEAT_MS).all(|ms| (0.0..=1.0).contains(&heartbeat(ms))));
}

#[test]
fn rows_without_a_running_tile_do_not_pulse() {
    let tile = |live| Tile { id: WidgetId(1), icon: String::new(), title: String::new(), subtitle: String::new(), live };
    let board = |live| Row::Board { cells: vec![BoardCell::Tool(tile(live))], plus: None };
    assert!(board(true).is_live());
    assert!(!board(false).is_live());
}

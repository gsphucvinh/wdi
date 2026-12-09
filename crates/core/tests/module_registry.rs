use windypill_core::module::{
    ModuleId, ModuleLayout, ModuleLevel, TileCmd, BATTERY, BLUETOOTH, AWAKE, CLOCK, CORE, MEDIA, MIC, TEXTFX, TIMER, VOLUME, WIFI, AUDIO_IN, AUDIO_OUT, BRIGHTNESS, SCREENSHOT, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL,
};

fn store(pairs: &[(&str, u32)]) -> Vec<(String, u32)> {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

#[test]
fn default_pins_core_in_order() {
    let l = ModuleLayout::default_core();
    assert_eq!(l.pinned(), vec![WIFI, BLUETOOTH, VOLUME, BATTERY, CLOCK, MEDIA, TIMER, MIC, AWAKE, TEXTFX, SCREENSHOT, BRIGHTNESS, AUDIO_OUT, AUDIO_IN, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL]);
    assert_eq!(l.pinned(), CORE.to_vec());
    assert!(l.hidden().is_empty());
    assert_eq!(l.level(WIFI), ModuleLevel::Pinned);
}

#[test]
fn unpin_then_pin_goes_last() {
    let mut l = ModuleLayout::default_core();
    l.unpin(VOLUME);
    assert_eq!(l.pinned(), vec![WIFI, BLUETOOTH, BATTERY, CLOCK, MEDIA, TIMER, MIC, AWAKE, TEXTFX, SCREENSHOT, BRIGHTNESS, AUDIO_OUT, AUDIO_IN, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL]);
    assert_eq!(l.hidden(), vec![VOLUME]);
    assert_eq!(l.level(VOLUME), ModuleLevel::Hidden);
    l.pin(VOLUME);
    assert_eq!(l.pinned(), vec![WIFI, BLUETOOTH, BATTERY, CLOCK, MEDIA, TIMER, MIC, AWAKE, TEXTFX, SCREENSHOT, BRIGHTNESS, AUDIO_OUT, AUDIO_IN, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL, VOLUME]);
    assert!(l.hidden().is_empty());
}

#[test]
fn move_left_right_edges() {
    let mut l = ModuleLayout::default_core();
    assert_eq!(l.can_move(WIFI), (false, true));
    assert_eq!(l.can_move(MEDIADL), (true, false));
    assert_eq!(l.can_move(VOLUME), (true, true));
    assert!(!l.move_left(WIFI));
    assert!(!l.move_right(MEDIADL));
    assert!(l.move_right(WIFI));
    assert_eq!(l.pinned(), vec![BLUETOOTH, WIFI, VOLUME, BATTERY, CLOCK, MEDIA, TIMER, MIC, AWAKE, TEXTFX, SCREENSHOT, BRIGHTNESS, AUDIO_OUT, AUDIO_IN, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL]);
    assert!(l.move_left(CLOCK));
    assert_eq!(l.pinned(), vec![BLUETOOTH, WIFI, VOLUME, CLOCK, BATTERY, MEDIA, TIMER, MIC, AWAKE, TEXTFX, SCREENSHOT, BRIGHTNESS, AUDIO_OUT, AUDIO_IN, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL]);
    // Hidden modules are skipped when moving and cannot move themselves.
    l.unpin(VOLUME);
    assert_eq!(l.can_move(VOLUME), (false, false));
    assert!(!l.move_left(VOLUME));
    assert!(l.move_left(CLOCK));
    assert_eq!(l.pinned(), vec![BLUETOOTH, CLOCK, WIFI, BATTERY, MEDIA, TIMER, MIC, AWAKE, TEXTFX, SCREENSHOT, BRIGHTNESS, AUDIO_OUT, AUDIO_IN, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL]);
}

#[test]
fn store_roundtrip() {
    let l = ModuleLayout::default_core();
    let (values, order) = l.to_store();
    assert_eq!(order, "wifi,bluetooth,volume,battery,clock,media,timer,mic,awake,textfx,screenshot,brightness,audioout,audioin,ocr,pickcolor,shutdown,ruler,downloads,claude,bookmarks,stopwatch,recorder,resize,screenrec,cliphist,shelf,mediadl");
    assert_eq!(values.len(), 28);
    assert!(values.iter().all(|(_, v)| *v == 2));

    let mut l = ModuleLayout::default_core();
    l.unpin(BLUETOOTH);
    l.move_right(WIFI);
    let (values, order) = l.to_store();
    let back = ModuleLayout::from_store(&values, Some(&order), &CORE);
    assert_eq!(back, l);
    assert_eq!(back.level(BLUETOOTH), ModuleLevel::Hidden);
}

#[test]
fn from_store_unknown_and_duplicate_ids() {
    let l = ModuleLayout::from_store(&[], Some("clock,zzz,clock,wifi"), &CORE);
    assert_eq!(l.pinned(), vec![CLOCK, WIFI, BLUETOOTH, VOLUME, BATTERY, MEDIA, TIMER, MIC, AWAKE, TEXTFX, SCREENSHOT, BRIGHTNESS, AUDIO_OUT, AUDIO_IN, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL]);
    assert_eq!(l.level(ModuleId("zzz")), ModuleLevel::Off);
}

#[test]
fn from_store_bad_dword_and_off_for_core() {
    let values = store(&[("volume", 7), ("battery", 0), ("wifi", 1), ("zzz", 2)]);
    let l = ModuleLayout::from_store(&values, None, &CORE);
    assert_eq!(l.level(VOLUME), ModuleLevel::Pinned);
    assert_eq!(l.level(BATTERY), ModuleLevel::Pinned);
    assert_eq!(l.level(WIFI), ModuleLevel::Hidden);
    assert_eq!(l.hidden(), vec![WIFI]);
}

#[test]
fn from_store_empty_order() {
    for order in [None, Some(""), Some(" , ,")] {
        let l = ModuleLayout::from_store(&[], order, &CORE);
        assert_eq!(l, ModuleLayout::default_core());
    }
}

#[test]
fn level_dwords() {
    assert_eq!(ModuleLevel::Off.to_dword(), 0);
    assert_eq!(ModuleLevel::Hidden.to_dword(), 1);
    assert_eq!(ModuleLevel::Pinned.to_dword(), 2);
    assert_eq!(ModuleLevel::from_dword(1), Some(ModuleLevel::Hidden));
    assert_eq!(ModuleLevel::from_dword(3), None);
}

#[test]
fn tile_cmd_is_plain_enum() {
    let c = TileCmd::NewGroup;
    let d = c;
    assert_eq!(c, d);
    assert_ne!(TileCmd::Unpin, TileCmd::Ungroup);
}

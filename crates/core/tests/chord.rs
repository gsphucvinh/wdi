use windypill_core::chord::*;

const LEAD_VK: u32 = 0xC0;

fn lead(up: bool) -> KeyInput {
    KeyInput { key: Key { vk: LEAD_VK, scan: LEAD_SCAN, extended: false, up }, injected: false, modifiers: false }
}
fn space(up: bool) -> KeyInput {
    KeyInput { key: Key { vk: VK_SPACE, scan: 0x39, extended: false, up }, injected: false, modifiers: false }
}
fn letter(up: bool) -> KeyInput {
    KeyInput { key: Key { vk: 0x41, scan: 0x1E, extended: false, up }, injected: false, modifiers: false }
}

#[test]
fn chord_fires_and_swallows_everything() {
    let mut m = ChordMachine::default();
    assert_eq!(m.feed(lead(false)), ChordAction::Swallow);
    assert_eq!(m.feed(space(false)), ChordAction::Fire);
    assert_eq!(m.feed(space(true)), ChordAction::Swallow);
    assert_eq!(m.feed(lead(true)), ChordAction::Swallow);
    assert_eq!(m.feed(letter(false)), ChordAction::Pass);
}

#[test]
fn lead_released_before_space_swallows_space_up() {
    let mut m = ChordMachine::default();
    m.feed(lead(false));
    assert_eq!(m.feed(space(false)), ChordAction::Fire);
    assert_eq!(m.feed(lead(true)), ChordAction::Swallow);
    assert_eq!(m.feed(space(true)), ChordAction::Swallow);
    assert_eq!(m.feed(space(false)), ChordAction::Pass);
}

#[test]
fn space_autorepeat_fires_once() {
    let mut m = ChordMachine::default();
    m.feed(lead(false));
    assert_eq!(m.feed(space(false)), ChordAction::Fire);
    assert_eq!(m.feed(space(false)), ChordAction::Swallow);
    assert_eq!(m.feed(space(true)), ChordAction::Swallow);
    assert_eq!(m.feed(space(false)), ChordAction::Fire);
}

#[test]
fn lone_backtick_is_replayed_on_release() {
    let mut m = ChordMachine::default();
    assert_eq!(m.feed(lead(false)), ChordAction::Swallow);
    assert_eq!(m.feed(lead(false)), ChordAction::Swallow);
    assert_eq!(m.feed(lead(true)), ChordAction::Replay(vec![lead(false).key, lead(true).key]));
    assert_eq!(m.feed(lead(false)), ChordAction::Swallow);
}

#[test]
fn rolling_typing_keeps_order() {
    let mut m = ChordMachine::default();
    m.feed(lead(false));
    assert_eq!(m.feed(letter(false)), ChordAction::Replay(vec![lead(false).key, letter(false).key]));
    assert_eq!(m.feed(lead(true)), ChordAction::Pass);
}

#[test]
fn modifiers_and_injected_pass() {
    let mut m = ChordMachine::default();
    let mut shifted = lead(false);
    shifted.modifiers = true;
    assert_eq!(m.feed(shifted), ChordAction::Pass);
    let mut injected = lead(false);
    injected.injected = true;
    assert_eq!(m.feed(injected), ChordAction::Pass);
    assert_eq!(m.feed(space(false)), ChordAction::Pass);
}

#[test]
fn disabled_passes_lead() {
    let mut m = ChordMachine::default();
    m.set_enabled(false);
    assert_eq!(m.feed(lead(false)), ChordAction::Pass);
    assert_eq!(m.feed(space(false)), ChordAction::Pass);
}

#[test]
fn release_of_earlier_key_keeps_armed() {
    let mut m = ChordMachine::default();
    m.feed(lead(false));
    assert_eq!(m.feed(letter(true)), ChordAction::Pass);
    assert_eq!(m.feed(space(false)), ChordAction::Fire);
}

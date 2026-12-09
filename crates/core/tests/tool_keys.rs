use windypill_core::tool_keys::*;

const T: u32 = 0x54;
const C: u32 = 0x43;
const M: u32 = 0x4D;
const WIN_SHIFT: Mods = Mods { win: true, shift: true, ctrl: false, alt: false };
const NONE: Mods = Mods { win: false, shift: false, ctrl: false, alt: false };

fn down(m: &mut ToolKeys, vk: u32, mods: Mods) -> ToolKeyAction {
    m.feed(vk, false, false, mods)
}

fn up(m: &mut ToolKeys, vk: u32, mods: Mods) -> ToolKeyAction {
    m.feed(vk, true, false, mods)
}

#[test]
fn win_shift_t_and_c_fire_once_and_swallow_repeat_and_release() {
    let mut m = ToolKeys::default();
    for (vk, tool) in [(T, Tool::Ocr), (C, Tool::PickColor), (M, Tool::Ruler)] {
        assert_eq!(down(&mut m, vk, WIN_SHIFT), ToolKeyAction::Fire(tool));
        assert_eq!(down(&mut m, vk, WIN_SHIFT), ToolKeyAction::Swallow);
        assert_eq!(up(&mut m, vk, WIN_SHIFT), ToolKeyAction::Swallow);
        // Bấm lại thì bắn lại.
        assert_eq!(down(&mut m, vk, WIN_SHIFT), ToolKeyAction::Fire(tool));
        assert_eq!(up(&mut m, vk, WIN_SHIFT), ToolKeyAction::Swallow);
    }
}

#[test]
fn release_is_swallowed_even_after_modifiers_are_gone() {
    let mut m = ToolKeys::default();
    assert_eq!(down(&mut m, T, WIN_SHIFT), ToolKeyAction::Fire(Tool::Ocr));
    assert_eq!(up(&mut m, T, NONE), ToolKeyAction::Swallow);
}

#[test]
fn other_modifier_sets_pass() {
    let mut m = ToolKeys::default();
    let sets = [
        NONE,
        Mods { shift: false, ..WIN_SHIFT },
        Mods { win: false, ..WIN_SHIFT },
        Mods { ctrl: true, ..WIN_SHIFT },
        Mods { alt: true, ..WIN_SHIFT },
    ];
    for mods in sets {
        assert_eq!(down(&mut m, T, mods), ToolKeyAction::Pass);
        assert_eq!(up(&mut m, T, mods), ToolKeyAction::Pass);
    }
}

#[test]
fn other_keys_and_injected_events_pass() {
    let mut m = ToolKeys::default();
    assert_eq!(down(&mut m, 0x56, WIN_SHIFT), ToolKeyAction::Pass);
    assert_eq!(m.feed(T, false, true, WIN_SHIFT), ToolKeyAction::Pass);
    assert_eq!(up(&mut m, T, WIN_SHIFT), ToolKeyAction::Pass);
}

#[test]
fn lost_release_does_not_swallow_later_typing() {
    // Nhả phím không tới hook (ví dụ Win+L): lần gõ T thường sau đó phải đi thẳng, cả nhấn lẫn nhả.
    let mut m = ToolKeys::default();
    assert_eq!(down(&mut m, T, WIN_SHIFT), ToolKeyAction::Fire(Tool::Ocr));
    assert_eq!(down(&mut m, T, NONE), ToolKeyAction::Pass);
    assert_eq!(up(&mut m, T, NONE), ToolKeyAction::Pass);
}

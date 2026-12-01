use windypill_core::text_capture::{Deliver, KeyEvent, TextCapture, Verdict, VK_BACK, VK_PACKET};

const VK_A: u32 = 0x41;
const VK_SHIFT: u32 = 0x10;
const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_TAB: u32 = 0x09;
const VK_V: u32 = 0x56;
const VK_LEFT: u32 = 0x25;

fn phys(vk: u32, up: bool, ch: Option<char>) -> KeyEvent {
    KeyEvent { vk, up, injected: false, ctrl_or_alt: false, ch }
}

fn inj(vk: u32, up: bool, ch: Option<char>) -> KeyEvent {
    KeyEvent { vk, up, injected: true, ctrl_or_alt: false, ch }
}

fn pass() -> Verdict {
    Verdict { swallow: false, deliver: vec![], rehook: false }
}

fn swallow(deliver: Vec<Deliver>) -> Verdict {
    Verdict { swallow: true, deliver, rehook: false }
}

fn active() -> TextCapture {
    let mut t = TextCapture::default();
    t.set_active(true);
    t
}

#[test]
fn inactive_passes_everything() {
    let mut t = TextCapture::default();
    assert!(!t.active());
    assert_eq!(t.feed(phys(VK_A, false, Some('a'))), pass());
    assert_eq!(t.feed(inj(VK_BACK, false, Some('\u{8}'))), pass());
    assert_eq!(t.feed(inj(VK_PACKET, false, Some('â'))), pass());
}

#[test]
fn physical_character_goes_straight_to_the_field() {
    let mut t = active();
    assert_eq!(t.feed(phys(VK_A, false, Some('a'))), swallow(vec![Deliver::Char('a')]));
    assert_eq!(t.feed(phys(VK_A, true, None)), swallow(vec![]), "its key-up is swallowed too");
    // Telex "aa": cả hai phím vật lý tới ô, không ai biến đổi.
    assert_eq!(t.feed(phys(VK_A, false, Some('a'))), swallow(vec![Deliver::Char('a')]));
    assert_eq!(t.feed(phys(VK_A, true, None)), swallow(vec![]));
    // Shift + a (ToUnicodeEx đã cho 'A'): Shift đi qua, chữ hoa vào ô.
    assert_eq!(t.feed(phys(VK_SHIFT, false, None)), pass());
    assert_eq!(t.feed(phys(VK_A, false, Some('A'))), swallow(vec![Deliver::Char('A')]));
    assert_eq!(t.feed(phys(VK_SHIFT, true, None)), pass());
    assert_eq!(t.feed(phys(VK_A, true, None)), swallow(vec![]));
}

const BS: Deliver = Deliver::Key(VK_BACK);

/// Phím sửa (Backspace, Delete, mũi tên, Home/End, Enter, Esc) đi cùng một đường với ký tự đã bắt (post cho
/// island): gõ nhanh không bị đảo thứ tự (message post được lấy trước input).
#[test]
fn editing_keys_share_the_posted_stream() {
    let mut t = active();
    for (vk, ch) in [
        (VK_BACK, Some('\u{8}')),
        (0x2E, None), // Delete
        (VK_LEFT, None),
        (0x27, None), // Right
        (0x24, None), // Home
        (0x23, None), // End
        (VK_RETURN, Some('\r')),
        (VK_ESCAPE, Some('\u{1b}')),
        // Dashboard 1b: Tab đổi công cụ web, Up/Down đi qua kết quả.
        (VK_TAB, Some('\t')),
        (0x26, None), // Up
        (0x28, None), // Down
    ] {
        assert_eq!(t.feed(phys(vk, false, ch)), swallow(vec![Deliver::Key(vk)]), "{vk:#x}");
        assert_eq!(t.feed(phys(vk, true, None)), swallow(vec![]), "{vk:#x} up");
    }
    // Ctrl+Enter (mở thư mục chứa file) là phím tắt: đi đường thường, island đọc Ctrl khi nhận WM_KEYDOWN.
    let ctrl_enter = KeyEvent { vk: VK_RETURN, up: false, injected: false, ctrl_or_alt: true, ch: Some('\n') };
    assert_eq!(t.feed(ctrl_enter), pass());
    // Ctrl+mũi tên, Ctrl+Backspace: phím tắt, đi đường thường.
    let ctrl_left = KeyEvent { vk: VK_LEFT, up: false, injected: false, ctrl_or_alt: true, ch: None };
    assert_eq!(t.feed(ctrl_left), pass());
}

#[test]
fn fast_typing_keeps_order() {
    let mut t = active();
    let mut stream = Vec::new();
    for e in [
        phys(0x58, false, Some('x')),
        phys(VK_BACK, false, Some('\u{8}')),
        phys(0x58, true, None),
        phys(0x59, false, Some('y')),
        phys(VK_BACK, true, None),
        phys(0x59, true, None),
    ] {
        let v = t.feed(e);
        assert!(v.swallow, "every key of the burst goes through the posted stream");
        stream.extend(v.deliver);
    }
    assert_eq!(stream, vec![Deliver::Char('x'), BS, Deliver::Char('y')]);
}

#[test]
fn deactivate_returns_held_backspaces() {
    let mut t = active();
    t.feed(inj(VK_BACK, false, None));
    t.feed(inj(VK_BACK, true, None));
    assert_eq!(t.set_active(false), vec![BS], "an injected Backspace is never lost");
    t.set_active(true);
    assert_eq!(t.set_active(true), vec![]);
}

#[test]
fn shortcuts_pass() {
    let mut t = active();
    // Ctrl+V (dán), Alt+…: không dịch, đi đường thường.
    let ctrl_v = KeyEvent { vk: VK_V, up: false, injected: false, ctrl_or_alt: true, ch: Some('\u{16}') };
    assert_eq!(t.feed(ctrl_v), pass());
    assert_eq!(t.feed(phys(VK_V, true, None)), pass(), "up of a key we never swallowed");
}

#[test]
fn auto_repeat_then_one_up() {
    let mut t = active();
    for _ in 0..3 {
        assert_eq!(t.feed(phys(VK_A, false, Some('a'))), swallow(vec![Deliver::Char('a')]));
    }
    assert_eq!(t.feed(phys(VK_A, true, None)), swallow(vec![]));
    assert_eq!(t.feed(phys(VK_A, true, None)), pass(), "only one up per held key");
}

#[test]
fn other_injected_input_passes() {
    let mut t = active();
    // Trình quản lý mật khẩu gõ hộ (SendInput): đi đường thường.
    assert_eq!(t.feed(inj(VK_A, false, Some('a'))), pass());
    assert_eq!(t.feed(inj(VK_A, true, None)), pass());
    assert_eq!(t.feed(inj(VK_PACKET, false, Some('x'))), pass());
    assert_eq!(t.feed(inj(VK_PACKET, false, Some('â'))), pass(), "no pending backspace: not a rewrite");
}

/// Dự phòng: một hook khác (EVKey) vẫn đứng trước và viết lại chữ bằng Backspace + ký tự Unicode: bỏ cả cặp
/// (không xoá chữ đã gõ), xin cài lại hook để đứng đầu chuỗi.
#[test]
fn rewrite_by_a_hook_ahead_is_dropped() {
    let mut t = active();
    assert_eq!(t.feed(phys(VK_A, false, Some('a'))), swallow(vec![Deliver::Char('a')]));
    assert_eq!(t.feed(inj(VK_BACK, false, None)), swallow(vec![]));
    assert_eq!(t.feed(inj(VK_BACK, true, None)), swallow(vec![]));
    assert_eq!(t.feed(inj(VK_PACKET, false, Some('â'))), Verdict { swallow: true, deliver: vec![], rehook: true });
    assert_eq!(t.feed(inj(VK_PACKET, true, Some('â'))), swallow(vec![]));
    assert_eq!(t.feed(phys(VK_A, true, None)), swallow(vec![]));
    // Viết lại nhiều chữ ("toan" + s → "toán"): nhiều Backspace rồi nhiều ký tự.
    for _ in 0..2 {
        t.feed(inj(VK_BACK, false, None));
        t.feed(inj(VK_BACK, true, None));
    }
    assert!(t.feed(inj(VK_PACKET, false, Some('á'))).swallow);
    t.feed(inj(VK_PACKET, true, Some('á')));
    assert_eq!(t.feed(inj(VK_PACKET, false, Some('n'))), swallow(vec![]), "rest of the rewrite");
    assert_eq!(t.feed(inj(VK_PACKET, true, Some('n'))), swallow(vec![]));
    // Hết đợt viết lại: phím thật lại vào ô.
    assert_eq!(t.feed(phys(VK_A, false, Some('a'))), swallow(vec![Deliver::Char('a')]));
}

#[test]
fn injected_backspace_not_followed_by_rewrite_is_kept() {
    let mut t = active();
    assert_eq!(t.feed(inj(VK_BACK, false, None)), swallow(vec![]));
    assert_eq!(t.feed(inj(VK_BACK, true, None)), swallow(vec![]));
    // Tiếp theo là ký tự ASCII tiêm vào: Backspace được trả lại cho ô trước, rồi ký tự đi đường thường.
    assert_eq!(t.feed(inj(VK_A, false, Some('a'))), Verdict { swallow: false, deliver: vec![BS], rehook: false });
    t.feed(inj(VK_BACK, false, None));
    // Hoặc phím thật: Backspace trước, rồi chữ.
    assert_eq!(
        t.feed(phys(VK_A, false, Some('b'))),
        swallow(vec![BS, Deliver::Char('b')])
    );
}

#[test]
fn deactivate_resets() {
    let mut t = active();
    t.feed(phys(VK_A, false, Some('a')));
    t.feed(inj(VK_BACK, false, None));
    t.set_active(false);
    assert_eq!(t.feed(phys(VK_A, true, None)), pass());
    t.set_active(true);
    assert_eq!(t.feed(phys(VK_A, false, Some('z'))), swallow(vec![Deliver::Char('z')]), "no stale backspace");
}

use windypill_core::panel::text_field::{FieldEvent, FieldKind, TextField};
use windypill_core::panel::widgets::{Button, Row};
use windypill_core::panel::{EditKey, PanelInput, WidgetId};

fn type_str(f: &mut TextField, s: &str) {
    for c in s.chars() {
        f.apply(&PanelInput::Char(c));
    }
}

fn key(f: &mut TextField, k: EditKey) -> FieldEvent {
    f.apply(&PanelInput::Key(k))
}

#[test]
fn wpa_length_rule() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    type_str(&mut f, "1234567");
    assert!(!f.is_valid());
    type_str(&mut f, "8");
    assert!(f.is_valid());
    type_str(&mut f, &"x".repeat(55));
    assert_eq!(f.display(true).chars().count(), 63);
    assert!(f.is_valid());
    assert_eq!(f.apply(&PanelInput::Char('y')), FieldEvent::Ignored);
    assert_eq!(f.display(true).chars().count(), 63);
    assert_eq!(f.cursor(), 63);
}

#[test]
fn pin_digits_only() {
    let mut f = TextField::new(FieldKind::Pin);
    assert!(!f.is_valid());
    assert_eq!(f.apply(&PanelInput::Char('a')), FieldEvent::Ignored);
    assert_eq!(f.apply(&PanelInput::Char('1')), FieldEvent::Changed);
    type_str(&mut f, "234");
    assert_eq!(f.display(true), "1234");
    assert!(f.is_valid());
}

#[test]
fn pin_max_16_digits() {
    let mut f = TextField::new(FieldKind::Pin);
    type_str(&mut f, &"9".repeat(20));
    assert_eq!(f.display(true).len(), 16);
    let mut g = TextField::new(FieldKind::Pin);
    assert_eq!(g.apply(&PanelInput::Paste("12-34 ab56\r\n".into())), FieldEvent::Changed);
    assert_eq!(g.display(true), "123456");
}

#[test]
fn editing() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    type_str(&mut f, "abcd");
    assert_eq!(f.cursor(), 4);
    key(&mut f, EditKey::Left);
    key(&mut f, EditKey::Left);
    assert_eq!(key(&mut f, EditKey::Backspace), FieldEvent::Changed);
    assert_eq!(f.display(true), "acd");
    assert_eq!(f.cursor(), 1);
    assert_eq!(key(&mut f, EditKey::Delete), FieldEvent::Changed);
    assert_eq!(f.display(true), "ad");
    assert_eq!(f.cursor(), 1);
    key(&mut f, EditKey::Home);
    assert_eq!(f.cursor(), 0);
    assert_eq!(key(&mut f, EditKey::Backspace), FieldEvent::Ignored);
    key(&mut f, EditKey::End);
    assert_eq!(f.cursor(), 2);
    assert_eq!(key(&mut f, EditKey::Delete), FieldEvent::Ignored);
    key(&mut f, EditKey::Right);
    assert_eq!(f.cursor(), 2);
    // Gõ giữa chuỗi chèn tại con trỏ.
    key(&mut f, EditKey::Left);
    type_str(&mut f, "x");
    assert_eq!(f.display(true), "axd");
    assert_eq!(f.cursor(), 2);
}

#[test]
fn control_chars_ignored() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    assert_eq!(f.apply(&PanelInput::Char('\r')), FieldEvent::Ignored);
    assert_eq!(f.apply(&PanelInput::Char('\u{8}')), FieldEvent::Ignored);
    assert_eq!(f.apply(&PanelInput::Char('\t')), FieldEvent::Ignored);
    assert_eq!(f.display(true), "");
}

#[test]
fn paste_strips_newlines_and_truncates() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    f.apply(&PanelInput::Paste("pass\r\nword".into()));
    assert_eq!(f.display(true), "password");
    assert_eq!(f.cursor(), 8);
    let mut g = TextField::new(FieldKind::WpaPassword);
    g.apply(&PanelInput::Paste("z".repeat(100)));
    assert_eq!(g.display(true).chars().count(), 63);
    assert_eq!(g.cursor(), 63);
}

#[test]
fn masked_display() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    type_str(&mut f, "abc");
    assert_eq!(f.display(false), "•••");
    assert_eq!(f.display(true), "abc");
}

#[test]
fn enter_and_escape() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    type_str(&mut f, "short");
    assert_eq!(key(&mut f, EditKey::Enter), FieldEvent::Ignored);
    type_str(&mut f, "er!");
    assert_eq!(key(&mut f, EditKey::Enter), FieldEvent::Submit);
    assert_eq!(key(&mut f, EditKey::Escape), FieldEvent::Cancel);
}

#[test]
fn take_empties() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    type_str(&mut f, "password1");
    assert_eq!(f.take(), "password1");
    assert_eq!(f.display(true), "");
    assert_eq!(f.cursor(), 0);
    assert!(!f.is_valid());
}

#[test]
fn clear_empties() {
    let mut f = TextField::new(FieldKind::Pin);
    type_str(&mut f, "0000");
    f.clear();
    assert_eq!(f.display(true), "");
    assert_eq!(f.cursor(), 0);
}

#[test]
fn debug_hides_content() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    type_str(&mut f, "hunter2secret");
    let s = format!("{f:?}");
    assert!(!s.contains("hunter2"), "{s}");
    assert!(s.contains("WpaPassword"), "{s}");
    assert!(s.contains("len: 13"), "{s}");
}

#[test]
fn wpa_non_ascii_ignored() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    assert_eq!(f.apply(&PanelInput::Char('â')), FieldEvent::Ignored);
    assert_eq!(f.apply(&PanelInput::Char('é')), FieldEvent::Ignored);
    assert_eq!(f.apply(&PanelInput::Char(' ')), FieldEvent::Changed);
    assert_eq!(f.apply(&PanelInput::Char('~')), FieldEvent::Changed);
    f.apply(&PanelInput::Paste("mật khẩu".into()));
    assert_eq!(f.display(true), " ~mt khu");
}

#[test]
fn paste_mid_string_near_full() {
    let mut f = TextField::new(FieldKind::WpaPassword);
    f.apply(&PanelInput::Paste("a".repeat(60)));
    for _ in 0..30 {
        f.apply(&PanelInput::Key(EditKey::Left));
    }
    assert_eq!(f.cursor(), 30);
    assert_eq!(f.apply(&PanelInput::Paste("0123456789".into())), FieldEvent::Changed);
    assert_eq!(f.cursor(), 33);
    let want = format!("{}012{}", "a".repeat(30), "a".repeat(30));
    assert_eq!(f.display(true), want);
}

#[test]
fn row_input_debug_redacts_display() {
    let row = Row::Input {
        id: WidgetId(1),
        placeholder: "Mật khẩu".into(),
        display: "hunter2secret".into(),
        cursor: 3,
        reveal: WidgetId(2),
        submit: Button { id: WidgetId(3), label: "Nối".into(), enabled: true },
    };
    let s = format!("{row:?}");
    assert!(!s.contains("hunter2"), "{s}");
    assert!(s.contains("<redacted>"), "{s}");
    assert!(s.contains("Mật khẩu"), "{s}");
    let other = Row::Status { text: "Đang quét".into(), tone: windypill_core::panel::widgets::Tone::Busy };
    let s = format!("{other:?}");
    assert!(s.contains("Đang quét") && s.contains("Busy"), "{s}");
}

use windypill_core::usage::{Usage, MAX_ENTRIES};

#[test]
fn bump_and_count() {
    let mut u = Usage::new();
    assert_eq!(u.count("a"), 0);
    u.bump("a");
    u.bump("a");
    u.bump("b");
    assert_eq!((u.count("a"), u.count("b")), (2, 1));
}

#[test]
fn roundtrip_and_bad_lines() {
    let mut u = Usage::new();
    u.bump("Chrome");
    u.bump("Chrome");
    u.bump("Zalo");
    let text = u.serialize();
    assert_eq!(text, "2\tChrome\n1\tZalo\n");
    assert_eq!(Usage::parse(&text), u);
    let v = Usage::parse("x\tbad\n3\n\t\n5\tok\n");
    assert_eq!(v.len(), 1);
    assert_eq!(v.count("ok"), 5);
}

#[test]
fn ignores_keys_that_break_format() {
    let mut u = Usage::new();
    u.bump("");
    u.bump("a\tb");
    u.bump("a\nb");
    assert!(u.is_empty());
}

#[test]
fn caps_entries_dropping_least_used() {
    let mut u = Usage::new();
    for i in 0..MAX_ENTRIES {
        u.bump(&format!("k{i:04}"));
        u.bump(&format!("k{i:04}"));
    }
    u.bump("new");
    assert_eq!(u.len(), MAX_ENTRIES);
    assert_eq!(u.count("new"), 1);
}

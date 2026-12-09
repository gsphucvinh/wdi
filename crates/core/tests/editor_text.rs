use windypill_core::editor_text::*;
use windypill_core::module::TextCase;

#[test]
fn line_endings_normalise_both_ways() {
    assert_eq!(to_lf("a\r\nb\rc\nd"), "a\nb\nc\nd");
    assert_eq!(to_crlf("a\r\nb\rc\nd"), "a\r\nb\r\nc\r\nd");
}

#[test]
fn recase_keeps_richedit_line_breaks() {
    assert_eq!(recase("xin chào\rviệt nam", TextCase::Sentence), "Xin chào\rViệt nam");
    assert_eq!(recase("đã 🙂 ok", TextCase::Upper), "ĐÃ 🙂 OK");
}

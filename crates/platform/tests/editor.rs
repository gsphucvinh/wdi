use windypill_core::module::TextCase;
use windypill_platform::editor;

#[test]
#[ignore = "tạo cửa sổ thật"]
fn editor_replaces_content_recases_selection_and_undoes() {
    assert!(editor::show("Image to text", "xin chào\nviệt nam"));
    assert!(editor::is_open());
    assert_eq!(editor::text().as_deref(), Some("xin chào\r\nviệt nam"));
    editor::select(0, 3);
    editor::apply(TextCase::Upper);
    assert_eq!(editor::text().as_deref(), Some("XIN chào\r\nviệt nam"));
    editor::undo();
    assert_eq!(editor::text().as_deref(), Some("xin chào\r\nviệt nam"));
    editor::select(0, 0);
    editor::apply(TextCase::Upper);
    assert_eq!(editor::text().as_deref(), Some("XIN CHÀO\r\nVIỆT NAM"));
    // Đổi cả bài không thêm dòng trống; hoàn tác một lần là về.
    editor::undo();
    assert_eq!(editor::text().as_deref(), Some("xin chào\r\nviệt nam"));
    // Chọn tất cả (0..-1) rồi đổi kiểu cũng không thêm dòng trống.
    editor::select(0, usize::MAX);
    editor::apply(TextCase::Upper);
    assert_eq!(editor::text().as_deref(), Some("XIN CHÀO\r\nVIỆT NAM"));
    // Ký tự ngoài BMP: vị trí tính theo đơn vị UTF-16.
    assert!(editor::show("Text Transform", "🙂 ab\ncd"));
    editor::select(3, 5);
    editor::apply(TextCase::Upper);
    assert_eq!(editor::text().as_deref(), Some("🙂 AB\r\ncd"));
    // Kết quả mới thay hẳn, undo không kéo lại bản cũ.
    assert!(editor::show("Text Transform", "mới"));
    editor::undo();
    assert_eq!(editor::text().as_deref(), Some("mới"));
    editor::close();
    assert!(!editor::is_open() && editor::text().is_none());
}

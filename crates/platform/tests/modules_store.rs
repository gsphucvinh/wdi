//! Lưu module / footer ở registry: mỗi test dùng khoá con riêng dưới `HKCU\Software\WindyPill\Test…`, xoá sau test.

use windows::core::{w, HSTRING};
use windows::Win32::System::Registry::{RegDeleteKeyW, RegDeleteTreeW, HKEY_CURRENT_USER};
use windypill_core::module::{ModuleLayout, ModuleLevel, BATTERY, TIMER, VOLUME, WIFI};
use windypill_platform::settings::{load_footer_from, load_modules_from, save_footer_to, save_modules_to};

/// Xoá khoá con khi ra khỏi phạm vi (kể cả khi test panic).
struct TempKey(String);

impl TempKey {
    fn new(name: &str) -> Self {
        let k = TempKey(format!("Software\\WindyPill\\Test\\{name}_{}", std::process::id()));
        k.delete();
        k
    }
    fn delete(&self) {
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(self.0.as_str()));
        }
    }
}

impl Drop for TempKey {
    fn drop(&mut self) {
        self.delete();
        // Khoá cha `Test` chỉ bị xoá khi đã rỗng (test khác còn chạy thì lỗi, bỏ qua).
        unsafe {
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, w!("Software\\WindyPill\\Test"));
        }
    }
}

#[test]
fn save_then_load_roundtrip() {
    let key = TempKey::new("modules_roundtrip");
    let mut layout = ModuleLayout::default_core();
    assert!(layout.move_left(VOLUME));
    layout.unpin(BATTERY);
    save_modules_to(&key.0, &layout).unwrap();
    let back = load_modules_from(&key.0);
    assert_eq!(back, layout);
    assert_eq!(back.level(BATTERY), ModuleLevel::Hidden);
    assert_eq!(back.to_store().1, layout.to_store().1);
}

#[test]
fn missing_key_gives_default() {
    let key = TempKey::new("modules_missing");
    assert_eq!(load_modules_from(&key.0), ModuleLayout::default_core());
    let order = load_modules_from(&key.0).pinned();
    assert_eq!(order.first(), Some(&WIFI));
    assert_eq!(order.last(), Some(&windypill_core::module::AUDIO_IN));
}

#[test]
fn footer_default_true_and_roundtrip() {
    let key = TempKey::new("footer");
    assert!(load_footer_from(&key.0), "missing value: footer on");
    save_footer_to(&key.0, false).unwrap();
    assert!(!load_footer_from(&key.0));
    save_footer_to(&key.0, true).unwrap();
    assert!(load_footer_from(&key.0));
}

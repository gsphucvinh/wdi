//! Đọc/ghi `Appearance` ở `HKCU\Software\WindyPill` (DWORD `AutoHide`, `Color`, `Opacity`,
//! `PillWidth`, `PillHeight`, `LineThickness`, `LineWidth`). Chuyển đổi và kẹp nằm ở core.

use windows::core::{w, PCWSTR};
use windypill_core::appearance::Appearance;
use windypill_core::log;

use crate::state_store::{read_dword, write_dwords};

const AUTO_HIDE: PCWSTR = w!("AutoHide");
const COLOR: PCWSTR = w!("Color");
const OPACITY: PCWSTR = w!("Opacity");
const PILL_WIDTH: PCWSTR = w!("PillWidth");
const PILL_HEIGHT: PCWSTR = w!("PillHeight");
const LINE_THICKNESS: PCWSTR = w!("LineThickness");
const LINE_WIDTH: PCWSTR = w!("LineWidth");

/// Đọc một lần; giá trị thiếu dùng mặc định, giá trị lạ bị kẹp. Không ghi gì.
pub fn load_appearance() -> Appearance {
    Appearance::from_registry(
        read_dword(AUTO_HIDE),
        read_dword(COLOR),
        read_dword(OPACITY),
        read_dword(PILL_WIDTH),
        read_dword(PILL_HEIGHT),
        read_dword(LINE_THICKNESS),
        read_dword(LINE_WIDTH),
    )
}

/// Ghi (đã kẹp) rồi flush. Lỗi được log và trả về.
pub fn save_appearance(a: &Appearance) -> Result<(), String> {
    let d = a.to_registry();
    let result = write_dwords(&[
        (AUTO_HIDE, d.auto_hide),
        (COLOR, d.color),
        (OPACITY, d.opacity_pct),
        (PILL_WIDTH, d.pill_width),
        (PILL_HEIGHT, d.pill_height),
        (LINE_THICKNESS, d.line_thickness),
        (LINE_WIDTH, d.line_width),
    ]);
    if let Err(e) = &result {
        log::line(&format!("save_appearance_failed {e}"));
    }
    result
}

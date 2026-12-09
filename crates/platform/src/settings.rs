//! Đọc/ghi `Appearance` ở `HKCU\Software\WindyPill` (DWORD `AutoHide`, `Color`, `Opacity`,
//! `PillWidth`, `PillHeight`, `LineThickness`, `LineWidth`). Chuyển đổi và kẹp nằm ở core.
//! Module dashboard ở `HKCU\Software\WindyPill\Modules` (DWORD mỗi module, `Order` REG_SZ) và footer ở
//! `HKCU\Software\WindyPill` (DWORD `Footer`, mặc định 1). Bản `_from` / `_to` nhận khoá con dưới HKCU (cho test).

use windypill_core::module::ToolBoard;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegFlushKey, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
    REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};
use windypill_core::appearance::Appearance;
use windypill_core::module::{ModuleLayout, CORE};
use windypill_core::panel::dashboard::{parse_page_order, serialize_page_order, PageKind, UiPrefs};
use windypill_core::log;

use crate::state_store::{read_dword, write_dwords};

const AUTO_HIDE: PCWSTR = w!("AutoHide");
const COLOR: PCWSTR = w!("Color");
const OPACITY: PCWSTR = w!("Opacity");
const BRIGHTNESS: PCWSTR = w!("Brightness");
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
        read_dword(BRIGHTNESS),
    )
}

/// Ghi (đã kẹp) rồi flush. Lỗi được log và trả về.
pub fn save_appearance(a: &Appearance) -> Result<(), String> {
    let d = a.to_registry();
    let result = write_dwords(&[
        (AUTO_HIDE, d.auto_hide),
        (COLOR, d.color),
        (OPACITY, d.opacity_pct),
        (BRIGHTNESS, d.brightness_pct),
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

const MODULES_KEY: &str = "Software\\WindyPill\\Modules";
const ROOT_KEY: &str = "Software\\WindyPill";
const ORDER: &str = "Order";
const FOOTER: &str = "Footer";

/// Một giá trị ghi vào khoá con.
pub(crate) enum RegValue {
    Dword(u32),
    Str(String),
}

fn read_dword_at(subkey: &str, name: &str) -> Option<u32> {
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    (r == ERROR_SUCCESS).then_some(value)
}

fn read_string_at(subkey: &str, name: &str) -> Option<String> {
    let (key, name) = (HSTRING::from(subkey), HSTRING::from(name));
    let mut size = 0u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &key, &name, RRF_RT_REG_SZ, None, None, Some(&mut size)) };
    if r != ERROR_SUCCESS || size == 0 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
    };
    if r != ERROR_SUCCESS {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

/// Ghi các giá trị theo thứ tự rồi flush; dừng ở giá trị đầu tiên ghi lỗi.
pub(crate) fn write_values_at(subkey: &str, values: &[(&str, RegValue)]) -> Result<(), String> {
    unsafe {
        let mut key = HKEY::default();
        let r = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if r != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyExW HKCU\\{subkey} error {}", r.0));
        }
        let mut result = Ok(());
        for (name, v) in values {
            let name_w = HSTRING::from(*name);
            let r = match v {
                RegValue::Dword(d) => RegSetValueExW(key, &name_w, None, REG_DWORD, Some(&d.to_le_bytes())),
                RegValue::Str(s) => {
                    let bytes: Vec<u8> = s.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect();
                    RegSetValueExW(key, &name_w, None, REG_SZ, Some(&bytes))
                }
            };
            if r != ERROR_SUCCESS {
                result = Err(format!("RegSetValueExW {name} error {}", r.0));
                break;
            }
        }
        if result.is_ok() {
            let r = RegFlushKey(key);
            if r != ERROR_SUCCESS {
                result = Err(format!("RegFlushKey error {}", r.0));
            }
        }
        let _ = RegCloseKey(key);
        result
    }
}

/// Thứ tự và mức module (thiếu khoá → năm module lõi Ghim theo thứ tự mặc định). Không ghi gì.
pub fn load_modules() -> ModuleLayout {
    load_modules_from(MODULES_KEY)
}

/// Như `load_modules`, đọc ở khoá con `subkey` dưới HKCU.
pub fn load_modules_from(subkey: &str) -> ModuleLayout {
    let values: Vec<(String, u32)> =
        CORE.iter().filter_map(|id| read_dword_at(subkey, id.0).map(|v| (id.0.to_owned(), v))).collect();
    let order = read_string_at(subkey, ORDER);
    ModuleLayout::from_store(&values, order.as_deref(), &CORE)
}

/// Ghi mức mỗi module và `Order` rồi flush. Lỗi được log và trả về.
pub fn save_modules(layout: &ModuleLayout) -> Result<(), String> {
    save_modules_to(MODULES_KEY, layout)
}

/// Như `save_modules`, ghi vào khoá con `subkey` dưới HKCU.
pub fn save_modules_to(subkey: &str, layout: &ModuleLayout) -> Result<(), String> {
    let (values, order) = layout.to_store();
    let mut all: Vec<(&str, RegValue)> = values.iter().map(|(k, v)| (k.as_str(), RegValue::Dword(*v))).collect();
    all.push((ORDER, RegValue::Str(order)));
    let result = write_values_at(subkey, &all);
    if let Err(e) = &result {
        log::line(&format!("save_modules_failed {e}"));
    }
    result
}

/// Footer bật? Thiếu giá trị → bật.
pub fn load_footer() -> bool {
    load_footer_from(ROOT_KEY)
}

/// Như `load_footer`, đọc ở khoá con `subkey` dưới HKCU.
pub fn load_footer_from(subkey: &str) -> bool {
    read_dword_at(subkey, FOOTER).is_none_or(|v| v != 0)
}

/// Ghi `Footer` (0/1) rồi flush. Lỗi được log và trả về.
pub fn save_footer(on: bool) -> Result<(), String> {
    save_footer_to(ROOT_KEY, on)
}

/// Như `save_footer`, ghi vào khoá con `subkey` dưới HKCU.
pub fn save_footer_to(subkey: &str, on: bool) -> Result<(), String> {
    let result = write_values_at(subkey, &[(FOOTER, RegValue::Dword(on as u32))]);
    if let Err(e) = &result {
        log::line(&format!("save_footer_failed {e}"));
    }
    result
}

const SHUTDOWN: &str = "Shutdown";

/// Lịch tắt máy đã hẹn: (lúc đặt, lúc tắt — giây Unix, mã phiên đăng nhập lúc đặt). `None` = không có.
pub fn load_shutdown() -> Option<(u64, u64, u64)> {
    let text = read_string_at(ROOT_KEY, SHUTDOWN)?;
    let mut parts = text.split(',').map(|p| p.parse::<u64>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// Ghi (`Some`) hoặc xoá (`None`, chuỗi rỗng) lịch tắt máy. Lỗi chỉ log: lịch thật do Windows giữ.
pub fn save_shutdown(plan: Option<(u64, u64, u64)>) {
    let text = plan.map_or_else(String::new, |(set_at, at, logon)| format!("{set_at},{at},{logon}"));
    if let Err(e) = write_values_at(ROOT_KEY, &[(SHUTDOWN, RegValue::Str(text))]) {
        log::line(&format!("save_shutdown_failed {e}"));
    }
}

const TOOL_BOARD: &str = "ToolBoard";
/// Chuỗi cụm của bản trước, chỉ đọc khi chưa có `ToolBoard`.
const TOOL_GROUPS: &str = "ToolGroups";

/// Lưới Tiện ích đã lưu (thiếu → rỗng, model tự xếp theo danh sách ô ghim).
pub fn load_board() -> ToolBoard {
    if let Some(s) = read_string_at(ROOT_KEY, TOOL_BOARD) {
        return ToolBoard::parse(&s);
    }
    read_string_at(ROOT_KEY, TOOL_GROUPS).map(|s| ToolBoard::parse_legacy(&s)).unwrap_or_default()
}

/// Ghi lưới Tiện ích rồi flush. Lỗi được log và trả về.
pub fn save_board(b: &ToolBoard) -> Result<(), String> {
    let result = write_values_at(ROOT_KEY, &[(TOOL_BOARD, RegValue::Str(b.serialize()))]);
    if let Err(e) = &result {
        log::line(&format!("save_board_failed {e}"));
    }
    result
}

const CLOCK_DATE: &str = "ClockDate";
const PAGE_ORDER: &str = "PageOrder";

/// Tuỳ chọn hiện ngày cạnh giờ và thứ tự trang. Thiếu giá trị → mặc định. Không ghi gì.
pub fn load_prefs() -> UiPrefs {
    load_prefs_from(ROOT_KEY)
}

/// Như `load_prefs`, đọc ở khoá con `subkey` dưới HKCU.
pub fn load_prefs_from(subkey: &str) -> UiPrefs {
    let order = read_string_at(subkey, PAGE_ORDER).map(|s| parse_page_order(&s)).unwrap_or_else(|| PageKind::DEFAULT_ORDER.to_vec());
    UiPrefs { clock_date: read_dword_at(subkey, CLOCK_DATE).is_some_and(|v| v != 0), page_order: order }
}

/// Ghi `ClockDate` (0/1) và `PageOrder` rồi flush. Lỗi được log và trả về.
pub fn save_prefs(p: &UiPrefs) -> Result<(), String> {
    save_prefs_to(ROOT_KEY, p)
}

/// Như `save_prefs`, ghi vào khoá con `subkey` dưới HKCU.
pub fn save_prefs_to(subkey: &str, p: &UiPrefs) -> Result<(), String> {
    let result = write_values_at(
        subkey,
        &[(CLOCK_DATE, RegValue::Dword(p.clock_date as u32)), (PAGE_ORDER, RegValue::Str(serialize_page_order(&p.page_order)))],
    );
    if let Err(e) = &result {
        log::line(&format!("save_prefs_failed {e}"));
    }
    result
}
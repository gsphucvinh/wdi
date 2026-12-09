//! Trích chữ: Tesseract chạy trong tiến trình con `windypill.exe --ocr` (ảnh xám vào stdin, chữ UTF-8 ra stdout)
//! rồi thoát, nên DLL và mô hình không bao giờ nằm trong tiến trình chính. Ảnh và chữ không ghi đĩa, không log.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use windows::core::{s, HSTRING, PCSTR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};
use windypill_core::log;
use windypill_core::screen_tools::{clean_text, decode_request, encode_request, Gray};

/// Cờ dòng lệnh của tiến trình con.
pub const CHILD_ARG: &str = "--ocr";
const FILES: [&str; 4] = ["tesseract50.dll", "leptonica-1.82.0.dll", "vie.traineddata", "eng.traineddata"];
const TIMEOUT: Duration = Duration::from_secs(15);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// `PSM_SINGLE_BLOCK`.
const PAGE_SEG_BLOCK: c_int = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OcrError {
    Missing,
    Failed,
    Timeout,
}

/// Thư mục `ocr` cạnh exe.
fn ocr_dir() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("ocr"))
}

fn complete(dir: &Path) -> bool {
    FILES.iter().all(|f| dir.join(f).is_file())
}

/// Đủ file OCR cạnh exe.
pub fn available() -> bool {
    ocr_dir().is_some_and(|d| complete(&d))
}

/// Đọc chữ trong ảnh bằng tiến trình con; `Ok(None)` khi không thấy chữ. Chặn: gọi ở luồng phụ.
pub fn recognize(img: &Gray) -> Result<Option<String>, OcrError> {
    let exe = std::env::current_exe().map_err(|_| OcrError::Failed)?;
    let dir = ocr_dir().ok_or(OcrError::Missing)?;
    recognize_in(&exe, &dir, img)
}

pub fn recognize_in(exe: &Path, dir: &Path, img: &Gray) -> Result<Option<String>, OcrError> {
    if !complete(dir) {
        return Err(OcrError::Missing);
    }
    let mut child = Command::new(exe)
        .arg(CHILD_ARG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| {
            log::line(&format!("ocr_spawn_failed {e}"));
            OcrError::Failed
        })?;
    let (Some(mut stdin), Some(mut stdout)) = (child.stdin.take(), child.stdout.take()) else { return Err(OcrError::Failed) };
    // Ghi và đọc ở luồng riêng: pipe đầy không được làm treo hạn chờ.
    let request = encode_request(img);
    std::thread::spawn(move || {
        let _ = stdin.write_all(&request);
    });
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let ok = stdout.read_to_end(&mut out).is_ok();
        let _ = tx.send(ok.then_some(out));
    });
    let output = match rx.recv_timeout(TIMEOUT) {
        Ok(o) => o,
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            log::line("ocr_timeout");
            return Err(OcrError::Timeout);
        }
    };
    let status = child.wait().map_err(|_| OcrError::Failed)?;
    match output {
        Some(bytes) if status.success() => Ok(clean_text(&String::from_utf8_lossy(&bytes))),
        _ => {
            log::line(&format!("ocr_child_failed {:?}", status.code()));
            Err(OcrError::Failed)
        }
    }
}

/// Thân của tiến trình con; trả mã thoát.
pub fn run_child() -> i32 {
    let mut input = Vec::new();
    if std::io::stdin().read_to_end(&mut input).is_err() {
        return 2;
    }
    let (Some(img), Some(dir)) = (decode_request(&input), ocr_dir()) else { return 3 };
    match engine(&dir, &img) {
        Ok(text) => match std::io::stdout().write_all(text.as_bytes()).and_then(|()| std::io::stdout().flush()) {
            Ok(()) => 0,
            Err(_) => 4,
        },
        Err(code) => code,
    }
}

type Handle = *mut c_void;

/// Chạy Tesseract trong tiến trình hiện tại (đổi thư mục làm việc sang `dir`): chỉ tiến trình con và test gọi.
/// Lỗi trả mã thoát.
pub fn engine(dir: &Path, img: &Gray) -> Result<String, i32> {
    if img.px.len() as u64 != u64::from(img.w) * u64::from(img.h) {
        return Err(3);
    }
    let dir = std::path::absolute(dir).map_err(|_| 5)?;
    // Tesseract nhận đường dẫn kiểu `char*`: đứng trong thư mục rồi truyền "." để đường dẫn có chữ Việt vẫn chạy.
    std::env::set_current_dir(&dir).map_err(|_| 5)?;
    unsafe {
        let path = HSTRING::from(dir.join(FILES[0]).as_path());
        let lib = LoadLibraryExW(&path, None, LOAD_WITH_ALTERED_SEARCH_PATH).map_err(|_| 6)?;
        let sym = |name: PCSTR| GetProcAddress(lib, name).ok_or(7);
        macro_rules! api {
            ($name:literal, $ty:ty) => {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(sym(s!($name))?)
            };
        }
        let create = api!("TessBaseAPICreate", unsafe extern "C" fn() -> Handle);
        let init = api!("TessBaseAPIInit3", unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int);
        let seg = api!("TessBaseAPISetPageSegMode", unsafe extern "C" fn(Handle, c_int));
        let set_image = api!("TessBaseAPISetImage", unsafe extern "C" fn(Handle, *const u8, c_int, c_int, c_int, c_int));
        let resolution = api!("TessBaseAPISetSourceResolution", unsafe extern "C" fn(Handle, c_int));
        let get_text = api!("TessBaseAPIGetUTF8Text", unsafe extern "C" fn(Handle) -> *mut c_char);
        let delete_text = api!("TessDeleteText", unsafe extern "C" fn(*const c_char));
        let end = api!("TessBaseAPIEnd", unsafe extern "C" fn(Handle));
        let delete = api!("TessBaseAPIDelete", unsafe extern "C" fn(Handle));

        let api = create();
        if api.is_null() {
            return Err(8);
        }
        let result = if init(api, c".".as_ptr(), c"vie+eng".as_ptr()) != 0 {
            Err(9)
        } else {
            seg(api, PAGE_SEG_BLOCK);
            set_image(api, img.px.as_ptr(), img.w as c_int, img.h as c_int, 1, img.w as c_int);
            // Ảnh đã phóng đôi từ màn hình 96 DPI.
            resolution(api, 192);
            let text = get_text(api);
            if text.is_null() {
                Err(10)
            } else {
                let out = CStr::from_ptr(text).to_string_lossy().into_owned();
                delete_text(text);
                Ok(out)
            }
        };
        end(api);
        delete(api);
        result
    }
}

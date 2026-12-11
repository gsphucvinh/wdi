//! Chỉnh ảnh chạy ở tiến trình con (đóng cửa sổ là trả hết RAM):
//! `--edit clipboard`, `--edit file <đường dẫn>`, `--pick` (in các file đã chọn, mỗi dòng một file).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use windows::core::{w, HSTRING};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, MessageBoxW, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND};
use windypill_core::image_edit::{clip_stem, Picture};
use windypill_platform::image_io;
use windypill_render::image_window::{self, Hooks};

use crate::log::log_line;

const EDIT_ARG: &str = "--edit";
const PICK_ARG: &str = "--pick";

fn spawn(command: &mut Command) -> Option<Child> {
    match command.spawn() {
        Ok(child) => {
            // Tiến trình con được đưa cửa sổ của nó lên trước.
            let _ = unsafe { AllowSetForegroundWindow(child.id()) };
            Some(child)
        }
        Err(e) => {
            log_line(&format!("image_child_failed kind={:?}", e.kind()));
            None
        }
    }
}

fn this_exe(arg: &str) -> Option<Command> {
    let mut command = Command::new(std::env::current_exe().ok()?);
    command.arg(arg);
    Some(command)
}

/// Mở cửa sổ chỉnh: file này, hoặc (`None`) ảnh đang copy.
pub fn open(file: Option<&str>) {
    let Some(mut command) = this_exe(EDIT_ARG) else { return };
    match file {
        Some(path) => command.args(["file", path]),
        None => command.arg("clipboard"),
    };
    drop(spawn(&mut command));
}

/// Mở hộp chọn file; đọc kết quả bằng `picked` (chặn tới khi người dùng đóng hộp).
pub fn start_pick() -> Option<Child> {
    spawn(this_exe(PICK_ARG)?.stdout(Stdio::piped()))
}

pub fn picked(child: Child) -> Vec<String> {
    let Ok(out) = child.wait_with_output() else { return Vec::new() };
    String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.is_empty()).map(str::to_owned).collect()
}

/// Nếu tiến trình này là con của Chỉnh ảnh thì làm việc của nó và trả mã thoát.
pub fn run_child() -> Option<i32> {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let mode = args.first()?.as_str();
    if mode != EDIT_ARG && mode != PICK_ARG {
        return None;
    }
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if mode == PICK_ARG {
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        for path in image_io::pick_images() {
            let _ = writeln!(out, "{path}");
        }
        return Some(0);
    }
    let source = match (args.get(1).map(String::as_str), args.get(2)) {
        (Some("file"), Some(path)) => Some(PathBuf::from(path)),
        (Some("clipboard"), _) => None,
        _ => return Some(2),
    };
    Some(match edit(source) {
        Ok(()) => 0,
        Err(why) => {
            unsafe {
                MessageBoxW(None, &HSTRING::from(why), w!("Chỉnh ảnh"), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND);
            }
            1
        }
    })
}

fn edit(source: Option<PathBuf>) -> Result<(), String> {
    let (title, picture) = match &source {
        Some(path) => {
            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
            (format!("{name} - Chỉnh ảnh"), image_io::load_file(path)?)
        }
        None => ("Ảnh đã copy - Chỉnh ảnh".to_owned(), image_io::load_clipboard().ok_or("Clipboard không còn ảnh")?),
    };
    let hooks = Hooks {
        copy: Box::new(image_io::copy),
        save: Box::new(move |picture| save(picture, source.as_deref())),
        pick: Box::new(|| image_io::pick_images().first().map(|path| image_io::load_file(Path::new(path)))),
        paste: Box::new(image_io::load_clipboard),
    };
    image_window::run(&title, picture, hooks).map_err(|e| windypill_platform::plain_error("Không mở được cửa sổ", &e))
}

fn save(picture: &Picture, source: Option<&Path>) -> Result<String, String> {
    let saved = match source {
        Some(path) => image_io::save_beside(picture, path)?,
        None => {
            let folder = image_io::pictures_folder().ok_or("Không tìm thấy thư mục Pictures")?;
            let t = unsafe { GetLocalTime() };
            let stem = clip_stem((t.wYear, t.wMonth, t.wDay), (t.wHour, t.wMinute, t.wSecond));
            image_io::save_into(picture, &folder, &stem)?
        }
    };
    Ok(saved.to_string_lossy().into_owned())
}

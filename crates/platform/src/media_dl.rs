//! Tải video / âm thanh bằng yt-dlp ở tiến trình con. yt-dlp do người dùng tự đặt vào `tools\` cạnh exe: app không
//! tự tải gì. Chỉ chạy khi người dùng bấm; không timer, không luồng khi nghỉ. Một lượt tải cùng lúc.

use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windypill_core::log;
use windypill_core::panel::mediadl::{is_url, parse_percent};

use crate::worker::post_to;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Tin từ luồng đọc tiến độ gửi về cửa sổ island.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DlEvent {
    Progress(u8),
    Finished { ok: bool, cancelled: bool, path: Option<String> },
}

static RUNNING: AtomicBool = AtomicBool::new(false);
static CANCELLED: AtomicBool = AtomicBool::new(false);
/// Pid của yt-dlp đang chạy (0 = không có).
static PID: AtomicU32 = AtomicU32::new(0);

/// Thư mục `tools` cạnh exe.
pub fn tools_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("tools"))).unwrap_or_else(|| PathBuf::from("tools"))
}

pub fn ytdlp_path() -> Option<PathBuf> {
    let p = tools_dir().join("yt-dlp.exe");
    p.is_file().then_some(p)
}

/// `Downloads\WindyPill`.
pub fn out_folder() -> Option<PathBuf> {
    crate::downloads::folder().map(|d| d.join("WindyPill"))
}

pub fn is_running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Tham số của yt-dlp: link đứng sau `--` nên không bao giờ bị đọc thành tuỳ chọn, và không qua shell.
fn args(url: &str, audio: bool, dir: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = ["--no-playlist", "--newline", "--no-colors", "--no-mtime", "--windows-filenames"].map(OsString::from).into();
    a.extend(["-o", "%(title).150B [%(id)s].%(ext)s", "-P"].map(OsString::from));
    a.push(dir.as_os_str().to_owned());
    // Dòng cuối là đường dẫn file đã lưu; `--no-quiet` giữ dòng tiến độ (`--print` tự bật `--quiet`).
    a.extend(["--print", "after_move:filepath", "--no-quiet"].map(OsString::from));
    if audio {
        // Không cần ffmpeg: lấy luồng âm thanh m4a có sẵn.
        a.extend(["-f", "ba[ext=m4a]/ba/b"].map(OsString::from));
    }
    a.push("--".into());
    a.push(url.into());
    a
}

/// Bắt đầu tải `url`; tiến độ và kết quả về `hwnd` với `tag` dạng `DlEvent`. Lỗi: chữ ngắn cho người dùng.
pub fn start(hwnd: isize, tag: u32, url: &str, audio: bool) -> Result<(), &'static str> {
    if !is_url(url) {
        return Err("Link không hợp lệ");
    }
    let exe = ytdlp_path().ok_or("Thiếu yt-dlp.exe")?;
    let dir = out_folder().ok_or("Không tìm thấy thư mục Tải xuống")?;
    std::fs::create_dir_all(&dir).map_err(|_| "Không tạo được thư mục lưu")?;
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Đang tải một link khác");
    }
    CANCELLED.store(false, Ordering::SeqCst);
    let spawned = Command::new(&exe)
        .args(args(url, audio, &dir))
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            RUNNING.store(false, Ordering::SeqCst);
            log::line(&format!("mediadl_spawn_failed {e}"));
            return Err("Không chạy được yt-dlp");
        }
    };
    PID.store(child.id(), Ordering::SeqCst);
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        PID.store(0, Ordering::SeqCst);
        RUNNING.store(false, Ordering::SeqCst);
        return Err("Không chạy được yt-dlp");
    };
    let spawned = std::thread::Builder::new().name("windypill-mediadl".to_owned()).spawn(move || {
        let (mut last, mut saved) = (None, None);
        let mut reader = BufReader::new(stdout);
        let mut buf = Vec::new();
        // `read_until` + lossy: byte lạ không làm luồng dừng đọc (pipe đầy sẽ treo yt-dlp).
        while matches!(reader.read_until(b'\n', &mut buf), Ok(n) if n > 0) {
            let line = String::from_utf8_lossy(&buf).trim().to_owned();
            buf.clear();
            if let Some(p) = parse_percent(&line) {
                if last != Some(p) {
                    last = Some(p);
                    post_to(hwnd, tag, DlEvent::Progress(p));
                }
            } else if !line.starts_with('[') && Path::new(&line).is_absolute() {
                saved = Some(line);
            }
        }
        let ok = child.wait().is_ok_and(|s| s.success());
        let cancelled = CANCELLED.swap(false, Ordering::SeqCst);
        PID.store(0, Ordering::SeqCst);
        RUNNING.store(false, Ordering::SeqCst);
        let path = saved.filter(|p| Path::new(p).is_file());
        post_to(hwnd, tag, DlEvent::Finished { ok: ok && !cancelled, cancelled, path });
    });
    if spawned.is_err() {
        kill_tree(PID.swap(0, Ordering::SeqCst));
        RUNNING.store(false, Ordering::SeqCst);
        return Err("Không chạy được yt-dlp");
    }
    Ok(())
}

/// Dừng lượt tải đang chạy (kèm ffmpeg con nếu có). Luồng đọc sẽ báo `Finished { cancelled: true }`.
pub fn cancel() {
    let pid = PID.load(Ordering::SeqCst);
    if pid != 0 {
        CANCELLED.store(true, Ordering::SeqCst);
        kill_tree(pid);
    }
}

fn kill_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    let _ = Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(CREATE_NO_WINDOW).status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_comes_last_after_a_double_dash_and_is_one_argument() {
        let a = args("https://a.com/v?x=1&y=2", false, Path::new("C:\\d"));
        let n = a.len();
        assert_eq!(a[n - 2], "--");
        assert_eq!(a[n - 1], "https://a.com/v?x=1&y=2");
        assert!(a.iter().any(|x| x == "--no-playlist"));
        assert!(!a.iter().any(|x| x == "-f"), "video uses yt-dlp's own choice");
    }

    #[test]
    fn audio_asks_for_an_audio_only_stream() {
        let a = args("https://a.com/v", true, Path::new("C:\\d"));
        let at = a.iter().position(|x| x == "-f").expect("format flag");
        assert_eq!(a[at + 1], "ba[ext=m4a]/ba/b");
    }

    #[test]
    fn a_bad_link_is_refused_before_anything_runs() {
        assert_eq!(start(1, 1, "--exec calc", false), Err("Link không hợp lệ"));
        assert!(!is_running());
    }
}

//! Đọc transcript của Claude Code (`~/.claude/projects/**/*.jsonl`) và theo dõi khi nó được ghi thêm.
//! Chặn (đọc nhiều file): chỉ gọi ở luồng phụ. Chỉ giữ con số trong bộ nhớ; mức trần học được lưu ở
//! `%LOCALAPPDATA%\WindyPill\ai-limits.txt`.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::{
    ReadDirectoryChangesW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
use windows::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windypill_core::ai::{AiSnapshot, Alert};
use windypill_core::claude_context::{estimate, project_dir_name, Context, ContextFile};
use windypill_core::claude_usage::{parse_cached, Calibration, Collector, Reading, WINDOW_DAYS};

/// Sâu nhất: dự án / phiên / subagents / file.
const MAX_DEPTH: u8 = 4;
const DAY: u64 = 86_400;
/// Lần đầu chưa biết mức trần: đọc xa hơn để tìm các lần từng bị chặn.
const LEARN_DAYS: u64 = 30;
/// Log đổi liên tục khi Claude đang trả lời: gom lại rồi mới đọc.
const SETTLE: Duration = Duration::from_secs(5);

/// Thư mục cấu hình Claude Code của người dùng.
fn config_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".claude")))
}

fn root() -> Option<PathBuf> {
    Some(config_dir()?.join("projects"))
}
/// File `.jsonl` sửa từ `since` trở đi.
fn recent_logs(dir: &Path, since: SystemTime, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        let path = e.path();
        if kind.is_dir() && depth > 1 {
            recent_logs(&path, since, depth - 1, out);
        } else if kind.is_file() && path.extension().is_some_and(|x| x == "jsonl") {
            // Hỏi thẳng file: ngày trong mục thư mục của file đang được ghi có thể còn cũ.
            if std::fs::metadata(&path).and_then(|m| m.modified()).is_ok_and(|t| t >= since) {
                out.push(path);
            }
        }
    }
}

/// Giữ giữa các lần đọc: mỗi file chỉ đọc phần mới ghi thêm.
#[derive(Default)]
struct Reader {
    collector: Collector,
    offsets: HashMap<PathBuf, u64>,
    known: Calibration,
    started: bool,
}

impl Reader {
    fn read_new(&mut self, dir: &Path, since: SystemTime) {
        let mut files = Vec::new();
        recent_logs(dir, since, MAX_DEPTH, &mut files);
        let mut line = Vec::new();
        for path in files {
            let Ok(mut file) = File::open(&path) else { continue };
            let len = file.metadata().map_or(0, |m| m.len());
            let mut done = self.offsets.get(&path).copied().unwrap_or(0);
            if len < done {
                done = 0;
            }
            if len == done || file.seek(SeekFrom::Start(done)).is_err() {
                continue;
            }
            let mut reader = BufReader::new(file);
            loop {
                line.clear();
                match reader.read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    // Dòng cuối đang ghi dở: để lần sau đọc lại cả dòng.
                    Ok(_) if line.last() != Some(&b'\n') => break,
                    Ok(n) => {
                        done += n as u64;
                        self.collector.add_line(&String::from_utf8_lossy(&line));
                    }
                }
            }
            self.offsets.insert(path, done);
        }
    }

    /// `readings`: phần trăm thật vừa biết (Claude Code lưu, hoặc người dùng gõ).
    fn refresh(&mut self, dir: &Path, store: Option<&Path>, readings: &[Reading], typed: Typed, now: u64, offset: i64) -> AiSnapshot {
        if !self.started {
            self.known = store.and_then(|p| std::fs::read_to_string(p).ok()).map(|s| Calibration::parse(&s)).unwrap_or_default();
        }
        let days = if !self.started && self.known.caps.is_empty() { LEARN_DAYS } else { WINDOW_DAYS + 1 };
        let keep = now.saturating_sub((WINDOW_DAYS + 1) * DAY);
        self.read_new(dir, UNIX_EPOCH + Duration::from_secs(now.saturating_sub(days * DAY)));
        self.started = true;
        let before = self.known.clone();
        self.known.merge(&self.collector.learned());
        if let Some(r) = readings.iter().find(|r| r.kind == "seven_day") {
            self.known.week_anchor = Some(r.resets_at);
        }
        let mut all: Vec<Reading> = readings.to_vec();
        let current = |kind: &str, resets_at: u64, pct: u32| Reading { kind: kind.to_owned(), resets_at, at: now, pct };
        if let (Some(pct), Some((_, end))) = (typed.0, self.collector.five_hour_window(now)) {
            all.push(current("five_hour", end, pct));
        }
        if let (Some(pct), Some((_, end))) = (typed.1, self.known.week_window(now)) {
            all.push(current("seven_day", end, pct));
        }
        let caps: Vec<_> = all.iter().filter_map(|r| self.collector.cap_from(r)).collect();
        self.known.merge(&caps);
        if self.known != before {
            if let Some(p) = store {
                let _ = p.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(p, self.known.serialize());
            }
        }
        self.collector.prune(keep);
        self.collector.snapshot(now, offset, &self.known)
    }
}

/// Phần trăm người dùng gõ: (cửa sổ 5 giờ, tuần).
pub type Typed = (Option<u32>, Option<u32>);

static READER: Mutex<Option<Reader>> = Mutex::new(None);

/// Lệch giờ máy so với UTC (giây, làm tròn 15 phút).
fn utc_offset() -> i64 {
    let (l, u) = unsafe { (GetLocalTime(), GetSystemTime()) };
    let secs = |h: u16, m: u16| i64::from(h) * 3600 + i64::from(m) * 60;
    let mut d = secs(l.wHour, l.wMinute) - secs(u.wHour, u.wMinute);
    if l.wDay != u.wDay {
        // Hai ngày lệch nhau đúng một: ngày máy sớm hơn hay muộn hơn UTC theo dấu của hiệu giờ.
        d += if d < 0 { 86_400 } else { -86_400 };
    }
    (d + if d < 0 { -450 } else { 450 }) / 900 * 900
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Phần trăm thật Claude Code lưu (bản dòng lệnh cập nhật nó; có thể rất cũ, khi đó chỉ còn giờ reset tuần dùng được).
fn cached_readings() -> Vec<Reading> {
    let file = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(|d| PathBuf::from(d).join(".claude.json"))
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".claude.json")));
    file.and_then(|p| std::fs::read_to_string(p).ok()).map(|s| parse_cached(&s)).unwrap_or_default()
}

fn read(typed: Typed) -> Option<AiSnapshot> {
    let dir = root().filter(|d| d.is_dir())?;
    let store = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("WindyPill").join("ai-limits.txt"));
    let readings = cached_readings();
    let mut slot = READER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    Some(slot.get_or_insert_with(Reader::default).refresh(&dir, store.as_deref(), &readings, typed, now_secs(), utc_offset()))
}

/// Số liệu hiện tại; `None` khi máy không có thư mục dữ liệu Claude Code.
pub fn snapshot() -> Option<AiSnapshot> {
    read((None, None))
}

/// Hiệu chỉnh theo phần trăm người dùng đang thấy ở mục Usage của Claude, rồi đọc lại.
pub fn calibrate(five_hour: Option<u32>, week: Option<u32>) -> Option<AiSnapshot> {
    read((five_hour, week))
}

/// Chờ log đổi rồi báo cảnh báo hạn mức qua `report` (chỉ khi nó khác lần trước). Không timer lúc nghỉ: luồng ngủ
/// trên sự kiện của thư mục, chỉ hẹn giờ khi đang có cảnh báo (để gỡ lúc cửa sổ reset). Chưa đọc gì cho tới khi
/// Claude ghi lần đầu.
pub fn watch(report: impl Fn(Option<Alert>) + Send + 'static) {
    let Some(dir) = root().filter(|d| d.is_dir()) else { return };
    let spawned = std::thread::Builder::new().name("ai-watch".to_owned()).spawn(move || watch_loop(&dir, report));
    if spawned.is_err() {
        windypill_core::log::line("ai_watch_failed");
    }
}

fn watch_loop(dir: &Path, report: impl Fn(Option<Alert>)) {
    const SHARE_ALL: u32 = 1 | 2 | 4;
    let opened = std::fs::OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY.0)
        .share_mode(SHARE_ALL)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED).0)
        .open(dir);
    let Ok(handle) = opened else { return };
    let Ok(event) = (unsafe { CreateEventW(None, false, false, None) }) else { return };
    let directory = HANDLE(handle.as_raw_handle());
    // Căn 4 byte theo yêu cầu của ReadDirectoryChangesW; nội dung không cần đọc.
    let mut buffer = vec![0u32; 4096];
    let mut overlapped = OVERLAPPED { hEvent: event, ..Default::default() };
    let mut pending = false;
    let mut shown: Option<Alert> = None;
    loop {
        if !pending {
            let filter = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
            let asked = unsafe {
                ReadDirectoryChangesW(directory, buffer.as_mut_ptr().cast(), (buffer.len() * 4) as u32, true, filter, None, Some(&mut overlapped), None)
            };
            if asked.is_err() {
                break;
            }
            pending = true;
        }
        let wait = shown.map_or(INFINITE, |a| (a.until.saturating_sub(now_secs()) + 1).saturating_mul(1000).min(u64::from(u32::MAX - 1)) as u32);
        match unsafe { WaitForSingleObject(event, wait) } {
            WAIT_OBJECT_0 => {
                let mut bytes = 0;
                if unsafe { GetOverlappedResult(directory, &overlapped, &mut bytes, false) }.is_err() {
                    break;
                }
                pending = false;
                std::thread::sleep(SETTLE);
                let alert = snapshot().and_then(|s| s.alert());
                if alert != shown {
                    shown = alert;
                    report(shown);
                }
            }
            WAIT_TIMEOUT => {
                if shown.is_some_and(|a| a.until <= now_secs()) {
                    shown = None;
                    report(None);
                }
            }
            _ => break,
        }
    }
    unsafe {
        let _ = CloseHandle(event);
    }
}
/// File nạp đầu phiên, bỏ qua nếu không có. File quá lớn (không phải file hướng dẫn thật) cũng bỏ.
fn add_file(out: &mut Context, label: String, path: PathBuf) {
    let path_text = path.to_string_lossy().into_owned();
    if out.files.iter().any(|f| f.path.eq_ignore_ascii_case(&path_text)) {
        return;
    }
    if !std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= 2 * 1024 * 1024) {
        return;
    }
    let Ok(bytes) = std::fs::read(&path) else { return };
    let (tokens, lines) = estimate(&String::from_utf8_lossy(&bytes));
    out.files.push(ContextFile { label, path: path_text, tokens, lines });
}

/// Số mục con của `dir` thoả `keep`.
fn count(dir: &Path, keep: impl Fn(&Path) -> bool) -> usize {
    std::fs::read_dir(dir).map_or(0, |d| d.flatten().filter(|e| keep(&e.path())).count())
}

fn context_in(config: Option<&Path>, project: &str) -> Context {
    let mut out = Context { project: project.to_owned(), ..Context::default() };
    let dir = Path::new(project);
    if let Some(c) = config {
        add_file(&mut out, "CLAUDE.md (toàn cục)".to_owned(), c.join("CLAUDE.md"));
    }
    // Claude Code nạp cả CLAUDE.md của các thư mục cha, ngoài cùng trước.
    let parents: Vec<&Path> = dir.ancestors().skip(1).collect();
    for p in parents.into_iter().rev() {
        let name = p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
        add_file(&mut out, format!("CLAUDE.md ({name})"), p.join("CLAUDE.md"));
    }
    add_file(&mut out, "CLAUDE.md (dự án)".to_owned(), dir.join("CLAUDE.md"));
    add_file(&mut out, ".claude/CLAUDE.md".to_owned(), dir.join(".claude").join("CLAUDE.md"));
    add_file(&mut out, "CLAUDE.local.md".to_owned(), dir.join("CLAUDE.local.md"));
    if let Some(c) = config {
        let memory = c.join("projects").join(project_dir_name(project)).join("memory").join("MEMORY.md");
        add_file(&mut out, "MEMORY.md (bộ nhớ)".to_owned(), memory);
    }
    let markdown = |p: &Path| p.extension().is_some_and(|x| x == "md");
    for base in config.map(Path::to_path_buf).into_iter().chain([dir.join(".claude")]) {
        out.agents += count(&base.join("agents"), markdown);
        out.skills += count(&base.join("skills"), |p| p.join("SKILL.md").is_file());
        out.commands += count(&base.join("commands"), markdown);
    }
    out.mcp = dir.join(".mcp.json").is_file();
    out
}

/// Cấu trúc context của dự án ở `project`. Chặn (đọc đĩa): chỉ gọi ở luồng phụ.
pub fn context(project: &str) -> Context {
    context_in(config_dir().as_deref(), project)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_instruction_files_memory_and_extensions() {
        let base = std::env::temp_dir().join(format!("windypill-ctx-{}", std::process::id()));
        let (config, project) = (base.join("config"), base.join("work").join("app"));
        let write = |p: PathBuf, text: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let text = project.to_string_lossy().into_owned();
        write(config.join("CLAUDE.md"), "12345678");
        write(base.join("work").join("CLAUDE.md"), "a\nb\n");
        write(project.join("CLAUDE.md"), "x");
        write(config.join("projects").join(project_dir_name(&text)).join("memory").join("MEMORY.md"), "m");
        write(project.join(".claude").join("agents").join("a.md"), "");
        write(config.join("skills").join("s").join("SKILL.md"), "");
        write(project.join(".mcp.json"), "{}");
        let c = context_in(Some(&config), &text);
        std::fs::remove_dir_all(&base).unwrap();
        let labels: Vec<&str> = c.files.iter().map(|f| f.label.as_str()).collect();
        assert_eq!(labels, ["CLAUDE.md (toàn cục)", "CLAUDE.md (work)", "CLAUDE.md (dự án)", "MEMORY.md (bộ nhớ)"]);
        assert_eq!((c.files[0].tokens, c.files[1].lines), (2, 2));
        assert_eq!((c.agents, c.skills, c.commands, c.mcp), (1, 1, 0, true));
    }
}
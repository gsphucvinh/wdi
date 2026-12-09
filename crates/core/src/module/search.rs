//! Tìm kiếm đa năng của ô tìm trang App: gom kết quả theo nhóm Cửa sổ · App · Cài đặt · Lệnh · File · Web.
//! Phần đọc dữ liệu (cửa sổ, app đã cài, chỉ mục Windows Search) nằm ở tầng platform; ở đây chỉ xếp hạng và cắt.

use super::core_modules::{fold, rank, Cmd, CommandSpec};
use crate::usage::Usage;

/// Một trang Settings tìm được: tên, từ khoá tiếng Việt (và tiếng Anh) cách dấu phẩy, URI `ms-settings:`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingPage {
    pub title: &'static str,
    pub keywords: &'static str,
    pub uri: &'static str,
}

const fn page(title: &'static str, keywords: &'static str, uri: &'static str) -> SettingPage {
    SettingPage { title, keywords, uri }
}

/// Các trang Settings hay dùng.
pub const SETTINGS: &[SettingPage] = &[
    page("Màn hình", "độ phân giải, độ sáng, display, đêm, night light, tỉ lệ, scale", "ms-settings:display"),
    page("Cập nhật Windows", "update, windows update, bản cập nhật", "ms-settings:windowsupdate"),
    page("Bluetooth", "thiết bị, tai nghe, ghép nối, devices", "ms-settings:bluetooth"),
    page("Wi-Fi", "mạng không dây, wireless, wlan, mạng", "ms-settings:network-wifi"),
    page("Mạng và Internet", "network, ethernet, mạng dây, trạng thái mạng", "ms-settings:network-status"),
    page("Âm thanh", "loa, âm lượng, sound, audio, tai nghe", "ms-settings:sound"),
    page("Pin", "battery, tiết kiệm pin, battery saver", "ms-settings:batterysaver"),
    page("Nguồn và ngủ", "power, sleep, ngủ, tắt màn hình", "ms-settings:powersleep"),
    page("Ứng dụng", "apps, gỡ cài đặt, uninstall, phần mềm", "ms-settings:appsfeatures"),
    page("Ứng dụng mặc định", "default apps, trình duyệt mặc định, mở bằng", "ms-settings:defaultapps"),
    page("Khởi động", "startup, mở cùng windows, chạy khi khởi động", "ms-settings:startupapps"),
    page("Thông báo", "notifications, tập trung, focus assist", "ms-settings:notifications"),
    page("Chuột", "mouse, con trỏ, cuộn, pointer", "ms-settings:mousetouchpad"),
    page("Bàn di chuột", "touchpad, cảm ứng, cử chỉ", "ms-settings:devices-touchpad"),
    page("Bàn phím", "keyboard, gõ phím, typing", "ms-settings:typing"),
    page("Ngôn ngữ", "language, bộ gõ, tiếng việt, input", "ms-settings:regionlanguage"),
    page("Ngày giờ", "date, time, múi giờ, timezone, đồng hồ", "ms-settings:dateandtime"),
    page("Vùng", "region, định dạng, quốc gia", "ms-settings:regionformatting"),
    page("Hình nền", "background, wallpaper, ảnh nền", "ms-settings:personalization-background"),
    page("Màu sắc", "colors, chế độ tối, dark mode, màu nhấn", "ms-settings:colors"),
    page("Màn hình khoá", "lock screen, khoá màn hình", "ms-settings:lockscreen"),
    page("Chủ đề", "themes, giao diện, con trỏ", "ms-settings:themes"),
    page("Phông chữ", "fonts, font chữ", "ms-settings:fonts"),
    page("Taskbar", "thanh tác vụ, khay hệ thống, thanh công cụ", "ms-settings:taskbar"),
    page("Start", "menu start, bắt đầu", "ms-settings:personalization-start"),
    page("Lưu trữ", "storage, ổ đĩa, dung lượng, dọn dẹp", "ms-settings:storagesense"),
    page("Riêng tư", "privacy, quyền riêng tư, quyền", "ms-settings:privacy"),
    page("Vị trí", "location, định vị, gps", "ms-settings:privacy-location"),
    page("Camera", "webcam, máy ảnh, quyền camera", "ms-settings:privacy-webcam"),
    page("Micro", "microphone, mic, ghi âm", "ms-settings:privacy-microphone"),
    page("Tài khoản", "account, người dùng, thông tin của bạn", "ms-settings:yourinfo"),
    page("Đăng nhập", "sign-in, mật khẩu, mã pin, windows hello, vân tay", "ms-settings:signinoptions"),
    page("Email và tài khoản", "email, mail, tài khoản", "ms-settings:emailandaccounts"),
    page("Hotspot", "điểm phát sóng, chia sẻ mạng, phát wifi", "ms-settings:network-mobilehotspot"),
    page("VPN", "mạng riêng ảo", "ms-settings:network-vpn"),
    page("Proxy", "máy chủ proxy", "ms-settings:network-proxy"),
    page("Chế độ máy bay", "airplane mode, máy bay", "ms-settings:network-airplanemode"),
    page("Máy in", "printer, máy quét, scanner, in", "ms-settings:printers"),
    page("Thiết bị", "devices, usb, thiết bị đã kết nối", "ms-settings:connecteddevices"),
    page("Tự động phát", "autoplay, usb", "ms-settings:autoplay"),
    page("Đa nhiệm", "multitasking, chia màn hình, snap, desktop ảo, alt tab", "ms-settings:multitasking"),
    page("Clipboard", "bộ nhớ tạm, lịch sử sao chép, dán", "ms-settings:clipboard"),
    page("Trò chơi", "gaming, game bar, game mode", "ms-settings:gaming-gamebar"),
    page("Trợ năng", "accessibility, dễ truy cập, kính lúp, chữ to", "ms-settings:easeofaccess-display"),
    page("Bảo mật Windows", "security, diệt virus, defender, tường lửa", "ms-settings:windowsdefender"),
    page("Khôi phục", "recovery, cài lại, reset, đặt lại máy", "ms-settings:recovery"),
    page("Kích hoạt", "activation, bản quyền, key", "ms-settings:activation"),
    page("Giới thiệu máy", "about, thông tin máy, tên máy, cấu hình, ram", "ms-settings:about"),
];

/// App đã cài (mục trong `shell:AppsFolder`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: String,
    /// Parsing name trong `shell:AppsFolder` (mở bằng `shell:AppsFolder\<launch>`).
    pub launch: String,
}

/// Một kết quả từ chỉ mục Windows Search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHit {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebEngine {
    Google,
    YouTube,
}

impl WebEngine {
    fn label(self) -> &'static str {
        match self {
            WebEngine::Google => "Google",
            WebEngine::YouTube => "YouTube",
        }
    }
}

/// Mã hoá phần trăm UTF-8 (giữ nguyên ký tự không dành riêng `A-Z a-z 0-9 - . _ ~`).
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// URL tìm trên web (chỉ mở khi người dùng chọn; WindyPill không tự gọi mạng).
pub fn web_url(e: WebEngine, q: &str) -> String {
    let base = match e {
        WebEngine::Google => "https://www.google.com/search?q=",
        WebEngine::YouTube => "https://www.youtube.com/results?search_query=",
    };
    format!("{base}{}", percent_encode(q))
}

/// Đuôi tên miền được nhận là địa chỉ web (danh sách hẹp để tên file như `a.txt`, `readme.md` không bị nhầm).
const DOMAIN_ENDS: &[&str] =
    &["com", "vn", "net", "org", "io", "dev", "ai", "app", "co", "jp", "edu", "gov", "info", "me", "xyz", "uk", "de", "fr", "cn", "kr"];

/// URL để mở nếu cả chuỗi gõ là một địa chỉ web (`github.com/x`, `localhost:3000`, `https://…`).
pub fn as_url(query: &str) -> Option<String> {
    let q = query.trim();
    if q.is_empty() || q.contains(char::is_whitespace) {
        return None;
    }
    if crate::panel::bookmarks::is_web(q) {
        return Some(q.to_owned());
    }
    let host = q.split(['/', '?', '#']).next()?;
    let (name, port) = match host.split_once(':') {
        Some((n, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => (n, true),
        Some(_) => return None,
        None => (host, false),
    };
    if port && name.eq_ignore_ascii_case("localhost") {
        return Some(format!("http://{q}"));
    }
    let labels: Vec<&str> = name.split('.').collect();
    let plain = |l: &&str| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let end = labels.last()?.to_ascii_lowercase();
    (labels.len() >= 2 && labels.iter().all(plain) && DOMAIN_ENDS.contains(&end.as_str())).then(|| format!("https://{q}"))
}

/// Nhóm kết quả, theo thứ tự hiển thị.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// Kết quả phép tính, đứng đầu.
    Calc,
    Windows,
    Apps,
    /// Dấu trang khớp chữ gõ (dashboard chèn vào).
    Bookmarks,
    /// Chữ gõ là địa chỉ web.
    Address,
    Settings,
    Commands,
    Files,
    Web,
}

/// Việc làm khi chọn một hàng.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// HWND cửa sổ đang mở.
    Window(isize),
    /// Parsing name trong `shell:AppsFolder`.
    App(String),
    /// URI `ms-settings:`.
    Setting(&'static str),
    Command(Cmd),
    File { path: String, is_dir: bool },
    /// Mở `search-ms:` trong Explorer (Windows Search tắt / lỗi).
    FilesFallback,
    Web(WebEngine),
    /// Kết quả phép tính: chọn thì copy.
    Calc(String),
    /// Địa chỉ web mở thẳng.
    Url(String),
    /// Hàng `Đang tìm…` của nhóm File: không chọn được, ↑/↓ bỏ qua.
    Pending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchItem {
    pub target: Target,
    pub title: String,
    pub secondary: String,
}

impl SearchItem {
    /// Hàng chọn được (Enter / bấm / ↑↓ dừng lại).
    pub fn selectable(&self) -> bool {
        self.target != Target::Pending
    }
}

/// Trạng thái truy vấn file ở luồng phụ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileState {
    Pending,
    Done(Vec<FileHit>),
    Failed,
}

/// Bí danh (chữ đã `fold`) → mảnh tên (đã `fold`) của app/cửa sổ muốn tìm. Một bí danh có thể ứng nhiều app.
const ALIASES: &[(&str, &str)] = &[
    ("vscode", "visualstudiocode"),
    ("vsc", "visualstudiocode"),
    ("code", "visualstudiocode"),
    ("vs", "visualstudio"),
    ("ps", "powershell"),
    ("ps", "photoshop"),
    ("pwsh", "powershell"),
    ("cmd", "commandprompt"),
    ("terminal", "windowsterminal"),
    ("ppt", "powerpoint"),
    ("pp", "powerpoint"),
    ("xl", "excel"),
    ("ai", "illustrator"),
    ("pr", "premiere"),
    ("ae", "aftereffects"),
    ("calc", "calculator"),
    ("ff", "firefox"),
    ("dc", "discord"),
    ("explorer", "fileexplorer"),
    ("controlpanel", "controlpanel"),
    ("maytinh", "calculator"),
    ("ghichu", "notepad"),
    ("ghichu", "stickynotes"),
    ("trinhduyet", "chrome"),
    ("trinhduyet", "edge"),
    ("trinhduyet", "firefox"),
    ("bangtinh", "excel"),
];

/// Chữ cái đầu mỗi từ của `title` (đã `fold`): "Visual Studio Code" → "vsc".
fn initials(title: &str) -> String {
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|w| fold(w).chars().next())
        .collect()
}

/// Sửa tối đa một ký tự (thêm/bớt/đổi) giữa hai chuỗi.
fn within_one_edit(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    // Hai chữ liền kề đảo chỗ ("chorme") tính một lỗi.
    if a.len() == b.len() {
        let diff: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
        if diff.len() == 2 && diff[1] == diff[0] + 1 && a[diff[0]] == b[diff[1]] && a[diff[1]] == b[diff[0]] {
            return true;
        }
    }
    let (mut i, mut j, mut edits) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        edits += 1;
        if edits > 1 {
            return false;
        }
        match a.len().cmp(&b.len()) {
            std::cmp::Ordering::Greater => i += 1,
            std::cmp::Ordering::Less => j += 1,
            std::cmp::Ordering::Equal => {
                i += 1;
                j += 1;
            }
        }
    }
    edits + (a.len() - i) + (b.len() - j) <= 1
}

fn is_subsequence(q: &str, t: &str) -> bool {
    let mut it = t.chars();
    q.chars().all(|c| it.any(|x| x == c))
}

/// Hạng khớp thông minh: hạng gốc (0 đầu tên, 1 chứa, 2 chữ phụ) rồi bí danh (0), chữ cái đầu và nhiều từ
/// sai thứ tự (1), gõ thiếu/nhầm một chữ (3), các chữ rải rác theo thứ tự (4). `fuzzy` tắt hai hạng cuối.
fn smart_rank(raw: &str, q: &str, title: &str, secondary: &str, fuzzy: bool) -> Option<u8> {
    if let Some(r) = rank(q, title, secondary) {
        return Some(r);
    }
    let t = fold(title);
    if ALIASES.iter().any(|(a, target)| *a == q && t.contains(target)) {
        return Some(0);
    }
    if q.chars().count() >= 2 && initials(title).starts_with(q) {
        return Some(1);
    }
    // Nhiều từ, thứ tự bất kỳ: mỗi từ gõ là đầu hoặc một phần của tên.
    let words: Vec<String> = raw.split_whitespace().map(fold).filter(|w| !w.is_empty()).collect();
    if words.len() > 1 && words.iter().all(|w| t.contains(w.as_str())) {
        return Some(1);
    }
    if !fuzzy {
        return None;
    }
    let n = q.chars().count();
    if n >= 4 {
        let title_words: Vec<String> = title.split(|c: char| !c.is_alphanumeric()).map(fold).collect();
        let near = |w: &String| {
            (n.saturating_sub(1)..=n + 1).any(|len| {
                let head: String = w.chars().take(len).collect();
                head.chars().count() == len && within_one_edit(q, &head)
            })
        };
        if title_words.iter().any(near) || near(&t) {
            return Some(3);
        }
    }
    if n >= 3 && is_subsequence(q, &t) {
        return Some(4);
    }
    None
}

/// Xếp các mục khớp theo hạng (ổn định: cùng hạng giữ thứ tự nguồn) rồi cắt `cap`.
fn ranked<T>(
    raw: &str,
    q: &str,
    src: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> (String, String),
    cap: usize,
    fuzzy: bool,
    used: impl Fn(&T) -> u32,
) -> Vec<(T, u8)> {
    let mut hits: Vec<(T, u8)> = src
        .into_iter()
        .filter_map(|x| {
            let (t, s) = key(&x);
            smart_rank(raw, q, &t, &s, fuzzy).map(|r| (x, r))
        })
        .collect();
    // Cùng hạng: mục hay dùng hơn đứng trước (sắp ổn định: hoà thì giữ thứ tự nguồn).
    hits.sort_by_key(|(x, r)| (*r, std::cmp::Reverse(used(x))));
    hits.truncate(cap);
    hits
}

/// Kết quả tìm kiếm theo nhóm (thứ tự `Group`), mỗi nhóm cắt 5/5/3/3/5/1. Nhóm rỗng bị bỏ, trừ Web luôn có
/// một hàng. Chuỗi tìm rỗng sau `fold` → không có nhóm nào (trang App hiện lại dải icon).
///
/// `windows`: (HWND, tiêu đề cửa sổ, tên app). Kết quả file do Windows Search trả về đã khớp theo chỉ mục nên
/// không bị lọc lại, chỉ xếp hạng theo tên (mục không khớp tên đứng sau).
pub fn build_results(
    query: &str,
    windows: &[(isize, String, String)],
    apps: &[InstalledApp],
    commands: &[CommandSpec],
    files: &FileState,
    engine: WebEngine,
) -> Vec<(Group, Vec<SearchItem>)> {
    build_results_with_usage(query, windows, apps, commands, files, engine, &Usage::new())
}

/// Như `build_results`; cùng hạng khớp thì app / cửa sổ (theo tên app) đã dùng nhiều lần hơn xếp trước.
/// Khoá đếm: parsing name của app đã cài; tên app cho cửa sổ.
pub fn build_results_with_usage(
    query: &str,
    windows: &[(isize, String, String)],
    apps: &[InstalledApp],
    commands: &[CommandSpec],
    files: &FileState,
    engine: WebEngine,
    usage: &Usage,
) -> Vec<(Group, Vec<SearchItem>)> {
    let q = fold(query);
    if q.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(Group, Vec<SearchItem>)> = Vec::with_capacity(6);
    let mut push = |g: Group, items: Vec<SearchItem>| {
        if !items.is_empty() {
            out.push((g, items));
        }
    };

    if let Some(n) = crate::calc::evaluate(query) {
        push(
            Group::Calc,
            vec![SearchItem { target: Target::Calc(n.clone()), title: format!("= {n}"), secondary: "Enter để copy".to_owned() }],
        );
    }
    push(
        Group::Windows,
        ranked(query, &q, windows, |w| (w.1.clone(), w.2.clone()), 5, true, |w| usage.count(&w.2))
            .into_iter()
            .map(|(w, _)| SearchItem { target: Target::Window(w.0), title: w.1.clone(), secondary: w.2.clone() })
            .collect(),
    );
    push(
        Group::Apps,
        ranked(query, &q, apps, |a| (a.name.clone(), String::new()), 5, true, |a| usage.count(&a.launch))
            .into_iter()
            .map(|(a, _)| SearchItem {
                target: Target::App(a.launch.clone()),
                title: a.name.clone(),
                secondary: String::new(),
            })
            .collect(),
    );
    if let Some(url) = as_url(query) {
        push(
            Group::Address,
            vec![SearchItem { title: format!("Mở {}", query.trim()), secondary: String::new(), target: Target::Url(url) }],
        );
    }
    push(
        Group::Settings,
        ranked(query, &q, SETTINGS, |p| (p.title.to_owned(), p.keywords.to_owned()), 3, false, |_| 0)
            .into_iter()
            .map(|(p, _)| SearchItem {
                target: Target::Setting(p.uri),
                title: p.title.to_owned(),
                secondary: String::new(),
            })
            .collect(),
    );
    push(
        Group::Commands,
        ranked(query, &q, commands, |c| (c.title.clone(), format!("{}, {}", c.module_title, c.keywords)), 3, false, |_| 0)
            .into_iter()
            .map(|(c, _)| SearchItem {
                target: Target::Command(c.cmd),
                title: c.title.clone(),
                secondary: c.module_title.to_owned(),
            })
            .collect(),
    );
    let file_items = match files {
        FileState::Pending => vec![SearchItem {
            target: Target::Pending,
            title: "Đang tìm…".to_owned(),
            secondary: String::new(),
        }],
        FileState::Failed => vec![SearchItem {
            target: Target::FilesFallback,
            title: "Tìm file trong Explorer".to_owned(),
            secondary: String::new(),
        }],
        FileState::Done(hits) => {
            let mut hits: Vec<&FileHit> = hits.iter().collect();
            hits.sort_by_key(|h| rank(&q, &h.name, "").unwrap_or(u8::MAX));
            hits.into_iter()
                .take(5)
                .map(|h| SearchItem {
                    target: Target::File { path: h.path.clone(), is_dir: h.is_dir },
                    title: h.name.clone(),
                    secondary: h.path.clone(),
                })
                .collect()
        }
    };
    push(Group::Files, file_items);
    let text = query.trim();
    push(
        Group::Web,
        vec![SearchItem {
            target: Target::Web(engine),
            title: format!("Tìm trên {}: {text}", engine.label()),
            secondary: String::new(),
        }],
    );
    out
}

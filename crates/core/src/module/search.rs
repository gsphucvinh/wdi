//! Tìm kiếm đa năng của ô tìm trang App: gom kết quả theo nhóm Cửa sổ · App · Cài đặt · Lệnh · File · Web.
//! Phần đọc dữ liệu (cửa sổ, app đã cài, chỉ mục Windows Search) nằm ở tầng platform; ở đây chỉ xếp hạng và cắt.

use super::core_modules::{fold, rank, Cmd, CommandSpec};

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

/// Nhóm kết quả, theo thứ tự hiển thị.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Windows,
    Apps,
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

/// Xếp các mục khớp theo hạng (ổn định: cùng hạng giữ thứ tự nguồn) rồi cắt `cap`.
fn ranked<T>(
    q: &str,
    src: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> (String, String),
    cap: usize,
) -> Vec<(T, u8)> {
    let mut hits: Vec<(T, u8)> = src
        .into_iter()
        .filter_map(|x| {
            let (t, s) = key(&x);
            rank(q, &t, &s).map(|r| (x, r))
        })
        .collect();
    hits.sort_by_key(|(_, r)| *r);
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

    push(
        Group::Windows,
        ranked(&q, windows, |w| (w.1.clone(), w.2.clone()), 5)
            .into_iter()
            .map(|(w, _)| SearchItem { target: Target::Window(w.0), title: w.1.clone(), secondary: w.2.clone() })
            .collect(),
    );
    push(
        Group::Apps,
        ranked(&q, apps, |a| (a.name.clone(), String::new()), 5)
            .into_iter()
            .map(|(a, _)| SearchItem {
                target: Target::App(a.launch.clone()),
                title: a.name.clone(),
                secondary: String::new(),
            })
            .collect(),
    );
    push(
        Group::Settings,
        ranked(&q, SETTINGS, |p| (p.title.to_owned(), p.keywords.to_owned()), 3)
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
        ranked(&q, commands, |c| (c.title.clone(), c.module_title.to_owned()), 3)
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

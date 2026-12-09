# WindyPill — Kế hoạch xây dựng Windows Dynamic Island

Nov 30, 2026 · @Bill

## Mục tiêu và ngân sách tài nguyên

WindyPill là một "viên thuốc" ở mép trên màn hình thay hẳn taskbar của Windows, chạy nền cùng Windows, khi nghỉ không dùng nhiều RAM hơn taskbar gốc của Windows (explorer.exe lúc nghỉ) và gần 0% CPU. Mọi tính năng lõi chạy offline; module online chỉ chạm mạng khi người dùng chủ động gọi.

**Nguyên tắc thiết kế**

- **Hướng sự kiện, không polling:** chỉ thức dậy khi Windows báo có thay đổi (nhạc đổi bài, pin, âm lượng, phím tắt). Không có timer định kỳ khi nghỉ.
- **Module lười:** module bị tắt thì không khởi tạo, không tạo luồng, không chiếm bộ nhớ.
- **Mượn đồ có sẵn của Windows:** chụp màn hình, quay màn hình, OCR, ghi âm dùng API/ứng dụng hệ thống thay vì nhúng thư viện nặng.
- **Giao diện nặng chạy riêng:** trang cài đặt là tiến trình tách rời, chỉ mở khi cần và thoát khi đóng.
- **Không telemetry, không tự gọi mạng.**

| Chỉ số | Mục tiêu | Cách đo |
| --- | --- | --- |
| RAM khi nghỉ (working set) | ≤ mức của explorer.exe lúc nghỉ (working set và private bytes, đo cùng máy cùng script); chấp nhận dung sai, thay mốc 30 MB cũ (Bill, 30/11/2026) | Task Manager, `GetProcessMemoryInfo` |
| CPU khi nghỉ | < 0,1% trung bình 10 phút | Process Explorer, Windows Performance Recorder |
| CPU khi chạy hiệu ứng | < 2% một nhân (hiệu ứng do compositor GPU chạy) | WPR |
| Timer định kỳ khi nghỉ | 0 | WPR (wake-ups) |
| Khởi động tới khi hiện island | < 300 ms | log thời gian nội bộ |
| Dung lượng cài đặt | ≤ 8 MB (chưa tính công cụ tải về theo yêu cầu) | kích thước file |
| Request mạng khi nghỉ | 0 | Resource Monitor |

Nền tảng: hỗ trợ đầy đủ cả Windows 10 (22H2; tối thiểu 1809) và Windows 11. Mọi module chạy trên cả hai; chỗ nào dùng tính năng riêng của Windows 11 (giao thức Snipping Tool, góc bo tròn, Mica) đều có đường thay thế cho Windows 10.

## Lựa chọn công nghệ

Khuyến nghị: **Rust + crate `windows` (chính chủ Microsoft) + DirectComposition/Direct2D**. Đây là lựa chọn duy nhất vừa nằm trong ngân sách RAM (không nặng hơn taskbar gốc) vừa đủ an toàn để phát triển lâu dài cùng Claude Code (trình biên dịch bắt lỗi bộ nhớ trước khi chạy).

| Lựa chọn | RAM khi nghỉ (ước tính) | Hiệu ứng mượt | Tốc độ phát triển | Kết luận |
| --- | --- | --- | --- | --- |
| Rust + Direct2D/DirectComposition | 10–20 MB | Rất mượt (GPU compositor) | Trung bình | **Chọn** |
| C++ Win32 + Direct2D/DirectComposition | 5–15 MB | Rất mượt | Chậm, dễ lỗi bộ nhớ | Phương án dự phòng |
| C# .NET (WPF / WinUI 3) | 60–150 MB | Tốt | Nhanh | Vượt ngân sách |
| Tauri (WebView2) | 80–200 MB tổng các tiến trình | Tốt | Nhanh (HTML/CSS) | Vượt ngân sách |
| Electron | 150–300 MB | Tốt | Nhanh | Loại |

Số RAM là ước tính theo kinh nghiệm chung, sẽ đo lại ở bản thử nghiệm Giai đoạn 0.

**Stack chi tiết**

- **Render:** DirectComposition (lớp hiển thị, trong suốt từng pixel) + Direct2D (vẽ hình) + DirectWrite (chữ, font Segoe UI Variable) + WIC (ảnh bìa bài hát, icon).
- **Hiệu ứng co giãn kiểu iOS:** animation của DirectComposition chạy trên compositor của Windows, ứng dụng không phải vẽ lại từng khung hình. Đường cong "spring" được xấp xỉ bằng keyframe cubic.
- **API hệ thống:** Win32 + WinRT qua crate `windows`; tác vụ bất đồng WinRT chạy bằng executor tối giản, không dùng tokio.
- **Cấu hình:** file TOML trong `%APPDATA%\WindyPill`, tự nạp lại khi sửa.
- **Trang cài đặt:** Slint (UI native, khai báo), chạy tiến trình riêng `windypill-settings.exe`. Phương án thay: egui.
- **Ghi log:** `tracing`, tắt mặc định ở bản phát hành.

## Kiến trúc

Chỉ `windypill.exe` chạy thường trực; mọi thứ nặng (trang cài đặt, công cụ tải về) là tiến trình riêng, sinh ra khi cần và tắt ngay sau đó.

&#91;embedded content: kiến trúc tiến trình · 3 file chạy, 4 lớp lõi\]

Sự kiện từ Windows vào event bus, module xử lý rồi phát activity, bộ phân xử chọn cái được hiện, renderer vẽ lên island. Module cũng có thể gọi ứng dụng có sẵn như Snipping Tool hoặc trình duyệt.

**Cửa sổ island**

- Kiểu cửa sổ: `WS_POPUP` + `WS_EX_TOOLWINDOW` (không hiện ở taskbar, Alt+Tab) + `WS_EX_TOPMOST` + `WS_EX_NOACTIVATE` (không cướp focus) + `WS_EX_NOREDIRECTIONBITMAP` (vẽ hoàn toàn qua DirectComposition).
- Chuột đi xuyên: `SetWindowRgn theo hình viên thuốc của trạng thái đích (HTTRANSPARENT không chuyển click sang cửa sổ của tiến trình khác)`.
- Phát hiện toàn màn hình: `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` kiểu out-of-context (không chèn code vào app khác) + `SHQueryUserNotificationState`.
- Một luồng UI với message loop; luồng phụ chỉ tạo khi cần (ghi âm, đọc transcript) rồi kết thúc.

**Giao diện module** — mọi module cài đặt cùng một trait; module tắt thì `init` không bao giờ được gọi:

```rust
pub trait Module {
    fn id(&self) -> &'static str;
    fn init(&mut self, ctx: &mut Ctx) -> Result<()>;   // đăng ký sự kiện Windows cần nghe
    fn on_event(&mut self, ev: &Event, ctx: &mut Ctx); // phát Activity lên bus
    fn tile(&self) -> Option<TileSpec>;                // ô trên dashboard, nếu có
    fn actions(&self) -> &[Action];                    // lệnh cho phím tắt / menu
    fn shutdown(&mut self);
}
```

Mỗi `Activity` mang: độ ưu tiên, nội dung dạng gọn (trái/phải), nội dung mở rộng, thời gian tự hết hạn. Module còn là *cargo feature*, nên có thể build bản không chứa module không dùng.

**Cấu trúc repo** (thư mục `E:\Claude Code\WDI` hiện đang trống):

```text
WDI/                          # thư mục dự án hiện có
├─ Cargo.toml               # workspace
├─ crates/
│  ├─ core/                 # event bus, trait Module, arbiter, config
│  ├─ platform/             # bọc Win32/WinRT: media, audio, power, hotkey, capture
│  ├─ render/               # DirectComposition + Direct2D, animation
│  └─ modules/              # mỗi module một crate: media, timer, capture, ocr, notify, claude, ...
├─ apps/
│  ├─ windypill/            # tiến trình chính
│  ├─ windypill-settings/   # trang cài đặt (Slint)
│  └─ windypill-statusline/ # cầu nối status line Claude Code
├─ packaging/               # script Inno Setup, identity package, bản portable
├─ tools/perf/              # script đo RAM/CPU
└─ docs/
```

## Trải nghiệm island

Island có 5 trạng thái và luôn chỉ hiện tối đa 2 activity cùng lúc (tách đôi như iOS); một bộ phân xử theo độ ưu tiên quyết định cái nào được hiện.

**Các trạng thái**

1. **Nghỉ:** viên thuốc nhỏ \~120×32 px, hai "ô" trái/phải hiển thị thông tin tuỳ chọn (giờ, ngày, pin, % context Claude…).
2. **Live activity:** hai bên nở rộng cho activity đang chạy: ảnh bìa + sóng nhạc, đồng hồ đếm ngược, chấm đỏ khi đang ghi.
3. **Mở rộng (rê chuột \~300 ms):** thẻ chi tiết của activity: điều khiển nhạc, dừng timer, dừng ghi.
4. **Dashboard (bấm chuột hoặc phím tắt):** ô tìm kiếm ở trên, bên dưới là lưới ô module đã ghim.
5. **Ẩn:** tự ẩn khi có ứng dụng toàn màn hình (game, video, trình chiếu) hoặc khi người dùng tắt tạm.

**Độ ưu tiên activity (cao → thấp)**

| Ưu tiên | Activity | Ghi chú |
| --- | --- | --- |
| 1 | Đang ghi âm / quay màn hình / mic bật | Luôn hiện để người dùng biết đang ghi |
| 2 | Timer sắp hết, báo thức |  |
| 3 | Thông báo mới (hệ thống, trình duyệt); cảnh báo pin yếu, context Claude gần đầy | Tự thu gọn sau vài giây |
| 4 | OSD âm lượng / độ sáng | Hiện \~1,5 giây |
| 5 | Nhạc / video đang phát |  |
| 6 | Thông tin mặc định do người dùng chọn |  |

**Tương tác**

- Cuộn chuột trên island: chỉnh âm lượng. Bấm chuột phải: menu nhanh (tạm ẩn, cài đặt, thoát).
- Kéo thả file lên island: đưa vào "kệ file" tạm để kéo sang nơi khác sau (module tuỳ chọn).
- Vùng ngoài viên thuốc cho chuột đi xuyên qua; bấm vào island không cướp focus của cửa sổ đang làm việc.
- Nhiều màn hình: hiện ở màn hình chính hoặc màn hình đang có con trỏ (tuỳ chọn), sắc nét theo DPI từng màn hình.

**Tuỳ biến dashboard:** mỗi module có 3 mức — *Tắt* (không tải), *Bật nhưng ẩn* (chỉ dùng qua phím tắt), *Ghim lên dashboard*. Người dùng kéo để sắp xếp ô và chọn module nào được hiện ở ô trái/phải khi nghỉ.

**Phím tắt mặc định** — WindyPill thay hẳn PowerToys (PowerToys sẽ được gỡ), nên giữ nguyên các phím quen của PowerToys cho tính năng tương ứng. Tất cả đều đổi được trong trang cài đặt.

| Chức năng WindyPill | Phím tắt | Ghi chú |
| --- | --- | --- |
| Mở dashboard + ô tìm nhanh | Alt+Space | Phím của PowerToys Run |
| Color picker | Win+Shift+C | Giống PowerToys |
| Trích chữ (OCR) | Win+Shift+T | Giống PowerToys Text Extractor |
| Pixel ruler | Win+Shift+M | Giống PowerToys Screen Ruler |
| Ghim cửa sổ lên trên | Win+Ctrl+T | Giống PowerToys Always On Top |
| Dán dạng chữ thuần | Win+Ctrl+Alt+V | Giống PowerToys Advanced Paste |
| Chụp màn hình | Win+Shift+S | Phím của Windows; WindyPill không chiếm, chỉ thêm nút trên dashboard |
| Quay màn hình, ghi âm, tìm chữ đang bôi đen | Chưa gán | Tránh đụng phím của Snipping Tool và Xbox Game Bar; tự gán trong cài đặt |
| Ẩn/hiện island (trả dải 32 px cho cửa sổ) | Ctrl+Alt+Space | Đề xuất; kiểm tra trùng với bộ gõ tiếng Việt ở Giai đoạn 0 |

Nếu phím đã bị app khác giữ, `RegisterHotKey` báo lỗi và WindyPill hiện cảnh báo trên island thay vì im lặng bỏ qua.

## Thay thế taskbar

WindyPill thay hẳn taskbar: taskbar của Windows bị ẩn, island chiếm một dải cố định \~32 px ở mép trên, còn Start menu, Win+A, Win+N, Alt+Tab vẫn là đồ gốc của Windows.

**Các cách đã cân nhắc**

| Cách | Được | Mất | Kết luận |
| --- | --- | --- | --- |
| 1. Giữ Explorer, ẩn taskbar; WindyPill làm khay và danh sách cửa sổ | Giữ nguyên Start, cài đặt nhanh, thông báo, desktop ảo | Phải canh Explorer tự hiện lại taskbar; thêm \~5 MB RAM | **Chọn** |
| 2. WindyPill thay Explorer làm shell | Nhẹ nhất, toàn quyền | Mất Start, cài đặt nhanh, trung tâm thông báo | Loại |
| 3. Taskbar tự ẩn, island chỉ phản chiếu | Ít việc nhất | Taskbar bật lên khi chuột chạm đáy; đọc khay XAML qua UI Automation dễ vỡ | Loại |

**Vị trí:** island đăng ký là AppBar ở mép trên (`SHAppBarMessage(ABM_NEW)`), nên cửa sổ phóng to luôn nằm dưới island. Phím tắt ẩn/hiện trả dải 32 px cho cửa sổ và lấy lại khi hiện; mỗi lần như vậy cửa sổ phóng to co giãn 32 px.

**Taskbar làm gì → WindyPill thay bằng gì**

| Việc của taskbar | WindyPill | Kỹ thuật |
| --- | --- | --- |
| Nút các cửa sổ đang mở | Danh sách cửa sổ trên dashboard, gom theo app, xem trước trực tiếp | `RegisterShellHookWindow` (mở, đóng, đổi tên, nháy) + `DwmRegisterThumbnail` (DWM tự vẽ, gần như 0 CPU) |
| Khay hệ thống | Khay thật trên dashboard; ghim icon hay dùng ra island | Tự tạo cửa sổ lớp `Shell_TrayWnd` nhận `Shell_NotifyIcon` (WM\_COPYDATA), phát `TaskbarCreated` để app gửi lại icon |
| App ghim, nút Start | App ghim trên dashboard; nút Start mở Start gốc | Mở app theo AppUserModelID (`IApplicationActivationManager`), cả app Store; Start = gửi phím Win |
| Đồng hồ, lịch | Đồng hồ trên island, bấm ra lịch tháng | Tự vẽ, offline |
| Mạng, âm lượng, pin | Điều khiển nhanh trên island + nút mở Win+A gốc | Các module lõi |
| Thông báo | Module thông báo + nút mở Win+N gốc | Xem mục module thông báo |
| Nút nháy khi app cần chú ý | Activity ưu tiên 3 kèm icon app | `HSHELL_FLASH` từ shell hook |
| Kéo file vào nút taskbar để đổi cửa sổ | Giữ file trên island 1 giây → mở danh sách cửa sổ để thả | Drag & drop OLE |
| Win+1…9 | Kiểm chứng ở Giai đoạn 0; nếu Explorer không xử lý khi taskbar ẩn, WindyPill tự gán cho app ghim | `RegisterHotKey` |

**Chi tiết dễ sót của khay**

- App chạy quyền admin gửi icon sẽ bị Windows chặn (UIPI): mở cho WM\_COPYDATA bằng `ChangeWindowMessageFilterEx`.
- Khi bấm icon, gọi `AllowSetForegroundWindow` cho app đó để menu của nó hiện lên trên.
- Bóng thoại của icon khay (`NIF_INFO`) chuyển thành activity trên island.

**Giữ taskbar ẩn, và an toàn khi WindyPill dừng**

- Ẩn `Shell_TrayWnd` và `Shell_SecondaryTrayWnd` (màn hình phụ); bật auto-hide để Windows không giữ 48 px ở đáy.
- Ẩn lại khi nhận `TaskbarCreated` (Explorer khởi động lại), đổi màn hình, đổi DPI.
- WindyPill thoát hoặc crash thì taskbar phải hiện lại: khôi phục trong hàm thoát và bộ xử lý crash, Nếu WindyPill bị treo: khởi động lại Windows Explorer trong Task Manager (Ctrl+Shift+Esc) là taskbar hiện lại ở chế độ tự ẩn. Gỡ cài đặt trả lại cài đặt taskbar ban đầu.
- Thanh Snap Layouts của Windows 11 hiện ở giữa mép trên khi kéo cửa sổ: island mờ đi trong lúc kéo (`EVENT_SYSTEM_MOVESIZESTART`/`END`).

## Danh mục module

28 module chia 4 nhóm; nhóm Lõi luôn có, các nhóm còn lại bật/tắt và ghim/bỏ ghim tuỳ ý. Cột "Giai đoạn" khớp với lộ trình bên dưới.

WindyPill được thiết kế để thay hẳn PowerToys. Trước khi gỡ PowerToys, WindyPill đọc `%LOCALAPPDATA%\Microsoft\PowerToys\settings.json` để liệt kê các module PowerToys đang bật và báo ra những tính năng WindyPill chưa có, để không mất thói quen nào.

| Module | Nhóm | Giai đoạn | Cách làm / API Windows |
| --- | --- | --- | --- |
| Đồng hồ, ngày, ô thông tin mặc định | Lõi | 1 | Nội bộ; một timer căn đúng đầu phút, chỉ chạy khi đồng hồ đang hiện |
| Nhạc đang phát | Lõi | 1 | `GlobalSystemMediaTransportControlsSessionManager` (Windows.Media.Control): tên bài, ảnh bìa, phát/dừng/chuyển bài theo sự kiện |
| Âm lượng, tắt/bật mic toàn hệ thống | Lõi | 1 | Core Audio `IAudioEndpointVolume` + callback thay đổi |
| Pin và nguồn điện | Lõi | 1 | `RegisterPowerSettingNotification` (% pin, cắm/rút sạc) |
| Timer, Pomodoro, bấm giờ | Lõi | 1 | Waitable timer nội bộ |
| Trạng thái mạng | Lõi | 1 | `NetworkInformation.NetworkStatusChanged` |
| Danh sách cửa sổ, khay, app ghim, lịch | Lõi (thay taskbar) | 2 | Xem mục Thay thế taskbar |
| Thông báo hệ thống và trình duyệt | Lõi (cần cấp quyền) | 3 | `UserNotificationListener` + identity package; xem mục riêng bên dưới |
| Chụp màn hình | Tiện ích Windows | 3 | Giao thức Snipping Tool `ms-screenclip://capture/image` (Windows 11); Windows 10: tự chụp bằng DXGI Desktop Duplication + overlay chọn vùng riêng, lưu PNG |
| Quay màn hình | Tiện ích Windows | 3 | `ms-screenclip://capture/video`; Windows 10: DXGI Desktop Duplication + Media Foundation H.264 phần cứng |
| Ghi âm | Tiện ích Windows | 3 | WASAPI capture + Media Foundation AAC (.m4a), hiện thời lượng trên island |
| Trích chữ trên màn hình (OCR) | Tiện ích Windows | 3 | `Windows.Media.Ocr` offline; cần gói ngôn ngữ tiếng Việt trong Windows |
| Luôn ghim cửa sổ lên trên | Tiện ích Windows | 3 | `SetWindowPos(HWND_TOPMOST)` cho cửa sổ đang focus |
| Giữ máy thức (Awake) | Tiện ích Windows | 3 | `SetThreadExecutionState` |
| Dán dạng chữ thuần | Tiện ích Windows | 3 | Đọc clipboard, ghi lại chỉ văn bản |
| Đổi loa/tai nghe, âm lượng từng app | Tiện ích Windows | 3 | `IAudioSessionManager2` cho âm lượng từng app; đổi thiết bị mặc định qua `IPolicyConfig` (không công khai nhưng ổn định nhiều năm) |
| Độ sáng màn hình, kể cả màn hình rời | Tiện ích Windows | 3 | Laptop: WMI `WmiMonitorBrightnessMethods`; màn hình rời: DDC/CI (`SetMonitorBrightness` trong dxva2) |
| Tìm nhanh Google / YouTube | Online | 4 | Gõ ở dashboard, Enter mở Google, Tab đổi sang YouTube; phím tắt tìm ngay đoạn chữ đang bôi đen; mở bằng trình duyệt mặc định |
| Tìm file và app tức thì | Tiện ích Windows | 4 | Cùng ô tìm kiếm; đọc chỉ mục Windows Search (`SystemIndex` qua `ISearchQueryHelper`), không tự quét ổ đĩa |
| Claude: token và cấu trúc context | Online | 4 | Xem mục ngay dưới bảng |
| Color picker | Tuỳ chọn | 5 | Chụp vùng nhỏ quanh con trỏ, kính lúp, copy HEX/RGB/HSL, lịch sử màu |
| Pixel ruler | Tuỳ chọn | 5 | Đóng băng một khung hình, dò cạnh theo độ tương phản, đo khoảng cách / khung, hiển thị px theo DPI |
| Bookmark | Tuỳ chọn | 5 | Danh sách URL, thư mục, file lưu trong TOML |
| Shortcut / launcher | Tuỳ chọn | 5 | Chạy app, script, lệnh; gán phím tắt toàn cục bằng `RegisterHotKey` |
| Kệ file | Tuỳ chọn | 5 | Kéo thả file lên island, giữ tạm để kéo ra nơi khác |
| Lịch sử clipboard | Tuỳ chọn | 5 | `Clipboard.GetHistoryItemsAsync`: đọc chính lịch sử Win+V (cần bật lịch sử clipboard), dán lại bằng một cú bấm |
| File vừa tải xong | Tuỳ chọn | 5 | `ReadDirectoryChangesW` trên thư mục Downloads, bỏ qua file tạm `.crdownload`/`.part`; kéo thẳng từ island vào app khác |
| Web scrolling capture | Tuỳ chọn | 6 | Giả lập cuộn, chụp từng khung, ghép theo vùng chồng lấp (so khớp hàng pixel), cắt header dính |
| Tải media từ web (bôi đen link) | Tuỳ chọn | 6 | Gọi yt-dlp (có thể kèm sẵn trong gói cài); chỉ dùng cho nội dung bạn có quyền tải |

Giao thức Snipping Tool dùng dạng `ms-screenclip://{host}/{path}`, hỗ trợ cả ảnh và video, và trả kết quả về qua `redirect-uri` nên WindyPill cần đăng ký một protocol `windypill://` ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-snipping-tool)).

### Module Claude: token và cấu trúc context

Module này đọc dữ liệu cục bộ của Claude Code nên phần lớn chạy offline.

- **Token theo dự án (offline):** đọc transcript JSONL trong `~/.claude/projects/`, cộng usage (input, output, cache) theo dự án, phiên, ngày. Theo dõi thư mục bằng `ReadDirectoryChangesW`, không quét định kỳ.
- **Context thời gian thực:** Claude Code gửi JSON phiên cho lệnh status line qua stdin, trong đó có object `context_window` ([tài liệu status line](https://code.claude.com/docs/en/statusline)). WindyPill cung cấp `windypill-statusline.exe`: khi bạn đồng ý, nó được khai báo trong `statusLine` của `~/.claude/settings.json`, vừa in status line như thường vừa đẩy JSON sang WindyPill qua named pipe.
- **Cấu trúc context từng dự án:** cây gồm CLAUDE.md (toàn cục, gốc dự án, thư mục con), `.claude/settings.json`, agents, skills, commands, `.mcp.json`, kèm số token ước tính của từng file; cảnh báo khi CLAUDE.md quá dài.
- **Cảnh báo trên island:** context ≥ 80% → activity ưu tiên 3.
- **Rủi ro:** các định dạng này là nội bộ và đã từng thay đổi giữa các phiên bản (ví dụ object `rate_limits` từng vắng mặt ở bản 2.1.96 — [issue #45133](https://github.com/anthropics/claude-code/issues/45133)). Parser phải coi mọi trường là tuỳ chọn và bỏ qua trường lạ.

### Module thông báo hệ thống và trình duyệt

Island hiện lại các thông báo đang vào Trung tâm thông báo của Windows qua API chính thức `UserNotificationListener` ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener)), nên thấy đúng những gì Windows thấy.

- **Nguồn:** mọi toast vào Trung tâm thông báo. Thông báo trình duyệt chỉ bắt được khi trình duyệt dùng thông báo gốc của Windows; nếu đang tắt thì bật lại trong cài đặt trình duyệt.
- **Điều kiện:** API này cần package identity. WindyPill đăng ký một identity package nhỏ kiểu "packaging with external location" cạnh file exe; gói này bắt buộc ký số và cần Windows 10 build 19000 trở lên ([Windows Blog](https://blogs.windows.com/windowsdeveloper/2019/10/29/identity-registration-and-activation-of-non-packaged-win32-apps/), [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/grant-identity-to-nonpackaged-apps)) — Windows 10 22H2 đáp ứng.
- **Cài đặt:** trình cài có thành phần tuỳ chọn "Thông báo": tạo chứng chỉ tự ký, cài vào kho Trusted People (cần quyền admin một lần), rồi đăng ký identity package. Lần chạy đầu, WindyPill xin quyền đọc thông báo và bạn bấm Cho phép. Không chọn thành phần này thì vẫn cài không cần admin, chỉ thiếu module thông báo.
- **Hiển thị:** thông báo mới là activity ưu tiên 3: icon app + tiêu đề + một dòng, tự thu gọn sau \~4 giây. Mở rộng xem 5 thông báo gần nhất và xoá từng cái. Nút hành động bên trong toast (Trả lời, Đánh dấu đã đọc…) vẫn phải bấm trên banner của Windows.
- **Lọc:** danh sách app cho phép / chặn; im lặng khi Windows đang ở chế độ Không làm phiền / Focus.
- **Nhẹ và riêng tư:** chỉ đọc khi có thông báo mới; nội dung giữ trong RAM, không ghi ra đĩa.
- **Song song với Windows:** banner gốc vẫn hiện. Muốn chỉ thấy trên island thì tắt banner (giữ Trung tâm thông báo) cho từng app trong Settings của Windows.

## Lộ trình

Làm theo 7 giai đoạn, khoảng 16–20 tuần; Giai đoạn 0 là một tuần thử nghiệm để chốt công nghệ trước khi viết tính năng.

&#91;embedded content: lộ trình · 7 giai đoạn, 5 cổng\]

Cổng A là quyết định quan trọng nhất: nếu bản thử không đạt ngân sách thì đổi công nghệ khi mới mất một tuần, không phải ba tháng.

## Kiểm thử, đóng gói, rủi ro

Ngân sách tài nguyên được kiểm bằng máy ở mỗi lần build, không chờ đến cuối dự án mới đo.

**Kiểm thử hiệu năng**

- Script PowerShell chạy bản release, để nghỉ 10 phút, ghi RAM và CPU; vượt ngân sách ở mục đầu thì build báo lỗi.
- Lớp debug hiển thị RAM/CPU của chính WindyPill ngay trên island.
- Ma trận thử tay: Windows 10 22H2 và Windows 11 (máy thật hoặc máy ảo); nhiều màn hình; DPI 100/125/150/200%; giao diện sáng/tối; ngủ/đánh thức máy; khởi động lại explorer.exe; game toàn màn hình; Remote Desktop.
- Riêng phần thay taskbar: nhiều màn hình, khởi động lại Explorer, app chạy quyền admin có icon khay, crash cố ý để thử việc khôi phục taskbar.

**Đóng gói và khởi động cùng Windows**

- **Gói cài đặt offline (mặc định):** một file `WindyPill-Setup-x.y.z.exe` (Inno Setup), cài theo người dùng vào `%LOCALAPPDATA%\Programs\WindyPill`, không cần quyền admin, không tải gì từ mạng khi cài. Có tuỳ chọn kèm sẵn yt-dlp để module tải media dùng được ngay.
- **Khởi động cùng Windows:** ghi khoá `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` khi bật tuỳ chọn; gỡ cài đặt sẽ xoá khoá này.
- **Không cần cài thêm runtime:** build Rust với CRT tĩnh, nên máy Windows 10/11 mới cài cũng chạy được.
- **Bản portable (.zip):** cùng file chạy, giải nén là dùng; cấu hình lưu cạnh file exe.
- Chỉ một phiên bản chạy cùng lúc (named mutex); icon khay hệ thống làm lối thoát dự phòng.
- **Cập nhật:** gửi file cài đặt bản mới; trình cài ghi đè và giữ nguyên cấu hình trong `%APPDATA%\WindyPill`. Không có kiểm tra bản mới qua mạng.
- **Không ký số:** người nhận sẽ thấy SmartScreen cảnh báo lần đầu và bấm "More info" → "Run anyway"; chấp nhận được khi chia sẻ cho người quen.
- **Package identity:** cần cho module thông báo. Trình cài đăng ký một identity package ký bằng chứng chỉ tự tạo (thành phần tuỳ chọn, cần admin một lần); file exe chính vẫn không cần ký.

**Rủi ro**

| Rủi ro | Ảnh hưởng | Cách giảm |
| --- | --- | --- |
| Rust + DirectComposition ít ví dụ mẫu | Giai đoạn 0 kéo dài | Spike 1 tuần có cổng quyết định; dự phòng C++ |
| Windows không có API chính thức để ẩn OSD âm lượng gốc | Island và OSD gốc hiện chồng nhau | Mặc định hiện song song; ẩn OSD gốc là tuỳ chọn thử nghiệm |
| Định dạng dữ liệu Claude Code thay đổi | Module Claude báo sai hoặc trống | Parser chịu lỗi, bộ mẫu test từ nhiều phiên bản |
| Scrolling capture gặp trang lazy-load, header dính | Ảnh ghép lỗi | Để giai đoạn cuối; cho chỉnh tay điểm ghép |
| yt-dlp hoặc trang web thay đổi | Tải media hỏng | yt-dlp tải và cập nhật riêng; module tắt mặc định |
| Overlay luôn trên cùng xung đột game / anti-cheat | Giật hoặc bị chặn | Tự ẩn khi toàn màn hình; không chèn code vào tiến trình khác |
| Giao thức Snipping Tool chỉ có trên Windows 11 | Windows 10 cần bộ chụp/quay tự viết | Tự viết bằng DXGI Desktop Duplication (tránh viền vàng bắt buộc của Windows.Graphics.Capture trên Windows 10) |
| Windows 10 đã hết hỗ trợ chính thức từ 10/2025 | Lỗi riêng của Windows 10 không được Microsoft sửa | Mỗi giai đoạn chạy thử trên máy Windows 10 22H2 thật; không dùng API mới hơn 1809 nếu không có đường thay thế |
| Sự kiện thông báo mới có thể không hoạt động ổn định ở app desktop | Thông báo lên island trễ hoặc sót | Kiểm chứng đầu Giai đoạn 3; dự phòng: đọc lại danh sách khi thư mục dữ liệu thông báo của Windows thay đổi (ReadDirectoryChangesW), không polling |
| Khay tự làm hỏng sau bản cập nhật Windows | Mất icon khay hoặc bấm không ăn | Phát bản vá; thử trước trên bản Windows Insider; dự phòng nút mở khay gốc (Win+B) |
| Explorer tự hiện lại taskbar | Taskbar và island cùng hiện, mất chỗ ở đáy | Ẩn lại theo sự kiện (không polling); bật auto-hide làm lớp dự phòng |

**Quyết định còn mở**

- [x] Hỗ trợ Windows 10 đến mức nào, hay chỉ Windows 11?
- [x] Chỉ dùng cá nhân hay phát hành (Store / ký số)?
- [x] Có cần hiện thông báo của app khác lên island như iOS không? (cần package identity + người dùng cấp quyền)
- [x] Phím tắt mặc định mở dashboard và tìm nhanh, tránh trùng PowerToys và Windows.
- [x] Tên chính thức (WDI là tên tạm).

## Nguồn

- [Launch Snipping Tool — giao thức ms-screenclip (Microsoft Learn)](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-snipping-tool)
- [Customize your status line — Claude Code docs](https://code.claude.com/docs/en/statusline)
- [Issue #45133: rate\_limits vắng trong JSON status line (GitHub)](https://github.com/anthropics/claude-code/issues/45133)

# WindyPill — Dashboard nhiều trang và trình chuyển app (Giai đoạn 1b) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bấm viên thuốc (hoặc Alt+Space) mở dashboard nhiều trang: trang 1 là ô tìm đa năng (cửa sổ, app đã cài, Settings, lệnh, file, web) + dải icon các app đang mở (bấm để chuyển, rê để xem thumbnail sống), trang 2 là ô Điều khiển nhanh; footer chỉ icon (Cài đặt, khay, nguồn, Start); rê viên thuốc chỉ kéo dài với đồng hồ + icon hệ thống.

**Architecture:** `windypill-core` thêm `module/` (registry ô, tìm kiếm bỏ dấu, 5 module lõi), `app_list.rs` (danh sách app thuần: gom cửa sổ, thứ tự cố định, MRU, quyết định khi bấm) và `panel/dashboard.rs` (`DashboardModel`, trang, màn phụ) cùng các hàng mới. `windypill-platform` thêm theo dõi cửa sổ (`RegisterShellHookWindow` + liệt kê kiểu Alt+Tab), thao tác cửa sổ (đưa lên trước, thu nhỏ, đóng, mở mới), hotkey, lưu cài đặt, menu, lệnh nguồn. `windypill-render` vẽ hàng mới, lật trang, vùng `PanelHead`, viên thuốc mở rộng không còn hàng khay, và dải thumbnail DWM. `apps/windypill` nối tất cả.

**Tech Stack:** Rust stable MSVC, `windows` 0.62 (Win32 + DWM), Direct2D/DirectWrite/DirectComposition.

**Spec:** `docs/superpowers/specs/2026-12-01-dashboard-modules-design.md` (đọc trọn). Mockup: `.superpowers/brainstorm/layout-v2.html`.

## Global Constraints

- Mọi ràng buộc 1a vẫn áp dụng (`.superpowers/sdd/2026-12-01-system-panels/global-constraints.md`): lúc nghỉ 0 timer, CPU < 0,1%, RAM ≤ `explorer.exe`, vòng lặp chính không chặn, việc chặn ở luồng phụ rồi `PostMessage`, `windypill-core` không phụ thuộc crate `windows`, mọi callback trong `worker::guard_callback`, không `f32::clamp` với cận tính ra.
- Shell hook (`RegisterShellHookWindow`) được chạy cả lúc nghỉ (chỉ có sự kiện khi cửa sổ đổi). Timer chỉ khi dashboard mở (rê icon 400 ms, đếm ngược lỗi). Thumbnail DWM chỉ đăng ký khi dải thumbnail đang hiện.
- Rê viên thuốc 300 ms → mở rộng (đồng hồ + icon hệ thống, **không còn hàng khay**). Chỉ **bấm** (hoặc Alt+Space) mới mở dashboard.
- Dashboard: rộng 540 DIP, nổi đè (overlay), cao tối đa 60% vùng làm việc của màn hình chứa island; hàng 1 giữ nguyên; vùng trang; footer cao 30 DIP.
- Trang cố định: (1) App, (2) Điều khiển nhanh. Lăn chuột trên vùng trang: một nấc một trang, không vòng; cột chấm mép phải (chấm hiện tại dài, `#0A84FF`), bấm chấm nhảy trang. Hiệu ứng đổi trang ≤ 200 ms. Mở dashboard luôn ở trang 1.
- Trang 1: ô tìm 36 DIP gợi ý `Tìm app, ô hoặc lệnh…`; icon app 44 DIP + tên 11 DIP; tối đa 2 hàng; tràn thì ô cuối `⋯ +N` mở danh sách. Số đếm khi nhiều cửa sổ; gạch xanh dưới app foreground; chấm cam khi app nháy.
- Thumbnail: rê icon 400 ms; rộng 160 DIP giữ tỉ lệ; tối đa 3 mỗi hàng, 2 hàng, hơn nữa hàng cuối là danh sách tiêu đề; cửa sổ thu nhỏ hiện icon + `Đã thu nhỏ`; rê thumbnail hiện `×`.
- Tìm kiếm đa năng (spec "Tìm kiếm đa năng"): nhóm theo thứ tự Cửa sổ đang mở (5) · App (5) · Cài đặt (3) · Lệnh (3) · File (5) · Web (1, luôn có); gợi ý ô tìm `Tìm app, cài đặt, file hoặc web…`; file hỏi chỉ mục Windows Search ở luồng phụ sau 150 ms ngừng gõ; danh sách app đã cài đọc khi gõ chữ đầu, bỏ khi dashboard đóng; WindyPill không tự gọi mạng.
- Trang 2: lưới 5 cột, ô cao 72 DIP, khe 8, bo 10, nền trắng 8%, hover 14%; chữ đúng bảng "Trang 2" của spec.
- Footer chỉ icon (rê hiện tên): trái ⚙ · ⌃ · ⏻, phải ⊞. Bật/tắt trong bảng Tuỳ chỉnh nhanh, lưu `HKCU\Software\WindyPill\Footer` (DWORD, mặc định 1).
- Lưu module: `HKCU\Software\WindyPill\Modules` (DWORD mỗi module: 0 Off, 1 Ẩn, 2 Ghim; `Order` REG_SZ, id cách dấu phẩy). Id: `wifi`, `bluetooth`, `volume`, `battery`, `clock` (thứ tự mặc định). Lõi: giá trị 0 đọc thành Ghim.
- Chữ hiển thị đúng như spec (menu ô `Bỏ ghim` · `Dời sang trái` · `Dời sang phải`; menu app `Mở cửa sổ mới` · `Đóng tất cả cửa sổ`; menu nguồn `Khoá` · `Ngủ` · `Đăng xuất` · `Khởi động lại` · `Tắt máy`; lỗi `Alt+Space đang bị app khác dùng`, `Không thực hiện được`, `Không tìm thấy`, `Đang thực hiện…`).
- Không UIAccess, không ký số. Không đụng `BluetoothSetServiceState`.
- Mỗi quyết định người build tự đưa ra: một dòng `Ruling:` trong `.superpowers/sdd/2026-12-01-dashboard-modules/progress.md`.
- Shell: PowerShell (Git Bash lỗi fork). Không thoát WindyPill bằng `Stop-Process` (event `Local\WindyPill.Quit`); không `cargo clean`; kiểm cảnh báo bằng `cargo check --release --all-targets`.
- Chỗ spec không trả lời mà câu trả lời đổi thứ được build: dừng và hỏi Bill.

## Review Focus

1. **Cửa sổ không lên trước khi bấm icon** (khoá foreground của Windows, island là `WS_EX_NOACTIVATE`). Kỳ vọng: luôn lên, kể cả khi app đích bị thu nhỏ hay đang treo nhẹ. → Spike Task 1 chốt cách; Task 7 `activate_window` dùng đúng cách đó; thử tay Task 10.
2. **Cửa sổ "ma" lọt vào danh sách** (cửa sổ UWP bị cloak, cửa sổ ẩn của app khay, `ApplicationFrameHost`, cửa sổ con có owner, cửa sổ ở desktop ảo khác). Kỳ vọng: đúng như Alt+Tab. → `is_switchable` Task 7 có test với cờ giả; thử tay Task 10.
3. **Thứ tự app nhảy** khi cửa sổ đầu tiên của app đóng, đổi tiêu đề, hay app mở cửa sổ mới. Kỳ vọng: app giữ chỗ. → Test Task 3 `order_kept_when_first_window_closes`, `rename_keeps_order`.
4. **Thumbnail sai chỗ hoặc còn sót** khi dashboard đổi trang, đổi chiều cao có hiệu ứng, đóng, hoặc cửa sổ đích đóng giữa chừng. Kỳ vọng: không có ảnh trôi ngoài dashboard. → Task 8 huỷ mọi thumbnail ở mọi đường đóng/đổi trang/đổi app; test `Island` không cần màn hình qua `thumb_layout` thuần ở Task 4.
5. **Kết quả về muộn**: snapshot, lệnh nhanh, hay kết quả file của chữ cũ về sau khi đã gõ tiếp / đóng / mở lại. Kỳ vọng: bỏ, không nhảy danh sách dưới tay. → Tag thế hệ (`Panels::tag`, `panels.rs:344`) + số lượt `seq` cho file; test Task 9 `stale_fill_is_dropped`, Task 5 `stale_file_results_ignored`.

---

### Task 1: Spike — đưa cửa sổ lên trước và thumbnail DWM từ cửa sổ kiểu island

**Files:**
- Create: `crates/platform/examples/switch_spike.rs`; báo cáo `.superpowers/sdd/2026-12-01-dashboard-modules/spike-report.md`

Spike, không test, không vào sản phẩm. Cửa sổ thử dùng đúng kiểu island: `WS_POPUP`, `WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP`, nền vẽ bằng DirectComposition như `crates/render/examples/island_demo.rs`.

- [ ] **Step 1:** Liệt kê cửa sổ kiểu Alt+Tab (in ra console), vẽ một hàng ô chữ tên app trên cửa sổ thử.
- [ ] **Step 2:** Bấm ô → thử lần lượt (mỗi cách một phím số chọn trước): (a) `SetForegroundWindow`; (b) `AllowSetForegroundWindow(ASFW_ANY)` + `SetForegroundWindow`; (c) tiêm `VK_MENU` xuống/lên bằng `SendInput` rồi `SetForegroundWindow`; (d) `SwitchToThisWindow`. Cửa sổ thu nhỏ: `ShowWindow(SW_RESTORE)` trước. Log `GetForegroundWindow() == đích` sau 100 ms.
- [ ] **Step 3:** Rê ô 400 ms → `DwmRegisterThumbnail(dest=cửa sổ thử, src)`, `DwmUpdateThumbnailProperties` với `rcDestination` dưới hàng ô, `fVisible`, `opacity 255`; rời → `DwmUnregisterThumbnail`. Ghi lại: thumbnail có hiện trên nền DirectComposition không, có nằm trên hay dưới nội dung DComp, cửa sổ thu nhỏ hiện gì.
- [ ] **Step 4:** Build `cargo build -p windypill-platform --example switch_spike`, mở cho Bill bằng `& explorer.exe <exe>`; Bill thử với Chrome, VS Code, Explorer, một app UWP (Settings), một app đang thu nhỏ, và khi foreground đang là app khác.
- [ ] **Step 5:** Ghi `spike-report.md`: cách nào chạy ổn (chọn một), thumbnail chạy hay không. **Không có cách nào ổn, hoặc thumbnail không hiện trên cửa sổ DComp → dừng, báo Bill** (spec "Để lại cho người build").
- [ ] **Step 6: Commit** `chore: switch and thumbnail spike`

### Task 2: Module, registry ô, snapshot và tìm kiếm

**Files:**
- Create: `crates/core/src/module/mod.rs`, `crates/core/src/module/registry.rs`, `crates/core/src/module/core_modules.rs`, `crates/core/src/module/search.rs`
- Modify: `crates/core/src/lib.rs` (`pub mod module;`)
- Test: `crates/core/tests/module_registry.rs`, `crates/core/tests/module_search.rs`

**Interfaces:**
- Consumes: `PowerMode` (`panel/mod.rs:76`); glyph `wifi_svg`, `bluetooth_svg`, `volume_svg`, `battery_svg` (`glyphs.rs`).
- Produces (`windypill_core::module`):
  - `pub struct ModuleId(pub &'static str)` (Copy, Eq, Hash, Debug); hằng `WIFI`, `BLUETOOTH`, `VOLUME`, `BATTERY`, `CLOCK`; `pub const CORE: [ModuleId; 5]`.
  - `pub enum ModuleLevel { Off, Hidden, Pinned }` (`to_dword`/`from_dword`).
  - `pub struct ModuleLayout`: `default_core()`, `from_store(values: &[(String, u32)], order: Option<&str>, known: &[ModuleId])`, `to_store() -> (Vec<(String, u32)>, String)`, `pinned()`, `hidden()`, `level(id)`, `pin(id)` (về cuối), `unpin(id)`, `move_left(id) -> bool`, `move_right(id) -> bool`, `can_move(id) -> (bool, bool)`.
  - `pub struct SysSnapshot { wifi_radio: Option<bool>, ssid: Option<String>, bt_present: bool, bt_radio: Option<bool>, bt_device: Option<String>, volume: Option<(u8, bool)>, battery: Option<(u8, bool)>, power_mode: Option<PowerMode>, date: (u8, u8, u8) }` (pub fields, Clone, Default; `date` = (thứ 0=CN..6, ngày, tháng)); `pub struct SnapshotFill` cùng các trường `Option` trừ `bt_present`, `battery`, `date`; `SysSnapshot::apply(&mut self, f: SnapshotFill)`.
  - `pub struct TileSpec { module: ModuleId, icon: String, title: String, subtitle: String }`.
  - `pub enum Cmd { Open(ModuleId), WifiRadio(bool), BtRadio(bool), Mute(bool), Power(PowerMode) }`; `pub struct CommandSpec { cmd: Cmd, title: String, module_title: &'static str }`.
  - `pub fn title(id) -> &'static str`; `pub fn tile(id, s: &SysSnapshot) -> Option<TileSpec>`; `pub fn commands(id, s: &SysSnapshot) -> Vec<CommandSpec>`.
  - `pub fn fold(s: &str) -> String`; `pub fn rank(query_folded: &str, title: &str, secondary: &str) -> Option<u8>` (0 đầu tên, 1 chứa trong tên, 2 chứa trong phụ; `None` không khớp).
  - Tìm đa năng (`module/search.rs`):
    - `pub struct SettingPage { pub title: &'static str, pub keywords: &'static str, pub uri: &'static str }`; `pub const SETTINGS: &[SettingPage]` khoảng 40 trang hay dùng, tên + từ khoá tiếng Việt (vd. `Màn hình` / `độ phân giải, độ sáng, display` / `ms-settings:display`; `Cập nhật Windows` / `update` / `ms-settings:windowsupdate`; Bluetooth, Wi-Fi, Âm thanh, Pin, Ứng dụng, Mặc định, Khởi động, Thông báo, Chuột, Bàn phím, Ngôn ngữ, Ngày giờ, Hình nền, Màu sắc, Taskbar, Lưu trữ, Riêng tư, Tài khoản, Đăng nhập, Hotspot, VPN, Proxy, Máy in, Camera, Micro, Nguồn, Giới thiệu máy…).
    - `pub struct InstalledApp { pub name: String, pub launch: String /*parsing name trong shell:AppsFolder*/ }`; `pub struct FileHit { pub path: String, pub name: String, pub is_dir: bool }`.
    - `pub enum WebEngine { Google, YouTube }`; `pub fn web_url(e: WebEngine, q: &str) -> String` (mã hoá phần trăm UTF-8; `https://www.google.com/search?q=` / `https://www.youtube.com/results?search_query=`).
    - `pub enum Group { Windows, Apps, Settings, Commands, Files, Web }` (thứ tự này); `pub enum Target { Window(isize), App(String), Setting(&'static str), Command(Cmd), File { path: String, is_dir: bool }, FilesFallback, Web(WebEngine) }`; `pub struct SearchItem { pub target: Target, pub title: String, pub secondary: String }`.
    - `pub enum FileState { Pending, Done(Vec<FileHit>), Failed }`.
    - `pub fn build_results(query: &str, windows: &[(isize, String, String)], apps: &[InstalledApp], commands: &[CommandSpec], files: &FileState, engine: WebEngine) -> Vec<(Group, Vec<SearchItem>)>` — giới hạn 5/5/3/3/5/1; nhóm rỗng bỏ trừ Web; `FileState::Pending` → một mục `Đang tìm…` không chọn được (`Target` để builder chọn cách đánh dấu, ghi `Ruling:`); `Failed` → `FilesFallback` (`Tìm file trong Explorer`); Web tiêu đề `Tìm trên Google: <chữ>` / `Tìm trên YouTube: <chữ>`.

- [ ] **Step 1: Viết test thất bại** `module_registry.rs`: `default_pins_core_in_order`; `unpin_then_pin_goes_last` (bỏ ghim `VOLUME` → `[WIFI, BLUETOOTH, BATTERY, CLOCK]`, ghim lại → `VOLUME` cuối); `move_left_right_edges` (`can_move(WIFI) == (false, true)`); `store_roundtrip` (`to_store().1 == "wifi,bluetooth,volume,battery,clock"`); `from_store_unknown_and_duplicate_ids` (`"clock,zzz,clock,wifi"` → `[CLOCK, WIFI, BLUETOOTH, VOLUME, BATTERY]`); `from_store_bad_dword_and_off_for_core` (`("volume",7)` → Ghim, `("battery",0)` → Ghim, `("wifi",1)` → Ẩn); `from_store_empty_order`.
- [ ] **Step 2: Viết test thất bại** `module_search.rs`: `fold_strips_diacritics` (`"Âm lượng"`→`"amluong"`, `"Wi-Fi"`→`"wifi"`, `"Đồng hồ"`→`"dongho"`); `tile_subtitles` (Wi-Fi: ssid → tên, radio tắt → `Tắt`, radio bật không ssid → `Chưa kết nối`, radio `None` → `…`; Âm lượng `65%` / `Tắt tiếng`; Pin `82% · Đang sạc` / `82%`; Đồng hồ `(2,1,12)` → `Thứ Ba, 1/12`, `(0,7,12)` → `Chủ nhật, 7/12`; Bluetooth thiết bị / `Bật` / `Tắt`); `tiles_absent_without_hardware`; `commands_follow_state` (chỉ lệnh đúng trạng thái; mỗi module có `Mở <tên>`; pin không có chế độ đang dùng); `rank_prefix_contains_secondary` (`rank(fold("mo wi"), "Mở Wi-Fi", "Wi-Fi") == Some(0)`, `rank(fold("wifi"), "Tắt Wi-Fi", "Wi-Fi") == Some(1)`, `rank(fold("am luong"), "Tắt tiếng", "Âm lượng") == Some(2)`, không khớp → `None`); `settings_match_vietnamese_keywords` (`"do sang"` khớp `Màn hình`, `"cap nhat"` khớp `Cập nhật Windows`); `web_url_encodes_vietnamese` (`web_url(Google, "âm nhạc")` == `https://www.google.com/search?q=%C3%A2m%20nh%E1%BA%A1c`); `build_results_group_order_and_caps` (7 cửa sổ khớp → 5; thứ tự nhóm Windows, Apps, Settings, Commands, Files, Web); `build_results_web_always_present` (không gì khớp → chỉ nhóm Web); `build_results_files_pending_and_failed`.
- [ ] **Step 3: Chạy** `cargo test -p windypill-core --test module_registry --test module_search` — Expected: FAIL.
- [ ] **Step 4: Cài.** Bảng bỏ dấu viết tay (nguyên âm tiếng Việt, `đ`→`d`), không thêm crate.
- [ ] **Step 5: Chạy** — Expected: PASS.
- [ ] **Step 6: Commit** `feat(core): module registry, core tiles, commands and universal search results`

### Task 3: Danh sách app thuần

**Files:**
- Create: `crates/core/src/app_list.rs`
- Modify: `crates/core/src/lib.rs`
- Test: `crates/core/tests/app_list.rs`

**Interfaces:**
- Produces (`windypill_core::app_list`):
  - `pub type Wid = isize` (HWND dạng số).
  - `pub struct WinInfo { pub wid: Wid, pub app_key: String, pub app_name: String, pub title: String }`.
  - `pub enum WinEvent { Seed(Vec<WinInfo>) /* theo z-order, trên cùng trước */, Created(WinInfo), Destroyed(Wid), Renamed(Wid, String), Activated(Option<Wid>), Flash(Wid), Minimized(Wid, bool) }`.
  - `pub struct AppEntry { pub app_key: String, pub app_name: String, pub windows: Vec<WinView>, pub active: bool, pub flashing: bool }`, `pub struct WinView { pub wid: Wid, pub title: String, pub minimized: bool }` (`windows` theo MRU, gần nhất trước).
  - `pub struct AppList`: `new()`, `apply(&mut self, e: WinEvent)`, `apps(&self) -> Vec<AppEntry>` (thứ tự cố định), `click(&self, app_key: &str) -> Option<SwitchCmd>`, `windows(&self) -> Vec<(Wid, String /*title*/, String /*app_name*/)>` (cho tìm kiếm).
  - `pub enum SwitchCmd { Activate(Wid), Minimize(Wid) }`.

Quy tắc (spec "Trang 1"): thứ tự app theo cửa sổ cũ nhất còn sống (số thứ tự mở tăng dần; `Seed` gán theo z-order ngược, dưới cùng = cũ nhất); `Activated` cập nhật MRU và `active`, xoá `flashing` của app đó; `click`: một cửa sổ và app đang active → `Minimize`, còn lại → `Activate(cửa sổ MRU đầu)`.

- [ ] **Step 1: Viết test thất bại**: `seed_orders_bottom_of_zorder_first`; `groups_by_app_key_with_count`; `created_goes_last`; `order_kept_when_first_window_closes` (app A có w1, w2; app B mở sau; đóng w1 → A vẫn đứng trước B); `app_disappears_when_last_window_closes`; `rename_keeps_order`; `activated_sets_active_and_mru`; `flash_sets_until_activated`; `click_single_inactive_activates`; `click_single_active_minimizes`; `click_multi_activates_mru`; `unknown_wid_events_ignored`.
- [ ] **Step 2: Chạy** `cargo test -p windypill-core --test app_list` — Expected: FAIL.
- [ ] **Step 3: Cài** `AppList` (một `Vec` cửa sổ có số thứ tự mở + MRU tick; gom khi gọi `apps()`).
- [ ] **Step 4: Chạy** — Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): app list with stable order, MRU and click decision`

### Task 4: Hàng mới, bố cục trang và thumbnail

**Files:**
- Modify: `crates/core/src/panel/widgets.rs:22-51` (thêm `Row::Search`, `Row::AppStrip`, `Row::TileGrid`, `Row::Result`, `Row::TrayGrid`, `Row::Footer`; `Debug`), `crates/core/src/panel/layout.rs` (chiều cao, hit-test), `crates/core/src/geometry.rs` (`PILL_EXPANDED_DIP` thành một hàng; `DASHBOARD_WIDTH_DIP`; `Hit::PanelHead`; thêm `PillState::Dashboard` hoặc dùng `PillState::Panel(PanelKind::Dashboard)` — chọn cái ít đụng hơn, ghi `Ruling:`)
- Create: `crates/core/src/panel/thumbs.rs`
- Test: `crates/core/tests/panel_layout.rs`, `crates/core/tests/geometry.rs`, `crates/core/tests/thumbs.rs`

**Interfaces:**
- Produces:
  - `Row::Search { id: WidgetId, placeholder: String, display: String, cursor: usize, focused: bool }` (36 DIP).
  - `Row::AppStrip { apps: Vec<AppCell>, more: Option<(WidgetId, usize)> }`, `pub struct AppCell { pub id: WidgetId, pub icon: u64 /*khoá icon, render tra ảnh*/, pub name: String, pub count: usize, pub active: bool, pub flashing: bool }`; ô 62 × 64 DIP, khe 8; tối đa 2 hàng (`AppStrip` nhận đúng số ô đã cắt; hàm `pub fn app_capacity(width_dip: f32) -> usize` = số ô 2 hàng).
  - `Row::TileGrid { tiles: Vec<Tile>, plus: Option<WidgetId> }`, `pub struct Tile { id, icon: String, title, subtitle }`; 5 cột, ô 72 DIP, khe 8.
  - `Row::Result { id, icon: Option<u64>, title, secondary: String, selected: bool }` (36 DIP).
  - `Row::TrayGrid` (không trường: render vẽ icon khay hiện có, hit trả `Hit::TrayIcon(id)` như hàng khay cũ).
  - `Row::Footer { left: Vec<(WidgetId, String /*svg*/, &'static str /*tên*/)>, right: Vec<…> }` (30 DIP).
  - `PanelLayout` biết vùng trang (mọi hàng trừ `Footer`) để render lật trang và app phân biệt con lăn: `pub fn page_area(&self) -> Rect`.
  - `pub const DASHBOARD_WIDTH_DIP: f32 = 540.0;` `pub fn dashboard_max_height_px(work_area_h: i32) -> i32` (60%).
  - `thumbs.rs`: `pub fn thumb_layout(sizes: &[(i32, i32)], origin: (i32, i32), scale: f32) -> ThumbLayout` → `ThumbLayout { pub rects: Vec<Rect> /*thumbnail*/, pub list_from: Option<usize> /*từ chỉ số này là hàng tiêu đề*/, pub height: i32 }`; 160 DIP rộng giữ tỉ lệ (tối đa cao 100 DIP), 3 mỗi hàng, 2 hàng, khe 8.

- [ ] **Step 1: Viết test thất bại**: `panel_layout.rs` `app_strip_two_rows_capacity` (`app_capacity(540.0 - 2.0*10.0 - 14.0)` == 14), `app_strip_hit_each_cell`, `tile_grid_five_columns`, `footer_hits_left_and_right`, `page_area_excludes_footer`; `geometry.rs` `panel_head_vs_body` (hàng 1 không icon → `PanelHead`; dưới → `PanelBody`; icon hệ thống → `System(i)`), `expanded_has_no_tray_row` (không còn `Hit::TrayIcon` ở trạng thái mở rộng); `thumbs.rs` `three_per_row_two_rows`, `seventh_becomes_list`, `keeps_aspect`, `minimized_size_zero_gets_placeholder_rect` (kích thước (0,0) → ô 160 × 90 DIP).
- [ ] **Step 2: Chạy** `cargo test -p windypill-core` — Expected: FAIL.
- [ ] **Step 3: Cài.** Sửa mọi `match` trên `Row`/`Hit`/`PillState` tới khi `cargo check --workspace --all-targets` sạch; ở render các hàng mới tạm không vẽ (Task 8 vẽ).
- [ ] **Step 4: Chạy** `cargo test --workspace` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): dashboard rows, page area, panel head hit and thumbnail layout`

### Task 5: `DashboardModel`

**Files:**
- Create: `crates/core/src/panel/dashboard.rs`, `crates/core/src/panel/back.rs`
- Modify: `crates/core/src/panel/mod.rs` (`PanelKind::Dashboard`; `EditKey::Up/Down/Tab/CtrlEnter`; `PanelInput::InstalledApps(Vec<InstalledApp>)`, `PanelInput::Files { seq: u32, result: Option<Vec<FileHit>> }`; `Action::LoadApps`, `Action::SearchFiles { seq: u32, query: String }`, `Action::Launch(String)`, `Action::OpenPath { path: String, reveal: bool }`, `Action::OpenUrl(String)`; `PanelInput::Secondary(WidgetId)`, `PanelInput::Page(i8)`, `PanelInput::Hover(Option<WidgetId>)`, `PanelInput::TileMenuPick(TileCmd)`, `PanelInput::Windows(Vec<AppEntry>)`; `Action::OpenPanel(PanelKind)`, `OpenDashboard`, `TileMenu { module, left, right }`, `AppMenu { app_key: String }`, `SaveModules(ModuleLayout)`, `Quick(Cmd)`, `Switch(SwitchCmd)`, `ShowThumbs(Vec<Wid>)`, `HideThumbs`, `CloseWindow(Wid)`, `PowerMenu`, `OpenStart`, `OpenCustomize`; nhánh `Debug`), `crates/core/src/panel/customize.rs` (hàng công tắc `Hiện footer`; `Action::SaveFooter(bool)`), `crates/core/src/glyphs.rs` (`back_svg`, `gear_svg`, `chevron_up_svg`, `power_svg`, `start_svg`, `more_svg`)
- Test: `crates/core/tests/panel_dashboard.rs`, thêm vào `crates/core/tests/panel_customize.rs`

**Interfaces:**
- Consumes: Task 2, 3, 4; `TextField`, `Notice`.
- Produces:
  - `DashboardModel::new(snapshot: SysSnapshot, layout: ModuleLayout, apps: Vec<AppEntry>, footer: bool, focus_search: bool, hotkey_failed: bool) -> Self`.
  - `pub const TAG_FILL: u32`, `TAG_QUICK`, `TAG_APPS`, `TAG_FILES` (grep `TAG_` trong app để chọn giá trị chưa dùng).
  - `pub enum TileCmd { Unpin, MoveLeft, MoveRight }`.
  - `WithBack::new(inner: Box<dyn PanelModel>) -> Self`, `pub const BACK_ID: WidgetId = WidgetId(0xFFFF_FF00)`: chèn `Row::Link { BACK_ID, back_svg(), "Dashboard" }` đầu, `Click(BACK_ID)` → `Action::OpenDashboard`, còn lại chuyển cho `inner`.

Hành vi (spec "Hành vi"): màn = `Page(0|1)` | `Results` | `MoreApps` | `Tray` | `AddTiles`. `Page(i8)` đổi trang trong giới hạn, chỉ ở màn trang. `Hover(Some(app))` → `ShowThumbs(wids của app)`; `Hover(None)`/đổi màn → `HideThumbs` (app đặt timer 400 ms trước khi gửi `Hover`). Bấm app → `Switch(list.click(..))` rồi `Close`; bấm `×` trên thumbnail do app gửi `PanelInput::Click` với id thumbnail → `CloseWindow`. `Windows(apps)` cập nhật dải khi đang mở. Kết quả tìm: `build_results` (Task 2), vẽ thành hàng tiêu đề nhóm (`Row::Header`) + `Row::Result`; chữ đầu tiên gõ → `Action::LoadApps` (một lần mỗi lần mở); mỗi lần đổi query → `Action::SearchFiles { seq: seq+1, query }` (app tự chờ 150 ms) và nhóm File `Pending`; `Files` có `seq` cũ → bỏ. `Tab` đổi Google ↔ YouTube. Enter / bấm: `Window` → `Switch(Activate)`; `App` → `Launch`; `Setting` → `OpenSettings`; `Command` như trên; `File` → `OpenPath { reveal: false }` (Ctrl+Enter → `reveal: true`); `FilesFallback` → `OpenUrl("search-ms:query=<chữ>")`; `Web` → `OpenUrl(web_url(..))`; tất cả (trừ lệnh nhanh) kèm `Close`. Esc: có chữ → xoá; màn phụ → về trang; trang → `Close`. Footer: ⚙ → `OpenCustomize`, ⌃ → màn `Tray`, ⏻ → `PowerMenu`, ⊞ → `OpenStart`. `holds_open` = query không rỗng, lệnh nhanh đang chạy, hoặc dải thumbnail đang hiện.

- [ ] **Step 1: Viết test thất bại** `panel_dashboard.rs`: `opens_on_page_one`; `page_wheel_bounds` (`Page(-1)` ở trang 1 không đổi, `Page(1)` hai lần dừng ở trang 2); `app_click_switches_and_closes`; `more_cell_opens_list_and_back`; `hover_shows_and_hides_thumbs`; `typing_lists_windows_before_commands`; `enter_on_window_activates`; `first_char_loads_apps_once`; `query_change_requests_files_with_new_seq`; `stale_file_results_ignored`; `tab_switches_web_engine`; `enter_on_app_launches_and_closes`; `ctrl_enter_on_file_reveals`; `enter_on_setting_opens_uri`; `paste_fills_query`; `escape_steps` (chữ → xoá; màn `Tray` → trang; trang → `Close`); `selection_resets_when_results_change`; `tile_click_opens_panel` (Wi-Fi → `OpenPanel(PanelKind::Network)`; Đồng hồ → `OpenSettings("ms-settings:dateandtime")`); `quick_ok_closes`; `quick_fail_notice_counts_down`; `secondary_tile_menu_and_unpin_saves`; `add_tiles_screen_pins_hidden`; `footer_buttons_emit_actions`; `footer_hidden_has_no_footer_row`; `hotkey_failed_status_counts_down`; `fill_updates_subtitles`; `windows_update_refreshes_strip`; `back_wrapper_prepends_link_and_returns_open_dashboard`; `search_field_takes_telex_backspace`. `panel_customize.rs`: `footer_toggle_saves`.
- [ ] **Step 2: Chạy** `cargo test -p windypill-core --test panel_dashboard --test panel_customize` — Expected: FAIL.
- [ ] **Step 3: Cài.** `Action` mới trong `Panels::run` (`apps/windypill/src/panels.rs:734`) đẩy vào `self.actions` (Task 9 xử lý); không `todo!`.
- [ ] **Step 4: Chạy** `cargo test --workspace` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): paged dashboard model with app strip, search, tiles and footer`

### Task 6: Platform — cài đặt, hotkey, SSID, menu, nguồn, Start

**Files:**
- Modify: `crates/platform/src/settings.rs` (`load_modules`, `save_modules`, `load_footer`, `save_footer`), `crates/platform/src/wlan.rs` (`current_ssid`), `crates/platform/src/context_menu.rs` (`show_tile_menu`, `show_app_menu`, `show_power_menu`), `crates/platform/src/lib.rs`
- Create: `crates/platform/src/hotkey.rs`, `crates/platform/src/session.rs`
- Test: `crates/platform/tests/modules_store.rs`

**Interfaces:**
- Produces:
  - `load_modules() -> ModuleLayout`, `save_modules(&ModuleLayout) -> Result<(), String>`; bản test `load_modules_from(subkey)` / `save_modules_to(subkey, …)`. `load_footer() -> bool` (mặc định `true`), `save_footer(bool) -> Result<(), String>`.
  - `register_dashboard_hotkey(hwnd: HWND) -> bool` (`MOD_ALT | MOD_NOREPEAT`, `VK_SPACE`, id `DASHBOARD_HOTKEY_ID: i32 = 0x5750`), `unregister_dashboard_hotkey(hwnd)`.
  - `current_ssid() -> Option<String>` (mở/đóng `WlanOpenHandle` trong hàm; gọi ở luồng phụ).
  - `show_tile_menu(owner, x, y, left: bool, right: bool) -> Option<TileCmd>`; `show_app_menu(owner, x, y) -> Option<AppMenuCmd>` (`pub enum AppMenuCmd { NewWindow, CloseAll }`); `show_power_menu(owner, x, y) -> Option<PowerCmd>` (`pub enum PowerCmd { Lock, Sleep, SignOut, Restart, Shutdown }`) — theo mẫu `show_island_menu` (`context_menu.rs:61`), mục không làm được `MF_GRAYED`.
  - `session.rs`: `run_power(cmd: PowerCmd) -> Result<()>` (`LockWorkStation`; `SetSuspendState(false, false, false)`; `ExitWindowsEx` với quyền `SE_SHUTDOWN_NAME` cho đăng xuất / khởi động lại / tắt máy); `open_start()` (`SendInput` phím Win xuống/lên).

- [ ] **Step 1: Viết test thất bại** `modules_store.rs`: `save_then_load_roundtrip`, `missing_key_gives_default`, `footer_default_true_and_roundtrip` (khoá con test riêng, xoá sau test).
- [ ] **Step 2: Chạy** `cargo test -p windypill-platform --test modules_store` — Expected: FAIL.
- [ ] **Step 3: Cài.**
- [ ] **Step 4: Chạy** `cargo test --workspace` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(platform): settings store, Alt+Space, SSID, menus, power and Start`

### Task 7: Platform — theo dõi và điều khiển cửa sổ

**Files:**
- Create: `crates/platform/src/windows_watch.rs`
- Modify: `crates/platform/src/lib.rs`, `crates/platform/src/app_icon.rs` (dùng lại cache icon theo cửa sổ: `for_window`, `retain_owners`)
- Test: `crates/platform/tests/windows_watch.rs`

**Interfaces:**
- Consumes: Task 3 (`WinInfo`, `WinEvent`, `SwitchCmd`), Task 1 (cách đưa lên trước đã chọn).
- Produces:
  - `pub struct SwitchFlags { visible, has_title, tool_window, app_window, has_owner, cloaked }` (bool) và `pub fn is_switchable(f: SwitchFlags) -> bool` (thuần, có test).
  - `pub fn enum_switchable() -> Vec<WinInfo>` (theo z-order, trên cùng trước; bỏ cửa sổ của tiến trình mình).
  - `pub fn win_info(hwnd: HWND) -> Option<WinInfo>`: `app_key` = AppUserModelID (`SHGetPropertyStoreForWindow` + `PKEY_AppUserModel_ID`) nếu có, không thì đường dẫn exe (`app_icon::exe_of_window`); cửa sổ `ApplicationFrameHost` lấy theo tiến trình của cửa sổ con `Windows.UI.Core.CoreWindow`; `app_name` = FileDescription của exe, không có thì tên exe bỏ đuôi.
  - `pub struct WindowWatch` từ `WindowWatch::start(hwnd: HWND) -> Result<WindowWatch>`: `RegisterShellHookWindow` + `RegisterWindowMessageW("SHELLHOOK")`; `pub fn shell_msg(&self) -> u32`; `pub fn decode(&self, wparam: usize, lparam: isize) -> Option<WinEvent>` (`HSHELL_WINDOWCREATED` → `Created` nếu `is_switchable`, `HSHELL_WINDOWDESTROYED` → `Destroyed`, `HSHELL_REDRAW` → `Renamed`, `HSHELL_WINDOWACTIVATED`/`HSHELL_RLACTIVATE` → `Activated`, `HSHELL_FLASH` → `Flash`); Drop → `DeregisterShellHookWindow`. Cửa sổ đổi cloak (đổi desktop ảo): khi nhận `Activated` của cửa sổ chưa có trong danh sách, app gọi lại `enum_switchable` và gửi `Seed` mới (ghi `Ruling:` nếu cần cách khác).
  - `pub fn switch(cmd: SwitchCmd) -> bool` (cách từ spike; khôi phục nếu thu nhỏ); `pub fn close_window(wid)` (`PostMessageW(WM_CLOSE)`); `pub fn launch_new(app_key: &str)` (AUMID → `IApplicationActivationManager::ActivateApplication`; exe → `ShellExecuteW`).

- [ ] **Step 1: Viết test thất bại** `windows_watch.rs`: `switchable_rules` (bảng cờ: thường → true; `tool_window` → false; `has_owner` không `app_window` → false; `has_owner` + `app_window` → true; `cloaked` → false; không tiêu đề → false; ẩn → false); `enum_excludes_own_process` (tạo một cửa sổ ẩn của test, không có trong kết quả).
- [ ] **Step 2: Chạy** `cargo test -p windypill-platform --test windows_watch` — Expected: FAIL.
- [ ] **Step 3: Cài.**
- [ ] **Step 4: Chạy** `cargo test --workspace` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(platform): switchable window tracking, app identity and window actions`

### Task 7b: Platform — nguồn tìm kiếm (app đã cài, file, mở)

**Files:**
- Create: `crates/platform/src/search_sources.rs`
- Modify: `crates/platform/src/lib.rs`
- Test: `crates/platform/tests/search_sources.rs`

**Interfaces:**
- Consumes: Task 2 (`InstalledApp`, `FileHit`).
- Produces:
  - `pub fn installed_apps() -> Vec<InstalledApp>`: duyệt `FOLDERID_AppsFolder` (`SHGetKnownFolderItem` + `BHID_EnumItems`), `name` = `SIGDN_NORMALDISPLAY`, `launch` = `SIGDN_PARENTRELATIVEPARSING`; bỏ trùng tên + launch; gọi ở luồng phụ (COM STA riêng cho luồng đó).
  - `pub fn launch_app(launch: &str) -> Result<()>` (`ShellExecuteW("shell:AppsFolder\\<launch>")`).
  - `pub fn search_files(query: &str, max: usize) -> Result<Vec<FileHit>>`: hỏi chỉ mục Windows Search (`ISearchManager` → catalog `SystemIndex` → `ISearchQueryHelper::GenerateSQLFromUserQuery` với chỉ cột `System.ItemPathDisplay`, `System.ItemNameDisplay`, `System.ItemType`; chạy SQL qua OLE DB provider `Search.CollatorDSO`); dịch vụ `WSearch` tắt / lỗi → `Err`. Nếu gọi OLE DB qua `windows` 0.62 quá nặng (cần hơn ~250 dòng bọc) thì **dừng, hỏi Bill** trước khi chọn đường khác.
  - `pub fn open_path(path: &str, reveal: bool)` (`ShellExecuteW` mở; `reveal` → `SHOpenFolderAndSelectItems`); `pub fn open_url(url: &str)` (`ShellExecuteW`, cả `search-ms:`).
  - `pub fn icon_for(target: &str) -> Option<HICON>` (`SHGetFileInfoW` / `IShellItemImageFactory`, cỡ 16 DIP; chỉ gọi cho hàng đang hiện; render cache theo khoá như icon app).

- [ ] **Step 1: Viết test thất bại** `search_sources.rs`: `installed_apps_has_known_entries` (có mục tên chứa `Notepad` hoặc `Settings`/`Cài đặt`), `installed_apps_no_duplicates`, `search_files_finds_temp_file_or_err` (tạo file tên lạ trong thư mục Documents, chờ tối đa 10 s cho chỉ mục; thấy hoặc `Err` khi `WSearch` tắt — test ghi rõ hai nhánh, không fail khi dịch vụ tắt), `open_url_rejects_empty` (chuỗi rỗng không gọi shell).
- [ ] **Step 2: Chạy** `cargo test -p windypill-platform --test search_sources` — Expected: FAIL.
- [ ] **Step 3: Cài.**
- [ ] **Step 4: Chạy** `cargo test --workspace` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(platform): installed apps, Windows Search file query, open helpers`

### Task 8: Render — vẽ dashboard, lật trang, viên thuốc mở rộng mới, dải thumbnail

**Files:**
- Modify: `crates/render/src/panel_draw.rs:158-190` (vẽ `Search`, `AppStrip`, `TileGrid`, `Result`, `TrayGrid`, `Footer`; tooltip tên footer khi hover), `crates/render/src/island.rs` (trạng thái mở rộng không vẽ / không hit hàng khay; `VK_UP`/`VK_DOWN`/`VK_TAB` và Enter khi giữ Ctrl (`EditKey::CtrlEnter`) ở `island.rs:280` — kiểm hook text capture (`keyhook.rs:371`) có chuyển Tab và Ctrl+Enter vào island không, không thì sửa, ghi `Ruling:`; chuột phải `Hit::Panel(id)` → `PanelInput::Secondary(id)` ở `island.rs:1184`; con lăn trong `page_area` mà không trên thanh trượt → `PanelInput::Page(±1)`; `PanelHead` trái → `Out::Hit`, phải → menu island; hiệu ứng lật trang ≤ 200 ms; icon app tra theo khoá `u64` trong cache icon island hiện có)
- Create: `crates/render/src/thumbs.rs`
- Test: test đơn vị trong `panel_draw.rs` (`icon_sources`), `crates/render/src/thumbs.rs` (tính rect)

**Interfaces:**
- Consumes: Task 4 (`thumb_layout`, hàng mới, `Hit::PanelHead`), Task 5 (`PanelInput::Page/Secondary`).
- Produces: `Island::show_thumbs(&mut self, wids: &[isize])` — đăng ký `DwmRegisterThumbnail` cho từng cửa sổ (đọc `DwmQueryThumbnailSourceSize`), xếp bằng `thumb_layout` ngay dưới dashboard, tăng chiều cao cửa sổ island, vẽ khung tối bo góc + tiêu đề + `×` khi hover (click `×` → `PanelInput::Click(WidgetId(0xFFFF_0000 | index))`, click thumbnail → `PanelInput::Click(WidgetId(0xFFFE_0000 | index))`); `Island::hide_thumbs(&mut self)` — huỷ tất cả. Mọi đường đóng bảng, đổi trang, đổi màn, đổi DPI, dashboard đổi chiều cao đều gọi `hide_thumbs` hoặc cập nhật rect.

- [ ] **Step 1: Viết test thất bại**: `icon_sources_collects_tile_and_footer_icons`; `thumbs.rs` `rects_follow_dashboard_bottom` (origin = đáy dashboard + 6 DIP).
- [ ] **Step 2: Chạy** `cargo test -p windypill-render` — Expected: FAIL.
- [ ] **Step 3: Cài.** Màu và cỡ theo Global Constraints. Dải icon app: gạch xanh 12 × 3 DIP dưới icon app active; chấm cam 6 DIP góc trên trái khi `flashing`; số đếm nền `#0A84FF` góc trên phải khi `count > 1`.
- [ ] **Step 4: Chạy** `cargo test --workspace` PASS; `cargo check --release --all-targets` 0 cảnh báo.
- [ ] **Step 5: Commit** `feat(render): dashboard drawing, page flip, single-row expanded pill, DWM thumbnail strip`

### Task 9: Nối vào app

**Files:**
- Create: `apps/windypill/src/dashboard.rs`
- Modify: `apps/windypill/src/main.rs` (Ev `DashboardKey`, `WindowEvent(WinEvent)`, `ThumbHover(Option<WidgetId>)`; `WM_HOTKEY` và tin `SHELLHOOK` trong message hook gần `main.rs:1001`; `Ev::Hit(Hit::Pill | Hit::PanelHead, MouseButton::Left, ..)` trước nhánh `Ev::Hit(..) => {}` ở `main.rs:704`; khởi động: `WindowWatch::start`, `Seed(enum_switchable())`, `register_dashboard_hotkey`, `load_modules`, `load_footer`; thoát: huỷ hotkey), `apps/windypill/src/panels.rs` (`open_sys_with_back(panel, view)` bọc `WithBack`; test)
- Test: test đơn vị trong `panels.rs` (dùng `FakeView`, `panels.rs:936`)

**Interfaces:**
- Consumes: Task 1–8.
- Produces (hành vi app):
  - `dashboard::initial_snapshot(bt_present: bool) -> SysSnapshot` (đồng bộ, rẻ: pin, ngày); `dashboard::read_fill() -> SnapshotFill` (luồng phụ: radio Wi-Fi/BT, `current_ssid`, thiết bị BT đang nối đầu tiên, `audio::master`, `power::power_mode`); `dashboard::run_quick(cmd: Cmd) -> bool`.
  - App giữ `AppList` sống suốt (áp mọi `WinEvent`); dashboard đang mở thì gửi `PanelInput::Windows(list.apps())` sau mỗi sự kiện.
  - `toggle_dashboard(focus_search)`: đang mở → đóng; không thì thử đăng ký lại hotkey nếu lần trước hỏng, `panels.toggle_with(PanelKind::Dashboard, …)`, `run_in_background(hwnd, panels.tag(TAG_FILL), read_fill)`. Bấm `Pill`/`PanelHead` → `toggle_dashboard(false)`; `DashboardKey` → `toggle_dashboard(true)`.
  - Rê icon app: timer một lần 400 ms (chỉ khi dashboard mở; huỷ khi rời icon) → `PanelInput::Hover(Some(id))`.
  - Action: `OpenPanel` → `open_sys_with_back`; `OpenDashboard` → mở lại dashboard; `Switch(c)` → `windows_watch::switch(c)`, lỗi → log; `ShowThumbs` → `island.show_thumbs`; `HideThumbs` → `island.hide_thumbs`; `CloseWindow` → `close_window`; `TileMenu` / `AppMenu` / `PowerMenu` → menu tại con trỏ, chọn thì `TileMenuPick` / `launch_new`·đóng hết / `run_power`; `OpenStart` → `open_start`; `OpenCustomize` → mở bảng Tuỳ chỉnh nhanh như menu chuột phải (`main.rs:588`); `SaveModules` → `save_modules`; `SaveFooter` → `save_footer`; `Quick` → `run_in_background(…, TAG_QUICK, run_quick)`.
  - Tìm kiếm: `LoadApps` → `run_in_background(…, TAG_APPS, installed_apps)` → `PanelInput::InstalledApps`; `SearchFiles { seq, query }` → timer một lần 150 ms (đặt lại mỗi lần gõ, chỉ khi dashboard mở), hết giờ → `run_in_background(…, TAG_FILES, search_files(query, 5))` → `PanelInput::Files { seq, result }`; `Launch` → `launch_app`; `OpenPath` → `open_path`; `OpenUrl` → `open_url`. Dashboard đóng: bỏ danh sách app đã cài và kết quả file.
  - Bỏ hành vi hàng khay ở trạng thái mở rộng (`Ev::Expanding` vẫn đọc trạng thái hệ thống như cũ).
  - Footer tắt: menu chuột phải island có thêm mục `App chạy nền` (mở dashboard ở màn `Tray`); `Tuỳ chỉnh nhanh` đã có sẵn. Sửa `crates/core/src/context_menu.rs` (`MenuState.footer`, `MenuCmd::Tray`) + test trong `crates/core/tests/context_menu.rs` (`tray_item_only_when_footer_off`).

- [ ] **Step 1: Viết test thất bại** trong `panels.rs`: `stale_fill_is_dropped`, `open_with_back_has_back_row`, `back_click_emits_open_dashboard`, `dashboard_actions_go_to_app`.
- [ ] **Step 2: Chạy** `cargo test -p windypill` — Expected: FAIL.
- [ ] **Step 3: Cài.**
- [ ] **Step 4: Chạy** `cargo test --workspace` PASS; `cargo build --release` và `cargo check --release --all-targets` 0 cảnh báo.
- [ ] **Step 5: Commit** `feat(app): click and Alt+Space dashboard, app switcher, thumbnails, footer actions`

### Task 10: Kiểm chứng và bàn giao

**Files:**
- Create: `.superpowers/sdd/2026-12-01-dashboard-modules/manual-test-final.md` (≤ 15 điểm), `docs/spike/dashboard-modules-results.md`
- Modify: `HANDOFF.md` (skill handoff)

- [ ] **Step 1:** `cargo test --workspace` PASS; `cargo build --release` 0 cảnh báo; mở bản release cho Bill bằng `& explorer.exe <exe>`.
- [ ] **Step 2:** Danh sách thử tay: rê chỉ kéo dài viên thuốc (không khay, không dashboard); bấm mở / bấm hàng 1 đóng; Alt+Space mở có focus ô tìm và đóng; Alt+Space khi PowerToys Run còn chạy; chuyển app bằng bấm icon (Chrome, VS Code, Explorer, Settings UWP, app thu nhỏ), bấm app đang dùng thì thu nhỏ; app nhiều cửa sổ: số đếm, thumbnail sống, bấm thumbnail, `×` đóng; mở > 14 app → `⋯ +N` ra danh sách; gõ tên cửa sổ có dấu với EVKey rồi Enter; gõ tên app chưa mở (vd. `máy tính`/`calc`) mở được; gõ `do sang` ra trang Settings Màn hình; gõ tên một file trong Documents ra nhóm File, Enter mở, Ctrl+Enter mở thư mục; Tab đổi Google/YouTube rồi Enter mở trình duyệt; lật trang bằng con lăn và chấm; ô trang 2 mở bảng, `←` về; bỏ ghim/dời/ghim lại, khởi động lại vẫn giữ; footer ⌃ khay bấm trái/phải, ⏻ Khoá, ⊞ Start, tắt footer trong Tuỳ chỉnh nhanh; đổi desktop ảo thì danh sách đổi theo; DPI 100/150%; `measure.ps1 -Minutes 10 -BaselineProcess explorer` mã thoát 0.
- [ ] **Step 3:** Sau khi Bill thử: ghi kết quả, `Ruling:` quan trọng, việc còn lại vào `docs/spike/dashboard-modules-results.md`; cập nhật `HANDOFF.md`.
- [ ] **Step 4: Commit** `docs: dashboard verification results`

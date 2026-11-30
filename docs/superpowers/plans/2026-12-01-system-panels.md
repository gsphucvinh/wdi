# WindyPill — Bảng hệ thống trên island (âm lượng, pin, Wi-Fi, Bluetooth) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bấm icon âm lượng, pin, Wi-Fi, Bluetooth trên island thì island giãn xuống thành bảng điều khiển riêng, thao tác cơ bản xong ngay trên island; chỉ hàng "Cài đặt …" mới mở Settings của Windows.

**Architecture:** `windypill-core` có bộ widget thuần (hàng, bố cục, hit-test, cuộn, ô nhập) và bốn model bảng cài trait `PanelModel`: model nhận `PanelInput`, trả `Action`. `windypill-render` vẽ hàng bằng D2D và quản lý trạng thái `PillState::Panel`. `windypill-platform` bọc Core Audio, nguồn điện, WLAN, WinRT Radios/Bluetooth; việc chặn chạy ở luồng phụ, kết quả về island bằng `PostMessage`. `apps/windypill` có `Panels` nối model ↔ platform ↔ island.

**Tech Stack:** Rust stable MSVC, `windows` 0.62 (Win32 + WinRT), Direct2D/DirectWrite/DirectComposition, PowerShell 5.1 (script đo).

**Spec:** `docs/superpowers/specs/2026-12-01-system-panels-design.md` (đọc trọn). Bối cảnh chung: `WDI — Overall Plan.md` ở gốc repo.

## Global Constraints

- Làm và kiểm chứng trên Windows 10 22H2, 125%, máy của Bill; chỉ chọn API chạy được cả trên Windows 11.
- Ngân sách: lúc nghỉ WindyPill (working set, private bytes) ≤ `explorer.exe` lúc nghỉ, đo cùng máy cùng script; CPU nghỉ < 0,1%; 0 timer định kỳ; 0 request mạng.
- Bảng đang mở được tốn thêm; đóng bảng thì về mức nghỉ trong ~5 giây (trừ DLL đã nạp).
- Bảng đóng: không theo dõi nền, không timer, không đăng ký thông báo hệ thống.
- Vòng lặp chính một luồng, không bị chặn; việc chặn chạy ở luồng phụ, kết quả `PostMessage` về cửa sổ island rồi vào hàng `Ev`.
- Mật khẩu/PIN: không ghi log, xoá bộ đệm sau khi gửi, chỉ đưa cho API của Windows.
- `windypill-core` không phụ thuộc crate `windows`.
- Bảng rộng 380 DIP; chiều cao theo nội dung, tối đa 360 DIP, dài hơn thì cuộn.
- Phong cách: nền đen, chữ trắng 13 DIP, phụ đề trắng 62%, màu nhấn `#0A84FF`, hover trắng 14%, hàng cao 36 DIP, bo góc 10 DIP.
- Thứ tự icon hệ thống trái → phải: Bluetooth (chỉ khi có adapter), mạng, âm lượng, pin (chỉ khi có pin).
- Chuột rời bảng: đóng sau 1,5 giây, quay lại thì huỷ; không đóng khi ô nhập đang nhận phím hoặc đang ghép đôi.
- Trang Settings: `ms-settings:sound`, `ms-settings:batterysaver`, `ms-settings:network-wifi`, `ms-settings:bluetooth`. Chuột phải icon vẫn mở thẳng Settings.
- Không làm: Wi-Fi 802.1X, mạng ẩn, quên mạng, hotspot, VPN; gỡ ghép đôi; âm lượng theo app, micro; bật/tắt trực tiếp Trình tiết kiệm pin.
- Mỗi quyết định người build tự đưa ra: ghi một dòng `Ruling:` trong `.superpowers/sdd/2026-12-01-system-panels/progress.md`.
- Shell build: PowerShell qua Desktop Commander `start_process` tại `E:\Claude Code\WDI` (Git Bash lỗi fork). Không giết WindyPill bằng `Stop-Process`: thoát bằng event `Local\WindyPill.Quit`.
- Chỗ nào spec không trả lời và câu trả lời đổi thứ được build: dừng và hỏi Bill (Bill đã yêu cầu).

## Review Focus

1. **Mật khẩu lọt ra log hoặc còn trong bộ nhớ.** `Action` có `Debug` và log ghi `{:?}` ở nhiều chỗ. → `impl Debug for Action` che mật khẩu/PIN; sau khi gửi, ô nhập rỗng. Test ở Task 2 và Task 10.
2. **Danh sách đổi chiều cao khi kết quả quét về trong lúc chuột đang trên bảng.** Người dùng kỳ vọng không bấm nhầm hàng, không kẹt cuộn ngoài nội dung. → `clamp_scroll` sau khi nội dung ngắn lại; island hit-test theo layout mới nhất. Test ở Task 2.
3. **SSID lạ: mạng ẩn (SSID rỗng), không phải UTF-8, một tên nhiều BSSID.** → Bỏ mạng ẩn, tên đọc lossy, gộp trùng giữ sóng mạnh nhất. Test ở Task 10.
4. **Bấm "Nối" hai lần hoặc bấm mạng khác khi đang nối.** → Model bỏ qua thao tác nối khi đang bận. Test ở Task 10 (Wi-Fi) và Task 13 (Bluetooth).
5. **Thiết bị biến mất khi bảng đang mở** (rút tai nghe, tắt bộ Wi-Fi, mất adapter Bluetooth). → Bảng hiện dòng trạng thái thay vì danh sách rỗng hay crash. Test ở Task 8, 10, 13.

---

### Task 1: Đo mốc `explorer.exe` và private bytes

**Files:**
- Modify: `tools/perf/measure.ps1`

**Interfaces:**
- Produces: tham số `-BaselineProcess explorer`; CSV thêm cột `private_mb`, `base_working_set_mb`, `base_private_mb`, `base_cpu_percent`; mã thoát 1 khi trung bình working set hoặc private bytes của WindyPill > của tiến trình mốc, hoặc CPU ≥ `MaxCpuPercent`.

- [ ] **Step 1:** Thêm `[string]$BaselineProcess`. Khi có: mỗi mẫu đọc thêm `PrivateMemorySize64` của WindyPill và working set, private bytes, CPU của tiến trình mốc (nhiều `explorer.exe` thì lấy tiến trình sở hữu `Shell_TrayWnd`, tức PID lớn nhất có `MainWindowHandle` khác 0 — ghi `Ruling:` cách chọn). Khi có mốc, bỏ qua `-MaxWorkingSetMB`.
- [ ] **Step 2:** Lưu lại có BOM (PowerShell 5.1). Chạy: `powershell -File tools\perf\measure.ps1 -ExePath .\target\release\windypill.exe -Minutes 1 -BaselineProcess explorer -OutCsv perf-baseline-1min.csv`. Expected: tóm tắt in cả hai tiến trình, CSV đủ cột.
- [ ] **Step 3:** Nhờ Bill để yên chuột, chạy lại `-Minutes 10 -OutCsv perf-baseline-10min.csv`. Ghi số đo vào `docs/spike/phase0-results.md` (mục RAM) và sổ tiến độ.
- [ ] **Step 4: Commit** `git add tools/perf/measure.ps1 docs/spike/phase0-results.md` — `chore(perf): compare idle usage against explorer.exe`

---

### Task 2: Bộ widget thuần — hàng, bố cục, hit-test, cuộn (`windypill-core`)

**Files:**
- Create: `crates/core/src/panel/mod.rs`, `crates/core/src/panel/widgets.rs`, `crates/core/src/panel/layout.rs`
- Modify: `crates/core/src/lib.rs` (thêm `pub mod panel;`)
- Test: `crates/core/tests/panel_layout.rs`

**Interfaces:**
- Produces (`panel/mod.rs`):
  - `enum PanelKind { Volume, Battery, Network, Bluetooth }` (Copy, Eq, Hash)
  - `struct WidgetId(pub u32)` (Copy, Eq, Hash)
  - `enum EditKey { Left, Right, Home, End, Backspace, Delete, Enter, Escape }`
  - `enum PanelInput { Click(WidgetId), Slide(WidgetId, f32), SlideEnd(WidgetId), Char(char), Key(EditKey), Paste(String) }` — giá trị trượt 0..=1
  - `enum Action` với các biến thể: `OpenSettings(&'static str)`, `SetVolume(f32)`, `SetMute(bool)`, `SetDefaultOutput(String)`, `SetPowerMode(PowerMode)`, `WifiSetRadio(bool)`, `WifiScan`, `WifiConnectSaved { profile: String }`, `WifiConnectNew { ssid: Vec<u8>, auth: WifiAuth, password: Option<String> }`, `WifiDisconnect`, `BtSetRadio(bool)`, `BtConnect(String)`, `BtDisconnect(String)`, `BtStartDiscovery`, `BtStopDiscovery`, `BtPair(String)`, `BtPairRespond { accept: bool, pin: Option<String> }`, `Close`. `PowerMode` (Task 9), `WifiAuth` (Task 10) khai báo ngay ở task này trong `panel/mod.rs` để `Action` biên dịch được.
  - `trait PanelModel { fn kind(&self) -> PanelKind; fn rows(&self) -> Vec<Row>; fn input(&mut self, i: PanelInput) -> Vec<Action>; fn focused_input(&self) -> Option<WidgetId>; fn holds_open(&self) -> bool; }`
- Produces (`panel/widgets.rs`):
  - `struct Button { pub id: WidgetId, pub label: String, pub enabled: bool }`
  - `enum Tone { Normal, Busy, Error }`
  - `enum Row { Header { title: String, toggle: Option<(WidgetId, bool)> }, BigValue { value: String, caption: String }, Slider { id: WidgetId, icon: (WidgetId, String), value: f32, label: String }, Item { id: WidgetId, icon: String, title: String, subtitle: Option<String>, trailing: Option<Button>, selected: bool, enabled: bool }, Segmented { options: Vec<(WidgetId, String)>, selected: Option<usize> }, Input { id: WidgetId, placeholder: String, display: String, cursor: usize, reveal: WidgetId, submit: Button }, Status { text: String, tone: Tone }, Link { id: WidgetId, icon: String, title: String }, Separator }` — mọi icon là SVG viewBox 24×24.
- Produces (`panel/layout.rs`):
  - `const PANEL_WIDTH_DIP: f32 = 380.0; PANEL_MAX_DIP: f32 = 360.0; ROW_DIP: f32 = 36.0; BIG_VALUE_DIP: f32 = 48.0; INPUT_DIP: f32 = 40.0; STATUS_DIP: f32 = 28.0; SEPARATOR_DIP: f32 = 9.0; PANEL_SIDE_PAD_DIP: f32 = 10.0;`
  - `struct Hot { pub id: WidgetId, pub rect: Rect }`
  - `struct PanelLayout { pub rows: Vec<Rect>, pub hots: Vec<Hot>, pub content_height: i32, pub viewport_height: i32 }` — toạ độ px tính từ gốc vùng nội dung bảng, chưa trừ cuộn
  - `fn layout_panel(rows: &[Row], width_px: i32, scale: f32) -> PanelLayout`
  - `impl PanelLayout { fn hit(&self, x: i32, y: i32, scroll: i32) -> Option<WidgetId>; fn clamp_scroll(&self, scroll: i32) -> i32; fn rect_of(&self, id: WidgetId) -> Option<Rect> }`
  - `fn slider_value_at(track: Rect, x: i32) -> f32` (kẹp 0..=1), `fn slider_thumb_x(track: Rect, value: f32) -> f32`

- [ ] **Step 1: Write the failing tests** trong `crates/core/tests/panel_layout.rs`:
  - `row_heights_at_125`: `[Header, Slider, Separator, Link]` ở scale 1.25 → `rows[i].height()` = 45, 45, 11, 45 (làm tròn từ DIP); `content_height` = tổng.
  - `viewport_capped`: 12 hàng `Item` → `viewport_height == dip_to_px(360.0, s)`, `content_height > viewport_height`.
  - `item_trailing_button_wins`: `Item` có `trailing` → điểm giữa nút trả id của nút, điểm bên trái hàng trả id của hàng.
  - `disabled_item_not_hot`: `Item { enabled: false }` không có trong `hots`.
  - `hit_respects_scroll`: hàng thứ 10 trúng ở `y` = `rows[9].top - scroll + 1`.
  - `clamp_scroll_after_shrink`: layout 12 hàng, cuộn tối đa; layout mới 3 hàng → `clamp_scroll(old) == 0`.
  - `slider_math`: track 100..300 → `slider_value_at(track, 50) == 0.0`, `(track, 200) == 0.5`, `(track, 400) == 1.0`; `slider_thumb_x(track, 0.25) == 150.0`.
  - `segmented_equal_widths`: 3 lựa chọn → 3 hot cùng rộng ±1 px, phủ hết bề ngang trừ lề.
- [ ] **Step 2:** `cargo test -p windypill-core --test panel_layout` → FAIL (chưa có module).
- [ ] **Step 3:** Cài các kiểu và hàm trên. Hot của `Header` là nút gạt (rộng 44 DIP, sát phải); `Slider` có hot icon (tắt tiếng, 36 DIP bên trái) và hot thanh trượt (phần còn lại trừ ô số 44 DIP bên phải); `Input` có ba hot: ô nhập, nút mắt, nút gửi (gửi rộng 64 DIP).
- [ ] **Step 4:** Chạy lại → PASS; `cargo test -p windypill-core` vẫn PASS hết.
- [ ] **Step 5: Commit** `feat(core): panel widget rows, layout and hit-test`

---

### Task 3: Ô nhập một dòng (`windypill-core`)

**Files:**
- Create: `crates/core/src/panel/text_field.rs`
- Test: `crates/core/tests/text_field.rs`

**Interfaces:**
- Produces: `enum FieldKind { WpaPassword, Pin }`; `struct TextField` với `fn new(kind: FieldKind) -> Self`, `fn apply(&mut self, i: &PanelInput) -> FieldEvent` (`enum FieldEvent { Changed, Submit, Cancel, Ignored }`), `fn display(&self, reveal: bool) -> String`, `fn cursor(&self) -> usize`, `fn is_valid(&self) -> bool`, `fn take(&mut self) -> String` (trả nội dung rồi ghi đè `'\0'` và làm rỗng), `fn clear(&mut self)` (ghi đè rồi làm rỗng).

- [ ] **Step 1: Write the failing tests:**
  - `wpa_length_rule`: 7 ký tự → `!is_valid()`; 8 → valid; 63 → valid; ký tự thứ 64 bị bỏ (`len` vẫn 63).
  - `pin_digits_only`: `Char('a')` → `Ignored`; `"1234"` → valid; PIN rỗng → không valid.
  - `editing`: gõ "abcd", `Left`×2, `Backspace` → nội dung "acd", cursor 1; `Delete` → "ad"; `Home`/`End` đúng vị trí.
  - `paste_strips_newlines_and_truncates`: `Paste("pass\r\nword")` → "password"; dán 100 ký tự vào WPA → 63.
  - `masked_display`: "abc" → `display(false) == "•••"`, `display(true) == "abc"`.
  - `enter_and_escape`: `Key(Enter)` khi valid → `Submit`, khi chưa valid → `Ignored`; `Key(Escape)` → `Cancel`.
  - `take_empties`: sau `take()` thì `display(true)` rỗng, `cursor() == 0`.
- [ ] **Step 2:** `cargo test -p windypill-core --test text_field` → FAIL.
- [ ] **Step 3:** Cài `TextField` trên `Vec<char>` (con trỏ theo ký tự).
- [ ] **Step 4:** Chạy lại → PASS.
- [ ] **Step 5: Commit** `feat(core): single-line text field for passwords and PINs`

---

### Task 4: Hình island theo trạng thái bảng (`windypill-core::geometry`)

**Files:**
- Modify: `crates/core/src/geometry.rs`
- Test: `crates/core/tests/geometry.rs` (thêm test; test cũ phải còn PASS)

**Interfaces:**
- Consumes: `PanelKind`, `PanelLayout`, `WidgetId` (Task 2).
- Produces:
  - `PillState` thêm `Panel(PanelKind)`.
  - `struct Shape { pub w: f32, pub h: f32, pub radius: f32 }` (DIP); `fn shape_idle() -> Shape`, `fn shape_expanded() -> Shape`, `fn shape_panel(content_dip: f32) -> Shape` với `h = PILL_IDLE_DIP.1 + PANEL_TOP_GAP_DIP + content_dip + PANEL_BOTTOM_PAD_DIP`, `w = 380`, `radius = 22`; `const PANEL_TOP_GAP_DIP: f32 = 6.0; PANEL_BOTTOM_PAD_DIP: f32 = 10.0;`
  - `fn lerp_shape(a: Shape, b: Shape, t: f32) -> Shape` (w, h theo `t` có thể vượt 1; radius theo `t` kẹp 0..=1).
  - `fn pill_rect(shape: Shape, scale: f32, snap: bool) -> (RectF, f32)`; `pill_at(progress, scale)` giữ nguyên chữ ký, gọi `pill_rect(lerp_shape(idle, expanded, progress), scale, progress == 0.0 || progress == 1.0)`.
  - `fn panel_content_rect(shape: Shape, scale: f32) -> Rect` — dưới hàng 1, lề ngang `PANEL_SIDE_PAD_DIP`.
  - `fn window_height_for(from: Shape, to: Shape, scale: f32) -> i32` = px của `PILL_TOP_DIP + max(from.h, to.h) + 0.06 * |to.h − from.h| + SHADOW_MARGIN_DIP`; `fn window_size_max(scale: f32) -> (i32, i32)` cho bảng cao `PANEL_MAX_DIP`.
  - `Hit` thêm `Panel(WidgetId)` và `PanelBody`; `hit_test` thêm tham số `panel: Option<(&PanelLayout, i32 /*scroll*/)>` — trạng thái `Panel` thì icon hệ thống ở hàng 1 vẫn trúng `System(i)`, vùng nội dung hỏi `layout.hit` (toạ độ trừ gốc `panel_content_rect`), phần còn lại trong viên thuốc là `PanelBody`.

- [ ] **Step 1: Write the failing tests:**
  - `pill_at_unchanged`: với `progress` 0, 0.5, 1 ở scale 1.25, `pill_at` cho đúng giá trị như trước khi sửa (chép số từ lần chạy trước khi đổi code).
  - `panel_shape_height`: `shape_panel(100.0).h == 26.0 + 6.0 + 100.0 + 10.0`.
  - `window_height_grows_for_panel`: `window_height_for(shape_expanded(), shape_panel(300.0), 1.25) > window_height_for(shape_idle(), shape_expanded(), 1.25)`.
  - `panel_hit_routes`: trạng thái `Panel(Volume)`, điểm trên icon hệ thống → `System(i)`; điểm ở hot thanh trượt → `Panel(id)`; điểm trong viên thuốc ngoài hot → `PanelBody`; ngoài viên thuốc → `Transparent`.
  - `panel_hit_at_150`: cùng các điểm ở scale 1.5 vẫn đúng.
- [ ] **Step 2:** `cargo test -p windypill-core --test geometry` → FAIL.
- [ ] **Step 3:** Cài như Interfaces; cập nhật nơi gọi `hit_test` trong `island.rs` truyền `None` để workspace vẫn build.
- [ ] **Step 4:** `cargo test -p windypill-core` PASS; `cargo build --release` PASS.
- [ ] **Step 5: Commit** `feat(core): island shapes for panels and panel hit-testing`

---

### Task 5: Vẽ hàng bảng (`windypill-render`)

**Files:**
- Create: `crates/render/src/panel_draw.rs`
- Modify: `crates/render/src/gfx.rs` (`Frame`, `draw`, cache SVG theo chuỗi), `crates/render/src/lib.rs`, `crates/render/examples/island_demo.rs`

**Interfaces:**
- Consumes: `Row`, `PanelLayout`, `Shape`, `pill_rect`, `panel_content_rect`.
- Produces:
  - `Frame` đổi `progress: f32` thành `shape: Shape`, thêm `row1_alpha: f32`, `tray_alpha: f32`, `panel: Option<PanelFrame<'a>>`, `active_sys: Option<usize>` (icon của bảng đang mở tô nền sáng như hover).
  - `struct PanelFrame<'a> { pub rows: &'a [Row], pub layout: &'a PanelLayout, pub scroll: i32, pub alpha: f32, pub hover: Option<WidgetId>, pub pressed: Option<WidgetId> }`; `Frame` có thêm `fading: Option<PanelFrame<'a>>` (nội dung bảng cũ đang mờ đi).
  - `Gfx::draw` vẽ vùng nội dung bảng trong layer cắt theo `panel_content_rect`, tịnh tiến `-scroll`.

- [ ] **Step 1:** Cài `panel_draw.rs`: mỗi biến thể `Row` một hàm vẽ theo phong cách ở Global Constraints. Thanh trượt: rãnh trắng 22%, phần đã chọn `#0A84FF`, núm trắng tròn 14 DIP. Nút gạt: 36×20 DIP, bật `#0A84FF`. Nút: bo 8 DIP, nền trắng 14%, mờ 40% khi `enabled: false`. `Status` tone `Error` màu `#FF453A`, `Busy` thêm "…" (không vẽ spinner động — không cần khung liên tục). Con trỏ ô nhập: vạch đứng tĩnh, không nhấp nháy.
- [ ] **Step 2:** Đưa SVG vào cache theo nội dung chuỗi (giữ tối đa 64 tài liệu, xoá cái lâu không dùng) để không parse lại mỗi khung.
- [ ] **Step 3:** Sửa `island_demo` thêm cờ `--panel volume|wifi|battery|bt` dựng `Row` giả theo bản phác trong spec và vẽ ở trạng thái bảng.
- [ ] **Step 4:** `cargo run --release -p windypill-render --example island_demo -- --panel wifi`, chụp bằng `tools\dev\shot.ps1`, xem ảnh trong `target\shots\`. Expected: bốn bảng giống bản phác, chữ nét ở 125%, không tràn lề. Gửi ảnh cho Bill xem nếu có chi tiết hình thức cần ý kiến.
- [ ] **Step 5: Commit** `feat(render): draw panel rows`

---

### Task 6: Island mở/đóng/đổi bảng, chuột và bàn phím (`windypill-render::island`)

**Files:**
- Modify: `crates/render/src/island.rs`

**Interfaces:**
- Consumes: Task 4, Task 5.
- Produces (trên `Island`):
  - `fn open_panel(&mut self, kind: PanelKind, rows: Vec<Row>)` — từ Expanded hoặc bảng khác; spring sang `shape_panel`, nội dung cũ mờ trong 40% đầu, mới hiện trong 60% cuối.
  - `fn set_panel_rows(&mut self, rows: Vec<Row>)` — layout lại, giữ cuộn (đã `clamp_scroll`), đổi chiều cao bằng spring nếu khác.
  - `fn close_panel(&mut self, to: PillState)`.
  - `fn on_panel_input(&mut self, f: Box<dyn FnMut(PanelInput)>)`, `fn on_panel_closed(&mut self, f: Box<dyn FnMut()>)`, `fn on_wheel(&mut self, f: Box<dyn FnMut(Hit, i16)>)` (delta gốc của `WM_MOUSEWHEEL`).
  - `fn set_hold_open(&mut self, hold: bool)`, `fn set_keyboard_focus(&mut self, on: bool)`.

- [ ] **Step 1:** Thay `progress`/`Anim{from,to}` bằng `shape: Shape` và `Anim { from: Shape, to: Shape, … }` dùng `spring_progress(spec, 0.0, 1.0, t)` rồi `lerp_shape`. `row1_alpha`, `tray_alpha` tính từ tiến độ như `content_alpha` hiện nay; ở `Panel`, `tray_alpha = 0`.
- [ ] **Step 2:** Cửa sổ: surface DComp tạo một lần cỡ `window_size_max`; mỗi lần bắt đầu hiệu ứng đặt chiều cao cửa sổ `window_height_for(from, to)`, xong hiệu ứng thu về `window_height_for(to, to)` (chỉ đổi chiều cao, giữ bề ngang và tâm). Idle vẫn dùng `SetWindowRgn` như cũ.
- [ ] **Step 3:** Chuột: `WM_LBUTTONDOWN` trên hot thanh trượt → `SetCapture`, phát `Slide` theo `slider_value_at`; `WM_MOUSEMOVE` khi capture → `Slide`; `WM_LBUTTONUP` → `SlideEnd` + `ReleaseCapture`. Bấm hot khác → `Click(id)` lúc thả chuột nếu vẫn trên cùng hot. Hover/pressed vẽ lại. `WM_MOUSEWHEEL` trong vùng nội dung bảng → cuộn 3 hàng mỗi nấc (kẹp); trên icon hệ thống hoặc trạng thái khác → gọi `on_wheel(hit, delta)`. Toạ độ của `WM_MOUSEWHEEL` là toạ độ màn hình.
- [ ] **Step 4:** Rời chuột: ở `Panel`, `WM_MOUSELEAVE` đặt timer một lần `LEAVE_TIMER` 1500 ms; chuột vào lại huỷ; hết giờ và không `hold_open` → `Idle` + `on_panel_closed`. `Expanded` giữ hành vi cũ.
- [ ] **Step 5:** Bàn phím: `set_keyboard_focus(true)` nhớ `GetForegroundWindow()`, cho `WM_MOUSEACTIVATE` trả `MA_ACTIVATE`, gọi `SetForegroundWindow(island)`; `false` thì trả foreground về cửa sổ đã nhớ (nếu còn sống) và quay về `MA_NOACTIVATE`. Khi có focus: `WM_CHAR` (ký tự in được) → `Char`; `WM_KEYDOWN` Left/Right/Home/End/Back/Delete/Return/Escape → `Key`; Ctrl+V → đọc clipboard văn bản → `Paste`. `WM_ACTIVATE` mất kích hoạt khi đang ở `Panel` → đóng bảng như hết giờ (kể cả khi `hold_open`). Nếu Windows từ chối kích hoạt: ghi `Ruling:` cách đã dùng (vd. tạm bỏ `WS_EX_NOACTIVATE`).
- [ ] **Step 6:** Chạy `island_demo --panel wifi` và thử tay: kéo thanh trượt, cuộn, rời chuột 1,5 s, gõ vào ô nhập giả, Esc. Log `anim frames=` khi mở/đổi bảng: hiệu ứng ≥ 50 khung/giây.
- [ ] **Step 7: Commit** `feat(render): island panel state, pointer and keyboard input`

---

### Task 7: Luồng phụ và bộ điều khiển bảng trong app

**Files:**
- Create: `crates/platform/src/worker.rs`, `apps/windypill/src/panels.rs`
- Modify: `crates/platform/src/lib.rs`, `apps/windypill/src/main.rs`

**Interfaces:**
- Produces (`worker.rs`): `const WM_WORKER: u32 = WM_APP + 2;` `fn run_in_background<T: Send + 'static>(hwnd: isize, tag: u32, job: impl FnOnce() -> T + Send + 'static)` (luồng mới, `CoInitializeEx` MTA, chạy xong `PostMessageW(hwnd, WM_WORKER, tag, Box<Box<dyn Any + Send>>)`; post thất bại thì drop); `fn post_to<T: Send + 'static>(hwnd: isize, tag: u32, value: T)` cho callback từ luồng hệ thống; `unsafe fn take_posted(wparam: WPARAM, lparam: LPARAM) -> (u32, Box<dyn Any + Send>)`.
- Produces (`panels.rs`): `struct Panels` giữ `Option<Box<dyn PanelModel>>` cùng các tài nguyên chỉ sống khi bảng mở (thêm ở Task 8–14); `fn toggle(&mut self, kind: PanelKind, island: &mut Island)`; `fn input(&mut self, i: PanelInput, island: &mut Island)` (gọi `model.input`, chạy từng `Action`, rồi `island.set_panel_rows(model.rows())`, đồng bộ `set_keyboard_focus(model.focused_input().is_some())` và `set_hold_open(model.holds_open())`); `fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>, island: &mut Island)`; `fn closed(&mut self)` (drop model và tài nguyên, rồi `SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX)`).
- `Ev` thêm `Panel(PanelInput)`, `Posted(u32, Box<dyn Any + Send>)`, `PanelClosed`, `Wheel(Hit, i16)`. `SysItem` thêm `Bluetooth`; `click_system` chuột trái → `panels.toggle(kind)`, chuột phải → Settings như cũ.

- [ ] **Step 1:** Cài `worker.rs`; message hook của island chuyển `WM_WORKER` thành `Ev::Posted`.
- [ ] **Step 2:** Cài `Panels` với một model tạm `PlaceholderModel` (hàng `Status "Đang làm"` + `Link` Settings tương ứng) cho cả bốn loại, để luồng mở/đổi/đóng chạy thật trước khi có model thật. `Action::OpenSettings` gọi `ShellExecuteW` như `sysstatus::shell_open`; `Action::Close` → `close_panel(Idle)`.
- [ ] **Step 3:** `cargo build --release`; chạy WindyPill, bấm từng icon: bảng tạm mở, bấm icon khác đổi bảng, bấm lại về Expanded, rời chuột đóng sau 1,5 s, hàng Settings mở đúng trang. Ghi `anim frames=` và RAM sau khi đóng bảng 5 s vào sổ tiến độ.
- [ ] **Step 4: Commit** `feat(app): panel controller, background worker and system icon panels`

---

### Task 8: Bảng âm lượng

**Files:**
- Create: `crates/core/src/panel/volume.rs`, `crates/platform/src/audio.rs`
- Modify: `crates/platform/src/sysstatus.rs` (đưa `volume()` sang `audio::master`), `apps/windypill/src/panels.rs`, `apps/windypill/src/main.rs`, `Cargo.toml` (feature COM `implement` nếu cần)
- Test: `crates/core/tests/panel_volume.rs`

**Interfaces:**
- Produces (core): `struct OutputDevice { pub id: String, pub name: String, pub is_default: bool }`; `struct VolumeModel` với `fn new(level: f32, muted: bool, outputs: Vec<OutputDevice>) -> Self`, `fn set_master(&mut self, level: f32, muted: bool)`, `fn set_outputs(&mut self, v: Vec<OutputDevice>)`; `impl PanelModel`.
- Produces (platform): `fn master() -> Option<(f32, bool)>`, `fn set_master(level: f32) -> Result<()>`, `fn set_mute(m: bool) -> Result<()>`, `fn outputs() -> Vec<OutputDevice>`, `fn set_default_output(id: &str) -> Result<()>` (`IPolicyConfig` IID `f8679f50-850a-41cf-9c72-430f290290c8`, CLSID `870af99c-171d-4f9e-af0d-e63df40c2bc9`, đặt cho cả ba role `eConsole`, `eMultimedia`, `eCommunications`), `struct VolumeWatch` (Drop huỷ đăng ký), `fn watch_master(on_change: Box<dyn Fn(f32, bool) + Send + Sync>) -> Result<VolumeWatch>` (`IAudioEndpointVolumeCallback`).

- [ ] **Step 1: Write the failing tests:**
  - `rows_shape`: hai loa → hàng `Slider` (value = level, label "62%"), `Header "Loa ra"`, hai `Item` (cái mặc định `selected`), `Separator`, `Link "Cài đặt âm thanh"`.
  - `slide_sets_volume`: `Slide(slider, 0.4)` → `[SetVolume(0.4)]`; đang tắt tiếng thì thêm `SetMute(false)` trước.
  - `mute_icon_toggles`: `Click(icon)` → `[SetMute(!muted)]`.
  - `pick_output`: bấm loa không mặc định → `[SetDefaultOutput(id)]`; bấm loa đang mặc định → `[]`.
  - `no_outputs_hides_section`: `outputs` rỗng → không có `Header "Loa ra"`, vẫn có thanh trượt nếu có `master`.
  - `settings_link`: → `[OpenSettings("ms-settings:sound")]`.
- [ ] **Step 2:** `cargo test -p windypill-core --test panel_volume` → FAIL. **Step 3:** cài `VolumeModel` → PASS.
- [ ] **Step 4:** Cài `audio.rs`. `Panels`: mở bảng âm lượng thì đọc `master` + `outputs`, đăng ký `watch_master` (callback `post_to` về island); đóng bảng thì drop watch. `IPolicyConfig` lỗi → ghi log một lần và model nhận `outputs` rỗng.
- [ ] **Step 5:** Cuộn trên icon âm lượng (`Ev::Wheel(Hit::System(i), delta)` với `SysItem::Volume`): mức ± 0,02 mỗi nấc (`delta / 120`), kẹp 0..=1, vẽ lại icon; khi bảng âm lượng đang mở thì cập nhật cả model.
- [ ] **Step 6:** Thử tay: kéo, tắt tiếng, đổi loa (nếu Bill có hai thiết bị), phím âm lượng của bàn phím làm thanh trượt chạy theo, cuộn trên icon.
- [ ] **Step 7: Commit** `feat: volume panel with output switching and wheel control`

---

### Task 9: Bảng pin

**Files:**
- Create: `crates/core/src/panel/battery.rs`, `crates/platform/src/power.rs`
- Modify: `crates/core/src/panel/mod.rs` (`PowerMode`), `apps/windypill/src/panels.rs`
- Test: `crates/core/tests/panel_battery.rs`

**Interfaces:**
- Produces (core): `enum PowerMode { Saver, Balanced, Performance }` với `const fn guid(self) -> &'static str` = `"961CC777-2547-4F9D-8174-7D86181B8A7A"`, `"00000000-0000-0000-0000-000000000000"`, `"DED574B5-45A0-4F42-8737-46345C09C238"` và `fn from_guid(s: &str) -> Option<PowerMode>` (không phân biệt hoa thường); `struct PowerInfo { pub percent: u8, pub on_ac: bool, pub seconds_left: Option<u32>, pub saver_on: bool }`; `enum ModeState { Mode(PowerMode), OtherScheme(String), Unavailable }`; `struct BatteryModel { fn new(info: PowerInfo, mode: ModeState) -> Self }` + `impl PanelModel`; `fn format_remaining(seconds: u32) -> String`.
- Produces (platform): `fn power_info() -> Option<PowerInfo>` (`GetSystemPowerStatus`: `SystemStatusFlag == 1` là tiết kiệm pin, `BatteryLifeTime == u32::MAX` là không rõ); `fn power_mode() -> ModeState`; `fn set_power_mode(m: PowerMode) -> Result<()>` — `PowerGetEffectiveOverlayScheme`/`PowerSetActiveOverlayScheme` nạp từ `powrprof.dll` bằng `GetProcAddress` (thiếu hàm → `Unavailable`); gói đang hoạt động (`PowerGetActiveScheme`) khác Balanced `381b4222-f694-41f0-9685-ff5bb260df2e` → `OtherScheme(tên gói)`.

- [ ] **Step 1: Write the failing tests:**
  - `guid_round_trip`: mỗi `PowerMode` → `from_guid(guid().to_lowercase()) == Some(mode)`; GUID lạ → `None`.
  - `remaining_text`: `format_remaining(11400) == "còn ~3 giờ 10 phút"`; `format_remaining(2400) == "còn ~40 phút"`.
  - `rows_on_battery`: `BigValue { value: "78%", caption: "Đang dùng pin · còn ~3 giờ 10 phút" }`, `Segmented` ba lựa chọn "Tiết kiệm", "Cân bằng", "Hiệu suất" với `selected` theo mode, `Link "Trình tiết kiệm pin: Tắt"`, `Link "Cài đặt pin"`.
  - `rows_on_ac`: caption "Đang sạc" khi `on_ac && percent < 100`, "Đã sạc đầy" khi 100.
  - `other_scheme_hides_modes`: `OtherScheme("High performance")` → không có `Segmented`, có `Status` chứa tên gói.
  - `pick_mode`: bấm "Hiệu suất" → `[SetPowerMode(Performance)]`; bấm mục đang chọn → `[]`.
  - `saver_link_and_settings`: cả hai link → `[OpenSettings("ms-settings:batterysaver")]`.
- [ ] **Step 2:** chạy → FAIL. **Step 3:** cài → PASS.
- [ ] **Step 4:** Cài `power.rs`, nối vào `Panels`. Sau `SetPowerMode` đọc lại `power_mode()` để model hiện đúng điều Windows đã nhận.
- [ ] **Step 5:** Thử tay trên laptop của Bill: đổi ba mức và đối chiếu với thanh trượt pin của Windows; cắm/rút sạc khi bảng mở rồi mở lại bảng thấy đúng.
- [ ] **Step 6: Commit** `feat: battery panel with quick power modes`

---

### Task 10: Wi-Fi — logic thuần (`windypill-core`)

**Files:**
- Create: `crates/core/src/panel/wifi.rs`
- Modify: `crates/core/src/panel/mod.rs` (`WifiAuth`, `impl Debug for Action` che mật khẩu/PIN)
- Test: `crates/core/tests/panel_wifi.rs`

**Interfaces:**
- Produces: `enum WifiAuth { Open, Wpa2Psk, Wpa3Sae, Enterprise, Other }`; `struct RawNetwork { pub ssid: Vec<u8>, pub signal: u8, pub auth: WifiAuth, pub connected: bool, pub profile: Option<String> }`; `struct Network { pub ssid: Vec<u8>, pub name: String, pub signal: u8, pub auth: WifiAuth, pub connected: bool, pub profile: Option<String> }`; `fn merge_networks(raw: Vec<RawNetwork>) -> Vec<Network>`; `fn profile_xml(ssid: &[u8], auth: WifiAuth, password: Option<&str>) -> Option<String>`; `enum ConnectOutcome { Connected, WrongPassword, Failed(u32) }`; `fn classify_reason(code: u32) -> ConnectOutcome`; `struct WifiModel` với `fn new() -> Self`, `fn set_radio(&mut self, on: Option<bool>)` (`None` = không có bộ Wi-Fi), `fn set_networks(&mut self, v: Vec<Network>)`, `fn set_scanning(&mut self, on: bool)`, `fn connect_result(&mut self, ssid: &[u8], o: ConnectOutcome)`, `fn disconnected(&mut self)`; `impl PanelModel`.

- [ ] **Step 1: Write the failing tests:**
  - `merge_rules`: hai BSSID cùng "Nha_Bill" (signal 40, 80) → một mục signal 80; SSID rỗng bị bỏ; SSID `[0xff, 0x41]` → `name == "\u{FFFD}A"`; thứ tự: đang nối, rồi đã lưu, rồi theo sóng giảm dần.
  - `profile_xml_escapes`: `profile_xml(b"Nha & <Bill>", Wpa2Psk, Some("p\"w'd&<>"))` chứa `<name>Nha &amp; &lt;Bill&gt;</name>`, `<hex>4E68612026203C42696C6C3E</hex>`, `<authentication>WPA2PSK</authentication>`, `<encryption>AES</encryption>`, `<keyMaterial>p&quot;w&apos;d&amp;&lt;&gt;</keyMaterial>`, `<connectionMode>auto</connectionMode>`; `Wpa3Sae` → `WPA3SAE`; `Open` → `open`/`none`, không có `sharedKey`; `Enterprise` → `None`.
  - `reason_classes`: `classify_reason(0) == Connected`; mã trong `0x48000..=0x4FFFF` (dải `WLAN_REASON_CODE_MSMSEC_BASE`) → `WrongPassword`; mã khác → `Failed(code)`.
  - `click_saved_connects`: bấm mạng có `profile` → `[WifiConnectSaved { profile }]`, hàng đó có `Status` Busy "Đang nối…".
  - `click_new_secured_opens_input`: bấm mạng `Wpa2Psk` chưa lưu → `[]`, có hàng `Input` ngay dưới mạng đó, `focused_input().is_some()`, `holds_open()`.
  - `submit_password`: gõ 8 ký tự + `Key(Enter)` → `[WifiConnectNew { ssid, auth: Wpa2Psk, password: Some(..) }]`, sau đó ô nhập rỗng; 7 ký tự → nút "Nối" `enabled: false`, Enter → `[]`.
  - `connect_ignored_while_busy`: đang nối mạng A, bấm mạng B hoặc bấm lại A → `[]`.
  - `wrong_password_reopens`: `connect_result(ssid, WrongPassword)` → `Status` Error "Sai mật khẩu" và hàng `Input` rỗng mở lại.
  - `open_network_connects`: bấm mạng `Open` chưa lưu → `[WifiConnectNew { password: None, .. }]`.
  - `enterprise_goes_to_settings`: → `[OpenSettings("ms-settings:network-wifi")]`.
  - `disconnect_and_toggle`: nút "Ngắt" của mạng đang nối → `[WifiDisconnect]`; nút gạt Header → `[WifiSetRadio(false)]`.
  - `no_adapter_status`: `set_radio(None)` → chỉ có `Status "Không tìm thấy bộ Wi-Fi"` và `Link "Cài đặt mạng"`.
  - `action_debug_redacts_password`: `format!("{:?}", WifiConnectNew { password: Some("secret123".into()), .. })` không chứa "secret123"; tương tự `BtPairRespond { pin: Some("1234") }` không chứa "1234".
- [ ] **Step 2:** chạy → FAIL. **Step 3:** cài → PASS.
- [ ] **Step 4: Commit** `feat(core): wifi panel model, network merge and profile XML`

---

### Task 11: Wi-Fi — hệ thống và nối vào island

**Files:**
- Create: `crates/platform/src/wlan.rs`, `crates/platform/src/radios.rs`
- Modify: `apps/windypill/src/panels.rs`, `Cargo.toml` (feature WinRT `Devices_Radios`, `Foundation`, `Foundation_Collections`)

**Interfaces:**
- Consumes: Task 10.
- Produces (`radios.rs`, gọi ở luồng phụ, chặn bằng `.get()`): `enum RadioKind { Wifi, Bluetooth }`; `fn radio_state(k: RadioKind) -> Option<bool>`; `fn set_radio(k: RadioKind, on: bool) -> Result<()>` (`Windows.Devices.Radios.Radio`, `RequestAccessAsync` trước lần đầu).
- Produces (`wlan.rs`): `enum WlanEvent { ScanDone, ScanFailed, Connected { ssid: Vec<u8> }, ConnectFailed { ssid: Vec<u8>, reason: u32 }, Disconnected }`; `struct WlanSession` với `fn open(on_event: Box<dyn Fn(WlanEvent) + Send + Sync>) -> Result<Option<WlanSession>>` (`None` khi không có giao diện Wi-Fi; đăng ký `WLAN_NOTIFICATION_SOURCE_ACM`), `fn scan(&self) -> Result<()>`, `fn networks(&self) -> Vec<RawNetwork>`, `fn connect_profile(&self, profile: &str) -> Result<()>`, `fn connect_new(&self, ssid: &[u8], auth: WifiAuth, password: Option<&str>) -> Result<()>` (`WlanSetProfile` với `profile_xml` rồi `WlanConnect`; nhớ tên profile vừa tạo), `fn forget_created(&self, ssid: &[u8])` (xoá profile do chính phiên này tạo), `fn disconnect(&self) -> Result<()>`; `Drop` huỷ đăng ký thông báo và `WlanCloseHandle`.

- [ ] **Step 1:** Cài `radios.rs`, `wlan.rs`. Các hàm WLAN trả về ngay, nên chạy ở luồng chính; thông báo đến ở luồng WLAN → `post_to`. Nếu đo thấy hàm nào > 30 ms, chuyển sang `run_in_background` và ghi `Ruling:`.
- [ ] **Step 2:** `Panels` mở bảng Wi-Fi: `WlanSession::open`, đọc radio bằng `run_in_background`, hiện ngay `networks()` (kết quả quét cũ của Windows) rồi `scan()`; `ScanDone` → `set_networks(merge_networks(networks()))`. `ConnectFailed` với `WrongPassword` → `forget_created`. `Connected`/`Disconnected` → đọc lại danh sách và vẽ lại icon mạng. Đóng bảng → drop session. Không ghi SSID hay mật khẩu vào log; log mã lỗi được.
- [ ] **Step 3:** Thử tay với Bill: tắt/bật Wi-Fi; ngắt rồi nối lại mạng nhà; nối mạng mới đúng mật khẩu; nhập sai mật khẩu (thấy "Sai mật khẩu", profile sai không còn trong `netsh wlan show profiles`); gõ mật khẩu khi EVKey đang bật Telex (ghi kết quả vào sổ tiến độ; nếu bị biến dấu thì hỏi Bill cách xử lý); dán mật khẩu bằng Ctrl+V.
- [ ] **Step 4: Commit** `feat: wifi panel with scan, connect, password entry and disconnect`

---

### Task 12: Spike Bluetooth — nối/ngắt tai nghe (bỏ đi sau khi có kết quả)

**Files:**
- Create: `crates/platform/examples/bt_spike.rs` (không dùng trong app)

- [ ] **Step 1:** Viết ví dụ: liệt kê thiết bị Bluetooth đã ghép đôi (Classic + LE) kèm `ConnectionStatus` và class of device; với một id thiết bị âm thanh, thử ngắt rồi nối bằng `KSPROPSETID_BtAudio` (`KSPROPERTY_ONESHOT_DISCONNECT` / `KSPROPERTY_ONESHOT_RECONNECT`) qua `IKsControl` trên các KS filter của thiết bị đó.
- [ ] **Step 2:** Nhờ Bill bật tai nghe Bluetooth; chạy `cargo run -p windypill-platform --example bt_spike -- <id>`. Không được thì thử `BluetoothSetServiceState` cho dịch vụ A2DP sink `0000110b-0000-1000-8000-00805f9b34fb` và HFP `0000111e-…`.
- [ ] **Step 3:** Ghi `Ruling:` cách chạy được (hoặc không cách nào chạy, khi đó nút "Nối" ở Task 14 mở `ms-settings:bluetooth`) và báo Bill kết quả trước khi sang Task 13.
- [ ] **Step 4: Commit** ví dụ (để tham khảo) — `chore(spike): bluetooth audio connect/disconnect probe`

---

### Task 13: Bluetooth — logic thuần và icon (`windypill-core`)

**Files:**
- Create: `crates/core/src/panel/bluetooth.rs`
- Modify: `crates/core/src/glyphs.rs`
- Test: `crates/core/tests/panel_bluetooth.rs`, `crates/core/tests/glyphs.rs`

**Interfaces:**
- Produces: `enum BtKind { Audio, Input, Phone, Other }`; `fn kind_from_cod(cod: u32) -> BtKind` (major class `(cod >> 8) & 0x1F`: 0x04 Audio, 0x05 Input, 0x02 Phone); `struct BtDevice { pub id: String, pub name: String, pub kind: BtKind, pub connected: bool }`; `enum PairPrompt { ConfirmOnly, DisplayPin(String), ConfirmPinMatch(String), ProvidePin }`; `enum PairOutcome { Paired, Failed(String) }`; `struct BluetoothModel` với `fn new(can_connect_audio: bool) -> Self`, `fn set_radio(&mut self, on: Option<bool>)`, `fn set_paired(&mut self, v: Vec<BtDevice>)`, `fn found(&mut self, d: BtDevice)`, `fn lost(&mut self, id: &str)`, `fn prompt(&mut self, id: &str, p: PairPrompt)`, `fn pair_result(&mut self, id: &str, o: PairOutcome)`, `fn op_done(&mut self, id: &str, ok: bool)`; `impl PanelModel`. Glyph: `enum BtGlyph { Off, On, Connected }`, `fn bluetooth_svg(g: BtGlyph) -> String`.

- [ ] **Step 1: Write the failing tests:**
  - `cod_kinds`: `0x240404 → Audio`, `0x002580 → Input`, `0x5a020c → Phone`, `0 → Other`.
  - `rows_paired`: tai nghe đang nối có nút "Ngắt"; điện thoại chưa nối không phải âm thanh: không có nút; tai nghe chưa nối có nút "Nối"; cuối là `Link "＋ Thêm thiết bị"` và `Link "Cài đặt Bluetooth"`.
  - `audio_connect_disconnect`: → `[BtConnect(id)]` / `[BtDisconnect(id)]`; khi `can_connect_audio == false` nút "Nối" → `[OpenSettings("ms-settings:bluetooth")]`.
  - `busy_ignores_repeat`: sau `BtConnect(id)`, bấm lại → `[]` cho tới `op_done`.
  - `add_device_flow`: bấm "Thêm thiết bị" → `[BtStartDiscovery]`, `holds_open()`; `found(d)` → hàng mới; bấm hàng → `[BtPair(id)]`; `prompt(id, ProvidePin)` → hàng `Input` (Pin), Enter → `[BtPairRespond { accept: true, pin: Some(..) }]`; `prompt(id, ConfirmPinMatch("123456"))` → `Status` chứa "123456" và hai nút "Đồng ý"/"Huỷ"; "Huỷ" → `[BtPairRespond { accept: false, pin: None }]`; `pair_result(Paired)` → hết `holds_open()` khi không còn ghép đôi, và có `BtStopDiscovery` khi rời màn thêm thiết bị.
  - `no_adapter_status`: `set_radio(None)` → `Status "Không tìm thấy Bluetooth"`.
  - `glyph_states` (trong `tests/glyphs.rs`): ba trạng thái well-formed; `Off` có `opacity="0.32"`; `Connected` có chấm (một `<circle`).
- [ ] **Step 2:** chạy → FAIL. **Step 3:** cài → PASS.
- [ ] **Step 4: Commit** `feat(core): bluetooth panel model and glyph`

---

### Task 14: Bluetooth — hệ thống và nối vào island

**Files:**
- Create: `crates/platform/src/bluetooth.rs`
- Modify: `apps/windypill/src/panels.rs`, `apps/windypill/src/main.rs` (icon Bluetooth), `Cargo.toml` (feature `Devices_Bluetooth`, `Devices_Enumeration` và những gì cách ở Task 12 cần)

**Interfaces:**
- Consumes: Task 11 (`radios`), Task 12 (`Ruling:`), Task 13.
- Produces (gọi ở luồng phụ MTA): `fn adapter_present() -> bool`; `fn paired_devices() -> Vec<BtDevice>`; `fn connect_audio(id: &str) -> Result<()>`, `fn disconnect_audio(id: &str) -> Result<()>`; `struct Discovery` (`DeviceWatcher` thiết bị chưa ghép đôi; Drop dừng) với `fn start_discovery(on: Box<dyn Fn(DiscoveryEvent) + Send + Sync>) -> Result<Discovery>` (`enum DiscoveryEvent { Found(BtDevice), Lost(String) }`); `struct Pairing` với `fn start(id: &str, on_prompt: Box<dyn Fn(PairPrompt) + Send + Sync>) -> Result<Pairing>` (`DeviceInformationCustomPairing`, kiểu ConfirmOnly | DisplayPin | ConfirmPinMatch | ProvidePin; giữ args + deferral tới khi có trả lời), `fn respond(&self, accept: bool, pin: Option<&str>)`, kết quả cuối báo qua `post_to`.

- [ ] **Step 1:** Cài `bluetooth.rs` theo `Ruling:` của Task 12.
- [ ] **Step 2:** Icon: lúc khởi động `run_in_background(adapter_present)` và lưu kết quả; mỗi lần island giãn, luồng phụ đọc radio + có thiết bị nào đang nối → `BtGlyph`; icon hiện khi kết quả về (ghi `Ruling:` nếu icon xuất hiện trễ thấy rõ).
- [ ] **Step 3:** `Panels` mở bảng Bluetooth: đọc radio + `paired_devices` ở luồng phụ; thao tác chạy ở luồng phụ, xong gọi `op_done`; đóng bảng → drop `Discovery`, huỷ `Pairing` đang dở (`respond(false, None)`).
- [ ] **Step 4:** Thử tay với Bill: tắt/bật Bluetooth; ngắt và nối tai nghe; ghép đôi điện thoại có mã xác nhận; chuột rời bảng khi đang ghép đôi (bảng phải ở lại).
- [ ] **Step 5: Commit** `feat: bluetooth panel with audio connect, pairing and radio toggle`

---

### Task 15: Kiểm chứng toàn bộ và bàn giao

**Files:**
- Modify: `docs/spike/phase0-results.md` (hoặc tạo `docs/spike/system-panels-results.md`), `HANDOFF.md`

- [ ] **Step 1:** `cargo test --workspace` PASS; `cargo build --release` không cảnh báo mới.
- [ ] **Step 2:** Đo: mở từng bảng một lần, để nghỉ, rồi `measure.ps1 -Minutes 10 -BaselineProcess explorer`. Expected: mã thoát 0. Ghi thêm RAM lúc mỗi bảng đang mở và 5 giây sau khi đóng.
- [ ] **Step 3:** Thử ở 100% và 150% (đổi trong Settings, không khởi động lại): bảng không lệch, chữ nét.
- [ ] **Step 4:** Ghi kết quả, các `Ruling:` quan trọng và việc còn lại vào báo cáo; cập nhật `HANDOFF.md` bằng skill handoff.
- [ ] **Step 5: Commit** `docs: system panels verification results`

---

## Ngoài phạm vi kế hoạch này

- Khung dashboard module (thanh tìm kiếm, lưới module, cụm khay, thời tiết, cài đặt module): cần vòng thiết kế riêng với Bill, xem mục "Giai đoạn sau" của spec.
- Âm lượng theo từng app, micro; độ sáng màn hình (Giai đoạn 3 của kế hoạch tổng).

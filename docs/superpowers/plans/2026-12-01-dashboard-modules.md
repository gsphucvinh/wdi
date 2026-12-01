# WindyPill — Khung dashboard module (Giai đoạn 1b) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bấm thân viên thuốc hoặc Alt+Space mở dashboard trong island: ô tìm lọc ô + lệnh, lưới ô 5 module lõi (Wi-Fi, Bluetooth, Âm lượng, Pin, Đồng hồ), tuỳ biến ghim/bỏ ghim/dời bằng chuột phải, lưu bền trong registry.

**Architecture:** `windypill-core` thêm `module/` (kiểu module, registry thứ tự/mức, tìm kiếm bỏ dấu, 5 module lõi dựng ô + lệnh từ `SysSnapshot`) và `panel/dashboard.rs` (`DashboardModel: PanelModel`, `PanelKind::Dashboard`) cùng `panel/back.rs` (bọc bảng con thêm nút ←). `windypill-render` vẽ ba hàng mới (`Search`, `TileGrid`, `Result`) và phân biệt vùng hàng 1 khi bảng mở. `windypill-platform` thêm lưu/đọc registry module, `RegisterHotKey` Alt+Space, `wlan::current_ssid`, menu chuột phải ô. `apps/windypill` nối: click/hotkey → dashboard, đọc snapshot ở luồng phụ, chạy lệnh nhanh, mở bảng con từ ô.

**Tech Stack:** Rust stable MSVC, `windows` 0.62, Direct2D/DirectWrite/DirectComposition.

**Spec:** `docs/superpowers/specs/2026-12-01-dashboard-modules-design.md` (đọc trọn). Nền 1a: `docs/superpowers/specs/2026-12-01-system-panels-design.md`.

## Global Constraints

- Mọi ràng buộc 1a vẫn áp dụng: `.superpowers/sdd/2026-12-01-system-panels/global-constraints.md` (lúc nghỉ 0 timer, CPU < 0,1%, RAM ≤ `explorer.exe`, vòng lặp chính không chặn, việc chặn ở luồng phụ rồi `PostMessage`, `windypill-core` không phụ thuộc crate `windows`).
- Dashboard đóng: không timer, không watcher, không luồng phụ. Alt+Space đăng ký một lần lúc khởi động (thử lại khi mở dashboard nếu lần trước thất bại).
- Dashboard dùng khung bảng: rộng 380 DIP (`PANEL_WIDTH_DIP`), cao theo nội dung, tối đa 360 DIP (`PANEL_MAX_DIP`), dài hơn thì cuộn; hàng 1 (đồng hồ + icon hệ thống) giữ nguyên.
- Lưới: 4 cột, ô cao 72 DIP, rộng = (380 − 2 × `PANEL_SIDE_PAD_DIP` − 3 × 8) / 4, khe 8 DIP, bo góc 10 DIP, nền trắng 8%, hover trắng 14%; tên 13 DIP; dòng phụ 11 DIP trắng 62%.
- Ô tìm cao 36 DIP, chữ gợi ý `Tìm ô hoặc lệnh…`; hàng kết quả cao 36 DIP (`ROW_DIP`); không có kết quả: hàng `Không tìm thấy`.
- Chuột rời island đóng sau 800 ms như bảng; không đóng khi ô tìm có chữ hoặc lệnh nhanh đang chạy.
- Lưu bền: `HKCU\Software\WindyPill\Modules`, mỗi module một DWORD (0 Off, 1 Ẩn, 2 Ghim), thứ tự ô trong `Order` (REG_SZ, id cách nhau dấu phẩy). Id module: `wifi`, `bluetooth`, `volume`, `battery`, `clock`; thứ tự mặc định đúng như vậy.
- Cả 5 module 1b thuộc nhóm Lõi: chỉ Ẩn / Ghim (giá trị 0 đọc thành Ghim).
- Chữ hiển thị đúng như spec (bảng "Ô trong 1b", danh sách lệnh, menu `Bỏ ghim` · `Dời sang trái` · `Dời sang phải`, lỗi `Alt+Space đang bị app khác dùng`).
- Mỗi quyết định người build tự đưa ra: ghi một dòng `Ruling:` trong `.superpowers/sdd/2026-12-01-dashboard-modules/progress.md`.
- Shell: PowerShell (Git Bash lỗi fork). Không thoát WindyPill bằng `Stop-Process` (dùng event `Local\WindyPill.Quit`); không `cargo clean`; kiểm cảnh báo bằng `cargo check --release --all-targets`.
- Callback hệ thống bọc `worker::guard_callback`; không `f32::clamp` với cận tính ra (dùng `max().min()`).
- Chỗ spec không trả lời mà câu trả lời đổi thứ được build: dừng và hỏi Bill.

## Review Focus

1. **Gõ tiếng Việt có dấu với EVKey Telex vào ô tìm** ("âm lượng" gõ thành chuỗi phím Telex có Backspace tiêm). Người dùng kỳ vọng thấy đúng chữ có dấu và kết quả khớp. → Ô tìm dùng `TextField` + text capture của 1a; test Task 3 `search_field_takes_telex_backspace`.
2. **Alt+Space khi ô tìm đang nhận phím** (hook bàn phím đang bắt phím). Kỳ vọng: đóng dashboard, không gõ ký tự cách vào ô. → Hook text capture đã để tổ hợp có Alt đi qua (`keyhook.rs:371`), nên `WM_HOTKEY` vẫn tới; người build kiểm lại đoạn đó và ghi `Ruling:`; Bill thử tay (Task 7).
3. **Snapshot về sau khi dashboard đã đóng hoặc đã mở lại** (luồng phụ chậm). Kỳ vọng: không vẽ đè dữ liệu cũ. → Tag đóng dấu thế hệ `Panels::tag` (panels.rs:344); test Task 6 `stale_fill_is_dropped`.
4. **Giá trị registry hỏng** (`Order` có id lạ, trùng id, chuỗi rỗng, DWORD ngoài 0..=2). Kỳ vọng: vẫn mở được, về mặc định phần hỏng. → Test Task 1 `from_store_*`.
5. **Danh sách kết quả ngắn lại khi đang chọn hàng cuối** (gõ thêm chữ). Kỳ vọng: chọn về hàng đầu, Enter không chạy lệnh đã biến mất. → Test Task 3 `selection_resets_when_results_change`.

---

### Task 1: Kiểu module và registry thứ tự/mức

**Files:**
- Create: `crates/core/src/module/mod.rs`, `crates/core/src/module/registry.rs`
- Modify: `crates/core/src/lib.rs` (thêm `pub mod module;`)
- Test: `crates/core/tests/module_registry.rs`

**Interfaces:**
- Produces (`windypill_core::module`):
  - `pub struct ModuleId(pub &'static str);` (Copy, Eq, Hash, Debug) với hằng `WIFI`, `BLUETOOTH`, `VOLUME`, `BATTERY`, `CLOCK` và `pub const CORE: [ModuleId; 5]` theo thứ tự mặc định.
  - `pub enum ModuleLevel { Off, Hidden, Pinned }` với `fn to_dword(self) -> u32` (0/1/2) và `fn from_dword(v: u32) -> Option<Self>`.
  - `pub enum Group { Core, Optional }`; `pub fn group(id: ModuleId) -> Group` (cả 5 là `Core`).
  - `pub struct ModuleLayout` (Clone, PartialEq, Debug): `pub fn default_core() -> Self`; `pub fn from_store(values: &[(String, u32)], order: Option<&str>, known: &[ModuleId]) -> Self`; `pub fn to_store(&self) -> (Vec<(String, u32)>, String)`; `pub fn pinned(&self) -> Vec<ModuleId>`; `pub fn hidden(&self) -> Vec<ModuleId>`; `pub fn level(&self, id: ModuleId) -> ModuleLevel`; `pub fn pin(&mut self, id: ModuleId)` (về cuối danh sách ghim); `pub fn unpin(&mut self, id: ModuleId)`; `pub fn move_left(&mut self, id: ModuleId) -> bool`; `pub fn move_right(&mut self, id: ModuleId) -> bool`; `pub fn can_move(&self, id: ModuleId) -> (bool, bool)` (trái, phải, chỉ trong các ô đang ghim).

- [ ] **Step 1: Viết test thất bại** trong `crates/core/tests/module_registry.rs`:
  - `default_pins_core_in_order`: `pinned() == CORE`, `hidden()` rỗng.
  - `unpin_then_pin_goes_last`: bỏ ghim `VOLUME` → `pinned() == [WIFI, BLUETOOTH, BATTERY, CLOCK]`, `hidden() == [VOLUME]`; ghim lại → `[WIFI, BLUETOOTH, BATTERY, CLOCK, VOLUME]`.
  - `move_left_right_edges`: `move_left(WIFI) == false`, `move_right(CLOCK) == false`, `move_right(WIFI)` → `[BLUETOOTH, WIFI, …]`; `can_move(WIFI) == (false, true)`.
  - `store_roundtrip`: `to_store()` rồi `from_store` ra lại bằng nhau; `to_store().1 == "wifi,bluetooth,volume,battery,clock"`.
  - `from_store_unknown_and_duplicate_ids`: `order = "clock,zzz,clock,wifi"` → ghim `[CLOCK, WIFI, BLUETOOTH, VOLUME, BATTERY]` (id lạ và trùng bỏ, id thiếu thêm cuối theo `CORE`).
  - `from_store_bad_dword_and_off_for_core`: `("volume", 7)` → Ghim; `("battery", 0)` → Ghim (Lõi không có Off); `("wifi", 1)` → Ẩn.
  - `from_store_empty_order`: `Some("")` và `None` → `default_core()` cho thứ tự.
- [ ] **Step 2: Chạy** `cargo test -p windypill-core --test module_registry` — Expected: FAIL (module chưa có).
- [ ] **Step 3: Cài** các kiểu ở `module/mod.rs`, `ModuleLayout` ở `module/registry.rs`. Lưu nội bộ là `Vec<(ModuleId, ModuleLevel)>` theo thứ tự; `from_store` khớp id theo `known`, giá trị không đọc được → Ghim.
- [ ] **Step 4: Chạy** lại — Expected: PASS; `cargo test -p windypill-core` vẫn PASS.
- [ ] **Step 5: Commit** `feat(core): module ids, levels and dashboard layout registry`

### Task 2: Snapshot, 5 module lõi và tìm kiếm

**Files:**
- Create: `crates/core/src/module/core_modules.rs`, `crates/core/src/module/search.rs`
- Test: `crates/core/tests/module_search.rs`

**Interfaces:**
- Consumes: Task 1 (`ModuleId`, `CORE`); `PowerMode` (`panel/mod.rs:76`); glyph `wifi_svg`, `bluetooth_svg`, `volume_svg`, `battery_svg` (`glyphs.rs`).
- Produces:
  - `pub struct SysSnapshot { pub wifi_radio: Option<bool>, pub ssid: Option<String>, pub bt_present: bool, pub bt_radio: Option<bool>, pub bt_device: Option<String>, pub volume: Option<(u8, bool)>, pub battery: Option<(u8, bool)>, pub power_mode: Option<PowerMode>, pub date: (u8, u8, u8) }` (Clone, Default, Debug; `date` = (thứ 0=CN..6, ngày, tháng); `None` = chưa đọc xong).
  - `pub struct TileSpec { pub module: ModuleId, pub icon: String, pub title: String, pub subtitle: String }`.
  - `pub enum Cmd { Open(ModuleId), WifiRadio(bool), BtRadio(bool), Mute(bool), Power(PowerMode) }` (Clone, Copy, PartialEq, Debug).
  - `pub struct CommandSpec { pub cmd: Cmd, pub title: String, pub module_title: &'static str }`.
  - `pub fn tile(id: ModuleId, s: &SysSnapshot) -> Option<TileSpec>`; `pub fn commands(id: ModuleId, s: &SysSnapshot) -> Vec<CommandSpec>`; `pub fn title(id: ModuleId) -> &'static str` (`Wi-Fi`, `Bluetooth`, `Âm lượng`, `Pin`, `Đồng hồ`).
  - `pub fn fold(s: &str) -> String` (thường hoá, bỏ dấu tiếng Việt kể cả `đ`→`d`, bỏ `-` và khoảng trắng); `pub fn search(query: &str, cmds: &[CommandSpec]) -> Vec<CommandSpec>`.

- [ ] **Step 1: Viết test thất bại** `crates/core/tests/module_search.rs`:
  - `fold_strips_diacritics`: `fold("Âm lượng") == "amluong"`, `fold("Wi-Fi") == "wifi"`, `fold("Đồng hồ") == "dongho"`.
  - `tile_subtitles`: Wi-Fi `ssid=Some("NhaBill")` → `"NhaBill"`; `wifi_radio=Some(false)` → `"Tắt"`; radio bật, ssid `None` sau khi đọc xong (`wifi_radio=Some(true)`) → `"Chưa kết nối"`; `wifi_radio=None` → `"…"`. Âm lượng `(65,false)` → `"65%"`, `(65,true)` → `"Tắt tiếng"`. Pin `(82,true)` → `"82% · Đang sạc"`, `(82,false)` → `"82%"`. Đồng hồ `date=(2,1,12)` → `"Thứ Ba, 1/12"`, `(0,7,12)` → `"Chủ nhật, 7/12"`. Bluetooth: `bt_device=Some("AW-V80")` → tên; radio bật không thiết bị → `"Bật"`; tắt → `"Tắt"`.
  - `tiles_absent_without_hardware`: `bt_present=false` → `tile(BLUETOOTH) == None`; `battery=None` → `tile(BATTERY) == None`.
  - `commands_follow_state`: Wi-Fi radio bật → có `Tắt Wi-Fi`, không có `Bật Wi-Fi`; radio `None` → không có lệnh bật/tắt; mỗi module có `Mở <tên>`; Âm lượng không tắt tiếng → `Tắt tiếng`; Pin có `Chế độ pin: Tiết kiệm`, `Chế độ pin: Cân bằng`, `Chế độ pin: Hiệu năng cao` trừ chế độ đang dùng; `battery=None` → không có lệnh pin.
  - `search_ranks_prefix_first`: với danh sách `["Tắt Wi-Fi", "Mở Wi-Fi"]`, query `"mo wi"` → chỉ `"Mở Wi-Fi"`; query `"tat"` → `"Tắt Wi-Fi"` đứng đầu; query `"wifi"` → cả hai, giữ thứ tự gốc (cùng hạng "chứa giữa").
  - `search_matches_module_title`: query `"am luong"` khớp `Tắt tiếng` (khớp theo `module_title`), xếp sau lệnh khớp theo tên.
  - `search_empty_query_returns_empty`, `search_no_match_returns_empty`.
- [ ] **Step 2: Chạy** `cargo test -p windypill-core --test module_search` — Expected: FAIL.
- [ ] **Step 3: Cài.** Hạng: 0 = `fold(title)` bắt đầu bằng `fold(query)`; 1 = `fold(title)` chứa; 2 = `fold(module_title)` chứa; không khớp thì bỏ; sắp xếp ổn định theo hạng. Bảng bỏ dấu viết tay cho nguyên âm tiếng Việt (không thêm crate).
- [ ] **Step 4: Chạy** — Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): core module tiles, commands and diacritic-insensitive search`

### Task 3: Hàng mới, bố cục lưới và `DashboardModel`

**Files:**
- Modify: `crates/core/src/panel/widgets.rs:22-51` (thêm `Row::Search`, `Row::TileGrid`, `Row::Result`, cập nhật `Debug`), `crates/core/src/panel/layout.rs` (chiều cao + hit-test ba hàng mới), `crates/core/src/panel/mod.rs` (`PanelKind::Dashboard`; `EditKey::Up`, `EditKey::Down`; `PanelInput::Secondary(WidgetId)`, `PanelInput::TileMenuPick(TileCmd)`; `Action::OpenPanel(PanelKind)`, `Action::OpenDashboard`, `Action::TileMenu { module: ModuleId, left: bool, right: bool }`, `Action::SaveModules(ModuleLayout)`, `Action::Quick(Cmd)`; nhánh `Debug` tương ứng)
- Create: `crates/core/src/panel/dashboard.rs`, `crates/core/src/panel/back.rs`
- Test: `crates/core/tests/panel_dashboard.rs`, thêm vào `crates/core/tests/panel_layout.rs`

**Interfaces:**
- Consumes: Task 1, Task 2; `TextField` (`panel/text_field.rs`); `Notice`, `Deadline` (`panel/notice.rs`).
- Produces:
  - `Row::Search { id: WidgetId, placeholder: String, display: String, cursor: usize, focused: bool }` (cao 36 DIP).
  - `Row::TileGrid { tiles: Vec<Tile>, plus: Option<WidgetId> }`, `pub struct Tile { pub id: WidgetId, pub icon: String, pub title: String, pub subtitle: String }`; cao = n_hàng × 72 + (n_hàng − 1) × 8 DIP; mỗi ô (và ô `+`) là một vùng hit riêng; `PanelLayout::rect_of(id)` trả rect ô.
  - `Row::Result { id: WidgetId, title: String, module: String, selected: bool }` (cao 36 DIP).
  - `pub enum TileCmd { Unpin, MoveLeft, MoveRight }`.
  - `pub const TAG_FILL: u32`, `pub const TAG_QUICK: u32` (trong `panel/dashboard.rs`, giá trị chưa dùng ở `panels.rs`/`main.rs`; grep `TAG_` trước khi chọn).
  - `pub struct SnapshotFill { … }` = các trường `Option` của `SysSnapshot` đọc ở luồng phụ; `DashboardModel::posted(TAG_FILL, Box<SnapshotFill>)` gộp vào snapshot rồi dựng lại hàng.
  - `DashboardModel::new(snapshot: SysSnapshot, layout: ModuleLayout, focus_search: bool, hotkey_failed: bool) -> Self`.
  - `pub struct WithBack { … }`: `WithBack::new(inner: Box<dyn PanelModel>) -> Self`, cài `PanelModel` bằng cách chèn `Row::Link { id: BACK_ID, icon: back_svg(), title: "Dashboard" }` lên đầu và trả `Action::OpenDashboard` khi `Click(BACK_ID)`; mọi phương thức khác chuyển cho `inner`. `pub const BACK_ID: WidgetId = WidgetId(0xFFFF_FF00)`. `back_svg()` thêm vào `glyphs.rs` (mũi tên trái, cùng nét với `settings_svg`).

Hành vi `DashboardModel` (spec mục Hành vi):
- Rỗng query: hàng = `[Status lỗi hotkey nếu đang đếm ngược] + Search + TileGrid(pinned có tile) (+ plus khi hidden() không rỗng)`.
- Có query: `Search` + `Result` theo `search(query, tất cả lệnh của module không Off)`, hàng đầu `selected`; không kết quả → `Status { text: "Không tìm thấy", tone: Normal }`.
- Màn "+": `Header { title: "Thêm vào dashboard" }` + một `Item` mỗi module ẩn; bấm → `pin`, `SaveModules`, về lưới.
- `Click(ô)` → `Action::OpenPanel(kind)` (Wi-Fi→`Network`, Bluetooth→`Bluetooth`, Âm lượng→`Volume`, Pin→`Battery`); ô Đồng hồ → `Action::OpenSettings("ms-settings:dateandtime")`.
- `Click(Search)` → focus ô tìm. `Key(Escape)`: query không rỗng → xoá; rỗng (hoặc đang ở màn "+") → về lưới / `Action::Close`. `Key(Up/Down)` đổi hàng chọn (dừng ở đầu/cuối); `Key(Enter)` / `Click(Result)` chạy lệnh: `Cmd::Open(m)` như bấm ô; lệnh khác → `Action::Quick(cmd)`, hiện `Status { "Đang thực hiện…", Busy }`, `holds_open` = true.
- `posted(TAG_QUICK, Box<bool>)`: `true` → `Action::Close`; `false` → notice lỗi `Không thực hiện được` đếm ngược 3 s (như `notice.rs`), rồi về như trước.
- `Secondary(ô)` → `Action::TileMenu { module, left, right }` theo `can_move`; `TileMenuPick(cmd)` → đổi layout, `Action::SaveModules(layout)`.
- `hotkey_failed` → `Status { "Alt+Space đang bị app khác dùng", Error }` đếm ngược 3 s.
- `focused_input()` = `Some(search_id)` khi ô tìm có focus; `holds_open()` = query không rỗng hoặc lệnh nhanh đang chạy.

- [ ] **Step 1: Viết test thất bại** `crates/core/tests/panel_layout.rs`: `tile_grid_height_two_rows` (6 vùng → 2 hàng → 152 DIP ở scale 1), `tile_grid_hit_each_tile` (tâm từng ô trả đúng `WidgetId`, khe giữa ô trả `None`), `tile_grid_four_columns_width` (ô thứ 4 kết thúc tại 380 − 10 DIP), `dashboard_scrolls_over_max` (`Search` + 4 hàng ô > 360 DIP → `clamp_scroll` > 0).
- [ ] **Step 2: Viết test thất bại** `crates/core/tests/panel_dashboard.rs`: `grid_shows_pinned_tiles_and_plus`, `click_tile_opens_panel` (Wi-Fi → `OpenPanel(PanelKind::Network)`), `clock_tile_opens_date_settings`, `typing_shows_results_first_selected`, `escape_two_steps` (lần 1 xoá query, lần 2 `Close`), `up_down_enter_runs_selected` (Enter trên `Tắt Wi-Fi` → `Quick(Cmd::WifiRadio(false))`), `selection_resets_when_results_change`, `quick_ok_closes`, `quick_fail_shows_notice_then_clears` (tick 3000 ms), `holds_open_while_query_or_busy`, `secondary_on_first_tile_menu_left_disabled`, `tile_menu_unpin_saves_layout`, `plus_screen_pins_hidden`, `hotkey_failed_status_counts_down`, `fill_updates_subtitles` (posted `TAG_FILL` với `ssid=Some("NhaBill")` → ô Wi-Fi dòng phụ `NhaBill`), `search_field_takes_telex_backspace` (`Char('a')`,`Key(Backspace)`,`Char('â')` → query `"â"`), `back_wrapper_prepends_link_and_returns_open_dashboard`.
- [ ] **Step 3: Chạy** `cargo test -p windypill-core --test panel_dashboard --test panel_layout` — Expected: FAIL.
- [ ] **Step 4: Cài** hàng mới + layout (theo mẫu `Row::Segmented`/`action_rects` ở `layout.rs:75`), `DashboardModel`, `WithBack`. Sửa mọi `match` trên `Row`, `Action`, `PanelInput`, `EditKey`, `PanelKind` cho tới khi `cargo check --workspace --all-targets` sạch. Ở app/render không dùng `todo!`: `Action` mới trong `Panels::run` đẩy vào `self.actions`, hàng mới trong `panel_draw.rs` tạm không vẽ gì (Task 4 vẽ, Task 6 nối).
- [ ] **Step 5: Chạy** `cargo test --workspace` — Expected: PASS.
- [ ] **Step 6: Commit** `feat(core): dashboard model, tile grid rows and back wrapper`

### Task 4: Vẽ hàng mới và vùng hàng 1 khi bảng mở

**Files:**
- Modify: `crates/render/src/panel_draw.rs:158-190` (vẽ `Search`, `TileGrid`, `Result`; `icon_sources` gom icon ô), `crates/render/src/island.rs:280` (`VK_UP`/`VK_DOWN` → `EditKey::Up/Down`), `crates/render/src/island.rs:1184-1190` (chuột phải trên `Hit::Panel(id)` → `Out::Input(PanelInput::Secondary(id))`), `crates/core/src/geometry.rs:335-411` (thêm `Hit::PanelHead`: trong `PillState::Panel(_)`, điểm trong hàng 1 không trúng icon → `PanelHead`; phần dưới vẫn `PanelBody`), `crates/render/src/island.rs` (`PanelHead` chuột phải → menu island như `Pill`, chuột trái → `Out::Hit`)
- Test: `crates/core/tests/geometry.rs`, test đơn vị trong `panel_draw.rs` (`icon_sources`)

**Interfaces:**
- Consumes: Task 3 (`Row::Search/TileGrid/Result`, `PanelInput::Secondary`, `EditKey::Up/Down`).
- Produces: `Hit::PanelHead`; app nhận `Ev::Hit(Hit::Pill | Hit::PanelHead, MouseButton::Left, ..)`.

- [ ] **Step 1: Viết test thất bại**: `geometry.rs` `panel_head_vs_body` (điểm giữa hàng 1, không icon → `PanelHead`; điểm dưới hàng 1 → `PanelBody`; icon hệ thống vẫn `System(i)`); `panel_draw.rs` `icon_sources_collects_tile_icons`.
- [ ] **Step 2: Chạy** `cargo test -p windypill-core --test geometry` và `cargo test -p windypill-render` — Expected: FAIL.
- [ ] **Step 3: Cài.** Ô tìm vẽ như ô nhập (`input` ở `panel_draw.rs:437`) bỏ nút mắt/gửi; con trỏ chỉ khi `focused`. Ô lưới: nền trắng 8%, hover trắng 14% (`highlight`), icon 20 DIP ở trên, tên 13 DIP, dòng phụ 11 DIP trắng 62%, chữ dài cắt `…`. Ô `+`: chỉ glyph `+`. `Result`: tên trái 13 DIP, tên module phải 62%, nền nhấn `#0A84FF` 30% khi `selected`.
- [ ] **Step 4: Chạy** `cargo test --workspace` — Expected: PASS; `cargo check --release --all-targets` 0 cảnh báo.
- [ ] **Step 5: Commit** `feat(render): draw dashboard rows, panel head hit area, arrow keys`

### Task 5: Platform — lưu module, Alt+Space, SSID, menu ô

**Files:**
- Modify: `crates/platform/src/settings.rs` (thêm `load_modules`, `save_modules`), `crates/platform/src/wlan.rs` (thêm `current_ssid`), `crates/platform/src/context_menu.rs` (thêm `show_tile_menu`), `crates/platform/src/lib.rs`
- Create: `crates/platform/src/hotkey.rs`
- Test: `crates/platform/tests/modules_store.rs`

**Interfaces:**
- Consumes: Task 1 (`ModuleLayout::from_store/to_store`, `CORE`), Task 3 (`TileCmd`).
- Produces:
  - `pub fn load_modules() -> ModuleLayout` (đọc `HKCU\Software\WindyPill\Modules`; khoá thiếu → `default_core()`); `pub fn save_modules(l: &ModuleLayout) -> Result<(), String>`; test dùng khoá con riêng qua `pub fn load_modules_from(subkey: &str)` / `save_modules_to(subkey: &str, …)`, xoá khoá sau test.
  - `pub fn register_dashboard_hotkey(hwnd: HWND) -> bool` (`RegisterHotKey(hwnd, DASHBOARD_HOTKEY_ID, MOD_ALT | MOD_NOREPEAT, VK_SPACE)`, log lỗi); `pub const DASHBOARD_HOTKEY_ID: i32 = 0x5750`; `pub fn unregister_dashboard_hotkey(hwnd: HWND)`.
  - `pub fn current_ssid() -> Option<String>` (mở `WlanOpenHandle` ngắn, `WlanQueryInterface(wlan_intf_opcode_current_connection)` trên giao diện đầu tiên đang nối, đóng handle; SSID đọc lossy như 1a).
  - `pub fn show_tile_menu(owner: HWND, x: i32, y: i32, left: bool, right: bool) -> Option<TileCmd>` (menu `Bỏ ghim` · `Dời sang trái` · `Dời sang phải`, mục không làm được `MF_GRAYED`; theo mẫu `show_island_menu` ở `context_menu.rs:61`).

- [ ] **Step 1: Viết test thất bại** `crates/platform/tests/modules_store.rs`: `save_then_load_roundtrip` (bỏ ghim `volume`, dời `clock` lên đầu, lưu, đọc lại bằng), `missing_key_gives_default`.
- [ ] **Step 2: Chạy** `cargo test -p windypill-platform --test modules_store` — Expected: FAIL.
- [ ] **Step 3: Cài** bốn phần trên. `current_ssid` chạy được ở luồng phụ, không giữ handle.
- [ ] **Step 4: Chạy** `cargo test --workspace` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(platform): module layout store, Alt+Space hotkey, current SSID, tile menu`

### Task 6: Nối dashboard vào app

**Files:**
- Create: `apps/windypill/src/dashboard.rs` (dựng snapshot, đọc fill ở luồng phụ, chạy lệnh nhanh)
- Modify: `apps/windypill/src/main.rs` (Ev mới `DashboardKey`; `WM_HOTKEY` trong message hook gần `main.rs:1001` → `push(Ev::DashboardKey)`; `Ev::Hit(Hit::Pill | Hit::PanelHead, MouseButton::Left, ..)` trước nhánh `Ev::Hit(..) => {}` ở `main.rs:704`; đăng ký hotkey sau khi tạo island, huỷ khi thoát; xử lý `Action` mới lấy từ `panels.take_actions()` như `SetVolume`), `apps/windypill/src/panels.rs` (`Panels::run` ở `panels.rs:734` chuyển `OpenPanel`, `OpenDashboard`, `TileMenu`, `SaveModules`, `Quick` sang `self.actions`; thêm `pub fn open_sys_with_back(&mut self, panel: SysPanel, view: &mut impl PanelView)` bọc model bằng `WithBack`)
- Test: test đơn vị trong `panels.rs` (dùng `FakeView` sẵn có ở `panels.rs:936`)

**Interfaces:**
- Consumes: Task 1–5.
- Produces:
  - `dashboard::initial_snapshot(bt_present: bool) -> SysSnapshot` (đồng bộ, rẻ: `sysstatus::battery()`, ngày giờ local; còn lại `None`).
  - `dashboard::read_fill() -> SnapshotFill` (luồng phụ: `radios::radio_state` Wi-Fi/BT, `wlan::current_ssid`, thiết bị BT `connected` đầu tiên từ `bluetooth::paired_devices`, `audio::master`, `power::power_mode`).
  - `dashboard::run_quick(cmd: Cmd) -> bool` (luồng phụ: `radios::set_radio`, `audio::set_mute`, `power::set_power_mode`; `Err` → log, `false`).
  - Hành vi app: `toggle_dashboard(focus_search: bool)`: dashboard đang mở → đóng; khác → nếu hotkey chưa đăng ký thì thử lại, rồi `panels.toggle_with(PanelKind::Dashboard, || DashboardModel::new(initial_snapshot, layout.clone(), focus_search, hotkey_failed))` và `run_in_background(hwnd, panels.tag(TAG_FILL), read_fill)`. Bấm trái `Pill`/`PanelHead` → `toggle_dashboard(false)`; `Ev::DashboardKey` → `toggle_dashboard(true)`. `OpenPanel(k)` → `panels.open_sys_with_back(SysPanel từ k)`; `OpenDashboard` → mở lại dashboard (không bật focus). `TileMenu` → `show_tile_menu` tại con trỏ, chọn → `panels.input(PanelInput::TileMenuPick(cmd))`. `SaveModules(l)` → `save_modules`, giữ `l` trong app. `Quick(cmd)` → `run_in_background(hwnd, panels.tag(TAG_QUICK), move || run_quick(cmd))`.
  - Mở bảng hệ thống bằng icon (`click_system`) giữ nguyên, không có nút ←.

- [ ] **Step 1: Viết test thất bại** trong `panels.rs`: `stale_fill_is_dropped` (mở dashboard, mở lại, posted `TAG_FILL` gắn thế hệ cũ → không đổi hàng), `open_with_back_has_back_row` (hàng đầu là `Row::Link` id `BACK_ID`), `back_click_emits_open_dashboard`, `quick_action_goes_to_app_actions`.
- [ ] **Step 2: Chạy** `cargo test -p windypill` — Expected: FAIL.
- [ ] **Step 3: Cài** theo Interfaces. Layout module đọc một lần lúc khởi động (`load_modules`).
- [ ] **Step 4: Chạy** `cargo test --workspace` PASS; `cargo build --release` và `cargo check --release --all-targets` 0 cảnh báo.
- [ ] **Step 5: Commit** `feat(app): dashboard on pill click and Alt+Space, tiles open panels, quick commands`

### Task 7: Kiểm chứng và bàn giao

**Files:**
- Create: `.superpowers/sdd/2026-12-01-dashboard-modules/manual-test-final.md` (≤ 15 điểm), `docs/spike/dashboard-modules-results.md`
- Modify: `HANDOFF.md` (skill handoff)

- [ ] **Step 1:** `cargo test --workspace` PASS; `cargo build --release` 0 cảnh báo; mở bản release cho Bill bằng `& explorer.exe <exe>`.
- [ ] **Step 2:** Viết danh sách thử tay cho Bill gồm: mở bằng chuột (thân viên thuốc lúc Expanded và hàng 1 khi bảng khác đang mở); Alt+Space mở và đóng (cả khi ô tìm có focus); Alt+Space khi PowerToys Run còn chạy (thấy lỗi, chuột vẫn mở; thoát PowerToys rồi mở lại thì Alt+Space chạy); gõ "âm lượng" với EVKey; ↑/↓/Enter chạy `Tắt Wi-Fi` rồi `Bật Wi-Fi`; `Tắt tiếng`; đổi chế độ pin; ô Wi-Fi → bảng Wi-Fi → ← về dashboard; ô Đồng hồ mở Settings ngày giờ; bỏ ghim Âm lượng, ghim lại qua `+`, dời ô, khởi động lại WindyPill vẫn giữ; Esc hai bước; rời chuột khi ô tìm có chữ không đóng; DPI 100%/150%; `measure.ps1 -Minutes 10 -BaselineProcess explorer` mã thoát 0.
- [ ] **Step 3:** Sau khi Bill thử: ghi kết quả, `Ruling:` quan trọng, việc còn lại vào `docs/spike/dashboard-modules-results.md`; cập nhật `HANDOFF.md`.
- [ ] **Step 4: Commit** `docs: dashboard modules verification results`

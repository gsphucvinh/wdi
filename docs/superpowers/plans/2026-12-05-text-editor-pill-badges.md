# Cửa sổ soạn chữ + icon pill sang trái — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Image to text và Text Transform mở cửa sổ soạn chữ thay vì đè clipboard; icon app trên pill đóng sang trái đồng hồ.

**Architecture:** Logic thuần (xuống dòng, đổi kiểu đoạn chọn, hình học pill, thứ tự cụm app) ở `crates/core`; cửa sổ RichEdit modeless ở `crates/platform/src/editor.rs`, chạy trên vòng message chính; `main.rs` chỉ nối.

**Tech Stack:** Rust, `windows` 0.62.2, RichEdit 4.1 (`msftedit.dll`), Direct2D.

**Spec:** `docs/superpowers/specs/2026-12-05-text-editor-pill-badges-design.md`

## Global Constraints

- 0 request mạng; lúc nghỉ 0 timer; không ghi đĩa / log nội dung chữ; `msftedit.dll` chỉ nạp khi mở cửa sổ lần đầu.
- Chuỗi UI đúng spec: `Image to text`, `Text Transform`, `ABC`, `abc`, `Abc Abc`, `Abc.`, `Copy tất cả`, `Đã copy vào clipboard`, `Không copy được`, `Clipboard không có chữ`, `Cắt`, `Copy`, `Dán`, `Chọn tất cả`.
- Làm trên `feat/1c-modules`, không commit (Bill bảo mới commit); file nguồn CRLF (`plain_text.rs` LF).
- Build `--target-dir target-1e`; thoát app bằng event `Local\WindyPill.Quit`; không `Stop-Process`, không `cargo clean`.

## Review Focus

- Mở kết quả mới khi cửa sổ đang mở và đã sửa: nội dung thay hẳn, undo không kéo lại bản cũ, không có cửa sổ thứ hai.
- OCR xong khi người dùng đã sang app khác: cửa sổ vẫn hiện ra trước (topmost), không nằm khuất.
- Dán vào Word từ cửa sổ: chỉ chữ thuần, không mang màu chữ nền tối.
- Chữ nhiều dòng / tiếng Việt / emoji: xuống dòng và vị trí bôi đen đúng sau khi đổi kiểu.
- Thoát app khi cửa sổ đang mở: huỷ cửa sổ trước khi vòng lặp dọn, không panic.

---

### Task 1: Icon pill đóng sang trái đồng hồ

**Files:**
- Modify: `crates/core/src/geometry.rs` (vùng huy hiệu, `clock_rect_for`)
- Modify: `crates/core/src/panel/dashboard.rs` (thêm `cluster_order`)
- Modify: `crates/render/src/gfx.rs` (vẽ huy hiệu), `apps/windypill/src/main.rs` (`refresh_apps_cluster`)
- Test: `crates/core/tests/geometry.rs`, `crates/core/tests/panel_dashboard.rs`

**Interfaces — Produces:**
- `BADGE_LEFT_PAD_DIP: f32 = CONTENT_PAD_DIP` (thay `BADGE_RIGHT_PAD_DIP`)
- `badge_slot(index, count, idle, scale) -> Rect` — từ trái: `pill.left + pad + index * pitch`
- `badge_divider_x(count, idle, scale) -> i32` — sau icon cuối `BADGE_DIVIDER_PAD_DIP`
- `clock_dx_dip(badges_ext: f32, timer_ext: f32) -> f32` = `(badges_ext - timer_ext) / 2.0`; `clock_rect_for` dùng nó (nhân `scale`, giữ hệ số `1 - u`)
- `cluster_order(apps: &[String], badge_keys: &[String]) -> Vec<usize>`

- [ ] **Step 1: Test fail** — thay `badge_slots_sit_right_of_clock_inside_idle_pill`:

```rust
#[test]
fn badge_slots_sit_left_of_clock_inside_idle_pill() {
    use windypill_core::geometry::{badge_divider_x, badge_ext_for, badge_slot, clock_dx_dip, pill_rect, shape_idle, Shape, CONTENT_PAD_DIP};
    let ext = badge_ext_for(2);
    let idle = Shape { w: 84.0 + ext, ..shape_idle() };
    let pill = pill_rect(idle, 1.0, true).0;
    let (a, b) = (badge_slot(0, 2, idle, 1.0), badge_slot(1, 2, idle, 1.0));
    assert_eq!(a.left, pill.left as i32 + CONTENT_PAD_DIP as i32);
    assert_eq!(b.left - a.left, 24);
    let div = badge_divider_x(2, idle, 1.0);
    // Vạch ngăn sau icon cuối và trước chữ giờ (nửa rộng 24 DIP quanh tâm đồng hồ).
    let clock_mid = (pill.left + pill.right) / 2.0 + clock_dx_dip(ext, 0.0);
    assert!(div >= b.right && (div as f32) < clock_mid - 24.0);
    assert_eq!(clock_dx_dip(0.0, 58.0), -29.0);
    assert_eq!(clock_dx_dip(0.0, 0.0), 0.0);
}
```

và trong `panel_dashboard.rs`:

```rust
#[test]
fn apps_with_notifications_lead_the_cluster() {
    use windypill_core::panel::dashboard::cluster_order;
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(cluster_order(&s(&["a", "b", "c", "d"]), &s(&["c", "a"])), vec![2, 0, 1, 3]);
    assert_eq!(cluster_order(&s(&["a", "b"]), &s(&["gone"])), vec![0, 1]);
    assert_eq!(cluster_order(&s(&[]), &s(&["a"])), Vec::<usize>::new());
}
```

- [ ] **Step 2:** `cargo test -p windypill-core --test geometry --test panel_dashboard --target-dir target-1e` → lỗi biên dịch (thiếu `clock_dx_dip`, `cluster_order`).
- [ ] **Step 3: Cài đặt.** `badge_slot_row`, `badge_divider_x_row`, `row_has_badges` cùng test `row_badges_...`: xoá nếu `Grep` xác nhận không còn nơi gọi trong `src`. Trong `gfx.rs`, ô và vạch huy hiệu tính theo hình đang vẽ `f.shape` (không phải `f.idle`) về ngang, dọc vẫn hàng 1, để icon đi theo mép trái khi pill giãn và trùng chỗ với cụm app; mờ dần như cũ. Hit-test idle (`island.rs::badge_index`) giữ nguyên. `refresh_apps_cluster` sắp `apps` theo `cluster_order(keys, &self.badge_keys)` trước khi dựng `cluster_keys` và `items`.
- [ ] **Step 4:** chạy lại lệnh ở Step 2 và `cargo test -p windypill-core --target-dir target-1e` → pass.

### Task 2: Core cho cửa sổ soạn chữ

**Files:**
- Create: `crates/core/src/editor_text.rs`, `crates/core/tests/editor_text.rs`
- Modify: `crates/core/src/lib.rs`, `module/core_modules.rs`, `panel/dashboard.rs`, `panel/mod.rs`
- Modify: `apps/windypill/src/main.rs` (bỏ `TAG_TEXT_EMPTY`)
- Test: `crates/core/tests/{panel_dashboard,module_search}.rs`

**Interfaces — Produces:**
- `editor_text::to_lf(s: &str) -> String` (`\r\n` và `\r` → `\n`)
- `editor_text::to_crlf(s: &str) -> String` (mọi kiểu xuống dòng → `\r\n`)
- `editor_text::recase(s: &str, case: TextCase) -> String` — đổi kiểu trên bản `\n`, trả bản `\r` (dạng RichEdit)
- Action `TransformClipboard(TextCase)` giữ nguyên tên; model phát `[TransformClipboard(c), Close]`

- [ ] **Step 1: Test fail**

```rust
use windypill_core::editor_text::*;
use windypill_core::module::TextCase;

#[test]
fn line_endings_normalise_both_ways() {
    assert_eq!(to_lf("a\r\nb\rc\nd"), "a\nb\nc\nd");
    assert_eq!(to_crlf("a\r\nb\rc\nd"), "a\r\nb\r\nc\r\nd");
}

#[test]
fn recase_keeps_richedit_line_breaks() {
    assert_eq!(recase("xin chào\rviệt nam", TextCase::Sentence), "Xin chào\rViệt nam");
    assert_eq!(recase("đã 🙂 ok", TextCase::Upper), "ĐÃ 🙂 OK");
}
```

Trong `panel_dashboard.rs`, viết lại `text_transform_sheet_applies_case_and_flashes_done` thành `text_transform_sheet_sends_case_and_closes`: bấm `TF_UPPER` → `vec![Action::TransformClipboard(TextCase::Upper), Action::Close]`; với `clip: ClipState::NoText` mở màn thì nút mờ, có dòng `không có chữ`, bấm `TF_LOWER` rỗng. Bỏ `TAG_TEXT_EMPTY` khỏi `dashboard_tags_are_distinct`. Đổi mọi chuỗi `Trích chữ` (tiêu đề ô) trong test thành `Image to text`; trong `module_search.rs` lệnh OCR là `Image to text · Trích chữ (OCR)` và thêm assert tìm `trich chu`, `ocr`, `image` đều trả `Cmd::Open(OCR)` đầu danh sách lệnh.

- [ ] **Step 2:** `cargo test -p windypill-core --target-dir target-1e` → fail.
- [ ] **Step 3: Cài đặt.** Bỏ `ClipState::Done`, `TEXT_DONE_SVG`, `plain_done`, `TAG_TEXT_EMPTY`. Lệnh tìm kiếm đổi kiểu chữ cũng đi qua `transform_cmd` nên cũng đóng dashboard (nếu đường đó đã tự đóng thì không phát `Close` hai lần — test hiện có quyết định).
- [ ] **Step 4:** `cargo test -p windypill-core --target-dir target-1e` → pass.

### Task 3: Cửa sổ soạn chữ và nối app

**Files:**
- Create: `crates/platform/src/editor.rs`, `crates/platform/tests/editor.rs`
- Modify: `crates/platform/src/{lib.rs,plain_text.rs}`, `crates/platform/Cargo.toml` (feature `Win32_UI_Controls_RichEdit`, `Win32_UI_Controls`)
- Modify: `apps/windypill/src/main.rs`

**Interfaces:**
- Consumes: `editor_text::{to_lf, to_crlf, recase}`, `keyhook::tap_mask_key`, `plain_text::set`, `toast::show`, `trim_working_set`.
- Produces:
  - `editor::show(title: &str, text: &str) -> bool` — tạo hoặc dùng lại cửa sổ duy nhất; thay chữ, xoá undo; đưa lên trước
  - `editor::close()`; `editor::is_open() -> bool`
  - `editor::text() -> Option<String>` (CRLF); `editor::select(start: usize, end: usize)` (đơn vị UTF-16 của RichEdit); `editor::apply(case: TextCase)`; `editor::undo()`
  - `plain_text::get() -> Option<String>`; bỏ `plain_text::transform` nếu hết nơi gọi

- [ ] **Step 1: Test fail** (`#[ignore]` vì tạo cửa sổ thật; một test, chạy tuần tự trong một luồng)

```rust
#[test]
#[ignore = "tạo cửa sổ thật"]
fn editor_replaces_content_recases_selection_and_undoes() {
    use windypill_core::module::TextCase;
    use windypill_platform::editor;
    assert!(editor::show("Image to text", "xin chào\nviệt nam"));
    assert_eq!(editor::text().as_deref(), Some("xin chào\r\nviệt nam"));
    editor::select(0, 3);
    editor::apply(TextCase::Upper);
    assert_eq!(editor::text().as_deref(), Some("XIN chào\r\nviệt nam"));
    editor::undo();
    assert_eq!(editor::text().as_deref(), Some("xin chào\r\nviệt nam"));
    editor::select(0, 0);
    editor::apply(TextCase::Upper);
    assert_eq!(editor::text().as_deref(), Some("XIN CHÀO\r\nVIỆT NAM"));
    assert!(editor::show("Text Transform", "mới"));
    editor::undo();
    assert_eq!(editor::text().as_deref(), Some("mới"));
    editor::close();
    assert!(!editor::is_open() && editor::text().is_none());
}
```

- [ ] **Step 2:** `cargo test -p windypill-platform --test editor --target-dir target-1e -- --include-ignored` → lỗi biên dịch.
- [ ] **Step 3: Cài đặt `editor.rs`.** Nạp `msftedit.dll` (một lần), class `RICHEDIT50W`; `EM_SETTEXTMODE` `TM_PLAINTEXT | TM_MULTILEVELUNDO` khi còn rỗng; `EM_EXLIMITTEXT` đủ lớn; `EM_SETBKGNDCOLOR` + `EM_SETCHARFORMAT` nền tối chữ sáng, Segoe UI 11 pt; thanh tiêu đề tối (`DWMWA_USE_IMMERSIVE_DARK_MODE`). Năm nút owner-draw ở hàng dưới. Cửa sổ `WS_OVERLAPPEDWINDOW` + `WS_EX_TOPMOST`, 560×360 DIP, giữa vùng làm việc của màn hình có con trỏ; `WM_SIZE` / `WM_DPICHANGED` bố cục lại. `Esc` và chuột phải bắt qua `EM_SETEVENTMASK` (`ENM_KEYEVENTS | ENM_MOUSEEVENTS` → `EN_MSGFILTER`); menu chuột phải dùng menu Win32 thường. Đưa lên trước: `SetForegroundWindow`, nếu không được thì `tap_mask_key` rồi thử lại (như `overlay.rs`). `WM_DESTROY` xoá trạng thái và `trim_working_set`. Callback bọc `worker::guard_callback`.
- [ ] **Step 4:** chạy lại lệnh Step 2 → 1 pass.
- [ ] **Step 5: Nối app.** `text_extracted` `Ok(Some(text))` → `editor::show("Image to text", &text)` (không ghi clipboard; lỗi tạo cửa sổ → toast `Không đọc được`); toast OCR khác dùng tiêu đề `Image to text`. `Action::TransformClipboard(case)` → `plain_text::get()`: có chữ → `editor::show("Text Transform", &case.apply(&to_lf(&s)))`, không → toast `Clipboard không có chữ`. `editor::close()` trên đường thoát trước khi dọn island.
- [ ] **Step 6:** `cargo test --workspace --no-fail-fast --target-dir target-1e` → 0 failed.

### Task 4: Tài liệu, build, thử tay

**Files:** Create `docs/spike/manual-test-editor-pill.md`; modify `docs/spike/manual-test-ocr-color.md`, `HANDOFF.md`

- [ ] **Step 1:** viết ≤ 16 điểm thử tay phủ spec và Review Focus; sửa các điểm 1–7 của `manual-test-ocr-color.md` theo hành vi mới.
- [ ] **Step 2:** thoát app, `cargo build --release --target-dir target-1e` → exit 0, mở lại app → tiến trình đang chạy.
- [ ] **Step 3:** cập nhật `HANDOFF.md` (trạng thái, quyết định, việc tiếp theo).

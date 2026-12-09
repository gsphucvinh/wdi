# Lấy màu + Trích chữ Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Thay Color Picker và Text Extractor của PowerToys bằng hai công cụ trong WindyPill, OCR đọc được tiếng Việt có dấu.

**Architecture:** Logic thuần (định dạng màu, lịch sử, tiền xử lý ảnh, khung dữ liệu pipe) ở `crates/core`; chụp màn hình GDI, cửa sổ phủ modal và OCR ở `crates/platform`; `apps/windypill` nối phím, ô và toast. OCR chạy trong tiến trình con `windypill.exe --ocr` gọi `tesseract50.dll` qua C API rồi thoát.

**Tech Stack:** Rust, crate `windows` 0.62.2, GDI, Tesseract 5 (DLL từ gói NuGet `Tesseract` 5.2.0), `tessdata_fast`.

**Spec:** `docs/superpowers/specs/2026-12-04-color-picker-ocr-design.md`

## Global Constraints

- Windows 10; 0 request mạng; lúc nghỉ 0 timer và không thêm RAM đáng kể (DLL OCR không nạp vào tiến trình chính).
- Ảnh chụp chỉ ở RAM, không ghi đĩa; không log chữ đọc được, nội dung clipboard.
- Chuỗi hiển thị đúng nguyên văn: `Trích chữ`, `Lấy màu`, `Lịch sử màu`, `Đã copy vào clipboard`, `Không thấy chữ`, `Không đọc được`, `Thiếu bộ OCR`.
- HEX copy: 6 chữ số chữ thường, không `#`. Lịch sử: 10 màu, chỉ trong RAM.
- Khung nhỏ hơn 8×8 px = huỷ. Tiến trình con quá 15 giây thì tắt.
- Không commit file nhị phân. **Chỉ commit khi Bill bảo**; cuối mỗi task chỉ chạy test.
- File nguồn CRLF (riêng `plain_text.rs` LF). Build/test bằng PowerShell với `--target-dir target-1e`; thoát app bằng event `Local\WindyPill.Quit`, không `Stop-Process`.
- `TAG_*` trong `panel/dashboard.rs` không trùng; callback hệ thống bọc `worker::guard_callback`; không `f32::clamp` với cận tính ra.

## Review Focus

1. WindyPill nằm trong đường dẫn có chữ Việt hoặc khoảng trắng → OCR vẫn chạy (Task 4: đặt thư mục làm việc là `ocr\`, truyền datapath `.`).
2. Bấm phím tắt lần nữa khi cửa sổ phủ đang mở, hoặc khi lượt OCR trước chưa xong → bị bỏ qua, không chồng hai lớp (Task 5).
3. Cửa sổ phủ không lấy được focus (gọi từ ô trên island) → chuột phải vẫn huỷ, không kẹt màn hình đứng hình; mất kích hoạt cũng huỷ (Task 5).
4. Màn hình phụ có toạ độ âm hoặc khác DPI → khung chọn và màu lấy đúng pixel (Task 1 test, Task 5).
5. PowerToys bắt phím bằng hook bàn phím nên `RegisterHotKey` vẫn thành công mà phím không tới WindyPill → người dùng phải thấy cách xử lý (Task 6, điểm thử tay).

---

### Task 1: Logic thuần cho màu, vùng chọn, ảnh OCR

**Files:**
- Create: `crates/core/src/screen_tools.rs`; Modify: `crates/core/src/lib.rs`
- Test: `crates/core/tests/screen_tools.rs`

**Interfaces (Produces):**
- `struct Rgb { pub r: u8, pub g: u8, pub b: u8 }` (Copy, Eq) với `hex()`, `rgb()`, `hsl() -> String`
- `struct ColorHistory` (Default, Clone): `push(&mut self, Rgb)`, `items(&self) -> &[Rgb]` (mới nhất đầu); `const HISTORY_MAX: usize = 10`
- `struct PxRect { x: i32, y: i32, w: u32, h: u32 }`; `fn selection(a: (i32, i32), b: (i32, i32)) -> Option<PxRect>`
- `struct Gray { w: u32, h: u32, px: Vec<u8> }`
- `fn prepare_for_ocr(bgra: &[u8], w: u32, h: u32) -> Gray`
- `fn encode_request(img: &Gray) -> Vec<u8>`; `fn decode_request(bytes: &[u8]) -> Option<Gray>`
- `fn clean_text(raw: &str) -> Option<String>`

- [ ] **Step 1: Viết test**

```rust
#[test] fn formats_match_powertoys() {
    let c = Rgb { r: 0x1a, g: 0x2b, b: 0x3c };
    assert_eq!((c.hex(), c.rgb(), c.hsl()), ("1a2b3c".into(), "rgb(26, 43, 60)".into(), "hsl(210, 40%, 17%)".into()));
    assert_eq!(Rgb { r: 255, g: 255, b: 255 }.hsl(), "hsl(0, 0%, 100%)");
}
#[test] fn history_keeps_ten_newest_without_duplicates() {
    let mut h = ColorHistory::default();
    for i in 0..12 { h.push(Rgb { r: i, g: 0, b: 0 }); }
    h.push(Rgb { r: 5, g: 0, b: 0 });
    assert_eq!(h.items().len(), 10);
    assert_eq!(h.items()[0].r, 5);
    assert_eq!(h.items().iter().filter(|c| c.r == 5).count(), 1);
}
#[test] fn selection_normalizes_and_rejects_tiny() {
    assert_eq!(selection((10, 5), (-90, -45)), Some(PxRect { x: -90, y: -45, w: 100, h: 50 }));
    assert_eq!(selection((0, 0), (7, 100)), None);
    assert!(selection((0, 0), (8, 8)).is_some());
}
#[test] fn ocr_image_is_doubled_and_dark_is_inverted() {
    let dark = [20u8, 20, 20, 255].repeat(16);
    let g = prepare_for_ocr(&dark, 4, 4);
    assert_eq!((g.w, g.h, g.px.len()), (8, 8, 64));
    assert!(g.px.iter().all(|&p| p == 235));
    let light = [250u8, 250, 250, 255].repeat(16);
    assert!(prepare_for_ocr(&light, 4, 4).px.iter().all(|&p| p == 250));
}
#[test] fn request_roundtrip_and_truncated() {
    let img = Gray { w: 3, h: 2, px: vec![1, 2, 3, 4, 5, 6] };
    let b = encode_request(&img);
    assert_eq!(decode_request(&b).map(|g| (g.w, g.h, g.px)), Some((3, 2, img.px.clone())));
    assert!(decode_request(&b[..b.len() - 1]).is_none());
    assert!(decode_request(&[0xff; 8]).is_none());
}
#[test] fn text_cleanup_keeps_line_breaks() {
    assert_eq!(clean_text("Một  \n\n Hai\n\x0c"), Some("Một\r\n Hai".into()));
    assert_eq!(clean_text(" \n\x0c\n"), None);
}
```

- [ ] **Step 2:** Run `cargo test -p windypill-core --test screen_tools --target-dir target-1e` → FAIL (module chưa có).
- [ ] **Step 3: Viết `screen_tools.rs`.** Xám = `(77r + 150g + 29b) >> 8`; đảo (`255 - v`) khi trung bình ảnh < 128; phóng ×2 bằng Catmull-Rom (bài thử dùng bicubic). Khung pipe: `w: u32 LE`, `h: u32 LE`, `w*h` byte; từ chối khi tràn số hoặc quá 64 triệu pixel. `clean_text`: cắt khoảng trắng cuối dòng và `\x0c`, bỏ dòng trống, nối `\r\n`.
- [ ] **Step 4:** Chạy lại lệnh Step 2 → PASS.

### Task 2: Hai ô, lệnh tìm và Action

**Files:**
- Modify: `crates/core/src/module/{registry,mod,core_modules}.rs`, `crates/core/src/panel/{mod,dashboard}.rs`, `apps/windypill/src/panels.rs` (match đủ nhánh)
- Test: `crates/core/tests/{module_registry,module_search,panel_dashboard}.rs`

**Interfaces (Produces):**
- `pub const OCR: ModuleId = ModuleId("ocr")`, `pub const PICKCOLOR: ModuleId = ModuleId("pickcolor")`; `CORE: [ModuleId; 16]`, hai id nối cuối theo thứ tự đó
- `SysSnapshot.ocr_ready: bool`; `Cmd::PickColor`
- `Action::Ocr`, `Action::PickColor`, `Action::CopyColor(String)`; `PanelKind::Colors`

- [ ] **Step 1: Viết test**
  - `module_registry`: thêm `OCR, PICKCOLOR` vào cuối mọi danh sách `pinned()` mong đợi; `can_move(PICKCOLOR) == (true, false)`.
  - `module_search`: `tile(OCR, ready)` có title `Trích chữ`, subtitle `Chọn vùng`; `ocr_ready = false` → subtitle `Thiếu bộ OCR`, icon có `opacity="0.4"`. `commands(OCR, ready)` = `[Trích chữ]`. `commands(PICKCOLOR, _)` = `[Open → "Lịch sử màu", Cmd::PickColor → "Lấy màu"]`.
  - `panel_dashboard`: `click(&mut m, "Trích chữ") == vec![Action::Ocr, Action::Close]` khi ready, rỗng khi không; `click(&mut m, "Lấy màu") == vec![Action::OpenPanel(PanelKind::Colors)]`; chạy lệnh tìm "lay mau" → `[Action::PickColor, Action::Close]`.
- [ ] **Step 2:** `cargo test -p windypill-core --target-dir target-1e` → FAIL biên dịch.
- [ ] **Step 3: Cài đặt** theo mẫu `SCREENSHOT`: `title(OCR) = "Trích chữ"`, `title(PICKCOLOR) = "Lấy màu"`; lệnh `Open(OCR)` mang tên module (không tiền tố `Mở`). `Cmd::PickColor` xử lý cạnh `Cmd::Timer` trong dashboard. Icon SVG trắng 24×24 do người build vẽ. `Debug` của `CopyColor` in được (không riêng tư).
- [ ] **Step 4:** `cargo test -p windypill-core --target-dir target-1e` → PASS.

### Task 3: Bảng Lịch sử màu

**Files:**
- Create: `crates/core/src/panel/colors.rs`, `crates/core/tests/panel_colors.rs`
- Modify: `crates/core/src/panel/{mod,widgets,layout}.rs`, `crates/core/src/geometry.rs:~313`, `crates/render/src/{panel_draw,island}.rs`, `crates/render/examples/island_demo.rs`

**Interfaces:**
- Consumes: `Rgb`, `ColorHistory` (Task 1); `Action::{PickColor, CopyColor}`, `PanelKind::Colors` (Task 2)
- Produces: `ColorsModel::new(items: &[Rgb])`; `pub const PICK: WidgetId = WidgetId(1)`; `fn value_id(row: usize, format: usize) -> WidgetId` (= `100 + row*3 + format`, 0 HEX, 1 RGB, 2 HSL); `Row::Color { swatch: (u8, u8, u8), values: [(WidgetId, String); 3] }`

- [ ] **Step 1: Viết test**

```rust
#[test] fn rows_and_clicks() {
    let mut m = ColorsModel::new(&[Rgb { r: 26, g: 43, b: 60 }]);
    assert!(matches!(&m.rows()[0], Row::Actions(b) if b[0].label == "Lấy màu"));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Color { values, .. } if values[0].1 == "1a2b3c")));
    assert_eq!(m.input(PanelInput::Click(PICK)), vec![Action::PickColor, Action::Close]);
    assert_eq!(m.input(PanelInput::Click(value_id(0, 1))), vec![Action::CopyColor("rgb(26, 43, 60)".into())]);
    assert!(m.input(PanelInput::Click(value_id(3, 0))).is_empty());
}
#[test] fn empty_history_says_so() {
    assert!(ColorsModel::new(&[]).rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text == "Chưa lấy màu nào")));
}
```

  Thêm trong file này test layout theo mẫu `tests/panel_layout.rs`: ba giá trị của một `Row::Color` cho ba vùng bấm không chồng nhau và nằm trong bề rộng bảng.
- [ ] **Step 2:** `cargo test -p windypill-core --test panel_colors --target-dir target-1e` → FAIL.
- [ ] **Step 3:** Viết model; thêm `Row::Color` (cả nhánh `Debug`), layout cao 32 DIP: ô màu 20 DIP bên trái rồi ba ô chữ; vẽ ô màu bằng đúng RGB, có viền mờ để màu đen còn thấy. Nhánh `PanelKind::Colors` ở mọi chỗ match đang có `Brightness`.
- [ ] **Step 4:** `cargo test --workspace --target-dir target-1e` → PASS (trừ nhánh app ở Task 6 để trống hợp lệ).

### Task 4: Bộ OCR và tiến trình con

**Files:**
- Create: `crates/platform/src/ocr.rs`, `tools/ocr/fetch.ps1`, `crates/platform/tests/ocr.rs`
- Modify: `crates/platform/src/lib.rs`, `apps/windypill/src/main.rs:~1886`

**Interfaces:**
- Consumes: `Gray`, `encode_request`, `decode_request`, `clean_text`
- Produces: `ocr::available() -> bool` (đủ 4 file trong `<thư mục exe>\ocr`); `ocr::run_child() -> i32`; `ocr::recognize(img: &Gray) -> Result<Option<String>, OcrError>` với `enum OcrError { Missing, Failed, Timeout }`

- [ ] **Step 1: `tools/ocr/fetch.ps1 -Out <dir>`** (chỉ chạy khi Bill đồng ý tải): tải gói `https://api.nuget.org/v3-flatcontainer/tesseract/5.2.0/tesseract.5.2.0.nupkg` và `vie`/`eng.traineddata` từ `https://github.com/tesseract-ocr/tessdata_fast/raw/87416418657359cb625c412a48b6e1d6d41c29bd/<tên>`; giải nén, chép `x64\*.dll`; đối chiếu SHA-256, sai thì xoá và dừng; User-Agent chung `generic-client`.

| File | SHA-256 |
|---|---|
| `tesseract.5.2.0.nupkg` | `202D82FC7C7D8384DF7DA57206D5E1F456CCDABD648C46E67CDFAA3A911D4795` |
| `tesseract50.dll` | `DE4D04EC75095374D98F5DD7A60D14D7E2E0F76589DB693ECCF7AE658BE8CB2B` |
| `leptonica-1.82.0.dll` | `DFCB3E6ED0B16BC55BFDBCF53543CFE42A354B87C3E35BD3A95EEBF005D73E76` |
| `vie.traineddata` | `79DF64CAF7BCFB2A27DF5042ECB6121E196EADA34DA774956995747636D5BFA1` |
| `eng.traineddata` | `7D4322BD2A7749724879683FC3912CB542F19906C83BCC1A52132556427170B2` |

  (Mã băm tính từ đúng các file đã dùng trong bài thử 2026-12-04.)
- [ ] **Step 2: Viết test** (`#[ignore]`, đọc thư mục OCR từ biến `WINDYPILL_OCR_DIR`): vẽ `Xin chào Việt Nam 2026` bằng GDI, nền tối chữ sáng, Segoe UI 16 px → `prepare_for_ocr` → `recognize` trả chuỗi chứa `Việt Nam`. Test không ignore: `recognize` trả `Err(OcrError::Missing)` khi thư mục rỗng.
- [ ] **Step 3: Viết `ocr.rs`.** Con: đọc hết stdin, `SetCurrentDirectoryW(ocr)`, `LoadLibraryExW(<đường dẫn đủ>, LOAD_WITH_ALTERED_SEARCH_PATH)`, C API `TessBaseAPICreate` → `Init3(h, ".", "vie+eng")` → `SetPageSegMode(6)` → `SetImage(px, w, h, 1, w)` → `SetSourceResolution(192)` → `GetUTF8Text` → ghi UTF-8 ra stdout → `TessDeleteText`, `End`, `Delete`. Mã thoát 0 thành công, khác 0 lỗi. Cha: chạy `current_exe --ocr` với `CREATE_NO_WINDOW`, ghi stdin và đọc stdout ở luồng riêng (tránh nghẽn pipe), quá 15 s thì kill.
- [ ] **Step 4:** Trong `main`, nhánh `--ocr` đứng **trước** `log::init()` và mutex một phiên bản: `std::process::exit(ocr::run_child())`.
- [ ] **Step 5:** Chạy `fetch.ps1 -Out target-1e\ocr-test\ocr`, đặt `WINDYPILL_OCR_DIR`, `cargo test -p windypill-platform --test ocr --target-dir target-1e -- --include-ignored` → PASS.

### Task 5: Chụp màn hình và cửa sổ phủ

**Files:**
- Create: `crates/platform/src/screen_capture.rs`, `crates/platform/src/overlay.rs`
- Modify: `crates/platform/src/lib.rs`
- Test: `#[cfg(test)]` trong hai file

**Interfaces:**
- Consumes: `Rgb`, `PxRect`, `selection`
- Produces: `struct Frame { origin: (i32, i32), w: u32, h: u32, bgra: Vec<u8> }` với `pixel(screen_x, screen_y) -> Option<Rgb>`, `crop(PxRect) -> Option<(Vec<u8>, u32, u32)>`; `capture_virtual_screen() -> Option<Frame>`; `overlay::select_region(&Frame) -> Option<PxRect>`; `overlay::pick_color(&Frame) -> Option<Rgb>`

- [ ] **Step 1: Viết test** với `Frame` dựng tay `origin = (-4, -2)`, 8×4: `pixel(-4, -2)` là pixel đầu; `pixel(4, 0)` là `None`; `crop` vượt mép được cắt vào trong, nằm ngoài hẳn là `None`.
- [ ] **Step 2:** `cargo test -p windypill-platform screen_capture --target-dir target-1e` → FAIL.
- [ ] **Step 3: Cài đặt.** Chụp: `BitBlt` `SM_*VIRTUALSCREEN` vào DIB 32 bit top-down. Phủ: `WS_POPUP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`, vẽ GDI qua back buffer, vòng lặp modal theo mẫu `custom_menu.rs`. Chọn vùng: nền tối 50%, trong khung giữ sáng, con trỏ chữ thập. Lấy màu: kính lúp phóng nearest-neighbour, ô màu + HEX, tự lật sang phía còn chỗ trên màn hình đang đứng; mũi tên nhích 1 px; bấm trái trả màu.
- [ ] **Step 4:** Huỷ khi `Esc`, chuột phải, `WM_ACTIVATE` mất kích hoạt, `WM_CAPTURECHANGED`. Cờ toàn cục: đang có lớp phủ thì lời gọi mới trả `None` ngay.
- [ ] **Step 5:** Chạy lại Step 2 → PASS.

### Task 6: Nối vào app, phím tắt, bản release

**Files:**
- Modify: `crates/platform/src/{hotkey,lib,plain_text}.rs`, `apps/windypill/src/{main,dashboard,panels}.rs`, `HANDOFF.md`
- Create: `docs/spike/manual-test-ocr-color.md`

**Interfaces:**
- Consumes: mọi thứ ở Task 1–5
- Produces: `OCR_HOTKEY_ID: i32 = 0x5755`, `PICK_HOTKEY_ID: i32 = 0x5756`; `register_tool_hotkeys(hwnd) -> bool`; `plain_text::set(text: &str) -> bool`

- [ ] **Step 1:** Test trong `crates/platform/tests/appbar_hotkey.rs` theo mẫu sẵn có: hai id mới khác mọi id cũ.
- [ ] **Step 2:** `register_tool_hotkeys`: `Win+Shift+T`, `Win+Shift+C`, `MOD_NOREPEAT`; gọi một lần lúc khởi động, `unregister_dashboard_hotkey` gỡ cả hai. Thất bại → toast `WindyPill`: `Win+Shift+C / Win+Shift+T đang bị app khác dùng. Tắt trong PowerToys rồi mở lại WindyPill.` Nếu Windows từ chối cả khi PowerToys đã tắt, dừng và báo Bill trước khi chuyển sang hook bàn phím.
- [ ] **Step 3:** Luồng chung: đóng dashboard, `exclude_from_capture(true)`, `DwmFlush`, `capture_virtual_screen`, trả `exclude_from_capture(false)` (không đè trạng thái `capture_hidden` đang chờ của Chụp màn hình), rồi mở lớp phủ theo mẫu `context_menu` (`set_menu_open`).
- [ ] **Step 4:** `Action::Ocr`: sau khi chọn vùng, `run_in_background` với cờ bận: `recognize` → `Ok(Some)` thì `plain_text::set` + toast `Trích chữ` / `Đã copy vào clipboard`; `Ok(None)` → `Không thấy chữ`; `Err(Timeout | Failed)` → `Không đọc được`; `Err(Missing)` → `Thiếu bộ OCR`. `ocr_ready = ocr::available()` điền vào snapshot lúc dựng dashboard.
- [ ] **Step 5:** `Action::PickColor`: màu chọn được → `ColorHistory::push` (giữ trong struct app), `set(hex)`, toast `Lấy màu` / mã HEX. `Action::CopyColor(s)` → `set(&s)`, toast `Đã copy vào clipboard`. `PanelKind::Colors` mở `ColorsModel::new(history.items())`.
- [ ] **Step 6:** `cargo test --workspace --target-dir target-1e` → mọi `test result: ok`. Thoát app bằng event Quit, `cargo build --release --target-dir target-1e`, `tools\ocr\fetch.ps1 -Out target-1e\release\ocr`.
- [ ] **Step 7:** Viết `docs/spike/manual-test-ocr-color.md`, tối đa 16 điểm: hai phím tắt, hai ô, hai lệnh tìm; Esc và chuột phải; chữ Việt trên web nền sáng và tối; chữ trong ảnh; vùng không có chữ; lấy màu, phím mũi tên, copy HEX/RGB/HSL từ lịch sử; màn hình phụ (nếu có); PowerToys đang chạy (phím có tới WindyPill không, có toast không). Cập nhật `HANDOFF.md`.

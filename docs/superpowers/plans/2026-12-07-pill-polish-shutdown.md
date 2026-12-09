# Pill Polish + Hẹn Tắt Máy Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Menu icon app, dialog Thoát, folder mới, ô Hẹn tắt máy, theme Kính mờ.

**Architecture:** Logic thuần ở `crates/core` (có test), Win32 ở `crates/platform`, vẽ ở `crates/render`, nối ở `apps/windypill`.

**Tech Stack:** Rust, `windows` 0.62.2, Direct2D.

**Spec:** `docs/superpowers/specs/2026-12-07-pill-polish-shutdown-design.md`

## Global Constraints

- Không commit (Bill yêu cầu mới commit): bỏ qua mọi bước commit.
- 0 timer lúc nghỉ, 0 request mạng.
- Test và agent không bao giờ gọi `schedule_shutdown` / `InitiateSystemShutdownExW` thật.
- Test: `cargo test --workspace --no-fail-fast --target-dir target-1e`. Không `cargo clean`.
- Thoát app bằng event `Local\WindyPill.Quit` (không Stop-Process) trước khi build release.
- Giữ kiểu xuống dòng sẵn có của từng tệp.

## Review Focus

- Chuột phải icon của app đã đóng giữa chừng: không làm gì, không panic.
- Máy đã có lịch tắt từ nơi khác: báo rõ, không hiện ô như đã hẹn.
- Ô gõ phút: rỗng, 0, chữ, 99999 đều không hẹn.
- Folder rỗng và tên rất dài: vẫn vẽ gọn trong ô.
- Registry `Color` = 5 đọc ra Kính mờ; giá trị lạ vẫn ra Đen.

---

### Task 1: Chuột phải icon app

**Files:** `crates/render/src/island.rs`, `crates/platform/src/context_menu.rs`, `apps/windypill/src/main.rs`

**Interfaces:** Produces `AppMenuCmd { Activate, NewWindow, Minimize, CloseAll }`; `fn island_menu_on_right(hit: Hit, on_app_icon: bool) -> bool` (island.rs).

- [ ] Test (mod tests của island.rs): `island_menu_on_right(Hit::Pill, false)` và `(Hit::PanelHead, false)` = true; với `on_app_icon = true` = false; `(Hit::Transparent, false)` = false. Chạy, thấy FAIL.
- [ ] Dùng hàm đó ở nhánh chuột phải của `on_up`; `on_app_icon` = `app_index(x,y)` hoặc chỉ số huy hiệu có giá trị. Không phải menu island thì rơi xuống `Out::Hit`.
- [ ] `show_app_menu`: bốn mục "Chuyển tới", "Mở cửa sổ mới", "Thu nhỏ", "Đóng tất cả cửa sổ".
- [ ] main.rs: tách `fn app_menu(&mut self, app_key: String)` dùng chung cho `Action::AppMenu` và `Ev::Hit(Hit::Pill | Hit::PanelHead, MouseButton::Right, ..)` trên `app_at` (`cluster_keys`) / `badge_at` (`badge_keys`). Activate = `activate_app`; Minimize = `SwitchCmd::Minimize` mọi cửa sổ của app.
- [ ] Test workspace PASS.

### Task 2: Thoát có hỏi lại

**Files:** `crates/core/src/context_menu.rs`, create `crates/platform/src/confirm.rs`, `crates/platform/src/lib.rs`, create `crates/platform/tests/confirm.rs`, `apps/windypill/src/main.rs`

**Interfaces:** Produces `confirm::ask(title: &str, body: &str, yes: &str) -> bool`, `confirm::close()`.

- [ ] Test core: `MenuCmd::Quit.label() == "Thoát"`. FAIL rồi sửa.
- [ ] Test `#[ignore]` theo kiểu `tests/editor.rs`: luồng khác gửi Esc / WM_CLOSE → `ask` trả false.
- [ ] `confirm.rs`: cửa sổ tối topmost giữa màn hình có con trỏ, vòng message riêng như `overlay.rs` (trả lại WM_QUIT cho vòng chính), nút `yes` và "Huỷ", focus mặc định "Huỷ".
- [ ] main.rs `MenuCmd::Quit`: `if confirm::ask("Thoát WindyPill?", "Taskbar Windows sẽ hiện lại.", "Thoát")` thì đi đường thoát cũ. Giữ `set_menu_open(true)` trong lúc hỏi.
- [ ] `cargo test -p windypill-platform --test confirm --target-dir target-1e -- --ignored` PASS.

### Task 3: Folder mới

**Files:** `crates/core/src/panel/layout.rs`, `crates/render/src/panel_draw.rs`, `crates/core/tests/geometry.rs`

**Interfaces:** Produces `pub fn folder_tag_rect(cell: Rect, text_w: i32, scale: f32) -> Rect`: bắt đầu ở góc trên trái ô, cao 16 DIP, rộng `text_w` + 12 DIP, kẹp trong `[24 DIP, rộng ô]`.

- [ ] Test: `left == cell.left`, `top == cell.top`; `text_w = 0` ra 24 DIP; `text_w = 1000` ra đúng rộng ô; cao 16 DIP ở scale 1.0 và 1.25.
- [ ] FAIL, viết hàm, PASS.
- [ ] `group()`: `tile_bg` như ô thường; viền 1 px trắng alpha 0.35 (rê 0.55, nhấn 0.7); tag nền `b.tip` bo theo góc ô ở trên trái, bo 8 DIP ở dưới phải; tên font `tiny` canh trái, cắt "…"; 4 icon 14 DIP xếp 2×2 giữa phần dưới tag (1 và 2 icon giữ cách xếp hiện tại). Cập nhật doc comment.
- [ ] Test workspace PASS.

### Task 4: Hẹn tắt máy

**Files:** `crates/core/src/module/{registry,core_modules,mod}.rs`, `crates/core/src/panel/{dashboard,mod}.rs`, `crates/platform/src/{session,settings,lib}.rs`, `apps/windypill/src/{main,panels,dashboard}.rs`, tests core

**Interfaces:** Produces
- `SHUTDOWN: ModuleId("shutdown")`, thêm cuối `CORE`.
- `pub fn shutdown_minutes(text: &str) -> Option<u32>` (1..=1440, cắt khoảng trắng).
- `pub fn pending_shutdown(at: u64, set_at: u64, now: u64, boot: u64) -> Option<u64>` (giây Unix; `at > now` và `set_at >= boot` thì `Some(at)`).
- `SysSnapshot.shutdown_at: Option<(u8, u8)>`, `Cmd::Shutdown(Option<u32>)`, `Action::ScheduleShutdown(Option<u32>)` (phút; `None` = huỷ), `Screen::Shutdown`.
- `session::schedule_shutdown(secs: u32) -> Result<()>`, `session::cancel_shutdown() -> Result<()>`.

- [ ] Test core: `shutdown_minutes` ("30" → 30, " 90 " → 90, "", "0", "abc", "1441", "99999" → None); `pending_shutdown` ba trường hợp (còn hạn, quá hạn, boot sau set_at); chạm ô khi `None` mở `Screen::Shutdown`; bấm nút 30 phút phát `[ScheduleShutdown(Some(30)), Close]`; chạm ô khi đang hẹn phát `[ScheduleShutdown(None)]`; gõ "abc" rồi Đặt không phát gì; phụ đề ô "Tắt lúc 23:30".
- [ ] FAIL, viết core. Màn: back, tiêu đề "Hẹn tắt máy", nút "15 phút" / "30 phút" / "1 giờ" / "2 giờ", ô gõ phút (dùng `field` như `Screen::GroupName`), nút "Đặt". Lệnh tìm: "Hẹn tắt máy 30 phút", "Hẹn tắt máy 1 giờ", "Huỷ hẹn tắt máy" (khi đang hẹn). Sửa test đếm 16 module → 17.
- [ ] `session.rs`: `InitiateSystemShutdownExW` (bForceAppsClosed = false, bRebootAfterShutdown = false, lời nhắn "WindyPill: hẹn tắt máy") và `AbortSystemShutdownW`, sau `enable_shutdown_privilege`.
- [ ] `settings.rs`: lưu / đọc / xoá `ShutdownAt`, `ShutdownSetAt` (REG_QWORD).
- [ ] main.rs: đặt → thành công mới lưu và toast "Máy sẽ tắt lúc HH:MM"; lỗi 1190 (đã có lịch) toast "Máy đã có lịch tắt khác", lỗi khác "Không hẹn được tắt máy"; huỷ → xoá lưu, toast "Đã huỷ hẹn tắt máy". Khi mở dashboard tính `shutdown_at` bằng `pending_shutdown` (boot = now − `GetTickCount64`). Không thêm timer.
- [ ] Test workspace PASS.

### Task 5: Theme Kính mờ

**Files:** `crates/core/src/appearance.rs`, `crates/render/src/{gfx,island}.rs`, tests core

**Interfaces:** Produces `PillColor::Glass` (index 5, rgb `(0x4A, 0x50, 0x5C)`, nhãn "Kính mờ"), `PillColor::is_glass(self) -> bool`.

- [ ] Test: `ALL.len() == 6`, `from_index(5) == Glass`, `from_index(9) == Black`; pha Glass trên nền trắng ở opacity mặc định 0.80 có tương phản với chữ trắng ≥ 4.5.
- [ ] FAIL, thêm biến thể.
- [ ] gfx: cờ `glass` đặt cùng `set_fill`. Khi glass (trừ vạch): bóng cả lúc idle (alpha 0.35, lên `SHADOW_ALPHA` khi giãn); sau nền phủ gradient trắng 0.14 → 0 từ mép trên tới nửa hàng 1; viền trắng 0.38 thay hairline. Brush gradient tạo một lần.
- [ ] Hàng màu của Tuỳ chỉnh nhanh đủ chỗ cho 6 mục (kiểm khi chạy thử).
- [ ] Test workspace PASS.

### Task 6: Build và tài liệu

- [ ] Thoát app bằng event, `cargo build --release --target-dir target-1e`, mở lại.
- [ ] Viết `docs/spike/manual-test-pill-polish.md` (≤ 16 điểm; điểm hẹn tắt máy: đặt 15 phút rồi huỷ ngay).
- [ ] Cập nhật `HANDOFF.md`.

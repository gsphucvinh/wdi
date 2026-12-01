# WindyPill — Island dạng overlay, tự ẩn và tuỳ chỉnh nhanh — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Island nổi đè lên màn hình thay vì giữ chỗ; nền mờ 80% không blur; chế độ tự ẩn thành vạch mỏng; menu chuột phải; bảng Tuỳ chỉnh nhanh.

**Spec:** `docs/superpowers/specs/2026-12-01-overlay-mode-design.md` (đọc trọn).

**Thứ tự với kế hoạch bảng hệ thống** (`docs/superpowers/plans/2026-12-01-system-panels.md`): Task 6 bảng hệ thống → O1–O5 → Task 7 bảng hệ thống → O6 → Task 8–15 bảng hệ thống. Sổ tiến độ chung: `.superpowers/sdd/2026-12-01-system-panels/progress.md` (ghi task overlay là "O<n>").

## Global Constraints

- Mọi ràng buộc chung của kế hoạch bảng hệ thống vẫn áp dụng (ngân sách mốc `explorer.exe`, CPU nghỉ < 0,1%, 0 timer định kỳ, vòng lặp chính một luồng, `windypill-core` không phụ thuộc `windows`, PowerShell, thoát bằng event Quit, `Ruling:` cho mọi quyết định tự đưa ra).
- Timer một lần được phép (2 s tự ẩn, 300 ms hiện lại); không timer lặp.
- Không giữ chỗ màn hình: work area = toàn màn hình.
- Cửa sổ chỉ nhận chuột trong hình đang hiện (kể cả Line).
- Cấu hình ở `HKCU\Software\WindyPill`; giá trị lạ kẹp về khoảng hợp lệ.

---

### Task O1: `Appearance` và cấu hình

**Files:** Create `crates/core/src/appearance.rs`, `crates/core/tests/appearance.rs`; Modify `crates/core/src/lib.rs`, `crates/platform/src/state_store.rs` (hoặc file mới `crates/platform/src/settings.rs`).

**Interfaces:**
- `enum PillColor { Black, Graphite, Midnight, Navy, Moss }` với `fn rgb(self) -> (u8, u8, u8)` và `fn label(self) -> &'static str` (Đen, Than chì, Xanh đêm, Tím than, Rêu).
- `struct Appearance { pub auto_hide: bool, pub color: PillColor, pub opacity: f32, pub pill_width_dip: f32, pub pill_height_dip: f32, pub line_thickness_px: u32, pub line_width_dip: f32 }`; `Default` = (false, Black, 0.80, 128, 26, 4, 128); `fn clamped(self) -> Self` (opacity 0.5–1.0, rộng 100–200, dày 22–34, vạch 2–8 px, vạch rộng 40–240).
- Platform: `fn load_appearance() -> Appearance`, `fn save_appearance(a: &Appearance) -> Result<()>` (lỗi ghi phải log, không im lặng).

- [ ] Tests: default đúng; `clamped` kẹp mọi trường ở hai đầu; NaN opacity → mặc định.
- [ ] Cài; `cargo test -p windypill-core`; commit `feat(core): appearance settings with clamping and registry storage`.

### Task O2: Bỏ giữ chỗ AppBar

**Files:** Modify `apps/windypill/src/main.rs`, có thể `crates/platform/src/appbar.rs`.

- [ ] Đăng ký AppBar với rect cao 0 (không trừ work area). Kiểm tra bằng log: maximize một cửa sổ → khung chạm y = 0; mở video toàn màn hình (YouTube F11 trong trình duyệt của Bill, hỏi trước) → vẫn nhận `ABN_FULLSCREENAPP`.
- [ ] Nếu không nhận được `ABN_FULLSCREENAPP`: dùng `EVENT_SYSTEM_FOREGROUND` + so khung foreground với màn hình; ghi `Ruling:`.
- [ ] Commit `feat(app): island floats over the desktop instead of reserving space`.

### Task O3: Nền mờ và blur

**Files:** Modify `crates/render/src/gfx.rs`, `crates/render/src/island.rs`.

- [ ] Màu nền viên thuốc = `Appearance.color` với alpha = `opacity` cho mọi trạng thái; chữ/icon đục; shadow giữ như cũ.
- [ ] Không blur (Bill chọn 2026-12-01 sau khi xem ảnh thử).
- [ ] Chụp so sánh trên nền nhiều màu; commit `feat(render): translucent island background`.

### Task O4: Trạng thái `Line` và tự ẩn

**Files:** Modify `crates/core/src/geometry.rs` (`PillState::Line`, `fn shape_line(a: &Appearance, scale) -> Shape`, vị trí y = 0), `crates/core/src/island_anim.rs` hoặc module thuần mới cho máy trạng thái tự ẩn, `crates/render/src/island.rs`, test core.

- [ ] Test thuần: Idle + tự ẩn bật + 2 s không tương tác → Line; tương tác trong 2 s thì đặt lại; Line + chuột 300 ms → Idle; chuột rời trước 300 ms → vẫn Line; tự ẩn tắt khi ở Line → Idle ngay; bảng mở/ô nhập/menu mở → không thu; toàn màn hình bật → Line ngay (kể cả tự ẩn tắt), trong lúc toàn màn hình áp luật tự ẩn; hết toàn màn hình + tự ẩn tắt → Idle. App thay `island.show(!fullscreen)` bằng báo toàn màn hình cho máy trạng thái (không ẩn hẳn).
- [ ] Cài hai timer một lần; hiệu ứng spring Line↔Idle; cửa sổ nhận chuột ở Line chỉ bằng vạch.
- [ ] Thử: `island_demo` hoặc app; log `anim frames=` ≥ 50 fps; commit `feat: auto-hide island into a thin line`.

### Task O5: Menu chuột phải

**Files:** Create `crates/platform/src/context_menu.rs`; Modify `apps/windypill/src/main.rs`, `crates/render/src/island.rs` (báo chuột phải lên thân viên thuốc).

- [ ] `TrackPopupMenuEx` sáu mục theo spec; "Tự ẩn" có dấu tick theo `Appearance.auto_hide`; "Cài đặt WindyPill (sắp có)" mờ; "Tuỳ chỉnh nhanh…" tạm mờ cho tới O6. Dark mode qua `SetPreferredAppMode` nạp động.
- [ ] Hành động: Task Manager (`ShellExecuteW taskmgr.exe`), Tự ẩn (đổi + lưu + áp ngay), Ẩn island (như hotkey), Thoát (như event Quit).
- [ ] Menu mở thì island không thu/ẩn; commit `feat: island context menu`.

### Task O6: Bảng Tuỳ chỉnh nhanh (sau Task 7 bảng hệ thống)

**Files:** Create `crates/core/src/panel/customize.rs`, test; Modify `crates/core/src/panel/mod.rs` (`PanelKind::Customize`, `Action::PreviewAppearance(Appearance)`, `Action::SaveAppearance(Appearance)`), `crates/core/src/panel/widgets.rs` (`Row::Actions(Vec<Button>)` + layout + hit), `crates/render/src/panel_draw.rs` (vẽ `Actions` và vạch mẫu), `apps/windypill/src/panels.rs`, menu O5 bật mục.

- [ ] Test model: hàng đúng thứ tự spec; kéo slider → `PreviewAppearance` với giá trị đã kẹp; "Áp dụng" → `SaveAppearance`; "Hoàn tác" → `PreviewAppearance(saved)`; đóng khi chưa áp dụng → app trả về saved.
- [ ] Nối: xem trước đổi island ngay; lưu ghi registry.
- [ ] Commit `feat: quick customize panel for island appearance`.

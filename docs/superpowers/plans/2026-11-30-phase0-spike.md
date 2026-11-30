# WindyPill — Giai đoạn 0 (Spike kỹ thuật) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Dựng bản thử nghiệm tối thiểu của WindyPill (dải AppBar 32 px + viên thuốc DirectComposition có hiệu ứng spring + khay hệ thống tự làm + ẩn taskbar an toàn) để đo thật và quyết định Cổng A: giữ Rust hay chuyển C++.

**Architecture:** Workspace Rust 4 crate. `windypill-core` chỉ chứa logic thuần (hình học, toán spring, giao thức khay, logic ẩn/khôi phục taskbar) nên test được bằng `cargo test` không cần cửa sổ. `windypill-platform` bọc Win32 (AppBar, phím tắt, ẩn taskbar, cửa sổ `Shell_TrayWnd` riêng). `windypill-render` vẽ island bằng Direct3D11 → DirectComposition → Direct2D/DirectWrite. `apps/windypill` nối mọi thứ trong một vòng lặp sự kiện.

**Tech Stack:** Rust stable (`x86_64-pc-windows-msvc`), crate `windows` (windows-rs), DirectComposition, Direct2D, DirectWrite, WIC, PowerShell 5.1+ cho script đo.

**Spec:** Tài liệu thiết kế "WindyPill — Kế hoạch xây dựng Windows Dynamic Island" — https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ (các mục: Mục tiêu và ngân sách tài nguyên, Kiến trúc, Thay thế taskbar, Lộ trình → Giai đoạn 0 và Cổng A).

## Global Constraints

- Nền tảng: hỗ trợ đầy đủ cả Windows 10 (22H2; tối thiểu 1809) và Windows 11.
- RAM khi nghỉ (working set): ≤ 30 MB, kỳ vọng ~20 MB (gồm khay và danh sách cửa sổ).
- CPU khi nghỉ: < 0,1% trung bình 10 phút. CPU khi chạy hiệu ứng: < 2% một nhân.
- Timer định kỳ khi nghỉ: 0 (ngoại lệ duy nhất: timer đồng hồ căn đúng đầu phút).
- Khởi động tới khi hiện island: < 300 ms.
- Request mạng khi nghỉ: 0. Không telemetry.
- Build Rust với CRT tĩnh (`+crt-static`) — không cần cài runtime.
- Island đăng ký AppBar ở mép trên, dải ~32 px (theo DPI); viên thuốc khi nghỉ ~120×32 px.
- Hiệu ứng do compositor chạy (animation DirectComposition), không vẽ lại từng khung hình.
- Phím ẩn/hiện island: Ctrl+Alt+Space (đề xuất; phải kiểm tra trùng bộ gõ tiếng Việt ở Giai đoạn 0).
- Giữ Explorer chạy, chỉ ẩn taskbar (`Shell_TrayWnd`, `Shell_SecondaryTrayWnd`); bật auto-hide để Windows không giữ 48 px ở đáy; WindyPill thoát hoặc crash thì taskbar phải hiện lại; gỡ cài đặt trả lại cài đặt taskbar ban đầu.
- Khay: tự tạo cửa sổ lớp `Shell_TrayWnd` nhận `Shell_NotifyIcon` (WM_COPYDATA), phát `TaskbarCreated`; mở WM_COPYDATA bằng `ChangeWindowMessageFilterEx`; gọi `AllowSetForegroundWindow` trước khi chuyển click.
- Cổng A: RAM nghỉ ≤ 30 MB, hiệu ứng mượt, nhận được icon khay → giữ Rust; không đạt → chuyển C++.

## Review Focus

1. **Cửa sổ `Shell_TrayWnd` của mình nuốt mất tin nhắn dành cho Explorer.** `SHAppBarMessage` (kể cả AppBar của chính WindyPill) và nhiều thành phần hệ thống cũng gửi WM_COPYDATA tới cửa sổ `Shell_TrayWnd` trên cùng. Người dùng kỳ vọng Start, Win+A, AppBar vẫn chạy. → Mọi WM_COPYDATA phải được chuyển tiếp sang `Shell_TrayWnd` thật của Explorer; test `route_copydata` ở Task 4, kiểm tay ở Task 11.
2. **Code ẩn taskbar tìm nhầm `Shell_TrayWnd` của chính mình.** → `Win32TaskbarOps` loại cửa sổ thuộc tiến trình WindyPill; test tích hợp ở Task 7.
3. **WindyPill panic giữa chừng để lại máy không có taskbar.** → panic hook + `SetUnhandledExceptionFilter` gọi khôi phục; test với fake ở Task 5, chạy `--test-panic` ở Task 11.
4. **DPI 125%/150% làm lệch dải và viên thuốc 1 px.** → test hình học ở scale 1.25 và 1.5 ở Task 2.
5. **Màn hình phụ nằm bên trái (toạ độ âm) làm sai toạ độ click gửi về app khay.** → test `callback_params` với x âm ở Task 4.

---

## Chuẩn bị máy (một lần, trước Task 1)

- [ ] Cài Visual Studio Build Tools 2022, workload "Desktop development with C++" (MSVC + Windows 11 SDK).
- [ ] Cài rustup, toolchain `stable-x86_64-pc-windows-msvc`.
- [ ] Kiểm tra trong PowerShell tại `E:\Claude Code\WDI`: `rustc -V; cargo -V; git --version` — cả ba in ra phiên bản.

---

### Task 1: Khung workspace, CRT tĩnh, commit đầu tiên

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `.cargo/config.toml`, `.gitignore`
- Create: `crates/core/Cargo.toml`, `crates/core/src/lib.rs`
- Create: `crates/platform/Cargo.toml`, `crates/platform/src/lib.rs`
- Create: `crates/render/Cargo.toml`, `crates/render/src/lib.rs`
- Create: `apps/windypill/Cargo.toml`, `apps/windypill/src/main.rs`

**Interfaces:**
- Produces: package `windypill-core` (không phụ thuộc `windows`), `windypill-platform` (phụ thuộc core + windows), `windypill-render` (phụ thuộc core + windows), binary `windypill`.

- [ ] **Step 1: Tạo workspace**

`Cargo.toml` gốc: `members = ["crates/core", "crates/platform", "crates/render", "apps/windypill"]`, `resolver = "2"`. `[workspace.dependencies]` khai báo `windows` bản mới nhất trên crates.io (`cargo add` rồi ghi số phiên bản cụ thể) với features:

```toml
features = [
  "Win32_Foundation", "Win32_Graphics_Gdi", "Win32_Graphics_Dwm",
  "Win32_Graphics_Direct2D", "Win32_Graphics_Direct2D_Common", "Win32_Graphics_DirectWrite",
  "Win32_Graphics_DirectComposition", "Win32_Graphics_Direct3D", "Win32_Graphics_Direct3D11",
  "Win32_Graphics_Dxgi", "Win32_Graphics_Dxgi_Common", "Win32_Graphics_Imaging",
  "Win32_UI_WindowsAndMessaging", "Win32_UI_Shell", "Win32_UI_HiDpi",
  "Win32_UI_Input_KeyboardAndMouse", "Win32_System_Threading", "Win32_System_DataExchange",
  "Win32_System_Diagnostics_Debug", "Win32_System_Com", "Win32_System_LibraryLoader",
  "Foundation_Numerics",
]
```

`[profile.release]`: `lto = true`, `codegen-units = 1`, `strip = true`, `opt-level = 3` (giữ `panic = "unwind"` để Drop khôi phục taskbar còn chạy).

`rust-toolchain.toml`: `channel = "stable"`, `targets = ["x86_64-pc-windows-msvc"]`.
`.cargo/config.toml`: `[target.x86_64-pc-windows-msvc] rustflags = ["-C", "target-feature=+crt-static"]`.
`.gitignore`: `/target`.
`apps/windypill/src/main.rs`: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` và `fn main() {}`.
Mỗi `lib.rs` để trống.

- [ ] **Step 2: Build release**

Run: `cargo build --release`
Expected: `Finished release`, có `target\release\windypill.exe`.

- [ ] **Step 3: Xác nhận không phụ thuộc runtime VC++**

Run (Developer PowerShell for VS 2022): `dumpbin /dependents target\release\windypill.exe`
Expected: danh sách DLL **không** có `VCRUNTIME140.dll` hay `api-ms-win-crt-*`.

- [ ] **Step 4: Commit**

```bash
git init
git add -A
git commit -m "chore: scaffold WindyPill workspace with static CRT"
```

---

### Task 2: Hình học dải, viên thuốc và hit-test (`windypill-core`)

**Files:**
- Create: `crates/core/src/geometry.rs`
- Modify: `crates/core/src/lib.rs` (`pub mod geometry;`)
- Test: `crates/core/tests/geometry.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }` + `fn width(&self) -> i32`, `fn height(&self) -> i32`
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum PillState { Idle, Expanded }`
  - Hằng số (đơn vị DIP): `STRIP_HEIGHT_DIP = 32.0`, `PILL_IDLE_DIP = (120.0, 32.0)`, `PILL_IDLE_RADIUS_DIP = 16.0`, `PILL_EXPANDED_DIP = (360.0, 84.0)`, `PILL_EXPANDED_RADIUS_DIP = 28.0`, `WINDOW_MARGIN_DIP = 16.0`, `TRAY_ICON_DIP = 20.0`, `TRAY_ICON_GAP_DIP = 8.0`, `TRAY_ROW_TOP_DIP = 44.0`
  - `pub fn dip_to_px(dip: f32, scale: f32) -> i32` (làm tròn `f32::round`)
  - `pub fn appbar_rect(monitor: Rect, scale: f32) -> Rect`
  - `pub fn island_window_rect(monitor: Rect, scale: f32) -> Rect` — rộng `expanded_w + 2·margin`, cao `expanded_h + margin`, căn giữa ngang, `top = monitor.top`
  - `pub fn pill_clip_at(progress: f32, scale: f32) -> (Rect, f32)` — hình chữ nhật viên thuốc và bán kính (px) trong toạ độ cửa sổ; `progress` 0 = Idle, 1 = Expanded, cho phép > 1 (spring vượt); căn giữa ngang, `top = 0`; kẹp trong kích thước cửa sổ
  - `pub fn tray_icon_slot(index: usize, scale: f32) -> Rect` — toạ độ cửa sổ; hàng icon bắt đầu từ mép trái viên thuốc mở rộng + 16 dip, `top = TRAY_ROW_TOP_DIP`
  - `#[derive(Debug, PartialEq, Eq)] pub enum Hit { Transparent, Pill, TrayIcon(usize) }`
  - `pub fn hit_test(x: i32, y: i32, state: PillState, scale: f32, icon_count: usize) -> Hit` — `x, y` toạ độ cửa sổ; ở `Idle` chỉ có `Pill`/`Transparent`; ở `Expanded`, ô icon thắng `Pill`

- [ ] **Step 1: Viết test thất bại**

```rust
use windypill_core::geometry::*;
const FHD: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
const QHD: Rect = Rect { left: 0, top: 0, right: 2560, bottom: 1440 };

#[test] fn appbar_100() { assert_eq!(appbar_rect(FHD, 1.0), Rect { left: 0, top: 0, right: 1920, bottom: 32 }); }
#[test] fn appbar_125() { assert_eq!(appbar_rect(FHD, 1.25).bottom, 40); }
#[test] fn appbar_150() { assert_eq!(appbar_rect(QHD, 1.5).bottom, 48); }
#[test] fn appbar_left_monitor() {
    let m = Rect { left: -1920, top: 0, right: 0, bottom: 1080 };
    assert_eq!(appbar_rect(m, 1.0), Rect { left: -1920, top: 0, right: 0, bottom: 32 });
}
#[test] fn window_rect_100() { assert_eq!(island_window_rect(FHD, 1.0), Rect { left: 764, top: 0, right: 1156, bottom: 100 }); }
#[test] fn window_rect_150() { assert_eq!(island_window_rect(QHD, 1.5), Rect { left: 986, top: 0, right: 1574, bottom: 150 }); }
#[test] fn clip_idle() { assert_eq!(pill_clip_at(0.0, 1.0), (Rect { left: 136, top: 0, right: 256, bottom: 32 }, 16.0)); }
#[test] fn clip_expanded() { assert_eq!(pill_clip_at(1.0, 1.0), (Rect { left: 16, top: 0, right: 376, bottom: 84 }, 28.0)); }
#[test] fn clip_overshoot_visible() { let (r, _) = pill_clip_at(1.05, 1.0); assert_eq!((r.left, r.right, r.bottom), (10, 382, 87)); }
#[test] fn clip_overshoot_clamped() { let (r, _) = pill_clip_at(1.3, 1.0); assert_eq!((r.left, r.right), (0, 392)); }
#[test] fn hit_idle_outside_pill_is_transparent() { assert_eq!(hit_test(20, 60, PillState::Idle, 1.0, 0), Hit::Transparent); }
#[test] fn hit_idle_on_pill() { assert_eq!(hit_test(196, 16, PillState::Idle, 1.0, 0), Hit::Pill); }
#[test] fn hit_expanded_tray_icon() {
    let s = tray_icon_slot(2, 1.0);
    assert_eq!(hit_test(s.left + 2, s.top + 2, PillState::Expanded, 1.0, 3), Hit::TrayIcon(2));
}
#[test] fn hit_expanded_missing_icon_is_pill() {
    let s = tray_icon_slot(5, 1.0);
    assert_eq!(hit_test(s.left + 2, s.top + 2, PillState::Expanded, 1.0, 3), Hit::Pill);
}
```

- [ ] **Step 2: Chạy test, xác nhận thất bại**

Run: `cargo test -p windypill-core --test geometry`
Expected: FAIL (không biên dịch được: `geometry` chưa có).

- [ ] **Step 3: Cài đặt `geometry.rs`**

Kích thước trong `pill_clip_at`: `w = lerp(120, 360, p)·scale`, `h = lerp(32, 84, p)·scale`, `radius = lerp(16, 28, p)·scale` (không làm tròn radius); `left = round((window_w − w)/2)`, `right = left + round(w)`, rồi kẹp về `[0, window_w]` và `[0, window_h]`.

- [ ] **Step 4: Chạy test, xác nhận đạt**

Run: `cargo test -p windypill-core --test geometry`
Expected: 14 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/core
git commit -m "feat(core): strip, pill and hit-test geometry"
```

---

### Task 3: Toán hiệu ứng spring cho DirectComposition (`windypill-core`)

**Files:**
- Create: `crates/core/src/spring.rs`
- Modify: `crates/core/src/lib.rs` (`pub mod spring;`)
- Test: `crates/core/tests/spring.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy, Debug)] pub struct SpringSpec { pub damping_ratio: f64, pub duration_s: f64 }` + `impl Default` = `{ 0.7, 0.45 }`
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub struct CubicSegment { pub begin: f64, pub c0: f32, pub c1: f32, pub c2: f32, pub c3: f32 }` — đúng thứ tự tham số `IDCompositionAnimation::AddCubic(beginOffset, constant, linear, quadratic, cubic)`
  - `pub fn spring_value(spec: SpringSpec, t: f64) -> f64`
  - `pub fn spring_segments(spec: SpringSpec, n: usize) -> Vec<CubicSegment>` — `n` đoạn đều trên `[0, duration]` + 1 đoạn giữ (`begin = duration, c0 = 1`, còn lại 0)
  - `pub fn eval_segments(segs: &[CubicSegment], t: f64) -> f64`
  - `pub fn scale_segments(segs: &[CubicSegment], from: f32, to: f32) -> Vec<CubicSegment>` — đổi 0→1 thành `from→to`

- [ ] **Step 1: Viết test thất bại**

```rust
use windypill_core::spring::*;
fn spec() -> SpringSpec { SpringSpec::default() }

#[test] fn starts_at_zero() { assert_eq!(spring_value(spec(), 0.0), 0.0); }
#[test] fn nine_segments_for_eight() { assert_eq!(spring_segments(spec(), 8).len(), 9); }
#[test] fn segments_start_at_zero() { assert!(eval_segments(&spring_segments(spec(), 8), 0.0).abs() < 1e-6); }
#[test] fn segments_end_exactly_at_one() { assert_eq!(eval_segments(&spring_segments(spec(), 8), 0.45), 1.0); }
#[test] fn overshoot_present_but_small() {
    let s = spring_segments(spec(), 8);
    let max = (0..=200).map(|i| eval_segments(&s, 0.45 * i as f64 / 200.0)).fold(f64::MIN, f64::max);
    assert!(max > 1.0 && max <= 1.05, "max = {max}");
}
#[test] fn segments_track_analytic_curve() {
    let s = spring_segments(spec(), 8);
    for i in 0..50 { let t = 0.44 * i as f64 / 49.0; assert!((eval_segments(&s, t) - spring_value(spec(), t)).abs() < 0.01, "t={t}"); }
}
#[test] fn scaled_segments_hit_target() {
    let s = scale_segments(&spring_segments(spec(), 8), 136.0, 16.0);
    assert!((eval_segments(&s, 0.0) - 136.0).abs() < 1e-3);
    assert!((eval_segments(&s, 0.45) - 16.0).abs() < 1e-3);
}
```

- [ ] **Step 2: Chạy test, xác nhận thất bại**

Run: `cargo test -p windypill-core --test spring`
Expected: FAIL (`spring` chưa có).

- [ ] **Step 3: Cài đặt `spring.rs`**

Phản hồi bậc thang của lò xo tắt dần (ζ < 1), với `ω = 4.6 / (ζ·T)` (đạt 2% tại `T`), `ω_d = ω·√(1−ζ²)`:

```text
x(t)  = 1 − e^(−ζωt) · (cos(ω_d t) + (ζω/ω_d) · sin(ω_d t))
x'(t) = (ω / √(1−ζ²)) · e^(−ζωt) · sin(ω_d t)
```

Mỗi đoạn `[t0, t1]`, `h = t1 − t0`, `p0 = x(t0)`, `p1 = x(t1)`, `m0 = x'(t0)`, `m1 = x'(t1)` (Hermite → đa thức theo `(t − t0)`):

```text
c0 = p0
c1 = m0
c2 = (3(p1 − p0)/h − 2·m0 − m1) / h
c3 = (m0 + m1 − 2(p1 − p0)/h) / h²
```

`eval_segments` chọn đoạn cuối có `begin ≤ t`. `scale_segments`: `c0' = from + c0·(to − from)`, `cᵢ' = cᵢ·(to − from)` với i ≥ 1.

- [ ] **Step 4: Chạy test, xác nhận đạt**

Run: `cargo test -p windypill-core --test spring`
Expected: 7 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/core
git commit -m "feat(core): spring curve as DirectComposition cubic segments"
```

---

### Task 4: Giao thức khay hệ thống (`windypill-core`)

**Files:**
- Create: `crates/core/src/tray_proto.rs`
- Modify: `crates/core/src/lib.rs` (`pub mod tray_proto;`)
- Test: `crates/core/tests/tray_proto.rs`

**Interfaces:**
- Produces:
  - Hằng số: `SH_TRAY_DATA: usize = 1`, `TRAY_SIGNATURE: u32 = 0x3475_3423`, `NIF_MESSAGE = 0x01`, `NIF_ICON = 0x02`, `NIF_TIP = 0x04`, `NIF_INFO = 0x10`, `NIF_GUID = 0x20`, `NOTIFYICON_VERSION_4: u32 = 4`
  - `#[derive(Debug, PartialEq, Eq, Clone, Copy)] pub enum TrayMessage { Add, Modify, Delete, SetFocus, SetVersion }` (giá trị 0–4)
  - `#[derive(Debug, Clone, PartialEq)] pub struct TrayIconData { pub owner_hwnd: u32, pub uid: u32, pub flags: u32, pub callback_message: u32, pub icon: u32, pub tip: Option<String>, pub version: u32, pub guid: Option<[u8; 16]>, pub info_title: Option<String>, pub info_text: Option<String> }`
  - `pub fn parse_tray_copydata(dw_data: usize, bytes: &[u8]) -> Option<(TrayMessage, TrayIconData)>`
  - `#[derive(Debug, Clone, PartialEq)] pub struct TrayIcon { pub data: TrayIconData }` và `#[derive(Default)] pub struct TrayState { pub icons: Vec<TrayIcon> }` + `pub fn apply(&mut self, msg: TrayMessage, data: TrayIconData) -> bool` (true nếu danh sách đổi)
  - `pub enum MouseButton { Left, Right }`, `pub fn click_sequence(version: u32, button: MouseButton) -> Vec<u32>`
  - `pub fn callback_params(version: u32, uid: u32, msg: u32, x: i16, y: i16) -> (usize, isize)` — (wParam, lParam)
  - `#[derive(Debug, PartialEq, Eq)] pub enum CopyDataRoute { ParseAndForward, ForwardOnly }`, `pub fn route_copydata(dw_data: usize) -> CopyDataRoute`
  - `pub fn fixture_bytes(msg: u32, data: &TrayIconData) -> Vec<u8>` (`#[doc(hidden)]`, dùng cho test và log)

- [ ] **Step 1: Viết test thất bại**

```rust
use windypill_core::tray_proto::*;
fn zalo() -> TrayIconData {
    TrayIconData { owner_hwnd: 0x1234, uid: 7, flags: NIF_MESSAGE | NIF_ICON | NIF_TIP, callback_message: 0x8001,
        icon: 0xABCD, tip: Some("Zalo".into()), version: 0, guid: None, info_title: None, info_text: None }
}

#[test] fn parses_add() {
    let (m, d) = parse_tray_copydata(SH_TRAY_DATA, &fixture_bytes(0, &zalo())).unwrap();
    assert_eq!(m, TrayMessage::Add); assert_eq!(d, zalo());
}
#[test] fn rejects_wrong_signature() { let mut b = fixture_bytes(0, &zalo()); b[0] ^= 0xFF; assert!(parse_tray_copydata(SH_TRAY_DATA, &b).is_none()); }
#[test] fn rejects_other_dwdata() { assert!(parse_tray_copydata(0, &fixture_bytes(0, &zalo())).is_none()); }
#[test] fn rejects_truncated() { assert!(parse_tray_copydata(SH_TRAY_DATA, &fixture_bytes(0, &zalo())[..20]).is_none()); }
#[test] fn tip_ignored_without_flag() {
    let mut d = zalo(); d.flags = NIF_MESSAGE | NIF_ICON;
    let (_, p) = parse_tray_copydata(SH_TRAY_DATA, &fixture_bytes(0, &d)).unwrap();
    assert_eq!(p.tip, None);
}
#[test] fn modify_tip_keeps_icon() {
    let mut s = TrayState::default(); s.apply(TrayMessage::Add, zalo());
    let mut m = zalo(); m.flags = NIF_TIP; m.tip = Some("Zalo (3)".into()); m.icon = 0;
    assert!(s.apply(TrayMessage::Modify, m));
    assert_eq!(s.icons[0].data.icon, 0xABCD); assert_eq!(s.icons[0].data.tip.as_deref(), Some("Zalo (3)"));
}
#[test] fn delete_removes() { let mut s = TrayState::default(); s.apply(TrayMessage::Add, zalo()); s.apply(TrayMessage::Delete, zalo()); assert!(s.icons.is_empty()); }
#[test] fn duplicate_add_is_modify() { let mut s = TrayState::default(); s.apply(TrayMessage::Add, zalo()); s.apply(TrayMessage::Add, zalo()); assert_eq!(s.icons.len(), 1); }
#[test] fn guid_identity_wins_over_hwnd() {
    let mut a = zalo(); a.flags |= NIF_GUID; a.guid = Some([9; 16]);
    let mut b = a.clone(); b.owner_hwnd = 0x9999; b.uid = 1;
    let mut s = TrayState::default(); s.apply(TrayMessage::Add, a); s.apply(TrayMessage::Modify, b);
    assert_eq!(s.icons.len(), 1); assert_eq!(s.icons[0].data.owner_hwnd, 0x9999);
}
#[test] fn v4_callback_packs_coords_and_uid() { assert_eq!(callback_params(4, 7, 0x007B, 50, 100), (0x0064_0032, 0x0007_007B)); }
#[test] fn legacy_callback() { assert_eq!(callback_params(0, 7, 0x0202, 50, 100), (7, 0x0202)); }
#[test] fn v4_negative_x() { assert_eq!(callback_params(4, 7, 0x0202, -10, 5).0 & 0xFFFF, 0xFFF6); }
#[test] fn click_sequences() {
    assert_eq!(click_sequence(4, MouseButton::Right), vec![0x0204, 0x0205, 0x007B]);
    assert_eq!(click_sequence(4, MouseButton::Left), vec![0x0201, 0x0202, 0x0400]);
    assert_eq!(click_sequence(0, MouseButton::Left), vec![0x0201, 0x0202]);
}
#[test] fn routing() {
    assert_eq!(route_copydata(1), CopyDataRoute::ParseAndForward);
    assert_eq!(route_copydata(0), CopyDataRoute::ForwardOnly);
    assert_eq!(route_copydata(3), CopyDataRoute::ForwardOnly);
}
```

- [ ] **Step 2: Chạy test, xác nhận thất bại**

Run: `cargo test -p windypill-core --test tray_proto`
Expected: FAIL (`tray_proto` chưa có).

- [ ] **Step 3: Cài đặt `tray_proto.rs`**

Bố cục byte (little-endian, handle luôn 32-bit trong dữ liệu khay), tổng 964 byte; payload < 32 byte → `None`; trường nằm ngoài độ dài payload coi như vắng:

```text
0   u32 signature (0x34753423)      4   u32 message (NIM_*)
8   u32 cbSize                      12  u32 hWnd
16  u32 uID                         20  u32 uFlags
24  u32 uCallbackMessage            28  u32 hIcon
32  [u16;128] szTip                 288 u32 dwState
292 u32 dwStateMask                 296 [u16;256] szInfo
808 u32 uTimeoutOrVersion           812 [u16;64] szInfoTitle
940 u32 dwInfoFlags                 944 [u8;16] guidItem
960 u32 hBalloonIcon
```

Chuỗi UTF-16 cắt ở ký tự 0. `tip` chỉ có khi `NIF_TIP`; `info_*` chỉ có khi `NIF_INFO`; `guid` chỉ có khi `NIF_GUID`; `version` đọc từ `uTimeoutOrVersion` khi message là `SetVersion`. Khoá nhận dạng icon: `guid` nếu có, ngược lại `(owner_hwnd, uid)`. `Modify` chỉ ghi đè trường có cờ tương ứng (`NIF_MESSAGE` → callback, `NIF_ICON` → icon, `NIF_TIP` → tip); luôn cập nhật `owner_hwnd`/`uid`. v4: wParam = `(x as u16) | (y as u16) << 16`, lParam = `(msg & 0xFFFF) | (uid << 16)`; cũ: wParam = `uid`, lParam = `msg`.

- [ ] **Step 4: Chạy test, xác nhận đạt**

Run: `cargo test -p windypill-core --test tray_proto`
Expected: 14 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/core
git commit -m "feat(core): tray notify protocol parsing, state and click routing"
```

---

### Task 5: Ẩn/khôi phục taskbar an toàn (`windypill-core` + `windypill-platform`)

**Files:**
- Create: `crates/core/src/taskbar_guard.rs`
- Create: `crates/platform/src/taskbar.rs`, `crates/platform/src/crash.rs`
- Modify: `crates/core/src/lib.rs`, `crates/platform/src/lib.rs`
- Test: `crates/core/tests/taskbar_guard.rs`

**Interfaces:**
- Produces (core):
  - `pub trait TaskbarOps { fn taskbar_windows(&self) -> Vec<isize>; fn set_visible(&self, hwnd: isize, visible: bool); fn autohide(&self) -> bool; fn set_autohide(&self, on: bool); }`
  - `pub struct TaskbarGuard<O: TaskbarOps> { .. }` với `pub fn hide(ops: O) -> Self`, `pub fn rehide(&self)`, `pub fn restore(&mut self)` (idempotent), `pub fn original_autohide(&self) -> bool`, và `impl Drop` gọi `restore`
  - `pub fn restore_with<O: TaskbarOps>(ops: &O, original_autohide: bool)` — dùng chung cho Drop và crash hook
- Produces (platform):
  - `pub struct Win32TaskbarOps;` impl `TaskbarOps`: `FindWindowW("Shell_TrayWnd")` + `EnumWindows` lấy mọi `Shell_SecondaryTrayWnd`, **bỏ cửa sổ có `GetWindowThreadProcessId` = tiến trình hiện tại**; ẩn/hiện bằng `ShowWindow(SW_HIDE / SW_SHOWNA)`; auto-hide qua `SHAppBarMessage(ABM_GETSTATE / ABM_SETSTATE)` giữ nguyên bit `ABS_ALWAYSONTOP`
  - `pub fn install_crash_restore(original_autohide: bool)` — panic hook (gọi hook cũ sau khi khôi phục) + `SetUnhandledExceptionFilter`, cả hai gọi `restore_with(&Win32TaskbarOps, original_autohide)`

- [ ] **Step 1: Viết test thất bại (fake ops)**

```rust
use std::cell::RefCell;
use windypill_core::taskbar_guard::*;
#[derive(Default)] struct Fake { wins: RefCell<Vec<(isize, bool)>>, auto: RefCell<bool>, auto_calls: RefCell<u32> }
impl TaskbarOps for &Fake {
    fn taskbar_windows(&self) -> Vec<isize> { self.wins.borrow().iter().map(|w| w.0).collect() }
    fn set_visible(&self, h: isize, v: bool) { for w in self.wins.borrow_mut().iter_mut() { if w.0 == h { w.1 = v } } }
    fn autohide(&self) -> bool { *self.auto.borrow() }
    fn set_autohide(&self, on: bool) { *self.auto.borrow_mut() = on; *self.auto_calls.borrow_mut() += 1; }
}
fn fake() -> Fake { let f = Fake::default(); *f.wins.borrow_mut() = vec![(1, true), (2, true)]; f }

#[test] fn hide_hides_all_and_sets_autohide() {
    let f = fake(); let _g = TaskbarGuard::hide(&f);
    assert!(f.wins.borrow().iter().all(|w| !w.1)); assert!(*f.auto.borrow());
}
#[test] fn restore_returns_original() {
    let f = fake(); let mut g = TaskbarGuard::hide(&f); g.restore();
    assert!(f.wins.borrow().iter().all(|w| w.1)); assert!(!*f.auto.borrow());
}
#[test] fn original_autohide_true_is_kept() {
    let f = fake(); *f.auto.borrow_mut() = true; let mut g = TaskbarGuard::hide(&f); g.restore(); assert!(*f.auto.borrow());
}
#[test] fn restore_is_idempotent() {
    let f = fake(); let mut g = TaskbarGuard::hide(&f); g.restore(); g.restore(); drop(g);
    assert_eq!(*f.auto_calls.borrow(), 2);
}
#[test] fn drop_restores() { let f = fake(); { let _g = TaskbarGuard::hide(&f); } assert!(f.wins.borrow().iter().all(|w| w.1)); }
#[test] fn rehide_after_explorer_restart() {
    let f = fake(); let g = TaskbarGuard::hide(&f);
    *f.wins.borrow_mut() = vec![(3, true)]; g.rehide();
    assert!(!f.wins.borrow()[0].1);
}
#[test] fn panic_path_restores() {
    let f = fake(); *f.auto.borrow_mut() = false; let _g = TaskbarGuard::hide(&f);
    restore_with(&&f, false);
    assert!(f.wins.borrow().iter().all(|w| w.1)); assert!(!*f.auto.borrow());
}
```

- [ ] **Step 2: Chạy test, xác nhận thất bại**

Run: `cargo test -p windypill-core --test taskbar_guard`
Expected: FAIL (`taskbar_guard` chưa có).

- [ ] **Step 3: Cài đặt `taskbar_guard.rs`**, rồi `taskbar.rs` và `crash.rs` theo Interfaces.

- [ ] **Step 4: Chạy test, xác nhận đạt**

Run: `cargo test -p windypill-core --test taskbar_guard` → 7 passed; `cargo build -p windypill-platform` → Finished.

- [ ] **Step 5: Commit**

```bash
git add crates/core crates/platform
git commit -m "feat: hide/restore Windows taskbar with crash safety"
```

---

### Task 6: AppBar dải trên và phím tắt (`windypill-platform`)

**Files:**
- Create: `crates/platform/src/appbar.rs`, `crates/platform/src/hotkey.rs`
- Modify: `crates/platform/src/lib.rs`
- Test: `crates/platform/tests/appbar_hotkey.rs`

**Interfaces:**
- Consumes: `geometry::Rect` (Task 2)
- Produces:
  - `pub struct AppBar` với `pub fn register(hwnd: HWND, callback_msg: u32) -> windows::core::Result<AppBar>` (`ABM_NEW`), `pub fn set_rect(&mut self, wanted: Rect) -> windows::core::Result<Rect>` (`ABM_QUERYPOS` rồi `ABM_SETPOS`, cạnh `ABE_TOP`; trả rect được chấp nhận), `pub fn unregister(&mut self)` (`ABM_REMOVE`, idempotent), `impl Drop` gọi `unregister`
  - `pub enum AppBarNotify { PosChanged, FullScreen(bool), Other }`, `pub fn decode_appbar_notify(wparam: usize, lparam: isize) -> AppBarNotify` (`ABN_POSCHANGED`, `ABN_FULLSCREENAPP`)
  - `#[derive(Debug, PartialEq)] pub enum HotkeyError { Taken, Other(i32) }`, `pub fn register_hotkey(hwnd: HWND, id: i32, mods: HOT_KEY_MODIFIERS, vk: u32) -> Result<(), HotkeyError>` (`ERROR_HOTKEY_ALREADY_REGISTERED` → `Taken`), `pub fn unregister_hotkey(hwnd: HWND, id: i32)`
  - `pub const TOGGLE_HOTKEY: (HOT_KEY_MODIFIERS, u32)` = `MOD_CONTROL | MOD_ALT | MOD_NOREPEAT`, `VK_SPACE`

- [ ] **Step 1: Viết test thất bại**

```rust
// Tạo cửa sổ ẩn bằng helper `fn hidden_window() -> HWND` trong file test (CreateWindowExW lớp "STATIC").
#[test] fn second_registration_is_taken() {
    let (a, b) = (hidden_window(), hidden_window());
    let combo = (MOD_CONTROL | MOD_ALT | MOD_SHIFT, VK_F13.0 as u32);
    assert_eq!(register_hotkey(a, 1, combo.0, combo.1), Ok(()));
    assert_eq!(register_hotkey(b, 1, combo.0, combo.1), Err(HotkeyError::Taken));
    unregister_hotkey(a, 1);
}
#[test] fn decodes_fullscreen() {
    assert_eq!(decode_appbar_notify(ABN_FULLSCREENAPP as usize, 1), AppBarNotify::FullScreen(true));
    assert_eq!(decode_appbar_notify(ABN_POSCHANGED as usize, 0), AppBarNotify::PosChanged);
}
#[test] #[ignore] // đổi work area thật: chạy riêng, đóng mọi cửa sổ phóng to trước
fn appbar_reserves_top_strip() {
    let h = hidden_window();
    let mut bar = AppBar::register(h, 0x8000 + 1).unwrap();
    let got = bar.set_rect(Rect { left: 0, top: 0, right: primary_width(), bottom: 32 }).unwrap();
    assert_eq!(work_area().top, got.bottom);
    bar.unregister();
    assert_eq!(work_area().top, 0);
}
```

(`primary_width()` = `GetSystemMetrics(SM_CXSCREEN)`, `work_area()` = `SystemParametersInfoW(SPI_GETWORKAREA)`; cả hai là helper trong file test.)

- [ ] **Step 2: Chạy test, xác nhận thất bại**

Run: `cargo test -p windypill-platform --test appbar_hotkey`
Expected: FAIL (module chưa có).

- [ ] **Step 3: Cài đặt `appbar.rs`, `hotkey.rs`**

- [ ] **Step 4: Chạy test, xác nhận đạt**

Run: `cargo test -p windypill-platform --test appbar_hotkey` → 2 passed, 1 ignored.
Run: `cargo test -p windypill-platform --test appbar_hotkey -- --ignored --test-threads=1` → 1 passed.

- [ ] **Step 5: Commit**

```bash
git add crates/platform
git commit -m "feat(platform): top AppBar strip and global hotkey"
```

---

### Task 7: Cửa sổ khay `Shell_TrayWnd` của WindyPill (`windypill-platform`)

**Files:**
- Create: `crates/platform/src/tray_host.rs`
- Modify: `crates/platform/src/lib.rs`
- Test: `crates/platform/tests/tray_host.rs`

**Interfaces:**
- Consumes: `tray_proto::{parse_tray_copydata, route_copydata, TrayState, click_sequence, callback_params, MouseButton}` (Task 4); `Win32TaskbarOps` (Task 5)
- Produces:
  - `pub struct TrayHost` với `pub fn start(on_change: Box<dyn FnMut(&TrayState)>) -> windows::core::Result<TrayHost>`, `pub fn hwnd(&self) -> HWND`, `pub fn state(&self) -> &TrayState`, `pub fn reassert_topmost(&self)`, `pub fn broadcast_taskbar_created()`, `pub fn click(&self, index: usize, button: MouseButton, screen_x: i16, screen_y: i16)`
  - `pub fn explorer_tray_hwnd() -> Option<HWND>` — `Shell_TrayWnd` không thuộc tiến trình hiện tại

Hành vi `start`: `RegisterClassW("Shell_TrayWnd")` → `CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, WS_POPUP, 0,0,0,0)` → `ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW)` → `SetWindowPos(HWND_TOPMOST, SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE)` → `broadcast_taskbar_created()` (`SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW("TaskbarCreated"), 0, 0)`).
WndProc `WM_COPYDATA`: theo `route_copydata` — **luôn** `SendMessageW` nguyên gói sang `explorer_tray_hwnd()` và lấy kết quả; với `ParseAndForward` thì thêm parse + `TrayState::apply` + gọi `on_change` khi đổi, và trả `TRUE`; với `ForwardOnly` trả kết quả của Explorer. Chỉ ghi log hex 64 byte đầu của gói `dwData = 1` ở bản debug để đối chiếu offset.
`click`: `GetWindowThreadProcessId(owner)` → `AllowSetForegroundWindow(pid)` → lần lượt `PostMessageW(owner, callback_message, callback_params(..))` cho từng message trong `click_sequence`.

- [ ] **Step 1: Viết test thất bại**

```rust
#[test] #[ignore] // cần Explorer đang chạy
fn own_tray_window_is_not_treated_as_taskbar() {
    let host = TrayHost::start(Box::new(|_| {})).unwrap();
    let wins = Win32TaskbarOps.taskbar_windows();
    assert!(!wins.contains(&(host.hwnd().0 as isize)));
    assert!(explorer_tray_hwnd().is_some());
}
#[test] #[ignore] // cần Explorer và ít nhất một app có icon khay
fn receives_icons_after_broadcast() {
    let host = TrayHost::start(Box::new(|_| {})).unwrap();
    pump_messages_for(std::time::Duration::from_secs(3));
    assert!(!host.state().icons.is_empty());
}
```

(`pump_messages_for` = helper vòng `PeekMessageW`/`DispatchMessageW` trong file test.)

- [ ] **Step 2: Chạy test, xác nhận thất bại**

Run: `cargo test -p windypill-platform --test tray_host -- --ignored --test-threads=1`
Expected: FAIL (module chưa có).

- [ ] **Step 3: Cài đặt `tray_host.rs`**

- [ ] **Step 4: Chạy test, xác nhận đạt**

Run: `cargo test -p windypill-platform --test tray_host -- --ignored --test-threads=1`
Expected: 2 passed. Nếu `receives_icons_after_broadcast` trả 0 icon: ghi lại vào `docs/spike/phase0-results.md` (đây chính là câu hỏi của Cổng A), thử gọi `reassert_topmost()` rồi broadcast lại một lần trước khi kết luận.

- [ ] **Step 5: Commit**

```bash
git add crates/platform
git commit -m "feat(platform): own Shell_TrayWnd host with Explorer forwarding"
```

---

### Task 8: Cửa sổ island DirectComposition (`windypill-render`)

**Files:**
- Create: `crates/render/src/island.rs`, `crates/render/src/gfx.rs`
- Modify: `crates/render/src/lib.rs`

**Interfaces:**
- Consumes: `geometry::{island_window_rect, pill_clip_at, tray_icon_slot, hit_test, Hit, PillState}` (Task 2), `spring::{spring_segments, scale_segments, SpringSpec}` (Task 3), `tray_proto::TrayIcon` (Task 4)
- Produces:
  - `pub struct Island` với `pub fn create(monitor: Rect, scale: f32) -> windows::core::Result<Island>`, `pub fn hwnd(&self) -> HWND`, `pub fn set_state(&mut self, s: PillState)`, `pub fn state(&self) -> PillState`, `pub fn set_tray_icons(&mut self, icons: &[TrayIcon])`, `pub fn set_clock(&mut self, text: &str)`, `pub fn relayout(&mut self, monitor: Rect, scale: f32)`, `pub fn show(&self, visible: bool)`
  - Callback cho app: `pub fn on_hit(&mut self, f: Box<dyn FnMut(Hit, i16, i16)>)` (toạ độ màn hình)

Quyết định đã chốt:
- Cửa sổ: `WS_POPUP`, `WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP`, kích thước `island_window_rect`.
- Đồ hoạ (`gfx.rs`): `D3D11CreateDevice(D3D11_CREATE_DEVICE_BGRA_SUPPORT)` → `IDXGIDevice` → `DCompositionCreateDevice` + `D2D1CreateDevice`; `CreateTargetForHwnd(hwnd, topmost = true)`; một visual với surface kích thước cả cửa sổ (`DXGI_FORMAT_B8G8R8A8_UNORM`, `DXGI_ALPHA_MODE_PREMULTIPLIED`).
- Nội dung vẽ **một lần** ở dạng mở rộng (nền đen phủ vùng viên thuốc mở rộng, đồng hồ DirectWrite Segoe UI Variable căn giữa vùng idle, hàng icon khay theo `tray_icon_slot` bằng `IWICImagingFactory::CreateBitmapFromHICON` → `CreateBitmapFromWicBitmap`). Vẽ lại chỉ khi đồng hồ đổi phút hoặc khay đổi.
- Co giãn = `IDCompositionRectangleClip` trên visual: animate `Left/Right/Bottom` và 4 bán kính góc bằng `IDCompositionAnimation` dựng từ `scale_segments(spring_segments(SpringSpec::default(), 8), from, to)`; `from` lấy từ `pill_clip_at` của trạng thái hiện tại. Không có timer vẽ khung hình.
- Chuột đi xuyên: **`SetWindowRgn`** theo hình viên thuốc của trạng thái đích (rounded rect từ `pill_clip_at(0 hoặc 1)`); khi thu gọn, đặt vùng idle sau `duration_s` bằng một `SetTimer` một lần. (Không dùng `HTTRANSPARENT`: nó không chuyển click sang cửa sổ của tiến trình khác.)
- Rê chuột: `TrackMouseEvent(TME_LEAVE)`; hover 300 ms (`SetTimer` một lần, chỉ khi chuột đang ở trên viên thuốc) → `Expanded`; `WM_MOUSELEAVE` → `Idle`.
- `WM_LBUTTONUP`/`WM_RBUTTONUP` → `hit_test` → gọi callback `on_hit`.

- [ ] **Step 1: Cài đặt `gfx.rs` + `island.rs`**

- [ ] **Step 2: Chạy thử bằng ví dụ**

Thêm `crates/render/examples/island_demo.rs`: tạo `Island` trên màn hình chính, đặt đồng hồ "14:05", chạy vòng lặp `GetMessageW`.
Run: `cargo run -p windypill-render --example island_demo --release`
Expected: viên thuốc đen 120×32 ở giữa mép trên; rê chuột 300 ms thì giãn ra có nảy nhẹ, rời chuột thì thu lại; click vào vùng trong suốt cạnh viên thuốc trúng cửa sổ bên dưới (ví dụ tab trình duyệt).

- [ ] **Step 3: Đo CPU khi hiệu ứng**

Run: rê chuột ra/vào liên tục 30 giây, xem cột CPU của `island_demo.exe` trong Task Manager (tab Details).
Expected: < 2%.

- [ ] **Step 4: Commit**

```bash
git add crates/render
git commit -m "feat(render): DirectComposition island with spring clip animation"
```

---

### Task 9: Nối tất cả trong `windypill.exe`

**Files:**
- Modify: `apps/windypill/src/main.rs`
- Create: `apps/windypill/src/log.rs`, `apps/windypill/src/monitor.rs`

**Interfaces:**
- Consumes: `TaskbarGuard`, `Win32TaskbarOps`, `install_crash_restore` (Task 5); `AppBar`, `register_hotkey`, `TOGGLE_HOTKEY`, `decode_appbar_notify` (Task 6); `TrayHost` (Task 7); `Island` (Task 8)
- Produces:
  - `log.rs`: `pub fn log_line(msg: &str)` — nối dòng `"{ms_since_start} {msg}"` vào `%LOCALAPPDATA%\WindyPill\spike.log`
  - `monitor.rs`: `pub fn primary_monitor() -> (Rect, f32)` — `MonitorFromPoint(0,0, MONITOR_DEFAULTTOPRIMARY)` + `GetMonitorInfoW.rcMonitor` + `GetDpiForMonitor(MDT_EFFECTIVE_DPI)/96`
  - Tên đối tượng hệ thống: mutex `Local\WindyPill.Spike` (một phiên bản), event `Local\WindyPill.Quit` (thoát êm từ script)
  - Tham số dòng lệnh: `--test-panic` (panic sau 3 giây, để thử khôi phục taskbar)

Thứ tự khởi động trong `main`:
1. `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`; mutex — đã có thì thoát.
2. `let guard = TaskbarGuard::hide(Win32TaskbarOps)`; `install_crash_restore(guard.original_autohide())`.
3. `TrayHost::start(..)` — `on_change` gọi `island.set_tray_icons`.
4. `primary_monitor()` → `Island::create` → `AppBar::register(island.hwnd(), WM_APP + 1)` → `set_rect(appbar_rect(..))` → `island.show(true)`; `log_line("startup_ms=<n>")` ngay sau lần commit DirectComposition đầu tiên.
5. `register_hotkey(island.hwnd(), 1, TOGGLE_HOTKEY..)`: `Err(Taken)` → `log_line("hotkey_taken Ctrl+Alt+Space")` và chạy tiếp.
6. Vòng lặp `MsgWaitForMultipleObjectsEx([quit_event], INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE)`; event được set → thoát vòng lặp (Drop khôi phục taskbar).

Xử lý sự kiện:
- `TaskbarCreated` (Explorer khởi động lại): `guard.rehide()`, `tray.reassert_topmost()`, đăng ký lại AppBar + `set_rect`.
- `WM_APP + 1` (AppBar): `PosChanged` → `set_rect` lại; `FullScreen(b)` → `island.show(!b)`.
- `WM_HOTKEY` id 1: island đang hiện → `island.show(false)` + `appbar.unregister()`; ngược lại → register + `set_rect` + `show(true)`.
- `WM_DISPLAYCHANGE` / `WM_DPICHANGED` / `WM_SETTINGCHANGE`: `primary_monitor()` → `island.relayout`, `set_rect`, `guard.rehide()`.
- Đồng hồ: `SetTimer` một lần tới đầu phút kế tiếp, mỗi lần chạy thì đặt lại.
- `on_hit(TrayIcon(i), x, y)` → `tray.click(i, Left/Right, x, y)`.

- [ ] **Step 1: Cài đặt `log.rs`, `monitor.rs`, `main.rs`**

- [ ] **Step 2: Chạy và kiểm tra nhanh**

Run: `cargo run --release -p windypill`
Expected: taskbar biến mất; dải 32 px ở mép trên; mở Notepad và phóng to thì thanh tiêu đề nằm ngay dưới dải; viên thuốc hiện giờ; rê chuột mở rộng thấy hàng icon khay.

- [ ] **Step 3: Thoát êm qua event**

Run (PowerShell khác): `[System.Threading.EventWaitHandle]::OpenExisting('Local\WindyPill.Quit').Set()`
Expected: WindyPill thoát; taskbar hiện lại; cài đặt auto-hide về như trước khi chạy; `spike.log` có dòng `startup_ms=`.

- [ ] **Step 4: Thử panic**

Run: `target\release\windypill.exe --test-panic`
Expected: sau ~3 giây tiến trình kết thúc và taskbar hiện lại.

- [ ] **Step 5: Commit**

```bash
git add apps/windypill
git commit -m "feat(app): wire taskbar guard, tray host, AppBar island and hotkey"
```

---

### Task 10: Script đo hiệu năng

**Files:**
- Create: `tools/perf/measure.ps1`

**Interfaces:**
- Consumes: event `Local\WindyPill.Quit` (Task 9)
- Produces: `measure.ps1 -ExePath <path> -Minutes 10 -SampleSeconds 5 -MaxWorkingSetMB 30 -MaxCpuPercent 0.1 -OutCsv <path>`; mã thoát 0 = đạt, 1 = vượt ngân sách.

Cách đo: `Start-Process` → chờ 10 giây ổn định → mỗi `SampleSeconds` ghi `WorkingSet64` (MB) và CPU% = Δ`TotalProcessorTime` / (Δthời gian × `[Environment]::ProcessorCount`) × 100 vào CSV (`timestamp,working_set_mb,cpu_percent`) → in tóm tắt `avg_ws_mb, max_ws_mb, avg_cpu_pct` → thoát app **bằng event Quit** (không `Stop-Process`, vì giết tiến trình sẽ để lại taskbar ẩn) → so với ngưỡng.

- [ ] **Step 1: Viết script**

- [ ] **Step 2: Chạy thử 1 phút**

Run: `powershell -ExecutionPolicy Bypass -File tools\perf\measure.ps1 -ExePath target\release\windypill.exe -Minutes 1 -OutCsv perf-1min.csv`
Expected: in 3 số tóm tắt, tạo `perf-1min.csv` có ~10 dòng dữ liệu, taskbar hiện lại khi script xong, mã thoát 0 hoặc 1 tương ứng ngưỡng.

- [ ] **Step 3: Commit**

```bash
git add tools/perf/measure.ps1
git commit -m "chore(perf): idle RAM/CPU measurement script"
```

---

### Task 11: Chạy kiểm chứng và báo cáo Cổng A

**Files:**
- Create: `docs/spike/phase0-results.md`

Bảng kết quả, mỗi dòng có cột **Windows 10 22H2** và **Windows 11** (máy thật hoặc máy ảo), ghi số đo hoặc Đạt/Không + ghi chú:

| # | Kiểm tra | Cách làm | Đạt khi |
| --- | --- | --- | --- |
| 1 | RAM nghỉ | `measure.ps1 -Minutes 10` | avg ≤ 30 MB |
| 2 | CPU nghỉ | như trên | avg < 0,1% |
| 3 | Khởi động | dòng `startup_ms` trong `spike.log` | < 300 ms |
| 4 | Hiệu ứng | rê chuột 30 giây, quan sát + Task Manager | mượt, CPU < 2% |
| 5 | Dải trên | phóng to Notepad ở DPI 100% và 150% | thanh tiêu đề sát dưới dải |
| 6 | Icon khay đủ | đếm icon khay gốc trước khi chạy, so với island | bằng nhau |
| 7 | Bấm icon khay | trái/phải trên Zalo, OneDrive, bộ gõ tiếng Việt | đúng hành vi, menu nổi trên cùng |
| 8 | App quyền admin | chạy một app có icon khay bằng "Run as administrator" | icon hiện |
| 9 | Đồ gốc Windows | phím Win (Start), Win+A, Win+N, Win+B, Alt+Tab, Win+Tab | mở được; ghi vị trí bảng |
| 10 | Win+1…9 | ghim 3 app vào taskbar trước khi chạy, bấm Win+1…3 | mở đúng app (nếu không: ghi lại → Giai đoạn 2 tự gán) |
| 11 | Explorer khởi động lại | `Stop-Process -Name explorer` | trong 5 giây: taskbar ẩn lại, icon khay về đủ, dải còn |
| 12 | Panic | `windypill.exe --test-panic` | taskbar hiện lại |
| 13 | Bị giết cứng | `taskkill /F /IM windypill.exe` | ghi nhận; khởi động lại Explorer là taskbar hiện lại |
| 14 | Phím Ctrl+Alt+Space | bật Unikey/EVKey rồi chạy | không có `hotkey_taken`; ẩn/hiện trả lại dải |
| 15 | Toàn màn hình | video YouTube F11 | island ẩn, thoát F11 thì hiện lại |
| 16 | Thoát êm | event Quit | taskbar và auto-hide như ban đầu |

Cuối file: mục **Quyết định Cổng A** — Đạt nếu dòng 1, 4, 6 đạt trên cả hai bản Windows → giữ Rust; nếu không, ghi rõ dòng nào trượt và đề xuất (chuyển C++ chỉ khi lý do là RAM/hiệu ứng; khay trượt thì sửa trong Rust).

- [ ] **Step 1: Chạy toàn bộ test tự động**

Run: `cargo test --workspace` rồi `cargo test --workspace -- --ignored --test-threads=1`
Expected: tất cả passed.

- [ ] **Step 2: Chạy 16 kiểm tra trên Windows 11, điền bảng**

- [ ] **Step 3: Chạy 16 kiểm tra trên Windows 10 22H2, điền bảng**

- [ ] **Step 4: Viết quyết định Cổng A**

- [ ] **Step 5: Commit**

```bash
git add docs/spike/phase0-results.md
git commit -m "docs(spike): phase 0 results and Gate A decision"
```

---

## Ngoài phạm vi Giai đoạn 0

- Kiểm chứng sự kiện thông báo (`UserNotificationListener` + identity package) dời sang đầu Giai đoạn 3, vì cần ký gói và không ảnh hưởng quyết định Rust/C++.
- Danh sách cửa sổ, app ghim, lịch, mờ island khi kéo cửa sổ (Snap Layouts) thuộc Giai đoạn 2.

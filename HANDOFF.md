# HANDOFF — WindyPill
Updated: 2026-12-02 09:25

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Giai đoạn 1a đã merge vào `main`. Giai đoạn 1b: task 1–9 và soát toàn nhánh xong trên `feat/dashboard-modules` (b09985d), test xanh, build release ở `target-1b/release/windypill.exe`.
Bản demo đã mở cho Bill (pid 14776 lúc 09:20); Bill đang thử, chưa báo kết quả (vẽ, thumbnail DWM, focus, Alt+Space chưa ai thấy chạy). Danh sách thử: `.superpowers/sdd/2026-12-01-dashboard-modules/manual-test-final.md` (15 điểm).

## Decisions
**Sản phẩm**
- Làm và kiểm chứng trên Windows 10 trước; Windows 11 sau khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` (`measure.ps1 -BaselineProcess explorer`); CPU nghỉ < 0,1%, 0 request mạng; timer một lần chỉ khi có việc, lúc nghỉ 0 timer
- Island là overlay (AppBar cao 0 chỉ để nhận `ABN_FULLSCREENAPP`); app toàn màn hình: thu thành vạch, rê 300 ms hiện, rời 2 s thu
- Viên thuốc: idle 128×26; rê 300 ms chỉ kéo dài một hàng (đồng hồ + icon hệ thống, không khay); bấm hoặc Alt+Space mới mở dashboard 540 DIP (not rê để mở)
- Tự ẩn: tick trong menu chuột phải (`HKCU\Software\WindyPill\AutoHide`); menu/bảng/ô nhập/kéo thanh trượt chặn thu
- Bảng hệ thống: rời chuột đóng sau 800 ms (trừ khi đang gõ mật khẩu / nối Wi-Fi); icon hệ thống bấm trái mở bảng, chuột phải mở Settings Windows
- Bluetooth không ghép đôi trong island (mở Settings); ô nhập lấy phím qua hook bàn phím khi có focus (vượt EVKey Telex)
- Taskbar: giữ Explorer, chỉ ẩn taskbar, trạng thái gốc ở `HKCU\Software\WindyPill`, khôi phục khi thoát/crash/đăng xuất, `--restore` để cứu
- Dashboard nhiều trang lật bằng con lăn + cột chấm; trang 1 = ô tìm đa năng + dải app đang mở (thứ tự cố định, rê 400 ms hiện thumbnail DWM sống); trang 2 = ô Điều khiển nhanh; footer icon ⚙ ⌃ ⏻ ⊞, tắt được
- Chuyển app: `SetForegroundWindow` + thử lại một lần với tiêm Alt; thu nhỏ thì `ShowWindowAsync(SW_RESTORE)`; không `ShowWindow` đồng bộ chéo tiến trình
- Ô tìm: cửa sổ · app đã cài · Settings · lệnh · file (Windows Search) · web (mở trình duyệt, WindyPill không tự gọi mạng)
- Thay hẳn PowerToys, giữ Alt+Space = dashboard; dùng cá nhân, gói cài offline Inno Setup, không ký số

**Cách làm và tiết kiệm token**
- Mỗi phiên một mốc: sau đợt thử tay của Bill thì Save handoff rồi mở phiên mới
- Trước khi build tính năng có UI: viết một đoạn hành vi cho Bill duyệt (thiếu bước này từng tốn 3 vòng sửa)
- Agent Sonnet mặc định; Opus chỉ cho soát toàn nhánh và việc khó (hook, race, DWM); không resume agent có context > 250k
- Brief ghi sẵn file:line và mẫu; review package `git diff -U3`; Minor không mở vòng sửa riêng, gom vào soát cuối
- Song song bằng worktree (`isolation: worktree`) khi không chung file; build release một lần, Bill thử tay ≤ 15 điểm
- Khi spec không trả lời mà câu trả lời đổi thứ được build: dừng và hỏi Bill

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn thử tay 7–15 của Task 11, Shift+`, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn (O1–O6)
3. [x] Giai đoạn 1a · Bảng hệ thống
4. [~] Giai đoạn 1b · Dashboard + chuyển app + tìm đa năng — code xong, chờ Bill thử tay, sửa lỗi thấy được, đo RAM, merge
5. [ ] Giai đoạn 1c · Phần còn lại của MVP lõi (nhạc đang phát, timer, lịch…)
6. [ ] Giai đoạn 2 · Thay taskbar
7. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
8. [ ] Giai đoạn 4 · Online
9. [ ] Giai đoạn 5 · Dashboard và công cụ dev
10. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Bill thử `target-1b/release/windypill.exe` theo `manual-test-final.md` (thoát bản cũ bằng event `Local\WindyPill.Quit`, mở bản mới bằng `& explorer.exe <exe>`); ghi kết quả vào `docs/spike/dashboard-modules-results.md`
2. Sửa lỗi Bill thấy, build lại release (bản cũ pid 10908 từng khoá `target/release`: build vào `--target-dir target-1b` hoặc thoát nó trước)
3. Chạy `tools/perf/measure.ps1 -Minutes 10 -BaselineProcess explorer` (mặt DComp mới lớn thường trực +2,4 MB, chưa đo); vượt thì cấp phát mặt lớn lúc mở dashboard
4. Merge `feat/dashboard-modules` vào `main`, rồi lên kế hoạch 1c

## Open
- Bill quyết: Customize bỏ hai dòng chú thích `Viên thuốc`/`Vạch thu nhỏ` (để chứa công tắc footer) — giữ hay trả lại + cho bảng cuộn?
- Bill quyết: > 6 cửa sổ thì 3 thumbnail + danh sách tiêu đề (đang làm) hay 6 thumbnail + danh sách?
- Bill quyết: bấm hàng 1 của bảng đang mở có chuyển sang dashboard không; có cần UI `Không tìm thấy` khi mở/launch lỗi (hiện chỉ log).
- Khay thiếu app không đăng ký lại khi nhận TaskbarCreated (NVDisplay.Container, PowerToys.Awake…): đề xuất đọc toolbar khay Explorer lúc khởi động — chờ duyệt. Icon exe làm mất trạng thái icon khay (OneDrive) — cần xác nhận chấp nhận. Chặn giai đoạn 2.

## Watch out
- Git Bash lỗi fork: mọi lệnh dùng PowerShell; sửa file bằng Edit tool; commit message ghi file không BOM rồi `git commit -F`
- Không thoát WindyPill bằng `Stop-Process`: dùng event `Local\WindyPill.Quit`; kẹt taskbar thì `windypill.exe --restore`; WindyPill đang chạy khoá exe release — không `cargo clean`, kiểm cảnh báo bằng `cargo check --release --all-targets`
- `Local\WindyPill.DebugToggle` chỉ có ở bản debug; log khi Bill tự chạy ở LOCALAPPDATA thật, Claude không đọc được (nhờ Bill chép vào repo)
- Không dùng `f32::clamp` với cận tính ra (panic trong wndproc → abort, taskbar hiện lại): dùng `max().min()`; callback hệ thống bọc `worker::guard_callback`
- Tool không gửi chuột tới island được: việc cần rê chuột phải nhờ Bill
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`
- Agent trong worktree không ghi được vào checkout chính (`.superpowers` git-ignored): report nằm trong worktree, controller chép sang; hai task cùng sửa `crates/platform/Cargo.toml` thì gộp feature tay
- Chỉ mục Windows Search mất ~47 s mới thấy file mới tạo: test file dùng file đã có sẵn
- Khi nhờ Bill thử một danh sách app: dặn mở app trước rồi mới bấm Làm mới
- Không bao giờ gọi `BluetoothSetServiceState` (từng làm AW-V80 mất dịch vụ âm thanh)
- Giới hạn dùng 5 giờ cắt agent giữa chừng: việc đã làm còn trong worktree, resume bằng SendMessage

## Pointers
- `.superpowers/sdd/2026-12-01-dashboard-modules/` (git-ignored): `progress.md` sổ (mọi `Ruling:`, Minor), `final-review.md` (soát toàn nhánh + bảng triage + 15 điểm thử tay), `manual-test-final.md`, `task-N-report/review.md`
- `docs/spike/dashboard-modules-results.md` — kết quả 1b + danh sách Ruling; `docs/spike/system-panels-results.md` — 1a; `docs/spike/phase0-results.md` — Cổng A
- `docs/superpowers/specs/2026-12-01-dashboard-modules-design.md` — spec 1b; `docs/superpowers/plans/2026-12-01-dashboard-modules.md` — plan 1b
- `apps/windypill/src/dashboard.rs` + `main.rs` — nối dashboard; `crates/core/src/panel/dashboard.rs` — model; `crates/render/src/thumbs.rs` — thumbnail DWM; `crates/platform/src/windows_watch.rs` — theo dõi/chuyển cửa sổ
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; `tools/perf/measure.ps1` — đo RAM/CPU
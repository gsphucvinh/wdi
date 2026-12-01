# HANDOFF — WindyPill
Updated: 2026-12-01 23:23

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Nhánh `feat/system-panels` (chưa merge vào `main`), commit code cuối e89200c: Task 1–14 xong, Bill đã thử tay pass mọi vòng trước.
Soát toàn nhánh (Opus) xong: 0 Critical, 1 Important (I1 profile Wi-Fi chưa kiểm chứng còn lại) đã sửa cùng 6 Minor rẻ + dọn code chết; 337 test pass, release 0 cảnh báo.
Build e89200c đang chạy; chờ Bill thử tay `manual-test-final.md` (13 điểm, gồm đo perf và DPI của Task 15).

## Decisions
**Sản phẩm**
- Làm và kiểm chứng trên Windows 10 (máy này) trước; Windows 11 làm sau, khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` lúc nghỉ (`measure.ps1 -BaselineProcess explorer`); CPU nghỉ < 0,1%, 0 request mạng; timer một lần chỉ khi có việc (đang kết nối, lỗi đang đếm), lúc nghỉ 0 timer
- Island là overlay (AppBar rect cao 0 chỉ để nhận `ABN_FULLSCREENAPP`); app toàn màn hình: thu thành vạch, rê 300 ms hiện, rời 2 s thu
- Viên thuốc: màu + độ mờ theo `Appearance` (mặc định đen 80%), không blur trên Win10; idle 128×26, mở rộng 380×74, bảng rộng 380 cao tối đa 360 DIP
- Tự ẩn: tick trong menu chuột phải (`HKCU\Software\WindyPill\AutoHide`); 2 s không tương tác → vạch 4 px; menu/bảng/ô nhập/kéo thanh trượt chặn thu
- Menu chuột phải: Task Manager · Tuỳ chỉnh nhanh · Tự ẩn · Cài đặt WindyPill (sắp có) · Ẩn island · Thoát và trả taskbar; phím ẩn/hiện: giữ ` rồi Space
- Bảng: chuột rời island thì đóng sau 800 ms (trừ khi đang gõ mật khẩu hoặc đang nối mạng Wi-Fi mới, tối đa 20 s); cửa sổ chỉ nhận chuột trong hình đang hiện; cuộn trên hàng thanh trượt đổi giá trị
- Đóng bảng hoặc tắt Wi-Fi giữa lúc nối mạng mới: huỷ lượt và xoá profile vừa tạo
- Icon hệ thống: bấm trái mở bảng trong island; chuột phải và hàng "Cài đặt …" mở Settings Windows
- Bấm hàng mạng/thiết bị mở dải nút (Wi-Fi: Kết nối/Ngắt kết nối/Quên/Huỷ; BT: Kết nối/Ngắt kết nối/Quên thiết bị); lỗi tự tắt sau đếm ngược 3 s
- Bluetooth không ghép đôi trong island: nút "Cài đặt Bluetooth" mở Settings; nối/ngắt tai nghe = KS ONESHOT trên mọi filter âm thanh cùng ContainerId (A2DP + HFP cùng lúc)
- Ô nhập của island lấy phím vật lý qua hook bàn phím khi có focus (vượt EVKey Telex)
- Taskbar: giữ Explorer, chỉ ẩn taskbar, trạng thái gốc lưu `HKCU\Software\WindyPill`, khôi phục khi thoát/crash/đăng xuất, `--restore` để cứu; WindyPill tự làm khay + danh sách cửa sổ (not thay shell)
- Thay hẳn PowerToys, giữ phím tắt quen; dashboard module cần vòng thiết kế với Bill; dùng cá nhân, gói cài offline Inno Setup, không ký số

**Cách làm và tiết kiệm token** (Bill yêu cầu 2026-12-01; token đốt chủ yếu do context × số lượt, không do tool thừa)
- Mỗi phiên một mốc: sau mỗi đợt thử tay của Bill thì Save handoff và mở phiên mới (phiên controller dài tự đọc lại toàn bộ lịch sử ở mỗi thông báo agent)
- Trước khi build tính năng có UI: viết một đoạn hành vi (trạng thái, nút, lỗi, timeout, chữ hiển thị) cho Bill duyệt trước — 3 vòng sửa Wi-Fi/BT vừa rồi là do thiếu bước này, tốn hơn mọi thứ khác
- Agent: Sonnet mặc định cho implementer và soát; Opus chỉ cho soát toàn nhánh và việc khó (hook, race); không resume agent đã có context > 250k — mở agent mới với brief + report
- Brief cho agent ghi sẵn file:line cần sửa và mẫu cần theo; yêu cầu dùng Grep + Read theo đoạn, không đọc cả file lớn
- Review package dùng `git diff -U3` (not -U10); task nhỏ liền nhau (vd. core + wiring) soát chung một lần
- Lỗi Minor không mở vòng sửa riêng: ghi sổ, gom vào soát cuối; chỉ Important/Critical hoặc thứ Bill sẽ gặp khi thử tay mới sửa ngay; vòng sửa chỉ Minor thì controller xem `git diff --stat` thay cho re-review
- Agent chỉ chạy test, build release một lần, dựa vào log; Bill thử tay theo danh sách ngắn (≤ 15 điểm) gom ở cuối mốc
- Song song chỉ khi các phần không chung file: mỗi agent viết code một worktree (`isolation: worktree`), controller gộp; agent soát chỉ đọc thì chạy song song được
- Khi build gặp chỗ thiết kế không trả lời mà câu trả lời đổi thứ được build: dừng và hỏi Bill

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn kiểm tra tay 7–15 của Task 11, Shift+`, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn (O1–O6)
3. [~] Giai đoạn 1a · Bảng hệ thống (15 task) — Task 1–14 + soát toàn nhánh + vòng sửa cuối xong; còn Bill thử tay cuối, báo cáo Task 15, merge
4. [ ] Giai đoạn 1b · Khung dashboard module — cần một vòng thiết kế với Bill trước
5. [ ] Giai đoạn 1c · Phần còn lại của MVP lõi (nhạc đang phát, timer, lịch…)
6. [ ] Giai đoạn 2 · Thay taskbar
7. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
8. [ ] Giai đoạn 4 · Tìm kiếm và online
9. [ ] Giai đoạn 5 · Dashboard và công cụ dev
10. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Nhận kết quả Bill thử `manual-test-final.md` (13 điểm); lỗi Bill gặp thì sửa (Sonnet implementer, xem diff), Minor thì ghi sổ
2. Nếu đo perf (điểm 7) vượt ngân sách: xét Minor perf còn mở trong `final-review.md` (powrprof nạp sẵn, WinRT ~0,5 s mỗi lần giãn, hook EVENT_OBJECT_SHOW toàn hệ thống)
3. Viết `docs/spike/system-panels-results.md` (kết quả test/perf/DPI, Ruling quan trọng từ `progress.md`, việc còn lại), commit `docs: system panels verification results`
4. Hỏi Bill merge `feat/system-panels` vào `main`; rồi mở vòng thiết kế Giai đoạn 1b (dashboard module) với Bill

## Open
- Khay thiếu app không đăng ký lại khi nhận TaskbarCreated (NVDisplay.Container, PowerToys.Awake…); đề xuất đọc toolbar khay của Explorer lúc khởi động — chờ Bill duyệt.
- Icon exe làm mất trạng thái icon khay (OneDrive đang đồng bộ) và ẩn "Safely remove hardware" — cần Bill xác nhận chấp nhận.

## Watch out
- Git Bash lỗi fork: mọi lệnh dùng PowerShell; script bash của skill SDD không chạy — package tạo bằng `& { git log ...; git diff ... } | Out-File`
- Commit message ghi file không BOM (`[IO.File]::WriteAllText(..., UTF8Encoding $false)`) rồi `git commit -F`; sửa file bằng Edit tool, không thay chuỗi bằng PowerShell
- Không thoát WindyPill bằng `Stop-Process`: dùng event `Local\WindyPill.Quit`; kẹt taskbar thì `windypill.exe --restore`; WindyPill đang chạy khoá exe release — không `cargo clean` (xoá mất exe đang chạy), kiểm cảnh báo bằng `cargo check --release --all-targets`
- `Local\WindyPill.DebugToggle` (và `tools/dev/shot.ps1 -Toggle`) chỉ có ở bản debug
- Mở WindyPill cho Bill bằng `& explorer.exe <exe>`; log khi Bill tự chạy ở LOCALAPPDATA thật, Claude không đọc được (nhờ Bill chép vào repo); Event Log WLAN-AutoConfig thì đọc được
- Không dùng `f32::clamp` với cận tính ra (panic trong wndproc → abort, taskbar hiện lại): dùng `max().min()`; callback hệ thống bọc `worker::guard_callback`
- Tool không gửi chuột tới island được: việc cần rê chuột phải nhờ Bill
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`
- Agent trong worktree không ghi được vào checkout chính: report nằm trong worktree, controller chép sang
- Giới hạn dùng 5 giờ có thể cắt agent giữa chừng: việc đã làm còn trong working tree, resume agent bằng SendMessage
- Không bao giờ gọi `BluetoothSetServiceState` (từng làm AW-V80 mất dịch vụ âm thanh)

## Pointers
- `.superpowers/sdd/2026-12-01-system-panels/` (git-ignored): `progress.md` sổ chung (mọi `Ruling:`, Minor deferred); `task-<n>-brief/report/review.md`; `final-review.md` soát toàn nhánh (bảng triage Minor); `final-fix-report.md`; `manual-test-final.md` đang chờ Bill
- `apps/windypill/src/panels.rs` — bộ điều khiển bảng; mẫu bảng mới: `crates/core/src/panel/volume.rs` + `crates/platform/src/audio.rs`; lỗi tự tắt: `crates/core/src/panel/notice.rs`
- `docs/superpowers/plans/2026-12-01-system-panels.md` — kế hoạch 15 task; spec `docs/superpowers/specs/2026-12-01-system-panels-design.md`
- `.superpowers/sdd/2026-12-01-system-panels/phase0-review.md` — Minor Giai đoạn 0; `docs/spike/phase0-results.md` — báo cáo Cổng A
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; bản gốc https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ
- `tools/perf/measure.ps1` — đo RAM/CPU; `crates/platform/examples/bt_spike.rs` — thử nối/ngắt BT

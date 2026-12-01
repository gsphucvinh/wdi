# HANDOFF — WindyPill
Updated: 2026-12-02 01:17

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Giai đoạn 1a xong và đã merge vào `main` (44b65eb); báo cáo `docs/spike/system-panels-results.md`.
Giai đoạn 1b trên nhánh `feat/dashboard-modules`: thiết kế lại thành dashboard nhiều trang + trình chuyển app (spec Bill duyệt 2026-12-02); spec và plan 11 task Bill đã duyệt; Task 1 (spike) xong, commit d5ac841; task 2–10 chưa làm.

## Decisions
**Sản phẩm**
- Làm và kiểm chứng trên Windows 10 (máy này) trước; Windows 11 làm sau, khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` lúc nghỉ (`measure.ps1 -BaselineProcess explorer`); CPU nghỉ < 0,1%, 0 request mạng; timer một lần chỉ khi có việc (đang kết nối, lỗi đang đếm), lúc nghỉ 0 timer
- Island là overlay (AppBar rect cao 0 chỉ để nhận `ABN_FULLSCREENAPP`); app toàn màn hình: thu thành vạch, rê 300 ms hiện, rời 2 s thu
- Viên thuốc: màu + độ mờ theo `Appearance` (mặc định đen 80%), không blur trên Win10; idle 128×26, mở rộng rộng 380 (1b bỏ hàng khay, còn một hàng), bảng rộng 380 cao tối đa 360 DIP, dashboard rộng 540
- Tự ẩn: tick trong menu chuột phải (`HKCU\Software\WindyPill\AutoHide`); 2 s không tương tác → vạch 4 px; menu/bảng/ô nhập/kéo thanh trượt chặn thu
- Menu chuột phải: Task Manager · Tuỳ chỉnh nhanh · Tự ẩn · Cài đặt WindyPill (sắp có) · Ẩn island · Thoát và trả taskbar; phím ẩn/hiện: giữ ` rồi Space
- Bảng: chuột rời island thì đóng sau 800 ms (trừ khi đang gõ mật khẩu hoặc đang nối mạng Wi-Fi mới, tối đa 20 s); cửa sổ chỉ nhận chuột trong hình đang hiện; cuộn trên hàng thanh trượt đổi giá trị
- Icon hệ thống: bấm trái mở bảng trong island; chuột phải mở Settings Windows; lỗi trong bảng tự tắt sau 3 s
- Bluetooth không ghép đôi trong island (mở Settings); nối/ngắt tai nghe = KS ONESHOT trên mọi filter âm thanh cùng ContainerId
- Ô nhập của island lấy phím vật lý qua hook bàn phím khi có focus (vượt EVKey Telex)
- Taskbar: giữ Explorer, chỉ ẩn taskbar, trạng thái gốc lưu `HKCU\Software\WindyPill`, khôi phục khi thoát/crash/đăng xuất, `--restore` để cứu; WindyPill tự làm khay + danh sách cửa sổ (not thay shell)
- Dashboard (1b): rê viên thuốc chỉ kéo dài (đồng hồ + icon hệ thống, bỏ hàng khay); bấm hoặc Alt+Space mới mở dashboard (not rê để mở: dễ bật nhầm)
- Dashboard nhiều trang lật bằng con lăn, cột chấm mép phải; trang 1 = ô tìm + dải icon app đang mở (gom theo app, thứ tự cố định theo lúc mở, tối đa 2 hàng rồi `⋯ +N` ra danh sách, rê 400 ms hiện thumbnail DWM sống); trang 2 = ô Điều khiển nhanh; footer chỉ icon ⚙ ⌃ ⏻ ⊞, tắt được
- Dashboard là bảng trong cửa sổ island (not cửa sổ riêng; not thumbnail bằng PrintWindow); danh sách cửa sổ kéo từ Giai đoạn 2 lên 1b
- Chuyển app (spike Task 1): `SetForegroundWindow`, foreground ≠ đích thì thử lại một lần với tiêm Alt; thu nhỏ thì `ShowWindowAsync(SW_RESTORE)` trước
- Thumbnail DWM đăng ký trên HWND cửa sổ vẽ (DComp target) của `Island` (not cửa sổ nhận chuột: bị nền DComp che)
- Ô tìm đa năng như search taskbar (Bill chọn 2026-12-02, kéo từ Giai đoạn 4 lên): cửa sổ đang mở · app đã cài · trang Settings · lệnh · file (chỉ mục Windows Search) · web (mở trình duyệt, WindyPill không tự gọi mạng); tuỳ biến ô bằng menu chuột phải + ô "+" (not kéo thả)
- Thông tin chọn theo cài đặt ở viên thuốc mở rộng (RAM, nhiệt độ CPU, thời tiết) để 1c
- Thay hẳn PowerToys, giữ phím tắt quen (Alt+Space = dashboard); dùng cá nhân, gói cài offline Inno Setup, không ký số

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
3. [x] Giai đoạn 1a · Bảng hệ thống
4. [~] Giai đoạn 1b · Dashboard nhiều trang + chuyển app + tìm đa năng — spec, plan duyệt, spike xong; còn build task 2–9 + 7b (SDD), thử tay Task 10, merge
5. [ ] Giai đoạn 1c · Phần còn lại của MVP lõi (nhạc đang phát, timer, lịch…)
6. [ ] Giai đoạn 2 · Thay taskbar
7. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
8. [ ] Giai đoạn 4 · Online (phần tìm app/file/web đã kéo lên 1b)
9. [ ] Giai đoạn 5 · Dashboard và công cụ dev
10. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Chạy SDD task 2–9 + 7b của `docs/superpowers/plans/2026-12-01-dashboard-modules.md`, sổ ở `.superpowers/sdd/2026-12-01-dashboard-modules/progress.md` (đã có Ruling Task 1): 2, 3, 6, 7, 7b song song được bằng worktree; 4→5→8→9 nối tiếp
2. Task 7 `activate_window` và Task 8 thumbnail theo `spike-report.md` cùng thư mục
3. Task 10: gom thử tay cho Bill (gọn nhất có thể), thêm các ca spike chưa thử (app thu nhỏ, Explorer, VS Code, Settings đang hiện), rồi `docs/spike/dashboard-modules-results.md`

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
- Không gọi `ShowWindow` đồng bộ lên cửa sổ app khác từ luồng UI (spike từng treo): dùng `ShowWindowAsync`
- Khi nhờ Bill thử tay một danh sách app: dặn mở app trước rồi mới bấm Làm mới (spike thử 4 lần chỉ có Chrome và Claude)
- Không bao giờ gọi `BluetoothSetServiceState` (từng làm AW-V80 mất dịch vụ âm thanh)

## Pointers
- `.superpowers/sdd/2026-12-01-system-panels/` (git-ignored): `progress.md` sổ chung (mọi `Ruling:`, Minor deferred); `task-<n>-brief/report/review.md`; `final-review.md` soát toàn nhánh (bảng triage Minor); `final-fix-report.md`; `manual-test-final.md` (Bill đã pass)
- `apps/windypill/src/panels.rs` — bộ điều khiển bảng; mẫu bảng mới: `crates/core/src/panel/volume.rs` + `crates/platform/src/audio.rs`; lỗi tự tắt: `crates/core/src/panel/notice.rs`
- `docs/superpowers/specs/2026-12-01-dashboard-modules-design.md` — spec 1b; `docs/superpowers/plans/2026-12-01-dashboard-modules.md` — plan 1b
- `.superpowers/brainstorm/layout-v2.html` (git-ignored) — mockup dashboard Bill đã chọn
- `docs/spike/system-panels-results.md` — kết quả 1a, Minor còn mở; `docs/spike/phase0-results.md` — báo cáo Cổng A
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; bản gốc https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ
- `tools/perf/measure.ps1` — đo RAM/CPU; `crates/platform/examples/bt_spike.rs` — thử nối/ngắt BT; `crates/platform/examples/switch_spike.rs` — thử chuyển app + thumbnail (log và `spike-report.md` trong `.superpowers/sdd/2026-12-01-dashboard-modules/`)

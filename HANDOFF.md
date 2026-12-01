# HANDOFF — WindyPill
Updated: 2026-12-01 23:20

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Nhánh `feat/system-panels` (chưa merge vào `main`), commit cuối a0ec275: Task 1–14 xong và đã qua soát; bảng âm lượng, pin, Wi-Fi, Bluetooth chạy thật.
Đã qua 3 vòng sửa theo thử tay của Bill; vòng 3 (Wi-Fi timeout 20 s, lỗi đếm ngược 3 s, "Không có Internet", bỏ Thêm thiết bị BT) đã soát, CHƯA thử tay.
Bluetooth Kết nối / Ngắt kết nối / Quên thiết bị Bill đã thử ổn.

## Decisions
- Làm và kiểm chứng trên Windows 10 (máy này) trước; Windows 11 làm sau, khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` lúc nghỉ (đo bằng `measure.ps1 -BaselineProcess explorer`); CPU nghỉ < 0,1%, 0 timer định kỳ, 0 request mạng
- Island là overlay, không giữ chỗ: AppBar đăng ký rect cao 0 chỉ để nhận `ABN_FULLSCREENAPP`
- App toàn màn hình: island thu thành vạch (not ẩn hẳn), rê 300 ms hiện lại, rời 2 s thu lại
- Viên thuốc: màu + độ mờ theo `Appearance` (mặc định đen 80%), không blur trên Windows 10; blur bo tròn làm khi lên Win11
- Tự ẩn: tick trong menu chuột phải, lưu `HKCU\Software\WindyPill\AutoHide`; 2 s không tương tác → vạch 4 px sát mép, không bóng/viền; menu/bảng/ô nhập/kéo thanh trượt chặn thu
- Chuột rời island khi đang mở bảng: đóng sau 800 ms, quay lại thì huỷ
- Menu chuột phải (Win32, tối nếu có): Task Manager · Tuỳ chỉnh nhanh · Tự ẩn · Cài đặt WindyPill (sắp có) · Ẩn island · Thoát và trả taskbar
- Bảng Tuỳ chỉnh nhanh: không tiêu đề, có viên thuốc mẫu + vạch mẫu, màu RGB hiện tại (Bill chấp nhận); Áp dụng mới ghi registry, đóng khi chưa áp dụng thì trả về đã lưu
- Kích thước viên thuốc: idle 128×26, mở rộng 380×74, bảng rộng 380 cao tối đa 360 DIP
- Cửa sổ island chỉ nhận chuột trong hình đang hiện; vạch nuốt click/cuộn
- Phím ẩn/hiện island: giữ ` rồi bấm Space, hook bàn phím chạy ở luồng riêng
- Icon hệ thống: bấm trái mở bảng riêng trong island; chỉ hàng "Cài đặt …" và chuột phải mở Settings Windows
- Trạng thái auto-hide gốc của taskbar lưu ở `HKCU\Software\WindyPill`; khôi phục khi thoát, crash, đăng xuất; `windypill.exe --restore` để cứu taskbar
- Thay taskbar: giữ Explorer chạy, chỉ ẩn taskbar; WindyPill tự làm khay + danh sách cửa sổ (not thay shell)
- Thay hẳn PowerToys, giữ phím tắt quen; dashboard module làm sau bảng hệ thống, cần vòng thiết kế với Bill
- Chạy kế hoạch kiểu subagent-driven: mỗi task một agent làm + một agent soát; sổ tiến độ là nguồn sự thật
- Kiểm chứng tiết kiệm token: agent chỉ chạy test, build release một lần, dựa vào log; danh sách thử tay cho Bill (not chụp ảnh/chạy app thật nhiều lần)
- Task 9–14 làm liền một mạch, Bill thử tay một lần ở cuối (gom điểm thử của mọi task, kể cả Task 8 điểm 14–18)
- Cuộn chuột trên hàng thanh trượt (rãnh, núm, icon đầu hàng) đổi giá trị thanh trượt; chỗ khác trong bảng thì cuộn bảng
- Khi build gặp chỗ thiết kế không trả lời mà câu trả lời đổi thứ được build: dừng và hỏi Bill
- Timer một lần được phép khi có việc (đang kết nối, lỗi đang đếm); lúc nghỉ 0 timer
- Bấm hàng mạng/thiết bị mở dải nút (Wi-Fi: Kết nối/Ngắt kết nối/Quên/Huỷ; BT: Kết nối/Ngắt kết nối/Quên thiết bị); lỗi tự tắt sau đếm ngược 3 s
- Bluetooth không tự ghép đôi thiết bị mới: nút "Cài đặt Bluetooth" mở Settings (not tìm/ghép đôi trong island)
- Nối/ngắt tai nghe BT: KS ONESHOT_RECONNECT/DISCONNECT trên mọi filter âm thanh cùng ContainerId (A2DP + HFP cùng lúc)
- Ô nhập của island lấy phím vật lý qua hook bàn phím khi có focus (vượt EVKey Telex)
- Song song: mỗi agent viết code một worktree riêng (`isolation: worktree`), controller gộp vào `feat/system-panels`
- Dùng cá nhân; chia sẻ bằng gói cài offline .exe (Inno Setup), không ký số

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn kiểm tra tay 7–15 của Task 11, Shift+`, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn (O1–O6)
3. [~] Giai đoạn 1a · Bảng hệ thống (15 task) — Task 1–14 xong; còn Bill thử tay vòng 3, Task 15 kiểm chứng, soát toàn nhánh
4. [ ] Giai đoạn 1b · Khung dashboard module — cần một vòng thiết kế với Bill trước
5. [ ] Giai đoạn 1c · Phần còn lại của MVP lõi (nhạc đang phát, timer, lịch…)
6. [ ] Giai đoạn 2 · Thay taskbar
7. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
8. [ ] Giai đoạn 4 · Tìm kiếm và online
9. [ ] Giai đoạn 5 · Dashboard và công cụ dev
10. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Nhận kết quả Bill thử `manual-retest-round3.md` (13 điểm; điểm 13 xác nhận `wifi_auth_failed reason=0x48014` trong log); sửa lỗi Bill báo theo quy trình implementer → soát
2. Hỏi Bill kết quả các điểm chưa thử của `manual-test-9-14.md` (pin 6–10, âm lượng 1–5, mục E) nếu chưa báo
3. Task 15 (`task-15-brief.md`), rồi soát toàn nhánh trên model mạnh nhất (Minor deferred trong `progress.md` và `phase0-review.md`)
4. Đo RAM/CPU nghỉ bằng `tools/perf/measure.ps1 -BaselineProcess explorer` (powrprof nạp sẵn, đọc BT mỗi lần giãn); rồi hỏi Bill merge vào `main`

## Open
- Bill cần thử tay: đăng xuất Windows một lần khi WindyPill chạy; Shift+`, ` riêng, ` khi EVKey bật Telex; Alt+F4 thật khi ô nhập có focus, kéo thanh trượt thả ra ngoài island.
- Khay vẫn thiếu app không đăng ký lại khi nhận TaskbarCreated (NVDisplay.Container, PowerToys.Awake…); đề xuất đọc toolbar khay của Explorer lúc khởi động — chờ Bill duyệt.
- Icon exe làm mất trạng thái icon khay (OneDrive đang đồng bộ) và ẩn "Safely remove hardware" — cần Bill xác nhận chấp nhận.

## Watch out
- Git Bash lỗi fork: mọi lệnh và script dùng PowerShell; script bash của skill SDD không chạy — brief/review package tạo bằng PowerShell (`& { git log ...; git diff ... } | Out-File`)
- Commit message ghi ra file không BOM (`[IO.File]::WriteAllText(..., UTF8Encoding $false)`) rồi `git commit -F`; `Set-Content -Encoding utf8` thêm BOM
- PowerShell: thay chuỗi trong file bằng Edit tool (mảng lồng `@(@('a','b'))` bị làm phẳng từng phá cả file); `.ps1` lưu có BOM (5.1 đọc sai tiếng Việt)
- Không thoát WindyPill bằng `Stop-Process`/`taskkill`: dùng event `Local\WindyPill.Quit` (`[System.Threading.EventWaitHandle]::OpenExisting('Local\WindyPill.Quit').Set()`); kẹt taskbar thì `target\release\windypill.exe --restore`; `island_demo` thì kill được
- Mở WindyPill cho Bill thử bằng `& explorer.exe <exe>`; mở thẳng từ tool thì nó chết khi lệnh kết thúc
- Tiến trình Claude mở ghi log vào LOCALAPPDATA ảo hoá (`Packages\Claude_*\LocalCache\Local\WindyPill\spike.log`); log khi Bill tự mở thì Claude không đọc được. Crash: xem Event Log Application (Id 1000) + `%LOCALAPPDATA%\CrashDumps`; panic giờ ghi `panic …` vào spike.log
- Không dùng `f32::clamp` với cận tính ra (có thể chéo vài ulp → panic trong wndproc → abort, taskbar hiện lại): dùng `max().min()`
- Tool không di chuyển/gửi chuột tới island được (SetCursorPos, FindWindow bị chặn): việc cần rê chuột phải nhờ Bill
- WindyPill đang chạy khoá `target\release\windypill.exe`: thoát nó trước khi build release; `island_demo` còn chạy sẽ đè lên island thật khi Bill thử
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên giữa các bản DeviceContext — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`
- Không chạy hai agent viết code cùng lúc trên cùng checkout; agent soát chỉ đọc thì chạy song song được
- Windows chỉ cho island lấy focus ở lần đầu mỗi lần chạy nếu không có click thật — liên quan ô mật khẩu Wi-Fi/PIN (Panels đã xử lý focus bị từ chối)

## Pointers
- `.superpowers/sdd/2026-12-01-system-panels/manual-retest-round3.md` — danh sách thử tay đang chờ Bill; `fix-round3-brief.md`/`-report.md` — vòng sửa mới nhất
- `.superpowers/sdd/2026-12-01-system-panels/progress.md` — sổ SDD chung (Task N và O<n>): mọi `Ruling:`, trạng thái, Minor deferred (git-ignored)
- `.superpowers/sdd/2026-12-01-system-panels/task-<n>-brief.md`, `task-<n>-report.md`, `task-<n>-review.md` (và `o-<n>-…` cho overlay) — brief/báo cáo/soát; mục "Manual test points" cuối report
- `apps/windypill/src/panels.rs` — bộ điều khiển bảng (generation trong tag, Reload(SysPanel), OpenFn giữ tài nguyên); mẫu cho bảng mới: `crates/core/src/panel/volume.rs` + `crates/platform/src/audio.rs`
- `docs/superpowers/plans/2026-12-01-system-panels.md` — kế hoạch 15 task (Global Constraints, Review Focus); spec `docs/superpowers/specs/2026-12-01-system-panels-design.md`
- `.superpowers/sdd/2026-12-01-system-panels/phase0-review.md` — Minor Giai đoạn 0 cho soát cuối; `docs/spike/phase0-results.md` — báo cáo Cổng A
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; bản gốc Claude Doc https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ
- `crates/core` (logic thuần, `panel/`), `crates/render/src/island.rs` + `panel_draw.rs`, `crates/platform/src/` (Win32/COM), `apps/windypill/src/main.rs`
- `tools/perf/measure.ps1` — đo RAM/CPU; `spike.log` — log app

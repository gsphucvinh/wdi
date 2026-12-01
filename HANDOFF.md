# HANDOFF — WindyPill
Updated: 2026-12-01 16:36

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Nhánh `feat/system-panels` (chưa merge vào `main`), commit cuối 243f4af: Task 1–8 bảng hệ thống và overlay O1–O6 xong, đã qua soát, Bill thử tay ổn.
Bảng âm lượng chạy thật (kéo, tắt tiếng, đổi loa, cuộn trên icon); cuộn trên thanh trượt (243f4af) đã soát nhưng chưa thử tay — gom vào đợt thử chung.
Icon Wi-Fi, pin vẫn mở bảng tạm "Đang làm"; icon Bluetooth chưa hiện (Task 14).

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
- Dùng cá nhân; chia sẻ bằng gói cài offline .exe (Inno Setup), không ký số

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn kiểm tra tay 7–15 của Task 11, Shift+`, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn (O1–O6)
3. [~] Giai đoạn 1a · Bảng hệ thống (15 task) — Task 1–8 xong; còn 9 pin, 10–11 Wi-Fi, 12–14 Bluetooth, 15 kiểm chứng
4. [ ] Giai đoạn 1b · Khung dashboard module — cần một vòng thiết kế với Bill trước
5. [ ] Giai đoạn 1c · Phần còn lại của MVP lõi (nhạc đang phát, timer, lịch…)
6. [ ] Giai đoạn 2 · Thay taskbar
7. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
8. [ ] Giai đoạn 4 · Tìm kiếm và online
9. [ ] Giai đoạn 5 · Dashboard và công cụ dev
10. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Task 9 bảng pin (`task-9-brief.md`): implementer → soát → sửa; không mở app cho Bill thử giữa chừng
2. Task 10 rồi 11 Wi-Fi (`task-10-brief.md`, `task-11-brief.md`), cùng quy trình
3. Task 12 spike Bluetooth: đầu phiên nhắc Bill bật tai nghe Bluetooth sẵn (Ruling R4); rồi Task 13 (quyết M7: PIN BT bị từ chối focus thì mất hold) và 14
4. Build release, mở island qua `explorer.exe`, đưa Bill một danh sách thử tay gộp (Task 8 điểm 14–18 + Task 9–14); sửa lỗi Bill báo
5. Task 15, rồi soát toàn nhánh (Minor deferred trong sổ và `phase0-review.md`) và hỏi Bill merge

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
- `.superpowers/sdd/2026-12-01-system-panels/progress.md` — sổ SDD chung (Task N và O<n>): mọi `Ruling:`, trạng thái, Minor deferred (git-ignored)
- `.superpowers/sdd/2026-12-01-system-panels/task-<n>-brief.md`, `task-<n>-report.md`, `task-<n>-review.md` (và `o-<n>-…` cho overlay) — brief/báo cáo/soát; mục "Manual test points" cuối report
- `apps/windypill/src/panels.rs` — bộ điều khiển bảng (generation trong tag, Reload(SysPanel), OpenFn giữ tài nguyên); mẫu cho bảng mới: `crates/core/src/panel/volume.rs` + `crates/platform/src/audio.rs`
- `docs/superpowers/plans/2026-12-01-system-panels.md` — kế hoạch 15 task (Global Constraints, Review Focus); spec `docs/superpowers/specs/2026-12-01-system-panels-design.md`
- `.superpowers/sdd/2026-12-01-system-panels/phase0-review.md` — Minor Giai đoạn 0 cho soát cuối; `docs/spike/phase0-results.md` — báo cáo Cổng A
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; bản gốc Claude Doc https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ
- `crates/core` (logic thuần, `panel/`), `crates/render/src/island.rs` + `panel_draw.rs`, `crates/platform/src/` (Win32/COM), `apps/windypill/src/main.rs`
- `tools/perf/measure.ps1` — đo RAM/CPU; `spike.log` — log app

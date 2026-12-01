# HANDOFF — WindyPill
Updated: 2026-12-01 09:53

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Nhánh `feat/system-panels` (chưa merge vào `main`), commit cuối 3d95d3c: Task 1–6 bảng hệ thống và O1–O5 overlay xong, đã qua soát.
Island giờ là overlay (không giữ chỗ), nền mờ 80%, tự ẩn thành vạch, app toàn màn hình thì thu thành vạch; Bill đã thử tay O2 (F11) và O4.
O5 (menu chuột phải) đã build nhưng Bill chưa báo kết quả thử tay; app thật chưa nối bảng hệ thống (Task 7).

## Decisions
- Làm và kiểm chứng trên Windows 10 (máy này) trước; Windows 11 làm sau, khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` lúc nghỉ (đo bằng `measure.ps1 -BaselineProcess explorer`); CPU nghỉ < 0,1%, 0 timer định kỳ, 0 request mạng
- Island là overlay, không giữ chỗ: AppBar đăng ký rect cao 0 chỉ để nhận `ABN_FULLSCREENAPP`
- App toàn màn hình: island thu thành vạch (not ẩn hẳn), rê 300 ms hiện lại, rời 2 s thu lại
- Viên thuốc: màu + độ mờ theo `Appearance` (mặc định đen 80%), không blur trên Windows 10; blur bo tròn làm khi lên Win11
- Tự ẩn: tick trong menu chuột phải, lưu `HKCU\Software\WindyPill\AutoHide`; 2 s không tương tác → vạch 4 px sát mép, không bóng/viền; menu/bảng/ô nhập/kéo thanh trượt chặn thu
- Chuột rời island khi đang mở bảng: đóng sau 800 ms, quay lại thì huỷ
- Menu chuột phải (Win32, tối nếu có): Task Manager · Tuỳ chỉnh nhanh (mờ tới O6) · Tự ẩn · Cài đặt WindyPill (sắp có) · Ẩn island · Thoát và trả taskbar
- Kích thước viên thuốc: idle 128×26, mở rộng 380×74, bảng rộng 380 cao tối đa 360 DIP
- Cửa sổ island chỉ nhận chuột trong hình đang hiện; vạch nuốt click/cuộn
- Phím ẩn/hiện island: giữ ` rồi bấm Space, hook bàn phím chạy ở luồng riêng
- Icon hệ thống: bấm trái mở bảng riêng trong island; chỉ hàng "Cài đặt …" và chuột phải mở Settings Windows
- Trạng thái auto-hide gốc của taskbar lưu ở `HKCU\Software\WindyPill`; khôi phục khi thoát, crash, đăng xuất; `windypill.exe --restore` để cứu taskbar
- Thay taskbar: giữ Explorer chạy, chỉ ẩn taskbar; WindyPill tự làm khay + danh sách cửa sổ (not thay shell)
- Thay hẳn PowerToys, giữ phím tắt quen; dashboard module làm sau bảng hệ thống, cần vòng thiết kế với Bill
- Chạy kế hoạch kiểu subagent-driven: mỗi task một agent làm + một agent soát; sổ tiến độ là nguồn sự thật
- Kiểm chứng tiết kiệm token: agent chỉ chạy test, build release một lần, `island_demo --script` một lần, dựa vào log; sau mỗi chức năng đưa Bill danh sách thử tay (not chụp ảnh/chạy app thật nhiều lần)
- Khi build gặp chỗ thiết kế không trả lời mà câu trả lời đổi thứ được build: dừng và hỏi Bill
- Dùng cá nhân; chia sẻ bằng gói cài offline .exe (Inno Setup), không ký số

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn kiểm tra tay 7–15 của Task 11, Shift+`, báo cáo `phase0-results.md`
2. [~] Overlay + tự ẩn (O1–O6) — O1–O5 xong; còn Bill thử tay O5, rồi O6 (bảng Tuỳ chỉnh nhanh, sau Task 7)
3. [~] Giai đoạn 1a · Bảng hệ thống (15 task) — Task 1–6 xong, còn Task 7–15
4. [ ] Giai đoạn 1b · Khung dashboard module — cần một vòng thiết kế với Bill trước
5. [ ] Giai đoạn 1c · Phần còn lại của MVP lõi (nhạc đang phát, timer, lịch…)
6. [ ] Giai đoạn 2 · Thay taskbar
7. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
8. [ ] Giai đoạn 4 · Tìm kiếm và online
9. [ ] Giai đoạn 5 · Dashboard và công cụ dev
10. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Hỏi Bill kết quả thử tay O5 (11 điểm cuối `o-5-report.md`); lỗi thì sửa qua implementer + soát; xoá `target\release\windypill.running-old.exe` khi WindyPill đã chạy bản mới
2. Task 7 bảng hệ thống (`task-7-brief.md`) kèm điểm mang sang ở mục Task 6 trong sổ (refused focus xoá hold_open; Esc đi tới app, Alt+F4 do island đóng) và Ruling P0-4 (hàng đợi worker)
3. O6 bảng Tuỳ chỉnh nhanh (`docs/superpowers/plans/2026-12-01-overlay-mode.md` mục O6), bật mục menu; Bill duyệt màu RGB khi xem
4. Task 8–15 bảng hệ thống; dừng ở Task 12 nhờ Bill bật tai nghe; gom bước thử tay
5. Soát toàn nhánh (đưa mọi Minor deferred trong sổ và `phase0-review.md`) rồi hỏi Bill merge

## Open
- Bill cần thử tay: đăng xuất Windows một lần khi WindyPill chạy; Shift+`, ` riêng, ` khi EVKey bật Telex; Alt+F4 thật khi ô nhập có focus, kéo thanh trượt thả ra ngoài island.
- Khay vẫn thiếu app không đăng ký lại khi nhận TaskbarCreated (NVDisplay.Container, PowerToys.Awake…); đề xuất đọc toolbar khay của Explorer lúc khởi động — chờ Bill duyệt.
- Icon exe làm mất trạng thái icon khay (OneDrive đang đồng bộ) và ẩn "Safely remove hardware" — cần Bill xác nhận chấp nhận.
- Màu RGB do agent chọn (Than chì #2B2D31, Xanh đêm #0F172A, Tím than #1E1B4B, Rêu #1F2D1F) — Bill duyệt ở O6.

## Watch out
- Git Bash lỗi fork: mọi lệnh và script dùng PowerShell; script bash của skill SDD không chạy — brief/review package tạo bằng PowerShell (`& { git log ...; git diff ... } | Out-File`)
- Commit message ghi ra file không BOM (`[IO.File]::WriteAllText(..., UTF8Encoding $false)`) rồi `git commit -F`; `Set-Content -Encoding utf8` thêm BOM
- PowerShell: mảng lồng một phần tử `@(@('a','b'))` bị làm phẳng — vòng thay chuỗi từng phá cả file; thay chuỗi trong file bằng Edit tool
- PowerShell 5.1 đọc `.ps1` UTF-8 không BOM sai tiếng Việt: lưu script có BOM
- Không thoát WindyPill bằng `Stop-Process`/`taskkill`: dùng event `Local\WindyPill.Quit`; kẹt taskbar thì `target\release\windypill.exe --restore`; `island_demo` thì kill được
- WindyPill đang chạy khoá `target\release\windypill.exe`: thoát nó trước khi build release
- `island_demo` còn chạy sẽ đè lên island thật khi Bill thử (đồng hồ giả "00:12"): kiểm tiến trình trước khi nhờ Bill thử
- Script rê chuột không kích hover khi Bill cầm chuột: dùng `tools\dev\shot.ps1 -Toggle` hoặc SendMessage như `island_demo --script`
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên giữa các bản DeviceContext — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`
- Gói khay (dwData=1) không chuyển cho Explorer; chỉ chuyển `WM_COMMAND` và `WM_USER..0xFFFF` (trừ TaskbarCreated), timeout 500 ms
- Không chạy hai agent viết code cùng lúc trên cùng checkout; agent soát chỉ đọc thì chạy song song được
- Đo kích thước cửa sổ bằng tiến trình DPI-aware: PowerShell 5.1 báo toạ độ bị co
- Windows chỉ cho island lấy focus ở lần đầu mỗi lần chạy nếu không có click thật (`island_demo --script --focus --first type|alt|deact`)

## Pointers
- `.superpowers/sdd/2026-12-01-system-panels/progress.md` — sổ SDD chung (Task N và O<n>): mọi `Ruling:`, trạng thái, Minor deferred (git-ignored)
- `.superpowers/sdd/2026-12-01-system-panels/o-<n>-report.md`, `o-<n>-review.md` — báo cáo/soát overlay; mục "Manual test points" cuối report
- `docs/superpowers/plans/2026-12-01-overlay-mode.md`, `docs/superpowers/specs/2026-12-01-overlay-mode-design.md` — overlay O1–O6
- `docs/superpowers/plans/2026-12-01-system-panels.md` — kế hoạch 15 task (Global Constraints, Review Focus); spec `docs/superpowers/specs/2026-12-01-system-panels-design.md`
- `.superpowers/sdd/2026-12-01-system-panels/phase0-review.md` — soát Giai đoạn 0 (Minor cho soát cuối); `docs/spike/phase0-results.md` — báo cáo Cổng A
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; bản gốc Claude Doc https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ
- `crates/core/src/appearance.rs`, `auto_hide.rs`, `geometry.rs`, `island_anim.rs`, `panel/` — logic thuần
- `crates/render/src/island.rs`, `gfx.rs`, `panel_draw.rs`; `crates/render/examples/island_demo.rs` (`--script`, `--auto-hide`, `--panel`)
- `crates/platform/src/` — `settings.rs`, `context_menu.rs`, `appbar.rs`, `state_store.rs`, `crash.rs`, `tray_host.rs`, `keyhook.rs`, `sysstatus.rs`
- `tools/perf/measure.ps1` — đo RAM/CPU; `%LOCALAPPDATA%\WindyPill\spike.log` — log app (`appbar_notify`, `line_enter/leave`, `anim frames=`)

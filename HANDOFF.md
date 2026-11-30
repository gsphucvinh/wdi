# HANDOFF — WindyPill
Updated: 2026-11-30 20:23

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Giai đoạn 0: Task 1–10 xong và đã commit (10 commit trên `main`); Task 11 (kiểm chứng + Cổng A) đang làm dở.
Thay đổi chưa commit của Task 11: theo dõi taskbar tự hiện lại (WinEvent hook), không chuyển gói khay cho Explorer, phát lại TaskbarCreated một lần sau 2 giây, log `tray_icons=`.
Đo trên Win10 22H2 125%: RAM nghỉ 27,6 MB, CPU nghỉ 0,005%, island hiện sau ~90 ms, hiệu ứng 0,16% một nhân; khay nhận 9/14 icon.

## Decisions
- Hỗ trợ đầy đủ Windows 10 (22H2, tối thiểu 1809) và Windows 11
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: RAM nghỉ ≤ 30 MB, CPU nghỉ < 0,1%, 0 request mạng khi nghỉ, khởi động < 300 ms
- Island là AppBar dải ~32 px ở mép trên; cửa sổ phóng to nằm dưới; Ctrl+Alt+Space ẩn/hiện và trả dải
- Thay taskbar: giữ Explorer chạy, chỉ ẩn taskbar; WindyPill tự làm khay thật + danh sách cửa sổ (not thay shell: mất Start, Win+A, Win+N)
- Khay xây theo Windows hiện hành; Windows cập nhật làm hỏng thì phát bản vá
- Thay hẳn PowerToys, giữ phím tắt quen của PowerToys
- Có module thông báo hệ thống + trình duyệt (cần identity package ký chứng chỉ tự tạo, admin một lần)
- Dùng cá nhân; chia sẻ bằng gói cài offline .exe (Inno Setup), không ký số
- Khởi động: hiện island trước, rồi mới ẩn taskbar và đặt AppBar (bật auto-hide tốn ~750 ms)

## Roadmap
1. [~] Giai đoạn 0 · Spike kỹ thuật → Cổng A — còn Task 11 (kiểm tra 7–15, cột Win11, báo cáo, soát code)
2. [ ] Giai đoạn 1 · MVP lõi
3. [ ] Giai đoạn 2 · Thay taskbar
4. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
5. [ ] Giai đoạn 4 · Tìm kiếm và online (tìm file, Google/YouTube, module Claude)
6. [ ] Giai đoạn 5 · Dashboard và công cụ dev
7. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Thoát WindyPill đang chạy bằng event Quit (xem Watch out), rồi `cargo test --workspace` và commit các thay đổi chưa commit của Task 11, ghi ruling vào sổ tiến độ
2. Chạy lại kiểm tra 1–2 (`tools\perf\measure.ps1 -Minutes 10`) vì code khay đã đổi sau lần đo
3. Làm kiểm tra 7–15 của Task 11 (bấm icon khay, app admin, Start/Win+A/Win+N, Win+1…9, khởi động lại Explorer, taskkill, phím tắt, toàn màn hình) — hỏi Bill trước các bước tác động máy thật (đổi DPI, giết Explorer, chạy admin, bấm icon app của Bill)
4. Điền `docs/spike/phase0-results.md` (khung đã có, số liệu ở sổ tiến độ) và viết quyết định Cổng A, commit
5. Nhờ một phiên mới soát toàn bộ code (gửi kèm Review Focus của kế hoạch + các dòng `Ruling:` trong sổ), sửa lỗi Critical/Important, báo Cổng A cho Bill

## Open
- Chưa có máy Windows 11: cột Win11 của Task 11 chưa chạy, Cổng A chỉ là tạm. Cần Bill cung cấp máy/VM Win11.
- Ctrl+Alt+Space đã bị app khác giữ (`hotkey_taken`; nghi EVKey hoặc PowerToys): cần chọn phím khác hoặc gỡ phím ở app kia.
- Khay 9/14: thiếu NVDisplay.Container, PowerToys.Awake, browser_assistant và 2 icon nội bộ Explorer (không đăng ký lại khi nhận TaskbarCreated). Đề xuất: đọc sẵn icon từ toolbar khay của Explorer lúc khởi động (chỉ chạy được trên Win10) — chờ Bill duyệt.

## Watch out
- Không thoát WindyPill bằng `Stop-Process`/`taskkill`: taskbar kẹt ẩn; thoát bằng `[System.Threading.EventWaitHandle]::OpenExisting('Local\WindyPill.Quit').Set()`. Kẹt rồi thì khởi động lại Windows Explorer
- Gói khay (dwData=1) không được chuyển cho Explorer: chuyển thì Explorer xếp lại khay, hiện và đẩy taskbar lên trên cửa sổ khay của mình, làm NIM_ADD của app đi lạc
- Explorer tự hiện lại taskbar ~1 s sau khi bật auto-hide; đã có WinEvent hook ẩn lại. Đừng phát lại TaskbarCreated mỗi lần taskbar hiện: tạo vòng phản hồi
- Git Bash trên máy lỗi fork: dùng PowerShell; script helper của skill executing-plans không chạy được, sổ tiến độ ghi tay
- PowerShell 5.1 đọc `.ps1` UTF-8 không BOM sai tiếng Việt: lưu script có BOM
- Test cần DPI-aware (máy 125%), `SetCursorPos` không gây hover: dùng `SendInput`

## Pointers
- `docs/superpowers/plans/2026-11-30-phase0-spike.md` — kế hoạch Giai đoạn 0 (Task 11, Review Focus)
- `.superpowers/sdd/2026-11-30-phase0-spike/progress.md` — sổ tiến độ: mọi `Ruling:`, số đo, task đã xong (git-ignored)
- `docs/spike/phase0-results.md` — khung báo cáo Cổng A, chưa điền
- `tools/perf/measure.ps1` — đo RAM/CPU nghỉ, thoát app bằng event Quit
- `%LOCALAPPDATA%\WindyPill\spike.log` — startup_ms, ready_ms, tray_icons, hotkey_taken
- https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ — tài liệu thiết kế tổng

# HANDOFF — WindyPill
Updated: 2026-12-01 00:16

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Giai đoạn 0: Task 1–10 xong; Task 11 (kiểm chứng + Cổng A) còn dở. Bill đã thử: ` + Space bật/tắt được; bấm icon mạng/âm lượng/pin mở đúng flyout của Windows. Chưa thử Shift+` (~).
Đo 10 phút trên Win10 125%: RAM trung bình 36,9 MB, CPU 0,078%; chưa có số đo mốc `explorer.exe` để so theo ngân sách mới.
Bảng hệ thống trên island đã có thiết kế và kế hoạch (commit 0bb9478), chưa bắt đầu code.

## Decisions
- Làm và kiểm chứng trên Windows 10 (máy này) trước; Windows 11 làm sau, khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` lúc nghỉ (working set, private bytes, đo cùng script); CPU nghỉ < 0,1%, 0 request mạng, khởi động < 300 ms (not ≤ 30 MB: Bill chấp nhận dung sai)
- Island là AppBar dải 32 DIP ở mép trên; viên thuốc nổi cách mép 3 DIP, idle 128×26, mở rộng 380×74
- Vẽ từng khung bằng D2D chỉ khi có hiệu ứng/nội dung đổi, nhịp DwmFlush (not animation clip của compositor: viền rỗ, không có shadow)
- Vùng cửa sổ (SetWindowRgn) chỉ để nhận chuột, rộng hơn mép vẽ 1 px; bỏ vùng khi mở rộng
- Phím ẩn/hiện island: giữ ` rồi bấm Space, qua hook bàn phím (not Ctrl+Alt+Space: đã bị app khác giữ)
- Icon khay = icon exe của app ở cỡ px gốc; app vỏ (svchost, rundll32…) dùng icon khay gốc; icon do explorer.exe giữ bị ẩn
- Icon hệ thống: bấm trái mở bảng riêng vẽ ngay trong island (âm lượng, pin, Wi-Fi, Bluetooth); chỉ hàng "Cài đặt …" và chuột phải mới mở Settings Windows (not hộp thoại riêng hay WebView2)
- Bảng hệ thống làm đủ: thanh trượt âm lượng, chế độ hiệu năng pin, Wi-Fi nối/ngắt/nhập mật khẩu, Bluetooth nối/ngắt/ghép đôi có PIN, tất cả trên island
- Phần mở rộng của island sẽ thành dashboard module: thanh tìm kiếm rộng hết ở trên, các khối module (app đang mở, thời tiết, công cụ…), khay gom thành một cụm/nút, module thêm/bớt/cài đặt được; làm sau bảng hệ thống
- Thay taskbar: giữ Explorer chạy, chỉ ẩn taskbar; WindyPill tự làm khay thật + danh sách cửa sổ (not thay shell: mất Start, Win+A, Win+N)
- Thay hẳn PowerToys, giữ phím tắt quen của PowerToys
- Có module thông báo hệ thống + trình duyệt (cần identity package ký chứng chỉ tự tạo, admin một lần)
- Dùng cá nhân; chia sẻ bằng gói cài offline .exe (Inno Setup), không ký số
- Khởi động: hiện island trước, rồi mới ẩn taskbar và đặt AppBar (bật auto-hide tốn ~750 ms)
- Khi build gặp chỗ thiết kế không trả lời mà câu trả lời đổi thứ được build: dừng và hỏi Bill

## Roadmap
1. [~] Giai đoạn 0 · Spike kỹ thuật → Cổng A (Win10) — còn: đo mốc explorer, kiểm tra 7–15, báo cáo, soát code
2. [ ] Giai đoạn 1a · Bảng hệ thống trên island (âm lượng, pin, Wi-Fi, Bluetooth) — kế hoạch 15 task
3. [ ] Giai đoạn 1b · Khung dashboard module — cần một vòng thiết kế với Bill trước
4. [ ] Giai đoạn 1c · Phần còn lại của MVP lõi (nhạc đang phát, timer, lịch…)
5. [ ] Giai đoạn 2 · Thay taskbar
6. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
7. [ ] Giai đoạn 4 · Tìm kiếm và online (tìm file, Google/YouTube, module Claude)
8. [ ] Giai đoạn 5 · Dashboard và công cụ dev
9. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Làm Task 1 của `docs/superpowers/plans/2026-12-01-system-panels.md`: thêm `-BaselineProcess explorer` vào `tools/perf/measure.ps1`, đo 10 phút lúc Bill không dùng chuột, ghi số vào `docs/spike/phase0-results.md`
2. Nhờ Bill thử Shift+` (~), gõ ` riêng, và ` khi EVKey bật Telex
3. Làm kiểm tra 7–15 của Task 11 Giai đoạn 0 (hỏi Bill trước bước tác động máy thật), điền báo cáo, quyết định Cổng A Win10 theo ngân sách mới, commit
4. Soát toàn bộ code Giai đoạn 0 bằng một phiên/agent mới (Review Focus của kế hoạch Giai đoạn 0 + các dòng `Ruling:`), sửa lỗi Critical/Important trước khi sửa lớn `island.rs`
5. Chạy kế hoạch bảng hệ thống từ Task 2, theo cách Bill chọn (xem Open)

## Open
- Cách chạy kế hoạch bảng hệ thống: subagent-driven (mỗi task một agent + reviewer, kỹ nhất) hay native (một phiên làm hết, một reviewer cuối) — Bill chưa chọn; chặn mục 2.
- Khay vẫn thiếu app không đăng ký lại khi nhận TaskbarCreated (NVDisplay.Container, PowerToys.Awake, browser_assistant); đề xuất đọc toolbar khay của Explorer lúc khởi động — chờ Bill duyệt.
- Icon exe làm mất trạng thái của icon khay (ví dụ OneDrive đang đồng bộ) và ẩn "Safely remove hardware" của Explorer — cần Bill xác nhận chấp nhận.

## Watch out
- Shell trên máy Bill: Desktop Commander `start_process` (PowerShell trên Windows, có cargo/git); `device_bash` là VM Linux, chỉ đọc/sửa file
- Không thoát WindyPill bằng `Stop-Process`/`taskkill`: taskbar kẹt ẩn; thoát bằng `[System.Threading.EventWaitHandle]::OpenExisting('Local\WindyPill.Quit').Set()`. Kẹt rồi thì khởi động lại Windows Explorer
- Script rê chuột (SendInput) không kích hover được khi Bill đang cầm chuột: dùng `tools\dev\shot.ps1 -Toggle` (event `Local\WindyPill.DebugToggle`)
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên giữa các bản DeviceContext — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`
- Gói khay (dwData=1) không được chuyển cho Explorer: chuyển thì Explorer hiện taskbar lên trên cửa sổ khay của mình, NIM_ADD của app đi lạc
- Explorer tự hiện lại taskbar ~1 s sau khi bật auto-hide; đã có WinEvent hook ẩn lại. Đừng phát lại TaskbarCreated mỗi lần taskbar hiện: tạo vòng phản hồi
- Git Bash trên máy lỗi fork: dùng PowerShell; sổ tiến độ ghi tay; commit message nhiều dòng thì ghi ra file rồi `git commit -F`
- PowerShell 5.1 đọc `.ps1` UTF-8 không BOM sai tiếng Việt: lưu script có BOM
- `SetWindowRgn` cắt luôn hình vẽ DirectComposition: không dùng vùng để giới hạn chuột khi viên thuốc mở rộng/bảng mở (kế hoạch đổi chiều cao cửa sổ thay vào đó)

## Pointers
- `docs/superpowers/specs/2026-12-01-system-panels-design.md` — thiết kế bảng hệ thống + định hướng dashboard module (mục "Giai đoạn sau")
- `docs/superpowers/plans/2026-12-01-system-panels.md` — kế hoạch 15 task bảng hệ thống (Global Constraints, Review Focus)
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; bản gốc là Claude Doc https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ (mục ngân sách RAM 30 MB đã được thay)
- `.superpowers/sdd/2026-11-30-phase0-spike/progress.md` — sổ tiến độ Giai đoạn 0: mọi `Ruling:`, số đo (git-ignored)
- `docs/superpowers/plans/2026-11-30-phase0-spike.md` — kế hoạch Giai đoạn 0 (Task 11, Review Focus)
- `docs/spike/phase0-results.md` — khung báo cáo Cổng A, chưa điền
- `crates/render/src/gfx.rs`, `crates/render/src/island.rs` — bộ vẽ và cửa sổ island
- `crates/core/src/geometry.rs` — bố cục, hit-test; `crates/core/src/glyphs.rs` — SVG icon hệ thống; `crates/platform/src/sysstatus.rs` — đọc trạng thái, mở flyout/Settings
- `apps/windypill/src/main.rs` — vòng lặp chính, hàng sự kiện `Ev`, `App`
- `tools/perf/measure.ps1`, `perf-10min.csv` — đo RAM/CPU; `tools/dev/shot.ps1` — chụp island vào `target\shots\`
- `%LOCALAPPDATA%\WindyPill\spike.log` — startup_ms, ready_ms, tray_icons, `anim frames=`, `expand system_read_ms=`

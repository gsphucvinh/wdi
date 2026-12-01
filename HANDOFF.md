# HANDOFF — WindyPill
Updated: 2026-12-01 08:44

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Nhánh `feat/system-panels` (chưa merge vào `main`): Task 1–6 của kế hoạch bảng hệ thống xong và đã qua soát (Task 6 = island mở/đóng/đổi bảng, chuột, bàn phím, cửa sổ shadow riêng; commit cuối 7658918); sửa xong 1 Critical + 11 Important của Giai đoạn 0.
Bill thử `island_demo --panel wifi` (dữ liệu giả): đổi bảng, nhập mật khẩu, kéo âm lượng đều ổn. App thật chưa nối bảng (Task 7) và island vẫn là AppBar giữ chỗ.
Thiết kế + kế hoạch chế độ overlay (O1–O6) đã viết nhưng chưa commit; chưa bắt đầu code.

## Decisions
- Làm và kiểm chứng trên Windows 10 (máy này) trước; Windows 11 làm sau, khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` lúc nghỉ (đo bằng `measure.ps1 -BaselineProcess explorer`); CPU nghỉ < 0,1%, 0 timer định kỳ, 0 request mạng (not ≤ 30 MB)
- Island là overlay nổi trên màn hình, không giữ chỗ: app hiển thị full-screen bên dưới (not AppBar dải 32 DIP: đẩy nội dung xuống)
- Viên thuốc: nền opacity ~80%, không blur trên Windows 10 (not accent blur: chỉ phủ hình chữ nhật); blur bo tròn làm khi lên Win11
- Chế độ tự ẩn: bật/tắt bằng ô tick trong menu chuột phải của island; khi bật, không tương tác 2 giây thì thu thành vạch dày ~4 px, bo tròn hai đầu, không hiện giờ, đủ rõ để thấy
- Rê chuột lên vạch 300 ms thì viên thuốc hiện lại, hiệu ứng mượt (spring như hiện có)
- Chuột rời island khi đang mở bảng: đóng sau 800 ms, quay lại thì huỷ (not 1,5 s của spec cũ: Bill thấy chậm)
- Chuột phải vào thân island mở menu: Mở Task Manager · Tuỳ chỉnh nhanh (màu, độ mờ, dày/rộng viên thuốc và vạch, Áp dụng/Hoàn tác, là một bảng trên island) · Tự ẩn (tick) · Cài đặt WindyPill · Ẩn island · Thoát và trả taskbar; chuột phải lên icon hệ thống vẫn mở thẳng Settings Windows
- Kích thước viên thuốc: idle 128×26, mở rộng 380×74, bảng rộng 380 cao tối đa 360 DIP
- Vẽ từng khung bằng D2D chỉ khi có hiệu ứng/nội dung đổi, nhịp DwmFlush
- Cửa sổ island chỉ nhận chuột trong hình viên thuốc; shadow vẽ ở cửa sổ anh em click-through (not SetWindowRgn: cắt hình DComp)
- Phím ẩn/hiện island: giữ ` rồi bấm Space, hook bàn phím chạy ở luồng riêng
- Icon hệ thống: bấm trái mở bảng riêng trong island (âm lượng, pin, Wi-Fi, Bluetooth); chỉ hàng "Cài đặt …" và chuột phải mở Settings Windows
- Ô nhập trên island: kích hoạt chính island khi nhập (not cửa sổ bảng riêng); mật khẩu WPA chỉ ASCII in được 8–63; PIN ≤ 16 số
- Trạng thái auto-hide gốc lưu ở `HKCU\Software\WindyPill` trước khi bật; khôi phục khi thoát, crash, đăng xuất/tắt máy; `windypill.exe --restore` để cứu taskbar
- Thay taskbar: giữ Explorer chạy, chỉ ẩn taskbar; WindyPill tự làm khay + danh sách cửa sổ (not thay shell)
- Thay hẳn PowerToys, giữ phím tắt quen; có module thông báo (identity package tự ký)
- Dashboard module (tìm kiếm, khối module, khay gom một cụm) làm sau bảng hệ thống, cần vòng thiết kế với Bill
- Chạy kế hoạch kiểu subagent-driven: mỗi task một agent làm + một agent soát; sổ tiến độ là nguồn sự thật
- Khi build gặp chỗ thiết kế không trả lời mà câu trả lời đổi thứ được build: dừng và hỏi Bill
- Dùng cá nhân; chia sẻ bằng gói cài offline .exe (Inno Setup), không ký số

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — đo mốc explorer và sửa lỗi soát code xong; còn kiểm tra tay 7–15 của Task 11, Shift+`, báo cáo `phase0-results.md`
2. [ ] Chuyển island sang overlay + tự ẩn thành vạch mỏng (shortcut desktop "WindyPill - Trả taskbar" đã có, gọi `target\release\windypill.exe --restore`; gói Inno Setup sau này cũng cài shortcut này)
3. [~] Giai đoạn 1a · Bảng hệ thống (15 task) — Task 1–6 xong, còn Task 7–15 (âm lượng, pin, Wi-Fi, Bluetooth thật nằm ở Task 7–14)
4. [ ] Giai đoạn 1b · Khung dashboard module — cần một vòng thiết kế với Bill trước
5. [ ] Giai đoạn 1c · Phần còn lại của MVP lõi (nhạc đang phát, timer, lịch…)
6. [ ] Giai đoạn 2 · Thay taskbar
7. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
8. [ ] Giai đoạn 4 · Tìm kiếm và online
9. [ ] Giai đoạn 5 · Dashboard và công cụ dev
10. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Đổi thời gian đóng bảng khi chuột rời từ 1500 ms sang 800 ms: hằng `LEAVE_TIMER`/thời lượng trong `crates/render/src/island.rs`, câu "1,5 giây" trong `docs/superpowers/specs/2026-12-01-system-panels-design.md` (mục Đóng/mở bảng) và Global Constraints của `docs/superpowers/plans/2026-12-01-system-panels.md`; chạy `island_demo --script` rồi commit
2. Hỏi Bill có commit các file đang chờ không: thiết kế + kế hoạch overlay (`docs/superpowers/specs/2026-12-01-overlay-mode-design.md`, `docs/superpowers/plans/2026-12-01-overlay-mode.md`), `HANDOFF.md`, spike blur (`crates/render/examples/blur_spike.rs` + `[dev-dependencies]` trong `crates/render/Cargo.toml`)
3. Chạy O1–O5 của `docs/superpowers/plans/2026-12-01-overlay-mode.md` bằng superpowers:subagent-driven-development (dùng chung sổ `.superpowers/sdd/2026-12-01-system-panels/progress.md`, tách brief `o-N-brief.md` bằng PowerShell như các task trước); O2 cần hỏi Bill trước khi mở video toàn màn hình để thử
4. Task 7 bảng hệ thống (`task-7-brief.md`) kèm các điểm mang sang ghi cuối mục Task 6 trong sổ (refused focus xoá hold_open; Esc đi tới app còn Alt+F4 do island đóng) và Ruling P0-4 (hàng đợi worker); rồi O6 (bảng Tuỳ chỉnh nhanh)
5. Task 8–15 bảng hệ thống; dừng ở Task 12 nhờ Bill bật tai nghe; gom bước thử tay Task 8/9/11/14; cuối cùng soát toàn nhánh (đưa Minor deferred trong sổ và `phase0-review.md`) rồi hỏi Bill merge

## Open
- Bill cần thử tay: đăng xuất Windows một lần khi WindyPill chạy (đường khôi phục lúc tắt máy chưa chạy thật); Shift+`, ` riêng, ` khi EVKey bật Telex; Alt+F4 thật khi ô nhập có focus, kéo thanh trượt thả ra ngoài island (chưa thử bằng tay).
- Khay vẫn thiếu app không đăng ký lại khi nhận TaskbarCreated (NVDisplay.Container, PowerToys.Awake…); đề xuất đọc toolbar khay của Explorer lúc khởi động — chờ Bill duyệt.
- Icon exe làm mất trạng thái icon khay (OneDrive đang đồng bộ) và ẩn "Safely remove hardware" — cần Bill xác nhận chấp nhận.

## Watch out
- Git Bash lỗi fork: mọi lệnh và script dùng PowerShell; script bash của skill SDD không chạy — brief/review package tạo bằng PowerShell (`& { git log ...; git diff ... } | Out-File`)
- Commit message ghi ra file không BOM (`[IO.File]::WriteAllText(..., UTF8Encoding $false)`) rồi `git commit -F`; `Set-Content -Encoding utf8` thêm BOM vào subject
- PowerShell 5.1 đọc `.ps1` UTF-8 không BOM sai tiếng Việt: lưu script có BOM
- Không thoát WindyPill bằng `Stop-Process`/`taskkill`: dùng event `Local\WindyPill.Quit`; kẹt taskbar thì `target\release\windypill.exe --restore`
- Script rê chuột không kích hover khi Bill cầm chuột: dùng `tools\dev\shot.ps1 -Toggle`
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên giữa các bản DeviceContext — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`
- Gói khay (dwData=1) không chuyển cho Explorer; chỉ chuyển `WM_COMMAND` và `WM_USER..0xFFFF` (trừ TaskbarCreated), timeout 500 ms
- Không chạy hai agent viết code cùng lúc trên cùng checkout (đụng index git); agent soát chỉ đọc thì chạy song song được
- Đo kích thước cửa sổ bằng tiến trình DPI-aware: PowerShell 5.1 không DPI-aware báo toạ độ bị co (từng thấy 456×458 thay vì cỡ thật)
- Windows chỉ cho island lấy focus ở lần đầu mỗi lần chạy nếu không có click thật; script tự thử focus phải chạy lại từng vòng (`island_demo --script --focus --first type|alt|deact`)

## Pointers
- `.superpowers/sdd/2026-12-01-system-panels/progress.md` — sổ SDD: bảng pre-flight, mọi `Ruling:`, trạng thái từng task, Minor deferred (git-ignored)
- `.superpowers/sdd/2026-12-01-system-panels/phase0-review.md` — soát code Giai đoạn 0 (mục I4/I6/I10 là đầu vào của Task 6–7, mục Minor cho soát cuối)
- `docs/superpowers/plans/2026-12-01-system-panels.md` — kế hoạch 15 task (Global Constraints, Review Focus)
- `docs/superpowers/specs/2026-12-01-system-panels-design.md` — thiết kế bảng hệ thống + định hướng dashboard module
- `docs/spike/phase0-results.md` — báo cáo Cổng A (mục "Đo lúc nghỉ" đã điền)
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; bản gốc Claude Doc https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ
- `crates/core/src/panel/` — widget, layout, text field; `crates/core/src/geometry.rs` — hình island, hit-test
- `crates/render/src/gfx.rs`, `panel_draw.rs`, `island.rs` — bộ vẽ và cửa sổ island
- `crates/platform/src/` — `state_store.rs`, `crash.rs`, `tray_host.rs`, `keyhook.rs`, `sysstatus.rs`
- `tools/perf/measure.ps1` — đo RAM/CPU (`-BaselineProcess explorer`); `target\shots\task5-panel-*.png` — ảnh bốn bảng
- `%LOCALAPPDATA%\WindyPill\spike.log` — startup_ms, `anim frames=`, `hotkey_thread_started`, lỗi vẽ

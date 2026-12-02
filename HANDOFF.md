# HANDOFF — WindyPill
Updated: 2026-12-03 12:10

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
1a đã merge `main`. 1b ở `feat/dashboard-modules` (chưa merge, Bill đã thử tay badge OK). 1c ở `feat/1c-modules` (cắt từ 1b, HEAD e0ead34): xếp hạng tìm theo lượt mở, ô Nhạc (SMTC), ô Hẹn giờ, toast hết giờ, ô Micro, ô Giữ máy thức, ô Ghim cửa sổ, ô Chữ thuần (2 ô sau chưa commit); test xanh. Bill đang thử tay bản `target-1c` (16 điểm đầu); bản mới có thêm 2 ô ở `target-1d/release/windypill.exe` (điểm 17–20 trong `docs/spike/manual-test-1c.md`), chưa có kết quả.

## Decisions
**Sản phẩm**
- Làm và kiểm chứng trên Windows 10 trước; Windows 11 sau khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` (`measure.ps1 -BaselineProcess explorer`); CPU nghỉ < 0,1%, 0 request mạng; timer một lần chỉ khi có việc, lúc nghỉ 0 timer
- Island là overlay (AppBar cao 0 chỉ để nhận `ABN_FULLSCREENAPP`); app toàn màn hình: thu thành vạch, rê 300 ms hiện, rời 2 s thu
- Viên thuốc: idle 128×26; rê 300 ms chỉ kéo dài một hàng (đồng hồ + icon hệ thống, không khay); bấm hoặc Alt+Space mới mở dashboard 540 DIP (not rê để mở); chiều cao pill lúc nhỏ và lúc kéo dài phải bằng nhau
- Dashboard mở bằng Alt+Space chỉ thu khi click ra ngoài, hoặc đã vào trong rồi rời ra, hoặc ESC; ESC thu dashboard/pill ở mọi chế độ; mở app từ ô tìm thì pill tự thu
- Khi dashboard xổ, cụm trái (thứ/ngày) và phải (icon hệ thống) dãn sát hai mép dashboard
- Phím đánh thức pill khi tự ẩn: Ctrl+Alt+Space (not Shift+Space: nuốt dấu cách; not phím Win: còn cần Start menu đến giai đoạn 2)
- Menu chuột phải trên pill và menu nguồn ⏻ vẽ custom đồng bộ với pill (not menu native); `crates/platform/src/custom_menu.rs`
- Tự ẩn: tick trong menu chuột phải (`HKCU\Software\WindyPill\AutoHide`); menu/bảng/ô nhập/kéo thanh trượt chặn thu
- Bảng hệ thống: rời chuột đóng sau 800 ms (trừ khi gõ mật khẩu / nối Wi-Fi); icon hệ thống bấm trái mở bảng, chuột phải mở Settings Windows
- Bluetooth không ghép đôi trong island (không bao giờ gọi `BluetoothSetServiceState`: từng làm AW-V80 mất âm thanh); ô mật khẩu Wi-Fi lấy phím qua hook bàn phím (vượt EVKey Telex)
- Taskbar: giữ Explorer, chỉ ẩn taskbar, trạng thái gốc ở `HKCU\Software\WindyPill`, khôi phục khi thoát/crash/đăng xuất, `--restore` để cứu
- Chuyển app: `SetForegroundWindow` + thử lại một lần với tiêm Alt; thu nhỏ thì `ShowWindowAsync(SW_RESTORE)`; không `ShowWindow` đồng bộ chéo tiến trình
- Thay hẳn PowerToys, giữ Alt+Space = dashboard; dùng cá nhân, gói cài offline Inno Setup, không ký số

**Dashboard**
- Nhiều trang lật bằng con lăn + cột chấm, lật vòng tròn; trang 1 = ô tìm + dải app đang mở (rê 400 ms hiện thumbnail DWM); trang 2 = Điều khiển nhanh; trang 3 = Thông báo (chỉ Windows); footer ⚙ ⌃ ⏻ ⊞ + icon ngôn ngữ, tắt được
- Khung nhìn cố định 320 DIP (`DASH_VIEWPORT_DIP`); thanh tìm ghim đỉnh, khoảng dưới thanh tìm 8 DIP; ô tìm gõ được tiếng Việt, tìm thông minh offline (bí danh, chữ cái đầu, sai thứ tự, gõ nhầm)
- Con lăn (Bill duyệt A): trên hàng thông báo chỉ cuộn; trên thanh tìm/tiêu đề/footer/cột chấm lật trang; hàng thông báo chừa cột chấm
- Thông báo: bấm hàng = mở app + xoá; "Xoá" từng hàng chỉ hiện khi rê; "Xoá tất cả" nhỏ ở góc tiêu đề
- Module kéo-thả như ảnh mẫu "Cloud Platform Dashboard" (chỉ sắp xếp trong một trang, sang trang khác dùng nút "Add") bị hoãn: Bill chọn "từ từ làm", đi tiếp theo plan lớn; hiện trang 2 chỉ có menu chuột phải Bỏ ghim/Dời trái/Dời phải
- Badge thông báo (Bill duyệt): icon theo từng app kèm chấm đỏ có số (9+), chỉ app đang có cửa sổ mở, tối đa 3, mới nhất trước; pill idle: đồng hồ trái | vạch | icon phải; pill dãn/dashboard: [ngày] [đồng hồ] | [badge] [icon hệ thống], pill dãn rộng thêm đúng phần badge (`expanded_w_dip`), idle vùng đồng hồ ≤ 84 DIP; rê icon = phóng ~18% (tức thì, không timer); bấm icon = xoá mọi thông báo của app (icon rời pill) rồi chuyển tới cửa sổ app; ô app dashboard cũng có badge; nguồn = `UserNotificationListener` (không đọc được badge overlay taskbar)

**Module 1c (Claude tự quyết lúc Bill ngủ, chờ Bill duyệt khi thử tay)**
- Bill duyệt (2026-12-03): Ghim cửa sổ (ô lõi 10, pinwin.rs, đích = cửa sổ app dùng gần nhất pin_target trong main.rs, trạng thái đọc từ WS_EX_TOPMOST, thoát app không tự bỏ ghim) và Chữ thuần (ô lõi 11, plain_text.rs, chỉ làm sạch clipboard, không tự Ctrl+V, không phím tắt toàn cục: Claude mặc định theo khuyến nghị spec vì Bill chỉ trả lời Duyệt cả hai)
- Micro là ô lõi thứ 8 (Claude tự quyết): chạm = tắt/bật tiếng micro mặc định (kênh Communications), dashboard giữ nguyên; lệnh tìm "Tắt/Bật micro"; không có micro thì không có ô; chưa có theo dõi trực tiếp (đọc lúc mở dashboard)
- Giữ máy thức (Awake) là ô lõi thứ 9 (Claude tự quyết, chưa ở stage 1 của plan nhưng cùng mẫu): chạm = bật/tắt `SetThreadExecutionState` (hệ thống + màn hình, chỉ luồng UI), trạng thái trong RAM (`awake.rs`), mặc định tắt mỗi lần chạy; lệnh tìm
- Nhạc và Hẹn giờ là hai ô lõi cuối trang 2 (9 ô với Micro và Giữ máy thức, 2 hàng); không panel riêng, không đụng pill. Chạm ô Nhạc = phát/dừng, dashboard giữ nguyên; Bài sau/Bài trước/Dừng/Phát nằm ở lệnh tìm ("Nhạc: Bài sau"). Chạm ô Hẹn giờ = 25 phút hoặc huỷ; lệnh tìm: 5/10/25/60 phút, Huỷ
- Hẹn giờ: một `SetTimer` `USER_TIMER` (107), hết giờ = 3 tiếng bíp + toast Windows (Bill chọn; `crates/platform/src/toast.rs`, AUMID `WindyPill.App`, chưa thử tay); ô hiện giờ xong (không đếm ngược trực tiếp)
- Xếp hạng tìm theo lượt mở (Bill đồng ý lưu cục bộ): `%LOCALAPPDATA%\WindyPill\usage.txt`, chỉ phá hoà trong cùng hạng khớp, nhóm Windows theo tên app, nhóm App theo parsing name; tối đa 400 khoá

**Cách làm**
- Mỗi phiên một mốc: sau đợt thử tay của Bill thì Save handoff rồi mở phiên mới; trước khi build tính năng có UI viết đoạn hành vi cho Bill duyệt; khi spec không trả lời mà đổi thứ được build: hỏi Bill
- Agent Sonnet mặc định, Opus cho soát toàn nhánh và việc khó; build release một lần, Bill thử tay ≤ 16 điểm

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn thử tay 7–15 của Task 11, Shift+`, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn; giai đoạn 1a · Bảng hệ thống
3. [~] Giai đoạn 1b · Dashboard + chuyển app + tìm đa năng + badge — còn thử tay phần còn lại của `manual-test-final.md`, đo RAM, merge
4. [~] Giai đoạn 1c · Nhạc, Hẹn giờ + toast, Micro, Giữ máy thức đã build (chờ thử tay); còn module kế (lịch, ghi chú nhanh…) (Overall Plan, "Danh mục module" + "Lộ trình")
4b. [ ] Module kéo-thả (hoãn, làm sau khi có vài module 1c) — brainstorm đã mở, xem Open
5. [ ] Giai đoạn 2 · Thay taskbar
6. [ ] Giai đoạn 3 · Tiện ích Windows; 4 · Online; 5 · Dashboard và công cụ dev; 6 · Nâng cao và phát hành

## Next session
1. Bill thử tay 1b (`manual-test-final.md`) rồi 1c (`docs/spike/manual-test-1c.md`, 16 điểm); sửa lỗi Bill báo, build lại `--target-dir target-1c`
2. Đo `tools/perf/measure.ps1 -Minutes 10 -BaselineProcess explorer` (0 timer lúc nghỉ, kể cả sau khi đặt/huỷ Hẹn giờ); ghi `docs/spike/dashboard-modules-results.md`; merge 1b rồi 1c vào `main`
3. Nếu toast hết giờ không hiện: xem `spike.log` dòng `toast_failed`, đổi cách đăng ký AUMID (`toast.rs`); chưa build module mới cho tới khi Bill báo kết quả thử tay

## Open
- Ghim cửa sổ chưa báo Không ghim được trên UI khi cửa sổ admin từ chối (chỉ ghi pin_failed): có muốn làm không?
- Giữ máy thức hiện chỉ bật/tắt: có muốn hẹn tự tắt (30 phút/1 giờ…) không? Không chặn gì.
- Pill hiện live activity (đồng hồ đếm ngược / tên bài trên pill) có muốn không? Chặn phần UI pill của 1c.
- Module kéo-thả (hoãn): Bill chưa trả lời vì sao cần kéo-thả và đang vướng gì với menu chuột phải; chưa dán lại ảnh mẫu. Tìm hiểu: chỉ đổi thứ tự (rẻ) hay ô nhiều cỡ 2×1/2×2 (đổi cách lưu và vẽ); kéo chuột phải đi cùng con lăn lật trang. Chặn 4b.
- Bill quyết: > 6 cửa sổ thì 3 thumbnail + danh sách hay 6 thumbnail + danh sách; bấm hàng 1 của bảng đang mở có chuyển sang dashboard không; có cần UI `Không tìm thấy` khi mở app lỗi.
- Khay thiếu app không đăng ký lại khi nhận TaskbarCreated: đề xuất đọc toolbar khay Explorer lúc khởi động; icon exe làm mất trạng thái icon khay (OneDrive) — chờ Bill duyệt. Chặn giai đoạn 2.

## Watch out
- Làm mới badge: hook `EVENT_OBJECT_SHOW` bắt lớp `Windows.UI.Core.CoreWindow` (toast, nhưng cả Start/Search) → timer 1,2 s một lần → đọc; bỏ qua nếu đang hẹn hoặc vừa đọc < 2 s (`Ev::ToastShown` trong `main.rs`)
- Git Bash lỗi fork: mọi lệnh dùng PowerShell; sửa file bằng Edit tool; commit message ghi file không BOM rồi `git commit -F`
- Không thoát WindyPill bằng `Stop-Process`: dùng event `Local\WindyPill.Quit`; kẹt taskbar thì `windypill.exe --restore`; app đang chạy khoá exe nên build ra `--target-dir target-1c` hoặc `target-1d` (trong `.git/info/exclude`; 1c đang bị Bill chạy nên bản mới build vào 1d); không `cargo clean`
- Thông báo giả để thử: đặt `WINDYPILL_FAKE_NOTIFS=30` rồi chạy exe (`crates/platform/src/notifications.rs`, id ≥ 0xF0000000, xoá không gọi Windows); tên giả Zalo/Outlook/Teams/Windows khớp app theo tên
- Pill rộng thêm bằng biến toàn cục `badge_ext_dip` (đặt qua `Island::set_badges`); `shape_idle_for`, `shape_expanded`, `shape_panel` đã cộng sẵn, `clock_rect_for` dịch đồng hồ sang trái; thông báo giả đã xoá nhớ trong `FAKE_GONE` (`notifications.rs`)
- Git Bash/bash tool hỏng fork trong phiên này: chỉ dùng PowerShell; file nguồn CRLF nên thay nhiều dòng bằng script chuẩn hoá `\r\n`, không dùng `.Replace` nhiều dòng trực tiếp
- Log khi Bill tự chạy ở LOCALAPPDATA thật, Claude không đọc được; tool không gửi chuột tới island được: việc cần rê chuột nhờ Bill; khi app chạy, taskbar ẩn nên UIA/MSAA không thấy `Shell_TrayWnd`
- Không dùng `f32::clamp` với cận tính ra (panic trong wndproc): dùng `max().min()`; callback hệ thống bọc `worker::guard_callback`
- Chiều cao hàng 1 / pill kéo dài / bảng = `PillHeight` qua `geometry::set_row_height_dip`; ESC chỉ tới island khi có focus bàn phím (bảng mở bằng icon và pill rê dài chưa có ESC)
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`; chỉ mục Windows Search ~47 s mới thấy file mới

## Pointers
- `.superpowers/sdd/2026-12-01-dashboard-modules/` (git-ignored): `progress.md`, `final-review.md`, `manual-test-final.md`
- `docs/spike/`: `notification-badge-results.md` (badge), `dashboard-modules-results.md` (1b), `system-panels-results.md` (1a), `phase0-results.md`; spec/plan 1b ở `docs/superpowers/{specs,plans}/2026-12-01-dashboard-modules*.md`
- `apps/windypill/src/main.rs` (`recompute_badges`, `read_badges`, `sync_icons`) + `dashboard.rs` (IconBook); `crates/core/src/panel/dashboard.rs` (model, `badge_apps`); `crates/render/src/{island,gfx,panel_draw}.rs`; `crates/core/src/module/search.rs` (tìm thông minh)
- `crates/core/src/usage.rs`, `crates/platform/src/{usage_file,media}.rs`; `core_modules.rs` (MEDIA/TIMER, `MediaCmd`, `TimerInfo`); `main.rs` `set_user_timer`; `WINDYPILL_FAKE_MEDIA=1` giả bài đang phát
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; `tools/perf/measure.ps1` — đo RAM/CPU

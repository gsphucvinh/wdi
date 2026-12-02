# HANDOFF — WindyPill
Updated: 2026-12-03 02:30

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Giai đoạn 1a đã merge vào `main`. Giai đoạn 1b trên `feat/dashboard-modules` (HEAD 08b8af7, chưa merge): dashboard, tìm thông minh, trang Thông báo (con lăn, nút xoá, thanh tìm ghim, lật trang vòng tròn), badge thông báo theo app trên pill và ô app; test xanh, build `target-1b/release/windypill.exe`.
Bill thử badge: icon + số hiện trên pill, đóng Zalo thì pill co lại, dashboard có badge ổn. Còn 3 phản hồi về bố cục pill khi dãn (xem Next session).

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
- Module kéo-thả như ảnh mẫu "Cloud Platform Dashboard"; chỉ sắp xếp trong một trang, sang trang khác dùng nút "Add"; phạm vi chưa duyệt (xem Open)
- Badge thông báo (Bill duyệt): icon theo từng app kèm chấm đỏ có số (9+), chỉ app đang có cửa sổ mở, tối đa 3, mới nhất trước; pill idle: đồng hồ trái | vạch | icon phải; bấm icon = chuyển tới cửa sổ app; ô app dashboard cũng có badge; nguồn = `UserNotificationListener` (không đọc được badge overlay taskbar)

**Cách làm**
- Mỗi phiên một mốc: sau đợt thử tay của Bill thì Save handoff rồi mở phiên mới; trước khi build tính năng có UI viết đoạn hành vi cho Bill duyệt; khi spec không trả lời mà đổi thứ được build: hỏi Bill
- Agent Sonnet mặc định, Opus cho soát toàn nhánh và việc khó; build release một lần, Bill thử tay ≤ 15 điểm

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn thử tay 7–15 của Task 11, Shift+`, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn; giai đoạn 1a · Bảng hệ thống
3. [~] Giai đoạn 1b · Dashboard + chuyển app + tìm đa năng + badge — còn sửa bố cục pill (Next 1), trigger làm mới badge, thử tay lại, đo RAM, merge
3b. [ ] Dashboard dạng module kéo-thả (nền tảng cho 1c) — cần brainstorm + spec trước
4. [ ] Giai đoạn 1c · Nhạc đang phát, timer, lịch…
5. [ ] Giai đoạn 2 · Thay taskbar
6. [ ] Giai đoạn 3 · Tiện ích Windows; 4 · Online; 5 · Dashboard và công cụ dev; 6 · Nâng cao và phát hành

## Next session
1. Sửa bố cục pill có badge theo phản hồi Bill (`crates/core/src/geometry.rs`: `badge_*`, `clock_rect_for`, `date_rect_w`, `sys_icon_slot_w`; vẽ ở `crates/render/src/gfx.rs` khối "Huy hiệu"): (a) idle: vùng đồng hồ vừa chữ, hai bên đồng hồ/icon cân đều, không để lề trái đồng hồ quá rộng (hiện vùng trái cố định 128 DIP); (b) pill dãn (rê): vẫn giữ icon badge, bấm được (hiện mờ dần rồi mất nên không bấm được; hit-test `hit_test`/`badge_at` chỉ ở idle); trình Bill bản vẽ bố cục trước (xem Open)
2. Chọn trigger làm mới badge lúc nghỉ (hiện chỉ đọc khi khởi động, khi dãn, khi mở dashboard, khi xoá): thử bắt cửa sổ toast hiện (`windows_watch`/`taskbar.rs` có hook `EVENT_OBJECT_SHOW`) rồi đọc một lần; `NotificationChanged` không dùng được cho app không đóng gói
3. Xếp hạng tìm theo app hay mở: chỉ làm khi Bill đồng ý lưu lịch sử cục bộ
4. Brainstorm + viết kiến trúc module kéo-thả (grid ô, lưu bố cục, nút Add) cho Bill duyệt, chưa code
5. Build release `--target-dir target-1b`, Bill thử tay phần còn lại của `manual-test-final.md`; `tools/perf/measure.ps1 -Minutes 10 -BaselineProcess explorer`; ghi `docs/spike/dashboard-modules-results.md`; merge `main`

## Open
- Bố cục pill dãn khi có badge: đề xuất [ngày] [đồng hồ] [vạch] [icon badge] [icon hệ thống], hai cụm cân hai bên đồng hồ; lời Bill "icon thông báo bên trái đồng hồ và bên phải icon hệ thống" còn mơ hồ — hỏi lại trước khi code. Chặn Next 1.
- Module kéo-thả: ra ngay trong 1b hay giai đoạn riêng (3b)? Module đầu tiên, kích thước ô? Chặn 3b và 1c.
- Bill quyết: > 6 cửa sổ thì 3 thumbnail + danh sách hay 6 thumbnail + danh sách; bấm hàng 1 của bảng đang mở có chuyển sang dashboard không; có cần UI `Không tìm thấy` khi mở app lỗi.
- Khay thiếu app không đăng ký lại khi nhận TaskbarCreated: đề xuất đọc toolbar khay Explorer lúc khởi động; icon exe làm mất trạng thái icon khay (OneDrive) — chờ Bill duyệt. Chặn giai đoạn 2.

## Watch out
- Git Bash lỗi fork: mọi lệnh dùng PowerShell; sửa file bằng Edit tool; commit message ghi file không BOM rồi `git commit -F`
- Không thoát WindyPill bằng `Stop-Process`: dùng event `Local\WindyPill.Quit`; kẹt taskbar thì `windypill.exe --restore`; app đang chạy khoá exe release nên thoát trước khi build; không `cargo clean`
- Thông báo giả để thử: đặt `WINDYPILL_FAKE_NOTIFS=30` rồi chạy exe (`crates/platform/src/notifications.rs`, id ≥ 0xF0000000, xoá không gọi Windows); tên giả Zalo/Outlook/Teams/Windows khớp app theo tên
- Pill idle rộng thêm bằng biến toàn cục `badge_ext_dip` (như `set_row_height_dip`, đặt qua `Island::set_badges`); `shape_idle_for` đã cộng sẵn, `clock_rect_for` dịch đồng hồ sang trái
- Log khi Bill tự chạy ở LOCALAPPDATA thật, Claude không đọc được; tool không gửi chuột tới island được: việc cần rê chuột nhờ Bill; khi app chạy, taskbar ẩn nên UIA/MSAA không thấy `Shell_TrayWnd`
- Không dùng `f32::clamp` với cận tính ra (panic trong wndproc): dùng `max().min()`; callback hệ thống bọc `worker::guard_callback`
- Chiều cao hàng 1 / pill kéo dài / bảng = `PillHeight` qua `geometry::set_row_height_dip`; ESC chỉ tới island khi có focus bàn phím (bảng mở bằng icon và pill rê dài chưa có ESC)
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`; chỉ mục Windows Search ~47 s mới thấy file mới

## Pointers
- `.superpowers/sdd/2026-12-01-dashboard-modules/` (git-ignored): `progress.md`, `final-review.md`, `manual-test-final.md`
- `docs/spike/`: `notification-badge-results.md` (badge), `dashboard-modules-results.md` (1b), `system-panels-results.md` (1a), `phase0-results.md`; spec/plan 1b ở `docs/superpowers/{specs,plans}/2026-12-01-dashboard-modules*.md`
- `apps/windypill/src/main.rs` (`recompute_badges`, `read_badges`, `sync_icons`) + `dashboard.rs` (IconBook); `crates/core/src/panel/dashboard.rs` (model, `badge_apps`); `crates/render/src/{island,gfx,panel_draw}.rs`; `crates/core/src/module/search.rs` (tìm thông minh)
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; `tools/perf/measure.ps1` — đo RAM/CPU

# HANDOFF — WindyPill
Updated: 2026-12-02 23:30

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Giai đoạn 1a đã merge vào `main`. Giai đoạn 1b trên `feat/dashboard-modules`: xong nhóm a–d (e23740e…d21dbd5) và nhóm e (menu custom 6ad2768, icon ngôn ngữ 74842a0, thanh tìm mọi trang 91b43fb, trang Thông báo f85abc5); commit ecdc333 (thông báo bấm/xoá được, khung dashboard cố định 320 DIP); test xanh, build release `target-1b/release/windypill.exe`. Bill thử tay ecdc333: khung cố định đúng, nút xoá chạy; còn 3 phản hồi chưa sửa (xem Next session). Chưa merge. Danh sách thử gốc: `.superpowers/sdd/2026-12-01-dashboard-modules/manual-test-final.md` (15 điểm).

## Decisions
**Sản phẩm**
- Làm và kiểm chứng trên Windows 10 trước; Windows 11 sau khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` (`measure.ps1 -BaselineProcess explorer`); CPU nghỉ < 0,1%, 0 request mạng; timer một lần chỉ khi có việc, lúc nghỉ 0 timer
- Island là overlay (AppBar cao 0 chỉ để nhận `ABN_FULLSCREENAPP`); app toàn màn hình: thu thành vạch, rê 300 ms hiện, rời 2 s thu
- Viên thuốc: idle 128×26; rê 300 ms chỉ kéo dài một hàng (đồng hồ + icon hệ thống, không khay); bấm hoặc Alt+Space mới mở dashboard 540 DIP (not rê để mở); chiều cao pill lúc nhỏ và lúc kéo dài phải bằng nhau
- Dashboard mở bằng Alt+Space không tự thu theo "chuột rời" khi chuột chưa vào: chỉ thu khi click ra ngoài, hoặc đã vào trong rồi rời ra, hoặc ESC
- ESC thu dashboard/pill ở mọi chế độ; Settings có nút back + ESC về dashboard chính; mở app từ ô tìm thì pill tự thu lại (không dãn dài)
- Khi dashboard xổ, cụm trái (thứ/ngày) và phải (icon hệ thống) dãn sát hai mép dashboard
- Phím đánh thức pill khi tự ẩn: Ctrl+Alt+Space (not Shift+Space: nuốt dấu cách khi gõ; not phím Win: còn cần Start menu đến giai đoạn 2)
- Menu chuột phải trên pill và menu nguồn ⏻ vẽ custom đồng bộ với pill (not menu native)
- Footer thêm icon ngôn ngữ bàn phím: bấm chuyển nhanh hoặc mở Settings ngôn ngữ; trang Thông báo (trang 3, chỉ Windows); thanh tìm cố định ở mọi trang
- Ô tìm gõ được tiếng Việt có dấu; app/file/folder/extension không có icon thì dùng icon SVG mặc định theo loại
- Tự ẩn: tick trong menu chuột phải (`HKCU\Software\WindyPill\AutoHide`); menu/bảng/ô nhập/kéo thanh trượt chặn thu
- Bảng hệ thống: rời chuột đóng sau 800 ms (trừ khi đang gõ mật khẩu / nối Wi-Fi); icon hệ thống bấm trái mở bảng, chuột phải mở Settings Windows
- Bluetooth không ghép đôi trong island (mở Settings; không bao giờ gọi `BluetoothSetServiceState`: từng làm AW-V80 mất âm thanh); ô mật khẩu Wi-Fi lấy phím qua hook bàn phím (vượt EVKey Telex), ô tìm đi đường phím thường
- Taskbar: giữ Explorer, chỉ ẩn taskbar, trạng thái gốc ở `HKCU\Software\WindyPill`, khôi phục khi thoát/crash/đăng xuất, `--restore` để cứu
- Dashboard nhiều trang lật bằng con lăn + cột chấm; trang 1 = ô tìm đa năng + dải app đang mở (thứ tự cố định, rê 400 ms hiện thumbnail DWM sống); trang 2 = ô Điều khiển nhanh; footer icon ⚙ ⌃ ⏻ ⊞, tắt được
- Chuyển app: `SetForegroundWindow` + thử lại một lần với tiêm Alt; thu nhỏ thì `ShowWindowAsync(SW_RESTORE)`; không `ShowWindow` đồng bộ chéo tiến trình
- Trang Thông báo chỉ thông báo Windows (không trình duyệt); Customize giữ bỏ hai dòng chú thích; menu popup vẽ custom (`crates/platform/src/custom_menu.rs`, rơi về menu native nếu lỗi đồ hoạ), màu nền cố định không theo màu pill
- Trang Thông báo: bấm hàng = mở app (AUMID) + xoá; nút "Xoá" từng hàng chỉ hiện khi rê vào hàng; "Xoá tất cả" nhỏ, đặt ở góc để tránh xoá nhầm (Bill yêu cầu, chưa làm)
- Mọi trang dashboard có khung nhìn cố định 320 DIP (`DASH_VIEWPORT_DIP`, Bill xác nhận đúng); nội dung dài thì cuộn trong khung
- Khoảng cách dưới thanh tìm so với nội dung trang tăng gấp đôi (Bill yêu cầu, chưa làm)
- Ô tìm phải thông minh theo ý định: "VS Code" ra Visual Studio Code (viết tắt, từ đồng nghĩa, mờ), không chỉ khớp đúng chữ; vẫn offline
- Hướng UI dashboard: một trang gồm nhiều module (ô) như ảnh mẫu "Cloud Platform Dashboard" (ô thống kê, biểu đồ, lưới); người dùng kéo-thả sắp xếp module kiểu thư mục/widget Windows. Phạm vi và kiến trúc module chưa duyệt (xem Open)
- Module chỉ kéo-thả sắp xếp trong một trang; muốn đưa sang trang khác thì dùng nút "Add" (không kéo giữa các trang)
- App có thông báo mới (số badge như trên taskbar) phải hiện icon nhỏ trên pill cạnh đồng hồ để Bill biết kịp thời, vì taskbar đã ẩn; cách lấy badge (Explorer/taskbar, toast) chưa nghiên cứu
- Ô tìm: cửa sổ · app đã cài · Settings · lệnh · file (Windows Search) · web (mở trình duyệt, WindyPill không tự gọi mạng)
- Thay hẳn PowerToys, giữ Alt+Space = dashboard; dùng cá nhân, gói cài offline Inno Setup, không ký số

**Cách làm và tiết kiệm token**
- Mỗi phiên một mốc: sau đợt thử tay của Bill thì Save handoff rồi mở phiên mới
- Trước khi build tính năng có UI: viết một đoạn hành vi cho Bill duyệt (thiếu bước này từng tốn 3 vòng sửa)
- Agent Sonnet mặc định; Opus chỉ cho soát toàn nhánh và việc khó (hook, race, DWM); không resume agent có context > 250k
- Brief ghi sẵn file:line và mẫu; review package `git diff -U3`; Minor gom vào soát cuối; worktree song song khi không chung file; build release một lần, Bill thử tay ≤ 15 điểm
- Khi spec không trả lời mà câu trả lời đổi thứ được build: dừng và hỏi Bill

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn thử tay 7–15 của Task 11, Shift+`, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn (O1–O6); giai đoạn 1a · Bảng hệ thống
3. [~] Giai đoạn 1b · Dashboard + chuyển app + tìm đa năng — còn 3 phản hồi (xung đột con lăn, nút xoá rê mới hiện, khoảng cách + tìm thông minh), thử tay lại, đo RAM, merge
3b. [ ] Dashboard dạng module kéo-thả (nền tảng cho 1c: nhạc, timer, lịch thành module) — cần brainstorm + spec trước
3c. [ ] Icon app có thông báo mới hiện nhỏ trên pill cạnh giờ — cần spike nguồn badge trước
4. [ ] Giai đoạn 1c · Phần còn lại của MVP lõi (nhạc đang phát, timer, lịch…)
5. [ ] Giai đoạn 2 · Thay taskbar
6. [ ] Giai đoạn 3 · Tiện ích Windows (chụp/quay, ghi âm, OCR…)
7. [ ] Giai đoạn 4 · Online; 5 · Dashboard và công cụ dev; 6 · Nâng cao và phát hành

## Next session
1. Sửa nhanh (không cần duyệt): nút "Xoá" từng thông báo chỉ hiện khi rê vào hàng, "Xoá tất cả" nhỏ hơn đặt ở góc (`Row::Item` trailing + `Row::Actions` trong `page_rows` của `crates/core/src/panel/dashboard.rs`, hover do `island.rs`/`panel_draw.rs`); tăng gấp đôi khoảng dưới `Row::Search` (`SEARCH_DIP`/vẽ trong `layout.rs`, `panel_draw.rs`); thoát WindyPill bằng event `Local\WindyPill.Quit` trước khi build lại
2. Xung đột con lăn ở trang Thông báo (`island.rs` `on_wheel`: danh sách dài thì cuộn, ngắn thì lật trang): trình Bill duyệt đề xuất ở Open rồi mới code
3. Nâng cấp tìm thông minh trong `crates/core/src/module/search.rs`: viết đoạn hành vi + ví dụ cho Bill duyệt (xem Open), rồi code kèm test ("vs code", "chrome", "word", viết tắt, sai chính tả nhẹ)
4. Viết đoạn hành vi + kiến trúc module kéo-thả (grid ô, lưu bố cục, kéo-thả trong trang, nút Add sang trang khác) cho Bill duyệt (brainstorm trước, chưa code); song song spike cách đọc badge/thông báo app để hiện icon trên pill cạnh giờ; làm sau khi 1–2 xong và Bill thử lại
5. Build release `--target-dir target-1b`, Bill thử tay phần chưa thử của `manual-test-final.md` (nhóm a–d chưa có kết quả); ghi vào `docs/spike/dashboard-modules-results.md`; rồi chạy `tools/perf/measure.ps1 -Minutes 10 -BaselineProcess explorer` (mặt DComp lớn thường trực +2,4 MB chưa đo; vượt thì cấp phát lúc mở dashboard), rồi merge vào `main` và lên kế hoạch 1c

## Open
- Đề xuất của Claude, Bill chưa duyệt — con lăn ở trang Thông báo: (A, khuyên dùng) rê trên danh sách thì lăn = cuộn danh sách, không bao giờ lật trang; lật trang bằng cột chấm (bấm hoặc lăn trên cột chấm), hoặc lăn khi chuột ở thanh tìm/tiêu đề; danh sách có thanh cuộn mảnh hiện khi rê. (B) lăn cuộn danh sách, chạm đáy/đỉnh rồi lăn thêm một nấc sau ~400 ms mới lật. (C) Ctrl+lăn lật trang. Áp dụng chung cho mọi trang có danh sách cuộn.
- Đề xuất của Claude, chưa duyệt — tìm thông minh: bảng bí danh nhỏ có sẵn (vs code→Visual Studio Code, ps→PowerShell/Photoshop, word, chrome…), khớp chữ cái đầu từ (vsc), khớp mờ/gõ thiếu, từ theo thứ tự bất kỳ, tên tiếng Việt không dấu; xếp hạng thêm theo app Bill hay mở (lưu cục bộ). Cần Bill xác nhận có muốn ghi nhớ lịch sử mở app không.
- Module kéo-thả: ra ngay trong 1b hay sau khi merge 1b làm giai đoạn riêng (3b)? Module đầu tiên là gì, kích thước ô? Chặn 3b và 1c.
- Badge thông báo trên pill: làm trong 1b hay 1c; có đọc được badge taskbar của app không (chưa rõ khả thi) — cần spike nhỏ trước khi hứa.
- Bill quyết: > 6 cửa sổ thì 3 thumbnail + danh sách tiêu đề (đang làm) hay 6 thumbnail + danh sách? Và: bấm hàng 1 của bảng đang mở có chuyển sang dashboard không; có cần UI `Không tìm thấy` khi mở/launch lỗi (hiện chỉ log).
- Khay thiếu app không đăng ký lại khi nhận TaskbarCreated (NVDisplay.Container, PowerToys.Awake…): đề xuất đọc toolbar khay Explorer lúc khởi động — chờ duyệt. Icon exe làm mất trạng thái icon khay (OneDrive) — cần xác nhận chấp nhận. Chặn giai đoạn 2.

## Watch out
- Git Bash lỗi fork: mọi lệnh dùng PowerShell; sửa file bằng Edit tool; commit message ghi file không BOM rồi `git commit -F`
- Không thoát WindyPill bằng `Stop-Process`: dùng event `Local\WindyPill.Quit`; kẹt taskbar thì `windypill.exe --restore`; WindyPill đang chạy khoá exe release — không `cargo clean`, kiểm cảnh báo bằng `cargo check --release --all-targets`
- `Local\WindyPill.DebugToggle` chỉ có ở bản debug; log khi Bill tự chạy ở LOCALAPPDATA thật, Claude không đọc được (nhờ Bill chép vào repo); tool không gửi chuột tới island được: việc cần rê chuột nhờ Bill
- Không dùng `f32::clamp` với cận tính ra (panic trong wndproc → abort, taskbar hiện lại): dùng `max().min()`; callback hệ thống bọc `worker::guard_callback`
- Chiều cao hàng 1 / pill kéo dài / bảng = `PillHeight` cấu hình qua `geometry::set_row_height_dip` (biến toàn cục, island đặt khi idle/Line hoặc bảng đóng về idle, không đổi giữa chừng khi bảng mở)
- ESC chỉ tới island khi nó có focus bàn phím: dashboard và bảng mở từ dashboard (`back`) luôn xin focus; bảng hệ thống mở bằng icon (Âm lượng, Wi-Fi…) và pill rê dài chưa có ESC; hook chặn phím (`text_capture`) chỉ bật cho ô mật khẩu Wi-Fi (`PanelKind::Network`)
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`; chỉ mục Windows Search ~47 s mới thấy file mới: test dùng file có sẵn
- Agent trong worktree không ghi được vào checkout chính (`.superpowers` git-ignored): report nằm trong worktree, controller chép sang; hai task cùng sửa `crates/platform/Cargo.toml` thì gộp feature tay

## Pointers
- `.superpowers/sdd/2026-12-01-dashboard-modules/` (git-ignored): `progress.md` sổ (mọi `Ruling:`, Minor), `final-review.md` (soát toàn nhánh + bảng triage + 15 điểm thử tay), `manual-test-final.md`, `task-N-report/review.md`
- `docs/spike/dashboard-modules-results.md` (1b + Ruling), `system-panels-results.md` (1a), `phase0-results.md` (Cổng A); spec/plan 1b ở `docs/superpowers/{specs,plans}/2026-12-01-dashboard-modules*.md`
- `apps/windypill/src/dashboard.rs` + `main.rs` — nối dashboard; `crates/core/src/panel/dashboard.rs` — model; `crates/render/src/thumbs.rs` — thumbnail DWM; `crates/platform/src/windows_watch.rs` — theo dõi/chuyển cửa sổ
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; `tools/perf/measure.ps1` — đo RAM/CPU
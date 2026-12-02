# HANDOFF — WindyPill
Updated: 2026-12-03 03:56

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
1a đã merge `main`. 1b ở `feat/dashboard-modules` (chưa merge). 1c + 1d ở `feat/1c-modules`: icon app cuộn ngang ở trái hàng 1, đếm ngược Hẹn giờ trên pill/ô, giờ kèm ngày, trang Nhạc, đổi thứ tự trang, phím mũi tên. Đã commit 85fe072; Bill đã mở `target-1d/release/windypill.exe` thử, góp ý 3 điểm (xem Next session), chưa báo 14 điểm thử tay ở `docs/spike/manual-test-1c.md` mục "1d".
## Decisions
**Sản phẩm**
- Làm và kiểm chứng trên Windows 10 trước; Windows 11 sau khi có máy/VM
- Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: lúc nghỉ không nặng hơn `explorer.exe` (`measure.ps1 -BaselineProcess explorer`); CPU nghỉ < 0,1%, 0 request mạng; timer chỉ khi có việc, lúc nghỉ 0 timer
- Island là overlay (AppBar cao 0 chỉ để nhận `ABN_FULLSCREENAPP`); app toàn màn hình: thu thành vạch, rê 300 ms hiện, rời 2 s thu
- Viên thuốc: idle 128×26; rê 300 ms chỉ kéo dài một hàng; bấm hoặc Alt+Space mới mở dashboard 540 DIP (not rê để mở); chiều cao pill nhỏ và kéo dài bằng nhau
- Dashboard mở bằng Alt+Space chỉ thu khi click ra ngoài, đã vào rồi rời ra, hoặc ESC; ESC thu ở mọi chế độ; mở app từ ô tìm thì pill tự thu
- Bluetooth không ghép đôi trong island (không gọi `BluetoothSetServiceState`: từng làm AW-V80 mất âm thanh); ô mật khẩu Wi-Fi lấy phím qua hook (vượt EVKey)
- Taskbar: giữ Explorer, chỉ ẩn taskbar, khôi phục khi thoát/crash/đăng xuất, `--restore` để cứu
- Thay hẳn PowerToys, Alt+Space = dashboard; dùng cá nhân, gói cài offline Inno Setup, không ký số

**Pill và dashboard (Bill góp ý 2026-12-03 thay bản cũ)**
- Pill dãn/dashboard: cụm trái = icon mọi app đang mở (không cần có thông báo), app có thông báo thì gắn chấm đỏ số (9+), bấm icon = xoá thông báo của app rồi chuyển tới cửa sổ; bỏ thứ/ngày khỏi cụm trái (not badge chỉ app có thông báo: Bill muốn chuyển app từ pill)
- Định dạng giờ chọn trong Settings: chỉ giờ, hoặc giờ kèm ngày
- Trang: 1 = tìm + dải app (rê 400 ms thumbnail DWM); 2 = Tiện ích; 3 = Thông báo; lật bằng con lăn + cột chấm, vòng tròn; khung nhìn 320 DIP
- Spec 1d đã duyệt (`docs/superpowers/specs/2026-12-03-1d-pill-and-music-spec.md`): icon app dư cuộn ngang (not gom `+n`); đếm ngược hiện cả lúc pill nghỉ (pill rộng thêm); người dùng đổi thứ tự trang trong Cài đặt (Tìm luôn đầu); ←/→ lật trang khi ô tìm trống, ↑/↓ lật trang ở Tiện ích/Nhạc
- Trang Thông báo: cột thông báo (trái) và cột chấm phân trang (phải) tách vùng chuột hẳn; rê/bấm trên cột chấm không được chạm hàng thông báo
- Trang Tiện ích: ô có cỡ theo lưới (1×1, 2×1, 2×2) và kéo-thả để sắp xếp trong trang (thay menu Dời trái/phải)
- Nhạc thành trang riêng: ảnh bìa (nếu có), tên bài, nút Trước/Phát-Dừng/Sau (SMTC)
- Hẹn giờ đang chạy: đếm ngược trên ô và trên pill (live activity); timer giây chỉ chạy khi hẹn giờ đang chạy

**Module**
- Ô lõi trang 2: Wi-Fi, Bluetooth, Âm lượng, Pin, Đồng hồ, Nhạc, Hẹn giờ (25 phút / huỷ; lệnh tìm 5/10/25/60), Micro (kênh Communications), Giữ máy thức (`SetThreadExecutionState`, RAM, mặc định tắt), Ghim cửa sổ (`pinwin.rs`, đích `pin_target`), Chữ thuần (`plain_text.rs`, chỉ làm sạch clipboard); hết giờ = 3 tiếng bíp + toast (`toast.rs`)
- Xếp hạng tìm theo lượt mở: `%LOCALAPPDATA%\WindyPill\usage.txt`, tối đa 400 khoá
- Thời tiết: icon + nhiệt độ bên phải đồng hồ trên pill nhỏ (Bill yêu cầu; nguồn dữ liệu xem Open)

**Cách làm**
- Trước khi build tính năng có UI viết đoạn hành vi cho Bill duyệt; spec không trả lời mà đổi thứ được build thì hỏi Bill
- Build release một lần, Bill thử tay ≤ 16 điểm; Claude chỉ commit khi Bill bảo

- UI luôn theo hướng clean nhất: ít chữ chú thích, ưu tiên icon, illustration, hiệu ứng; mọi tính năng phải tự giải thích, không làm user bối rối
- Cụm app trên pill: hiện tối đa 5 icon; lăn chuột hoặc rê con trỏ sát mép trái/phải cụm thì tự cuộn ngang tới icon ẩn (not hiện hết / not gom `+n`)
- Nút trang Nhạc (Trước / Phát-Dừng / Sau) là icon, không chữ

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn thử tay 7–15 của Task 11, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn; giai đoạn 1a · Bảng hệ thống
3. [~] Giai đoạn 1b · Dashboard + chuyển app + tìm + badge — còn đo RAM, merge
4. [~] Giai đoạn 1c · 11 ô lõi đã build — còn sửa theo góp ý Bill, đo, merge
5. [~] 1d · app trên pill, định dạng giờ, đếm ngược, trang Nhạc, thứ tự trang, phím mũi tên đã build (chờ Bill thử); còn lưới 2×1/2×2 + kéo-thả, thời tiết
6. [ ] Giai đoạn 2 · Thay taskbar
7. [ ] Giai đoạn 3 · Tiện ích Windows; 4 · Online; 5 · Dashboard và công cụ dev; 6 · Nâng cao và phát hành

## Next session
1. Sửa theo góp ý Bill: trang Nhạc dùng nút icon (`music_rows` trong `crates/core/src/panel/dashboard.rs` + vẽ nút icon ở `panel_draw.rs`); cụm app trên pill cố định 5 icon, cuộn tự động khi rê sát mép (`apps_region`/`app_slot` trong `crates/core/src/geometry.rs`, `on_wheel`/`set_hover` trong `crates/render/src/island.rs`)
2. Làm lại Ghim cửa sổ và Chữ thuần cho dễ hiểu (Bill chưa hiểu công dụng nên chưa thử): đề xuất UX trực quan bằng icon/trạng thái rồi để Bill duyệt trước khi build; xem `crates/platform/src/{pinwin,plain_text}.rs`, ô trong `core_modules.rs`
3. Build `--target-dir target-1d`, Bill thử lại 14 điểm "1d" + các điểm mới
4. Chưa làm ở 1d: ảnh bìa trang Nhạc (cần SMTC thumbnail), ↑/↓ cuộn danh sách Thông báo
5. Sau đó: spec lưới 2×1/2×2 + kéo-thả, thời tiết; đo `tools/perf/measure.ps1` rồi merge 1b, 1c
## Open
- Thời tiết cần mạng, trái "offline, 0 request mạng": nguồn nào (Open-Meteo không cần khoá?), cập nhật bao lâu một lần (30–60 phút?), vị trí lấy từ đâu (nhập tay thành phố hay Windows Location)? Pill nhỏ 128 DIP có phải rộng thêm không? Chặn mục thời tiết.
- Pill đang có app + đếm ngược + thời tiết cùng lúc: thứ tự ưu tiên khi chật? Chặn spec mục 5.
- Kéo-thả: chỉ trong một trang hay kéo sang trang khác; ô 2×2 của Nhạc có thay trang Nhạc không? Chặn spec lưới.
- Ghim cửa sổ chưa báo "Không ghim được" trên UI khi cửa sổ admin từ chối; Giữ máy thức có muốn hẹn tự tắt không. Không chặn gì.
- > 6 cửa sổ thì 3 hay 6 thumbnail + danh sách; UI `Không tìm thấy` khi mở app lỗi. Không chặn gì.
- Khay thiếu app không đăng ký lại khi nhận TaskbarCreated: đề xuất đọc toolbar khay Explorer lúc khởi động — chờ Bill duyệt. Chặn giai đoạn 2.

## Watch out
- Git Bash/bash tool hỏng fork: mọi lệnh dùng PowerShell; file nguồn CRLF, sửa bằng Edit tool với neo một dòng; commit message ghi file UTF-8 không BOM rồi `git commit -F`
- Không thoát WindyPill bằng `Stop-Process`: dùng event `Local\WindyPill.Quit`; kẹt taskbar thì `windypill.exe --restore`; app đang chạy khoá exe nên build ra `target-1c` hoặc `target-1d` (cả hai trong `.git/info/exclude`); không `cargo clean`
- Thông báo giả: `WINDYPILL_FAKE_NOTIFS=30` (`notifications.rs`); nhạc giả: `WINDYPILL_FAKE_MEDIA=1`
- Phím mũi tên chỉ tới model khi ô tìm có focus (Alt+Space hoặc bấm ô tìm); tuỳ chọn ClockDate/PageOrder lưu ở `HKCU\Software\WindyPill` (`UiPrefs`); thứ tự trang trong model là `PageKind` (không còn chỉ số cố định); test đổi tĩnh `geometry` nằm riêng `tests/geometry_statics.rs`
- Pill rộng thêm bằng `badge_ext_dip` (= huy hiệu + `TIMER_EXT_DIP` đếm ngược; `Island::set_badges`/`set_countdown`); `shape_idle_for`/`shape_expanded`/`shape_panel` đã cộng sẵn, `clock_rect_for` dịch đồng hồ
- Không dùng `f32::clamp` với cận tính ra (panic trong wndproc): dùng `max().min()`; callback hệ thống bọc `worker::guard_callback`
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên — ép về `&ID2D1DeviceContext` / `&ID2D1RenderTarget`; `GlobalFree` nằm ở `Win32::Foundation`

## Pointers
- `docs/spike/manual-test-1c.md` — 20 điểm thử tay 1c; `.superpowers/sdd/2026-12-01-dashboard-modules/manual-test-final.md` — 1b
- `docs/superpowers/specs/` — spec 1b và `2026-12-03-next-modules-spec.md` (Ghim, Chữ thuần)
- `crates/core/src/module/{core_modules,registry,search}.rs` — ô, lệnh, tìm; `crates/core/src/panel/{dashboard,layout}.rs` — model và lưới (`TILE_COLS` = 5)
- `apps/windypill/src/main.rs` (`recompute_badges`, `set_user_timer`, `pin_info`) + `dashboard.rs`; `crates/render/src/{island,gfx,panel_draw}.rs` — vẽ pill/dashboard
- `crates/platform/src/{media,toast,awake,pinwin,plain_text,usage_file}.rs`
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng, mục "Danh mục module"; `tools/perf/measure.ps1` — đo RAM/CPU

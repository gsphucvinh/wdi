# HANDOFF — WindyPill
Updated: 2026-12-04 01:37

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
1a đã merge `main`; 1b ở `feat/dashboard-modules`, 1c + 1d ở `feat/1c-modules` (commit cuối 6e04f25).
Đợt A, folder tiện ích 1×1, kéo-thả, hoạt ảnh, hiệu ứng vuốt: đã build, test pass, đang chạy từ `target-1e`; **chưa commit**, Bill chưa thử bản mới nhất (kéo-thả bản trước đã ổn).

## Decisions
**Sản phẩm**
- Windows 10 trước, 11 sau khi có máy/VM; Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt RAM)
- Ngân sách: nghỉ không nặng hơn `explorer.exe`, CPU < 0,1%, 0 request mạng, lúc nghỉ 0 timer
- Taskbar: giữ Explorer, chỉ ẩn, khôi phục khi thoát/crash, `--restore` để cứu; thay hẳn PowerToys; dùng cá nhân, Inno Setup offline không ký số
- Bluetooth không ghép đôi trong island (`BluetoothSetServiceState` từng làm tai nghe mất âm); mật khẩu Wi-Fi lấy phím qua hook (vượt EVKey)

**Pill và dashboard**
- Idle 128×26; rê 300 ms chỉ kéo dài; bấm hoặc Alt+Space mới mở dashboard 540 DIP; thu khi click ngoài, rời ra, ESC; app toàn màn hình thì thành vạch
- Cụm trái = icon mọi app đang mở (tối đa 5, lăn/rê mép để cuộn), chấm đỏ số thông báo, bấm = xoá thông báo + chuyển cửa sổ, rê = thumbnail
- Trang: Tìm + app, Tiện ích, Thông báo, Nhạc; lăn/chấm/mũi tên để lật; thứ tự đổi trong Cài đặt; cột thông báo và cột chấm tách vùng chuột
- Tiện ích: mọi món một ô 1×1, kéo-thả (not cỡ 2×1/2×2: Bill bỏ); folder hình thư mục có tag tên, chuột phải vùng trống = "Nhóm mới" (spec `2026-12-04-group-folders-design.md`)
- Alt+Shift+Space hoặc vuốt phải trên đồng hồ mở Tiện ích; hiệu ứng vuốt là lượt quét "giả" chậm rồi tắt (not bám theo tay); mở folder, kéo-thả phải có hoạt ảnh êm
- Ẩn = Alt+`, Tự động ẩn = Win+`; phím tắt trong menu sát phải màu nhạt (`\t` trong nhãn, not ngoặc tròn); ẩn có toast, Alt+Space / thức dậy / chạy lại app hiện lại
- Hẹn giờ: đếm ngược badge cam nhạt trên pill (cả lúc nghỉ) và trên ô; định dạng giờ chọn trong Settings

**Module**
- Ô lõi: Wi-Fi, Bluetooth, Âm lượng, Pin, Đồng hồ, Nhạc, Hẹn giờ, Micro, Giữ máy thức, Text Transform (4 kiểu chữ, toast "Đã copy vào clipboard"), Chụp màn hình (`ms-screenclip:`, island loại khỏi ảnh), Độ sáng (màn laptop), Audio out / in (bấm mở danh sách, not xoay vòng)
- Bỏ hẳn Ghim cửa sổ; nút trang Nhạc chỉ icon; chụp cuộn web là tính năng riêng cần spec; chụp thường dùng Snip (not tự làm công cụ sửa ảnh)
- Thời tiết: icon + nhiệt độ bên phải đồng hồ pill nhỏ (nguồn dữ liệu xem Open)

**Cách làm**
- Trước khi build tính năng có UI viết hành vi cho Bill duyệt; spec không trả lời mà đổi thứ được build thì hỏi
- Build release một lần, Bill thử tay ≤ 16 điểm; chỉ commit khi Bill bảo
- UI clean nhất (ít chữ, icon, hiệu ứng, tự giải thích); thao tác càng ít càng tốt

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn thử tay 7–15 của Task 11, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn; 1a · Bảng hệ thống
3. [~] 1b · Dashboard + chuyển app + tìm + badge — còn đo RAM, merge
4. [~] 1c + 1d · ô lõi, app trên pill, đếm ngược, trang Nhạc, đợt A, folder + kéo-thả — còn Bill thử, commit, đo, merge; ảnh bìa Nhạc, ↑/↓ cuộn Thông báo
5. [ ] Module mới: chụp cuộn trang web, thời tiết, các mục trong `WDI — Overall Plan.md`
6. [ ] Giai đoạn 2 · Thay taskbar
7. [ ] Giai đoạn 3 · Tiện ích Windows; 4 · Online; 5 · Công cụ dev; 6 · Nâng cao và phát hành

## Next session
1. Phát triển module mới: đọc "Danh mục module" trong `WDI — Overall Plan.md`, chốt module với Bill (ứng viên đã hẹn: chụp cuộn trang web), viết spec cho Bill duyệt trước khi build
2. Nhận kết quả Bill thử folder / hoạt ảnh / vuốt / menu trên `target-1e\release\windypill.exe`, sửa nếu có
3. Khi Bill bảo: commit thay đổi trên `feat/1c-modules`
4. Đo `tools/perf/measure.ps1` rồi merge 1b, 1c

## Open
- Thời tiết cần mạng, trái "0 request mạng": nguồn nào, cập nhật bao lâu, vị trí lấy từ đâu? Pill nhỏ chật khi có app + đếm ngược + thời tiết: ưu tiên gì? Chặn thời tiết.
- Bỏ qua quảng cáo YouTube: đề xuất spike UI Automation (SMTC không làm được), Bill chưa trả lời, chưa nói trình duyệt. Không chặn gì.
- Khay thiếu app không đăng ký lại sau TaskbarCreated: đề xuất đọc toolbar khay Explorer — chờ duyệt. Chặn giai đoạn 2.
- Giữ máy thức có hẹn tự tắt không; > 6 cửa sổ hiện thế nào; UI khi mở app lỗi. Không chặn gì.

## Watch out
- Git Bash hỏng fork: dùng PowerShell; file nguồn CRLF (riêng `plain_text.rs` LF); commit message ghi file UTF-8 không BOM rồi `git commit -F`
- Không `Stop-Process` WindyPill: set event `Local\WindyPill.Quit`; kẹt taskbar thì `windypill.exe --restore`; build `--target-dir target-1e` (thoát app trước); không `cargo clean`
- Warning test có sẵn: `cluster_id` (test `island.rs`), `TIMER` (`modules_store.rs`)
- Không dùng `f32::clamp` với cận tính ra (panic trong wndproc); callback hệ thống bọc `worker::guard_callback`
- windows-rs 0.62: `CreateBitmap`/`DrawText` trùng tên — ép `&ID2D1DeviceContext` / `&ID2D1RenderTarget`; `GlobalFree` ở `Win32::Foundation`
- `TAG_*` trong `panel/dashboard.rs` không được trùng (test `dashboard_tags_are_distinct`); timer island mới phải khác 1–6, 8
- PowerShell `-replace` không phân biệt hoa thường (dùng `[regex]::Replace`); phím mũi tên chỉ tới model khi ô tìm có focus
- Giả lập: `WINDYPILL_FAKE_NOTIFS=30`, `WINDYPILL_FAKE_MEDIA=1`

## Pointers
- `docs/superpowers/specs/` — spec 1b, 1d, đợt A, folder; `docs/spike/manual-test-1c.md` — điểm thử tay
- `crates/core/src/module/{core_modules,registry,groups,search}.rs` — ô, folder, tìm; `crates/core/src/panel/{dashboard,layout}.rs` — model, lưới, chuyển động
- `crates/render/src/{island,gfx,panel_draw}.rs` — vẽ, hoạt ảnh (`Flip`, `Glide`, `SwipeFx`); `apps/windypill/src/{main,dashboard,panels}.rs`
- `WDI — Overall Plan.md` (gốc repo, chưa commit) — kế hoạch tổng; `tools/perf/measure.ps1` — đo RAM/CPU

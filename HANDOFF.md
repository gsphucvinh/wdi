# HANDOFF — WindyPill
Updated: 2026-12-11 10:15

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
1a đã merge `main`; 1b ở `feat/dashboard-modules`; đang ở `feat/1c-modules`; chưa push vì repo chưa có remote. Cây làm việc đã commit hết (mới nhất: feat(1h) Chỉnh ảnh).
Chỉnh ảnh (đợt 2, 3, hai vòng góp ý) viết xong, 752 test xanh, đã commit; đang chạy `target-1j`; Bill chưa phản hồi về thanh công cụ mới. Bill chưa thử hết: 17 điểm `manual-test-chinh-anh-dot-3.md`, 15 điểm `manual-test-ke-file-tai-media.md`, 16 điểm `test-tong-the.md` (cùng thư mục `docs/spike`).

## Decisions
**Sản phẩm**
- Windows 10 trước, 11 sau khi có máy/VM; Rust + crate `windows` 0.62 + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt RAM)
- Ngân sách: nghỉ không nặng hơn `explorer.exe`, CPU < 0,1%, 0 request mạng, lúc nghỉ 0 timer
- Taskbar: giữ Explorer, chỉ ẩn, khôi phục khi thoát/crash, `--restore` để cứu; thay hẳn PowerToys; dùng cá nhân, Inno Setup offline không ký số
- Bluetooth không ghép đôi trong island (`BluetoothSetServiceState` từng làm tai nghe mất âm); mật khẩu Wi-Fi lấy phím qua hook (vượt EVKey)

**Pill và dashboard**
- Idle 128×26; rê 300 ms chỉ kéo dài; bấm hoặc Alt+Space mới mở dashboard 540 DIP; thu khi click ngoài, rời ra, ESC; toàn màn hình thì thành vạch
- Pill đóng: icon app có thông báo (≤ 3) bên trái đồng hồ; pill mở: đồng hồ đúng tâm, app mép trái (≤ 5), icon hệ thống mép phải
- Chuột phải icon app = menu của app; chỗ trống = menu pill; "Thoát" hỏi lại (mặc định Huỷ)
- "Kính mờ" = mẫu B "giọt kính" + lớp tối dưới mặt kính (`appearance.rs::glass_fill`, vẽ ở `gfx.rs`); không nhoè nền trên Win10
- Bảng mở đậm hơn pill (giữ 1/4 độ trong, `panel_alpha`) để chữ phía sau không đọc lẫn; thanh "Độ sáng" cho mọi theme: nền sáng thì chữ, icon đổi mực tối (`appearance.rs::dark_ink`); SVG phải viết màu đúng `#fff`; badge tool nền đặc
- Ngày cạnh giờ dạng `09/12 | 01:20` (not thứ trong tuần: Bill bỏ); đổi bề rộng hàng 1 phải bố cục lại bảng đang mở (`refit_width`)
- BẮT BUỘC: mở tool làm bảng đổi cỡ khiến chuột lọt ra ngoài thì không tự thu; chỉ thu khi click ngoài, ESC, hoặc chuột đã vào lại bảng rồi rê ra
- Mỗi tool có icon riêng và pill đang chạy riêng, nhìn là biết tool nào; bấm đồng hồ đếm trên pill mở bảng của tool đang chạy; ô đang chạy ngầm đập viền hai nhịp rồi nghỉ (`widgets::heartbeat`)
- Mọi icon của app dùng Lucide 1.89.0, nét 1.8 (`glyphs.rs`, `core_modules.rs`); đẹp, cân, không đè nét; đóng gói kèm `THIRD-PARTY-NOTICES.md`
- "Chỉnh ảnh" theo spec đã duyệt: cửa sổ riêng ở tiến trình con `--edit` / `--pick`, lưu luôn tạo file mới (ảnh clipboard vào `Pictures\WindyPill`); cả hai đợt đã viết; ghi chú là vật riêng (`core/annotate.rs`), chỉ vẽ vào điểm ảnh khi xuất, cắt/đổi cỡ/xoay cả ảnh vẽ luôn ghi chú vào ảnh; mỗi ghi chú có góc xoay riêng và vệt tẩy riêng, cỡ tính bằng px
- Thanh công cụ Chỉnh ảnh: một hàng; công cụ đang bật và tuỳ chọn của nó chung một khung xanh, trượt mở 0,18 s; công cụ khác chỉ icon, rê hiện tên; cỡ ghi "px"; tẩy chạm nhãn số là bỏ cả nhãn (not hàng tuỳ chọn riêng bên dưới: Bill chê chiếm chỗ)
- Trang: Tìm + app, Tiện ích, Thông báo, Nhạc, AI; Tiện ích mọi món một ô 1×1, kéo-thả (not cỡ 2×1/2×2: Bill bỏ), chuột phải vùng trống = "Nhóm mới"; Alt+Shift+Space / vuốt phải trên đồng hồ mở Tiện ích; Ẩn = Alt+`, Tự động ẩn = Win+`; hẹn giờ đếm ngược cam trên pill
- Chữ trên màn hình chỉ là tên, trạng thái, nút; giải thích vào gợi ý khi rê 0,5 giây (`panel/tips.rs`, ≤ 60 ký tự, không lặp tên); chữ về hậu quả (tắt máy, đang ghi, xoá) luôn hiện; mã lỗi Windows chỉ vào log (`platform::plain_error`)
- Tuỳ chỉnh tự lưu, giữ "Hoàn tác" (not nút Áp dụng); tên tiếng Anh của ô giữ nguyên

**Module**
- Image to text: Tesseract (vie+eng) trong tiến trình con `--ocr`, thư mục `ocr\` cạnh exe (not OCR Windows: không đọc tiếng Việt); kết quả mở cửa sổ soạn chữ, không tự ghi clipboard; lấy màu: copy HEX không `#`, lịch sử 10 màu trong RAM; phím `Win+Shift+T/C/M` bắt bằng hook, không `RegisterHotKey`
- Hẹn tắt máy: `InitiateSystemShutdownExW` không ép đóng app, bấm lại ô để huỷ; Kệ file: chỉ đường dẫn trong RAM (tối đa 12); thả vào island bằng OLE `IDropTarget`, kéo ra bằng `DoDragDrop` (`platform/file_drop.rs`). Tải media: Bill tự đặt `yt-dlp.exe` vào `tools\` cạnh exe (not tự tải, not đóng gói), một lượt tải, chip % xanh dương trên pill, lưu `Downloads\WindyPill`
- Bỏ hẳn Ghim cửa sổ và đổi tên file hàng loạt; chụp thường dùng Snip; chụp cuộn web cần spec riêng; thời tiết: icon + nhiệt độ phải đồng hồ (nguồn xem Open)
- Trang AI vẽ từ `core::ai::AiSnapshot` (thêm AI mới = viết bộ đọc ở `platform`); % hạn mức tính bằng đơn vị quy đổi (`Tokens::units`) + "Hiệu chỉnh"; chip pill từ 80%, theo dõi log không timer (not status line: app desktop không chạy; not gọi API: cần mạng)
- Trước khi build tính năng có UI viết hành vi cho Bill duyệt (đợt 12-08 Bill cho làm không hỏi); build release một lần, Bill thử tay ≤ 16 điểm; chỉ commit khi Bill bảo

## Roadmap
1. [~] Giai đoạn 0 · Spike → Cổng A (Win10) — còn thử tay 7–15 của Task 11, báo cáo `phase0-results.md`
2. [x] Overlay + tự ẩn; 1a · Bảng hệ thống
3. [~] 1b + 1c + 1d · dashboard, ô lõi, app trên pill, folder — còn Bill thử, merge
4. [~] Module đã viết (OCR, lấy màu, hẹn tắt máy, đợt 12-08, trang AI) — đã commit, còn Bill thử tay
5. [~] "Chỉnh ảnh" viết xong, còn Bill duyệt thanh công cụ mới và thử — spec `docs/superpowers/specs/2026-12-09-chinh-anh-design.md`
6. [~] Còn trong `WDI — Overall Plan.md`: kệ file (thả vào chưa nối), tải media chờ Bill thử; còn chụp cuộn web (cần spec), thời tiết (xem Open)
7. [ ] Giai đoạn 2 · Thay taskbar
8. [ ] Phát hành · plan UI/UX: đợt 1, 2 xong code, còn đợt 3 (chưa duyệt) và 8 cổng test · trang cài đặt, đóng gói (kèm `ocr\`, `VCRUNTIME140*.dll`, `MSVCP140.dll`), thử máy sạch

## Next session
1. Hỏi Bill thanh công cụ Chỉnh ảnh đã ổn chưa; sửa nếu cần (`core/image_edit.rs::tool_row`, `tween`; vẽ ở `render/image_window.rs`)
2. Sửa lỗi thả file vào Kệ file: `platform/file_drop.rs::register` không được gọi ở đâu (`apps/windypill/src/main.rs` chỉ gọi `drag_out`, `revoke`); gọi nó trong `run()` cạnh chỗ tạo island, xử lý tag nhận được, rồi nhờ Bill thử
3. Chạy cổng test 1–4 của `docs/superpowers/plans/2026-12-09-ui-ux-truoc-dong-goi.md` (mục "Plan test")
4. Push khi Bill cho URL remote; merge 1b, 1c khi Bill bảo; hỏi Bill có làm đợt 3 UI/UX không (lần đầu mở, icon, phiên bản exe, tương phản, phím)

## Open
- Repo chưa có remote (`git remote -v` trống) và máy chưa cài `gh`: cần URL repo để push. Chặn push, merge.
- Phát hành thương mại thì có ký số không? (quyết định đang có: cá nhân, không ký). Chặn phát hành.
- Thời tiết cần mạng, trái "0 request mạng": nguồn nào, cập nhật bao lâu, vị trí từ đâu? Chặn thời tiết.
- Khay thiếu app không đăng ký lại sau TaskbarCreated: đề xuất đọc toolbar khay Explorer — chờ duyệt. Chặn giai đoạn 2.
- PowerToys trên máy còn bật FancyZones, Peek, Find My Mouse: cần cái nào trước khi gỡ? (Image Resizer đã có bản thay; PowerRename không còn.)

## Watch out
- Test và agent không bao giờ gọi lệnh tắt máy thật, không tự thu micro của người dùng
- Transcript Claude chỉ ghi hạn mức (`quotaLimits`) khi bị chặn; hiệu chỉnh lưu ở `%LOCALAPPDATA%\WindyPill\ai-limits.txt`; số thật của gói để đối chiếu: tool `get_usage` của app Claude
- Tự thử UI: computer-use không cấp quyền cho exe chưa cài; `PostMessage` tới cửa sổ lớp `WindyPillIsland` (`WM_HOTKEY` id 0x5750, `WM_KEYDOWN`, `WM_CHAR`) rồi chụp đúng vùng cửa sổ đó bằng `CopyFromScreen` (`PrintWindow` ra đen); hotkey giả chỉ giành được focus ở lần mở đầu sau khi khởi động app; chuột giả làm bảng tự đóng khi rời màn gõ chữ: không phải lỗi app
- Git Bash hỏng fork: dùng PowerShell; file nguồn CRLF (file mới đợt này LF); commit message ghi file UTF-8 không BOM rồi `git commit -F`; trong chuỗi nháy kép PowerShell backtick bị ăn, chèn mã phải nhân đôi
- Không `Stop-Process` WindyPill: set event `Local\WindyPill.Quit`; app đang chạy khoá exe nên build release vào thư mục mới (tiếp theo là `target-1k`, chép `ocr\` từ `target-1j\release`) thay vì bắt Bill thoát; lệnh cargo chạy qua `cmd /c "cargo ... 2>&1"` (PowerShell 5.1 báo lỗi giả vì stderr); không `cargo clean`; release vào thư mục mới phải chạy `tools\ocr\fetch.ps1 -Out <thư mục exe>\ocr` (tải ~10 MB)
- Mọi cửa sổ của `windypill.exe` dùng icon vẽ sẵn (`app_icon.rs::is_own`): exe không có icon trong file, chỉ cần một cửa sổ thiếu icon là dashboard nhớ icon mặc định cho cả app
- Hook LL: PowerToys khởi động sau có thể giành phím; phím tiêm cho qua nên không tự test được phím tắt hook; Ctrl+Alt+Space bị app khác giữ
- Không dùng `f32::clamp` với cận tính ra; callback hệ thống bọc `worker::guard_callback`; timer island mới phải khác 1–6, 8–10 và thêm vào bộ lọc `WM_TIMER` của `wndproc` (từng sót 6 và 8); `TAG_*` không trùng nhau giữa `panel/*.rs` (0x0F10–0x0F90 đã dùng); `Clipboard` WinRT phải gọi từ luồng STA (MTA trả 0x8000001D)
- Thêm ô mới: sửa `registry.rs`, `core_modules.rs`, `dashboard.rs`, `PanelKind` + `geometry.rs` + `main.rs`, `Action` mới thêm vào danh sách chuyển tiếp ở `panels.rs`; 4 file test liệt kê ô; thêm trang: 3 file test đếm số trang (cả `panels.rs`); ô gõ trong bảng ngoài dashboard dùng `Row::Search` (bảng phải đủ ngắn để không cuộn)

## Pointers
- `docs/spike/manual-test-*.md` — điểm thử tay (`-1c`, `-2026-12-08`, `-pill-polish`, `-editor-pill`, `-ocr-color`, `-ai-page` chưa có kết quả theo số điểm); `docs/superpowers/specs|plans/` — spec và plan; `refs/backup/pre-2026-12-08-evening`, `refs/backup/pre-ai-page`, `refs/backup/pre-ui-ux` — ảnh chụp cây làm việc trước đợt 12-08 / trước khi gỡ đổi tên / trước đợt sửa UI/UX
- `crates/core/src/` — logic, model; `crates/platform/src/` — Win32; `crates/render/src/` — vẽ; `apps/windypill/src/` — nối dây
- `WDI — Overall Plan.md` (gốc repo) — kế hoạch tổng

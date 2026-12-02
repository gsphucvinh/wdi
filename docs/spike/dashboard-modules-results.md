# Giai đoạn 1b — kết quả build (chưa thử tay)

Nhánh `feat/dashboard-modules` (b09985d). Task 1–9 + soát toàn nhánh + một đợt sửa xong; `cargo test --workspace` xanh (469 test), `cargo check --release --all-targets` 0 cảnh báo; build release ở `target-1b`. Thử tay: `.superpowers/sdd/2026-12-01-dashboard-modules/manual-test-final.md`.

## Quyết định người build tự đưa ra (Ruling)

- Ruling: `activate_window` = `SetForegroundWindow`; nếu foreground ≠ đích thì thử lại một lần với tiêm Alt + `SetForegroundWindow`; cửa sổ thu nhỏ `ShowWindowAsync(SW_RESTORE)` trước (không `ShowWindow` đồng bộ chéo tiến trình — spike từng treo).
- Ruling: thumbnail DWM đăng ký với HWND cửa sổ vẽ (cửa sổ có DComp target) của `Island`, không phải cửa sổ nhận chuột (ở đó thumbnail bị nền DComp che).
| 5 → 6 | `TileCmd` (Task 5 tạo, Task 6 dùng) nhưng 6 chạy song song với 5 | Ruling 1 |
| 4 ↔ 5 | `PanelKind::Dashboard` nếu Task 4 chọn `PillState::Panel(PanelKind::Dashboard)` | Ruling 2 |
| Global Constraints ↔ spec | gợi ý ô tìm: GC dòng 20 `Tìm app, ô hoặc lệnh…` vs dòng 22 + spec `Tìm app, cài đặt, file hoặc web…` | Ruling 3 |
- Ruling 1: `pub enum TileCmd { Unpin, MoveLeft, MoveRight }` đặt ở `windypill_core::module` (Task 2 tạo); Task 5 dùng lại từ đó, không định nghĩa lại — để 6 chạy song song 5 — sai thì chỉ là đổi đường `use`.
- Ruling 2: nếu Task 4 cần `PanelKind::Dashboard` thì Task 4 thêm biến thể đó; Task 5 dùng lại — tránh hai task cùng thêm — rẻ.
- Ruling 3: gợi ý ô tìm = `Tìm app, cài đặt, file hoặc web…` (theo spec dòng 46) — spec là gốc — sai thì sửa một chuỗi.
- Ruling 4: chạy theo đợt bằng worktree (Bill cho phép trong HANDOFF): đợt 1 = 2, 3, 4; đợt 2 = 5, 6, 7, 7b; đợt 3 = 8; đợt 4 = 9. Controller gộp nhánh worktree vào `feat/dashboard-modules`.
- Ruling (impl): cửa sổ mới MRU tick 0 (xếp sau cửa sổ đã kích hoạt của app); `Created` trùng wid bỏ; `Seed` trùng wid giữ cái trên; `Destroyed` cửa sổ active xoá `active`; tên app lấy từ cửa sổ cũ nhất; `Seed` đặt lại bộ đếm; `windows()` theo MRU toàn cục.
- Ruling: `Activated(Some(wid lạ))` xoá `active` mọi app (như `None`) — focus sang desktop/cửa sổ không switchable thì gạch xanh không được kẹt — sai thì gạch xanh tắt khi đáng ra giữ.
- Fix round 1: ruling trên + gộp comparator MRU + 2 test (Minor gom luôn vì rẻ). 9d6ea9e, diff --stat xem, 16/16.
- Ruling (impl): `FileState::Pending` → thêm `Target::Pending` (`Đang tìm…`), `SearchItem::selectable()` false chỉ cho nó; mọi `match Target` sau này cần nhánh no-op.
- Ruling (impl): `SysSnapshot::apply` ghi đè trọn 6 trường fill (`ssid: None` = chưa nối).
- Ruling (impl): `ModuleLevel::from_dword` trả `Option`; DWORD lạ/thiếu → Ghim cho lõi; lõi đọc 0 → Ghim.
- Ruling (impl): `commands()` rỗng khi ô vắng (không BT/không pin); lệnh bật/tắt bỏ khi chưa biết trạng thái; chế độ pin chưa biết → liệt kê cả ba.
- Ruling (impl): BT: radio tắt `Tắt`; có thiết bị → tên; radio bật `Bật`; chưa biết `…`. Đồng hồ `day == 0` → `…`.
- Ruling (impl): query rỗng → `build_results` rỗng (trang hiện lại dải icon); tiêu đề Web dùng chữ gốc đã trim.
- Ruling (impl): phụ đề: Cửa sổ → tên app, Lệnh → tên module, File → đường dẫn đầy đủ; cửa sổ so `rank(q, tiêu đề, tên app)`.
- Ruling (impl): kết quả file không lọc lại, chỉ xếp theo rank tên rồi cắt 5.
- Ruling: 6, 7, 7b khởi chạy ngay sau khi 2+3 gộp (không chờ 4) — chúng chỉ cần 2/3 — rẻ.
- Ruling (impl): `PanelKind::Dashboard` (Task 4 thêm; Task 5 không thêm lại). Viên thuốc mở rộng 380 × 26 DIP (một hàng). `PanelHead` = hàng 1 của mọi bảng. Cột chấm 14 DIP trừ khỏi hàng trang. `TrayGrid` lấy số icon qua `layout_panel_with(.., tray_count, max_viewport_px)`. > 6 cửa sổ → hàng thumbnail 2 thành danh sách tiêu đề (`list_from = Some(3)`), đúng chữ spec dòng 58. Cửa sổ island rộng đủ 540 DIP → tâm dời.
- Ruling (impl): `is_switchable` loại TOOLWINDOW kể cả khi có APPWINDOW; `decode` Activated → chính cửa sổ, không có thì owner gốc, không thì `None`; `app_key` = AUMID cửa sổ → AUMID CoreWindow → AUMID gói tiến trình → đường dẫn exe; `launch_new` ActivateApplication rồi fallback `shell:AppsFolder\<AUMID>` (chặn → gọi trong `run_in_background`); `switch/close_window/launch_new` trả bool; thêm feature `Win32_Storage_Packaging_Appx`; `app_icon::for_window` phân giải UWP frame sang tiến trình thật.
- Ruling: > 6 cửa sổ → 3 thumbnail + danh sách tiêu đề từ cửa sổ thứ 4 (đúng chữ spec dòng 58) — sai thì đổi một dòng ở `thumbs.rs`.
- Ruling (impl): `Footer` DWORD ở `HKCU\Software\WindyPill`; modules dùng `known=CORE`; `Ngủ` xám khi `IsPwrSuspendAllowed()` false, menu ô xám `Dời sang trái/phải` theo cờ left/right; không `EWX_FORCE`, tắt máy `EWX_POWEROFF` (không hybrid); SSID `from_utf8_lossy`; đăng ký hotkey huỷ đăng ký cũ trước (thử lại mỗi lần mở dashboard được).
- Ruling (impl, Task 7 fix): `decode` trả `Vec<WinEvent>` (Created rồi Activated); `WindowWatch::seeded(&list)` — Task 9 PHẢI gọi với danh sách Seed để không báo trùng; `active_window()` có sẵn cho `Activated` sau Seed.
- Ruling (impl): OLE DB ~90 dòng (< 250, không dừng hỏi); `open_url`/`open_path` trả `bool`; `search_files` chặn (luồng phụ); chỉ mục file mới mất ~47 s mới hiện → test không đợi được 10 s → nhánh thứ ba ghi log (bị soát chê là không khẳng định gì → sửa bằng test file đã có trong chỉ mục).
- Ruling: giữ việc bỏ hai dòng chú thích `Viên thuốc`/`Vạch thu nhỏ` ở Customize (để chứa công tắc `Hiện footer` trong 360 DIP) — báo Bill ở danh sách thử tay; sai thì khôi phục chú thích và cho bảng cuộn.
- Ruling (impl): id thumbnail = `thumb_id(i)`/`thumb_close_id(i)` của core (0x5_0000+i / 0x6_0000+i), không phải 0xFFFE/0xFFFF của brief; nút `×` nằm ở hàng tiêu đề dưới ảnh (DWM vẽ trên DComp); chấm trang dùng id giả `0x7_0000+i`, bấm → `Page(i - current)`; `PanelModel::page_dots()` (mặc định None); app gọi `set_page` TRƯỚC `set_panel_rows`; lật trang 180 ms (trượt 14 DIP + mờ chéo, footer đứng yên); con lăn lật trang chỉ khi nội dung vừa khung, thanh trượt giữ con lăn; > 6 cửa sổ: cửa sổ 4..8 là hàng tiêu đề (tối đa 5) + `+N cửa sổ khác`; thu nhỏ không đăng ký DWM (icon + `Đã thu nhỏ`); nguồn chết/lỗi query → huỷ thumbnail ngay; cache icon dùng chung `Gfx.icons` khoá `u64` (`set_app_icons` giữ danh sách khoá riêng); Tab/Up/Down vào `text_capture::EDIT_KEYS`, Ctrl+Enter đi `WM_KEYDOWN` thật; chuột phải `Hit::Panel(id)` → `Secondary` (trừ chấm và ô thumbnail); `Island::on_panel_hover` cho Task 9 chạy timer 400 ms; mặt DComp lớn hơn (~4 MB tại 125%/1080p, trước ~1,5 MB) — kiểm với ngân sách RAM.
- Ruling: `win_info` cho `Created` còn chạy ở luồng UI trong `decode` — CHẤP NHẬN tạm (không gửi tin tới cửa sổ đích nên app treo không chặn được; chỉ tốn IO file lần đầu thấy exe) — sai thì tách `Pending(wid)` + `win_info` ở luồng phụ.
- Ruling (impl, thêm ngoài brief): `Island::on_thumbs_gone` (app gửi `Hover(None)` ngay); `DashboardModel::start_on_tray()` (menu island `App chạy nền` mở màn khay khi footer tắt); `Panels::dismiss/refresh/current_rows`; `IconBook` trong `apps/windypill/src/dashboard.rs`.

## Chưa làm / để lại
- `win_info` cho cửa sổ mới còn ở luồng UI (chấp nhận tạm).
- Không có UI `Không tìm thấy` khi mở/launch lỗi (chỉ log).
- Mặt DComp lớn thường trực (+2,4 MB 1080p) chưa đo so `explorer.exe` — đo bằng `measure.ps1`.
- Customize bỏ hai dòng chú thích để chứa công tắc `Hiện footer`.
- Minor còn lại: xem `.superpowers/sdd/2026-12-01-dashboard-modules/final-review.md` (bảng triage).

## Kết quả thử tay của Bill
(chưa có)

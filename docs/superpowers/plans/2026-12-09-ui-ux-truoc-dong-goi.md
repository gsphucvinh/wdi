# UI/UX trước khi đóng gói: lỗi, thứ tự sửa, plan test

Nguồn: 4 lượt soát code ngày 2026-12-09 (chuyển động, hành vi, chữ, hình thức). Không lượt nào chạy app.
**[v]** = đã đọc lại code lần hai và đúng. Không có dấu = mới có một lượt soát, kiểm lại lúc sửa.
**Tiến độ 2026-12-10:** đợt 1 (17 lỗi) và đợt 2 đã sửa xong trong code, có test, 700 test xanh; chưa qua cổng test 1–4 và chưa commit. Đợt 3 chờ Bill duyệt.

## Kết luận

Chuyển động nền tảng ổn: khoảng 95% hiệu ứng trong log chạy từ 55 hình/giây, bóng và viền không bị cắt khi nảy, chữ dài có `…`, luật "bảng đổi cỡ không tự thu" đúng ở mọi bảng.
Chưa nên đóng gói: còn chỗ nội dung bị khuất hoặc cắt, thao tác hỏng không báo, và chưa có trải nghiệm lần đầu.

## Đợt 1 · Lỗi phải sửa

**Nội dung bị khuất, bị cắt**
1. [v] Ô tìm: bấm ↓ vài lần là dòng đang chọn trôi khỏi màn, Enter mở mục không nhìn thấy (`island.rs:1237`, `dashboard.rs:1503`).
2. [v] Tuỳ chỉnh: nút Áp dụng nằm dưới mép bảng; rời chuột là mất thay đổi (`customize.rs:194-282`).
3. [v] Hiện ngày + tool đang chạy + thông báo: hàng trên cần 589 DIP, dashboard chỉ 540, nên icon hai mép bị cắt; chỉ cần 1 app có thông báo là cụm app bên trái không bấm được (`geometry.rs:220, 550`, `island.rs:1650`). Pill đóng với 3 thông báo thì mất luôn icon (`gfx.rs:954`).
4. [v] Ghi âm, quay, bấm giờ quá 1 giờ: số tràn khỏi chip (`main.rs:1647`).

**Chuyển động giật**
5. [v] Lò xo bị cắt trước khi dừng hẳn: khung cuối nhảy khoảng 6 DIP khi thu, 4 DIP khi mở (`spring.rs:38`).
6. [v] Mở rồi đóng nhanh trong khoảng 250 ms: nội dung nháy lên 100% rồi mới mờ (`island.rs:1094`).
7. [v] Bật tool khi pill đóng: đồng hồ nhảy 29 DIP trong một khung, chữ lòi ra ngoài pill khoảng 0,1 giây (`geometry.rs:463`).

**Hành vi sai**
8. [v] Rê icon app ở hàng trên có thể hiện cửa sổ của app khác, và nút × đóng nhầm cửa sổ (`dashboard.rs:1167` dùng thứ tự khác `main.rs:1466`).
9. [v] Bắt đầu hoặc dừng ghi âm, quay màn hình làm pill đứng hình, lúc bắt đầu có thể tới 5 giây (`main.rs:1681-1736`).
10. [v] Mở app, dấu trang, đường dẫn hỏng: bảng đóng, không báo gì (`main.rs:2233`). Tắt micro hỏng thì ô vẫn ghi đã tắt.
11. [v] Một cú bấm là mất: "Xoá tất cả" thông báo; "Quên" Wi-Fi và "Quên thiết bị" Bluetooth. Dùng kiểu bấm hai lần `Xoá?` như Dấu trang. (Đã đọc lại phần thông báo.)
12. [v] Bấm thông báo của app không có mã mở: thông báo mất mà không mở gì (`dashboard.rs:1399`).
13. [v] Toàn màn hình: rê vạch cho pill hiện ra rồi bấm, không có phản ứng, nên không dừng quay được từ pill (`main.rs:1319, 1604`).
14. [v] Alt+Shift+Space lần hai không thu Tiện ích (`main.rs:1303`).
15. [v] Nút "Lên" của trang cuối không chạy (`customize.rs:246`).
16. [v] Hết giờ lúc dashboard đang mở: ô Hẹn giờ kẹt ở 0:00 (`main.rs:1567`).
17. [v] Esc: bảng mở từ pill không nhận Esc. Quay lại từ một tool rơi về trang App thay vì Tiện ích.

## Đợt 2 · Chữ gọn và gợi ý khi rê

Theo `docs/superpowers/specs/2026-12-09-gon-chu-hover-design.md`. Bill đã duyệt, đã làm: chữ gợi ý ở `crates/core/src/panel/tips.rs`, test `crates/core/tests/copy.rs` và `tips.rs`.

## Đợt 3 · Hoàn thiện để phát hành

1. Lần đầu mở: hiện taskbar biến mất mà không có lời nào. Mở dashboard một lần với ba dòng: Alt+Space, chuột phải, Thoát thì taskbar trở lại. Mở app lần hai thì mở dashboard.
2. File exe chưa có icon, số phiên bản và manifest; toast và cửa sổ soạn chữ chưa có icon. Thêm mục "Giới thiệu · phiên bản".
3. Đọc được ở mọi mức: Độ mờ 50% cùng Độ sáng khoảng 75 trên nền đen chỉ đạt tương phản 1,6. Nâng sàn độ mờ lên 70% và cho thanh Độ sáng nhảy qua dải giữa. Chữ lỗi đỏ đổi thành chữ thường kèm chấm đỏ.
4. Tôn trọng "tắt hiệu ứng" và "tương phản cao" của Windows. Trình đọc màn hình: để sau v1, ghi rõ là chưa hỗ trợ.
5. Menu, hộp thoại, cửa sổ soạn chữ, cửa sổ chỉnh ảnh dùng chung một bảng màu, bo góc và trạng thái rê, bấm. Hiện có 5 nền tối và 2 màu nhấn.
6. Vùng bấm nhỏ hơn 24 DIP: chấm trang 14×18, × của cửa sổ xem trước 18×18, "Xoá tất cả" cao 20.
7. Dùng ô và nút bằng bàn phím, có viền chỉ chỗ đang chọn.
8. Mặc định ghim khoảng 10 ô thay vì cả 26.

## Plan test

Mỗi cổng có mức đạt rõ ràng. Cổng 1–4 chạy tự động sau mỗi đợt; cổng 5–8 làm trên bản sẽ đóng gói.

### Cổng 1 · Không cắt, không che (tự động)
- Mọi bảng × 100/125/150/200% × màn 1366×768 và 1920×1080: hàng cuối và nút chính với tới được.
- Hàng trên: có/không ngày × 0/1/3 thông báo × không/có chip × pill rộng 100/128/200, ở pill đóng, pill mở và dashboard.
- **Đạt:** không phần tử nào ra ngoài nền, không hai phần tử nào đè nhau, cụm app luôn bấm được.

### Cổng 2 · Chuyển động (tự động, rồi xem bằng mắt)
- Mọi cặp trạng thái, kể cả ngắt ở 25/50/75% đường đi.
- **Đạt:** khung cuối lệch không quá 1 DIP; độ đậm không nhảy quá 0,15 giữa hai khung 60 Hz; chữ luôn nằm trong nền.
- Log của 200 hiệu ứng: ít nhất 95% từ 55 hình/giây, không cái nào dưới 30.

### Cổng 3 · Hành vi (tự động)
- Bảng ma trận: mỗi bảng × cách mở (bấm, phím, từ ô, từ chip) × cách đóng (Esc, bấm ngoài, rê ra, Quay lại).
- Mỗi hành động: thành công, thất bại, bấm đúp, kết quả về sau khi đã đóng bảng.
- **Đạt:** Esc và Quay lại cho cùng kết quả ở mọi bảng; mọi thất bại có lời báo; mọi việc mất dữ liệu cần hai bước.

### Cổng 4 · Chữ và tương phản (tự động)
- Gợi ý tối đa 60 ký tự và không lặp tên; ô không có dòng phụ khi không có trạng thái; không có `0x`, `—`, "sắp có" trên giao diện.
- 6 theme × độ mờ × độ sáng × nền trắng/đen. **Đạt:** chữ chính từ 4,5; chữ phụ từ 3,0.

### Cổng 5 · Nhẹ và bền (máy chạy, đọc số)
- Nghỉ 10 phút: CPU dưới 0,1%, RAM riêng không hơn `explorer.exe`, không có timer.
- Mở và đóng dashboard 500 lần: RAM và số handle về gần mức đầu. Để chạy 24 giờ không panic.

### Cổng 6 · Tay và mắt thật (Bill, 14 điểm)
1. Mở, đóng, lật trang, mở tool liên tục 1 phút: có chỗ nào giật, nháy, trống không?
2. Alt+Space hai lần thật nhanh.
3. Bật ngày, đặt hẹn giờ, để một app có thông báo: nhìn pill đóng, pill mở, dashboard.
4. Tìm một từ ra nhiều kết quả, đi bằng ↓ tới cuối rồi Enter.
5. Rê một ô, một tiêu đề, một icon: gợi ý có đúng lúc, đúng chỗ, dễ chịu không?
6. Nhìn trang Tiện ích 5 giây: có ô nào không đoán được công dụng?
7. Ghi âm và quay màn hình: bắt đầu, dừng, pill không đứng hình.
8. Xem video toàn màn hình khi đang quay: dừng được từ pill.
9. Kéo-thả ô tới sát mép, vào nhóm, ra khỏi nhóm.
10. Nền trắng, nền đen, ảnh nền nhiều màu: đọc được mọi trang.
11. Gõ tiếng Việt qua EVKey ở ô tìm, tên nhóm, mật khẩu Wi-Fi.
12. Menu chuột phải, hộp Thoát, cửa sổ soạn chữ, chỉnh ảnh: trông cùng một app.
13. Tắt hiệu ứng trong Windows: app đổi trạng thái ngay, không hỏng.
14. Dùng cả buổi không đụng taskbar: ghi lại mỗi lần thấy thiếu.

### Cổng 7 · Môi trường
- Ngủ rồi dậy, khoá máy, đổi độ phân giải, cắm màn phụ, Explorer khởi động lại, game toàn màn hình, chạy cùng PowerToys. Hẹn giờ và ghi âm đúng qua từng việc.
- Máy Windows 10 sạch: cài, mở lần đầu, khởi động cùng máy, nâng cấp giữ cài đặt, gỡ. **Đạt:** gỡ xong taskbar trở lại và không còn file, khoá registry nào ngoài file người dùng tạo.

### Cổng 8 · Người chưa từng thấy app
- 3–5 người, không hướng dẫn, giao 6 việc: mở một app, đổi Wi-Fi, hẹn giờ, lấy chữ từ ảnh, đổi màu pill, thoát app.
- **Đạt:** ít nhất 5/6 việc xong trong một phút mỗi việc. Chỗ nào từ hai người trở lên mắc thì sửa giao diện, không thêm chữ.

**Được đóng gói khi:** cổng 1–5 xanh, cổng 6–7 không còn lỗi chặn, cổng 8 đạt.

## Bill quyết trước đợt 3

Quyết định đang có là "dùng cá nhân, không ký số". Nếu bán hoặc phát rộng thì cần chứng chỉ ký số, vì bản không ký thường bị Windows SmartScreen cảnh báo khi tải về và cài. Có đổi quyết định này không?

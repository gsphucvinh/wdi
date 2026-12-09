# Test tổng thể 2026-12-10

Bản chạy: `target-1e\release\windypill.exe` (build 2026-12-09 10:52, sau đợt sửa UI/UX 1 và 2).

## Đã tự kiểm

- `cargo test --workspace`: 700 xanh, 0 lỗi.
- Trang Tiện ích trên app thật: ô không có trạng thái thì icon và tên nằm giữa; ô có trạng thái ("Đã tắt", "Không có chữ") vẫn hai dòng.
- Rê chuột giả lên ô Hẹn giờ và Lấy màu: sau khoảng nửa giây hiện một dòng gợi ý phía trên ô, căn giữa, không bị cắt mép.
- Bản trước (09/12): lúc nghỉ CPU 0 ms trong 60 giây, RAM riêng 20 MB; thoát bằng event `Local\WindyPill.Quit` sạch.

Chưa tự kiểm: gợi ý ở Tuỳ chỉnh, nút nhạc, tiêu đề trang AI; mọi thao tác chuột thật.

## Cần tay và mắt thật (16 điểm)

Gợi ý khi rê và chữ mới

1. Rê yên lên ô Tiện ích, ba nút nhạc, sáu thanh trượt ở Tuỳ chỉnh: nửa giây sau có một dòng gợi ý; rời chuột, bấm hoặc cuộn thì gợi ý tắt ngay.
2. Lăn chuột để lật trang trong lúc gợi ý đang hiện: gợi ý không còn trên trang mới, chỉ hiện lại khi rê sang mục khác.
3. Đọc lướt các bảng (Wi-Fi, Pin, Dấu trang, Clipboard, AI, Chỉnh ảnh): không còn câu hướng dẫn, không có dấu chấm cuối dòng, không có `—` hay mã `0x…`.
4. Ô tìm: gõ `ocr`, `ruler`, `pomodoro`, `uppercase` vẫn ra đúng lệnh, tên lệnh không còn phần trong ngoặc.
5. Trang Thông báo khi Windows chặn thông báo: có dòng "Bật trong Cài đặt", bấm vào mở đúng trang Cài đặt.

Thao tác có hậu quả

6. Wi-Fi và Bluetooth: bấm "Quên" lần đầu đổi thành "Quên?", phải bấm lần nữa mới quên.
7. Thông báo: "Xoá tất cả" hỏi "Xoá?" trước khi xoá.
8. Ghi âm và Quay màn hình: nút đổi "Đang bắt đầu…" → "Dừng và lưu" → "Đang lưu…"; bấm hai lần liền không ra file hỏng; xong hiện "Vừa lưu".
9. Hẹn tắt máy 30 phút: pill đếm ngược, mở bảng rồi "Huỷ hẹn tắt máy". Lịch tắt là thật: nhớ huỷ.

Tuỳ chỉnh và menu

10. Tuỳ chỉnh: kéo thanh trượt rồi rời chuột cho bảng đóng; mở lại thì thay đổi vẫn còn; "Hoàn tác" trả về như lúc mở.
11. Menu chuột phải của pill: còn năm mục, "Tuỳ chỉnh" không còn dấu `…`, không còn "Cài đặt (sắp có)".

Mở và quay lại

12. Mở bảng con từ ô Tiện ích (Bấm giờ, Dấu trang, Chỉnh ảnh), bấm "Quay lại" hoặc Esc: về đúng trang và đúng nhóm vừa mở.
13. Mở bảng có ô gõ (mật khẩu Wi-Fi, hiệu chỉnh AI) rồi gõ ngay không cần bấm vào ô; Esc lần đầu chỉ rời ô gõ.

Đã có từ trước

14. `Win+Shift+T / C / M` từ app khác: mở đúng công cụ; Lấy màu báo `Đã copy 1a2b3c`, Thước đo báo `Đã copy 120 × 40`.
15. Tiện ích: kéo-thả, kéo vào nhóm, nhóm trống hiện "Nhóm trống" và gợi ý khi rê.
16. Menu pill → Thoát: Esc không thoát; bấm Thoát thì taskbar hiện lại.

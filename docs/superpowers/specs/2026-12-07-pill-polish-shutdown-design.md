# Chỉnh giao diện pill và hẹn tắt máy — thiết kế (Bill duyệt 2026-12-07)

## Mục đích

Dọn năm điểm Bill nêu trước khi làm module mới: menu của icon app, folder gọn hơn, theme tách được khỏi app tối, thoát có hỏi lại, hẹn giờ tắt máy.

## 1. Chuột phải icon app

- Áp cho icon app ở hàng 1 (pill mở, bảng, dashboard), icon có thông báo trên pill đóng, và lưới app của dashboard.
- Menu: **Chuyển tới · Mở cửa sổ mới · Thu nhỏ · Đóng tất cả cửa sổ**.
- Chuột phải chỗ khác của pill vẫn ra menu của pill.
- Không làm danh sách "tệp gần đây" của taskbar.

## 2. Folder

- Ô cùng cỡ và cùng nền với ô tiện ích, thêm viền mảnh (sáng hơn khi rê hoặc đang nhấn).
- Tên nằm trong tag dính góc trên trái; tên dài cắt bằng "…".
- Tối đa 4 icon nhỏ ở phần còn lại. Bỏ hình thư mục xanh.

## 3. Theme "Kính mờ"

- Thêm lựa chọn thứ 6 ở hàng màu của Tuỳ chỉnh nhanh; thanh độ đục vẫn dùng được.
- Giả kính "giọt kính" (đổi 2026-12-09, mẫu B trong `docs/spike/mockup-glass.html`): mặt kính trong trên lớp tối, mép nhiều lớp mảnh (nét tối ngoài, viền sáng 1 DIP, ánh trong nhẹ, nét vát), ánh ấm ở đáy, bóng mềm kèm bóng mảnh sát mép cả khi pill đóng.
- Không làm nhoè nội dung phía sau. Chữ trắng vẫn đọc được trên nền trắng ở độ đục mặc định.

## 4. Thoát

- Mục menu đổi nhãn thành **Thoát**.
- Hộp thoại tối: "Thoát WindyPill? Taskbar Windows sẽ hiện lại." Nút **Thoát** / **Huỷ**, mặc định Huỷ; Esc và đóng cửa sổ = Huỷ.
- Chỉ hỏi khi bấm menu. `--restore`, event Quit và tắt Windows không hỏi.

## 5. Hẹn tắt máy

- Ô tiện ích mới "Hẹn tắt máy". Bấm: chọn 15, 30, 60, 120 phút hoặc gõ số phút (1–1440).
- Đang hẹn: ô hiện "Tắt lúc HH:MM"; bấm lại là huỷ ngay, có thông báo.
- Lịch do Windows giữ (thoát WindyPill vẫn tắt). Không ép đóng app: dùng `InitiateSystemShutdownExW` với `bForceAppsClosed = false`, không dùng `shutdown /s /t` (lệnh đó ép đóng).
- Mở lại WindyPill vẫn thấy lịch đang chờ; máy đã khởi động lại thì coi như hết.
- Có lệnh trong ô tìm kiếm.

## Cách đã cân nhắc

- Kính: giả kính (chọn) hoặc nhoè thật bằng API không chính thức (mép răng cưa, giật khi giãn).
- Tắt máy: API không ép đóng (chọn); lệnh `shutdown` (ép đóng, mất việc chưa lưu); WindyPill tự đếm (thoát app là mất lịch).

## Ràng buộc

- Không thêm timer lúc nghỉ, không mạng.
- Test tự động không bao giờ gọi hẹn tắt máy thật.

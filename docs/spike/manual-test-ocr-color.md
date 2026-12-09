# Thử tay: Lấy màu + Trích chữ

Chạy `target-1e\release\windypill.exe` (thư mục `ocr\` nằm cạnh exe). Hai ô mới ở cuối trang Tiện ích.

**Phím tắt:** `Win+Shift+T` (Trích chữ) và `Win+Shift+C` (Lấy màu) bắt bằng hook bàn phím vì Windows từ chối đăng ký. Thử ở điểm 15–16.

## Trích chữ

1. Bấm ô `Image to text` → dashboard và island biến mất hẳn (không đè lên chữ), màn hình đứng hình tối đi, con trỏ chữ thập; khoanh xong hoặc huỷ thì island hiện lại. `Lấy màu` cũng vậy. Nếu đang ẩn island (Alt+`) rồi dùng phím tắt thì xong island vẫn ẩn.
2. Kéo khung quanh đoạn chữ Việt trên web nền sáng → mở cửa sổ soạn chữ, đúng dấu, đúng dòng (xem `manual-test-editor-pill.md`).
3. Làm lại trên web hoặc app nền tối.
4. Khoanh chữ nằm trong một tấm ảnh.
5. Khoanh vùng trống → toast `Không thấy chữ`, không mở cửa sổ.
6. Mở lại ô: `Esc` huỷ; mở lại: chuột phải huỷ; mở lại: bấm không kéo (khung < 8 px) huỷ. Cả ba không đổi clipboard.
7. Tìm `trich chu` trong ô tìm rồi Enter → mở lớp khoanh vùng.

## Lấy màu

8. Bấm ô `Lấy màu` → bảng `Lịch sử màu` ghi `Chưa lấy màu nào`.
9. Bấm `Lấy màu` trong bảng → kính lúp, ô màu và mã HEX đi theo con trỏ; ra sát mép phải / dưới thì lật sang phía còn chỗ.
10. Phím mũi tên nhích từng pixel; bấm trái → toast hiện mã HEX; dán ra 6 chữ số, không `#`.
11. `Esc` và chuột phải huỷ, không thêm màu.
12. Mở lại bảng: màu mới ở đầu; bấm HEX / RGB / HSL → chữ không bị cắt, dán đúng định dạng.
13. Tìm `lay mau` → chạy lệnh `Lấy màu` thẳng.

## Khác

14. Màn hình phụ (nếu có): khoanh chữ và lấy màu ở đó đúng chỗ, kể cả khi màn phụ nằm bên trái hoặc khác tỉ lệ DPI.
15. Khi đang ở app khác (Notepad, trình duyệt): `Win+Shift+T` và `Win+Shift+C` mở đúng công cụ; nhấn `Esc` ngay (chưa bấm chuột) huỷ được; menu Start không bật; không có chữ `t` / `c` lọt vào app. Giữ phím lâu hoặc bấm lại khi lớp phủ đang mở thì không chồng lớp. Sau đó gõ `t`, `c`, `Shift+T` vẫn bình thường.
16. Bật PowerToys rồi mở lại WindyPill: phím tới WindyPill. Tắt rồi bật lại PowerToys khi WindyPill đang chạy: nếu PowerToys giành phím thì mở lại WindyPill. (Khi cửa sổ đang dùng chạy quyền admin, hai phím không tới WindyPill.)

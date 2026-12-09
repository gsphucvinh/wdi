# Cửa sổ soạn chữ + icon pill sang trái

Ngày 2026-12-05. Bill đã duyệt hành vi trong chat; mục đánh dấu *(tôi quyết)* là chỗ tôi điền thêm.

## Mục đích

- Chữ sinh ra từ Image to text và Text Transform phải xem lại, sửa và copy một phần được; không tự đè clipboard.
- Icon app thấy trên pill đóng nằm bên trái đồng hồ, để khi pill mở vẫn ở mép trái.

Không làm: lưu chữ ra đĩa, lịch sử văn bản, nhiều cửa sổ, định dạng chữ, đổi Lấy màu.

## 1. Cửa sổ soạn chữ

- Ô `Trích chữ` đổi tên `Image to text` (dòng phụ giữ `Chọn vùng` / `Thiếu bộ OCR`). Tìm `trich chu`, `ocr`, `image` đều ra *(tôi quyết: tên lệnh `Image to text · Trích chữ (OCR)`)*. Tiêu đề toast đổi theo.
- Đọc được chữ, hoặc chọn kiểu chữ trong Text Transform (ô hoặc lệnh tìm): dashboard thu lại, cửa sổ soạn chữ hiện giữa màn hình đang có con trỏ. **Clipboard giữ nguyên.**
- Tiêu đề cửa sổ: `Image to text` hoặc `Text Transform`. Text Transform hiện chữ clipboard đã đổi kiểu.
- Sửa tự do (gõ tiếng Việt qua bộ gõ bình thường); bôi đen + `Ctrl+C` copy phần đó dạng chữ thuần; `Ctrl+Z` / `Ctrl+Y` hoàn tác nhiều bước.
- Hàng dưới: `ABC`, `abc`, `Abc Abc`, `Abc.` (nhãn như dashboard) và `Copy tất cả`. Nút kiểu chữ áp cho đoạn bôi đen (giữ bôi đen), không bôi thì cho tất cả; hoàn tác được.
- `Copy tất cả` → toast `Đã copy vào clipboard` (clipboard bận: `Không copy được`), cửa sổ vẫn mở *(tôi quyết)*.
- `Esc` hoặc ✕: đóng, bỏ chữ.
- Chỉ một cửa sổ; kết quả mới thay nội dung và tiêu đề.
- *(tôi quyết)* Nền tối; luôn nằm trên (không bị lạc sau app khác khi taskbar đã ẩn), có trong Alt+Tab; đổi cỡ được, mặc định 560×360 DIP, không nhớ cỡ / vị trí; chuột phải có `Cắt`, `Copy`, `Dán`, `Chọn tất cả`.
- Không thấy chữ / lỗi OCR: chỉ toast như hiện tại. Clipboard không có chữ lúc đổi kiểu: toast `Clipboard không có chữ` *(tôi quyết)*.
- *(tôi quyết)* Ô Text Transform bỏ trạng thái `Đã xong` vì dashboard đã thu và cửa sổ là phản hồi.

## 2. Icon trên pill đóng

- Pill đóng: `[icon app có thông báo (≤ 3) | đồng hồ | đếm ngược]`. Nội dung không đổi, chỉ đổi bên.
- Lề trái của icon bằng lề trái cụm app khi mở (18 DIP), bước icon bằng nhau: khi pill giãn, icon đi theo mép trái, mờ dần vào đúng icon của cụm.
- Cụm app khi mở: app có thông báo đứng đầu, cùng thứ tự với pill đóng; app còn lại giữ thứ tự cũ.
- Khi mở rộng / bảng / dashboard, đồng hồ đứng đúng tâm pill, không phụ thuộc số icon hai bên; trượt êm từ chỗ của pill đóng; đếm ngược nằm ngay phải đồng hồ (Bill chọn 2026-12-07).

## Cách làm đã cân nhắc

| Cách | Được | Mất |
|---|---|---|
| **Cửa sổ Windows riêng + RichEdit (`msftedit.dll`) — chọn** | IME, bôi đen, hoàn tác nhiều bước có sẵn; RAM chỉ khi dùng | Giao diện đơn giản hơn island |
| Ô soạn nhiều dòng trong island | Đồng bộ giao diện | Phải tự viết trình soạn thảo |
| Mở Notepad bằng file tạm | Ít code | Ghi nội dung ra đĩa — loại |

## Ràng buộc

0 request mạng; lúc nghỉ 0 timer; không ghi / log nội dung chữ; `msftedit.dll` chỉ nạp khi mở cửa sổ lần đầu; đóng cửa sổ thì trả working set.

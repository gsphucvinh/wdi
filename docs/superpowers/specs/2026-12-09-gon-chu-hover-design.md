# Chữ gọn và gợi ý khi rê chuột

Trạng thái: **Bill đã duyệt, đã làm xong 2026-12-09** (chữ gợi ý đang dùng: `crates/core/src/panel/tips.rs`). Tên tiếng Anh giữ nguyên.

## Nguyên tắc

1. Trên màn hình chỉ có tên, trạng thái và nút. Không có câu hướng dẫn.
2. Điều hiển nhiên thì xoá. Điều người dùng cần biết mà không đoán được thì vào gợi ý khi rê.
3. Dòng phụ của ô chỉ hiện khi có trạng thái thật: `Đã tắt`, `Còn 12:30`, `Tắt lúc 23:30`.
4. Chữ về hậu quả luôn hiện, không giấu vào hover: hẹn tắt máy, đang ghi, đang quay, xoá, bỏ thay đổi.

## Gợi ý hoạt động thế nào

- Rê yên 0,5 giây trên tiêu đề, ô hoặc nút chỉ có icon thì hiện một dòng nhỏ, cùng kiểu với nhãn của hàng icon dưới cùng.
- Hiện phía trên mục đang rê; thiếu chỗ thì xuống dưới; luôn nằm trọn trong bảng.
- Mất ngay khi rời chuột, bấm, kéo, cuộn, lật trang hoặc đóng bảng. Không nhận chuột, không làm bảng đổi cỡ.
- Một câu, tối đa khoảng 60 ký tự, không lặp lại tên. Mục không có gì đáng nói thì không có gợi ý, và không có dấu `?` hay `i` nào cạnh tiêu đề.
- Lúc nghỉ không có timer nào chạy.
- Ô không có dòng phụ thì icon và tên nằm giữa ô. Khi bật tool, trạng thái hiện ra và tên nhích lên.

## Ô Tiện ích

Bỏ dòng phụ ở mọi ô dưới đây khi không có trạng thái.

| Ô | Đang hiện | Gợi ý khi rê |
|---|---|---|
| Hẹn giờ | Chạm để đặt 25 phút | Bấm để đếm 25 phút, bấm lại để huỷ |
| Giữ máy thức | Chạm để giữ thức | Máy và màn hình không tự tắt |
| Text Transform | Clipboard | Đổi HOA/thường cho chữ vừa copy |
| Chụp màn hình | Chọn vùng | không |
| Image to text | Chọn vùng | Khoanh vùng để lấy chữ · Win+Shift+T |
| Lấy màu | Chọn trên màn hình | Copy mã HEX của một điểm · Win+Shift+C |
| Thước đo | Đo pixel | Đo pixel trên màn hình · Win+Shift+M |
| Tải xuống | File mới nhất | không |
| Claude | Token, hạn mức | Token và hạn mức Claude Code |
| Dấu trang | Web, thư mục | Mở nhanh web, thư mục, file |
| Bấm giờ | Đếm thời gian | không |
| Ghi âm | Thu từ micro | không |
| Chỉnh ảnh | Cắt, đổi cỡ | Cắt, xoay, đổi cỡ; ảnh gốc giữ nguyên |
| Quay màn hình | Lưu MP4 | Quay màn hình chính, không có tiếng |
| Clipboard | Đã copy gần đây | Các đoạn chữ trong Win+V |
| Hẹn tắt máy | Chạm để chọn giờ | Khi đã hẹn, bấm ô để huỷ |

Khi đang bật: `Đang giữ thức` thành `Bật`. Text Transform khi clipboard không có chữ: `Không có chữ` (hiện ghi `Clipboard trống` cả khi đang có ảnh).

## Các bảng

| Chỗ | Đang hiện | Còn lại | Gợi ý khi rê |
|---|---|---|---|
| Ô tìm | Tìm app, cài đặt, file hoặc web… | Tìm app, file, web | không |
| AI, đầu trang | Claude Code · đọc lúc 10:05 | Claude Code · 10:05 | Đọc từ log trên máy, không gửi đi đâu |
| AI, nút | Chỉnh theo số thật | Hiệu chỉnh | Nhập % thật để số ước tính sát hơn |
| AI, chưa có số | Chưa có %: bấm nút bên dưới | Chưa có % | không (nút nằm ngay dưới) |
| AI, hiệu chỉnh | hai dòng hướng dẫn | bỏ | Trên tiêu đề: Lấy hai số % ở mục Usage của Claude |
| AI, ô nhập | Ví dụ: 16 54 | % 5 giờ và % tuần, ví dụ 16 54 | Gõ "- 54" nếu chỉ chỉnh tuần |
| AI, dự án | Theo dự án · bấm để xem context | Theo dự án | Bấm dự án để xem file nạp đầu phiên |
| AI, context | Có file dài hơn 200 dòng, nên rút gọn. | Có file trên 200 dòng | File dài tốn token ở mọi phiên |
| Pin | Gói nguồn: … — đổi chế độ trong Settings | Gói nguồn: … | Chỉ đổi được chế độ ở gói Balanced |
| Dấu trang trống | Copy link hoặc đường dẫn rồi bấm Thêm. | Chưa có dấu trang | Trên nút Thêm: Copy link hoặc đường dẫn trước |
| Clipboard tắt | Lịch sử clipboard của Windows đang tắt. | Lịch sử đang tắt | không (có sẵn link bật) |
| Thông báo bị chặn | Windows không cho đọc thông báo. Bật ở Settings › … | Windows đang chặn thông báo | không; thêm link "Bật trong Cài đặt" |
| Nhóm trống | Kéo tiện ích vào khối nhóm. | Nhóm trống | Kéo một ô thả lên nhóm để thêm |
| Đổi tên nhóm | Tên nhóm (Enter để lưu) | Tên nhóm | Enter để lưu |
| Ghi âm, quay | Bắt đầu ghi / Bắt đầu quay | Bắt đầu | không |
| Ghi âm, quay | Vừa lưu · bấm để nghe / xem | Vừa lưu | không |
| Chỉnh ảnh, tiêu đề | Đã tạo n ảnh cạnh file gốc. | Đã tạo n ảnh | Luôn tạo file mới, ảnh gốc giữ nguyên |
| Chỉnh ảnh trống | Clipboard chưa có ảnh. | Chưa copy ảnh | không |
| Hẹn giờ | Huỷ hẹn giờ | Huỷ | không |
| Hẹn tắt máy, tiêu đề | (chưa nói ở đâu) | giữ tên | Vẫn tắt dù đã thoát WindyPill |
| Tuỳ chỉnh | Hiện footer | Thanh dưới | Cài đặt, app nền, nguồn, bàn phím, Start |
| Tuỳ chỉnh | Hiện ngày cạnh giờ | Hiện ngày | không |
| Tuỳ chỉnh | Thứ tự trang (sau trang App) | Thứ tự trang | Trang App luôn đứng đầu |
| Tuỳ chỉnh, phím tắt | một dòng dài, đang bị cắt hơn nửa | ba hàng: Mở · Alt+Space / Tiện ích · Alt+Shift+Space / Ẩn, hiện · Alt+` | không |
| Menu pill | Cài đặt WindyPill (sắp có) | bỏ tới khi có trang thật | không |

Nút chỉ có icon cần tên khi rê: sáu thanh trượt ở Tuỳ chỉnh (Độ mờ, Độ sáng, Chiều rộng, Chiều cao, Độ dày vạch, Chiều rộng vạch) và ba nút nhạc (Bài trước, Phát/Dừng, Bài sau).

## Toast và báo lỗi

- Mọi lần copy dùng một câu: `Đã copy`. Lấy màu và Thước đo: `Đã copy 1a2b3c`, `Đã copy 120 × 40` (hiện chỉ hiện con số).
- Bị ngắt giữa chừng: `Bị ngắt, đã lưu phần ghi được`.
- Mã lỗi `0x…` chỉ ghi log, không hiện cho người dùng.

## Từ dùng thống nhất

| Ý | Dùng | Không dùng |
|---|---|---|
| thao tác chuột | Bấm | Chạm, Nhấn |
| về màn trước | Quay lại | Dashboard |
| cài đặt Windows | Cài đặt | Settings |
| bật / tắt | Bật / Tắt | Đang giữ thức |
| nhóm ô | Nhóm | khối nhóm |
| chế độ nguồn | Hiệu suất | Hiệu năng cao |

Một dòng thì không có dấu chấm cuối. `…` chỉ cho việc đang chạy hoặc nút mở hộp thoại. Không dùng `—`.

Tên lệnh trong ô tìm bỏ phần trong ngoặc như `(OCR)`, `(Pomodoro)`, nhưng gõ `ocr`, `trich chu`, `ruler` vẫn phải ra.

## Bill quyết

1. Tên tiếng Anh: giữ `Image to text`, `Text Transform`, `Audio out`, `Audio in`, hay đổi thành `Trích chữ`, `Đổi kiểu chữ`, `Loa`, `Micro vào`? Đề xuất: đổi, để cả app một ngôn ngữ. Chưa có trả lời thì giữ nguyên.
2. Tuỳ chỉnh: bỏ nút `Áp dụng`, kéo xong là lưu, giữ `Hoàn tác`. Đề xuất: có, vì nút đang nằm khuất dưới mép bảng và rời chuột là mất thay đổi.

## Kỹ thuật

- Chữ gợi ý ở file mới `crates/core/src/panel/tips.rs`, tra theo bảng và tiêu đề hoặc `WidgetId`; `Row` và `Tile` không đổi.
- `PanelLayout` thêm danh sách vùng gợi ý riêng, không đụng vùng bấm và kéo.
- `island.rs`: timer một lần id 10, thêm vào bộ lọc `WM_TIMER`. Nhớ theo nội dung chữ, vì tool đang chạy dựng lại hàng mỗi giây.
- Vẽ ở `panel_draw.rs` sau lớp cắt của trang, dùng lại kiểu nhãn hàng dưới cùng.
- Thêm trường từ khoá cho lệnh tìm trước khi bỏ phần trong ngoặc.

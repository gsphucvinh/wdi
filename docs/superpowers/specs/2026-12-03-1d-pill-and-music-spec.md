# 1d — App trên pill, định dạng giờ, đếm ngược Hẹn giờ, trang Nhạc (hành vi để Bill duyệt)

Chưa build gì. Bill duyệt (hoặc sửa) từng mục; mục nào còn câu hỏi thì ghi cuối mục.

## 1. Cụm trái của pill = icon mọi app đang mở
- Pill dãn và dashboard: bên trái hiện icon của **mọi app đang mở** (mỗi app một icon, không cần có thông báo). Bỏ thứ/ngày khỏi cụm trái.
- App có thông báo: icon có chấm đỏ kèm số (`9+` nếu hơn 9).
- Bấm icon: xoá thông báo của app đó rồi chuyển tới cửa sổ của app (đưa lên trước, hồi phục nếu đang thu nhỏ).
- Pill nhỏ lúc nghỉ (128×26) không đổi: chỉ có đồng hồ.
- Khi chật chỗ: hiện tối đa icon vừa bề rộng pill; app dư cuộn ngang (xem phần xung đột).

## 2. Settings: định dạng giờ
- Một lựa chọn: **chỉ giờ** (`14:05`) hoặc **giờ kèm ngày** (`T5 03/12 · 14:05`).
- Áp dụng cho đồng hồ trên pill và ô Đồng hồ. Mặc định: chỉ giờ.

## 3. Hẹn giờ: đếm ngược trên ô và trên pill
- Đang chạy: ô Hẹn giờ hiện `mm:ss` còn lại; pill (nghỉ và dãn) hiện biểu tượng đồng hồ cát + `mm:ss` cạnh đồng hồ (live activity).
- Bấm phần đếm ngược trên pill: mở dashboard trang Tiện ích. Hết giờ: 3 tiếng bíp + toast (đã có), phần đếm ngược biến mất.
- Chỉ có timer 1 giây khi đang đếm ngược; không chạy thì 0 timer.

## 4. Trang Nhạc (trang riêng)
- Nội dung: ảnh bìa (không có thì icon nốt nhạc), tên bài, tên nghệ sĩ nếu có, nút Trước / Phát-Dừng / Sau (SMTC).
- Không có phiên nhạc: hiện "Không có nhạc đang phát".
- Vị trí: sau trang Tiện ích, trước trang Thông báo (thứ tự: Tìm → Tiện ích → Nhạc → Thông báo); lật vòng tròn như cũ.
- Ô Nhạc ở trang Tiện ích giữ nguyên (tên bài + bấm để phát/dừng); bấm giữ hoặc bấm vào tên bài nhảy sang trang Nhạc.

## Bill đã chốt (2026-12-03)
- Icon app dư: **cuộn ngang** (không gom `+n`).
- Đếm ngược **hiện cả khi pill nghỉ** (pill nghỉ rộng thêm khi có đếm ngược).
- Thứ tự trang Tìm → Tiện ích → Nhạc → Thông báo ổn, nhưng **người dùng đổi được thứ tự trang**.
- Dashboard đang mở: **phím mũi tên chuyển trang**.

## Đề xuất xử lý xung đột thao tác (chờ Bill duyệt)
**Cuộn ngang icon (mục 1)**
- Con lăn trên cụm icon = cuộn ngang icon; con lăn ở chỗ khác = lật trang. Hết icon để cuộn thì con lăn không lật trang (tránh nhảy trang bất ngờ).
- Cụm icon mờ dần ở hai mép khi còn icon bị che; bấm = chuyển app, không kéo-thả icon.
- Cuộn ngang chỉ có khi pill dãn/dashboard; pill nghỉ chỉ có đồng hồ + đếm ngược.
**Phím mũi tên (dashboard mở)**
- Trái/Phải: lật trang, trừ khi ô tìm đang có chữ (khi đó di con trỏ trong ô).
- Lên/Xuống: trang Tìm có kết quả → di lựa chọn kết quả; trang Thông báo → cuộn danh sách; trang Tiện ích và Nhạc → lật trang (Lên = trước, Xuống = sau).
- Không dùng phím mũi tên khi một ô nhập (mật khẩu Wi-Fi) đang giữ phím.
**Thứ tự trang (Settings)**
- Mục "Thứ tự trang" trong Settings: danh sách 3 trang Tiện ích, Nhạc, Thông báo với nút Lên/Xuống; trang Tìm luôn đứng đầu (Alt+Space luôn mở vào ô tìm). Lưu kèm cấu hình; mặc định như trên.

## Còn cần Bill trả lời
1. Duyệt các đề xuất xung đột ở trên (đặc biệt: Lên/Xuống lật trang ở Tiện ích/Nhạc, và Tìm luôn đứng đầu)?

Chưa quyết (chặn spec sau, không nằm ở đây): thời tiết, thứ tự ưu tiên khi pill chật (app + đếm ngược + thời tiết), lưới 2×1/2×2 và kéo-thả.
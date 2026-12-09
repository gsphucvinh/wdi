# Kệ file và Tải media — hành vi (chờ Bill duyệt)

Hai ô mới trong Tiện ích, mỗi ô 1×1, mức mặc định Ẩn. Chữ trên màn hình chỉ là tên, trạng thái, nút; giải thích vào gợi ý khi rê.

## 1. Kệ file

**Mục đích:** giữ tạm file để kéo sang app khác sau.

- Kéo file từ Explorer thả lên pill hoặc ô "Kệ file": file vào kệ. Chỉ lưu đường dẫn, không sao chép file, không ghi ra đĩa (kệ nằm trong RAM, thoát app là sạch).
- Bấm ô mở bảng: danh sách tối đa 12 file (icon + tên, mới nhất ở trên). Đầy thì file cũ nhất bị đẩy ra.
- Kéo một dòng ra khỏi bảng thả vào app khác: file được thả như kéo từ Explorer; thả xong dòng vẫn còn (kéo lại được).
- Bấm dòng = mở file. Chuột phải dòng = "Hiện trong thư mục", "Bỏ khỏi kệ". Nút "Xoá hết" ở cuối bảng.
- File đã bị xoá hoặc đổi tên ngoài app: dòng mờ đi, kéo và mở không được, tự biến mất khi mở bảng lần sau.
- Ô hiện số file đang giữ ở góc khi > 0. Không có chữ nào nói về chuyện "chưa có file" ngoài dòng trống "Kéo file vào đây".
- Không timer khi nghỉ: kiểm file còn tồn tại chỉ lúc mở bảng.

## 2. Tải media

**Mục đích:** tải video/âm thanh từ link bằng yt-dlp, chỉ khi người dùng bấm.

- yt-dlp không đóng gói sẵn. App tìm `yt-dlp.exe` cạnh exe (`tools\yt-dlp.exe`); chưa có thì bảng hiện nút "Chọn yt-dlp.exe…" và chữ chỉ đường dẫn cần đặt. App không tự tải gì về (0 request mạng ngoài lúc yt-dlp chạy theo lệnh).
- Bấm ô mở bảng: một ô gõ link (tự điền nếu clipboard đang là URL http/https), hai nút "Video" và "Âm thanh" (mp3 qua yt-dlp, cần ffmpeg nếu có; không có thì giữ m4a).
- Bấm nút: chạy yt-dlp ở tiến trình con, lưu vào `Downloads\WindyPill`. Bảng đóng được, tải vẫn chạy.
- Pill hiện chip tải xuống kèm % (cập nhật theo dòng tiến độ yt-dlp xuất ra, không timer). Bấm chip mở bảng; nút "Dừng" kết thúc tiến trình con.
- Xong: pill báo "Đã tải" 4 giây, bấm = hiện file trong thư mục. Lỗi: chữ ngắn "Tải lỗi" + gợi ý rê; chi tiết yt-dlp chỉ vào log.
- Chỉ một lượt tải cùng lúc. Danh sách phát: chỉ tải 1 video (`--no-playlist`).
- Thoát app khi đang tải: hỏi lại như "Thoát" hiện có; đồng ý thì dừng tiến trình con.
- Chỉ dùng cho nội dung bạn có quyền tải (dòng này nằm trong gợi ý của ô).

## Chưa làm trong đợt này

Cập nhật yt-dlp tự động, chọn chất lượng/định dạng chi tiết, tải nhiều link cùng lúc, lưu kệ qua lần khởi động.

## Đã duyệt (Bill, 2026-12-10)

Kệ trong RAM, yt-dlp tự đặt tay, làm cả hai một đợt build.

## Khác chút so với bản viết trên khi làm

- Chuột phải dòng kệ mở thư mục chứa file ngay (không có menu hai mục); "Bỏ" là nút cuối dòng.
- Thay nút "Chọn yt-dlp.exe…" bằng "Mở thư mục tools" (thư mục `tools\` cạnh exe, tự tạo).
- Tải xong hoặc lỗi báo bằng toast của app (như ghi âm), không báo trên pill; chip % trên pill chỉ hiện lúc đang tải.
- Thoát app khi đang tải: dừng yt-dlp luôn, dùng hộp hỏi "Thoát" sẵn có (không thêm hộp mới).
- Âm thanh lấy luồng m4a có sẵn, không cần ffmpeg (không có mp3).
- Số file trên ô Kệ file cập nhật khi mở lại dashboard, không đổi trực tiếp lúc dashboard đang mở.

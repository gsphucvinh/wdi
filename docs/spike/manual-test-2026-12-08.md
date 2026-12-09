# Thử tay đợt tối 2026-12-08

Bản chạy: `target-1e\release\windypill.exe` (build 20:36, 627 test xanh). Đã mở thử nửa phút: nghỉ CPU 0,01%, bộ nhớ riêng 20 MB (explorer 74 MB), thoát sạch. Giao diện của các mục dưới đây **chưa ai nhìn bằng mắt**.

Các ô mới (Thước đo, Tải xuống, Claude, Dấu trang, Bấm giờ, Ghi âm, Đổi cỡ ảnh, Quay màn hình, Clipboard) nằm cuối trang Tiện ích.

## 16 điểm

1. **Ghi âm**: ô Ghi âm → Bắt đầu ghi → nói vài câu → Dừng và lưu. File ở `Documents\Ghi âm WindyPill`, bấm dòng "Vừa lưu" nghe được, đúng giọng, đúng độ dài. (Tôi chưa hề thử với micro thật.)
2. **Ghi âm, chỉ báo**: đang ghi thì pill hiện `●mm:ss` kể cả khi đóng bảng và khi bật Tự động ẩn. Thoát WindyPill giữa lúc ghi, file vẫn nghe được.
3. **Máy tính và địa chỉ web**: Alt+Space, gõ `12*45`, `200+10%`, `1,5*2` → dòng "= …" đứng đầu, Enter thì copy; gõ `github.com` → có dòng "Mở github.com".
4. **Đổi cỡ ảnh**: trong Explorer chọn vài ảnh (có ảnh chụp dọc từ điện thoại) → Ctrl+C → ô Đổi cỡ ảnh → chọn cỡ. Bản mới "tên (nho).jpg" nằm cạnh ảnh gốc, ảnh dọc vẫn dọc, ảnh gốc còn nguyên.
5. **Dấu trang**: copy một link rồi ô Dấu trang → Thêm từ clipboard (thử cả đường dẫn thư mục); bấm mở được; Xoá phải bấm hai lần; Alt+Space gõ tên dấu trang → nhóm "Dấu trang", Enter mở.
6. **Clipboard**: copy vài đoạn chữ → ô Clipboard → các đoạn mới nhất hiện đúng (giống Win+V) → bấm một đoạn → Ctrl+V dán đúng cả đoạn.
7. **Bấm giờ**: Bắt đầu, Vòng, Tạm dừng, Đặt lại; đóng bảng thì số chạy tiếp trên pill, không nhảy cóc. Đặt thêm Hẹn giờ: pill ưu tiên hẹn giờ.
8. **Claude, token**: ô Claude hiện token hôm nay, 7 ngày, theo dự án; con số có hợp lý không.
9. **Claude, context**: bấm một dự án → danh sách CLAUDE.md / MEMORY.md kèm token ước tính; bảng không tự đóng; bấm file mở được; "Về bảng token" quay lại.
10. **Thước đo** (Win+Shift+M hoặc ô): rê thấy hai đường dò tới mép, lăn đổi độ nhạy, bấm hoặc kéo → copy số `W x H`; Esc / chuột phải huỷ.
11. **Lịch và Tải xuống**: ô Đồng hồ mở lịch tháng, lật tháng, bấm tên tháng về hôm nay; ô Tải xuống hiện 8 file mới nhất, bấm mở, nút "Hiện" chọn file trong Explorer.
12. (Bỏ) Đổi tên file: đã gỡ theo feedback 2026-12-09.
13. **Âm lượng từng app**: mở bảng Âm lượng khi đang phát nhạc → mục "Theo app", kéo và tắt tiếng đúng app.
14. **Ảnh bìa và ↑/↓**: trang Nhạc hiện ảnh bìa đúng bài, đổi bài thì đổi ảnh; ở trang Thông báo, danh sách app, danh sách thiết bị phím ↑/↓ cuộn.
15. **Quay màn hình**: ô Quay màn hình → Bắt đầu quay (bảng tự đóng) → làm vài thao tác khoảng 20 giây → mở lại ô, Dừng và lưu. Video ở `Videos\Quay màn hình WindyPill`: chữ đọc được, con trỏ đúng chỗ, tốc độ như thật; trong lúc quay máy không giật, con trỏ không nhấp nháy.
16. **Bảng ngắn** (Bấm giờ, Ghi âm, Lịch): mở từ ô ở cuối lưới, bảng có tự đóng trước khi bạn kịp đưa chuột vào không?

## Tôi tự quyết khi bạn vắng, bạn duyệt hay đổi

- Ô Đồng hồ mở lịch thay vì mở Cài đặt ngày giờ (trong lịch có link tới Cài đặt). Không có âm lịch.
- Win+Shift+M chiếm phím "khôi phục cửa sổ đã thu nhỏ" của Windows (giống PowerToys).
- Mười ô mới đều ghim sẵn lên trang Tiện ích.
- Quay màn hình: chỉ màn hình chính, không có tiếng (muốn lời thì bật Ghi âm cùng lúc), 20 khung/giây, tự dừng sau 2 giờ; chưa có chọn vùng.
- Clipboard: chỉ đọc lịch sử Win+V có sẵn của Windows khi mở bảng (8 đoạn chữ gần nhất, bỏ ảnh và file); WindyPill không tự theo dõi hay lưu. Mật khẩu đã copy cũng hiện nếu Win+V đang giữ nó.
- Đổi cỡ ảnh: ba cỡ như PowerToys (854×480, 1366×768, 1920×1080), không phóng to; ảnh ra là JPG hoặc PNG, không giữ metadata (ngày chụp, vị trí).
- Ghi âm: AAC 96 kbps mono, tự dừng sau 4 giờ; app toàn màn hình thì pill vẫn thu về vạch như thường (không thấy chỉ báo).
- Dấu trang: tối đa 8, chỉ nhận link http(s) và đường dẫn; lưu ở `%APPDATA%\WindyPill\bookmarks.txt`.
- Claude: số lớn = vào + ra + ghi cache; đọc cache để riêng. Token context ước tính 4 ký tự một token, tiếng Việt thực tế có thể cao hơn.
- `%` trong máy tính kiểu máy cầm tay (`200+10%` = 220).

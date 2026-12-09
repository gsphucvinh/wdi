# Thử tay: Kệ file và Tải media

Bản build: `target-1f\release\windypill.exe` (thoát bản đang chạy trước; thư mục `ocr\` đã chép sẵn). Spec: `docs/superpowers/specs/2026-12-10-ke-file-tai-media-design.md`.

## Kệ file
1. Trang Tiện ích có hai ô mới ở cuối: "Kệ file", "Tải media".
2. Kéo một file từ Explorer thả lên pill: hiện toast "Đã thêm 1 file"; ô Kệ file ghi "1 file" (mở lại dashboard để thấy).
3. Mở Kệ file: thấy tên file. Kéo dòng đó ra Explorer, trình duyệt hoặc app chat: file được thả; dòng vẫn còn trong kệ.
4. Kéo dòng từ kệ thả lại lên island: không bị thêm lần hai.
5. Bấm dòng mở file; chuột phải dòng mở thư mục chứa file; "Bỏ" bỏ một dòng; "Xoá hết" làm trống kệ.
6. Đổi tên một file ngoài Explorer rồi mở lại kệ: dòng mờ, ghi "Đã mất", không kéo được; mở kệ lần nữa thì dòng biến mất.
7. Thả hơn 12 file: kệ chỉ giữ 12, file cũ nhất rơi ra.
8. Thoát app và mở lại: kệ trống (chỉ nằm trong RAM).

## Tải media
9. Chưa có yt-dlp: bảng ghi "Thiếu yt-dlp.exe"; "Mở thư mục tools" mở `target-1f\release\tools`.
10. Đặt `yt-dlp.exe` vào đó. Copy một link video rồi mở ô: link tự điền. Link không phải http(s) thì hai nút xám.
11. Bấm "Video": trên pill hiện chip xanh dương có số %; đóng bảng, chip vẫn chạy; bấm chip mở lại bảng; "Dừng" kết thúc ngay.
12. "Âm thanh": ra file m4a trong `Downloads\WindyPill`; xong có toast "Đã tải", bảng có "Hiện trong thư mục".
13. Link lỗi hoặc mất mạng: toast và bảng ghi "Tải lỗi".
14. Gõ link bằng tay rồi Enter = tải Video; Esc khi ô trống đóng bảng.
15. Thoát app khi đang tải: không còn tiến trình `yt-dlp.exe` trong Task Manager.

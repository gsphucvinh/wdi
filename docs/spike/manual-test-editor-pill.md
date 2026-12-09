# Thử tay: cửa sổ soạn chữ + icon pill

Chạy `target-1e\release\windypill.exe`.

## Cửa sổ soạn chữ

1. Ô ghi `Image to text`; tìm `trich chu`, `ocr`, `image` đều ra lệnh.
2. Chép sẵn một chữ bất kỳ, rồi khoanh đoạn chữ Việt → cửa sổ tối `Image to text` hiện giữa màn hình, chữ đúng dòng; dán vào Notepad vẫn ra chữ chép sẵn (clipboard giữ nguyên).
3. Bôi đen một phần, `Ctrl+C`, dán vào Notepad và Word → đúng phần đó, chữ thuần (không mang màu nền tối).
4. Gõ thêm tiếng Việt bằng bộ gõ đang dùng; `Ctrl+Z` vài lần, `Ctrl+Y`.
5. Bôi đen rồi bấm `ABC` → chỉ đoạn đó đổi, vẫn bôi đen. Không bôi, bấm `Abc.` → cả bài. `Ctrl+Z` một lần là về.
6. `Copy tất cả` → toast, cửa sổ vẫn mở; dán đủ các dòng.
7. Chuột phải: `Cắt`, `Copy`, `Dán`, `Chọn tất cả`; dán chữ chép từ web không mang định dạng.
8. `Esc` đóng; mở lại, ✕ đóng. Lúc đang mở mà khoanh tiếp: nội dung thay mới, không có cửa sổ thứ hai.
9. `Win+Shift+T`, khoanh xong bấm ngay sang app khác → cửa sổ vẫn hiện nổi lên.
10. Chép một câu, ô `Text Transform` → chọn kiểu: dashboard thu, cửa sổ `Text Transform` chứa chữ đã đổi, clipboard giữ nguyên. Thử cả lệnh tìm `viet hoa`. Chép một tấm ảnh rồi chạy lệnh đó → báo clipboard không có chữ.
11. Đổi cỡ cửa sổ, kéo sang màn phụ (nếu có, khác tỉ lệ): nút và chữ vẫn gọn.
12. Thoát WindyPill khi cửa sổ đang mở: thoát sạch, taskbar trở lại như thường.

## Icon trên pill

13. Có app báo thông báo: pill đóng là `icon | giờ`, tối đa 3 icon; bấm icon chuyển tới app.
14. Rê / mở pill: icon đi ra mép trái, nằm đầu cụm app, cùng thứ tự; đồng hồ trượt êm về đúng giữa pill và đứng yên khi mở thêm / tắt bớt app (thử 1 app và nhiều app, cả dashboard, lúc đang đếm ngược); thu lại cũng êm.
15. Đặt hẹn giờ khi đang có thông báo: `icon | giờ | đếm ngược` không đè nhau (thử cả giờ kèm ngày).
16. Không có thông báo: pill đóng như cũ.

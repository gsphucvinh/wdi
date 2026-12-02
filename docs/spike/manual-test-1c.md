# Thử tay giai đoạn 1c (nhánh `feat/1c-modules`)

Exe: `target-1c\release\windypill.exe` (thoát bản đang chạy bằng event `Local\WindyPill.Quit` trước khi chạy).
Muốn thử nhạc mà không mở app nhạc: đặt `WINDYPILL_FAKE_MEDIA=1` trước khi chạy exe.

## Xếp hạng tìm theo app hay mở
1. Alt+Space, gõ `ch`, chọn một app không đứng đầu (Enter) vài lần. Mở lại, gõ `ch`: app đó phải lên đầu nhóm App.
2. Hạng khớp tốt hơn vẫn thắng: app dùng nhiều nhưng chỉ khớp chữ phụ không vượt app khớp đầu tên.
3. File lưu: `%LOCALAPPDATA%\WindyPill\usage.txt` (dòng `số lần<TAB>khoá`). Xoá file = về mặc định.

## Nhạc đang phát (trang 2 Điều khiển nhanh, ô "Nhạc")
4. Mở Spotify/YouTube trong trình duyệt, phát nhạc, mở dashboard, vuốt sang trang 2: ô Nhạc hiện "Tên bài · Nghệ sĩ".
5. Bấm ô Nhạc: nhạc dừng/phát, dashboard giữ nguyên; ô không đổi chữ bài.
6. Gõ `bai sau` (hoặc `nhac`) trong ô tìm → "Nhạc: Bài sau" → Enter: chuyển bài, dashboard đóng. Thử "Nhạc: Dừng/Phát", "Bài trước".
7. Không có app nhạc: ô ghi "Không có nhạc", bấm không làm gì.
8. Tắt app nhạc khi dashboard đang mở: ô giữ chữ cũ tới lần mở sau (chưa cập nhật trực tiếp, đã biết).

## Hẹn giờ (ô "Hẹn giờ")
9. Bấm ô: đặt 25 phút, ô ghi "Đã đặt 25 phút"; mở lại dashboard thì ghi "Xong lúc hh:mm" đúng giờ. Bấm lần nữa: huỷ, về "Chạm để đặt 25 phút".
10. Gõ `hen gio 1` → có "Hẹn giờ 10 phút", "Hẹn giờ 1 giờ" (và "Hẹn giờ 5/25"); chọn 5 phút rồi đợi: hết giờ có 3 tiếng bíp.
11. `spike.log` có `user_timer_set` / `user_timer_done` / `user_timer_cancelled`.
12. CPU nghỉ khi không có hẹn giờ vẫn 0 timer (không thêm timer lúc nghỉ).

## Chung
13. Trang 2 giờ có 8-9 ô (2 hàng; Micro chỉ khi máy có micro): Wi-Fi, Bluetooth, Âm lượng, Pin, Đồng hồ, Nhạc, Hẹn giờ, Micro, Giữ máy thức; chuột phải ô Nhạc/Hẹn giờ có Bỏ ghim/Dời; ô `+` đưa lại.

## Micro (ô "Micro")
14. Bấm ô Micro: đổi "Đang bật" <-> "Đã tắt", dashboard giữ nguyên; mở Settings > Âm thanh > Đầu vào thấy micro mặc định tắt/bật theo. Gõ mic -> "Tắt micro"/"Bật micro" -> Enter. Máy không có micro: không có ô.
15. Toast hết giờ: đặt hẹn giờ 5 phút, hết giờ phải có toast "Hẹn giờ - Đã hết giờ" (nếu không: spike.log dòng toast_failed).

## Giữ máy thức
16. Bấm ô "Giữ máy thức": ghi "Đang giữ thức", dashboard giữ nguyên. Chạy `powercfg /requests` (admin) thấy WindyPill giữ SYSTEM và DISPLAY; bấm lại là hết. Gõ `giu may` -> "Giữ máy thức"/"Tắt giữ máy thức". Thoát WindyPill thì tự hết giữ.


## Ghim cửa sổ + Chữ thuần (build `target-1d`, spec `docs/superpowers/specs/2026-12-03-next-modules-spec.md`)
17. Mở Notepad, bấm vào nó, rồi Alt+Space: ô "Ghim cửa sổ" ghi "Chạm để ghim: Notepad". Bấm ô: ghi "Đã ghim: Notepad"; đóng dashboard, mở cửa sổ khác chồng lên: Notepad vẫn nằm trên. Bấm lại để bỏ ghim. Gõ `ghim` -> "Ghim cửa sổ lên trên"/"Bỏ ghim cửa sổ" -> Enter cũng chạy.
18. Cửa sổ chạy quyền admin: bấm ghim không có tác dụng (spike.log dòng `pin_failed`; ô chưa báo "Không ghim được", sẽ làm nếu Bill muốn). Không có cửa sổ app nào (chỉ desktop): ô ghi "Không có cửa sổ".
19. Chép chữ có định dạng (bôi đậm/link từ web hoặc Word), mở dashboard: ô "Chữ thuần" ghi "Chạm để bỏ định dạng"; bấm: ghi "Đã chuyển"; dán vào Word: chỉ còn chữ thường. Gõ `dan chu` -> "Dán chữ thuần" -> Enter cũng chạy và đóng dashboard.
20. Chép một ảnh rồi mở dashboard: ô "Chữ thuần" ghi "Không có chữ", bấm không làm gì, ảnh vẫn dán được. Trang 2 giờ 11 ô (3 hàng), không tràn khung nhìn.
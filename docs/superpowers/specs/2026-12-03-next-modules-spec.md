# Module kế sau 1c — đoạn hành vi chờ Bill duyệt

Trạng thái: **chưa duyệt, chưa build.** Cùng mẫu với Micro/Giữ máy thức: một ô lõi ở trang 2 + lệnh tìm, không panel riêng, không đụng pill, 0 timer, 0 mạng, trạng thái không ghi đĩa.
Chọn hai module này vì cả hai ở Giai đoạn 3 trong Overall Plan, cần một API Win32 duy nhất, không cần UI mới.

## A. Ghim cửa sổ lên trên (Always on top)

- Ô mới "Ghim cửa sổ" (ô lõi thứ 10, cuối trang 2). Dòng phụ: `Chưa ghim` / `Đã ghim: <tên app>` / `Không ghim được` (cửa sổ chạy quyền admin).
- Đối tượng = cửa sổ đang dùng ngay trước khi mở dashboard (không phải island). Chạm ô: ghim nếu chưa ghim, bỏ ghim nếu đã ghim; dashboard giữ nguyên.
- Lệnh tìm: "Ghim cửa sổ lên trên", "Bỏ ghim cửa sổ" (chỉ hiện lệnh còn có nghĩa, giống Micro/Awake).
- Cách làm: `SetWindowPos(HWND_TOPMOST / HWND_NOTOPMOST, SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE)`; trạng thái đọc lại từ `WS_EX_TOPMOST` của cửa sổ, không lưu gì.
- Bỏ qua: island, desktop, `Shell_TrayWnd`, cửa sổ toàn màn hình. WindyPill thoát thì các cửa sổ đã ghim **giữ nguyên** (không tự bỏ ghim).
- Cần quyết: đối tượng khi mở dashboard bằng cách bấm pill có đúng là "cửa sổ trước đó" không (kiểm tra trong code đường chuyển app đã nhớ cửa sổ này chưa).

## B. Dán chữ thuần (Plain text)

- Lệnh tìm "Dán chữ thuần" + ô "Chữ thuần" (ô lõi thứ 11). Chạm ô / Enter ở lệnh: đọc clipboard (`CF_UNICODETEXT`), ghi lại **chỉ chữ** (bỏ định dạng, link, ảnh đi kèm). Dòng phụ: `Đã chuyển` (vài giây rồi về mặc định, không timer: đổi khi mở dashboard lần sau) / `Không có chữ`.
- **Bản đầu không tự gõ Ctrl+V**: chỉ làm sạch clipboard, Bill tự dán. Lý do: tự gõ phím cần trả focus đúng cửa sổ cũ, dễ dán nhầm chỗ.
- Clipboard không có chữ (ảnh, file): không đổi gì.
- Không đọc/ghi lịch sử clipboard; không lưu nội dung ra đĩa; không log nội dung.

## Câu hỏi cho Bill

1. Duyệt A và B như trên, hay chỉ làm một?
2. B: chỉ làm sạch clipboard (khuyên dùng), hay muốn thêm tự dán (Ctrl+V) vào cửa sổ trước đó?
3. B: có muốn phím tắt toàn cục (ví dụ Ctrl+Alt+V) làm sạch clipboard ngay không cần mở dashboard? Chưa có phím nào dành riêng; PowerToys dùng Win+Ctrl+Alt+V.
4. Thứ tự: build ngay sau khi Bill báo kết quả thử tay 1c, hay làm song song trên nhánh riêng cắt từ `feat/1c-modules`?

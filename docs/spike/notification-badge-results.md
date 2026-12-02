# Spike: badge thông báo của app trên pill (2026-12-03, Windows 10)

Câu hỏi: đọc được "số thông báo mới" của từng app (như badge taskbar) để hiện icon nhỏ cạnh giờ trên pill không, offline, không tốn RAM/CPU lúc nghỉ?

## Kết quả

| Nguồn | Kết quả |
|---|---|
| UI Automation trên `Shell_TrayWnd` | Không thấy nút app (`MSTaskListWClass` không có con). Thấy được nút Action Center: tên `Action Center, No new notifications` / `1 new notification` (số tổng, không theo app). |
| MSAA (`oleacc`, `AccessibleObjectFromWindow` trên `MSTaskListWClass`) | Đọc được tên từng nút taskbar ("Zalo", "Claude - 1 running window"…). Thử tạo overlay icon (`ITaskbarList3::SetOverlayIcon`, mô tả "3 unread messages") thì tên nút KHÔNG chứa mô tả → không đọc được badge overlay của app khác. (Thử một lần với cửa sổ nằm trong nhóm PowerShell; chưa thử cửa sổ app riêng.) |
| `UserNotificationListener` (đã dùng cho trang Thông báo) | Có sẵn danh sách toast trong Action Center kèm app (AUMID/tên). Đếm theo app = "badge" thực dụng, offline. |

## Kết luận

Không có API đọc badge overlay taskbar của app khác. Cách khả thi: **đếm toast chưa xoá theo app** từ `UserNotificationListener`, hiện icon app + số trên pill cạnh giờ.

Đề xuất kích hoạt (chưa thử, giữ "lúc nghỉ 0 timer"): WinEvent hook `EVENT_OBJECT_NAMECHANGE` trên nút Action Center của tray (tên đổi khi số thông báo đổi) → mỗi lần đổi đọc lại `UserNotificationListener` một lần trên luồng nền. Nếu hook không bắn được: đọc lại khi pill mở rộng / dashboard mở (không poll).

## Việc còn lại trước khi hứa

1. Thử WinEvent trên nút Action Center: tên đổi có bắn sự kiện không (gửi toast thử bằng PowerShell).
2. Toast của app Win32 không đóng gói (Zalo, Outlook cổ điển) có hiện trong `UserNotificationListener` không (phụ thuộc app dùng toast hay chỉ overlay).
3. Bill xác nhận: icon hiện theo app (mỗi app một icon + số) hay chỉ một chấm tổng.

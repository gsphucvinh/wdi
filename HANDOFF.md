# HANDOFF — WindyPill
Updated: 2026-11-30 19:25

## Goal
WindyPill: thanh "Dynamic Island" ở mép trên màn hình, thay hẳn taskbar và PowerToys, chạy nền rất nhẹ, offline, khởi động cùng Windows.
Xong khi Bill ẩn hẳn taskbar, gỡ PowerToys mà vẫn dùng máy bình thường hằng ngày.

## Status
Mới có kế hoạch, thư mục dự án chưa có code.
Kế hoạch triển khai chi tiết Giai đoạn 0 đã viết xong, chưa bắt đầu làm.

## Decisions
- Hỗ trợ đầy đủ Windows 10 (22H2, tối thiểu 1809) và Windows 11
- Rust + crate `windows` + DirectComposition/Direct2D (not C#/Tauri/Electron: vượt ngân sách RAM)
- Ngân sách: RAM nghỉ ≤ 30 MB, CPU nghỉ < 0,1%, 0 request mạng khi nghỉ, khởi động < 300 ms
- Island là AppBar dải ~32 px ở mép trên; cửa sổ phóng to nằm dưới; Ctrl+Alt+Space ẩn/hiện và trả dải
- Thay taskbar: giữ Explorer chạy, chỉ ẩn taskbar; WindyPill tự làm khay thật + danh sách cửa sổ (not thay shell: mất Start, Win+A, Win+N)
- Khay xây theo Windows hiện hành; Windows cập nhật làm hỏng thì phát bản vá
- Thay hẳn PowerToys, giữ phím tắt quen của PowerToys
- Có module thông báo hệ thống + trình duyệt (cần identity package ký chứng chỉ tự tạo, admin một lần)
- Dùng cá nhân; chia sẻ bằng gói cài offline .exe (Inno Setup), không ký số
- Giai đoạn 0 thực hiện kiểu làm liền một mạch rồi soát một lần cuối, trong Claude Code trên Windows

## Roadmap
1. [ ] Giai đoạn 0 · Spike kỹ thuật → Cổng A (giữ Rust hay chuyển C++)
2. [ ] Giai đoạn 1 · MVP lõi
3. [ ] Giai đoạn 2 · Thay taskbar
4. [ ] Giai đoạn 3 · Tiện ích Windows (thông báo, chụp/quay, ghi âm, OCR…)
5. [ ] Giai đoạn 4 · Tìm kiếm và online (tìm file, Google/YouTube, module Claude)
6. [ ] Giai đoạn 5 · Dashboard và công cụ dev
7. [ ] Giai đoạn 6 · Nâng cao và phát hành

## Next session
1. Mở Claude Code trong `E:\Claude Code\WDI`, thực hiện `docs/superpowers/plans/2026-11-30-phase0-spike.md` bằng skill superpowers:executing-plans
2. Làm phần "Chuẩn bị máy" của kế hoạch trước (VS Build Tools 2022 + rustup)
3. Làm Task 1–10 theo thứ tự, commit sau mỗi task
4. Task 11: chạy 16 kiểm tra trên Windows 11 và Windows 10, điền `docs/spike/phase0-results.md`
5. Nhờ một phiên mới soát toàn bộ code, rồi báo kết quả Cổng A cho Bill

## Watch out
- Cửa sổ `Shell_TrayWnd` của WindyPill nhận cả tin nhắn AppBar của Explorer: phải chuyển tiếp mọi WM_COPYDATA sang Explorer
- Code ẩn taskbar phải bỏ qua `Shell_TrayWnd` thuộc tiến trình WindyPill
- Không thoát WindyPill bằng `Stop-Process`/`taskkill`: taskbar sẽ kẹt ẩn; thoát bằng event `Local\WindyPill.Quit`. Kẹt rồi thì khởi động lại Windows Explorer trong Task Manager
- `HTTRANSPARENT` không chuyển click sang app khác; dùng `SetWindowRgn`
- Offset byte của dữ liệu khay chưa kiểm chứng: đối chiếu log hex ở Task 7

## Pointers
- `docs/superpowers/plans/2026-11-30-phase0-spike.md` — kế hoạch Giai đoạn 0 (11 task, ràng buộc chung, điểm cần soát)
- https://claude.ai/artifact/LMBUP8b41M1w2DgpveyoiJ — tài liệu thiết kế tổng (mục "Thay thế taskbar", "Danh mục module", "Lộ trình")

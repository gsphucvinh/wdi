# Kết quả kiểm chứng — Giai đoạn 1a · Bảng hệ thống

Nhánh `feat/system-panels`, build e89200c, Windows 10 22H2, 125%, máy của Bill. Ngày 2026-12-01.

## Kết quả

| Hạng mục | Kết quả |
|---|---|
| `cargo test --workspace` | 337 test pass |
| `cargo build --release` / `cargo check --release --all-targets` | 0 cảnh báo |
| Soát toàn nhánh (Opus) | 0 Critical, 1 Important (I1: profile Wi-Fi chưa kiểm chứng còn lại khi đóng bảng/tắt radio giữa lúc nối), đã sửa |
| Thử tay cuối `manual-test-final.md`, 13 điểm | Bill xác nhận đạt hết, không có lỗi mới |
| Hiệu năng (điểm 7, `measure.ps1 -Minutes 10 -BaselineProcess explorer`) | Bill xác nhận đạt ngân sách; chưa ghi số đo vào báo cáo |
| DPI 100% / 150% (điểm 9) | Viên thuốc và từng bảng không lệch, chữ nét, cuộn thanh trượt đúng |

Các điểm thử tay còn treo từ Giai đoạn 0 cũng đạt trong lượt này: đăng xuất khi ô mật khẩu có focus, Shift+` và giữ ` rồi Space, Alt+F4 khi ô nhập có focus, thả thanh trượt ngoài island.

## Những gì đã có

- Icon hệ thống trong island (Bluetooth, mạng, âm lượng, pin) mở bảng ngay trong island; chuột phải mở Settings Windows.
- Wi-Fi: quét, nối mạng đã lưu và mạng mới (WPA-PSK), ngắt, quên, huỷ; lỗi sai mật khẩu, timeout, mất internet tự tắt sau 3 s; huỷ lượt nối thì xoá profile vừa tạo.
- Âm lượng: thanh trượt, tắt tiếng, chọn thiết bị ra.
- Pin: phần trăm, trạng thái sạc, ba chế độ nguồn khớp thanh trượt của Windows.
- Bluetooth: bật/tắt radio, danh sách thiết bị đã ghép đôi, nối/ngắt tai nghe bằng KS ONESHOT (A2DP + HFP), quên thiết bị; ghép đôi mới chuyển sang Settings.
- Ô nhập trong island nhận phím vật lý qua hook bàn phím (chạy được với EVKey Telex); mật khẩu không ghi log, bộ đệm bị xoá sau khi gửi.
- Bảng đóng thì không còn watcher, timer hay đăng ký thông báo hệ thống nào.

## Quyết định quan trọng

Danh sách đầy đủ (189 dòng `Ruling:`) nằm trong `.superpowers/sdd/2026-12-01-system-panels/progress.md` (git-ignored). Những quyết định định hình sản phẩm:

- Kết quả từ luồng phụ được đóng dấu thế hệ (`stamp`/`split`), kết quả cũ không bao giờ chạm model mới.
- Timer bảng chỉ một lần; mọi bảng đóng thì `KillTimer`.
- Mọi callback hệ thống bọc `worker::guard_callback`; không dùng `f32::clamp` với cận tính ra.
- Bluetooth không ghép đôi trong island (bỏ luồng "Thêm thiết bị"); không bao giờ gọi `BluetoothSetServiceState`.
- Bảng đóng khi chuột rời 800 ms, trừ lúc đang gõ mật khẩu hoặc đang nối mạng mới (tối đa 20 s).

## Việc còn lại

Minor đã để lại có chủ ý (bảng triage trong `.superpowers/sdd/2026-12-01-system-panels/final-review.md`), xét lại khi cần:

- Hiệu năng: `powrprof` nạp lúc khởi động (T9 M4); WinRT ~0,5 s mỗi lần mở rộng bảng Bluetooth (T14 M3); hook `EVENT_OBJECT_SHOW` toàn hệ thống là nguồn đánh thức duy nhất lúc nghỉ (Phase0 M1).
- Bảo mật bộ nhớ: còn bản sao mật khẩu trong `display()` khi hiện mật khẩu, chuỗi Paste, bản UTF-16 lúc vẽ (T3) — cần `Row::Input` tự xoá.
- Log không giới hạn dung lượng, mở file mỗi dòng (Phase0 M14).
- Khay: icon GUID không chủ bị bỏ, NIS_HIDDEN/GetRect (Fix-B, Phase0 M9).
- Pin: thoáng hiện "Không tìm thấy pin" khi đọc tạm về 255 (T9 M5).

Đang chờ Bill quyết (chặn Giai đoạn 2):

- Khay thiếu app không đăng ký lại khi nhận TaskbarCreated (NVDisplay.Container, PowerToys.Awake…); đề xuất đọc toolbar khay của Explorer lúc khởi động.
- Icon exe làm mất trạng thái icon khay (OneDrive đang đồng bộ) và ẩn "Safely remove hardware".

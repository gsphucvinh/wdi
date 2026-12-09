# Trang AI trên dashboard (Bill duyệt 2026-12-09)

Bản vẽ: `docs/spike/mockup-ai.html`. Theo feedback 2026-12-09: Token AI thành một trang riêng, làm chuẩn cho nhiều AI.

## Hành vi

- Dashboard thêm trang **AI**, đứng cuối, đổi thứ tự được như các trang khác. Ô "Claude" ở Tiện ích nhảy thẳng tới trang này, bảng Claude cũ bỏ.
- Chỉ đọc khi mở trang (luồng phụ, hiện "Đang đọc…"); không ghi nội dung hội thoại, 0 request mạng, lúc nghỉ 0 timer.
- Từ trên xuống:
  1. **Hạn mức**: cửa sổ 5 giờ và tuần (% ước tính, token đã dùng, giờ reset, còn lại), nút "Chỉnh theo số thật". Vàng từ 70%, đỏ từ 90%, đã bị chặn thì ghi "Hết hạn mức, reset HH:MM". Màu luôn kèm chữ.
  2. **Biểu đồ**: hôm nay theo giờ, 7 ngày theo ngày; rê chuột vào cột hiện số.
  3. **Bốn chỉ số**: % đọc từ cache, context của lượt mới nhất (số token), số phiên hôm nay, số lần bị chặn trong 7 ngày.
  4. **Theo model** và **theo dự án** (bấm dự án xem context nạp đầu phiên, như hiện nay).
- Trang dài hơn trần chiều cao thì cuộn (lăn, ↑/↓).
- **Cảnh báo trên pill**: từ 80% hiện chip `✦80%`, bấm mở trang AI; hết khi cửa sổ reset. Cập nhật bằng theo dõi thay đổi thư mục log (không timer), chỉ đọc phần mới ghi.

## Số liệu lấy từ đâu, tin được tới đâu

| Mục | Nguồn | Độ tin |
|---|---|---|
| Token, model, dự án, phiên, context | transcript `~/.claude/projects/**/*.jsonl` | chính xác (context khớp từng token với số app Claude) |
| Giờ reset 5 giờ | tin đầu tiên sau cửa sổ trước + 5 giờ, làm tròn xuống 10 phút; lần bị chặn ghi giờ thật | khớp đúng phút khi đối chiếu 12-09 |
| Giờ reset tuần | `cachedUsageUtilization` trong `~/.claude.json` (chỉ lấy % và giờ), lặp mỗi 7 ngày | khớp đúng |
| % 5 giờ | đơn vị quy đổi / mức trần (từ số thật của cửa sổ đó, không có thì trung vị các cửa sổ đã biết) | khoảng ±5 điểm |
| % tuần | như trên, chỉ có sau khi hiệu chỉnh hoặc từ số Claude Code lưu | khớp tại lúc hiệu chỉnh, trôi dần |

- **Đơn vị quy đổi** (sửa 12-09 sau khi đối chiếu): vào + 5×ra + 1,25×ghi cache, nhân hệ số model (Opus 5/3, Haiku 1/3); đọc cache không tính. Bốn cửa sổ bị chặn: lệch nhau ±4% (đếm token thô: ±11%). Đây là công thức khớp nhất trên máy này, không phải công thức Anthropic công bố.
- **Chỉnh theo số thật** (thêm 12-09): nút dưới hai thanh, gõ % ở mục Usage của Claude (`16 54`, `- 54`). Số từ 5 đến 100; lưu mức trần suy ra ở `%LOCALAPPDATA%\WindyPill\ai-limits.txt`.
- Tuần là cửa sổ cố định, không phải 7 ngày trượt. Chưa biết giờ reset tuần thì chỉ hiện tổng 7 ngày.
- Dùng Claude trên web / điện thoại cũng trừ hạn mức nhưng không có trong log: % thật có thể cao hơn, hiệu chỉnh lại khi lệch.
- Số `cachedUsageUtilization` do bản dòng lệnh cập nhật; trên máy này đã cũ (10-29) nên chỉ còn giờ reset tuần dùng được.
## Chuẩn cho nhiều AI

- `core::ai`: mỗi nhà cung cấp trả về một `AiSnapshot` gồm tên, icon, danh sách hạn mức (nhãn, đã dùng, trần, giờ reset, chính xác hay ước tính), chuỗi theo giờ / ngày, theo model, theo dự án, các chỉ số phụ. Mục nào không có thì trang tự ẩn.
- Trang chỉ vẽ `AiSnapshot`, không biết gì về Claude. Thêm AI mới = viết một bộ đọc ở `platform` và đăng ký.
- Chip chọn AI ở đầu trang; đợt này chỉ có Claude Code, chưa viết bộ đọc nào khác.
- Phần đọc transcript Claude hiện có được giữ và chuyển thành bộ đọc đầu tiên.

## Không làm đợt này

Hiện tiền, nhập ngày gia hạn gói, gọi API lấy % thật (cần mạng và đọc khoá đăng nhập), biểu đồ quá 7 ngày.

## Đã quyết

- Cảnh báo là giờ reset hạn mức; chưa làm ngày hết hạn gói.
- Có chip cảnh báo trên pill.

# Folder tiện ích, kéo-thả, hiệu ứng vuốt

Trạng thái: **đã build theo góp ý Bill 2026-12-04 (bản 1×1), chờ thử tay.** Thay phần "Cụm tiện ích" của `2026-12-04-tool-groups-design.md`; phần mở nhanh (Alt+Shift+Space, vuốt đồng hồ) giữ nguyên.

Bill bỏ bản trước (khối nhóm 2×2 / 2×1 / 1×1): mọi món chỉ một ô.

## Trang Tiện ích

- Lưới 5 cột, mỗi tiện ích hoặc folder chiếm một ô.
- Folder: hình thư mục (tai góc trên trái, thân xanh nhạt), tối đa 4 icon nhỏ bên trong, tên nằm trong tag dưới đáy.
- Bấm folder: mở (nút quay lại, tên, các ô cỡ thường). Tên tối đa 12 ký tự, không giới hạn số folder, folder rỗng giữ tới khi giải tán.

## Chuột phải

| Chỗ | Menu |
|---|---|
| Vùng trống trong trang | Nhóm mới |
| Ô thường | Nhóm mới, Chuyển vào: <tên>…, Bỏ ghim |
| Ô trong folder | Đưa ra ngoài, Chuyển vào: <tên>…, Bỏ ghim |
| Folder | Đổi tên, Giải tán nhóm |

## Kéo-thả (ngưỡng 6 DIP)

| Thả vào | Kết quả |
|---|---|
| Giữa một ô thường | Folder mới gồm hai ô, mở ô gõ tên |
| Giữa một folder | Vào folder |
| Mép trái/phải một món, hoặc vùng trống | Chuyển tới đó |
| Trong folder: thả lên nút quay lại | Ra khỏi folder |

Folder chỉ đổi chỗ, không lồng nhau. Kéo sát mép trên/dưới thì tự cuộn; ESC hoặc thả ngoài trang: huỷ, món bay về chỗ cũ.

## Hoạt ảnh

| Lúc | Hiệu ứng |
|---|---|
| Mở / đóng folder (và màn con của lưới) | Phóng và hoà quanh folder, 220 ms |
| Ô đổi chỗ sau khi thả, ghim, bỏ ghim | Trượt về chỗ mới, 240 ms |
| Folder mới / folder nhận hoặc bớt ô | Hiện lớn dần / nảy nhẹ |
| Bắt đầu kéo | Bóng phóng nhẹ, 120 ms |

## Vuốt phải trên đồng hồ

Khi kéo đủ 40 DIP: một dải sáng cam mềm tự quét một lượt trái → phải (750 ms) rồi tắt hẳn. Hiệu ứng không bám theo tay. Thả sau ngưỡng thì mở trang Tiện ích; kéo chưa đủ thì không hiện gì.

## Menu island

Phím tắt nằm sát phải, màu nhạt: "Tự động ẩn — Win + `", "Ẩn — Alt + `".

## Lưu

`HKCU\Software\WindyPill` giá trị `ToolBoard`: `wifi;Audio=audioout,audioin;pin`. Chuỗi bản có cỡ (`Tên=L=ids`) và `ToolGroups` cũ vẫn đọc được.

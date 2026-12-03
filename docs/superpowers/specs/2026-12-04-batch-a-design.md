# Đợt A — Chụp màn hình, Độ sáng, Đầu ra âm thanh

Trạng thái: **Bill duyệt 2026-12-04** (Chụp màn hình sửa theo góp ý dưới).

## Mục đích

Thêm ba việc dùng hằng ngày vào trang Tiện ích, để tiến tới bỏ taskbar và PowerToys.
Không làm: quay màn hình, ghi âm, OCR, âm lượng từng app, màn hình rời (xem dưới).
Ràng buộc giữ nguyên: Windows 10 trước, 0 mạng, lúc nghỉ 0 timer, UI ít chữ, ưu tiên icon.

## Hành vi

Ba ô mới (1×1) ở cuối trang Tiện ích, mỗi ô có lệnh trong ô tìm.

### 1. Chụp màn hình
- Bấm ô: dashboard thu lại, công cụ Snip của Windows mở (chọn vùng; sửa, cắt, lưu, copy là việc của công cụ đó). WindyPill không lưu gì.
- Pill không lọt vào ảnh: lúc bấm ô thì loại cửa sổ island khỏi ảnh chụp (`WDA_EXCLUDEFROMCAPTURE`), trả lại ở lần rê/mở island kế tiếp. Không được thì ghi log.
- Win+Shift+S vẫn là của Windows, không đụng.
- Chụp cuộn trang web: dự án riêng, spec riêng, làm sau đợt này.
### 2. Độ sáng
- Ô hiện phần trăm hiện tại. Bấm ô: bảng nhỏ giống bảng Âm lượng, có một thanh trượt (kéo hoặc lăn chuột, mỗi nấc 2%) và link "Cài đặt màn hình".
- Đọc độ sáng khi mở dashboard hoặc bảng, không theo dõi nền.
- Máy không chỉnh được: ô mờ, dòng phụ "Không chỉnh được".
- Bản này chỉ màn hình laptop. Màn hình rời (DDC/CI) làm sau, khi có màn hình để thử. (Đề xuất của Claude; Overall Plan ghi cả màn hình rời.)

### 3. Đầu ra và đầu vào âm thanh (hai ô)
- Đã có sẵn: bảng Âm lượng có danh sách "Loa ra" để đổi. Phần thêm là đổi bằng một cú bấm.
- Ô hiện tên thiết bị đang dùng. Bấm ô: chuyển sang thiết bị kế tiếp (vòng tròn), ô cập nhật tên ngay, dashboard giữ nguyên.
- Chỉ có một thiết bị: ô mờ. Muốn chọn đích danh thì dùng bảng Âm lượng hoặc ô tìm ("Đổi loa: <tên>").
- Ô "Đầu vào" giống hệt cho micro (lệnh tìm "Đổi micro: <tên>").

**Thay đổi sau khi Bill thử (2026-12-04):** hai ô tên "Audio out" / "Audio in"; bấm ô mở danh sách thiết bị, chọn một dòng là đổi (thay cho xoay vòng ở mục 3).

## Các hướng làm

| Phần | Chọn | Hướng khác | Vì sao |
|---|---|---|---|
| Chụp | Gọi `ms-screenclip:` | Tự chụp bằng DXGI + overlay (Overall Plan cho Win10) | Ít code, không tốn RAM; đổi lại phụ thuộc Snip & Sketch |
| Độ sáng | IOCTL `\\.\LCD` (đổi lúc build: đọc được trên máy này, gọn hơn WMI) | WMI; DDC/CI | Không cần COM, không cần quyền admin |
| Đầu ra | Ô bấm để xoay vòng, dùng lại `audio.rs` | Ô mở thẳng bảng Âm lượng | Mở bảng thì trùng ô Âm lượng |

## Để người build quyết
Icon, tên lệnh tìm phụ, chỗ đặt code (theo mẫu `module/core_modules.rs`, `panel/volume.rs`).

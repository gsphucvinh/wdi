# Gom cụm tiện ích và mở nhanh trang Tiện ích

Trạng thái: **Bill duyệt 2026-12-04, đã build.** Góp ý khi duyệt: không phải ô nào cũng gom cụm, ô hay dùng để ngoài; càng ít thao tác càng tốt.

## Mục đích

Trang Tiện ích đã có 14 ô. Bill muốn gom thành cụm tự đặt tên (ví dụ Audio, Marketing) để dễ bố cục, và có thao tác vào thẳng trang này.

Không làm trong đợt này: ô cỡ 2×1/2×2, kéo-thả.

## Mở nhanh trang Tiện ích

- **Phím tắt Alt+Shift+Space:** mở dashboard ngay ở trang Tiện ích; bấm lại thì thu.
- **Vuốt trên đồng hồ của pill:** giữ chuột trái ở vùng đồng hồ, kéo sang phải từ 40 DIP rồi thả: mở trang Tiện ích. Bấm không kéo vẫn mở dashboard như cũ.

## Cụm tiện ích (thẻ lọc)

```
[ Chính ] [ Audio ] [ Marketing ]
  (ô ngoài cụm, bấm được ngay)
```

- Thẻ "Chính" = ô không thuộc cụm nào; mỗi lần mở dashboard về "Chính". Ô đã vào cụm chỉ hiện ở thẻ cụm.
- Chưa có cụm thì không có hàng thẻ. Tối đa 4 cụm, tên tối đa 12 ký tự.
- Chuột phải ô: "Vào cụm: …", "Cụm mới…" (gõ tên, Enter), "Bỏ khỏi cụm". Cụm hết ô tự mất (không có nút `+`).
- Bấm thẻ hoặc rê 400 ms để đổi thẻ. Chuột phải thẻ cụm: "Đổi tên", "Xoá cụm" (ô về "Chính").
- Lưu `HKCU\Software\WindyPill` giá trị `ToolGroups`.

## Các hướng khác

| Hướng | Hình dung | Được | Mất |
|---|---|---|---|
| **A. Thẻ lọc** (đề xuất) | Một hàng thẻ, hiện một cụm | Gọn, không phải cuộn | Muốn thấy cụm khác phải bấm |
| B. Tiêu đề trong một trang | Cụm xếp dọc, mỗi cụm một tiêu đề | Thấy hết | Trang dài, phải cuộn |
| C. Mỗi cụm một trang | Lăn chuột để lật | Không thêm UI | Nhiều chấm trang, khó biết cụm ở đâu |

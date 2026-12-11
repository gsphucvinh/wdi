# Tool "Chỉnh ảnh" — hành vi (chờ Bill duyệt)

Thay tool "Đổi cỡ ảnh". Chụp / copy một ảnh, mở ra cắt, thu nhỏ, ghi chú, rồi copy hoặc lưu.

## 1. Mở ảnh

Bấm ô **Chỉnh ảnh** thì mở bảng nhỏ trong pill:

| Clipboard đang có | Bảng hiện |
|---|---|
| Ảnh (Snip, Print Screen, copy ảnh trên web) | nút **Chỉnh ảnh vừa copy** (kèm cỡ, vd. 1920×1080) và **Chọn file…** |
| 1 file ảnh copy trong Explorer | nút **Chỉnh <tên file>** và **Chọn file…** |
| Nhiều file ảnh | 3 nút đổi cỡ hàng loạt như hiện nay (Nhỏ / Vừa / Lớn) và **Chọn file…** |
| Không có ảnh | chỉ **Chọn file…** |

**Chọn file…** mở hộp thoại mở file của Windows (jpg, png, bmp, tif). Chọn nhiều file thì sang đổi cỡ hàng loạt.

## 2. Cửa sổ chỉnh ảnh

Cửa sổ riêng nền tối (không nằm trong pill vì quá nhỏ), dashboard thu lại khi cửa sổ mở.

- Ảnh tự thu cho vừa cửa sổ; lăn chuột để phóng, giữ Space kéo để di chuyển.
- Thanh công cụ trên cùng, icon Lucide:

| Công cụ | Phím | Hành vi |
|---|---|---|
| Cắt | C | kéo khung, chỉnh 8 điểm nắm; tỉ lệ Tự do / 1:1 / 4:3 / 16:9; Enter để cắt |
| Đổi cỡ | R | nhập rộng × cao (khoá tỉ lệ) hoặc % ; 3 cỡ nhanh 854 / 1366 / 1920 |
| Xoay | | xoay 90°, lật ngang / dọc |
| Bút | P | vẽ tay |
| Mũi tên | A | kéo từ đuôi tới đầu |
| Khung | B | chữ nhật hoặc elip, chỉ viền |
| Tô sáng | H | vệt trong mờ |
| Chữ | T | bấm để gõ, gõ được tiếng Việt |
| Số thứ tự | N | mỗi lần bấm đặt vòng tròn 1, 2, 3… |
| Che | M | kéo vùng để làm vỡ hạt (che mật khẩu, số điện thoại) |

- Màu: 6 màu cố định; nét: mảnh / vừa / đậm.
- Ghi chú đã đặt còn chọn, kéo, xoá (phím Delete) được cho tới khi đóng cửa sổ.
- Hoàn tác Ctrl+Z, làm lại Ctrl+Y.

## 3. Xuất ảnh

- **Copy** (Ctrl+C): đưa ảnh đã chỉnh vào clipboard, cửa sổ giữ nguyên.
- **Lưu** (Ctrl+S): luôn tạo file mới, không bao giờ ghi đè file gốc.
  - Mở từ file: cạnh file gốc, tên thêm `-sua`.
  - Mở từ clipboard: `Pictures\WindyPill\Anh <ngày> <giờ>.png`.
- Lưu cùng định dạng gốc; ảnh clipboard lưu PNG.
- Đóng cửa sổ khi có thay đổi chưa copy / lưu thì hỏi lại (mặc định Huỷ). Esc bỏ thao tác đang làm trước, rồi mới đóng.

## 4. Giữ app nhẹ

Cửa sổ chỉnh ảnh chạy ở tiến trình con (`--edit`, như bộ OCR). Đóng cửa sổ là trả hết RAM; lúc nghỉ không tốn gì thêm. Không gửi ảnh ra mạng.

## 5. Không làm ở bản đầu

Bộ lọc màu, chỉnh sáng / tương phản, lớp (layer), xoá nền, ảnh động, mở lại ghi chú sau khi đã lưu.

## 6. Thứ tự làm

1. **Đợt 1:** mở ảnh (clipboard, file), cắt, đổi cỡ, xoay, copy, lưu.
2. **Đợt 2:** ghi chú (bút, mũi tên, khung, tô sáng, chữ, số), che, hoàn tác.

## Cần Bill duyệt

1. Cửa sổ riêng (như trên), hay muốn nằm trong dashboard?
2. Danh sách công cụ: thừa hay thiếu cái nào?
3. Ảnh từ clipboard lưu vào `Pictures\WindyPill` có được không?
4. Làm đợt 1 cho thử trước, hay làm cả hai đợt rồi mới thử?

## Đợt 2 làm khác chút so với bản trên

- Công cụ nằm ở hàng dưới thanh công cụ (icon nhỏ + chữ), không phải hàng trên; thêm nút Elip riêng cạnh Khung.
- Tô sáng là vệt thẳng từ chỗ bấm tới chỗ nhả, không vẽ tay.
- Ghi chú chọn được khi tắt công cụ (Esc hoặc bấm lại nút); đang có công cụ thì kéo là vẽ mới.
- Cắt, đổi cỡ, xoay, lật vẽ luôn ghi chú vào ảnh (hết kéo được, vẫn Ctrl+Z được).
- Chữ một dòng, tối đa 200 ký tự; sửa chữ đã đặt thì xoá rồi gõ lại.

## Đợt 3 — góp ý của Bill (duyệt 2026-12-11, gồm cả xoay)

- Tẩy (X): "Cả hình" xoá nguyên món chạm vào; "Theo nét" tẩy từng phần, kể cả vùng che; nút "Xoá hết". Không tẩy ảnh gốc.
- Chọn (V) là nút riêng. Kéo để dời; kéo góc để đổi cỡ; mũi tên, tô sáng kéo hai đầu; núm tròn phía trên để xoay (giữ Shift: bước 15 độ).
- Giữ Shift: khung vuông, elip tròn, mũi tên / bút / tô sáng thẳng theo bước 45 độ.
- Đang kéo bấm mũi tên lên / xuống: tăng giảm độ dày.
- Cỡ tính bằng px: ô số (bấm vào gõ được), nút − +, 5 mức nhanh. Nét 1–100, chữ 8–300.
- Che: khi kéo có khung đứt nét.
- Icon cửa sổ: khung cắt như ô Chỉnh ảnh.
- Chèn ảnh (nút chọn file, hoặc Ctrl+V): dời, đổi cỡ giữ tỉ lệ, xoay, chỉnh độ mờ; PNG giữ nền trong.

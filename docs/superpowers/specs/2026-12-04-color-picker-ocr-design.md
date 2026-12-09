# Lấy màu (Color picker) và Trích chữ (OCR)

Trạng thái: **Bill duyệt 2026-12-04. Chưa build.**

## Mục đích

Thay Color Picker và Text Extractor của PowerToys để tiến tới gỡ PowerToys; trích được chữ Việt có dấu.
Không làm: dịch, đọc bảng biểu, chữ viết tay, mã QR, sửa kết quả trong island, pixel ruler.
Thất bại nếu: chữ Việt mất dấu thường xuyên, lúc nghỉ tốn thêm RAM/CPU, hoặc có request mạng.

## Hành vi

Phần chung: gọi lệnh thì dashboard thu lại, màn hình **đứng hình** (mọi màn hình, không có pill trong ảnh).
`Esc` hoặc chuột phải để huỷ. Ảnh chỉ nằm trong RAM, không ghi đĩa.

### Trích chữ — `Win+Shift+T`
- Cũng gọi được bằng ô "Trích chữ" (trang Tiện ích) và lệnh trong ô tìm.
- Màn hình mờ đi, con trỏ chữ thập, kéo một khung; thả chuột là đọc.
- Chữ vào clipboard, giữ xuống dòng; toast "Đã copy vào clipboard".
- Không đọc được gì: toast "Không thấy chữ", clipboard giữ nguyên.
- Luôn đọc tiếng Việt + tiếng Anh, không có cài đặt chọn ngôn ngữ.
- Khung nhỏ hơn 8×8 px coi như bấm nhầm: huỷ.

### Lấy màu — `Win+Shift+C`
- Kính lúp theo con trỏ, ô màu và mã HEX bên cạnh; phím mũi tên nhích 1 px.
- Bấm: copy mã đúng kiểu PowerToys đang cài trên máy (`1a2b3c`, chữ thường, không `#`), toast kèm mã.
- Ô "Lấy màu" (và lệnh tìm "Lịch sử màu") mở bảng nhỏ: nút lấy màu + 10 màu gần nhất.
  Mỗi dòng có HEX, RGB, HSL; bấm giá trị nào copy giá trị đó.
- Lịch sử chỉ giữ trong RAM, thoát WindyPill là mất.

### Trùng phím
PowerToys đang giữ phím thì WindyPill báo một toast, ô và lệnh tìm vẫn dùng được.
Tắt hai tiện ích đó trong PowerToys rồi khởi động lại WindyPill là phím về WindyPill.

## Các hướng làm (OCR)

| Hướng | Được | Mất | Kết luận |
|---|---|---|---|
| Tesseract, chạy trong tiến trình con | Offline, nghỉ không tốn gì, nhỏ | Kèm thêm file; đôi khi sai dấu | **Bill chọn** |
| Mô hình ONNX (PaddleOCR / VietOCR) | Có thể tốt hơn với ảnh khó | Nặng, tích hợp phức tạp, chưa thử | Để dành nếu Tesseract kém |
| OCR của Windows | Không cài thêm | Máy chỉ có en-US, fr-FR, ko | Loại: mất dấu |

## Kết quả thử (2026-12-04, đồ bỏ)

Ảnh tự vẽ chữ Segoe UI 12–24 px, nền sáng và tối; tỷ lệ lỗi ký tự trung bình:

| Xử lý ảnh | Mô hình vie nhanh (0,5 MB) | Mô hình vie chính xác (11,9 MB) |
|---|---|---|
| Không đảo màu, phóng ×2 (nền tối có ca sai 72%) | 18,6% | 3,4% |
| Đảo nền tối thành sáng, phóng ×2 | **2,2%**, khoảng 0,3 giây | 2,2%, khoảng 0,7 giây |

Chưa thử: ảnh chụp thật, chữ trên ảnh/nền nhiều màu, chữ nghiêng, font lạ.

## Cách làm

- Chụp màn hình bằng GDI một lần lúc gọi lệnh; cửa sổ phủ tạo khi cần, huỷ khi xong. Không timer nền.
- OCR chạy ở tiến trình con `windypill.exe --ocr`: nhận ảnh qua pipe, trả chữ rồi thoát.
  Quá 15 giây thì tắt tiến trình con và báo "Không đọc được".
- Tiền xử lý: chuyển xám, đảo màu nếu nền tối, phóng ×2.
- Gọi `tesseract50.dll` qua C API; dùng mô hình `vie` nhanh + `eng` nhanh.
- File kèm trong thư mục `ocr\` cạnh exe, khoảng 11 MB: `tesseract50.dll`, `leptonica-1.82.0.dll`
  (gói NuGet `Tesseract` 5.2.0), `vie.traineddata`, `eng.traineddata` (`tessdata_fast`).
- Không commit file nhị phân: `tools\ocr\fetch.ps1` tải về và đối chiếu SHA-256 đã ghim. Người build tự chạy khi Bill đồng ý.
- Thiếu thư mục `ocr\`: ô "Trích chữ" mờ, dòng phụ "Thiếu bộ OCR".

## Rủi ro

- Nền lẫn sáng tối trong cùng một khung có thể đọc kém; sửa tiếp nếu Bill gặp.
- DLL cần Visual C++ runtime x64 (máy Bill có `vcruntime140.dll`); bộ cài sau này phải lo máy khác.
- `Win+Shift+C` / `Win+Shift+T` chưa kiểm chứng đăng ký được bằng `RegisterHotKey`; không được thì dùng hook bàn phím sẵn có.

## Xong khi

Test pass, một bản release; Bill thử: hai phím tắt, hai ô, lệnh tìm, huỷ bằng Esc, chữ Việt trên web nền sáng và tối,
chữ trong ảnh, lấy màu và copy lại từ lịch sử, trùng phím khi PowerToys đang chạy.

## Để người build quyết

Icon, mức phóng của kính lúp, bố cục bảng màu, chỗ đặt code (theo mẫu `module/core_modules.rs`, `panel/volume.rs`).

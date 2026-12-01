# WindyPill — Island dạng overlay, tự ẩn và tuỳ chỉnh nhanh — Thiết kế

Ngày: 2026-12-01. Bill thử tay bản đang làm và yêu cầu đổi cách island chiếm màn hình. Dòng ghi **(Claude quyết)** là đề xuất của Claude, Bill sửa được.

## Mục đích

Hiện island là AppBar giữ một dải 32 DIP ở mép trên, nên mọi cửa sổ maximize bị đẩy xuống.
Bill muốn app hiển thị full-screen, island nổi đè lên như overlay, nhìn xuyên được phần dưới, và có chế độ thu thành một vạch mỏng để bấm được tab trình duyệt nằm dưới.

## Quyết định của Bill (2026-12-01)

- Island là overlay, không giữ chỗ: work area của màn hình là toàn màn hình.
- Nền viên thuốc mờ ~80%, không blur trên Windows 10 (Bill chọn sau khi xem ảnh thử: blur của Windows 10 chỉ phủ được hình chữ nhật quanh viên thuốc). Blur bo tròn làm lại khi chuyển Windows 11.
- Chế độ tự ẩn bật/tắt bằng ô tick trong menu chuột phải. Khi bật, không tương tác 2 giây thì viên thuốc thu thành vạch ~4 px, bo tròn hai đầu, không hiện giờ, đủ rõ để thấy.
- Rê chuột lên vạch 300 ms thì viên thuốc hiện lại, hiệu ứng mượt.
- Menu chuột phải vào thân island: Mở Task Manager · Tuỳ chỉnh nhanh · Tự ẩn (tick) · Cài đặt WindyPill · Ẩn island (` + Space) · Thoát và trả taskbar.
- Tuỳ chỉnh nhanh: chỉnh màu, độ mờ, độ dày và độ rộng của viên thuốc và của vạch thu nhỏ, xem trước ngay, rồi Áp dụng hoặc Hoàn tác.

## Không đổi

- Taskbar Windows vẫn bị ẩn như hiện nay (TaskbarGuard, auto-hide gốc lưu registry, `--restore`).
- Chuột phải lên icon hệ thống vẫn mở thẳng Settings Windows; chuột phải lên icon khay vẫn gửi cho app đó.
- Ngân sách tài nguyên, không timer định kỳ (timer một lần được phép).

## Thiết kế

### Cửa sổ

- Bỏ phần giữ chỗ của AppBar. Vẫn cần biết khi có app toàn màn hình để ẩn island: **(Claude quyết)** giữ đăng ký AppBar nhưng đặt rect cao 0 để Windows vẫn gửi `ABN_FULLSCREENAPP` mà không trừ work area; nếu Windows không gửi với rect rỗng thì chuyển sang theo dõi `EVENT_SYSTEM_FOREGROUND` + so khung cửa sổ foreground với màn hình (ghi `Ruling:`).
- Vị trí viên thuốc giữ như cũ (giữa mép trên, cách mép 3 DIP). Cửa sổ nhận chuột chỉ to bằng hình đang hiện (Ruling P0-2 của kế hoạch bảng hệ thống).

### Trạng thái mới `Line`

- `PillState` thêm `Line`: vạch nằm sát mép trên (y = 0), mặc định cao 4 px vật lý, rộng 128 DIP, bán kính = nửa chiều cao, cùng màu và độ mờ với viên thuốc, không chữ, không icon.
- Idle → Line: khi tự ẩn đang bật, sau 2 s không tương tác. "Tương tác" = chuột trên island, bảng đang mở, ô nhập có focus, đang kéo thanh trượt, menu chuột phải đang mở. Dùng timer một lần, đặt lại mỗi lần tương tác kết thúc.
- Line → Idle: chuột ở trên vạch liên tục 300 ms. Hiệu ứng dùng spring sẵn có (`lerp_shape` giữa hình vạch và hình idle; vạch dịch từ y = 0 xuống vị trí idle).
- Không vào Line khi tự ẩn tắt. Tắt tự ẩn khi đang ở Line thì hiện lại Idle ngay.
- App toàn màn hình (`ABN_FULLSCREENAPP` bật): island thu về Line bằng hiệu ứng (không ẩn hẳn), bất kể tự ẩn bật hay tắt (Bill chốt 2026-12-01). Trong lúc toàn màn hình, island cư xử như tự ẩn đang bật: rê 300 ms → Idle, hết tương tác 2 s → Line. Hết toàn màn hình: tự ẩn tắt thì về Idle, bật thì giữ luật tự ẩn.
- Phím ` + Space vẫn ẩn/hiện hẳn island như cũ (kể cả khi đang ở Line).

### Nền mờ và blur

- Độ mờ nền viên thuốc lấy từ cấu hình (mặc định 80%), áp cho cả Idle, Expanded, Panel và Line; chữ và icon giữ đục 100%.
- Không blur. Kết quả thử (`crates/render/examples/blur_spike.rs`): accent blur của DWM luôn phủ cả hình chữ nhật cửa sổ, `SetWindowRgn` không cắt được nó; `DwmEnableBlurBehindWindow` không blur trên Win10; `CreateHostBackdropBrush` trả nền đen.

### Menu chuột phải

- Chuột phải vào thân viên thuốc (Hit không phải icon hệ thống/khay, không phải widget bảng) mở menu.
- **(Claude quyết)** Dùng menu Win32 (`TrackPopupMenuEx`) cho nhẹ và quen tay, bật giao diện tối bằng `SetPreferredAppMode` (uxtheme, không tài liệu, nạp bằng `GetProcAddress`; thiếu thì menu sáng). Khi menu mở, island không thu/ẩn.
- Các mục:
  - Mở Task Manager — chạy `taskmgr.exe`.
  - Tuỳ chỉnh nhanh… — mở bảng Tuỳ chỉnh trên island (xem dưới).
  - Tự ẩn — ô tick, lưu ngay.
  - Cài đặt WindyPill — chưa có trang cài đặt (`windypill-settings.exe` là việc sau): mục mờ, ghi "(sắp có)".
  - Ẩn island (` + Space) — như phím tắt.
  - Thoát và trả taskbar — thoát sạch như event Quit (TaskbarGuard trả taskbar).

### Bảng Tuỳ chỉnh nhanh

- `PanelKind` thêm `Customize`; là một `PanelModel` như bốn bảng hệ thống (dùng chung bộ widget, đúng ràng buộc "module sau này").
- Hàng:
  - Màu: `Segmented` 5 mẫu (Đen, Than chì, Xanh đêm, Tím than, Rêu) **(Claude quyết)**.
  - Độ mờ: `Slider` 50–100%.
  - Viên thuốc: `Slider` độ rộng idle 100–200 DIP, `Slider` độ dày idle 22–34 DIP.
  - Vạch thu nhỏ: `Slider` độ dày 2–8 px, `Slider` độ rộng 40–240 DIP.
  - Hàng nút: "Hoàn tác" và "Áp dụng" (cần biến thể `Row` mới chứa hai nút, ví dụ `Row::Actions(Vec<Button>)`).
- Kéo thanh trượt là thấy ngay trên island (xem trước); phần vạch xem trước bằng một vạch mẫu vẽ trong bảng. "Áp dụng" lưu vào `HKCU\Software\WindyPill`; "Hoàn tác" và đóng bảng khi chưa áp dụng thì trả về giá trị đã lưu.
- Độ rộng/độ dày idle chỉ đổi hình Idle (và Line); hình Expanded và Panel giữ 380 DIP.

### Cấu hình

- Lưu trong `HKCU\Software\WindyPill` cạnh các giá trị TaskbarGuard: `AutoHide`, `Color`, `Opacity`, `PillWidth`, `PillHeight`, `LineThickness`, `LineWidth`. Đọc một lần lúc khởi động; giá trị lạ thì kẹp về khoảng hợp lệ.
- `windypill-core` có `struct Appearance` thuần (giá trị mặc định, kẹp, chuyển đổi) để test.

## Thứ tự làm

Làm ngay sau Task 6 của kế hoạch bảng hệ thống (cùng sửa `island.rs`, `geometry.rs`, `main.rs`), trước Task 7. Kế hoạch: `docs/superpowers/plans/2026-12-01-overlay-mode.md`.

## Kiểm chứng

- `cargo test`: `Appearance` kẹp giá trị; hình Line; chuyển Idle↔Line theo thời gian (logic thuần); model bảng Tuỳ chỉnh (xem trước, áp dụng, hoàn tác).
- Thử tay với Bill: app maximize lấp kín mép trên; bấm được tab trình duyệt khi island ở Line; 2 s thu, 300 ms hiện; menu chuột phải đủ 6 mục; tuỳ chỉnh rồi hoàn tác/áp dụng; khởi động lại vẫn giữ cấu hình; game/video toàn màn hình thu island về vạch, rê chuột lên vạch thì hiện lại.
- Đo lại `measure.ps1 -BaselineProcess explorer` với tự ẩn bật.

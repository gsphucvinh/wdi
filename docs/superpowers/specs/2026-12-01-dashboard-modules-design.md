# Giai đoạn 1b · Khung dashboard module — thiết kế

Bill duyệt hành vi ngày 2026-12-01 (tìm kiếm: lọc ô + lệnh; tuỳ biến: menu chuột phải; mở: bấm thân viên thuốc + Alt+Space; ô lúc nghỉ: để 1c).
Nhánh `feat/dashboard-modules`. Nền: Giai đoạn 1a (`docs/superpowers/specs/2026-12-01-system-panels-design.md`).

## Mục tiêu

Có dashboard trong island và một khung module chung, để Giai đoạn 1c chỉ việc thêm module (nhạc, timer, lịch…) mà không sửa khung.
Xong khi: Bill mở dashboard bằng chuột hoặc Alt+Space, tìm và chạy lệnh bằng bàn phím, ghim/bỏ ghim/dời ô, và các ô Wi-Fi, Bluetooth, Âm lượng, Pin, Đồng hồ hoạt động; ngân sách lúc nghỉ không đổi.

## Hành vi

**Mở**
- Bấm trái vào thân viên thuốc (không trúng icon hệ thống hay icon khay) → mở dashboard.
- Alt+Space (`RegisterHotKey`) → mở dashboard, ô tìm kiếm có focus sẵn. Phím bị app khác giữ (vd. PowerToys Run còn chạy): island hiện lỗi tự tắt "Alt+Space đang bị app khác dùng" (đếm ngược 3 s như `notice.rs`), bấm chuột vẫn mở được.
- Dashboard dùng khung bảng hiện có: hàng 1 (đồng hồ + icon hệ thống) giữ nguyên, nội dung bên dưới; rộng 380 DIP, cao theo nội dung, tối đa 360 DIP.

**Đóng**
- Esc: ô tìm có chữ → xoá chữ; ô tìm rỗng → đóng.
- Bấm lại thân viên thuốc, Alt+Space lần nữa, hoặc chuột rời island 800 ms (như bảng). Ô tìm đang có chữ thì không đóng khi chuột rời (như ô mật khẩu).
- Bấm icon hệ thống khi dashboard mở → chuyển sang bảng đó (như giữa các bảng hiện nay).

**Bố cục**
- Trên cùng: ô tìm kiếm cao 36 DIP, chữ gợi ý "Tìm ô hoặc lệnh…".
- Dưới: lưới 4 cột, ô 83 × 72 DIP, khe 8 DIP, bo góc 10 DIP, nền trắng 8%, hover trắng 14%. Mỗi ô: icon (glyph hiện có) trên, tên 13 DIP, dòng trạng thái phụ 11 DIP trắng 62%.
- Ô cuối "+" chỉ hiện khi có module đang ở mức Ẩn.

**Ô trong 1b** (thứ tự mặc định)

| Ô | Dòng phụ | Bấm |
|---|---|---|
| Wi-Fi | tên mạng đang nối / "Tắt" / "Chưa kết nối" | mở bảng Wi-Fi |
| Bluetooth | tên thiết bị âm thanh đang nối / "Bật" / "Tắt" (không có adapter: không có ô) | mở bảng Bluetooth |
| Âm lượng | "65%" / "Tắt tiếng" | mở bảng Âm lượng |
| Pin | "82% · Đang sạc" (không có pin: không có ô) | mở bảng Pin |
| Đồng hồ | "Thứ Ba, 1/12" | mở `ms-settings:dateandtime` |

- Bảng mở từ ô có nút ← ở đầu bảng để quay lại dashboard; mở bảng bằng icon hệ thống thì không có nút ←.
- Dòng phụ lấy từ trạng thái island đã có; phần thiếu (tên mạng, tên thiết bị BT) đọc một lần ở luồng phụ khi dashboard mở, hiện "…" tới khi có. Không watcher nào chạy khi dashboard đóng.

**Tìm kiếm** (gõ qua hook bàn phím như ô nhập hiện có, chạy được với EVKey Telex)
- Có chữ: lưới được thay bằng danh sách kết quả, mỗi hàng 36 DIP: tên lệnh + tên module mờ bên phải. Không có kết quả: hàng "Không tìm thấy".
- Khớp: không phân biệt hoa thường và dấu tiếng Việt, bỏ dấu "-" và khoảng trắng ("wifi" khớp "Wi-Fi", "am luong" khớp "Âm lượng"); từ đầu tên xếp trước, chứa giữa tên xếp sau.
- Lệnh trong 1b: mỗi ô có lệnh "Mở <tên ô>"; thêm: Bật Wi-Fi / Tắt Wi-Fi, Bật Bluetooth / Tắt Bluetooth, Tắt tiếng / Bật tiếng, Chế độ pin: Tiết kiệm / Cân bằng / Hiệu năng cao. Chỉ hiện lệnh đúng trạng thái (Wi-Fi đang bật thì chỉ có "Tắt Wi-Fi").
- ↑/↓ chọn hàng (hàng đầu được chọn sẵn), Enter chạy hàng đang chọn, bấm chuột chạy hàng đó. Lệnh "Mở …" chuyển sang bảng; lệnh bật/tắt chạy rồi đóng dashboard; lỗi thì hiện lỗi tự tắt như bảng.
- Không tìm app, file hay web (Giai đoạn 4).

**Tuỳ biến**
- Chuột phải một ô: menu Bỏ ghim · Dời sang trái · Dời sang phải (mục không làm được thì mờ). Dùng menu chuột phải hiện có (`crates/platform/src/context_menu.rs`).
- Bỏ ghim → module sang mức Ẩn, ô biến mất, lệnh vẫn tìm được.
- Ô "+" → danh sách module đang Ẩn (hàng 36 DIP); bấm một hàng → ghim lại vào cuối lưới, quay về lưới.
- Không có kéo thả trong 1b.

## Khung module

- `crates/core/src/module/` (không phụ thuộc crate `windows`): `ModuleId`, `ModuleLevel { Off, Hidden, Pinned }`, `TileSpec { glyph, title, subtitle }`, `CommandSpec { id, title, module }`, trait `Module` (id, tên, nhóm, ô theo trạng thái hiện tại, lệnh theo trạng thái hiện tại, xử lý khi bấm ô / chạy lệnh → `Vec<Action>`).
- `ModuleRegistry`: danh sách module, mức, thứ tự ô; hàm thuần cho ghim / bỏ ghim / dời trái / dời phải; tìm kiếm (`search(query) -> Vec<CommandSpec>`) là hàm thuần có test.
- Mức Off: module không được tạo. Nhóm Lõi (cả 5 module 1b) chỉ có Ẩn / Ghim; Off dành cho module tuỳ chọn từ 1c trở đi.
- Lưu bền: `HKCU\Software\WindyPill\Modules`, mỗi module một giá trị DWORD (0 Off, 1 Ẩn, 2 Ghim), thứ tự ô trong giá trị `Order` (REG_SZ, id cách nhau bởi dấu phẩy). Giá trị lạ hay thiếu → dùng mặc định; id không biết bỏ qua; module mới chưa có trong `Order` thêm vào cuối.
- Dashboard là một `PanelModel` mới (`PanelKind::Dashboard`), dựng từ registry; lưới ô là một kiểu `Row` mới để vẽ và hit-test theo `layout.rs`. Bảng con ghi nhớ "mở từ dashboard" để vẽ nút ←.
- Năm module 1b bọc các bảng 1a sẵn có, không viết lại logic Wi-Fi / BT / âm lượng / pin.

## Ngân sách và ràng buộc

- Giữ nguyên mọi ràng buộc 1a (`.superpowers/sdd/2026-12-01-system-panels/global-constraints.md`): lúc nghỉ 0 timer, CPU < 0,1%, RAM ≤ explorer, mọi callback trong `worker::guard_callback`, không `f32::clamp` với cận tính ra.
- Dashboard đóng: không timer, không watcher, không luồng phụ. Hotkey Alt+Space đăng ký một lần lúc khởi động (không tốn khi nghỉ).
- Registry đọc một lần lúc khởi động, ghi khi tuỳ biến.

## Kiểm thử

- Test thuần trong `crates/core/tests/`: tìm kiếm (bỏ dấu, thứ tự, lệnh theo trạng thái), ghim/bỏ ghim/dời, đọc `Order` hỏng/thiếu, layout lưới và hit-test (4 cột, ô "+", cuộn khi > 360 DIP), Esc hai bước, ↑/↓/Enter.
- Thử tay (Bill, ≤ 15 điểm, gom cuối): mở bằng chuột và Alt+Space, Alt+Space khi PowerToys Run còn chạy, gõ tiếng Việt có dấu với EVKey, chạy lệnh bằng phím, ghim/bỏ ghim/dời rồi khởi động lại vẫn giữ, nút ← từ bảng con, DPI 100/150%, đo `measure.ps1` 10 phút.

## Không làm trong 1b

Kéo thả ô; chọn module cho ô trái/phải lúc nghỉ (1c); module mới (nhạc, timer, lịch — 1c); tìm app/file/web (Giai đoạn 4); trang cài đặt riêng; đổi phím tắt.

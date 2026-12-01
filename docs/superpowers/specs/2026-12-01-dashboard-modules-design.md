# Giai đoạn 1b · Dashboard nhiều trang và trình chuyển app — thiết kế

Bill duyệt hành vi ngày 2026-12-02 (thay bản 2026-12-01 dạng lưới ô). Nhánh `feat/dashboard-modules`.
Nền: Giai đoạn 1a (`docs/superpowers/specs/2026-12-01-system-panels-design.md`). Mockup: `.superpowers/brainstorm/layout-v2.html` (git-ignored).

## Ý định

Taskbar đã bị ẩn, nên việc quan trọng nhất của island là **chuyển nhanh sang app đang mở mà không cần Alt+Tab**.
Rê vào island chỉ kéo dài viên thuốc với thông tin cơ bản; **bấm** vào mới mở dashboard: trang đầu là ô tìm + dải icon to các app đang mở; lăn chuột lật sang các trang module (Điều khiển nhanh, sau này Nhạc, Hệ thống…); footer nhỏ chỉ có icon.
Danh sách cửa sổ được kéo từ Giai đoạn 2 lên Giai đoạn 1b vì thiếu nó thì ẩn taskbar không dùng được hằng ngày.

**Xong khi:** Bill dùng island thay taskbar để chuyển app cả ngày (chuột hoặc Alt+Space + gõ), mở được khay, cài đặt, nguồn, Start từ footer; ngân sách lúc nghỉ không đổi.

**Không làm (non-goals):** app ghim / jump list (Giai đoạn 2), kéo thả sắp xếp app, quản lý desktop ảo, danh sách riêng theo từng màn hình, tự quét ổ đĩa / tự đánh chỉ mục file, gợi ý web khi gõ (cần mạng), trang Nhạc / Hệ thống (1c).

**Thất bại dù chạy đúng (anti-goals):** dashboard bật nhầm và che thứ đang làm; bấm icon mà cửa sổ không lên trước (Windows chặn đổi foreground); app nhảy chỗ liên tục khiến tay không quen vị trí; lúc nghỉ tốn hơn trước.

## Cách làm (đã chọn)

| Cách | Đánh đổi | |
|---|---|---|
| **1. Mở rộng khung bảng hiện có**: dashboard là một `PanelModel` trong cửa sổ island; thumbnail `DwmRegisterThumbnail` vẽ thẳng vào cửa sổ island | Dùng lại đóng/mở, rời chuột, hit-test, DPI đã kiểm chứng ở 1a; một cửa sổ. Thumbnail là hình chữ nhật (bọc trong khung tối bo góc) | **Bill chọn** |
| 2. Dashboard là cửa sổ riêng dưới viên thuốc | Tự do kích thước, nhưng phải điều phối chuột/focus giữa hai cửa sổ, thêm RAM, làm lại phần đóng/mở | bỏ |
| 3. Thumbnail bằng `PrintWindow` vẽ D2D | Bo góc đẹp nhưng tốn CPU mỗi lần rê, ảnh không sống, game/video ra màn đen | bỏ |

## Hành vi

**Mở / đóng**
- **Rê** chuột vào viên thuốc 300 ms → viên thuốc kéo dài (trạng thái "mở rộng") hiện thông tin cơ bản: đồng hồ và icon hệ thống (Bluetooth, mạng, âm lượng, pin) như hiện nay. Hàng icon khay cũ bỏ khỏi trạng thái này; icon khay chuyển vào footer ⌃. Vạch tự ẩn và app toàn màn hình giữ nguyên hành vi 1a.
- **Bấm** trái vào thân viên thuốc (không trúng icon hệ thống), lúc nghỉ hay lúc mở rộng → mở dashboard ở **trang 1**. Rê không bao giờ tự mở dashboard.
- Alt+Space (`RegisterHotKey`) → mở dashboard trang 1, ô tìm có focus. Alt+Space lần nữa → đóng. Phím bị app khác giữ: dashboard hiện dòng lỗi `Alt+Space đang bị app khác dùng` đếm ngược 3 s; mỗi lần mở dashboard thử đăng ký lại.
- Bấm lại hàng 1 của dashboard (không trúng icon) → đóng.
- Đóng: chuột rời island 800 ms (không đóng khi ô tìm có chữ hoặc lệnh nhanh đang chạy), Esc (ô tìm có chữ → xoá chữ trước), sau khi chuyển sang một app, Alt+Space.
- Bấm icon hệ thống ở hàng 1 khi dashboard mở → chuyển sang bảng hệ thống đó như 1a; bảng mở từ dashboard có hàng `← Dashboard` ở đầu.
- App toàn màn hình: giữ nguyên hành vi 1a (thu thành vạch).

**Khung dashboard**
- Dashboard nổi đè lên cửa sổ khác (island là overlay như 1a), không đẩy cửa sổ nào; cao tối đa 60% chiều cao vùng làm việc của màn hình chứa island, dài hơn thì cuộn trong trang.
- Rộng 540 DIP. Hàng 1 (đồng hồ + icon hệ thống) giữ nguyên. Dưới là **vùng trang**, dưới cùng là **footer**.
- Mỗi trang cao theo nội dung của nó; đổi trang thì dashboard đổi chiều cao có hiệu ứng.
- Lăn chuột trên vùng trang → trang kế / trang trước (một nấc một trang, không vòng). Trên thanh trượt âm lượng con lăn vẫn đổi âm lượng như 1a.
- Cột chấm ở mép phải vùng trang: chấm dài màu nhấn `#0A84FF` = trang hiện tại; bấm chấm để nhảy trang.
- Thứ tự trang 1b cố định: (1) App, (2) Điều khiển nhanh. Module 1c thêm trang vào sau.

**Trang 1 · App**
- Trên: ô tìm cao 36 DIP, gợi ý `Tìm app, cài đặt, file hoặc web…`.
- Dưới: dải icon 44 DIP kèm tên app 11 DIP, gom các cửa sổ theo app. Tối đa **2 hàng**; nếu không đủ chỗ, ô cuối là `⋯ +N` → bấm mở **danh sách** (hàng icon + tiêu đề cửa sổ) các app còn lại, có `←` quay lại.
- App có nhiều cửa sổ: số đếm góc trên phải. App đang có cửa sổ foreground: gạch xanh dưới icon. App đang nháy cần chú ý (`HSHELL_FLASH`): chấm cam.
- Thứ tự: **cố định theo thứ tự mở** (cửa sổ đầu tiên của app mở trước thì đứng trước). Cửa sổ có sẵn lúc WindyPill khởi động xếp theo z-order lúc đó. App đóng hết cửa sổ thì biến mất, các app khác dồn lại.
- App giữ chỗ chừng nào còn ít nhất một cửa sổ mở (thứ tự theo cửa sổ cũ nhất còn sống).
- Cửa sổ được liệt kê như Alt+Tab: mọi màn hình, chỉ desktop ảo hiện tại; hiện, có tiêu đề, không `WS_EX_TOOLWINDOW`, không bị cloak, cửa sổ gốc (hoặc có `WS_EX_APPWINDOW`); bỏ cửa sổ của WindyPill.
- "Cửa sổ dùng gần nhất" theo lịch sử kích hoạt WindyPill ghi từ shell hook; cửa sổ có trước khi WindyPill chạy lấy theo z-order lúc khởi động.
- Gom theo AppUserModelID nếu cửa sổ có, nếu không theo đường dẫn exe (app UWP lấy theo cửa sổ con thật, không gom hết vào `ApplicationFrameHost`).
- Bấm trái icon:
  - app một cửa sổ → đưa cửa sổ đó lên trước (khôi phục nếu thu nhỏ) rồi đóng dashboard;
  - app đang foreground và chỉ một cửa sổ → thu nhỏ nó (như taskbar);
  - app nhiều cửa sổ → đưa cửa sổ dùng gần nhất của app lên trước.
- Rê icon 400 ms → **dải thumbnail** ngay dưới dashboard (island tạm cao thêm): mỗi cửa sổ của app một thumbnail rộng 160 DIP giữ tỉ lệ, tiêu đề dưới; tối đa 3 mỗi hàng, 2 hàng; nhiều hơn thì hàng cuối là danh sách tiêu đề. Thumbnail sống (DWM). Cửa sổ thu nhỏ: icon app + `Đã thu nhỏ`. Rê thumbnail hiện nút `×` đóng cửa sổ đó. Bấm thumbnail → đưa cửa sổ đó lên.
- Chuột phải icon app: menu `Mở cửa sổ mới` · `Đóng tất cả cửa sổ` (gửi `WM_CLOSE`, app tự hỏi lưu).
**Tìm kiếm đa năng** (Bill duyệt 2026-12-02, thay PowerToys Run và ô search taskbar)
- Gõ tiếng Việt bình thường (EVKey/Telex qua hook bàn phím như ô nhập 1a), Ctrl+V dán được. Gõ → thay dải icon bằng danh sách kết quả **chia nhóm**, mỗi nhóm có tiêu đề nhỏ, theo thứ tự và giới hạn:

| Nhóm | Nguồn | Tối đa | Enter / bấm |
|---|---|---|---|
| Cửa sổ đang mở | danh sách app (tiêu đề, tên app) | 5 | đưa cửa sổ lên |
| App | app đã cài: mọi mục trong `shell:AppsFolder` (Start Menu + app Store) | 5 | mở app |
| Cài đặt | bảng trang Settings có tên + từ khoá tiếng Việt → `ms-settings:…` | 3 | mở trang Settings |
| Lệnh | lệnh module (Bật/Tắt Wi-Fi…) | 3 | chạy lệnh |
| File | chỉ mục Windows Search có sẵn (tên file/thư mục), hỏi ở luồng phụ sau khi ngừng gõ 150 ms | 5 | mở file / thư mục; Ctrl+Enter mở thư mục chứa |
| Web | luôn có một hàng `Tìm trên Google: <chữ>`; Tab đổi sang `Tìm trên YouTube` | 1 | mở trình duyệt mặc định |

- Hàng đầu tiên có kết quả được chọn sẵn; ↑/↓ đi qua mọi nhóm (bỏ tiêu đề nhóm). Nhóm File hiện `Đang tìm…` tới khi có kết quả; Windows Search tắt hoặc lỗi thì nhóm File chỉ có hàng `Tìm file trong Explorer` (mở `search-ms:`).
- Khớp không phân biệt hoa thường và dấu tiếng Việt, bỏ `-` và khoảng trắng; khớp đầu tên xếp trước khớp giữa tên, khớp từ khoá xếp sau. Nhóm không có kết quả thì không hiện (trừ Web).
- WindyPill không tự gọi mạng: hàng Web chỉ mở trình duyệt khi người dùng chọn.
- Danh sách app đã cài đọc ở luồng phụ khi ô tìm nhận chữ đầu tiên, giữ tới khi dashboard đóng (không giữ lúc nghỉ). Icon chỉ đọc cho hàng đang hiện.

**Trang 2 · Điều khiển nhanh**
- Lưới ô 5 cột, ô cao 72 DIP, khe 8 DIP, bo 10 DIP, nền trắng 8%, hover 14%; icon, tên 13 DIP, dòng phụ 11 DIP trắng 62%.

| Ô | Dòng phụ | Bấm |
|---|---|---|
| Wi-Fi | tên mạng / `Tắt` / `Chưa kết nối` | bảng Wi-Fi |
| Bluetooth (chỉ khi có adapter) | thiết bị âm thanh đang nối / `Bật` / `Tắt` | bảng Bluetooth |
| Âm lượng | `65%` / `Tắt tiếng` | bảng Âm lượng |
| Pin (chỉ khi có pin) | `82% · Đang sạc` | bảng Pin |
| Đồng hồ | `Thứ Ba, 1/12` | `ms-settings:dateandtime` |

- Dòng phụ chưa đọc xong hiện `…`; phần thiếu đọc một lần ở luồng phụ khi dashboard mở.
- Chuột phải ô: `Bỏ ghim` · `Dời sang trái` · `Dời sang phải`; ô `+` cuối (chỉ khi có ô bị bỏ ghim) mở danh sách để ghim lại. Lưu trong `HKCU\Software\WindyPill\Modules` (DWORD mỗi module: 0 Off, 1 Ẩn, 2 Ghim; thứ tự trong `Order`, REG_SZ). Năm module này thuộc nhóm Lõi: chỉ Ẩn / Ghim.
- Lệnh tìm được (theo trạng thái): `Mở <ô>`, `Bật/Tắt Wi-Fi`, `Bật/Tắt Bluetooth`, `Tắt tiếng / Bật tiếng`, `Chế độ pin: Tiết kiệm / Cân bằng / Hiệu năng cao`. Lệnh bật/tắt: hiện `Đang thực hiện…`, xong thì đóng dashboard, lỗi thì `Không thực hiện được` đếm ngược 3 s.

**Footer** (cao 30 DIP, chỉ icon, rê vào hiện tên nhỏ)
- Trái: ⚙ Cài đặt (mở bảng Tuỳ chỉnh nhanh có sẵn từ 1a, `crates/core/src/panel/customize.rs`) · ⌃ App chạy nền · ⏻ Nguồn. Phải: ⊞ Start.
- ⌃ → vùng trang hiện lưới icon khay (bấm trái/phải chuyển cho app như khay hiện nay), có `←`.
- ⏻ → menu `Khoá` · `Ngủ` · `Đăng xuất` · `Khởi động lại` · `Tắt máy`.
- ⊞ → mở Start của Windows (gửi phím Win).
- Bật/tắt footer: một dòng công tắc trong bảng Tuỳ chỉnh nhanh, lưu `HKCU\Software\WindyPill\Footer` (DWORD, mặc định 1). Tắt footer thì ⚙ và ⌃ vẫn có trong menu chuột phải của island.

## Khung module

- `crates/core/src/module/` (không phụ thuộc crate `windows`): `ModuleId`, `ModuleLevel`, `TileSpec`, lệnh và tìm kiếm thuần (có test); registry thứ tự/mức đọc ghi qua platform.
- Một module đóng góp **ô** (trang Điều khiển nhanh), **trang** riêng (từ 1c), và **lệnh** cho tìm kiếm.
- Danh sách cửa sổ là phần lõi của dashboard, không phải module tắt được.

## Ngân sách và ràng buộc

- Giữ mọi ràng buộc 1a (`.superpowers/sdd/2026-12-01-system-panels/global-constraints.md`): lúc nghỉ 0 timer, CPU < 0,1%, RAM ≤ `explorer.exe`, vòng lặp chính không chặn, việc chặn ở luồng phụ.
- Theo dõi cửa sổ bằng `RegisterShellHookWindow` (chỉ chạy khi cửa sổ mở / đóng / đổi tên / kích hoạt / nháy) — được phép chạy cả lúc nghỉ vì không đánh thức định kỳ.
- Icon app: cache theo app đang mở, bỏ khi app đóng hết cửa sổ.
- Thumbnail DWM chỉ đăng ký khi dải thumbnail đang hiện; ẩn dải thì huỷ hết.
- Dashboard đóng: không timer, không luồng phụ, không thumbnail.

## Giữ nguyên từ 1a

- Menu chuột phải của viên thuốc, hành vi bấm icon hệ thống, mã khay (bấm trái/phải chuyển cho app) dùng lại nguyên cho lưới khay của ⌃.
- Alt+Space chiếm luôn phím menu cửa sổ của Windows (như PowerToys Run).

## Sau 1b (không làm bây giờ)

- Thông tin ở viên thuốc mở rộng chọn theo cài đặt người dùng (RAM, nhiệt độ CPU, thời tiết…): làm ở 1c cùng khung module "ô lúc nghỉ". Thời tiết cần mạng (lệch nguyên tắc offline, phải hỏi Bill cách gọi); nhiệt độ CPU trên đa số máy cần quyền admin hoặc driver.

## Để lại cho người build

- Cách đưa cửa sổ lên trước từ cửa sổ `WS_EX_NOACTIVATE` vượt khoá foreground của Windows (thử `SetForegroundWindow`, `AllowSetForegroundWindow`, tiêm phím Alt, `SwitchToThisWindow`); không dùng UIAccess hay cách cần ký số. Task đầu là spike kiểm chứng cùng thumbnail DWM trong cửa sổ island; không cách nào chạy ổn thì dừng, báo Bill.
- Kích thước chữ / khoảng cách chi tiết ngoài các số ở trên; hiệu ứng lật trang (ngắn, ≤ 200 ms).
- Lấy icon app (`WM_GETICON`, icon lớp, hay icon exe qua `app_icon.rs`), tên app (FileDescription hay tên exe).

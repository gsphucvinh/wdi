# WindyPill — Bảng hệ thống trên island (âm lượng, pin, Wi-Fi, Bluetooth) — Thiết kế

Ngày: 2026-12-01. Bill đã chọn cách A (vẽ bảng ngay trong island). Dòng ghi **(Claude quyết)** là đề xuất của Claude, Bill sửa được bất cứ lúc nào.

## Mục đích

Hiện nay bấm icon mạng/âm lượng/pin trên island thì mở flyout hoặc Settings của Windows (đã chạy đúng, Bill xác nhận 2026-11-30).
Bill muốn thay bằng bảng điều khiển riêng xổ ra ngay trên island: thông tin và thao tác thường dùng xong trong 1–2 click, không rời island.
Chỉ nút "Cài đặt" ở cuối mỗi bảng mới mở trang Settings đầy đủ của Windows.

Bộ widget làm ở đây là nền cho khung module của island mở rộng ở giai đoạn sau (mục cuối).

## Mục tiêu

- **Âm lượng:** thanh trượt kéo/bấm, nút tắt tiếng, chọn loa đầu ra (Claude quyết), cuộn chuột trên icon âm lượng chỉnh ±2% không cần mở bảng (Claude quyết).
- **Pin:** phần trăm lớn, trạng thái sạc / thời gian còn lại, chọn nhanh chế độ hiệu năng (Tiết kiệm pin · Cân bằng · Hiệu suất cao), trạng thái Trình tiết kiệm pin.
- **Wi-Fi:** bật/tắt Wi-Fi, danh sách mạng (mạng đang nối ở đầu), nối mạng đã lưu, nối mạng mới có mật khẩu nhập ngay trên island, nối mạng mở, ngắt kết nối, báo trạng thái và lỗi ngay trong bảng (đang nối, sai mật khẩu…).
- **Bluetooth:** icon mới trên island; bật/tắt Bluetooth, danh sách thiết bị đã ghép đôi kèm trạng thái, kết nối/ngắt thiết bị âm thanh (tai nghe, loa), thêm thiết bị mới với mã PIN hoặc xác nhận mã ngay trên island.
- Mỗi bảng có hàng cuối "Cài đặt …" mở trang `ms-settings:` tương ứng. Chuột phải icon vẫn mở thẳng Settings như hiện nay.

## Không làm lần này

- Wi-Fi doanh nghiệp (802.1X), mạng ẩn, quên mạng, hotspot, VPN: hàng mạng doanh nghiệp hiện mờ, bấm thì mở Settings.
- Gỡ ghép đôi, gửi file, cài đặt riêng của thiết bị Bluetooth.
- Âm lượng theo từng app, micro.
- Bật/tắt Trình tiết kiệm pin trực tiếp (Windows không có API công khai): nút dẫn tới Settings.
- Windows 11: làm sau (quyết định chung), nhưng chỉ chọn API chạy được cả trên Windows 11.

## Không được xảy ra

- Island khựng hoặc vòng lặp chính bị chặn khi quét Wi-Fi/Bluetooth hay chờ kết nối.
- Tốn tài nguyên lúc bảng đóng: không theo dõi nền, không timer, không đăng ký thông báo hệ thống.
- Mật khẩu/PIN lộ ra: không ghi log, không giữ sau khi gửi (xoá bộ đệm), không gửi đi đâu ngoài API của Windows.
- Phải ra Settings cho thao tác cơ bản đã liệt kê ở Mục tiêu.

## Ràng buộc

- **Ngân sách tài nguyên mới (Bill, 2026-11-30):** RAM được có dung sai, miễn WindyPill không nặng hơn taskbar gốc của Windows.
  Mốc này thay cho "RAM nghỉ ≤ 30 MB" của kế hoạch tổng và là tiêu chí RAM của Cổng A trên Windows 10.
  Mốc so sánh: working set, private bytes và CPU của `explorer.exe` lúc nghỉ, không mở cửa sổ File Explorer nào, đo trên cùng máy bằng cùng script.
  Lúc nghỉ WindyPill phải ≤ mốc đó; CPU nghỉ < 0,1%, 0 timer định kỳ, 0 request mạng vẫn giữ nguyên.
  Bảng đang mở được tốn thêm; đóng bảng thì về mức nghỉ trong ~5 giây (trừ DLL đã nạp).
- Rust + `windows` 0.62, vẽ bằng `Gfx` hiện có (D2D trên DirectComposition, vẽ từng khung nhịp `DwmFlush` khi có hiệu ứng).
- Vòng lặp chính một luồng. Việc chặn (quét, kết nối, WinRT async) chạy ở luồng phụ, gửi kết quả về cửa sổ island bằng `PostMessage`, rồi vào hàng `Ev` như các sự kiện hiện có.
- Làm và kiểm chứng trên Windows 10 22H2, 125%, máy của Bill.

## Cách làm đã cân nhắc

- **A. Vẽ bảng ngay trong island bằng D2D (Bill chọn).** Island giãn thêm chiều cao; thanh trượt, danh sách, nút gạt, ô nhập mật khẩu đều do `Gfx` vẽ, dùng lại spring và cách vẽ từng khung. Đúng kiểu Dynamic Island, nhẹ nhất, một cửa sổ. Phải tự làm bộ widget nhỏ, phần khó là ô nhập một dòng.
- **B. Lai: bảng trên island, mật khẩu/PIN bật hộp thoại riêng.** Dễ hơn nhưng trái ý Bill (mọi thao tác ngay trên island). Loại.
- **C. Nhúng WebView2, dựng bảng bằng HTML.** Làm UI nhanh nhưng thêm ~80–150 MB RAM, nặng hơn `explorer.exe`. Loại.

## Thiết kế

### Trạng thái và hình của island

- `PillState` thêm `Panel(PanelKind)`, `PanelKind = Volume | Battery | Network | Bluetooth`.
- Bảng rộng 380 DIP như viên thuốc mở rộng. Hàng 1 (ngày, giờ, icon hệ thống) giữ nguyên; icon của bảng đang mở được tô nền sáng. Hàng icon khay ẩn; nội dung bảng nằm dưới hàng 1.
- Chiều cao bảng theo nội dung, tối đa ~360 DIP; danh sách dài thì cuộn bằng con lăn trong bảng.
- Hiệu ứng: spring giữa hai hình bất kỳ (rộng, cao, bán kính góc), thay cho `progress` 0→1 hiện tại. Đổi bảng này sang bảng khác cũng chạy spring chiều cao; nội dung cũ mờ đi, nội dung mới hiện ra.
- **Cửa sổ không được chặn chuột ngoài viên thuốc** (Claude quyết): khi đứng yên, cửa sổ chỉ to bằng hình hiện tại cộng lề shadow; trước hiệu ứng nới ra bằng hình lớn hơn trong hai hình, xong hiệu ứng thu lại. Lý do: vùng cửa sổ (`SetWindowRgn`) cắt luôn hình vẽ DirectComposition (nguyên nhân viền rỗ đã sửa hôm 30/11), nên không dùng vùng để giới hạn chuột khi mở rộng; cửa sổ cao ~420 DIP không vùng sẽ chặn chuột vào app phía dưới.

```
┌──────────────────────────────────────────┐
│ Thứ 3, 1/12        00:12     ᛒ 📶 [🔊] 🔋 │  ← hàng 1, icon đang mở tô sáng
│ ──────────────────────────────────────── │
│ 🔇  ━━━━━━━━━━━●━━━━━━━  62%              │  ← nút tắt tiếng · thanh trượt · số
│ Loa ra                                   │
│ ● Loa Realtek                            │
│ ○ Tai nghe WH-1000XM4                    │
│ ──────────────────────────────────────── │
│ ⚙ Cài đặt âm thanh                        │
└──────────────────────────────────────────┘

┌──────────────────────────────────────────┐
│ Thứ 3, 1/12        00:12     ᛒ [📶] 🔊 🔋 │
│ Wi-Fi                              [●══] │  ← nút gạt bật/tắt
│ 📶 Nha_Bill        Đã kết nối   [Ngắt]    │
│ 📶🔒 Cafe_5G                              │
│   ┌ Mật khẩu ••••••••          👁 ┐ [Nối] │  ← hàng mở ra khi bấm mạng mới có khoá
│ 📶🔒 Hang_xom                             │
│ 📶  Free_WiFi                             │
│ ⚙ Cài đặt mạng                            │
└──────────────────────────────────────────┘

┌──────────────────────────────────────────┐
│ Thứ 3, 1/12        00:12     ᛒ 📶 🔊 [🔋] │
│ 78%   Đang dùng pin · còn ~3 giờ 10 phút │
│ [ Tiết kiệm | ■Cân bằng■ | Hiệu suất ]    │  ← chọn chế độ hiệu năng
│ Trình tiết kiệm pin: Tắt              ›  │
│ ⚙ Cài đặt pin                             │
└──────────────────────────────────────────┘

┌──────────────────────────────────────────┐
│ Thứ 3, 1/12        00:12    [ᛒ] 📶 🔊 🔋 │
│ Bluetooth                          [●══] │
│ 🎧 WH-1000XM4      Đã kết nối   [Ngắt]    │
│ 🖱 MX Master 3     Đã kết nối             │  ← thiết bị không phải âm thanh: chỉ hiện trạng thái
│ 📱 Pixel 8         Chưa kết nối  [Nối]    │
│ ＋ Thêm thiết bị                          │  ← quét; ghép đôi, PIN hiện/nhập ngay tại đây
│ ⚙ Cài đặt Bluetooth                       │
└──────────────────────────────────────────┘
```

### Đóng/mở bảng

- Mở: bấm trái icon hệ thống khi island đang mở rộng. Bấm lại icon đó: về mở rộng. Bấm icon khác: đổi bảng.
- Chuột rời island khi đang mở bảng: giữ thêm 1,5 giây rồi đóng về idle; chuột quay lại thì huỷ (Claude quyết). Khi ô nhập đang nhận phím hoặc đang ghép đôi Bluetooth: không đóng vì chuột rời; đóng khi bấm ra ngoài (island mất kích hoạt), Esc, hoặc thao tác xong.
- Esc: đóng bảng. Phím ` + Space vẫn ẩn/hiện island như cũ.

### Bàn phím và ô nhập

- Island mặc định không nhận kích hoạt (`WS_EX_NOACTIVATE`). Khi ô nhập mở ra (do Bill vừa bấm vào island): nhớ cửa sổ đang foreground, kích hoạt island để nhận `WM_CHAR`/`WM_KEYDOWN`; đóng ô thì trả foreground lại.
- Ô nhập một dòng: che bằng •, nút mắt hiện/ẩn, con trỏ trái/phải, Backspace/Delete, Ctrl+V dán văn bản, Enter gửi, Esc huỷ. Mật khẩu Wi-Fi WPA: 8–63 ký tự; nút "Nối" mờ khi chưa hợp lệ. PIN Bluetooth: chỉ số.
- Không hỗ trợ bộ gõ tiếng Việt trong ô này. Rủi ro: EVKey Telex có thể biến "aa" thành "â" khi gõ mật khẩu — phải thử với Bill (xem Kiểm chứng).

### Bộ widget (thuần logic, test được bằng `cargo test`)

- Nằm trong `windypill-core` (không phụ thuộc `windows`): mô hình hàng của bảng (tiêu đề, thanh trượt, nút gạt, hàng danh sách có icon/phụ đề/nút cuối, nút chọn nhiều mức, ô nhập, dòng trạng thái, hàng "Cài đặt"), bố cục ra hình chữ nhật theo DPI, cuộn, hit-test trả về id widget, ánh xạ giá trị thanh trượt ↔ toạ độ, trạng thái ô nhập (chèn, xoá, con trỏ, dán, giới hạn độ dài, che).
- Mỗi bảng là một "model" thuần: từ trạng thái hệ thống dựng ra danh sách hàng; từ thao tác trên widget trả về `Action` (ví dụ `WifiConnect { ssid, password }`). Đây cũng là dạng một "module" sau này.
- `windypill-render` thêm phần vẽ các hàng bằng D2D/DirectWrite/SVG. Phong cách (Claude quyết): nền đen của island, chữ trắng 13 DIP, phụ đề trắng 62%, màu nhấn xanh `#0A84FF` cho thanh trượt và nút gạt đang bật, hover trắng 14% như hiện tại, hàng cao 36 DIP, bo góc 10 DIP.

### Lớp hệ thống (`windypill-platform`)

- **Âm thanh:** `IAudioEndpointVolume` đọc/ghi mức và tắt tiếng; `IAudioEndpointVolumeCallback` chỉ đăng ký khi bảng âm lượng mở (thấy thay đổi từ phím âm lượng). Danh sách loa ra: `IMMDeviceEnumerator::EnumAudioEndpoints` + tên thân thiện. Đổi loa mặc định: `IPolicyConfig` (COM không tài liệu, EarTrumpet/SoundSwitch dùng nhiều năm; Claude quyết) — lỗi thì ẩn phần chọn loa.
- **Pin và nguồn:** `GetSystemPowerStatus` (%, cắm sạc, thời gian còn lại, cờ tiết kiệm pin). Chế độ hiệu năng: `PowerGetEffectiveOverlayScheme`/`PowerSetActiveOverlayScheme` trong `powrprof.dll` (không tài liệu, chính thanh trượt pin của Windows 10 dùng), nạp bằng `GetProcAddress` để thiếu hàm thì ẩn phần chọn chứ không crash. Ba mức: Tiết kiệm pin `961CC777-2547-4F9D-8174-7D86181B8A7A`, Cân bằng `00000000-0000-0000-0000-000000000000`, Hiệu suất cao `DED574B5-45A0-4F42-8737-46345C09C238`. Overlay chỉ có tác dụng khi gói nguồn đang là Balanced: gói khác thì hiện tên gói và ẩn phần chọn.
- **Wi-Fi (`wlanapi`):** mở handle khi bảng mở, đóng khi bảng đóng. Bật/tắt bằng radio phần mềm (`wlan_intf_opcode_radio_state`). `WlanScan` + `WlanRegisterNotification` (quét xong, kết nối xong/thất bại, ngắt) chỉ khi bảng mở; callback chạy ở luồng WLAN, chuyển về island bằng `PostMessage`. Danh sách `WlanGetAvailableNetworkList`: gộp cùng SSID giữ sóng mạnh nhất, đánh dấu đang nối / đã lưu / bảo mật (mở, WPA2-PSK, WPA3-SAE, doanh nghiệp).
  Nối mạng đã lưu: `WlanConnect` theo profile. Mạng mới: tạo profile XML (SSID và mật khẩu phải escape XML), `WlanSetProfile` rồi `WlanConnect`. Sai mật khẩu (mã lỗi từ thông báo kết nối): báo "Sai mật khẩu" và xoá profile vừa tạo để không lưu mật khẩu sai. Ngắt: `WlanDisconnect`.
- **Bluetooth (WinRT, luồng phụ MTA):** có adapter không: kiểm tra nhanh lúc island giãn (quyết định có hiện icon). Bật/tắt: `Windows.Devices.Radios`. Thiết bị đã ghép đôi: `DeviceInformation::FindAllAsync` với selector Bluetooth Classic và LE, trạng thái từ `BluetoothDevice::ConnectionStatus`, loại thiết bị từ class of device để chọn icon.
  Kết nối/ngắt thiết bị âm thanh: thuộc tính `KSPROPSETID_BtAudio` (`ONESHOT_RECONNECT`/`ONESHOT_DISCONNECT`) qua `IKsControl` trên thiết bị âm thanh Bluetooth — cách Settings làm. **Phải thử riêng trước** trên tai nghe của Bill. Không được thì dự phòng bật/tắt dịch vụ âm thanh bằng `BluetoothSetServiceState`; vẫn không được thì nút "Nối" mở Settings và báo Bill. Thiết bị không phải âm thanh (chuột, bàn phím) tự kết nối: chỉ hiện trạng thái.
  Thêm thiết bị: `DeviceWatcher` tìm thiết bị chưa ghép đôi chỉ khi màn "Thêm thiết bị" mở; ghép đôi bằng `DeviceInformationCustomPairing` với các kiểu ConfirmOnly, DisplayPin, ConfirmPinMatch, ProvidePin — island hiện mã hoặc ô nhập PIN tương ứng.
- Mọi lệnh mở Settings dùng `ms-settings:sound`, `ms-settings:batterysaver`, `ms-settings:network-wifi`, `ms-settings:bluetooth`.

### Icon hệ thống

- Thứ tự trái → phải: Bluetooth, mạng, âm lượng, pin (Claude quyết). Bluetooth chỉ hiện khi máy có adapter; pin chỉ khi có pin (như hiện tại).
- Glyph mới `bluetooth_svg(state)` với ba trạng thái: tắt (mờ), bật, có thiết bị đang nối (thêm chấm).

### Luồng sự kiện

- `Ev` thêm: thao tác widget trên bảng, kết quả từ luồng phụ, phím khi ô nhập mở.
- `App` giữ một bộ điều khiển bảng: model của bảng đang mở, các handle/đăng ký chỉ sống khi bảng mở; mỗi khi model đổi thì đưa danh sách hàng mới cho `Island` vẽ.
- Bảng đóng: huỷ đăng ký thông báo, đóng handle WLAN, dừng `DeviceWatcher`, rồi (Claude quyết) gọi `SetProcessWorkingSetSize(-1, -1)` để trả bộ nhớ về mức nghỉ.

## Kiểm chứng

- `cargo test`: bố cục bảng ở 100/125/150%, hit-test, thanh trượt, ô nhập (chèn/xoá/dán/giới hạn), model → hàng, thao tác → `Action`, gộp và sắp xếp danh sách Wi-Fi, escape XML của profile.
- Đo: `explorer.exe` lúc nghỉ làm mốc; WindyPill nghỉ 10 phút sau khi đã mở từng bảng một lần; nhịp hiệu ứng mở/đổi bảng từ log `anim frames=`.
- Thử tay với Bill: từng bảng; mạng mới đúng và sai mật khẩu; gõ mật khẩu khi EVKey bật Telex; ngắt/nối tai nghe Bluetooth; ghép đôi điện thoại có PIN; chuột rời bảng khi đang nhập.

## Giai đoạn sau: dashboard module (định hướng, chưa thiết kế chi tiết)

Khớp với trạng thái "Dashboard" (trạng thái 4) và trait `Module` trong kế hoạch tổng (`WDI — Overall Plan.md`, mục Kiến trúc và Trải nghiệm island).
Hướng của Bill (2026-12-01): phần mở rộng của island thành các khối module, mỗi khối một cụm chức năng (app đang mở, thời tiết, công cụ…); thanh tìm kiếm rộng hết bề ngang ở trên cùng; icon khay gom thành một cụm hoặc một nút xổ ra; mỗi module thêm/bớt và cài đặt được.
Làm sau khi xong bảng hệ thống, mỗi lần một module, mỗi module một vòng thiết kế ngắn.

Đã có sẵn trong kế hoạch tổng:
- Mỗi module ba mức: Tắt (không nạp) · Bật nhưng ẩn (chỉ dùng qua phím tắt) · Ghim lên dashboard; kéo để sắp xếp. Module là cargo feature; tắt thì `init` không chạy.
- Ô tìm kiếm: bước đầu lọc app/cửa sổ đang mở; tìm file, Google/YouTube ở Giai đoạn 4. Alt+Space mở dashboard (phím của PowerToys Run).
- "App đang mở" là module danh sách cửa sổ của Giai đoạn 2; "Công cụ" gom các tiện ích của Giai đoạn 3.

Mới so với kế hoạch tổng:
- Module thời tiết (chưa có trong danh mục 28 module): nhóm Online, chỉ tải khi mở dashboard, có cache; nguồn dữ liệu chưa chọn.
- Khay gom thành một cụm/nút trên dashboard, thay cho hàng icon khay của viên thuốc mở rộng hiện nay.

Câu hỏi cho Bill ở vòng thiết kế dashboard:
- Dashboard to cỡ nào, lưới mấy cột; mở bằng bấm, rê chuột hay chỉ phím tắt (hiện rê chuột 300 ms mở viên thuốc mở rộng).
- Nguồn thời tiết và vị trí (tự nhập thành phố hay theo IP).
- Module công cụ gồm những gì ở bản đầu.
- Cấu hình module sửa ngay trên island hay trong trang cài đặt riêng (`windypill-settings.exe`, Slint — kế hoạch tổng).

Ràng buộc từ bây giờ: bộ widget, cơ chế bảng (`PanelModel`) và luồng `Action` ở trên phải dùng chung được cho module, không viết riêng cho bốn bảng hệ thống.

## Để người build tự quyết

Tên module/hàm cụ thể; cách tổng quát hoá spring sang hình bất kỳ; cách cuộn danh sách; thời lượng hiệu ứng đổi bảng; cách kích hoạt cửa sổ `WS_EX_NOACTIVATE` (bỏ cờ tạm thời nếu Windows từ chối); cờ profile Wi-Fi (theo người dùng hay toàn máy, tuỳ cái nào không cần quyền admin). Mỗi quyết định ghi một dòng `Ruling:` trong sổ tiến độ như Giai đoạn 0.

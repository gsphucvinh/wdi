//! Icon hệ thống vẽ bằng SVG (viewBox 0 0 24 24): nét trắng 1,8, đầu tròn, khớp phong cách island.
//! Windows 10 không cho mượn icon âm lượng/mạng/pin của Explorer (chúng không đi qua Shell_NotifyIcon),
//! nên WindyPill tự vẽ theo trạng thái đọc được.

/// Phần chưa "đạt" (sóng âm, vạch sóng) vẽ mờ để vẫn thấy hình đầy đủ.
const DIM: &str = "0.32";

fn svg(body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    )
}

fn op(on: bool) -> &'static str {
    if on { "1" } else { DIM }
}

/// Âm lượng: loa đặc, hai sóng theo mức; tắt tiếng thì dấu ×.
pub fn volume_svg(level: f32, muted: bool) -> String {
    let speaker = r##"<path d="M4 9.5h3l4.5-4v13L7 14.5H4z" fill="#fff"/>"##;
    let rest = if muted || level <= 0.0 {
        r##"<path d="M15.5 9.5l5 5M20.5 9.5l-5 5"/>"##.to_owned()
    } else {
        format!(
            r##"<path d="M15 9.5a3.5 3.5 0 0 1 0 5"/><path d="M17.5 7a7 7 0 0 1 0 10" opacity="{}"/>"##,
            op(level > 0.5)
        )
    };
    svg(&format!("{speaker}{rest}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Net {
    Offline,
    Ethernet,
    /// Số vạch sóng 1–3.
    Wifi(u8),
    /// Wi-Fi đã nối nhưng Windows báo không có Internet (Ruling C5): quạt sóng kèm dấu chấm than.
    WifiNoInternet(u8),
}

/// Mạng: quạt sóng Wi-Fi (vạch chưa đạt vẽ mờ), màn hình cho mạng dây, gạch chéo khi mất mạng, chấm than góc phải
/// dưới khi Wi-Fi không có Internet.
pub fn network_svg(net: Net) -> String {
    let bars = match net {
        Net::Ethernet => {
            return svg(r##"<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>"##)
        }
        Net::Offline => 0,
        Net::Wifi(b) | Net::WifiNoInternet(b) => b.clamp(1, 3),
    };
    let offline = net == Net::Offline;
    let mut s = format!(
        r##"<circle cx="12" cy="18.5" r="1.4" fill="#fff" stroke="none" opacity="{}"/><path d="M8.7 15.2a4.7 4.7 0 0 1 6.6 0" opacity="{}"/><path d="M5.9 12.4a8.6 8.6 0 0 1 12.2 0" opacity="{}"/><path d="M3 9.5a12.7 12.7 0 0 1 18 0" opacity="{}"/>"##,
        op(!offline),
        op(bars >= 1),
        op(bars >= 2),
        op(bars >= 3)
    );
    if offline {
        s.push_str(r##"<path d="M4 4l16 16"/>"##);
    }
    if matches!(net, Net::WifiNoInternet(_)) {
        s.push_str(r##"<path d="M20.5 13.5v3.6"/><circle cx="20.5" cy="20.4" r="1.1" fill="#fff" stroke="none"/>"##);
    }
    svg(&s)
}

/// Hàng mạng trong bảng Wi-Fi: quạt sóng theo `bars` (1–3, vạch chưa đạt vẽ mờ), ổ khoá nhỏ góc phải dưới khi
/// mạng có bảo mật.
pub fn wifi_svg(bars: u8, secured: bool) -> String {
    let bars = bars.clamp(1, 3);
    let mut s = format!(
        r##"<circle cx="12" cy="18.5" r="1.4" fill="#fff" stroke="none"/><path d="M8.7 15.2a4.7 4.7 0 0 1 6.6 0" opacity="{}"/><path d="M5.9 12.4a8.6 8.6 0 0 1 12.2 0" opacity="{}"/><path d="M3 9.5a12.7 12.7 0 0 1 18 0" opacity="{}"/>"##,
        op(bars >= 1),
        op(bars >= 2),
        op(bars >= 3)
    );
    if secured {
        s.push_str(r##"<rect x="17" y="17" width="6" height="5" rx="1" fill="#fff" stroke="none"/><path d="M18.3 17v-1.2a1.7 1.7 0 0 1 3.4 0V17" stroke-width="1.3"/>"##);
    }
    svg(&s)
}

/// Pin: vỏ bo góc, ruột theo phần trăm (đỏ khi ≤ 15% và không sạc), tia sét khi đang sạc.
pub fn battery_svg(percent: u8, charging: bool) -> String {
    let pct = percent.min(100) as f32 / 100.0;
    let width = (13.0 * pct).max(1.2);
    let fill = if percent <= 15 && !charging { "#ff453a" } else { "#fff" };
    let mut s = format!(
        r##"<rect x="2.5" y="7" width="17" height="10" rx="2.5"/><path d="M21.6 10.6v2.8"/><rect x="4.5" y="9" width="{width:.2}" height="6" rx="1" fill="{fill}" stroke="none"/>"##
    );
    if charging {
        s.push_str(r##"<path d="M12.2 7.6l-3.4 5h3l-1 3.8 3.6-5.2h-3z" fill="#fff" stroke="#000" stroke-width="1"/>"##);
    }
    svg(&s)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtGlyph {
    Off,
    On,
    /// Có thiết bị đang nối.
    Connected,
}

/// Rune Bluetooth.
const BT_RUNE: &str = "M7 7.5l10 9-5 4.5V3l5 4.5-10 9";

/// Bluetooth: rune; tắt thì mờ, có thiết bị đang nối thì thêm chấm bên phải.
pub fn bluetooth_svg(g: BtGlyph) -> String {
    match g {
        BtGlyph::Off => svg(&format!(r##"<path d="{BT_RUNE}" opacity="{DIM}"/>"##)),
        BtGlyph::On => svg(&format!(r##"<path d="{BT_RUNE}"/>"##)),
        BtGlyph::Connected => svg(&format!(
            r##"<path d="{BT_RUNE}"/><circle cx="20.5" cy="12" r="1.6" fill="#fff" stroke="none"/>"##
        )),
    }
}

/// Icon hàng thiết bị Bluetooth theo loại: tai nghe, bàn phím, điện thoại, còn lại là rune.
pub fn bt_device_svg(kind: crate::panel::bluetooth::BtKind) -> String {
    use crate::panel::bluetooth::BtKind;
    match kind {
        BtKind::Audio => svg(
            r##"<path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3.5" y="14" width="4" height="6" rx="1.5"/><rect x="16.5" y="14" width="4" height="6" rx="1.5"/>"##,
        ),
        BtKind::Input => svg(
            r##"<rect x="2.5" y="6.5" width="19" height="11" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8"/>"##,
        ),
        BtKind::Phone => svg(r##"<rect x="7" y="2.5" width="10" height="19" rx="2.5"/><path d="M11 18.5h2"/>"##),
        BtKind::Other => bluetooth_svg(BtGlyph::On),
    }
}

/// Độ mờ (bảng Tuỳ chỉnh nhanh): vòng tròn, nửa trái đặc.
pub fn opacity_svg() -> String {
    svg(r##"<circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 0 0 16z" fill="#fff"/>"##)
}

/// Độ rộng: mũi tên hai đầu nằm ngang.
pub fn width_svg() -> String {
    svg(r##"<path d="M4 12h16M7.5 8.5L4 12l3.5 3.5M16.5 8.5L20 12l-3.5 3.5"/>"##)
}

/// Độ dày/cao: mũi tên hai đầu đứng.
pub fn height_svg() -> String {
    svg(r##"<path d="M12 4v16M8.5 7.5L12 4l3.5 3.5M8.5 16.5L12 20l3.5-3.5"/>"##)
}

/// Độ dày vạch: ba nét ngang dày dần.
pub fn thickness_svg() -> String {
    svg(r##"<path d="M5 7h14" stroke-width="1"/><path d="M5 12h14" stroke-width="2"/><path d="M5 17.5h14" stroke-width="3.2"/>"##)
}

/// Độ rộng vạch: một vạch giữa hai cột chặn.
pub fn line_width_svg() -> String {
    svg(r##"<path d="M4 7v10M20 7v10"/><path d="M7.5 12h9" stroke-width="3"/>"##)
}

/// Chiếc lá của hàng "Trình tiết kiệm pin" trong bảng pin.
pub fn leaf_svg() -> String {
    svg(r##"<path d="M5 19c0-8 5-13 14-14 0 9-5 14-13 14z"/><path d="M5 19l8-8"/>"##)
}

/// Bánh răng của hàng "Cài đặt …" trong bảng.
pub fn settings_svg() -> String {
    svg(r##"<circle cx="12" cy="12" r="3"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8"/>"##)
}
/// Mũi tên quay lại (hàng `←`).
pub fn back_svg() -> String {
    svg(r##"<path d="M19 12H5M11 6l-6 6 6 6"/>"##)
}

/// Bánh răng của nút ⚙ ở footer dashboard.
pub fn gear_svg() -> String {
    settings_svg()
}

/// Mũi tên lên `⌃` (App chạy nền).
pub fn chevron_up_svg() -> String {
    svg(r##"<path d="M6 15l6-6 6 6"/>"##)
}

/// Nút nguồn ⏻.
pub fn power_svg() -> String {
    svg(r##"<path d="M12 3.5v8"/><path d="M7 6.5a7.5 7.5 0 1 0 10 0"/>"##)
}

/// Quả cầu (ngôn ngữ bàn phím).
pub fn lang_svg() -> String {
    svg(r##"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17"/><path d="M12 3.5c2.6 2.4 3.8 5.2 3.8 8.5s-1.2 6.1-3.8 8.5c-2.6-2.4-3.8-5.2-3.8-8.5S9.4 5.9 12 3.5z"/>"##)
}

/// Logo Start ⊞: bốn ô vuông.
pub fn start_svg() -> String {
    svg(r##"<rect x="4.5" y="4.5" width="6.5" height="6.5" rx="1" fill="#fff"/><rect x="13" y="4.5" width="6.5" height="6.5" rx="1" fill="#fff"/><rect x="4.5" y="13" width="6.5" height="6.5" rx="1" fill="#fff"/><rect x="13" y="13" width="6.5" height="6.5" rx="1" fill="#fff"/>"##)
}

/// Chuông (hàng thông báo).
pub fn bell_svg() -> String {
    svg(r##"<path d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15z"/><path d="M10 20.5a2 2 0 0 0 4 0"/>"##)
}

/// Nút Trước ⏮ (trang Nhạc).
pub fn prev_svg() -> String {
    svg(r##"<path d="M6.5 5.5v13" /><path d="M18 6v12l-8.5-6z" fill="#fff"/>"##)
}

/// Nút Sau ⏭ (trang Nhạc).
pub fn next_svg() -> String {
    svg(r##"<path d="M17.5 5.5v13" /><path d="M6 6v12l8.5-6z" fill="#fff"/>"##)
}

/// Nút Phát ▶ (trang Nhạc).
pub fn play_svg() -> String {
    svg(r##"<path d="M8 5.5v13l11-6.5z" fill="#fff"/>"##)
}

/// Nút Dừng ⏸ (trang Nhạc).
pub fn pause_svg() -> String {
    svg(r##"<rect x="6.5" y="5.5" width="3.8" height="13" rx="1" fill="#fff"/><rect x="13.7" y="5.5" width="3.8" height="13" rx="1" fill="#fff"/>"##)
}

/// Ba chấm `⋯` (ô `⋯ +N`).
pub fn more_svg() -> String {
    svg(r##"<circle cx="5.5" cy="12" r="1.4" fill="#fff"/><circle cx="12" cy="12" r="1.4" fill="#fff"/><circle cx="18.5" cy="12" r="1.4" fill="#fff"/>"##)
}
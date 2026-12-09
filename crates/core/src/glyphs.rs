//! Icon hệ thống vẽ bằng SVG theo bộ Lucide 1.89.0 (ISC, xem THIRD-PARTY-NOTICES.md): viewBox 24, nét trắng 1,8,
//! đầu tròn. Windows 10 không cho mượn icon âm lượng/mạng/pin của Explorer (chúng không đi qua Shell_NotifyIcon),
//! nên WindyPill tự ghép theo trạng thái đọc được.
//!
//! Màu trong SVG luôn viết đúng `#fff`: render đổi chuỗi đó sang mực tối khi theme sáng.

/// Phần chưa "đạt" (sóng âm, vạch sóng) vẽ mờ để vẫn thấy hình đầy đủ.
const DIM: &str = "0.32";

macro_rules! icon {
    ($body:literal) => {
        concat!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"##, $body, "</svg>")
    };
}

// Icon cố định dùng ở nhiều bảng.
pub const SEARCH_SVG: &str = icon!(r##"<path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/>"##);
pub const EYE_SVG: &str = icon!(r##"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>"##);
pub const APP_SVG: &str = icon!(r##"<rect width="20" height="16" x="2" y="4" rx="2"/><path d="M14 4v4"/><path d="M18 4v4"/><path d="M2 8h20"/>"##);
pub const FILE_SVG: &str = icon!(r##"<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/>"##);
pub const FILE_TEXT_SVG: &str = icon!(r##"<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>"##);
pub const FOLDER_SVG: &str = icon!(r##"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"##);
pub const GLOBE_SVG: &str = icon!(r##"<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>"##);
pub const PLUS_SVG: &str = icon!(r##"<path d="M5 12h14"/><path d="M12 5v14"/>"##);
pub const PENCIL_SVG: &str = icon!(r##"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>"##);
pub const TEXT_SVG: &str = icon!(r##"<path d="M21 5H3"/><path d="M15 12H3"/><path d="M17 19H3"/>"##);
pub const MUSIC_SVG: &str = icon!(r##"<path d="M21 16V3a1 1 0 0 0-1.28-.96l-10 2.917a1 1 0 0 0-.72.96V19"/><circle cx="18" cy="16" r="3"/><circle cx="6" cy="19" r="3"/>"##);

fn svg(body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    )
}

fn op(on: bool) -> &'static str {
    if on { "1" } else { DIM }
}

/// Loa của Lucide `volume-*`.
const SPEAKER: &str = "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z";

/// Âm lượng: loa, hai sóng theo mức; tắt tiếng thì dấu ×.
pub fn volume_svg(level: f32, muted: bool) -> String {
    let rest = if muted || level <= 0.0 {
        r##"<path d="m16.5 14.5 5-5"/><path d="m16.5 9.5 5 5"/>"##.to_owned()
    } else {
        format!(
            r##"<path d="M16 9a5 5 0 0 1 0 6"/><path d="M19.364 18.364a9 9 0 0 0 0-12.728" opacity="{}"/>"##,
            op(level > 0.5)
        )
    };
    svg(&format!(r##"<path d="{SPEAKER}"/>{rest}"##))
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

/// Quạt sóng của Lucide `wifi`, vạch chưa đạt vẽ mờ.
fn wifi_fan(bars: u8) -> String {
    format!(
        r##"<path d="M12 20h.01" stroke-width="2.6"/><path d="M8.5 16.429a5 5 0 0 1 7 0" opacity="{}"/><path d="M5 12.859a10 10 0 0 1 14 0" opacity="{}"/><path d="M2 8.82a15 15 0 0 1 20 0" opacity="{}"/>"##,
        op(bars >= 1),
        op(bars >= 2),
        op(bars >= 3)
    )
}

/// Mạng: quạt sóng Wi-Fi, màn hình cho mạng dây, `wifi-off` khi mất mạng, chấm than góc phải dưới khi Wi-Fi không
/// có Internet.
pub fn network_svg(net: Net) -> String {
    match net {
        Net::Ethernet => svg(
            r##"<rect width="20" height="14" x="2" y="3" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>"##,
        ),
        Net::Offline => svg(
            r##"<path d="M12 20h.01"/><path d="M8.5 16.429a5 5 0 0 1 7 0"/><path d="M5 12.859a10 10 0 0 1 5.17-2.69"/><path d="M19 12.859a10 10 0 0 0-2.007-1.523"/><path d="M2 8.82a15 15 0 0 1 4.177-2.643"/><path d="M22 8.82a15 15 0 0 0-11.288-3.764"/><path d="m2 2 20 20"/>"##,
        ),
        Net::Wifi(b) => svg(&wifi_fan(b.clamp(1, 3))),
        Net::WifiNoInternet(b) => svg(&format!(
            r##"{}<path d="M21 13.5v3.8"/><path d="M21 21h.01" stroke-width="2.6"/>"##,
            wifi_fan(b.clamp(1, 3))
        )),
    }
}

/// Hàng mạng trong bảng Wi-Fi: quạt sóng theo `bars` (1–3), ổ khoá nhỏ góc phải dưới khi mạng có bảo mật.
pub fn wifi_svg(bars: u8, secured: bool) -> String {
    let mut s = wifi_fan(bars.clamp(1, 3));
    if secured {
        s.push_str(r##"<rect x="16.5" y="17.5" width="6.5" height="5" rx="1" stroke-width="1.4"/><path d="M18 17.5V16a1.75 1.75 0 0 1 3.5 0v1.5" stroke-width="1.4"/>"##);
    }
    svg(&s)
}

/// Pin Lucide: ruột theo phần trăm (đỏ khi ≤ 15% và không sạc); đang sạc thì vỏ hở với tia sét, ruột vẽ mờ.
pub fn battery_svg(percent: u8, charging: bool) -> String {
    let width = (11.0 * f32::from(percent.min(100)) / 100.0).max(1.2);
    let fill = if percent <= 15 && !charging { "#ff453a" } else { "#fff" };
    let (shell, dim) = if charging {
        (r##"<path d="m11 7-3 5h4l-3 5"/><path d="M14.856 6H16a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-2.935"/><path d="M22 14v-4"/><path d="M5.14 18H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h2.936"/>"##, DIM)
    } else {
        (r##"<path d="M22 14v-4"/><rect x="2" y="6" width="16" height="12" rx="2"/>"##, "1")
    };
    svg(&format!(
        r##"<rect x="4.5" y="8.5" width="{width:.2}" height="7" rx="1" fill="{fill}" stroke="none" opacity="{dim}"/>{shell}"##
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtGlyph {
    Off,
    On,
    /// Có thiết bị đang nối.
    Connected,
}

/// Bluetooth: `bluetooth-off` khi tắt, `bluetooth-connected` khi có thiết bị đang nối.
pub fn bluetooth_svg(g: BtGlyph) -> String {
    svg(match g {
        BtGlyph::Off => r##"<path d="m17 17-5 5V12l-5 5"/><path d="m2 2 20 20"/><path d="M14.5 9.5 17 7l-5-5v4.5"/>"##,
        BtGlyph::On => r##"<path d="m7 7 10 10-5 5V2l5 5L7 17"/>"##,
        BtGlyph::Connected => r##"<path d="m7 7 10 10-5 5V2l5 5L7 17"/><path d="M18 12h3"/><path d="M3 12h3"/>"##,
    })
}

/// Icon hàng thiết bị Bluetooth theo loại: tai nghe, bàn phím, điện thoại, còn lại là rune.
pub fn bt_device_svg(kind: crate::panel::bluetooth::BtKind) -> String {
    use crate::panel::bluetooth::BtKind;
    match kind {
        BtKind::Audio => svg(
            r##"<path d="M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3"/>"##,
        ),
        BtKind::Input => svg(
            r##"<path d="M10 8h.01"/><path d="M12 12h.01"/><path d="M14 8h.01"/><path d="M16 12h.01"/><path d="M18 8h.01"/><path d="M6 8h.01"/><path d="M7 16h10"/><path d="M8 12h.01"/><rect width="20" height="16" x="2" y="4" rx="2"/>"##,
        ),
        BtKind::Phone => svg(r##"<rect x="6" y="2" width="12" height="20" rx="2"/><path d="M12 18h.01"/>"##),
        BtKind::Other => bluetooth_svg(BtGlyph::On),
    }
}

/// Độ mờ (bảng Tuỳ chỉnh nhanh): Lucide `contrast`.
pub fn opacity_svg() -> String {
    svg(r##"<circle cx="12" cy="12" r="10"/><path d="M12 18a6 6 0 0 0 0-12z"/>"##)
}

/// Độ rộng: Lucide `move-horizontal`.
pub fn width_svg() -> String {
    svg(r##"<path d="m18 8 4 4-4 4"/><path d="M2 12h20"/><path d="m6 8-4 4 4 4"/>"##)
}

/// Độ dày/cao: Lucide `move-vertical`.
pub fn height_svg() -> String {
    svg(r##"<path d="M12 2v20"/><path d="m8 18 4 4 4-4"/><path d="m8 6 4-4 4 4"/>"##)
}

/// Độ dày vạch: ba nét ngang dày dần (Lucide không có icon tương đương).
pub fn thickness_svg() -> String {
    svg(r##"<path d="M3 5h18" stroke-width="1"/><path d="M3 11.5h18" stroke-width="2.2"/><path d="M3 19h18" stroke-width="3.6"/>"##)
}

/// Độ rộng vạch: Lucide `unfold-horizontal`.
pub fn line_width_svg() -> String {
    svg(r##"<path d="M12 10V8"/><path d="M12 16v-2"/><path d="M12 22v-2"/><path d="M12 4V2"/><path d="m19 15 3-3-3-3"/><path d="M22 12h-6"/><path d="m5 15-3-3 3-3"/><path d="M8 12H2"/>"##)
}

/// Chiếc lá của hàng "Trình tiết kiệm pin" trong bảng pin.
pub fn leaf_svg() -> String {
    svg(r##"<path d="M11 20a10 10 0 0 0 10-10 25.9 25.9 0 0 0-1.04-7.281 1 1 0 0 0-1.755-.325C15.833 5.5 13 5.5 9.8 6.1A7 7 0 0 0 11 20"/><path d="M2 21a5 5 0 0 1 2.911-4.544C7.613 15.212 8.351 15.24 11 13"/>"##)
}

/// Bánh răng của hàng "Cài đặt …" trong bảng.
pub fn settings_svg() -> String {
    svg(r##"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/>"##)
}

/// Mũi tên quay lại (hàng `←`).
pub fn back_svg() -> String {
    svg(r##"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"##)
}

/// Bánh răng của nút ⚙ ở footer dashboard.
pub fn gear_svg() -> String {
    settings_svg()
}

/// Mũi tên lên `⌃` (App chạy nền).
pub fn chevron_up_svg() -> String {
    svg(r##"<path d="m18 15-6-6-6 6"/>"##)
}

/// Nút nguồn ⏻.
pub fn power_svg() -> String {
    svg(r##"<path d="M12 2v10"/><path d="M18.4 6.6a9 9 0 1 1-12.77.04"/>"##)
}

/// Quả cầu (ngôn ngữ bàn phím).
pub fn lang_svg() -> String {
    GLOBE_SVG.to_owned()
}

/// Nút Start ⊞: Lucide `layout-grid`.
pub fn start_svg() -> String {
    svg(r##"<rect width="7" height="7" x="3" y="3" rx="1"/><rect width="7" height="7" x="14" y="3" rx="1"/><rect width="7" height="7" x="14" y="14" rx="1"/><rect width="7" height="7" x="3" y="14" rx="1"/>"##)
}

/// Chuông (hàng thông báo).
pub fn bell_svg() -> String {
    svg(r##"<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/>"##)
}

/// Nút Trước ⏮ (trang Nhạc), tô đặc như nút phát nhạc thường thấy.
pub fn prev_svg() -> String {
    svg(r##"<path d="M17.971 4.285A2 2 0 0 1 21 6v12a2 2 0 0 1-3.029 1.715l-9.997-5.998a2 2 0 0 1-.003-3.432z" fill="#fff"/><path d="M3 20V4"/>"##)
}

/// Nút Sau ⏭ (trang Nhạc).
pub fn next_svg() -> String {
    svg(r##"<path d="M21 4v16"/><path d="M6.029 4.285A2 2 0 0 0 3 6v12a2 2 0 0 0 3.029 1.715l9.997-5.998a2 2 0 0 0 .003-3.432z" fill="#fff"/>"##)
}

/// Nút Phát ▶ (trang Nhạc).
pub fn play_svg() -> String {
    svg(r##"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z" fill="#fff"/>"##)
}

/// Nút Dừng ⏸ (trang Nhạc).
pub fn pause_svg() -> String {
    svg(r##"<rect x="14" y="3" width="5" height="18" rx="1" fill="#fff"/><rect x="5" y="3" width="5" height="18" rx="1" fill="#fff"/>"##)
}

/// Ba chấm `⋯` (ô `⋯ +N`).
pub fn more_svg() -> String {
    svg(r##"<circle cx="12" cy="12" r="1" fill="#fff"/><circle cx="19" cy="12" r="1" fill="#fff"/><circle cx="5" cy="12" r="1" fill="#fff"/>"##)
}

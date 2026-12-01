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
}

/// Mạng: quạt sóng Wi-Fi (vạch chưa đạt vẽ mờ), màn hình cho mạng dây, gạch chéo khi mất mạng.
pub fn network_svg(net: Net) -> String {
    let bars = match net {
        Net::Ethernet => {
            return svg(r##"<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>"##)
        }
        Net::Offline => 0,
        Net::Wifi(b) => b.clamp(1, 3),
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

/// Bánh răng của hàng "Cài đặt …" trong bảng.
pub fn settings_svg() -> String {
    svg(r##"<circle cx="12" cy="12" r="3"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8"/>"##)
}
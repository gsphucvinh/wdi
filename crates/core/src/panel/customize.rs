//! Bảng Tuỳ chỉnh nhanh: màu, độ mờ, cỡ viên thuốc idle, cỡ vạch thu nhỏ. Kéo/bấm là xem trước ngay trên island
//! (`PreviewAppearance`); thả chuột, lăn, chọn màu là lưu (`SaveAppearance`); "Hoàn tác" trả về giao diện lúc mở
//! bảng. `auto_hide` không thuộc bảng này (menu chuột phải giữ nó; app ghi đè khi áp).

use super::dashboard::{normalize_page_order, UiPrefs};
use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::appearance::{
    Appearance, PillColor, LINE_THICKNESS_RANGE, LINE_WIDTH_RANGE, BRIGHTNESS_RANGE, OPACITY_RANGE, PILL_HEIGHT_RANGE, PILL_WIDTH_RANGE,
};
use crate::glyphs::{chevron_up_svg, height_svg, line_width_svg, opacity_svg, thickness_svg, width_svg};

/// Mẫu màu thứ `i` (theo `PillColor::ALL`) là `WidgetId(COLOR_BASE + i)`.
pub const COLOR_BASE: u32 = 10;
pub const OPACITY: WidgetId = WidgetId(20);
/// Thanh sáng tối của nền (icon: id kế tiếp).
pub const BRIGHTNESS: WidgetId = WidgetId(34);
pub const PILL_WIDTH: WidgetId = WidgetId(22);
pub const PILL_HEIGHT: WidgetId = WidgetId(24);
pub const LINE_THICKNESS: WidgetId = WidgetId(26);
pub const LINE_WIDTH: WidgetId = WidgetId(28);
pub const REVERT: WidgetId = WidgetId(30);
/// Công tắc thanh dưới (footer) của dashboard (lưu ngay).
pub const FOOTER_TOGGLE: WidgetId = WidgetId(32);
/// Công tắc hiện ngày cạnh giờ (lưu ngay).
pub const CLOCK_DATE_TOGGLE: WidgetId = WidgetId(33);
/// Nút `Lên` của trang thứ `i` trong danh sách thứ tự trang (không gồm App); bấm hàng không làm gì.
pub const PAGE_UP_BASE: u32 = 40;
pub const PAGE_ROW_BASE: u32 = 50;

pub fn color_id(c: PillColor) -> WidgetId {
    WidgetId(COLOR_BASE + c.index())
}

/// Nút icon bên trái thanh trượt (chỉ để trang trí; bấm không làm gì) = id thanh trượt + 1.
fn icon_id(slider: WidgetId) -> WidgetId {
    WidgetId(slider.0 + 1)
}

/// Thanh trượt `id`: khoảng giá trị (bước 1 đơn vị lưu: phần trăm, DIP, px).
fn range(id: WidgetId) -> Option<(f32, f32)> {
    Some(match id {
        OPACITY => (OPACITY_RANGE.0 * 100.0, OPACITY_RANGE.1 * 100.0),
        BRIGHTNESS => (BRIGHTNESS_RANGE.0 * 100.0, BRIGHTNESS_RANGE.1 * 100.0),
        PILL_WIDTH => PILL_WIDTH_RANGE,
        PILL_HEIGHT => PILL_HEIGHT_RANGE,
        LINE_THICKNESS => (LINE_THICKNESS_RANGE.0 as f32, LINE_THICKNESS_RANGE.1 as f32),
        LINE_WIDTH => LINE_WIDTH_RANGE,
        _ => return None,
    })
}

/// Giá trị đơn vị lưu (phần trăm/DIP/px) của thanh trượt `id` trong `a`.
fn units(a: &Appearance, id: WidgetId) -> f32 {
    match id {
        OPACITY => a.opacity * 100.0,
        BRIGHTNESS => a.brightness * 100.0,
        PILL_WIDTH => a.pill_width_dip,
        PILL_HEIGHT => a.pill_height_dip,
        LINE_THICKNESS => a.line_thickness_px as f32,
        LINE_WIDTH => a.line_width_dip,
        _ => 0.0,
    }
}

fn with_units(a: Appearance, id: WidgetId, v: f32) -> Appearance {
    let mut a = a;
    match id {
        OPACITY => a.opacity = v / 100.0,
        BRIGHTNESS => a.brightness = v / 100.0,
        PILL_WIDTH => a.pill_width_dip = v,
        PILL_HEIGHT => a.pill_height_dip = v,
        LINE_THICKNESS => a.line_thickness_px = v as u32,
        LINE_WIDTH => a.line_width_dip = v,
        _ => {}
    }
    a.clamped()
}

/// Vị trí 0..=1 của giá trị đơn vị `v` trên thanh trượt `id`.
fn position(id: WidgetId, v: f32) -> f32 {
    let Some((lo, hi)) = range(id) else { return 0.0 };
    ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
}

/// Giá trị đơn vị (làm tròn tới bước 1, kẹp vào khoảng) tại vị trí `t` của thanh trượt `id`; `t` lạ (NaN) → None.
fn value_at(id: WidgetId, t: f32) -> Option<f32> {
    let (lo, hi) = range(id)?;
    if !t.is_finite() {
        return None;
    }
    Some((lo + t.clamp(0.0, 1.0) * (hi - lo)).round().clamp(lo, hi))
}

pub struct CustomizeModel {
    /// Giao diện lúc mở bảng ("Hoàn tác" trả về đây).
    saved: Appearance,
    /// Giao diện đã lưu gần nhất.
    stored: Appearance,
    /// Giao diện đang xem trước.
    current: Appearance,
    /// Phần lẻ (dưới một nấc) của con lăn trên thanh trượt nào: touchpad gửi delta nhỏ, cộng dồn tới đủ một bước.
    wheel_rest: (WidgetId, f32),
    /// Footer của dashboard đang bật (mặc định bật).
    footer: bool,
    prefs: UiPrefs,
}

impl CustomizeModel {
    pub fn new(saved: Appearance) -> Self {
        let saved = saved.clamped();
        Self { saved, stored: saved, current: saved, wheel_rest: (WidgetId(0), 0.0), footer: true, prefs: UiPrefs::default() }
    }

    /// Đặt tuỳ chọn đã lưu (hiện ngày, thứ tự trang).
    pub fn with_prefs(mut self, prefs: UiPrefs) -> Self {
        self.prefs = UiPrefs { page_order: normalize_page_order(&prefs.page_order), ..prefs };
        self
    }

    pub fn prefs(&self) -> &UiPrefs {
        &self.prefs
    }

    /// Đưa trang thứ `i` (0 = trang đầu sau App) lên một bậc.
    fn move_page_up(&mut self, i: usize) -> Vec<Action> {
        // phần tử 0 của `page_order` là App
        let at = i + 1;
        if at < 2 || at >= self.prefs.page_order.len() {
            return Vec::new();
        }
        self.prefs.page_order.swap(at, at - 1);
        vec![Action::SavePrefs(self.prefs.clone())]
    }

    /// Đặt trạng thái footer đã lưu (mặc định bật).
    pub fn with_footer(mut self, on: bool) -> Self {
        self.footer = on;
        self
    }

    pub fn footer(&self) -> bool {
        self.footer
    }

    pub fn current(&self) -> Appearance {
        self.current
    }

    pub fn saved(&self) -> Appearance {
        self.saved
    }

    /// Đã đổi so với lúc mở bảng.
    pub fn dirty(&self) -> bool {
        self.current != self.saved
    }

    fn slider(&self, id: WidgetId, icon: String, label: String) -> Row {
        Row::Slider { id, icon: (icon_id(id), icon), value: position(id, units(&self.current, id)), label }
    }

    /// Con lăn trên thanh trượt `id`: một bước (1 %, DIP, px) mỗi nấc 120, phần lẻ cộng dồn; kẹp vào khoảng
    /// (cận hằng của thanh trượt). Lưu ngay.
    fn wheel(&mut self, id: WidgetId, delta: i16) -> Vec<Action> {
        let Some((lo, hi)) = range(id) else { return Vec::new() };
        let rest = if self.wheel_rest.0 == id { self.wheel_rest.1 } else { 0.0 };
        let steps = rest + delta as f32 / 120.0;
        let whole = steps.trunc();
        self.wheel_rest = (id, steps - whole);
        if whole == 0.0 {
            return Vec::new();
        }
        let v = (units(&self.current, id).round() + whole).clamp(lo, hi);
        self.set(with_units(self.current, id, v))
    }

    /// Đặt và lưu ngay; không đổi gì thì không phát lệnh. Về đúng bản đã lưu từ một lượt xem trước vẫn phải phát:
    /// island đang vẽ bản xem trước.
    fn set(&mut self, next: Appearance) -> Vec<Action> {
        let shown = std::mem::replace(&mut self.current, next);
        if next == shown && next == self.stored {
            return Vec::new();
        }
        self.stored = next;
        vec![Action::SaveAppearance(next)]
    }

    fn store(&mut self) -> Vec<Action> {
        if self.current == self.stored {
            return Vec::new();
        }
        self.stored = self.current;
        vec![Action::SaveAppearance(self.current)]
    }

    fn preview(&mut self, next: Appearance) -> Vec<Action> {
        if next == self.current {
            return Vec::new();
        }
        self.current = next;
        vec![Action::PreviewAppearance(next)]
    }
}

impl PanelModel for CustomizeModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Customize
    }

    /// Giao diện trước (tiêu đề kèm Hoàn tác, màu, độ mờ, viên thuốc, vạch, mẫu: vừa khung, không phải cuộn), rồi công
    /// tắc, thứ tự trang, phím tắt. Tên từng thanh trượt hiện khi rê (`tips`).
    fn rows(&self) -> Vec<Row> {
        let a = &self.current;
        let mut rows = vec![
            Row::HeaderAction {
                title: "Giao diện".to_owned(),
                button: Button { id: REVERT, label: "Hoàn tác".to_owned(), enabled: self.dirty() },
            },
            Row::Segmented {
                options: PillColor::ALL.iter().map(|&c| (color_id(c), c.label().to_owned())).collect(),
                selected: PillColor::ALL.iter().position(|&c| c == a.color),
            },
            self.slider(OPACITY, opacity_svg(), format!("{}%", (a.opacity * 100.0).round())),
            self.slider(BRIGHTNESS, crate::module::SUN_SVG.to_owned(), format!("{}%", (a.brightness * 100.0).round())),
            self.slider(PILL_WIDTH, width_svg(), format!("{}", a.pill_width_dip.round())),
            self.slider(PILL_HEIGHT, height_svg(), format!("{}", a.pill_height_dip.round())),
            self.slider(LINE_THICKNESS, thickness_svg(), format!("{} px", a.line_thickness_px)),
            self.slider(LINE_WIDTH, line_width_svg(), format!("{}", a.line_width_dip.round())),
            Row::Sample {
                pill_dip: (a.pill_width_dip, a.pill_height_dip),
                line: (a.line_thickness_px, a.line_width_dip),
            },
            Row::Header { title: "Thanh dưới".to_owned(), toggle: Some((FOOTER_TOGGLE, self.footer)) },
            Row::Header { title: "Hiện ngày".to_owned(), toggle: Some((CLOCK_DATE_TOGGLE, self.prefs.clock_date)) },
            Row::Header { title: "Thứ tự trang".to_owned(), toggle: None },
        ];
        for (i, kind) in self.prefs.page_order.iter().skip(1).enumerate() {
            rows.push(Row::Item {
                id: WidgetId(PAGE_ROW_BASE + i as u32),
                icon: chevron_up_svg(),
                title: kind.title().to_owned(),
                subtitle: None,
                trailing: Some(Button { id: WidgetId(PAGE_UP_BASE + i as u32), label: "Lên".to_owned(), enabled: i > 0 }),
                selected: false,
                enabled: true,
            });
        }
        // Phím tắt luôn hiện ở đây: lỡ ẩn island vẫn tra được cách hiện lại.
        rows.push(Row::Header { title: "Phím tắt".to_owned(), toggle: None });
        for text in ["Mở · Alt+Space", "Tiện ích · Alt+Shift+Space", "Ẩn, hiện · Alt+`"] {
            rows.push(Row::Status { text: text.to_owned(), tone: Tone::Normal });
        }
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Click(REVERT) => self.set(self.saved),
            PanelInput::Click(CLOCK_DATE_TOGGLE) => {
                self.prefs.clock_date = !self.prefs.clock_date;
                vec![Action::SavePrefs(self.prefs.clone())]
            }
            PanelInput::Click(WidgetId(id)) if (PAGE_UP_BASE..PAGE_ROW_BASE).contains(&id) => {
                self.move_page_up((id - PAGE_UP_BASE) as usize)
            }
            PanelInput::Click(FOOTER_TOGGLE) => {
                self.footer = !self.footer;
                vec![Action::SaveFooter(self.footer)]
            }
            PanelInput::Click(WidgetId(id)) if (COLOR_BASE..COLOR_BASE + PillColor::ALL.len() as u32).contains(&id) => {
                let color = PillColor::from_index(id - COLOR_BASE);
                self.set(Appearance { color, ..self.current })
            }
            PanelInput::Wheel(id, delta) => self.wheel(id, delta),
            PanelInput::Slide(id, t) => match value_at(id, t) {
                Some(v) => self.preview(with_units(self.current, id, v)),
                None => Vec::new(),
            },
            PanelInput::SlideEnd(_) => self.store(),
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }

    /// Đóng khi đang kéo dở: lưu điều đang thấy.
    fn on_close(&mut self) -> Vec<Action> {
        self.store()
    }
}

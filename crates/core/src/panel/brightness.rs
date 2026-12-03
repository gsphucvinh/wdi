//! Bảng độ sáng: một thanh trượt cho màn hình laptop (kéo, hoặc lăn chuột ±2% mỗi nấc) và hàng Settings.

use super::widgets::{Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::glyphs::settings_svg;
use crate::module::SUN_SVG;

pub const SLIDER: WidgetId = WidgetId(1);
/// Icon mặt trời bên trái thanh trượt (chỉ nhận con lăn).
pub const ICON: WidgetId = WidgetId(2);
pub const SETTINGS: WidgetId = WidgetId(3);
pub const SETTINGS_URI: &str = "ms-settings:display";

pub struct BrightnessModel {
    /// Phần trăm 0..=100 (số thực để delta nhỏ của touchpad cộng dồn); `None` = màn hình không chỉnh được.
    level: Option<f32>,
}

impl BrightnessModel {
    pub fn new(percent: Option<u8>) -> Self {
        Self { level: percent.map(|p| f32::from(p.min(100))) }
    }

    fn set(&mut self, next: f32) -> Vec<Action> {
        let Some(level) = self.level else { return Vec::new() };
        if next.is_nan() {
            return Vec::new();
        }
        let next = next.max(0.0).min(100.0);
        self.level = Some(next);
        if next.round() == level.round() {
            return Vec::new();
        }
        vec![Action::SetBrightness(next.round() as u8)]
    }
}

impl PanelModel for BrightnessModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Brightness
    }

    fn rows(&self) -> Vec<Row> {
        let first = match self.level {
            Some(l) => Row::Slider {
                id: SLIDER,
                icon: (ICON, SUN_SVG.to_owned()),
                value: l / 100.0,
                label: format!("{}%", l.round() as u32),
            },
            None => Row::Status { text: "Màn hình này không chỉnh được".to_owned(), tone: Tone::Normal },
        };
        vec![first, Row::Separator, Row::Link { id: SETTINGS, icon: settings_svg(), title: "Cài đặt màn hình".to_owned() }]
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Slide(SLIDER, t) => self.set(t * 100.0),
            PanelInput::Wheel(SLIDER | ICON, delta) => match self.level {
                Some(l) => self.set(l + 2.0 * f32::from(delta) / 120.0),
                None => Vec::new(),
            },
            PanelInput::Click(SETTINGS) => vec![Action::OpenSettings(SETTINGS_URI)],
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }
}

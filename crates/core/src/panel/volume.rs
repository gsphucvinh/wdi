//! Bảng âm lượng: thanh trượt (bấm icon loa = tắt tiếng), danh sách loa ra (chọn loa mặc định), thanh trượt từng
//! app, hàng Settings.
//! Mức/tắt tiếng đến từ lớp hệ thống (đọc lúc mở, callback khi phím âm lượng đổi); model đổi thao tác thành
//! `SetVolume`/`SetMute`/`SetDefaultOutput` và cập nhật ngay (lạc quan) để thanh trượt theo tay.

use std::any::Any;

use super::widgets::{Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::glyphs::{settings_svg, volume_svg};

pub const SLIDER: WidgetId = WidgetId(1);
/// Icon loa bên trái thanh trượt: bật/tắt tiếng.
pub const MUTE: WidgetId = WidgetId(2);
pub const SETTINGS: WidgetId = WidgetId(3);
/// Loa ra thứ `i` là `WidgetId(OUTPUT_BASE + i)`.
pub const OUTPUT_BASE: u32 = 100;
pub const SETTINGS_URI: &str = "ms-settings:sound";
/// Thanh trượt và icon của app thứ `i` (trên `OUTPUT_BASE` để không đụng hàng loa).
const APP_SLIDER_BASE: u32 = 0x1000;
const APP_MUTE_BASE: u32 = 0x2000;
/// Khoá của phiên âm thanh hệ thống (không thuộc exe nào).
pub const SYSTEM_SOUNDS_KEY: &str = "";

pub fn app_slider_id(i: usize) -> WidgetId {
    WidgetId(APP_SLIDER_BASE + i as u32)
}

pub fn app_mute_id(i: usize) -> WidgetId {
    WidgetId(APP_MUTE_BASE + i as u32)
}

/// Âm lượng của một app; `key` = đường dẫn exe chữ thường.
#[derive(Clone, Debug, PartialEq)]
pub struct AppVolume {
    pub key: String,
    pub name: String,
    pub level: f32,
    pub muted: bool,
}

/// Tên hiển thị: tên file exe bỏ đuôi, viết hoa chữ đầu.
pub fn app_display_name(key: &str) -> String {
    if key == SYSTEM_SOUNDS_KEY {
        return "Âm thanh hệ thống".to_owned();
    }
    let file = key.rsplit(['\\', '/']).next().unwrap_or(key);
    let stem = file.strip_suffix(".exe").unwrap_or(file);
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Kết quả việc nền gửi về bảng âm lượng (`post_to`/`run_in_background`).
/// `TAG_MASTER`: `(f32, bool)` mức và tắt tiếng mới (callback `IAudioEndpointVolumeCallback`).
pub const TAG_MASTER: u32 = 0x0801;
/// `TAG_SWITCH`: `Result<(), String>` của lệnh đổi loa mặc định (`IPolicyConfig`).
pub const TAG_SWITCH: u32 = 0x0802;

/// Mỗi nấc con lăn (120) trên icon âm lượng đổi 2%.
pub const WHEEL_STEP: f32 = 0.02;

pub fn output_id(i: usize) -> WidgetId {
    WidgetId(OUTPUT_BASE + i as u32)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

/// Mức lạ (NaN, ngoài 0..=1) từ hệ thống hay từ thao tác → 0..=1 (NaN → 0; NaN đi xuyên `clamp` nên xét trước).
/// Cận là hằng nên `clamp` không thể panic.
fn sane(level: f32) -> f32 {
    if level.is_nan() {
        0.0
    } else {
        level.clamp(0.0, 1.0)
    }
}

/// Mức sau `delta` (đơn vị `WHEEL_DELTA` = 120 mỗi nấc) trên icon âm lượng: ±2% mỗi nấc, tỉ lệ với `delta`, kẹp 0..=1.
/// Không làm tròn: touchpad / bánh xe quay tự do gửi delta nhỏ (8–40), làm tròn 1% sẽ nuốt mất chúng; mức thật lưu
/// dạng số thực nên các bước nhỏ cộng dồn ngay trong hệ thống.
pub fn wheel_level(level: f32, delta: i16) -> f32 {
    sane(sane(level) + WHEEL_STEP * delta as f32 / 120.0)
}

/// Chữ phần trăm của mức (vd. "62%").
fn percent(level: f32) -> String {
    format!("{}%", (sane(level) * 100.0).round() as u32)
}

pub struct VolumeModel {
    /// Mức và tắt tiếng của loa mặc định; `None` = không có loa nào (rút hết, tắt dịch vụ âm thanh).
    master: Option<(f32, bool)>,
    /// Loa ra đang hoạt động; rỗng = ẩn phần chọn loa (không có loa, hoặc không đổi được loa mặc định).
    outputs: Vec<OutputDevice>,
    /// App có phiên âm thanh trên loa mặc định (đọc lúc mở bảng).
    apps: Vec<AppVolume>,
}

impl VolumeModel {
    pub fn new(level: f32, muted: bool, outputs: Vec<OutputDevice>) -> Self {
        Self { master: Some((sane(level), muted)), outputs, apps: Vec::new() }
    }

    /// Không đọc được loa mặc định: bảng hiện dòng trạng thái thay cho thanh trượt.
    pub fn without_master(outputs: Vec<OutputDevice>) -> Self {
        Self { master: None, outputs, apps: Vec::new() }
    }

    pub fn with_apps(mut self, apps: Vec<AppVolume>) -> Self {
        self.apps = apps;
        self
    }

    /// Đặt mức app thứ `i`; `unmute`: bật tiếng trước (kéo, hoặc lăn lên khi đang tắt).
    fn set_app(&mut self, i: usize, level: f32, unmute: bool) -> Vec<Action> {
        let Some(a) = self.apps.get_mut(i) else { return Vec::new() };
        if level.is_nan() {
            return Vec::new();
        }
        let next = sane(level);
        let mut out = Vec::new();
        if a.muted && unmute {
            a.muted = false;
            out.push(Action::SetAppMute { app: a.key.clone(), muted: false });
        }
        if next != a.level {
            a.level = next;
            out.push(Action::SetAppVolume { app: a.key.clone(), level: next });
        }
        out
    }

    fn toggle_app(&mut self, i: usize) -> Vec<Action> {
        let Some(a) = self.apps.get_mut(i) else { return Vec::new() };
        a.muted = !a.muted;
        vec![Action::SetAppMute { app: a.key.clone(), muted: a.muted }]
    }

    fn app_index(&self, id: u32, base: u32) -> Option<usize> {
        id.checked_sub(base).map(|n| n as usize).filter(|n| *n < self.apps.len())
    }


    pub fn set_master(&mut self, level: f32, muted: bool) {
        self.master = Some((sane(level), muted));
    }


    pub fn set_outputs(&mut self, v: Vec<OutputDevice>) {
        self.outputs = v;
    }

    fn slide(&mut self, t: f32) -> Vec<Action> {
        let Some((level, muted)) = self.master else { return Vec::new() };
        if t.is_nan() {
            return Vec::new();
        }
        let next = sane(t);
        let mut out = Vec::new();
        // Kéo thanh trượt khi đang tắt tiếng: bật tiếng lại (như thanh trượt của Windows).
        if muted {
            out.push(Action::SetMute(false));
        }
        if next != level {
            out.push(Action::SetVolume(next));
        }
        self.master = Some((next, false));
        out
    }

    /// Con lăn trên hàng thanh trượt: như cuộn trên icon ở hàng 1 (`wheel_level`, ±2% mỗi nấc, không làm tròn);
    /// lăn lên khi đang tắt tiếng thì bật tiếng. Lệnh như kéo: `SetMute(false)` trước `SetVolume`.
    fn wheel(&mut self, delta: i16) -> Vec<Action> {
        let Some((level, mut muted)) = self.master else { return Vec::new() };
        let next = wheel_level(level, delta);
        let mut out = Vec::new();
        if muted && delta > 0 {
            out.push(Action::SetMute(false));
            muted = false;
        }
        if next != level {
            out.push(Action::SetVolume(next));
        }
        self.master = Some((next, muted));
        out
    }

    fn pick(&mut self, i: usize) -> Vec<Action> {
        let Some(dev) = self.outputs.get(i) else { return Vec::new() };
        if dev.is_default {
            return Vec::new();
        }
        let id = dev.id.clone();
        for (j, d) in self.outputs.iter_mut().enumerate() {
            d.is_default = j == i;
        }
        vec![Action::SetDefaultOutput(id)]
    }
}

impl PanelModel for VolumeModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Volume
    }

    /// Thanh trượt (hoặc dòng "không có loa"), "Loa ra" + danh sách (nếu có), vạch ngăn, "Cài đặt âm thanh".
    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::with_capacity(self.outputs.len() + 4);
        match self.master {
            Some((level, muted)) => rows.push(Row::Slider {
                id: SLIDER,
                icon: (MUTE, volume_svg(level, muted)),
                value: level,
                label: percent(level),
            }),
            None => rows.push(Row::Status { text: "Không tìm thấy loa hay tai nghe".to_owned(), tone: Tone::Normal }),
        }
        if !self.outputs.is_empty() {
            rows.push(Row::Header { title: "Loa ra".to_owned(), toggle: None });
            rows.extend(self.outputs.iter().enumerate().map(|(i, d)| Row::Item {
                id: output_id(i),
                // Không icon: renderer vẽ nút tròn chọn một (Ruling Task 5).
                icon: String::new(),
                title: d.name.clone(),
                subtitle: None,
                trailing: None,
                selected: d.is_default,
                enabled: true,
            }));
        }
        if !self.apps.is_empty() {
            rows.push(Row::Header { title: "Theo app".to_owned(), toggle: None });
            for (i, a) in self.apps.iter().enumerate() {
                let state = if a.muted { "Tắt tiếng".to_owned() } else { percent(a.level) };
                rows.push(Row::Status { text: format!("{} · {state}", a.name), tone: Tone::Normal });
                rows.push(Row::Slider {
                    id: app_slider_id(i),
                    icon: (app_mute_id(i), volume_svg(a.level, a.muted)),
                    value: a.level,
                    label: percent(a.level),
                });
            }
        }
        rows.push(Row::Separator);
        rows.push(Row::Link { id: SETTINGS, icon: settings_svg(), title: "Cài đặt âm thanh".to_owned() });
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            PanelInput::Slide(SLIDER, t) => self.slide(t),
            PanelInput::Wheel(SLIDER | MUTE, delta) => self.wheel(delta),
            PanelInput::Click(MUTE) => match self.master {
                Some((level, muted)) => {
                    self.master = Some((level, !muted));
                    vec![Action::SetMute(!muted)]
                }
                None => Vec::new(),
            },
            PanelInput::Click(SETTINGS) => vec![Action::OpenSettings(SETTINGS_URI)],
            PanelInput::Slide(WidgetId(id), t) => match self.app_index(id, APP_SLIDER_BASE) {
                Some(n) => self.set_app(n, t, true),
                None => Vec::new(),
            },
            PanelInput::Wheel(WidgetId(id), delta) => match self.app_index(id, APP_SLIDER_BASE) {
                Some(n) => {
                    let level = wheel_level(self.apps[n].level, delta);
                    self.set_app(n, level, delta > 0)
                }
                None => Vec::new(),
            },
            PanelInput::Click(WidgetId(id)) if id >= APP_MUTE_BASE => match self.app_index(id, APP_MUTE_BASE) {
                Some(n) => self.toggle_app(n),
                None => Vec::new(),
            },
            PanelInput::Click(WidgetId(id)) if id >= OUTPUT_BASE => self.pick((id - OUTPUT_BASE) as usize),
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        match tag {
            TAG_MASTER => {
                if let Some(&(level, muted)) = payload.downcast_ref::<(f32, bool)>() {
                    self.set_master(level, muted);
                }
            }
            TAG_SWITCH => {
                if let Some(Err(e)) = payload.downcast_ref::<Result<(), String>>() {
                    crate::log::line(&format!("volume_switch_failed {e}"));
                    self.outputs.clear();
                }
            }
            _ => {}
        }
        Vec::new()
    }

    fn worker_failed(&mut self, tag: u32) -> Vec<Action> {
        if tag == TAG_SWITCH {
            self.outputs.clear();
        }
        Vec::new()
    }
}

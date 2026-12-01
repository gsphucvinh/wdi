//! Vẽ nội dung bảng hệ thống: mỗi biến thể `Row` một hàm, trong toạ độ của `PanelLayout`
//! (gốc = góc trên trái vùng nội dung, chưa trừ cuộn; người gọi đặt transform).
//!
//! Phong cách: nền đen của island, chữ trắng 13 DIP, phụ đề trắng 62%, nhấn `#0A84FF`,
//! hover trắng 14%, bo góc 10 DIP. Mọi kích thước DIP làm tròn ra px nguyên để nét.
//! Mọi hàm ở đây chạy giữa BeginDraw/EndDraw: không trả lỗi, lỗi DirectWrite thì bỏ qua phần đó.
//! Không ghi log nội dung hàng (ô nhập có thể là mật khẩu).

use std::collections::HashMap;
use std::mem::ManuallyDrop;

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1DeviceContext5, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1SvgDocument,
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_HIT_TEST_METRICS, DWRITE_MEASURING_MODE_NATURAL, DWRITE_TEXT_METRICS,
};
use windows_numerics::{Matrix3x2, Vector2};
use windypill_core::geometry::{dip_to_px, Rect};
use windypill_core::panel::layout::{
    action_rects, slider_thumb_x, slider_track, PanelLayout, BUTTON_DIP, BUTTON_INSET_DIP, INPUT_GAP_DIP, REVEAL_DIP,
    SLIDER_ICON_DIP, SLIDER_LABEL_DIP,
};
use windypill_core::panel::widgets::{Button, Row, Tone};
use windypill_core::panel::WidgetId;

use crate::gfx::{Brushes, Fonts};

/// Nội dung một bảng cần vẽ trong khung này.
#[derive(Clone, Copy)]
pub struct PanelFrame<'a> {
    pub rows: &'a [Row],
    /// Bố cục của đúng `rows` (cùng độ dài).
    pub layout: &'a PanelLayout,
    /// Độ cuộn (px), đã kẹp bằng `PanelLayout::clamp_scroll`.
    pub scroll: i32,
    /// Độ đậm cả bảng 0..=1 (nội dung mới hiện ra / nội dung cũ mờ đi).
    pub alpha: f32,
    pub hover: Option<WidgetId>,
    pub pressed: Option<WidgetId>,
}

/// Nút mắt của ô nhập (hiện/che mật khẩu), cùng nét với icon hệ thống.
pub(crate) const EYE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 12s3.5-6.5 9.5-6.5 9.5 6.5 9.5 6.5-3.5 6.5-9.5 6.5S2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.8"/></svg>"##;

/// Lề chữ trong hàng.
const PAD_DIP: f32 = 10.0;
/// Ô icon đầu hàng: tâm cách mép trái hàng, cỡ icon, nơi chữ bắt đầu.
const ICON_CX_DIP: f32 = 19.0;
const ICON_DIP: f32 = 18.0;
const TEXT_X_DIP: f32 = 38.0;
/// Nền tròn màu nhấn sau icon của hàng đang chọn.
const SELECTED_DISC_DIP: f32 = 28.0;
/// Hover của hàng, nền nhóm nút chọn, ô nhập, nút.
const ROW_RADIUS_DIP: f32 = 10.0;
const BUTTON_RADIUS_DIP: f32 = 8.0;
/// Nút gạt: rộng, cao, núm, lề phải.
const SWITCH_W_DIP: f32 = 36.0;
const SWITCH_H_DIP: f32 = 20.0;
const SWITCH_KNOB_DIP: f32 = 16.0;
const SWITCH_RIGHT_DIP: f32 = 6.0;
/// Thanh trượt: dày rãnh, núm.
const TRACK_DIP: f32 = 4.0;
const THUMB_DIP: f32 = 14.0;
/// Ô nhập, nhóm nút chọn: thụt trên/dưới so với hàng.
const FIELD_INSET_DIP: f32 = 4.0;
const CARET_DIP: f32 = 16.0;
/// Phần mờ của hàng/nút bị tắt.
const DISABLED_ALPHA: f32 = 0.4;
/// Hàng mẫu: khoảng giữa viên thuốc mẫu và vạch mẫu.
const SAMPLE_GAP_DIP: f32 = 8.0;

/// Mọi icon SVG mà `rows` cần (để nạp trước BeginDraw).
pub(crate) fn icon_sources(rows: &[Row]) -> Vec<&str> {
    let mut out = Vec::new();
    for row in rows {
        match row {
            Row::Slider { icon: (_, s), .. } | Row::Item { icon: s, .. } | Row::Link { icon: s, .. } if !s.is_empty() => {
                out.push(s.as_str())
            }
            Row::Input { .. } => out.push(EYE_SVG),
            _ => {}
        }
    }
    out
}

fn matrix(sx: f32, sy: f32, dx: f32, dy: f32) -> Matrix3x2 {
    Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: dx, M32: dy }
}

fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: l, top: t, right: r, bottom: b }
}

fn ri(r: Rect) -> D2D_RECT_F {
    rect(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32)
}

/// Lớp cắt theo `bounds` (toạ độ của transform hiện tại) với độ đậm `opacity`.
pub(crate) fn push_layer(dc: &ID2D1DeviceContext5, bounds: D2D_RECT_F, opacity: f32) {
    let layer = D2D1_LAYER_PARAMETERS1 {
        contentBounds: bounds,
        geometricMask: ManuallyDrop::new(None),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: Matrix3x2::identity(),
        opacity,
        opacityBrush: ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
    };
    let dc1: &ID2D1DeviceContext = dc;
    unsafe { dc1.PushLayer(&layer, None) };
}

pub(crate) struct Painter<'p> {
    pub dc: &'p ID2D1DeviceContext5,
    pub dwrite: &'p IDWriteFactory,
    pub brushes: &'p Brushes,
    pub fonts: &'p Fonts,
    pub svgs: &'p HashMap<&'p str, ID2D1SvgDocument>,
    pub scale: f32,
}

impl Painter<'_> {
    fn rt(&self) -> &ID2D1RenderTarget {
        self.dc
    }

    fn px(&self, dip: f32) -> f32 {
        dip_to_px(dip, self.scale) as f32
    }

    /// Vẽ bảng `p` cắt theo `clip` (px cửa sổ, dưới transform `base`), gốc bố cục tại `origin` (px cửa sổ).
    pub fn panel(&self, p: &PanelFrame, clip: Rect, origin: (i32, i32), base: &Matrix3x2) {
        if p.alpha <= 0.003 || clip.height() <= 0 || clip.width() <= 0 {
            return;
        }
        unsafe {
            self.rt().SetTransform(base);
            push_layer(self.dc, ri(clip), p.alpha.min(1.0));
            let t = matrix(1.0, 1.0, origin.0 as f32, (origin.1 - p.scroll) as f32) * *base;
            self.rt().SetTransform(&t);
            let visible = p.scroll..p.scroll + p.layout.viewport_height;
            for (row, r) in p.rows.iter().zip(&p.layout.rows) {
                if r.bottom <= visible.start || r.top >= visible.end {
                    continue;
                }
                self.row(row, *r, p, &t);
            }
            self.rt().SetTransform(base);
            self.dc.PopLayer();
        }
    }

    fn row(&self, row: &Row, r: Rect, p: &PanelFrame, t: &Matrix3x2) {
        match row {
            Row::Header { title, toggle } => self.header(title, *toggle, r),
            Row::BigValue { value, caption } => self.big_value(value, caption, r),
            Row::Slider { id, icon: (icon_id, icon), value, label } => {
                self.slider(*id, *icon_id, icon, *value, label, r, p, t)
            }
            Row::Item { id, icon, title, subtitle, trailing, selected, enabled } => self.item(
                *id,
                icon,
                title,
                subtitle.as_deref(),
                trailing.as_ref(),
                *selected,
                *enabled,
                r,
                p,
                t,
            ),
            Row::Segmented { options, selected } => self.segmented(options, *selected, r, p),
            Row::Input { id: _, placeholder, display, cursor, reveal, submit } => {
                self.input(placeholder, display, *cursor, *reveal, submit, r, p, t)
            }
            Row::Status { text, tone } => self.status(text, *tone, r),
            Row::Link { id, icon, title } => self.link(*id, icon, title, r, p, t),
            Row::Separator => self.separator(r),
            Row::Actions(buttons) => {
                for (b, area) in buttons.iter().zip(action_rects(r, buttons.len(), self.scale)) {
                    self.button(b, ri(area), p);
                }
            }
            Row::Sample { pill_dip, line } => self.sample(*pill_dip, *line, r),
            // Hàng dashboard 1b: Task 8 vẽ.
            Row::Search { .. }
            | Row::AppStrip { .. }
            | Row::TileGrid { .. }
            | Row::Result { .. }
            | Row::TrayGrid
            | Row::Footer { .. } => {}
        }
    }

    // --- Nét cơ bản ---

    fn text(&self, s: &str, format: &IDWriteTextFormat, l: f32, t: f32, r: f32, b: f32, brush: &ID2D1SolidColorBrush) {
        if r <= l || s.is_empty() {
            return;
        }
        let wide: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            self.rt().DrawText(&wide, format, &rect(l, t, r, b), brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    /// Bề rộng chữ (px) theo `format`; lỗi thì 0.
    fn measure(&self, s: &str, format: &IDWriteTextFormat) -> f32 {
        let wide: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(&wide, format, 100_000.0, 1_000.0) else { return 0.0 };
            let mut m = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut m).is_err() {
                return 0.0;
            }
            m.widthIncludingTrailingWhitespace
        }
    }

    fn fill_round(&self, r: D2D_RECT_F, radius: f32, brush: &ID2D1SolidColorBrush) {
        unsafe { self.rt().FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, brush) };
    }

    fn fill_circle(&self, cx: f32, cy: f32, radius: f32, brush: &ID2D1SolidColorBrush) {
        let e = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: radius, radiusY: radius };
        unsafe { self.rt().FillEllipse(&e, brush) };
    }

    /// Icon SVG vuông cỡ `size` px, tâm (`cx`, `cy`), góc trên trái làm tròn tới px nguyên.
    fn icon(&self, src: &str, cx: f32, cy: f32, size: f32, t: &Matrix3x2) {
        let Some(doc) = self.svgs.get(src) else { return };
        let (x, y) = ((cx - size / 2.0).round(), (cy - size / 2.0).round());
        let k = size / 24.0;
        unsafe {
            self.rt().SetTransform(&(matrix(k, k, x, y) * *t));
            self.dc.DrawSvgDocument(doc);
            self.rt().SetTransform(t);
        }
    }

    /// Nền nhấn/hover của widget `id` (nhấn đậm hơn hover).
    fn highlight(&self, p: &PanelFrame, id: WidgetId) -> Option<&ID2D1SolidColorBrush> {
        if p.pressed == Some(id) {
            Some(&self.brushes.track)
        } else if p.hover == Some(id) {
            Some(&self.brushes.hover)
        } else {
            None
        }
    }

    fn mid(r: Rect) -> f32 {
        (r.top + r.bottom) as f32 / 2.0
    }

    /// Hàng chữ của `r` (dọc) trong khoảng ngang `l..rr`.
    fn row_text(&self, s: &str, format: &IDWriteTextFormat, r: Rect, l: f32, rr: f32, brush: &ID2D1SolidColorBrush) {
        self.text(s, format, l, r.top as f32, rr, r.bottom as f32, brush);
    }

    /// Nút bo 8 DIP, nền trắng 14% (hover 22%, nhấn 30%), mờ 40% khi tắt.
    fn button(&self, b: &Button, area: D2D_RECT_F, p: &PanelFrame) {
        let b_ = self.brushes;
        let bg = if !b.enabled {
            &b_.hover
        } else if p.pressed == Some(b.id) {
            &b_.pressed
        } else if p.hover == Some(b.id) {
            &b_.track
        } else {
            &b_.hover
        };
        if !b.enabled {
            push_layer(self.dc, area, DISABLED_ALPHA);
        }
        self.fill_round(area, self.px(BUTTON_RADIUS_DIP), bg);
        self.text(&b.label, &self.fonts.center, area.left + self.px(4.0), area.top, area.right - self.px(4.0), area.bottom, &b_.white);
        if !b.enabled {
            unsafe { self.dc.PopLayer() };
        }
    }

    // --- Từng loại hàng ---

    fn header(&self, title: &str, toggle: Option<(WidgetId, bool)>, r: Rect) {
        let b = self.brushes;
        let mut right = r.right as f32 - self.px(PAD_DIP);
        if let Some((_, on)) = toggle {
            let (w, h) = (self.px(SWITCH_W_DIP), self.px(SWITCH_H_DIP));
            let sr = r.right as f32 - self.px(SWITCH_RIGHT_DIP);
            let sl = sr - w;
            let st = r.top as f32 + ((r.height() as f32 - h) / 2.0).round();
            self.fill_round(rect(sl, st, sr, st + h), h / 2.0, if on { &b.accent } else { &b.track });
            let knob = self.px(SWITCH_KNOB_DIP) / 2.0;
            let inset = h / 2.0;
            let cx = if on { sr - inset } else { sl + inset };
            self.fill_circle(cx, st + h / 2.0, knob, &b.white);
            right = sl - self.px(PAD_DIP);
        }
        self.row_text(title, &self.fonts.body_bold, r, r.left as f32 + self.px(PAD_DIP), right, &b.white);
    }

    fn big_value(&self, value: &str, caption: &str, r: Rect) {
        let b = self.brushes;
        let left = r.left as f32 + self.px(PAD_DIP);
        let right = r.right as f32 - self.px(PAD_DIP);
        let w = self.measure(value, &self.fonts.big).ceil();
        self.row_text(value, &self.fonts.big, r, left, (left + w + 1.0).min(right), &b.white);
        let cl = left + w + self.px(12.0);
        self.row_text(caption, &self.fonts.body, r, cl, right, &b.dim);
    }

    #[allow(clippy::too_many_arguments)]
    fn slider(&self, id: WidgetId, icon_id: WidgetId, icon: &str, value: f32, label: &str, r: Rect, p: &PanelFrame, t: &Matrix3x2) {
        let b = self.brushes;
        let icon_right = r.left as f32 + self.px(SLIDER_ICON_DIP);
        let cy = Self::mid(r);
        if let Some(hl) = self.highlight(p, icon_id) {
            let pad = self.px(3.0);
            self.fill_round(rect(r.left as f32 + pad, r.top as f32 + pad, icon_right - pad, r.bottom as f32 - pad), self.px(BUTTON_RADIUS_DIP), hl);
        }
        self.icon(icon, (r.left as f32 + icon_right) / 2.0, cy, self.px(ICON_DIP), t);

        let hot = p.layout.rect_of(id).unwrap_or(Rect {
            left: icon_right as i32,
            right: r.right - dip_to_px(SLIDER_LABEL_DIP, self.scale),
            ..r
        });
        let track = slider_track(hot, self.scale);
        let th = self.px(TRACK_DIP);
        let tt = r.top as f32 + ((r.height() as f32 - th) / 2.0).round();
        let x = slider_thumb_x(track, if value.is_finite() { value } else { 0.0 });
        self.fill_round(rect(track.left as f32, tt, track.right as f32, tt + th), th / 2.0, &b.track);
        if x > track.left as f32 {
            self.fill_round(rect(track.left as f32, tt, x, tt + th), th / 2.0, &b.accent);
        }
        self.fill_circle(x, tt + th / 2.0, self.px(THUMB_DIP) / 2.0, &b.white);

        let ll = r.right as f32 - self.px(SLIDER_LABEL_DIP);
        self.row_text(label, &self.fonts.center, r, ll, r.right as f32, &b.white);
    }

    #[allow(clippy::too_many_arguments)]
    fn item(
        &self,
        id: WidgetId,
        icon: &str,
        title: &str,
        subtitle: Option<&str>,
        trailing: Option<&Button>,
        selected: bool,
        enabled: bool,
        r: Rect,
        p: &PanelFrame,
        t: &Matrix3x2,
    ) {
        let b = self.brushes;
        let radius = self.px(ROW_RADIUS_DIP);
        if enabled {
            if let Some(hl) = self.highlight(p, id) {
                self.fill_round(ri(r), radius, hl);
            }
        } else {
            push_layer(self.dc, ri(r), DISABLED_ALPHA);
        }
        let cx = r.left as f32 + self.px(ICON_CX_DIP);
        let cy = Self::mid(r);
        if icon.is_empty() {
            // Không có icon: hàng chọn một trong nhiều (ví dụ loa ra) vẽ nút tròn.
            if selected {
                self.fill_circle(cx, cy, self.px(7.0), &b.accent);
                self.fill_circle(cx, cy, self.px(2.5), &b.white);
            } else {
                let e = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: self.px(6.5), radiusY: self.px(6.5) };
                unsafe { self.rt().DrawEllipse(&e, &b.dim, self.px(1.5), None) };
            }
        } else {
            if selected {
                self.fill_circle(cx, cy, self.px(SELECTED_DISC_DIP) / 2.0, &b.accent);
            }
            self.icon(icon, cx, cy, self.px(ICON_DIP), t);
        }

        let text_left = r.left as f32 + self.px(TEXT_X_DIP);
        let mut right = r.right as f32 - self.px(PAD_DIP);
        let mut button_area = None;
        if let Some(btn) = trailing {
            let inset = self.px(BUTTON_INSET_DIP);
            let br = r.right as f32 - inset;
            let area = rect(br - self.px(BUTTON_DIP), r.top as f32 + inset, br, r.bottom as f32 - inset);
            right = area.left - self.px(PAD_DIP);
            button_area = Some((btn, area));
        }
        if let Some(sub) = subtitle.filter(|s| !s.is_empty()) {
            // Phụ đề cùng dòng, sát phải (như bản phác: "Nha_Bill   Đã kết nối   [Ngắt]"); tối đa nửa chỗ còn lại.
            let room = (right - text_left).max(0.0);
            let w = self.measure(sub, &self.fonts.small).ceil().min(room / 2.0);
            self.row_text(sub, &self.fonts.small, r, right - w, right + 1.0, &b.dim);
            right -= w + self.px(PAD_DIP);
        }
        self.row_text(title, &self.fonts.body, r, text_left, right, &b.white);
        if let Some((btn, area)) = button_area {
            self.button(btn, area, p);
        }
        if !enabled {
            unsafe { self.dc.PopLayer() };
        }
    }

    fn segmented(&self, options: &[(WidgetId, String)], selected: Option<usize>, r: Rect, p: &PanelFrame) {
        let b = self.brushes;
        if options.is_empty() {
            return;
        }
        let inset = self.px(FIELD_INSET_DIP);
        let (top, bottom) = (r.top as f32 + inset, r.bottom as f32 - inset);
        self.fill_round(rect(r.left as f32, top, r.right as f32, bottom), self.px(BUTTON_RADIUS_DIP), &b.field);
        let n = options.len() as i32;
        let gap = self.px(2.0);
        for (i, (id, label)) in options.iter().enumerate() {
            let k = i as i32;
            let slot = p.layout.rect_of(*id).unwrap_or(Rect {
                left: r.left + r.width() * k / n,
                right: r.left + r.width() * (k + 1) / n,
                ..r
            });
            let area = rect(slot.left as f32 + gap, top + gap, slot.right as f32 - gap, bottom - gap);
            let radius = self.px(BUTTON_RADIUS_DIP) - gap;
            if selected == Some(i) {
                self.fill_round(area, radius, &b.accent);
            } else if let Some(hl) = self.highlight(p, *id) {
                self.fill_round(area, radius, hl);
            }
            self.text(label, &self.fonts.center, area.left + gap, r.top as f32, area.right - gap, r.bottom as f32, &b.white);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn input(&self, placeholder: &str, display: &str, cursor: usize, reveal: WidgetId, submit: &Button, r: Rect, p: &PanelFrame, t: &Matrix3x2) {
        let b = self.brushes;
        let inset = self.px(FIELD_INSET_DIP);
        let (top, bottom) = (r.top as f32 + inset, r.bottom as f32 - inset);
        let submit_left = r.right as f32 - self.px(BUTTON_DIP);
        let field_right = submit_left - self.px(INPUT_GAP_DIP);
        let field = rect(r.left as f32, top, field_right, bottom);
        let radius = self.px(BUTTON_RADIUS_DIP);
        self.fill_round(field, radius, &b.field);
        // Ô nhập chỉ hiện khi đang gõ: viền màu nhấn báo nơi nhận phím.
        let border = D2D1_ROUNDED_RECT {
            rect: rect(field.left + 0.5, field.top + 0.5, field.right - 0.5, field.bottom - 0.5),
            radiusX: radius - 0.5,
            radiusY: radius - 0.5,
        };
        unsafe { self.rt().DrawRoundedRectangle(&border, &b.accent, 1.0, None) };

        let eye_left = field_right - self.px(REVEAL_DIP);
        if let Some(hl) = self.highlight(p, reveal) {
            let pad = self.px(4.0);
            self.fill_round(rect(eye_left + pad, top + pad, field_right - pad, bottom - pad), self.px(6.0), hl);
        }
        self.icon(EYE_SVG, (eye_left + field_right) / 2.0, Self::mid(r), self.px(ICON_DIP), t);

        let box_l = r.left as f32 + self.px(PAD_DIP);
        let box_r = eye_left - self.px(2.0);
        let caret_h = self.px(CARET_DIP);
        let caret_t = top + ((bottom - top - caret_h) / 2.0).round();
        let caret_w = self.scale.round().max(1.0);
        if display.is_empty() {
            // Con trỏ đứng trước chữ gợi ý, không đè lên chữ cái đầu.
            let gap = caret_w + self.px(2.0);
            self.text(placeholder, &self.fonts.body, box_l + gap, top, box_r, bottom, &b.dim);
            unsafe { self.rt().FillRectangle(&rect(box_l, caret_t, box_l + caret_w, caret_t + caret_h), &b.white) };
        } else {
            self.field_text(display, cursor, rect(box_l, top, box_r, bottom), caret_t, caret_h, caret_w);
        }
        self.button(submit, rect(submit_left, top, r.right as f32, bottom), p);
    }

    /// Chữ trong ô nhập và con trỏ tĩnh; chữ dài thì dịch trái để con trỏ luôn thấy.
    fn field_text(&self, display: &str, cursor: usize, area: D2D_RECT_F, caret_t: f32, caret_h: f32, caret_w: f32) {
        let b = self.brushes;
        let wide: Vec<u16> = display.encode_utf16().collect();
        let pos: usize = display.chars().take(cursor).map(char::len_utf16).sum();
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(&wide, &self.fonts.body, 100_000.0, area.bottom - area.top) else {
                return;
            };
            let (mut x, mut y) = (0.0f32, 0.0f32);
            let mut m = DWRITE_HIT_TEST_METRICS::default();
            if layout.HitTestTextPosition(pos as u32, false, &mut x, &mut y, &mut m).is_err() {
                x = 0.0;
            }
            let width = area.right - area.left - caret_w;
            let shift = (x - width).max(0.0).ceil();
            self.rt().PushAxisAlignedClip(&area, D2D1_ANTIALIAS_MODE_ALIASED);
            self.rt().DrawTextLayout(Vector2 { X: area.left - shift, Y: area.top }, &layout, &b.white, D2D1_DRAW_TEXT_OPTIONS_NONE);
            let cx = (area.left - shift + x).round();
            self.rt().FillRectangle(&rect(cx, caret_t, cx + caret_w, caret_t + caret_h), &b.white);
            self.rt().PopAxisAlignedClip();
        }
    }

    fn status(&self, text: &str, tone: Tone, r: Rect) {
        let b = self.brushes;
        let (brush, busy) = match tone {
            Tone::Normal => (&b.dim, false),
            Tone::Busy => (&b.dim, true),
            Tone::Error => (&b.error, false),
        };
        let l = r.left as f32 + self.px(PAD_DIP);
        let rr = r.right as f32 - self.px(PAD_DIP);
        if busy && !text.ends_with('…') {
            self.row_text(&format!("{text}…"), &self.fonts.body, r, l, rr, brush);
        } else {
            self.row_text(text, &self.fonts.body, r, l, rr, brush);
        }
    }

    fn link(&self, id: WidgetId, icon: &str, title: &str, r: Rect, p: &PanelFrame, t: &Matrix3x2) {
        let b = self.brushes;
        if let Some(hl) = self.highlight(p, id) {
            self.fill_round(ri(r), self.px(ROW_RADIUS_DIP), hl);
        }
        self.icon(icon, r.left as f32 + self.px(ICON_CX_DIP), Self::mid(r), self.px(ICON_DIP), t);
        self.row_text(title, &self.fonts.body, r, r.left as f32 + self.px(TEXT_X_DIP), r.right as f32 - self.px(PAD_DIP), &b.white);
    }

    /// Mẫu cỡ thật: viên thuốc idle (nền trắng 22%, viền mảnh) và bên dưới là vạch thu nhỏ (trắng 62%), căn giữa
    /// hàng. Vẽ bằng trắng chứ không bằng màu nền: nền bảng đã là màu đó, mẫu cùng màu sẽ không thấy.
    fn sample(&self, (pill_w, pill_h): (f32, f32), (line_px, line_w): (u32, f32), r: Rect) {
        let b = self.brushes;
        let (pw, ph) = (self.px(pill_w), self.px(pill_h));
        let (lw, lh) = (self.px(line_w), line_px as f32);
        let gap = self.px(SAMPLE_GAP_DIP);
        let cx = ((r.left + r.right) / 2) as f32;
        let top = r.top as f32 + ((r.height() as f32 - (ph + gap + lh)) / 2.0).round();
        let pill = rect(cx - (pw / 2.0).round(), top, cx - (pw / 2.0).round() + pw, top + ph);
        self.fill_round(pill, ph / 2.0, &b.track);
        let edge = D2D1_ROUNDED_RECT {
            rect: rect(pill.left + 0.5, pill.top + 0.5, pill.right - 0.5, pill.bottom - 0.5),
            radiusX: ph / 2.0 - 0.5,
            radiusY: ph / 2.0 - 0.5,
        };
        unsafe { self.rt().DrawRoundedRectangle(&edge, &b.sep, 1.0, None) };
        let lt = top + ph + gap;
        let ll = cx - (lw / 2.0).round();
        self.fill_round(rect(ll, lt, ll + lw, lt + lh), lh / 2.0, &b.dim);
    }

    fn separator(&self, r: Rect) {
        let y = (r.top + r.height() / 2) as f32;
        let h = self.scale.round().max(1.0);
        let pad = self.px(PAD_DIP);
        unsafe { self.rt().FillRectangle(&rect(r.left as f32 + pad, y, r.right as f32 - pad, y + h), &self.brushes.sep) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_sources_collects_icons_and_eye() {
        let rows = vec![
            Row::Slider { id: WidgetId(1), icon: (WidgetId(2), "<svg a/>".into()), value: 0.5, label: "50%".into() },
            Row::Item {
                id: WidgetId(3),
                icon: String::new(),
                title: "Loa".into(),
                subtitle: None,
                trailing: None,
                selected: true,
                enabled: true,
            },
            Row::Input {
                id: WidgetId(4),
                placeholder: "Mật khẩu".into(),
                display: "secret".into(),
                cursor: 6,
                reveal: WidgetId(5),
                submit: Button { id: WidgetId(6), label: "Nối".into(), enabled: false },
            },
            Row::Link { id: WidgetId(7), icon: "<svg b/>".into(), title: "Cài đặt".into() },
            Row::Separator,
        ];
        assert_eq!(icon_sources(&rows), vec!["<svg a/>", EYE_SVG, "<svg b/>"]);
    }
}

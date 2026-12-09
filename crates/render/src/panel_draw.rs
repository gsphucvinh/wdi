//! Vẽ nội dung bảng hệ thống: mỗi biến thể `Row` một hàm, trong toạ độ của `PanelLayout`
//! (gốc = góc trên trái vùng nội dung, chưa trừ cuộn; người gọi đặt transform).
//!
//! Phong cách: nền đen của island, chữ trắng 13 DIP, phụ đề trắng 62%, nhấn `#0A84FF`,
//! hover trắng 14%, bo góc 10 DIP. Mọi kích thước DIP làm tròn ra px nguyên để nét.
//! Mọi hàm ở đây chạy giữa BeginDraw/EndDraw: không trả lỗi, lỗi DirectWrite thì bỏ qua phần đó.
//! Không ghi log nội dung hàng (ô nhập có thể là mật khẩu).

use std::collections::HashMap;
use std::mem::ManuallyDrop;

use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Bitmap1, ID2D1DeviceContext, ID2D1DeviceContext5, ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1SvgDocument,
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_PARAMETERS1, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_HIT_TEST_METRICS, DWRITE_MEASURING_MODE_NATURAL, DWRITE_TEXT_METRICS,
};
use windows_numerics::{Matrix3x2, Vector2};
use windypill_core::geometry::{dip_to_px, tray_icon_px, Rect};
use windypill_core::panel::layout::{
    folder_tag_rect,
    action_rects, color_rects, header_button_rect, DragKind, DropSpot, Motion, slider_thumb_x, slider_track, tray_grid_cell, PanelLayout, BUTTON_DIP,
    BUTTON_INSET_DIP, INPUT_GAP_DIP, PAGE_DOTS_DIP, REVEAL_DIP, SEARCH_GAP_DIP, SLIDER_ICON_DIP, SLIDER_LABEL_DIP,
    TRACK_ART_DIP, CAL_HEAD_DIP, CAL_WEEK_DIP, bar_rects, chart_rects, CHART_AXIS_DIP, CHART_TITLE_DIP,
};
use windypill_core::ai::Level;
use windypill_core::panel::widgets::{Chart, AppCell, BoardCell, CalDay, Button, GroupCell, Row, Tile, Tone};
use windypill_core::panel::{tips, PanelKind, WidgetId};

use crate::gfx::{Brushes, Fonts};
use crate::thumbs::{CardKind, StripFrame};

/// Món đang kéo: id, chỗ sẽ thả, con trỏ (px khung).
#[derive(Clone, Copy)]
pub struct DragView {
    pub src: WidgetId,
    pub spot: Option<DropSpot>,
    pub at: (i32, i32),
    /// Độ "nhấc lên" của bóng 0..=1 (phóng nhẹ lúc bắt đầu kéo).
    pub lift: f32,
}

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
    /// Loại bảng (hình viên thuốc `shape_for_panel` để vẽ nét đúng).
    pub kind: PanelKind,
    /// Khoá bitmap của các icon khay (theo thứ tự ô của `Row::TrayGrid`) và ô đang rê.
    pub tray: &'a [u64],
    pub tray_hover: Option<usize>,
    /// Cột chấm trang: (trang hiện tại, tổng) và chấm đang rê (id chấm = chỉ số).
    pub dots: Option<(usize, usize)>,
    pub dot_hover: Option<usize>,
    pub drag: Option<DragView>,
    /// Ô lưới đang chuyển động và tiến độ (đã làm mượt) 0..=1.
    pub motion: &'a [(WidgetId, Motion)],
    pub motion_p: f32,
    /// Phóng vùng trang khi mở / đóng folder: (tỉ lệ, tâm x, tâm y theo khung nhìn).
    pub page_zoom: Option<(f32, i32, i32)>,
    /// Hiệu ứng lật trang: dịch dọc (px) và độ đậm riêng của các hàng vùng trang (footer đứng yên).
    pub page_dy: f32,
    pub page_alpha: f32,
    /// Vẽ cả footer (false cho khung cũ đang mờ đi khi lật trang: footer chỉ vẽ một lần).
    pub footer: bool,
    /// Nhịp tim hiện tại 0..=1 cho viền ô đang chạy.
    pub pulse: f32,
    /// Gợi ý đang hiện và khung của mục nó nói tới (toạ độ khung nhìn).
    pub tip: Option<(&'static str, Rect)>,
}

impl<'a> PanelFrame<'a> {
    /// Khung mặc định: không dấu chấm, không lật, có footer.
    pub fn new(kind: PanelKind, rows: &'a [Row], layout: &'a PanelLayout, scroll: i32, alpha: f32) -> Self {
        PanelFrame {
            rows,
            layout,
            scroll,
            alpha,
            hover: None,
            pressed: None,
            kind,
            tray: &[],
            tray_hover: None,
            dots: None,
            dot_hover: None,
            drag: None,
            motion: &[],
            motion_p: 1.0,
            page_zoom: None,
            page_dy: 0.0,
            page_alpha: 1.0,
            footer: true,
            pulse: 0.0,
            tip: None,
        }
    }
}

/// Icon kính lúp của ô tìm.
pub(crate) use windypill_core::glyphs::SEARCH_SVG;

/// Dải chấm trang ở mép phải vùng trang: mỗi chấm một ô nhận chuột cao `DOT_PITCH_DIP`, xếp dọc giữa
/// vùng `page` (px cửa sổ: khung nhìn của vùng trang, rộng bằng vùng nội dung). Vẽ và nhận chuột dùng chung.
pub(crate) fn dot_slots(page: Rect, count: usize, scale: f32) -> Vec<Rect> {
    let (w, pitch) = (dip_to_px(PAGE_DOTS_DIP, scale), dip_to_px(DOT_PITCH_DIP, scale));
    let total = pitch * count as i32;
    let top = page.top + (page.height() - total) / 2;
    (0..count as i32)
        .map(|i| Rect { left: page.right - w, top: top + i * pitch, right: page.right, bottom: top + (i + 1) * pitch })
        .collect()
}

/// Nút mắt của ô nhập (hiện/che mật khẩu), cùng nét với icon hệ thống.
pub(crate) use windypill_core::glyphs::EYE_SVG;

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

// --- Dashboard 1b ---
/// Icon app trong ô dải app, vạch xanh dưới app active (12 × 3), chấm cam nháy (đường kính), số đếm (cao).
const APP_ICON_DIP: f32 = 44.0;
const ACTIVE_BAR_DIP: (f32, f32) = (12.0, 3.0);
const FLASH_DOT_DIP: f32 = 6.0;
const BADGE_DIP: f32 = 16.0;
/// Ô điều khiển nhanh: icon, và các dòng chữ.
const TILE_ICON_DIP: f32 = 22.0;
/// Bo góc ô (hover/nền): 10 DIP, như `ROW_RADIUS_DIP`.
const TILE_RADIUS_DIP: f32 = 10.0;
/// Footer: icon trong nút 30 DIP.
const FOOTER_ICON_DIP: f32 = 16.0;
/// Hàng kết quả: icon app.
const RESULT_ICON_DIP: f32 = 22.0;
/// Chấm trang: bước giữa hai chấm (cũng là cao ô nhận chuột), chấm thường, chấm hiện tại (rộng, dài).
pub(crate) const DOT_PITCH_DIP: f32 = 18.0;
const DOT_DIP: f32 = 5.0;
const DOT_CURRENT_DIP: (f32, f32) = (5.0, 14.0);

/// Icon mặc định khi chưa có / không nạp được icon thật: app, tệp, thư mục.
pub(crate) use windypill_core::glyphs::APP_SVG as APP_DEFAULT_SVG;
pub(crate) use windypill_core::glyphs::FILE_SVG as FILE_DEFAULT_SVG;
pub(crate) use windypill_core::glyphs::FOLDER_SVG as FOLDER_DEFAULT_SVG;

/// Icon SVG mặc định của khoá `Row::Result::icon` khi chưa có bitmap: tệp, thư mục, còn lại (app) là ô ứng dụng.
fn default_svg_for(key: u64) -> &'static str {
    use windypill_core::panel::dashboard::{ICON_FILE, ICON_FOLDER};
    match key {
        ICON_FILE => FILE_DEFAULT_SVG,
        ICON_FOLDER => FOLDER_DEFAULT_SVG,
        _ => APP_DEFAULT_SVG,
    }
}

/// Mọi icon SVG mà `rows` cần (để nạp trước BeginDraw).
pub(crate) fn icon_sources(rows: &[Row]) -> Vec<&str> {
    let mut out = Vec::new();
    for row in rows {
        match row {
            Row::Slider { icon: (_, s), .. } | Row::Item { icon: s, .. } | Row::Link { icon: s, .. } if !s.is_empty() => {
                out.push(s.as_str())
            }
            Row::Track { icon, .. } => out.push(icon.as_str()),
            Row::Actions(buttons) => out.extend(buttons.iter().map(|b| b.label.as_str()).filter(|l| l.starts_with("<svg"))),
            Row::Input { .. } => out.push(EYE_SVG),
            Row::Search { .. } => out.push(SEARCH_SVG),
            Row::AppStrip { .. } => out.push(APP_DEFAULT_SVG),
            Row::Result { icon: Some(k), .. } => out.push(default_svg_for(*k)),
            Row::TileGrid { tiles, .. } => out.extend(tiles.iter().map(|t| t.icon.as_str()).filter(|s| !s.is_empty())),
            Row::Board { cells, .. } => {
                for cell in cells {
                    match cell {
                        BoardCell::Tool(t) => out.push(t.icon.as_str()),
                        BoardCell::Group(g) => {
                            out.extend(g.icons.iter().map(String::as_str));
                        }
                    }
                }
                out.retain(|s| !s.is_empty());
            }
            Row::Footer { left, right } => {
                out.extend(left.iter().chain(right).map(|(_, svg, _)| svg.as_str()).filter(|s| !s.is_empty()))
            }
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
    /// Bitmap icon (khay và app) theo khoá `u64` trong cache icon của island.
    pub icons: &'p HashMap<u64, ID2D1Bitmap1>,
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
    /// Các hàng của vùng trang cuộn / lật trang trong khung nhìn trừ footer; footer ghim sát đáy `clip`
    /// (đáy hiện tại của viên thuốc, cả lúc đang đổi cao) và không cuộn.
    pub fn panel(&self, p: &PanelFrame, clip: Rect, origin: (i32, i32), base: &Matrix3x2) {
        if p.alpha <= 0.003 || clip.height() <= 0 || clip.width() <= 0 {
            return;
        }
        let footer = p.layout.footer_range();
        let page_bottom = (clip.bottom - footer.map_or(0, |(_, h)| h)).max(clip.top);
        let page_clip = Rect { bottom: page_bottom, ..clip };
        unsafe {
            self.rt().SetTransform(base);
            push_layer(self.dc, ri(clip), p.alpha.min(1.0));
            if p.page_alpha > 0.003 && page_clip.height() > 0 {
                push_layer(self.dc, ri(page_clip), p.page_alpha.min(1.0));
                // Thanh tìm ghim đỉnh: hàng cuộn bị cắt phía dưới nó.
                let hb = p.layout.header_bottom().unwrap_or(0);
                let rows_clip = Rect { top: (origin.1 + hb).min(page_clip.bottom).max(page_clip.top), ..page_clip };
                push_layer(self.dc, ri(rows_clip), 1.0);
                let mut t = matrix(1.0, 1.0, origin.0 as f32, origin.1 as f32 - p.scroll as f32 + p.page_dy) * *base;
                if let Some((s, cx, cy)) = p.page_zoom {
                    let (cx, cy) = (cx as f32, (cy + p.scroll) as f32);
                    t = matrix(s, s, cx * (1.0 - s), cy * (1.0 - s)) * t;
                }
                self.rt().SetTransform(&t);
                let visible = p.scroll..p.scroll + page_clip.height();
                for (row, r) in p.rows.iter().zip(&p.layout.rows) {
                    // Footer ghim riêng; thanh tìm đứng yên khi lật trang (vẽ ở lượt sau).
                    if matches!(row, Row::Footer { .. } | Row::Search { .. })
                        || r.bottom <= visible.start
                        || r.top >= visible.end
                    {
                        continue;
                    }
                    self.row(row, *r, p, &t);
                }
                self.rt().SetTransform(base);
                self.dc.PopLayer();
                // Thanh tìm: đứng yên ở đỉnh, không theo cuộn lẫn lật trang.
                let fixed = matrix(1.0, 1.0, origin.0 as f32, origin.1 as f32) * *base;
                self.rt().SetTransform(&fixed);
                for (row, r) in p.rows.iter().zip(&p.layout.rows) {
                    if matches!(row, Row::Search { .. }) {
                        self.row(row, *r, p, &fixed);
                    }
                }
                self.rt().SetTransform(base);
                self.dc.PopLayer();
            }
            if let (true, Some((top, _))) = (p.footer, footer) {
                // Đỉnh footer (toạ độ nội dung) rơi đúng đáy vùng trang.
                let t = matrix(1.0, 1.0, origin.0 as f32, (page_bottom - top) as f32) * *base;
                self.rt().SetTransform(&t);
                for (row, r) in p.rows.iter().zip(&p.layout.rows) {
                    if matches!(row, Row::Footer { .. }) {
                        self.row(row, *r, p, &t);
                    }
                }
                self.rt().SetTransform(base);
            }
            if let Some(d) = p.drag {
                self.drag(p, d, page_clip, origin, base);
            }
            if let Some((cur, n)) = p.dots {
                self.dots(cur, n, p.dot_hover, page_clip);
            }
            if let Some((text, r)) = p.tip {
                let anchor = Rect { left: r.left + origin.0, top: r.top + origin.1, right: r.right + origin.0, bottom: r.bottom + origin.1 };
                self.tip(text, anchor, page_clip);
            }
            self.dc.PopLayer();
        }
    }

    fn row(&self, row: &Row, r: Rect, p: &PanelFrame, t: &Matrix3x2) {
        match row {
            Row::Header { title, toggle } => self.header(title, *toggle, r),
            Row::HeaderAction { title, button } => {
                let area = ri(header_button_rect(r, self.scale));
                self.header(title, None, Rect { right: area.left as i32, ..r });
                self.button(button, area, p);
            }
            Row::BigValue { value, caption } => self.big_value(value, caption, r),
            Row::Meter { title, value, fraction, level, left, right } => {
                self.meter(title, value, *fraction, *level, left, right, r)
            }
            Row::Charts(charts) => self.charts(charts, r, p),
            Row::Stats(stats) => self.stats(stats, r),
            Row::Share { id, name, value, fraction, .. } => self.share(*id, name, value, *fraction, r, p),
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
            Row::Color { swatch, values } => self.color_row(*swatch, values, r, p),
            Row::Actions(buttons) => {
                for (b, area) in buttons.iter().zip(action_rects(r, buttons.len(), self.scale)) {
                    self.button(b, ri(area), p);
                }
            }
            Row::Sample { pill_dip, line } => self.sample(*pill_dip, *line, r),
            Row::Search { id: _, placeholder, display, cursor, focused } => {
                self.search(placeholder, display, *cursor, *focused, r, t)
            }
            Row::AppStrip { apps, more } => {
                for a in apps {
                    if let Some(c) = p.layout.rect_of(a.id) {
                        self.app_cell(a, c, p, t);
                    }
                }
                if let Some((id, n)) = more {
                    if let Some(c) = p.layout.rect_of(*id) {
                        self.more_cell(*id, *n, c, p);
                    }
                }
            }
            Row::TileGrid { tiles, plus } => {
                for tl in tiles {
                    if let Some(c) = p.layout.rect_of(tl.id) {
                        self.moving(tl.id, c, p, t, |t| self.tile(tl, c, p, t));
                    }
                }
                if let Some(id) = plus {
                    if let Some(c) = p.layout.rect_of(*id) {
                        self.plus_tile(*id, c, p);
                    }
                }
            }
            Row::Board { cells, plus } => {
                for cell in cells {
                    match cell {
                        BoardCell::Tool(tl) => {
                            if let Some(c) = p.layout.rect_of(tl.id) {
                                self.moving(tl.id, c, p, t, |t| self.tile(tl, c, p, t));
                            }
                        }
                        BoardCell::Group(g) => {
                            if let Some(c) = p.layout.rect_of(g.id) {
                                self.moving(g.id, c, p, t, |t| self.group(g, c, p, t));
                            }
                        }
                    }
                }
                if let Some(id) = plus {
                    if let Some(c) = p.layout.rect_of(*id) {
                        self.plus_tile(*id, c, p);
                    }
                }
            }
            Row::Result { id, icon, title, secondary, selected } => {
                self.result(*id, *icon, title, secondary, *selected, r, p, t)
            }
            Row::TrayGrid => self.tray_grid(r, p),
            Row::Calendar(days) => self.calendar(days, r),
            Row::Track { id, icon, art, title, subtitle } => self.track(*id, icon, *art, title, subtitle, r, p, t),
            Row::Footer { left, right } => self.footer(left, right, r, p, t),
        }
    }
    /// Vẽ ô `id` (hình `c`) bằng `draw`, thêm chuyển động của nó nếu có: trượt từ chỗ cũ, hiện ra, nảy.
    fn moving(&self, id: WidgetId, c: Rect, p: &PanelFrame, t: &Matrix3x2, draw: impl FnOnce(&Matrix3x2)) {
        let Some(&(_, m)) = p.motion.iter().find(|m| m.0 == id) else { return draw(t) };
        let e = p.motion_p.clamp(0.0, 1.0);
        let (dx, dy, s, alpha) = match m {
            Motion::Slide(dx, dy) => (dx as f32 * (1.0 - e), dy as f32 * (1.0 - e), 1.0, 1.0),
            Motion::Pop => (0.0, 0.0, 0.6 + 0.4 * e, e),
            Motion::Pulse => (0.0, 0.0, 1.0 + 0.14 * (std::f32::consts::PI * e).sin(), 1.0),
        };
        let (cx, cy) = ((c.left + c.right) as f32 / 2.0, Self::mid(c));
        let local = matrix(s, s, cx * (1.0 - s) + dx, cy * (1.0 - s) + dy) * *t;
        unsafe { self.rt().SetTransform(&local) };
        let fade = alpha < 0.999;
        if fade {
            push_layer(self.dc, ri(c), alpha);
        }
        draw(&local);
        unsafe {
            if fade {
                self.dc.PopLayer();
            }
            self.rt().SetTransform(t);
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
        if b.label.starts_with("<svg") {
            // Nút icon: icon 20 DIP ở giữa nút.
            let t = unsafe {
                let mut m = Matrix3x2::identity();
                self.rt().GetTransform(&mut m);
                m
            };
            self.icon(&b.label, (area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0, self.px(20.0), &t);
        } else {
            self.text(&b.label, &self.fonts.center, area.left + self.px(4.0), area.top, area.right - self.px(4.0), area.bottom, &b_.white);
        }
        if !b.enabled {
            unsafe { self.dc.PopLayer() };
        }
    }

    // --- Dashboard 1b ---

    /// Vẽ bitmap icon khoá `key` vào `dest`; false nếu cache chưa có. Đúng cỡ thì chép nguyên pixel.
    fn bitmap(&self, key: u64, dest: D2D_RECT_F) -> bool {
        let Some(bmp) = self.icons.get(&key) else { return false };
        let size = unsafe { bmp.GetPixelSize() };
        let exact = size.width as f32 == dest.right - dest.left && size.height as f32 == dest.bottom - dest.top;
        let mode = if exact { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
        unsafe { self.dc.DrawBitmap(bmp, Some(&dest), 1.0, mode, None, None) };
        true
    }

    /// Lưới lịch: tên thứ, rồi mỗi tuần một hàng; hôm nay có đĩa nhấn, ngày ngoài tháng và cuối tuần mờ hơn.
    fn calendar(&self, days: &[CalDay], r: Rect) {
        let b = self.brushes;
        let (head, week) = (dip_to_px(CAL_HEAD_DIP, self.scale), dip_to_px(CAL_WEEK_DIP, self.scale));
        let col = |i: usize| Rect {
            left: r.left + r.width() * i as i32 / 7,
            right: r.left + r.width() * (i as i32 + 1) / 7,
            ..r
        };
        for (i, name) in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"].iter().enumerate() {
            let c = Rect { bottom: r.top + head, ..col(i) };
            self.text(name, &self.fonts.center, c.left as f32, c.top as f32, c.right as f32, c.bottom as f32, &b.dim);
        }
        for (i, d) in days.iter().enumerate() {
            let top = r.top + head + week * (i / 7) as i32;
            let c = Rect { top, bottom: top + week, ..col(i % 7) };
            if d.today {
                self.fill_circle((c.left + c.right) as f32 / 2.0, Self::mid(c), self.px(13.0), &b.accent);
            }
            let brush = if d.today || (d.in_month && !d.weekend) { &b.white } else { &b.dim };
            let faded = !d.in_month;
            if faded {
                push_layer(self.dc, ri(c), DISABLED_ALPHA);
            }
            self.text(&d.day.to_string(), &self.fonts.center, c.left as f32, c.top as f32, c.right as f32, c.bottom as f32, brush);
            if faded {
                unsafe { self.dc.PopLayer() };
            }
        }
    }

    /// Bài đang phát: ảnh bìa bên trái (chưa có thì icon nốt nhạc trên nền mờ), tên và nghệ sĩ hai dòng.
    #[allow(clippy::too_many_arguments)]
    fn track(&self, id: WidgetId, icon: &str, art: Option<u64>, title: &str, subtitle: &str, r: Rect, p: &PanelFrame, t: &Matrix3x2) {
        let b = self.brushes;
        let radius = self.px(ROW_RADIUS_DIP);
        if let Some(hl) = self.highlight(p, id) {
            self.fill_round(ri(r), radius, hl);
        }
        let side = self.px(TRACK_ART_DIP);
        let (x, y) = ((r.left as f32 + self.px(4.0)).round(), (Self::mid(r) - side / 2.0).round());
        let area = rect(x, y, x + side, y + side);
        if !art.is_some_and(|k| self.bitmap(k, area)) {
            self.fill_round(area, radius, &b.hover);
            self.icon(icon, x + side / 2.0, y + side / 2.0, self.px(ICON_DIP), t);
        }
        let left = x + side + self.px(PAD_DIP);
        let right = r.right as f32 - self.px(PAD_DIP);
        let mid = Self::mid(r) as i32;
        if subtitle.is_empty() {
            self.row_text(title, &self.fonts.body, r, left, right, &b.white);
        } else {
            let line = self.px(22.0) as i32;
            self.row_text(title, &self.fonts.body, Rect { top: mid - line, bottom: mid, ..r }, left, right, &b.white);
            self.row_text(subtitle, &self.fonts.small, Rect { top: mid, bottom: mid + line, ..r }, left, right, &b.dim);
        }
    }

    fn search(&self, placeholder: &str, display: &str, cursor: usize, focused: bool, r: Rect, t: &Matrix3x2) {
        let b = self.brushes;
        let inset = self.px(FIELD_INSET_DIP);
        let right = (r.right - dip_to_px(PAGE_DOTS_DIP, self.scale)) as f32;
        // Khe dưới ô tìm (`SEARCH_GAP_DIP`) nằm trong hàng nhưng ngoài ô.
        let (top, bottom) = (r.top as f32 + inset, r.bottom as f32 - inset - self.px(SEARCH_GAP_DIP));
        let field = rect(r.left as f32, top, right, bottom);
        let radius = self.px(ROW_RADIUS_DIP);
        self.fill_round(field, radius, &b.field);
        if focused {
            let border = D2D1_ROUNDED_RECT {
                rect: rect(field.left + 0.5, field.top + 0.5, field.right - 0.5, field.bottom - 0.5),
                radiusX: radius - 0.5,
                radiusY: radius - 0.5,
            };
            unsafe { self.rt().DrawRoundedRectangle(&border, &b.accent, 1.0, None) };
        }
        self.icon(SEARCH_SVG, r.left as f32 + self.px(ICON_CX_DIP), (top + bottom) / 2.0, self.px(ICON_DIP), t);
        let (l, rr) = (r.left as f32 + self.px(TEXT_X_DIP), right - self.px(PAD_DIP));
        let caret_h = self.px(CARET_DIP);
        let caret_t = top + ((bottom - top - caret_h) / 2.0).round();
        let caret_w = self.scale.round().max(1.0);
        if display.is_empty() {
            let gap = if focused { caret_w + self.px(2.0) } else { 0.0 };
            self.text(placeholder, &self.fonts.body, l + gap, top, rr, bottom, &b.dim);
            if focused {
                unsafe { self.rt().FillRectangle(&rect(l, caret_t, l + caret_w, caret_t + caret_h), &b.white) };
            }
        } else {
            self.field_text(display, cursor, rect(l, top, rr, bottom), caret_t, caret_h, caret_w);
        }
    }

    /// Ô app: icon 44 DIP, tên 11 DIP; gạch xanh 12 × 3 dưới app active, chấm cam 6 DIP góc trên trái khi nháy,
    /// số đếm `#0A84FF` góc trên phải khi nhiều cửa sổ.
    fn app_cell(&self, a: &AppCell, c: Rect, p: &PanelFrame, t: &Matrix3x2) {
        let b = self.brushes;
        if let Some(hl) = self.highlight(p, a.id) {
            self.fill_round(ri(c), self.px(TILE_RADIUS_DIP), hl);
        }
        let cx = (c.left + c.right) as f32 / 2.0;
        let size = self.px(APP_ICON_DIP);
        let ix = (cx - size / 2.0).round();
        let iy = c.top as f32 + self.px(1.0);
        let icon = rect(ix, iy, ix + size, iy + size);
        if !self.bitmap(a.icon, icon) {
            // Chưa có icon: ô mờ với icon ứng dụng mặc định.
            self.fill_round(icon, self.px(TILE_RADIUS_DIP), &b.tile);
            let glyph = self.px(APP_ICON_DIP * 0.5);
            self.icon(APP_DEFAULT_SVG, (icon.left + icon.right) / 2.0, (icon.top + icon.bottom) / 2.0, glyph, t);
        }
        if a.active {
            let (w, h) = (self.px(ACTIVE_BAR_DIP.0), self.px(ACTIVE_BAR_DIP.1));
            let (bx, by) = ((cx - w / 2.0).round(), icon.bottom + self.px(1.0));
            self.fill_round(rect(bx, by, bx + w, by + h), h / 2.0, &b.accent);
        }
        if a.flashing {
            let r = self.px(FLASH_DOT_DIP) / 2.0;
            self.fill_circle(icon.left + self.px(4.0), icon.top + self.px(4.0), r, &b.orange);
        }
        if a.count > 1 {
            let label = a.count.min(99).to_string();
            let h = self.px(BADGE_DIP);
            let w = (self.measure(&label, &self.fonts.badge).ceil() + self.px(8.0)).max(h);
            let right = icon.right + self.px(6.0);
            let area = rect(right - w, icon.top, right, icon.top + h);
            self.fill_round(area, h / 2.0, &b.accent);
            self.text(&label, &self.fonts.badge, area.left, area.top, area.right, area.bottom, &b.light);
        }
        if a.badge > 0 {
            // Huy hiệu thông báo đỏ góc dưới phải icon (như overlay taskbar).
            let label = if a.badge > 9 { "9+".to_owned() } else { a.badge.to_string() };
            let h = self.px(BADGE_DIP);
            let w = (self.measure(&label, &self.fonts.badge).ceil() + self.px(8.0)).max(h);
            let right = icon.right + self.px(6.0);
            let area = rect(right - w, icon.bottom - h, right, icon.bottom);
            self.fill_round(area, h / 2.0, &b.red);
            self.text(&label, &self.fonts.badge, area.left, area.top, area.right, area.bottom, &b.light);
        }
        let name_top = icon.bottom + self.px(5.0);
        self.text(&a.name, &self.fonts.tiny, c.left as f32 + self.px(1.0), name_top, c.right as f32 - self.px(1.0), c.bottom as f32, &b.white);
    }

    /// Ô cuối `⋯ +N` của dải app.
    fn more_cell(&self, id: WidgetId, n: usize, c: Rect, p: &PanelFrame) {
        let b = self.brushes;
        if let Some(hl) = self.highlight(p, id) {
            self.fill_round(ri(c), self.px(TILE_RADIUS_DIP), hl);
        }
        let cx = (c.left + c.right) as f32 / 2.0;
        let size = self.px(APP_ICON_DIP);
        let ix = (cx - size / 2.0).round();
        let iy = c.top as f32 + self.px(1.0);
        let icon = rect(ix, iy, ix + size, iy + size);
        self.fill_round(icon, self.px(TILE_RADIUS_DIP), &b.tile);
        self.text("⋯", &self.fonts.center, icon.left, icon.top, icon.right, icon.bottom, &b.white);
        let name_top = icon.bottom + self.px(5.0);
        self.text(&format!("+{n}"), &self.fonts.tiny, c.left as f32, name_top, c.right as f32, c.bottom as f32, &b.dim);
    }

    /// Nền ô điều khiển nhanh: trắng 8%, hover 14% (nhấn đậm hơn), bo 10 DIP.
    fn tile_bg(&self, id: WidgetId, c: Rect, p: &PanelFrame) {
        let bg = self.highlight(p, id).unwrap_or(&self.brushes.tile);
        self.fill_round(ri(c), self.px(TILE_RADIUS_DIP), bg);
    }

    fn tile(&self, tl: &Tile, c: Rect, p: &PanelFrame, t: &Matrix3x2) {
        let b = self.brushes;
        self.tile_bg(tl.id, c, p);
        if tl.live {
            self.live_edge(c, p.pulse);
        }
        let cx = (c.left + c.right) as f32 / 2.0;
        // Không có trạng thái: icon và tên nằm giữa ô.
        let top = c.top as f32 + if tl.subtitle.is_empty() { self.px(7.0) } else { 0.0 };
        self.icon(&tl.icon, cx, top + self.px(20.0), self.px(TILE_ICON_DIP), t);
        let (l, r) = (c.left as f32 + self.px(3.0), c.right as f32 - self.px(3.0));
        self.text(&tl.title, &self.fonts.center, l, top + self.px(33.0), r, top + self.px(51.0), &b.white);
        self.text(&tl.subtitle, &self.fonts.tiny, l, top + self.px(51.0), r, top + self.px(67.0), &b.dim);
    }

    /// Viền ô đang chạy: nét mảnh luôn thấy, sáng lên theo nhịp tim kèm quầng nhẹ ăn vào trong.
    fn live_edge(&self, c: Rect, pulse: f32) {
        let b = self.brushes;
        let radius = self.px(TILE_RADIUS_DIP);
        let ring = |inset: f32| D2D1_ROUNDED_RECT {
            rect: rect(c.left as f32 + inset, c.top as f32 + inset, c.right as f32 - inset, c.bottom as f32 - inset),
            radiusX: radius - inset,
            radiusY: radius - inset,
        };
        let glow = self.px(3.0);
        unsafe {
            b.white.SetOpacity(0.16 * pulse);
            self.rt().DrawRoundedRectangle(&ring(glow / 2.0), &b.white, glow, None);
            b.white.SetOpacity(0.26 + 0.60 * pulse);
            self.rt().DrawRoundedRectangle(&ring(0.5), &b.white, 1.0, None);
            b.white.SetOpacity(1.0);
        }
    }

    /// Folder: ô vuông như tiện ích lẻ, thêm viền mảnh và tag tên dính góc trên trái; phần dưới là tối đa bốn icon
    /// nhỏ.
    fn group(&self, g: &GroupCell, c: Rect, p: &PanelFrame, t: &Matrix3x2) {
        let b = self.brushes;
        self.tile_bg(g.id, c, p);
        let (l, r, bottom) = (c.left as f32, c.right as f32, c.bottom as f32);
        let text_w = self.measure(&g.name, &self.fonts.tiny_lead).ceil() as i32;
        let tag = ri(folder_tag_rect(c, text_w, self.scale));
        // Bo góc trên trái (theo ô) và dưới phải; hai góc dính mép ô thì vuông.
        let corner = (tag.bottom - tag.top) / 2.0;
        self.fill_round(tag, corner, &b.tip);
        self.fill_round(rect(tag.right - corner, tag.top, tag.right, tag.top + corner), 0.0, &b.tip);
        self.fill_round(rect(tag.left, tag.bottom - corner, tag.left + corner, tag.bottom), 0.0, &b.tip);
        let pad = self.px(6.0);
        self.text(&g.name, &self.fonts.tiny_lead, tag.left + pad, tag.top, tag.right - pad + 1.0, tag.bottom, &b.white);
        let alpha = if p.pressed == Some(g.id) {
            0.70
        } else if p.hover == Some(g.id) {
            0.55
        } else {
            0.35
        };
        let radius = self.px(TILE_RADIUS_DIP);
        let edge = D2D1_ROUNDED_RECT { rect: rect(l + 0.5, c.top as f32 + 0.5, r - 0.5, bottom - 0.5), radiusX: radius, radiusY: radius };
        unsafe {
            b.white.SetOpacity(alpha);
            self.rt().DrawRoundedRectangle(&edge, &b.white, 1.0, None);
            b.white.SetOpacity(1.0);
        }
        if g.live {
            self.live_edge(c, p.pulse);
        }
        let (cx, cy) = ((l + r) / 2.0, (tag.bottom + bottom) / 2.0);
        let (size, step) = (self.px(14.0), self.px(10.0));
        for (k, icon) in g.icons.iter().take(4).enumerate() {
            let dx = if k % 2 == 0 { -step } else { step };
            let dy = if k < 2 { -step } else { step };
            // Chỉ một hai icon: giữ hàng giữa cho cân.
            let (dx, dy) = match g.icons.len() {
                1 => (0.0, 0.0),
                2 => (dx, 0.0),
                _ => (dx, dy),
            };
            self.icon(icon, cx + dx, cy + dy, size, t);
        }
    }

    /// Lớp kéo-thả: món gốc tối đi, chỗ sẽ thả tô sáng, bóng của món đi theo con trỏ.
    fn drag(&self, p: &PanelFrame, d: DragView, page_clip: Rect, origin: (i32, i32), base: &Matrix3x2) {
        let b = self.brushes;
        let t = matrix(1.0, 1.0, origin.0 as f32, origin.1 as f32 - p.scroll as f32) * *base;
        unsafe {
            push_layer(self.dc, ri(page_clip), 1.0);
            self.rt().SetTransform(&t);
        }
        let radius = self.px(TILE_RADIUS_DIP);
        if let Some(src) = p.layout.drag_of(d.src) {
            push_layer(self.dc, ri(src.rect), 0.6);
            self.fill_round(ri(src.rect), radius, &b.tip);
            unsafe { self.dc.PopLayer() };
        }
        let bar = |x: i32, r: Rect| {
            let w = self.px(3.0);
            self.fill_round(rect(x as f32 - w / 2.0, r.top as f32, x as f32 + w / 2.0, r.bottom as f32), w / 2.0, &b.accent);
        };
        match d.spot {
            Some(DropSpot::Onto(id)) => {
                if let Some(hot) = p.layout.drag_of(id) {
                    self.fill_round(ri(hot.rect), radius, &b.accent_soft);
                }
            }
            Some(DropSpot::Before(id)) => {
                if let Some(hot) = p.layout.drag_of(id) {
                    bar(hot.rect.left - dip_to_px(2.0, self.scale), hot.rect);
                }
            }
            Some(DropSpot::After(id)) => {
                if let Some(hot) = p.layout.drag_of(id) {
                    bar(hot.rect.right + dip_to_px(2.0, self.scale), hot.rect);
                }
            }
            Some(DropSpot::Out) => {
                if let Some((_, r)) = p.rows.iter().zip(&p.layout.rows).find(|(row, _)| matches!(row, Row::Link { .. })) {
                    self.fill_round(ri(*r), radius, &b.accent_soft);
                }
            }
            Some(DropSpot::End) | None => {}
        }
        // Bóng theo con trỏ (toạ độ khung).
        unsafe { self.rt().SetTransform(base) };
        let grow = 0.8 + 0.3 * d.lift;
        let half = self.px(24.0) * grow;
        let (x, y) = (d.at.0 as f32, d.at.1 as f32);
        let ghost = rect(x - half, y - half, x + half, y + half);
        self.fill_round(ghost, radius, &b.tip);
        self.fill_round(ghost, radius, &b.track);
        let is_group = p.layout.drag_of(d.src).is_some_and(|h| h.kind == DragKind::Group);
        let find = |row: &Row| -> Option<String> {
            match row {
                Row::TileGrid { tiles, .. } => tiles.iter().find(|t| t.id == d.src).map(|t| t.icon.clone()),
                Row::Board { cells, .. } => cells.iter().find_map(|c| match c {
                    BoardCell::Tool(t) => (t.id == d.src).then(|| t.icon.clone()),
                    BoardCell::Group(_) => None,
                }),
                _ => None,
            }
        };
        if is_group {
            let k = half / 24.0;
            self.fill_round(rect(x - 15.0 * k, y - 13.0 * k, x - 1.0 * k, y - 3.0 * k), 3.0 * k, &b.accent);
            self.fill_round(rect(x - 15.0 * k, y - 9.0 * k, x + 15.0 * k, y + 13.0 * k), 4.0 * k, &b.accent);
        } else if let Some(svg) = p.rows.iter().find_map(find) {
            // Icon đã nạp theo chuỗi của hàng.
            self.icon(&svg, x, y, self.px(TILE_ICON_DIP) * grow, base);
        }
        unsafe { self.dc.PopLayer() };
    }

    /// Ô `+` cuối lưới: hai vạch trắng 62%.
    fn plus_tile(&self, id: WidgetId, c: Rect, p: &PanelFrame) {
        self.tile_bg(id, c, p);
        let (cx, cy) = ((c.left + c.right) as f32 / 2.0, (c.top + c.bottom) as f32 / 2.0);
        let (len, th) = (self.px(14.0), self.px(2.0).max(1.0));
        let (hl, ht) = ((len / 2.0).round(), (th / 2.0).round());
        unsafe {
            self.rt().FillRectangle(&rect(cx - hl, cy - ht, cx - hl + len, cy - ht + th), &self.brushes.dim);
            self.rt().FillRectangle(&rect(cx - ht, cy - hl, cx - ht + th, cy - hl + len), &self.brushes.dim);
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::too_many_arguments)]
    fn result(&self, id: WidgetId, icon: Option<u64>, title: &str, secondary: &str, selected: bool, r: Rect, p: &PanelFrame, t: &Matrix3x2) {
        let b = self.brushes;
        let right = (r.right - dip_to_px(PAGE_DOTS_DIP, self.scale)) as f32;
        let area = rect(r.left as f32, r.top as f32 + self.px(1.0), right, r.bottom as f32 - self.px(1.0));
        let radius = self.px(ROW_RADIUS_DIP);
        if selected {
            self.fill_round(area, radius, &b.accent_soft);
        } else if let Some(hl) = self.highlight(p, id) {
            self.fill_round(area, radius, hl);
        }
        let cy = Self::mid(r);
        if let Some(key) = icon {
            let (cx, s) = (r.left as f32 + self.px(ICON_CX_DIP), self.px(RESULT_ICON_DIP));
            let (x, y) = ((cx - s / 2.0).round(), (cy - s / 2.0).round());
            if !self.bitmap(key, rect(x, y, x + s, y + s)) {
                // Chưa có / không nạp được icon thật: icon SVG mặc định theo loại.
                self.icon(default_svg_for(key), cx, cy, s, t);
            }
        }
        let text_left = r.left as f32 + self.px(TEXT_X_DIP);
        let mut text_right = right - self.px(PAD_DIP);
        if !secondary.is_empty() {
            // Phụ đề sát phải, tối đa nửa chỗ còn lại (như hàng danh sách).
            let room = (text_right - text_left).max(0.0);
            let w = self.measure(secondary, &self.fonts.small).ceil().min(room / 2.0);
            self.row_text(secondary, &self.fonts.small, r, text_right - w, text_right + 1.0, &b.dim);
            text_right -= w + self.px(PAD_DIP);
        }
        self.row_text(title, &self.fonts.body, r, text_left, text_right, &b.white);
    }

    /// Lưới icon khay: bitmap theo khoá, căn giữa ô 36 DIP; ô đang rê sáng lên.
    fn tray_grid(&self, r: Rect, p: &PanelFrame) {
        let size = tray_icon_px(self.scale) as f32;
        let radius = self.px(BUTTON_RADIUS_DIP);
        for (i, key) in p.tray.iter().enumerate() {
            let cell = tray_grid_cell(r, i, self.scale);
            if cell.bottom > r.bottom {
                break;
            }
            if p.tray_hover == Some(i) {
                self.fill_round(ri(cell), radius, &self.brushes.hover);
            }
            let (cx, cy) = ((cell.left + cell.right) as f32 / 2.0, (cell.top + cell.bottom) as f32 / 2.0);
            let (x, y) = ((cx - size / 2.0).round(), (cy - size / 2.0).round());
            self.bitmap(*key, rect(x, y, x + size, y + size));
        }
    }

    /// Footer chỉ icon (30 DIP); rê một nút thì hiện tên nhỏ phía trên nút.
    fn footer(&self, left: &[(WidgetId, String, &'static str)], right: &[(WidgetId, String, &'static str)], r: Rect, p: &PanelFrame, t: &Matrix3x2) {
        let mut tip = None;
        for (id, svg, name) in left.iter().chain(right) {
            let Some(c) = p.layout.rect_of(*id) else { continue };
            if let Some(hl) = self.highlight(p, *id) {
                let pad = self.px(3.0);
                self.fill_round(rect(c.left as f32 + pad, c.top as f32 + pad, c.right as f32 - pad, c.bottom as f32 - pad), self.px(BUTTON_RADIUS_DIP), hl);
                tip = Some((*name, c));
            }
            self.icon(svg, (c.left + c.right) as f32 / 2.0, Self::mid(c), self.px(FOOTER_ICON_DIP), t);
        }
        if let Some((name, c)) = tip {
            self.tip(name, c, Rect { top: i32::MIN / 2, ..r });
        }
    }

    /// Nhãn nhỏ một dòng cạnh `anchor`, nằm trong `area`.
    fn tip(&self, text: &str, anchor: Rect, area: Rect) {
        let w = self.measure(text, &self.fonts.tiny).ceil() + self.px(14.0);
        let size = (w as i32, self.px(20.0) as i32);
        let r = ri(tips::place(anchor, size, self.px(4.0) as i32, area));
        self.fill_round(r, self.px(6.0), &self.brushes.tip);
        self.text(text, &self.fonts.tiny, r.left, r.top, r.right, r.bottom, &self.brushes.white);
    }

    /// Cột chấm trang: chấm hiện tại dài `#0A84FF`, còn lại tròn nhỏ trắng 62%; chấm đang rê sáng nền.
    fn dots(&self, current: usize, count: usize, hover: Option<usize>, page: Rect) {
        let b = self.brushes;
        for (i, slot) in dot_slots(page, count, self.scale).into_iter().enumerate() {
            let (cx, cy) = ((slot.left + slot.right) as f32 / 2.0, (slot.top + slot.bottom) as f32 / 2.0);
            if hover == Some(i) && i != current {
                self.fill_circle(cx, cy, self.px(DOT_PITCH_DIP / 2.0 - 2.0), &b.hover);
            }
            if i == current {
                let (w, h) = (self.px(DOT_CURRENT_DIP.0), self.px(DOT_CURRENT_DIP.1));
                self.fill_round(rect(cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0), w / 2.0, &b.accent);
            } else {
                self.fill_circle(cx, cy, self.px(DOT_DIP) / 2.0, &b.dim);
            }
        }
    }

    /// Dải thumbnail dưới dashboard: khung tối bo góc mỗi ô, tiêu đề, `×` khi rê. Ảnh thumbnail do DWM vẽ đè
    /// lên ô ảnh; ô thu nhỏ / không xem trước vẽ icon app + chữ.
    pub fn strip(&self, s: &StripFrame, base: &Matrix3x2) {
        let b = self.brushes;
        let radius = self.px(TILE_RADIUS_DIP);
        unsafe { self.rt().SetTransform(base) };
        for c in &s.cards {
            let card = ri(c.card);
            self.fill_round(card, radius, &b.fill);
            let edge = D2D1_ROUNDED_RECT {
                rect: rect(card.left + 0.5, card.top + 0.5, card.right - 0.5, card.bottom - 0.5),
                radiusX: radius - 0.5,
                radiusY: radius - 0.5,
            };
            unsafe { self.rt().DrawRoundedRectangle(&edge, &b.hair, 1.0, None) };
            if c.hover {
                self.fill_round(card, radius, &b.tile);
            }
            if let Some(img) = c.image {
                let ir = ri(img);
                self.fill_round(ir, self.px(6.0), &b.tile);
                let label = match c.kind {
                    CardKind::Minimized => Some("Đã thu nhỏ"),
                    CardKind::NoPreview => Some("Không xem trước được"),
                    CardKind::Preview | CardKind::List => None,
                };
                if let Some(label) = label {
                    let (cx, cy) = ((ir.left + ir.right) / 2.0, (ir.top + ir.bottom) / 2.0);
                    let s32 = self.px(32.0);
                    let (x, y) = ((cx - s32 / 2.0).round(), (cy - s32 / 2.0 - self.px(8.0)).round());
                    if let Some(key) = s.icon {
                        self.bitmap(key, rect(x, y, x + s32, y + s32));
                    }
                    self.text(label, &self.fonts.tiny, ir.left, y + s32 + self.px(2.0), ir.right, ir.bottom, &b.dim);
                }
            }
            let title_right = if c.hover { c.title.right } else { c.close.right };
            self.text(&c.text, &self.fonts.tiny_lead, c.title.left as f32, c.title.top as f32, title_right as f32, c.title.bottom as f32, &b.white);
            if c.hover {
                let (cx, cy) = ((c.close.left + c.close.right) as f32 / 2.0, (c.close.top + c.close.bottom) as f32 / 2.0);
                self.fill_circle(cx, cy, c.close.width() as f32 / 2.0, if c.close_hover { &b.pressed } else { &b.hover });
                self.text("×", &self.fonts.center, c.close.left as f32, c.close.top as f32, c.close.right as f32, c.close.bottom as f32, &b.white);
            }
        }
        if let Some((row, n)) = s.overflow {
            self.text(
                &format!("+{n} cửa sổ khác"),
                &self.fonts.tiny_lead,
                (row.left + self.px(6.0) as i32) as f32,
                row.top as f32,
                row.right as f32,
                row.bottom as f32,
                &b.dim,
            );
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
            self.fill_circle(cx, st + h / 2.0, knob, &b.light);
            right = sl - self.px(PAD_DIP);
        }
        self.row_text(title, &self.fonts.body_bold, r, r.left as f32 + self.px(PAD_DIP), right, &b.white);
    }

    /// Chữ sát phải tại `right`; trả mép trái của nó.
    fn text_right(&self, s: &str, format: &IDWriteTextFormat, right: f32, t: f32, b: f32, brush: &ID2D1SolidColorBrush) -> f32 {
        let left = right - self.measure(s, format).ceil() - 1.0;
        self.text(s, format, left, t, right, b, brush);
        left
    }

    fn meter(&self, title: &str, value: &str, fraction: Option<f32>, level: Level, left: &str, right: &str, r: Rect) {
        let b = self.brushes;
        let (l, rr) = (r.left as f32 + self.px(PAD_DIP), r.right as f32 - self.px(PAD_DIP));
        let top = r.top as f32;
        let vl = self.text_right(value, &self.fonts.body_bold, rr, top + self.px(4.0), top + self.px(24.0), &b.white);
        self.text(title, &self.fonts.body, l, top + self.px(4.0), vl - self.px(8.0), top + self.px(24.0), &b.white);
        let (bt, bb) = (top + self.px(27.0), top + self.px(35.0));
        let radius = (bb - bt) / 2.0;
        self.fill_round(rect(l, bt, rr, bb), radius, &b.track);
        if let Some(f) = fraction.filter(|f| *f > 0.0) {
            let end = (l + (rr - l) * f.min(1.0)).max(l + (bb - bt));
            let brush = match level {
                Level::Normal => &b.accent,
                Level::Warn => &b.warn,
                Level::Critical => &b.error,
            };
            self.fill_round(rect(l, bt, end, bb), radius, brush);
        }
        let (ct, cb) = (top + self.px(38.0), top + self.px(55.0));
        let edge = if right.is_empty() { rr } else { self.text_right(right, &self.fonts.small, rr, ct, cb, &b.dim) - self.px(8.0) };
        self.text(left, &self.fonts.small, l, ct, edge, cb, &b.dim);
    }

    fn charts(&self, charts: &[Chart], r: Rect, p: &PanelFrame) {
        let b = self.brushes;
        for (chart, area) in charts.iter().zip(chart_rects(r, charts.len(), self.scale)) {
            let (l, rr) = (area.left as f32, area.right as f32);
            let top = area.top as f32;
            self.text(&chart.title, &self.fonts.small, l, top + self.px(4.0), rr, top + self.px(CHART_TITLE_DIP), &b.dim);
            let base = area.bottom as f32 - self.px(CHART_AXIS_DIP);
            self.fill_round(rect(l, base, rr, base + self.px(1.0)), 0.0, &b.track);
            let peak = chart.bars.iter().map(|b| b.1).max().unwrap_or(0).max(1);
            let gap = self.px(1.0);
            for ((id, v), c) in chart.bars.iter().zip(bar_rects(area, chart.bars.len(), self.scale)) {
                if p.hover == Some(*id) {
                    self.fill_round(ri(c), self.px(3.0), &b.hover);
                }
                if *v == 0 {
                    continue;
                }
                let h = (c.height() as f32 * *v as f32 / peak as f32).max(self.px(2.0));
                let bar = rect(c.left as f32 + gap, base - h, c.right as f32 - gap, base);
                self.fill_round(bar, self.px(2.0), &b.accent);
            }
            // Nhãn trục: chia đều bề ngang, nhãn đầu sát trái, nhãn cuối sát phải.
            let n = chart.ticks.len();
            let slot = (rr - l) / n.max(1) as f32;
            for (i, tick) in chart.ticks.iter().enumerate() {
                let w = self.measure(tick, &self.fonts.small).ceil() + 1.0;
                let x = if n == chart.bars.len() {
                    l + slot * i as f32 + (slot - w) / 2.0
                } else {
                    l + (rr - l - w) * i as f32 / (n.max(2) - 1) as f32
                };
                self.text(tick, &self.fonts.small, x, base + self.px(2.0), x + w, area.bottom as f32, &b.dim);
            }
        }
    }

    fn stats(&self, stats: &[(String, String)], r: Rect) {
        let b = self.brushes;
        let inner = Rect { left: r.left + self.px(PAD_DIP) as i32, right: r.right - self.px(PAD_DIP) as i32, ..r };
        for ((value, caption), c) in stats.iter().zip(action_rects(inner, stats.len(), self.scale)) {
            self.fill_round(ri(c), self.px(8.0), &b.tile);
            let (l, rr, top) = (c.left as f32 + self.px(3.0), c.right as f32 - self.px(3.0), c.top as f32);
            self.text(value, &self.fonts.center, l, top + self.px(3.0), rr, top + self.px(24.0), &b.white);
            self.text(caption, &self.fonts.tiny, l, top + self.px(23.0), rr, c.bottom as f32, &b.dim);
        }
    }

    fn share(&self, id: WidgetId, name: &str, value: &str, fraction: f32, r: Rect, p: &PanelFrame) {
        let b = self.brushes;
        if let Some(bg) = self.highlight(p, id) {
            self.fill_round(ri(r), self.px(6.0), bg);
        }
        let (l, rr) = (r.left as f32 + self.px(PAD_DIP), r.right as f32 - self.px(PAD_DIP));
        let bar_left = l + self.px(130.0);
        let bar_right = rr - self.px(64.0);
        self.row_text(name, &self.fonts.small, r, l, bar_left - self.px(8.0), &b.white);
        self.text_right(value, &self.fonts.small, rr, r.top as f32, r.bottom as f32, &b.dim);
        let mid = Self::mid(r);
        let end = bar_left + ((bar_right - bar_left) * fraction.clamp(0.0, 1.0)).max(self.px(3.0));
        self.fill_round(rect(bar_left, mid - self.px(3.0), end, mid + self.px(3.0)), self.px(3.0), &b.accent);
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
                self.fill_circle(cx, cy, self.px(2.5), &b.light);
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
        // Nút cuối hàng chỉ hiện khi rê vào hàng (hoặc vào chính nút); vẫn chừa chỗ để chữ không nhảy.
        let hot = p.hover == Some(id) || trailing.is_some_and(|b| p.hover == Some(b.id));
        if let Some(btn) = trailing {
            let inset = self.px(BUTTON_INSET_DIP);
            let br = r.right as f32 - inset;
            let area = rect(br - self.px(BUTTON_DIP), r.top as f32 + inset, br, r.bottom as f32 - inset);
            right = area.left - self.px(PAD_DIP);
            if hot {
                button_area = Some((btn, area));
            }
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

    /// Ô màu (viền mờ để màu tối vẫn thấy) và ba giá trị bấm được.
    fn color_row(&self, swatch: (u8, u8, u8), values: &[(WidgetId, String); 3], r: Rect, p: &PanelFrame) {
        let b = self.brushes;
        let (chip, cells) = color_rects(r, self.scale);
        let radius = self.px(BUTTON_RADIUS_DIP) / 2.0;
        let edge = self.px(1.0);
        let outer = ri(chip);
        self.fill_round(rect(outer.left - edge, outer.top - edge, outer.right + edge, outer.bottom + edge), radius + edge, &b.hover);
        let c = |v: u8| f32::from(v) / 255.0;
        let fill = D2D1_COLOR_F { r: c(swatch.0), g: c(swatch.1), b: c(swatch.2), a: 1.0 };
        if let Ok(brush) = unsafe { self.rt().CreateSolidColorBrush(&fill, None) } {
            self.fill_round(outer, radius, &brush);
        }
        for ((id, label), cell) in values.iter().zip(cells) {
            let area = ri(cell);
            if let Some(hl) = self.highlight(p, *id) {
                self.fill_round(area, radius, hl);
            }
            self.text(label, &self.fonts.center, area.left, area.top, area.right, area.bottom, &b.white);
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
            let ink = if selected == Some(i) { &b.light } else { &b.white };
            self.text(label, &self.fonts.center, area.left + gap, r.top as f32, area.right - gap, r.bottom as f32, ink);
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

    #[test]
    fn icon_sources_collects_tile_and_footer_icons() {
        let tile = |id: u32, icon: &str| Tile { id: WidgetId(id), icon: icon.into(), title: "Wi-Fi".into(), subtitle: "…".into(), live: false };
        let rows = vec![
            Row::Search { id: WidgetId(1), placeholder: "Tìm".into(), display: String::new(), cursor: 0, focused: true },
            Row::AppStrip { apps: vec![], more: None },
            Row::TileGrid { tiles: vec![tile(2, "<svg t1/>"), tile(3, ""), tile(4, "<svg t2/>")], plus: Some(WidgetId(9)) },
            Row::Result { id: WidgetId(5), icon: Some(7), title: "Notepad".into(), secondary: "App".into(), selected: false },
            Row::TrayGrid,
            Row::Footer {
                left: vec![(WidgetId(10), "<svg f1/>".into(), "Cài đặt"), (WidgetId(11), String::new(), "Rỗng")],
                right: vec![(WidgetId(12), "<svg f2/>".into(), "Start")],
            },
        ];
        // Theo thứ tự hàng; ô và nút footer không icon bị bỏ; TrayGrid dùng bitmap, không SVG; AppStrip và Result
        // thêm icon mặc định (dùng khi chưa có bitmap).
        assert_eq!(
            icon_sources(&rows),
            vec![SEARCH_SVG, APP_DEFAULT_SVG, "<svg t1/>", "<svg t2/>", APP_DEFAULT_SVG, "<svg f1/>", "<svg f2/>"]
        );
    }

    #[test]
    fn dot_slots_stack_centered_in_the_right_column() {
        let page = Rect { left: 10, top: 100, right: 530, bottom: 300 };
        for scale in [1.0f32, 1.25, 1.5] {
            let slots = dot_slots(page, 2, scale);
            assert_eq!(slots.len(), 2);
            let w = dip_to_px(PAGE_DOTS_DIP, scale);
            for s in &slots {
                assert_eq!((s.right, s.width()), (page.right, w), "scale {scale}");
                assert!(s.top >= page.top && s.bottom <= page.bottom);
            }
            assert_eq!(slots[0].bottom, slots[1].top, "contiguous");
            // Căn giữa dọc (lệch tối đa 1 px do làm tròn).
            let mid = (slots[0].top + slots[1].bottom) / 2;
            assert!((mid - (page.top + page.bottom) / 2).abs() <= 1, "scale {scale}");
        }
        assert!(dot_slots(page, 0, 1.0).is_empty());
    }
}
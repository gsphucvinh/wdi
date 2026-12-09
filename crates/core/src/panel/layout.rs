//! Bố cục bảng: hàng xếp dọc từ trên xuống, toạ độ px tính từ gốc vùng nội dung bảng, chưa trừ cuộn.
//! Hàng chiếm trọn bề ngang vùng nội dung (lề hai bên đã trừ ở `geometry::panel_content_rect`);
//! vùng nhận chuột (`Hot`) nằm trong hàng.

use super::widgets::{BoardCell, Button, Row};
use super::WidgetId;
use crate::geometry::{dip_to_px, Rect};

pub const PANEL_WIDTH_DIP: f32 = 380.0;
pub const PANEL_MAX_DIP: f32 = 360.0;
pub const ROW_DIP: f32 = 36.0;
/// Hàng bài đang phát của trang Nhạc: ảnh bìa vuông `TRACK_ART_DIP`.
pub const TRACK_DIP: f32 = 64.0;
pub const TRACK_ART_DIP: f32 = 56.0;
/// Bảng lịch: hàng tên thứ và sáu hàng tuần.
pub const CAL_HEAD_DIP: f32 = 22.0;
pub const CAL_WEEK_DIP: f32 = 28.0;
pub const BIG_VALUE_DIP: f32 = 48.0;
pub const INPUT_DIP: f32 = 40.0;
pub const STATUS_DIP: f32 = 28.0;
pub const SEPARATOR_DIP: f32 = 9.0;
pub const PANEL_SIDE_PAD_DIP: f32 = 10.0;

/// Nút gạt của `Header`, sát phải.
pub const TOGGLE_DIP: f32 = 44.0;
/// Nút tắt tiếng bên trái `Slider`.
pub const SLIDER_ICON_DIP: f32 = 36.0;
/// Ô số bên phải `Slider`.
pub const SLIDER_LABEL_DIP: f32 = 44.0;
/// Rãnh thanh trượt thụt vào so với vùng nhận chuột, mỗi bên (đủ cho nửa núm và một khoảng hở).
pub const SLIDER_TRACK_INSET_DIP: f32 = 10.0;
/// Nút cuối hàng `Item` và nút gửi của `Input`.
pub const BUTTON_DIP: f32 = 64.0;
/// Nút cuối hàng `Item` thụt vào so với mép trên/dưới/phải của hàng.
pub const BUTTON_INSET_DIP: f32 = 6.0;
/// Nút mắt (hiện/che) nằm trong mép phải ô nhập.
pub const REVEAL_DIP: f32 = 36.0;
/// Khoảng giữa ô nhập và nút gửi.
pub const INPUT_GAP_DIP: f32 = 8.0;
/// Hàng nút `Actions`: khoảng giữa hai nút, nút thụt trên/dưới so với hàng.
pub const ACTIONS_GAP_DIP: f32 = 8.0;
pub const ACTIONS_INSET_DIP: f32 = 4.0;
/// Hàng mẫu `Sample`: đủ cho viên thuốc cao nhất (34 DIP) + khoảng + vạch dày nhất (8 px).
pub const SAMPLE_DIP: f32 = 52.0;
/// Hàng màu: cao, ô màu vuông bên trái, khoảng giữa các cột.
pub const COLOR_ROW_DIP: f32 = 32.0;
pub const SWATCH_DIP: f32 = 20.0;
pub const COLOR_GAP_DIP: f32 = 4.0;

/// (ô màu, ba ô giá trị HEX / RGB / HSL) của hàng `Color` `r` (px). Vẽ và nhận chuột dùng chung.
pub fn color_rects(r: Rect, scale: f32) -> (Rect, [Rect; 3]) {
    let (swatch, gap) = (dip_to_px(SWATCH_DIP, scale), dip_to_px(COLOR_GAP_DIP, scale));
    let top = r.top + (r.height() - swatch) / 2;
    let left = r.left + gap;
    let chip = Rect { left, top, right: left + swatch, bottom: top + swatch };
    let start = chip.right + gap * 2;
    let room = (r.right - start - gap * 2).max(0);
    // Bề rộng theo độ dài chữ: `1a2b3c`, `rgb(…)`, `hsl(…)`.
    let (a, b) = (start + room * 4 / 19, start + room * 11 / 19);
    let cell = |left: i32, right: i32| Rect { left, right, ..r };
    (chip, [cell(start, a), cell(a + gap, b + gap), cell(b + gap * 2, start + room + gap * 2)])
}

// --- Dashboard (1b) ---
/// Cột chấm trang ở mép phải vùng trang: hàng trang (`Search`, `Result`, lưới) không nhận chuột ở đây.
pub const PAGE_DOTS_DIP: f32 = 14.0;
/// Ô tìm và hàng kết quả.
/// Hàng cao 36 + `SEARCH_GAP_DIP` khe dưới ô (khe dưới ô tìm so với nội dung trang gấp đôi 4 → 8 DIP).
pub const SEARCH_DIP: f32 = 40.0;
pub const SEARCH_GAP_DIP: f32 = 4.0;
/// Nút nhỏ sát phải của `HeaderAction`: rộng, và thụt trên/dưới so với hàng.
pub const HEADER_BUTTON_DIP: f32 = 76.0;
pub const HEADER_BUTTON_INSET_DIP: f32 = 8.0;

/// Ô nút của `HeaderAction` trong hàng `r` (px). Vẽ và nhận chuột dùng chung.
pub fn header_button_rect(r: Rect, scale: f32) -> Rect {
    let inset = dip_to_px(HEADER_BUTTON_INSET_DIP, scale);
    let right = r.right - dip_to_px(BUTTON_INSET_DIP, scale);
    Rect { left: right - dip_to_px(HEADER_BUTTON_DIP, scale), top: r.top + inset, right, bottom: r.bottom - inset }
}
pub const RESULT_DIP: f32 = 36.0;
/// Ô app của `AppStrip` (rộng, cao), khe giữa các ô (ngang và dọc), số hàng tối đa.
pub const APP_CELL_DIP: (f32, f32) = (62.0, 64.0);
pub const APP_GAP_DIP: f32 = 8.0;
pub const APP_ROWS: usize = 2;
/// Lưới ô điều khiển nhanh.
pub const TILE_COLS: usize = 5;
pub const TILE_DIP: f32 = 72.0;
pub const TILE_GAP_DIP: f32 = 8.0;
/// Tag tên của ô folder (px): dính góc trên trái ô, cao 16 DIP, rộng chữ cộng 12 DIP, không hẹp hơn 24 DIP và
/// không rộng hơn ô.
pub fn folder_tag_rect(cell: Rect, text_w: i32, scale: f32) -> Rect {
    let w = (text_w.max(0) + dip_to_px(12.0, scale)).max(dip_to_px(24.0, scale)).min(cell.width());
    Rect { left: cell.left, top: cell.top, right: cell.left + w, bottom: cell.top + dip_to_px(16.0, scale) }
}

/// Ô vuông của lưới icon khay (icon `geometry::tray_icon_px` căn giữa ô).
pub const TRAY_CELL_DIP: f32 = 36.0;
/// Footer: cao, nút vuông chỉ icon.
pub const FOOTER_DIP: f32 = 30.0;
pub const FOOTER_BUTTON_DIP: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hot {
    pub id: WidgetId,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelLayout {
    pub rows: Vec<Rect>,
    /// Vùng nhận chuột; khi chồng nhau, vùng đứng trước thắng.
    pub hots: Vec<Hot>,
    /// Con lăn: id hot (rãnh thanh trượt hoặc icon bên trái nó) → id thanh trượt nhận `PanelInput::Wheel`.
    pub wheel: Vec<(WidgetId, WidgetId)>,
    pub content_height: i32,
    pub viewport_height: i32,
    /// Vùng trang: mọi hàng trừ `Footer` (xem `page_area`).
    page: Rect,
    /// Hàng `TrayGrid` đầu tiên (nếu có).
    tray: Option<Rect>,
    /// Đỉnh (toạ độ nội dung) và tổng cao của các hàng `Footer`: footer ghim ở đáy khung nhìn, không cuộn.
    footer: Option<(i32, i32)>,
    /// Món kéo được (lưới Tiện ích, nhóm đang mở); món đứng trước thắng khi chồng nhau.
    drags: Vec<DragHot>,
    /// Hàng lưới kéo-thả (`Board`) và hot quay lại (nhóm đang mở).
    board: Option<Rect>,
    back: Option<Rect>,
    /// Đáy (toạ độ nội dung) của hàng `Search` đầu tiên: ghim ở đỉnh khung nhìn, không cuộn; hàng khác cuộn bên dưới.
    header: Option<i32>,
}

/// Số ô app (2 hàng) vừa bề rộng `width_dip` (vùng trang, đã trừ cột chấm): ô 62 DIP, khe 8.
pub fn app_capacity(width_dip: f32) -> usize {
    APP_ROWS * app_cols(width_dip)
}

fn app_cols(width_dip: f32) -> usize {
    let cols = ((width_dip + APP_GAP_DIP) / (APP_CELL_DIP.0 + APP_GAP_DIP)).floor();
    if cols >= 1.0 { cols as usize } else { 1 }
}

/// Bề rộng (px) của lưới trong hàng rộng `width_px`: trừ cột chấm trang.
fn page_width(width_px: i32, scale: f32) -> i32 {
    (width_px - dip_to_px(PAGE_DOTS_DIP, scale)).max(0)
}

/// Số cột của lưới icon khay trong hàng rộng `width_px` (bề rộng vùng nội dung, chưa trừ cột chấm).
pub fn tray_grid_cols(width_px: i32, scale: f32) -> usize {
    let cell = dip_to_px(TRAY_CELL_DIP, scale).max(1);
    ((page_width(width_px, scale) / cell) as usize).max(1)
}

/// Ô thứ `index` của lưới icon khay trong hàng `row` (toạ độ như `row`), xếp từ trái sang, từ trên xuống.
pub fn tray_grid_cell(row: Rect, index: usize, scale: f32) -> Rect {
    let cell = dip_to_px(TRAY_CELL_DIP, scale);
    let cols = tray_grid_cols(row.width(), scale);
    let (col, line) = ((index % cols) as i32, (index / cols) as i32);
    let left = row.left + col * cell;
    let top = row.top + line * cell;
    Rect { left, top, right: left + cell, bottom: top + cell }
}

/// Số hàng lưới cho `n` ô, `cols` mỗi hàng: ít nhất 1 (hàng rỗng vẫn giữ chỗ).
fn grid_lines(n: usize, cols: usize) -> i32 {
    n.div_ceil(cols.max(1)).max(1) as i32
}

/// Ô thứ `index` của dải app trong hàng `r`.
fn app_cell_rect(r: Rect, index: usize, cols: usize, scale: f32) -> Rect {
    let (w, h, gap) = (dip_to_px(APP_CELL_DIP.0, scale), dip_to_px(APP_CELL_DIP.1, scale), dip_to_px(APP_GAP_DIP, scale));
    let (col, line) = ((index % cols) as i32, (index / cols) as i32);
    let left = r.left + col * (w + gap);
    let top = r.top + line * (h + gap);
    Rect { left, top, right: left + w, bottom: top + h }
}

/// Món chuyển động khi lưới đổi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// Trượt từ chỗ cũ: độ lệch (px) so với chỗ mới.
    Slide(i32, i32),
    /// Món mới hiện ra (phóng to dần).
    Pop,
    /// Folder vừa nhận / bớt tiện ích: nảy nhẹ.
    Pulse,
}

/// Ô của lưới kèm khoá ổn định qua lần đổi hàng (tên), và icon bên trong nếu là folder.
fn keyed_cells<'a>(rows: &'a [Row], layout: &PanelLayout) -> Vec<(String, WidgetId, Rect, Option<&'a [String]>)> {
    let mut out = Vec::new();
    for row in rows {
        let cells: Vec<(String, WidgetId, Option<&[String]>)> = match row {
            Row::Board { cells, .. } => cells
                .iter()
                .map(|c| match c {
                    BoardCell::Tool(t) => (t.title.clone(), t.id, None),
                    BoardCell::Group(g) => (format!("\u{1}{}", g.name), g.id, Some(g.icons.as_slice())),
                })
                .collect(),
            Row::TileGrid { tiles, .. } => tiles.iter().map(|t| (t.title.clone(), t.id, None)).collect(),
            _ => continue,
        };
        out.extend(cells.into_iter().filter_map(|(k, id, icons)| layout.rect_of(id).map(|r| (k, id, r, icons))));
    }
    out
}

/// Khoá ổn định (tên) của ô lưới `id`, để tìm lại nó sau khi hàng đổi.
pub fn cell_key(rows: &[Row], layout: &PanelLayout, id: WidgetId) -> Option<String> {
    keyed_cells(rows, layout).into_iter().find(|c| c.1 == id).map(|c| c.0)
}

/// Ô lưới mang khoá `key` (xem `cell_key`) và hình của nó.
pub fn cell_by_key(rows: &[Row], layout: &PanelLayout, key: &str) -> Option<(WidgetId, Rect)> {
    keyed_cells(rows, layout).into_iter().find(|c| c.0 == key).map(|c| (c.1, c.2))
}

/// Tên folder đang mở (hàng tiêu đề của màn folder) — chỉ khi màn đó có hàng quay lại.
fn sub_title(rows: &[Row]) -> Option<&str> {
    if !rows.iter().any(|r| matches!(r, Row::Link { .. })) {
        return None;
    }
    rows.iter().find_map(|r| match r {
        Row::Header { title, .. } => Some(title.as_str()),
        _ => None,
    })
}

fn is_board(rows: &[Row]) -> bool {
    rows.iter().any(|r| matches!(r, Row::Board { .. }))
}

/// Đổi giữa lưới Tiện ích và màn con của nó (folder, ô gõ tên…): (mở vào hay đóng ra, tâm phóng theo toạ độ khung
/// nhìn). Tâm là folder cùng tên với màn con, không có thì giữa vùng trang. `None` = không phải kiểu đổi này.
pub fn zoom_between(old: (&[Row], &PanelLayout, i32), new: (&[Row], &PanelLayout, i32)) -> Option<(bool, (i32, i32))> {
    let opening = if is_board(old.0) && !is_board(new.0) && new.0.iter().any(|r| matches!(r, Row::Link { .. })) {
        true
    } else if is_board(new.0) && !is_board(old.0) && old.0.iter().any(|r| matches!(r, Row::Link { .. })) {
        false
    } else {
        return None;
    };
    let ((rows, layout, scroll), sub) = if opening { (old, new.0) } else { (new, old.0) };
    let name = sub_title(sub).map(|n| format!("\u{1}{n}"));
    let folder = keyed_cells(rows, layout).into_iter().find(|c| Some(&c.0) == name.as_ref()).map(|c| c.2);
    let (r, scroll) = match folder {
        Some(r) => (r, scroll),
        None => (layout.page_area(), 0),
    };
    let cy = if folder.is_some() { (r.top + r.bottom) / 2 - scroll } else { layout.page_viewport_height() / 2 };
    Some((opening, ((r.left + r.right) / 2, cy)))
}

/// Chuyển động của các món khi lưới (hoặc folder đang mở) đổi hàng. Rỗng khi không có gì đổi chỗ hoặc đổi sang màn
/// khác loại.
pub fn board_motion(old: (&[Row], &PanelLayout), new: (&[Row], &PanelLayout)) -> Vec<(WidgetId, Motion)> {
    if is_board(old.0) != is_board(new.0) || sub_title(old.0) != sub_title(new.0) {
        return Vec::new();
    }
    let before = keyed_cells(old.0, old.1);
    if before.is_empty() {
        return Vec::new();
    }
    keyed_cells(new.0, new.1)
        .into_iter()
        .filter_map(|(key, id, r, icons)| match before.iter().find(|b| b.0 == key) {
            None => Some((id, Motion::Pop)),
            Some(b) if b.2.left != r.left || b.2.top != r.top => Some((id, Motion::Slide(b.2.left - r.left, b.2.top - r.top))),
            Some(b) if b.3 != icons => Some((id, Motion::Pulse)),
            Some(_) => None,
        })
        .collect()
}

/// Chỗ sẽ thả khi kéo một món, theo id widget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropSpot {
    Onto(WidgetId),
    Before(WidgetId),
    After(WidgetId),
    /// Vùng trống của lưới.
    End,
    /// Nút quay lại của nhóm đang mở: đưa ra khỏi nhóm.
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragKind {
    /// Ô lẻ trên lưới.
    Tool,
    /// Ô trong folder đang mở.
    Slot,
    /// Folder.
    Group,
}

/// Một món kéo được.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragHot {
    pub id: WidgetId,
    pub rect: Rect,
    pub kind: DragKind,
}

fn row_drags(row: &Row, r: Rect, scale: f32, out: &mut Vec<DragHot>) {
    match row {
        Row::Board { cells, plus } => {
            let _ = plus;
            for (i, cell) in cells.iter().enumerate() {
                let (id, kind) = match cell {
                    BoardCell::Tool(t) => (t.id, DragKind::Tool),
                    BoardCell::Group(g) => (g.id, DragKind::Group),
                };
                out.push(DragHot { id, rect: tile_rect(r, i, scale), kind });
            }
        }
        Row::TileGrid { tiles, .. } => {
            for (i, t) in tiles.iter().enumerate() {
                out.push(DragHot { id: t.id, rect: tile_rect(r, i, scale), kind: DragKind::Slot });
            }
        }
        _ => {}
    }
}

/// Ô thứ `index` của lưới ô điều khiển nhanh trong hàng `r`: 5 cột rộng bằng nhau trong vùng trang.
fn tile_rect(r: Rect, index: usize, scale: f32) -> Rect {
    let (h, gap) = (dip_to_px(TILE_DIP, scale), dip_to_px(TILE_GAP_DIP, scale));
    let n = TILE_COLS as i32;
    let room = (page_width(r.width(), scale) - gap * (n - 1)).max(0);
    let (col, line) = ((index % TILE_COLS) as i32, (index / TILE_COLS) as i32);
    let top = r.top + line * (h + gap);
    Rect { left: r.left + room * col / n + gap * col, top, right: r.left + room * (col + 1) / n + gap * col, bottom: top + h }
}

/// Chiều cao (px) của hàng; `width_px`: bề rộng hàng; `tray_count`: số icon khay cho `TrayGrid`.
fn row_px(row: &Row, width_px: i32, scale: f32, tray_count: usize) -> i32 {
    let px = |dip: f32| dip_to_px(dip, scale);
    let dip = match row {
        Row::BigValue { .. } => BIG_VALUE_DIP,
        Row::Meter { .. } => METER_DIP,
        Row::Charts(_) => CHARTS_DIP,
        Row::Stats(_) => STATS_DIP,
        Row::Share { .. } => SHARE_DIP,
        Row::Input { .. } => INPUT_DIP,
        Row::Status { .. } => STATUS_DIP,
        Row::Separator => SEPARATOR_DIP,
        Row::Sample { .. } => SAMPLE_DIP,
        Row::Color { .. } => COLOR_ROW_DIP,
        Row::Search { .. } => SEARCH_DIP,
        Row::Result { .. } => RESULT_DIP,
        Row::Footer { .. } => FOOTER_DIP,
        Row::Track { .. } => TRACK_DIP,
        Row::Calendar(days) => CAL_HEAD_DIP + CAL_WEEK_DIP * days.len().div_ceil(7) as f32,
        Row::Header { .. }
        | Row::HeaderAction { .. }
        | Row::Slider { .. }
        | Row::Item { .. }
        | Row::Segmented { .. }
        | Row::Link { .. }
        | Row::Actions(_) => ROW_DIP,
        Row::AppStrip { apps, more } => {
            let cols = app_cols(page_width(width_px, scale) as f32 / scale);
            let lines = grid_lines(apps.len() + usize::from(more.is_some()), cols).min(APP_ROWS as i32);
            return lines * px(APP_CELL_DIP.1) + (lines - 1) * px(APP_GAP_DIP);
        }
        Row::Board { cells, plus } => {
            let lines = grid_lines(cells.len() + usize::from(plus.is_some()), TILE_COLS);
            return lines * px(TILE_DIP) + (lines - 1) * px(TILE_GAP_DIP);
        }
        Row::TileGrid { tiles, plus } => {
            let lines = grid_lines(tiles.len() + usize::from(plus.is_some()), TILE_COLS);
            return lines * px(TILE_DIP) + (lines - 1) * px(TILE_GAP_DIP);
        }
        Row::TrayGrid => return grid_lines(tray_count, tray_grid_cols(width_px, scale)) * px(TRAY_CELL_DIP),
    };
    px(dip)
}

/// Ô của từng nút trong hàng `Actions` `r` (px): `n` nút rộng bằng nhau, cách nhau `ACTIONS_GAP_DIP`, thụt
/// trên/dưới `ACTIONS_INSET_DIP`; nút đầu sát trái, nút cuối sát phải. Vẽ và nhận chuột dùng chung.
pub fn action_rects(r: Rect, n: usize, scale: f32) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let n = n as i32;
    let gap = dip_to_px(ACTIONS_GAP_DIP, scale);
    let inset = dip_to_px(ACTIONS_INSET_DIP, scale);
    let room = (r.width() - gap * (n - 1)).max(0);
    (0..n)
        .map(|i| {
            let left = r.left + room * i / n + gap * i;
            let right = r.left + room * (i + 1) / n + gap * i;
            Rect { left, top: r.top + inset, right, bottom: r.bottom - inset }
        })
        .collect()
}

/// Cao các hàng của trang AI (DIP).
pub const METER_DIP: f32 = 58.0;
pub const CHARTS_DIP: f32 = 108.0;
pub const STATS_DIP: f32 = 52.0;
pub const SHARE_DIP: f32 = 24.0;
/// Phần trên (tên biểu đồ) và dưới (nhãn trục) vùng cột; khe giữa hai biểu đồ.
pub const CHART_TITLE_DIP: f32 = 22.0;
pub const CHART_AXIS_DIP: f32 = 18.0;
pub const CHART_GAP_DIP: f32 = 16.0;

/// Ô của từng biểu đồ trong hàng `r`: chia đều, lề hai bên như chữ của hàng. Vẽ và nhận chuột dùng chung.
pub fn chart_rects(r: Rect, n: usize, scale: f32) -> Vec<Rect> {
    let pad = dip_to_px(PANEL_SIDE_PAD_DIP, scale);
    let gap = dip_to_px(CHART_GAP_DIP, scale);
    let n = n.max(1) as i32;
    let room = (r.width() - 2 * pad - gap * (n - 1)).max(0);
    (0..n)
        .map(|i| {
            let left = r.left + pad + room * i / n + gap * i;
            Rect { left, top: r.top, right: r.left + pad + room * (i + 1) / n + gap * i, bottom: r.bottom }
        })
        .collect()
}

/// Cột của một biểu đồ (cả bề cao vùng cột, kể cả khe: dễ rê trúng).
pub fn bar_rects(chart: Rect, n: usize, scale: f32) -> Vec<Rect> {
    let top = chart.top + dip_to_px(CHART_TITLE_DIP, scale);
    let bottom = chart.bottom - dip_to_px(CHART_AXIS_DIP, scale);
    let n = n.max(1) as i32;
    (0..n)
        .map(|i| Rect { left: chart.left + chart.width() * i / n, top, right: chart.left + chart.width() * (i + 1) / n, bottom })
        .collect()
}

/// Nút tắt vẫn có hot để nuốt cú bấm (không lọt xuống hàng bên dưới); model biết nút tắt và bỏ qua.
fn push_button(hots: &mut Vec<Hot>, b: &Button, rect: Rect) {
    hots.push(Hot { id: b.id, rect });
}

/// Hot của hàng nhận con lăn thay cho cuộn bảng: (id hot, id thanh trượt).
fn row_wheel(row: &Row, wheel: &mut Vec<(WidgetId, WidgetId)>) {
    if let Row::Slider { id, icon: (icon_id, _), .. } = row {
        wheel.push((*id, *id));
        wheel.push((*icon_id, *id));
    }
}

fn row_hots(row: &Row, r: Rect, scale: f32, hots: &mut Vec<Hot>) {
    let px = |dip: f32| dip_to_px(dip, scale);
    match row {
        Row::Header { toggle: Some((id, _)), .. } => {
            hots.push(Hot { id: *id, rect: Rect { left: r.right - px(TOGGLE_DIP), ..r } });
        }
        Row::Slider { id, icon: (icon_id, _), .. } => {
            let icon_right = r.left + px(SLIDER_ICON_DIP);
            hots.push(Hot { id: *icon_id, rect: Rect { right: icon_right, ..r } });
            hots.push(Hot { id: *id, rect: Rect { left: icon_right, right: r.right - px(SLIDER_LABEL_DIP), ..r } });
        }
        Row::Item { id, trailing, enabled: true, .. } => {
            if let Some(b) = trailing {
                let inset = px(BUTTON_INSET_DIP);
                let right = r.right - inset;
                let rect = Rect { left: right - px(BUTTON_DIP), top: r.top + inset, right, bottom: r.bottom - inset };
                push_button(hots, b, rect);
            }
            hots.push(Hot { id: *id, rect: r });
        }
        Row::Segmented { options, .. } => {
            let n = options.len() as i32;
            for (i, (id, _)) in options.iter().enumerate() {
                let i = i as i32;
                let left = r.left + r.width() * i / n;
                let right = r.left + r.width() * (i + 1) / n;
                hots.push(Hot { id: *id, rect: Rect { left, right, ..r } });
            }
        }
        Row::Input { id, reveal, submit, .. } => {
            let submit_left = r.right - px(BUTTON_DIP);
            let field_right = submit_left - px(INPUT_GAP_DIP);
            push_button(hots, submit, Rect { left: submit_left, ..r });
            hots.push(Hot { id: *reveal, rect: Rect { left: field_right - px(REVEAL_DIP), right: field_right, ..r } });
            hots.push(Hot { id: *id, rect: Rect { right: field_right, ..r } });
        }
        Row::HeaderAction { button, .. } => push_button(hots, button, header_button_rect(r, scale)),
        Row::Link { id, .. } | Row::Track { id, .. } => hots.push(Hot { id: *id, rect: r }),
        Row::Color { values, .. } => {
            for ((id, _), rect) in values.iter().zip(color_rects(r, scale).1) {
                hots.push(Hot { id: *id, rect });
            }
        }
        Row::Actions(buttons) => {
            for (b, rect) in buttons.iter().zip(action_rects(r, buttons.len(), scale)) {
                push_button(hots, b, rect);
            }
        }
        Row::Charts(charts) => {
            for (chart, area) in charts.iter().zip(chart_rects(r, charts.len(), scale)) {
                let bars = bar_rects(area, chart.bars.len(), scale);
                hots.extend(chart.bars.iter().zip(bars).map(|((id, _), rect)| Hot { id: *id, rect }));
            }
        }
        Row::Share { id, enabled: true, .. } => hots.push(Hot { id: *id, rect: r }),
        Row::Search { id, .. } | Row::Result { id, .. } => {
            hots.push(Hot { id: *id, rect: Rect { right: r.left + page_width(r.width(), scale), ..r } });
        }
        Row::AppStrip { apps, more } => {
            let cols = app_cols(page_width(r.width(), scale) as f32 / scale);
            let ids = apps.iter().map(|a| a.id).chain(more.map(|(id, _)| id));
            for (i, id) in ids.take(cols * APP_ROWS).enumerate() {
                hots.push(Hot { id, rect: app_cell_rect(r, i, cols, scale) });
            }
        }
        Row::Board { cells, plus } => {
            let ids = cells.iter().map(|c| match c {
                BoardCell::Tool(t) => t.id,
                BoardCell::Group(g) => g.id,
            });
            for (i, id) in ids.chain(*plus).enumerate() {
                hots.push(Hot { id, rect: tile_rect(r, i, scale) });
            }
        }
        Row::TileGrid { tiles, plus } => {
            for (i, id) in tiles.iter().map(|t| t.id).chain(*plus).enumerate() {
                hots.push(Hot { id, rect: tile_rect(r, i, scale) });
            }
        }
        Row::Footer { left, right } => {
            let w = px(FOOTER_BUTTON_DIP);
            for (i, (id, _, _)) in left.iter().enumerate() {
                let x = r.left + i as i32 * w;
                hots.push(Hot { id: *id, rect: Rect { left: x, right: x + w, ..r } });
            }
            let start = r.right - right.len() as i32 * w;
            for (i, (id, _, _)) in right.iter().enumerate() {
                let x = start + i as i32 * w;
                hots.push(Hot { id: *id, rect: Rect { left: x, right: x + w, ..r } });
            }
        }
        Row::Header { toggle: None, .. }
        | Row::Item { enabled: false, .. }
        | Row::BigValue { .. }
        | Row::Meter { .. }
        | Row::Stats(_)
        | Row::Share { enabled: false, .. }
        | Row::Status { .. }
        | Row::Separator
        | Row::Sample { .. }
        | Row::Calendar(_)
        | Row::TrayGrid => {}
    }
}

/// `width_px`: bề rộng vùng nội dung (đã trừ lề `PANEL_SIDE_PAD_DIP`, xem `panel_content_rect`);
/// hàng chiếm `0..width_px`, không thụt thêm.
/// Chiều cao mỗi hàng làm tròn riêng từ DIP; khung nhìn cao tối đa `PANEL_MAX_DIP`, dài hơn thì cuộn.
pub fn layout_panel(rows: &[Row], width_px: i32, scale: f32) -> PanelLayout {
    layout_panel_with(rows, width_px, scale, 0, dip_to_px(PANEL_MAX_DIP, scale))
}

/// Như `layout_panel`, cho dashboard: `tray_count` = số icon khay của `Row::TrayGrid` (quyết định chiều cao
/// lưới), `max_viewport_px` = trần khung nhìn (px) thay cho `PANEL_MAX_DIP`.
pub fn layout_panel_with(rows: &[Row], width_px: i32, scale: f32, tray_count: usize, max_viewport_px: i32) -> PanelLayout {
    layout_inner(rows, width_px, scale, tray_count, max_viewport_px, false)
}

/// Như `layout_panel_with` cho dashboard: hàng `Item` và `HeaderAction` (danh sách thông báo) chừa cột chấm trang ở mép phải,
/// để con lăn trên cột chấm vẫn đổi trang.
pub fn layout_dashboard(rows: &[Row], width_px: i32, scale: f32, tray_count: usize, max_viewport_px: i32) -> PanelLayout {
    layout_inner(rows, width_px, scale, tray_count, max_viewport_px, true)
}

fn layout_inner(
    rows: &[Row],
    width_px: i32,
    scale: f32,
    tray_count: usize,
    max_viewport_px: i32,
    dots_gutter: bool,
) -> PanelLayout {
    let mut rects = Vec::with_capacity(rows.len());
    let mut hots = Vec::new();
    let mut wheel = Vec::new();
    let mut tray = None;
    let mut drags = Vec::new();
    let mut board = None;
    let mut back = None;
    let mut page: Option<Rect> = None;
    let mut footer: Option<(i32, i32)> = None;
    let mut top = 0;
    for row in rows {
        let right = if dots_gutter && matches!(row, Row::Item { .. } | Row::Track { .. } | Row::HeaderAction { .. } | Row::Actions(_) | Row::Meter { .. } | Row::Charts(_) | Row::Stats(_) | Row::Share { .. }) { page_width(width_px, scale) } else { width_px };
        let r = Rect { left: 0, top, right, bottom: top + row_px(row, width_px, scale, tray_count) };
        row_hots(row, r, scale, &mut hots);
        row_wheel(row, &mut wheel);
        row_drags(row, r, scale, &mut drags);
        if matches!(row, Row::Board { .. }) {
            board = Some(r);
        }
        if matches!(row, Row::Link { .. }) {
            back = Some(r);
        }
        if matches!(row, Row::TrayGrid) && tray.is_none() {
            tray = Some(r);
        }
        if matches!(row, Row::Footer { .. }) {
            footer = Some(match footer {
                Some((t, h)) => (t, h + r.height()),
                None => (r.top, r.height()),
            });
        } else {
            page = Some(match page {
                Some(p) => Rect { top: p.top.min(r.top), bottom: p.bottom.max(r.bottom), ..p },
                None => r,
            });
        }
        rects.push(r);
        top = r.bottom;
    }
    let header = match (rows.first(), rects.first()) {
        (Some(Row::Search { .. }), Some(r)) => Some(r.bottom),
        _ => None,
    };
    PanelLayout {
        rows: rects,
        hots,
        wheel,
        content_height: top,
        viewport_height: top.min(max_viewport_px.max(0)),
        page: page.unwrap_or(Rect { left: 0, top: 0, right: width_px, bottom: 0 }),
        tray,
        footer,
        header,
        drags,
        board,
        back,
    }
}

/// Chiều cao khung nhìn cố định của dashboard (DIP): mọi trang/màn cùng một cỡ, nội dung dài hơn thì cuộn trong khung.
pub const DASH_VIEWPORT_DIP: f32 = 320.0;

impl PanelLayout {
    /// Ép khung nhìn đúng `px` (kể cả khi nội dung ngắn hơn): khung không đổi cỡ theo trang. Footer vẫn ghim đáy.
    pub fn with_viewport(mut self, px: i32) -> Self {
        self.viewport_height = px.max(0);
        self
    }

    /// Vùng trang (toạ độ nội dung, chưa trừ cuộn): bao mọi hàng trừ `Footer`. Render lật trang trong vùng này;
    /// app dùng nó để biết con lăn đổi trang hay không. Không có hàng nào ngoài footer: cao 0.
    pub fn page_area(&self) -> Rect {
        self.page
    }

    /// Cao (px) phần khung nhìn dành cho vùng trang: khung nhìn trừ footer ghim ở đáy (không âm).
    /// Không có footer: cả khung nhìn.
    pub fn page_viewport_height(&self) -> i32 {
        match self.footer {
            Some((_, h)) => (self.viewport_height - h).max(0),
            None => self.viewport_height,
        }
    }

    /// Đỉnh (toạ độ nội dung) và tổng cao của các hàng `Footer`; `None` khi không có footer.
    pub fn footer_range(&self) -> Option<(i32, i32)> {
        self.footer
    }

    /// Độ cuộn "ảo" của footer: footer vẽ và nhận chuột như thể bảng cuộn tới đây (đỉnh footer − cao vùng trang),
    /// nên luôn nằm sát đáy khung nhìn dù trang cuộn tới đâu. 0 khi không có footer.
    pub fn footer_scroll(&self) -> i32 {
        self.footer.map_or(0, |(top, _)| top - self.page_viewport_height())
    }

    /// Ô icon khay của lưới `TrayGrid` tại `x, y` (toạ độ khung nhìn như `hit`), trong `count` icon.
    pub fn tray_at(&self, x: i32, y: i32, scroll: i32, count: usize, scale: f32) -> Option<usize> {
        let row = self.tray?;
        if y < 0 || y >= self.page_viewport_height() {
            return None;
        }
        let y = y + scroll;
        if !row.contains(x, y) {
            return None;
        }
        (0..count).find(|&i| tray_grid_cell(row, i, scale).contains(x, y))
    }

    /// `x, y` tính từ gốc khung nhìn; điểm ngoài khung nhìn không trúng gì.
    pub fn hit(&self, x: i32, y: i32, scroll: i32) -> Option<WidgetId> {
        if y < 0 || y >= self.viewport_height {
            return None;
        }
        // Thanh tìm ghim đỉnh: vùng đỉnh chỉ trúng nó (không cộng cuộn); phần dưới chỉ trúng hàng cuộn.
        let hb = self.header.unwrap_or(0);
        if self.header.is_some() && y < hb {
            return self.hots.iter().find(|h| h.rect.bottom <= hb && h.rect.contains(x, y)).map(|h| h.id);
        }
        let Some((footer_top, _)) = self.footer else {
            let y = y + scroll;
            return self.hots.iter().find(|h| h.rect.top >= hb && h.rect.contains(x, y)).map(|h| h.id);
        };
        // Footer ghim: vùng đáy khung nhìn chỉ trúng footer, phần trên chỉ trúng hàng trang (cuộn).
        if y >= self.page_viewport_height() {
            let y = y + self.footer_scroll();
            return self.hots.iter().find(|h| h.rect.top >= footer_top && h.rect.contains(x, y)).map(|h| h.id);
        }
        let y = y + scroll;
        self.hots.iter().find(|h| h.rect.top >= hb && h.rect.bottom <= footer_top && h.rect.contains(x, y)).map(|h| h.id)
    }

    /// Đáy (toạ độ nội dung) của thanh tìm ghim đỉnh; `None` khi hàng đầu không phải `Search`.
    pub fn header_bottom(&self) -> Option<i32> {
        self.header
    }

    /// Kẹp cuộn vào 0..=(nội dung − khung nhìn); gọi lại sau mỗi lần nội dung đổi.
    pub fn clamp_scroll(&self, scroll: i32) -> i32 {
        scroll.clamp(0, (self.content_height - self.viewport_height).max(0))
    }

    /// Thanh trượt nhận con lăn khi chuột trúng hot `id` (rãnh/núm hoặc icon bên trái); `None` = cuộn bảng.
    pub fn wheel_target(&self, id: WidgetId) -> Option<WidgetId> {
        self.wheel.iter().find(|(hot, _)| *hot == id).map(|&(_, slider)| slider)
    }

    /// Món kéo được ứng với `id`.
    pub fn drag_of(&self, id: WidgetId) -> Option<DragHot> {
        self.drags.iter().copied().find(|d| d.id == id)
    }

    /// Có lưới Tiện ích (chuột phải vùng trống mở menu "Nhóm mới").
    #[must_use]
    pub fn has_board(&self) -> bool {
        self.board.is_some()
    }

    /// Kéo `src` tới `x, y` (toạ độ khung nhìn) thì thả được vào đâu; `None` = thả là huỷ.
    pub fn drop_at(&self, x: i32, y: i32, scroll: i32, src: WidgetId, scale: f32) -> Option<DropSpot> {
        let source = self.drag_of(src)?;
        if y < self.header.unwrap_or(0) || y >= self.page_viewport_height() {
            return None;
        }
        let y = y + scroll;
        if self.board.is_none() && source.kind == DragKind::Slot && self.back.is_some_and(|r| r.contains(x, y)) {
            return Some(DropSpot::Out);
        }
        // Nới mỗi món nửa khe để thả vào khe không nhảy về cuối lưới.
        let half = dip_to_px(TILE_GAP_DIP, scale) / 2;
        let near = |r: Rect| Rect { left: r.left - half, top: r.top - half, right: r.right + half, bottom: r.bottom + half };
        let hit = self.drags.iter().find(|d| d.rect.contains(x, y)).or_else(|| self.drags.iter().find(|d| near(d.rect).contains(x, y)));
        if let Some(d) = hit {
            // Thả lên chính mình: không làm gì.
            if d.id == src {
                return None;
            }
            let at = (x - d.rect.left) as f32 / d.rect.width().max(1) as f32;
            // Ô lẻ thả vào giữa món khác: vào folder / tạo folder. Folder và ô trong folder chỉ đổi chỗ.
            let onto = source.kind == DragKind::Tool && (0.25..=0.75).contains(&at);
            return Some(match () {
                _ if onto => DropSpot::Onto(d.id),
                _ if at < 0.5 => DropSpot::Before(d.id),
                _ => DropSpot::After(d.id),
            });
        }
        (self.board.is_some() && self.page.contains(x, y.min(self.page.bottom - 1))).then_some(DropSpot::End)
    }

    pub fn rect_of(&self, id: WidgetId) -> Option<Rect> {
        self.hots.iter().find(|h| h.id == id).map(|h| h.rect)
    }
}

/// Giá trị 0..=1 của thanh trượt tại cột `x`.
pub fn slider_value_at(track: Rect, x: i32) -> f32 {
    if track.width() <= 0 {
        return 0.0;
    }
    ((x - track.left) as f32 / track.width() as f32).clamp(0.0, 1.0)
}

/// Rãnh vẽ của thanh trượt trong vùng nhận chuột `hot` (`rect_of` của id thanh trượt): thụt mỗi bên
/// `SLIDER_TRACK_INSET_DIP` để núm ở 0 và 1 không tràn ra ngoài. Bấm/kéo dùng chính rãnh này với
/// `slider_value_at`, nên điểm bấm trùng chỗ núm được vẽ.
pub fn slider_track(hot: Rect, scale: f32) -> Rect {
    let inset = dip_to_px(SLIDER_TRACK_INSET_DIP, scale).min(hot.width() / 2);
    Rect { left: hot.left + inset, right: hot.right - inset, ..hot }
}

/// Toạ độ x của núm thanh trượt ứng với `value`.
pub fn slider_thumb_x(track: Rect, value: f32) -> f32 {
    track.left as f32 + value.clamp(0.0, 1.0) * track.width() as f32
}

/// Chữ đang gõ trong ô tìm, và kết quả đang chọn (chỉ số hàng, tên, chú thích).
fn search_state(rows: &[Row]) -> (Option<&str>, Option<(usize, &str, &str)>) {
    let query = rows.iter().find_map(|r| match r {
        Row::Search { display, .. } => Some(display.as_str()),
        _ => None,
    });
    let selected = rows.iter().enumerate().find_map(|(i, r)| match r {
        Row::Result { title, secondary, selected: true, .. } => Some((i, title.as_str(), secondary.as_str())),
        _ => None,
    });
    (query, selected)
}

/// Độ cuộn sau khi hàng đổi từ `old` sang `new`. Màn kết quả tìm: gõ chữ khác thì về đầu; dòng đang chọn đổi (phím
/// ↑/↓) thì cuộn vừa đủ để thấy nó; kết quả về thêm thì giữ chỗ người dùng đang xem. Màn khác: chỉ kẹp.
pub fn follow_selection(old: (&[Row], &PanelLayout), new: (&[Row], &PanelLayout), scroll: i32) -> i32 {
    let is_results = |rows: &[Row]| rows.iter().any(|r| matches!(r, Row::Result { .. }));
    if is_results(old.0) != is_results(new.0) {
        return 0;
    }
    let ((old_query, old_sel), (query, sel)) = (search_state(old.0), search_state(new.0));
    if old_query != query && is_results(new.0) {
        return 0;
    }
    let layout = new.1;
    let scroll = layout.clamp_scroll(scroll);
    let Some((i, title, secondary)) = sel else { return scroll };
    // Đang thấy dòng chọn cũ không: người dùng tự lăn đi chỗ khác thì không kéo về khi chỉ có thêm kết quả.
    let fits = |l: &PanelLayout, r: Rect, s: i32| r.top - s >= l.header.unwrap_or(0) && r.bottom - s <= l.page_viewport_height();
    let moved = match old_sel {
        Some((j, t, s)) => (t, s) != (title, secondary) || (i != j && fits(old.1, old.1.rows[j], scroll)),
        None => true,
    };
    if !moved {
        return scroll;
    }
    let first = new.0.iter().position(|r| matches!(r, Row::Result { .. })) == Some(i);
    let r = layout.rows[i];
    let (top, bottom) = (r.top - layout.header.unwrap_or(0), r.bottom - layout.page_viewport_height());
    layout.clamp_scroll(if first { 0 } else if scroll > top { top } else { scroll.max(bottom) })
}

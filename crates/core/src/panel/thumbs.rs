//! Bố cục dải thumbnail khi rê icon app (thuần, không DWM): mỗi cửa sổ một thumbnail rộng 160 DIP giữ tỉ lệ
//! (cao tối đa 100 DIP), tiêu đề dưới; tối đa 3 mỗi hàng, 2 hàng. Nhiều hơn 6 cửa sổ: hàng cuối (hàng 2) thành
//! danh sách tiêu đề cho cửa sổ thứ 4 trở đi.
//!
//! ```text
//!  origin
//!  ┌────────┐ ┌────────┐ ┌────────┐
//!  │ ảnh 0  │ │ ảnh 1  │ │ ảnh 2  │   ảnh căn giữa ô 160 DIP, mép trên thẳng hàng
//!  └────────┘ └────────┘ └────────┘
//!   tiêu đề    tiêu đề    tiêu đề    THUMB_TITLE_DIP
//!  ┌────────┐ ┌────────┐ ┌────────┐   (≤ 6 cửa sổ) hàng 2 như hàng 1
//!  │ ảnh 3  │ …                       (> 6 cửa sổ) mỗi cửa sổ từ chỉ số 3 một dòng THUMB_LIST_ROW_DIP,
//!                                      rộng trọn 3 ô
//! ```

use crate::geometry::{dip_to_px, Rect};

pub const THUMB_WIDTH_DIP: f32 = 160.0;
pub const THUMB_MAX_HEIGHT_DIP: f32 = 100.0;
/// Cửa sổ thu nhỏ (DWM trả cỡ 0): ô giữ chỗ 160 × 90 DIP (render vẽ icon app + `Đã thu nhỏ`).
pub const THUMB_PLACEHOLDER_DIP: (f32, f32) = (160.0, 90.0);
pub const THUMB_GAP_DIP: f32 = 8.0;
/// Dòng tiêu đề dưới mỗi hàng ảnh.
pub const THUMB_TITLE_DIP: f32 = 20.0;
/// Một dòng của danh sách tiêu đề.
pub const THUMB_LIST_ROW_DIP: f32 = 24.0;
pub const THUMBS_PER_ROW: usize = 3;
pub const THUMB_ROWS: usize = 2;
/// Số dòng tối đa của danh sách tiêu đề; dài hơn thì cắt và thêm một dòng `+N cửa sổ khác` (render vẽ).
pub const THUMB_LIST_MAX_ROWS: usize = 5;
/// Chiều cao tối đa (DIP) của dải: hàng ảnh cao nhất (100 + tiêu đề) + khe + danh sách đầy (5 dòng + dòng `+N`).
/// Cửa sổ island chừa chỗ cho đúng số này.
pub const THUMB_STRIP_MAX_DIP: f32 = 280.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbLayout {
    /// Một ô mỗi cửa sổ, cùng thứ tự với `sizes`: ảnh thumbnail (chỉ số < `list_from`) hoặc dòng tiêu đề.
    /// Dòng tiêu đề quá `THUMB_LIST_MAX_ROWS` bị cắt: ô rộng 0 cao 0 (không vẽ, không nhận chuột).
    pub rects: Vec<Rect>,
    /// Từ chỉ số này trở đi là dòng tiêu đề (danh sách); `None` = mọi cửa sổ có ảnh.
    pub list_from: Option<usize>,
    /// Tổng chiều cao (px) từ `origin.1`.
    pub height: i32,
}

/// Cỡ ảnh (DIP) của cửa sổ cỡ nguồn `(w, h)` px: rộng 160 giữ tỉ lệ, cao quá 100 thì cao 100 rộng theo tỉ lệ.
fn thumb_dip((w, h): (i32, i32)) -> (f32, f32) {
    if w <= 0 || h <= 0 {
        return THUMB_PLACEHOLDER_DIP;
    }
    let (w, h) = (w as f32, h as f32);
    let tall = THUMB_WIDTH_DIP * h / w;
    if tall > THUMB_MAX_HEIGHT_DIP {
        (THUMB_MAX_HEIGHT_DIP * w / h, THUMB_MAX_HEIGHT_DIP)
    } else {
        (THUMB_WIDTH_DIP, tall)
    }
}

/// `sizes`: cỡ nguồn (px) của từng cửa sổ (`DwmQueryThumbnailSourceSize`; (0, 0) khi thu nhỏ);
/// `origin`: góc trên trái dải (px, toạ độ của người gọi).
pub fn thumb_layout(sizes: &[(i32, i32)], origin: (i32, i32), scale: f32) -> ThumbLayout {
    let px = |dip: f32| dip_to_px(dip, scale);
    let (cell, gap, title) = (px(THUMB_WIDTH_DIP), px(THUMB_GAP_DIP), px(THUMB_TITLE_DIP));
    let max = THUMBS_PER_ROW * THUMB_ROWS;
    let list_from = (sizes.len() > max).then_some(THUMBS_PER_ROW * (THUMB_ROWS - 1));
    let shown = list_from.unwrap_or(sizes.len());

    let mut rects = Vec::with_capacity(sizes.len());
    let mut top = origin.1;
    let mut bottom = origin.1;
    for line in sizes[..shown].chunks(THUMBS_PER_ROW) {
        let dims: Vec<(i32, i32)> = line.iter().map(|&s| thumb_dip(s)).map(|(w, h)| (px(w), px(h))).collect();
        let row_h = dims.iter().map(|d| d.1).max().unwrap_or(0);
        for (col, (w, h)) in dims.into_iter().enumerate() {
            let left = origin.0 + col as i32 * (cell + gap) + (cell - w) / 2;
            rects.push(Rect { left, top, right: left + w, bottom: top + h });
        }
        bottom = top + row_h + title;
        top = bottom + gap;
    }
    if list_from.is_some() {
        let width = THUMBS_PER_ROW as i32 * cell + (THUMBS_PER_ROW as i32 - 1) * gap;
        let row = px(THUMB_LIST_ROW_DIP);
        let hidden = (sizes.len() - shown).saturating_sub(THUMB_LIST_MAX_ROWS);
        for _ in shown..sizes.len() - hidden {
            rects.push(Rect { left: origin.0, top, right: origin.0 + width, bottom: top + row });
            bottom = top + row;
            top = bottom;
        }
        if hidden > 0 {
            // Dòng cuối `+N cửa sổ khác`; các cửa sổ bị cắt dồn về một ô rỗng ở đáy.
            bottom = top + row;
            rects.extend((0..hidden).map(|_| Rect { left: origin.0, top: bottom, right: origin.0, bottom }));
        }
    }
    ThumbLayout { rects, list_from, height: bottom - origin.1 }
}

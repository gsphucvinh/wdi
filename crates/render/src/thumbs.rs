//! Dải thumbnail DWM của dashboard (rê icon app 400 ms): hình học thuần (test được không cần màn hình) và phần
//! đăng ký / cập nhật / huỷ `DwmRegisterThumbnail`.
//!
//! Ràng buộc từ spike (Task 1): thumbnail đăng ký trên cửa sổ vẽ (có target DComp) của island; DWM vẽ thumbnail
//! ĐÈ lên nội dung DComp, nên nút `×` nằm ở dòng tiêu đề bên dưới ảnh (không vẽ được trên ảnh).
//!
//! Không để thumbnail sót: `Strip` huỷ mọi thumbnail khi bị drop (đóng bảng, đổi trang, đổi DPI, ẩn island,
//! huỷ island); cửa sổ nguồn chết giữa chừng (`IsWindow` sai hoặc DWM báo lỗi) thì thumbnail đó bị huỷ ngay và ô đó
//! không vẽ / không nhận chuột nữa (chỉ số ô giữ nguyên để khớp `thumb_id(i)` của model).

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_VISIBLE,
};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IsIconic, IsWindow};
use windypill_core::geometry::{dip_to_px, Rect};
use windypill_core::log;
use windypill_core::panel::thumbs::{
    thumb_layout, ThumbLayout, THUMBS_PER_ROW, THUMB_GAP_DIP, THUMB_LIST_ROW_DIP, THUMB_STRIP_MAX_DIP,
    THUMB_TITLE_DIP, THUMB_WIDTH_DIP,
};

/// Khe giữa đáy dashboard và dải (origin của `thumb_layout` = đáy dashboard + khe này).
pub(crate) const STRIP_GAP_DIP: f32 = 6.0;
/// Khung tối bo góc quanh mỗi ô: nới ra ngoài ô thumbnail.
pub(crate) const CARD_PAD_DIP: f32 = 3.0;
/// Nút `×` (vuông) ở cuối dòng tiêu đề.
pub(crate) const CLOSE_DIP: f32 = 18.0;

/// Chiều cao (px) cửa sổ island phải chừa cho dải đầy nhất: khe + dải + khung nới hai phía.
pub(crate) fn strip_frame_px(scale: f32) -> i32 {
    dip_to_px(THUMB_STRIP_MAX_DIP + STRIP_GAP_DIP + 2.0 * CARD_PAD_DIP, scale)
}

/// Bố cục dải theo toạ độ cửa sổ (px): khối ô căn giữa ngang quanh `center_x`, đầu dải dưới `dashboard_bottom` một khe.
/// `sizes`: cỡ nguồn từng cửa sổ ((0, 0) khi thu nhỏ / không xem trước).
pub(crate) fn strip_layout(sizes: &[(i32, i32)], dashboard_bottom: i32, center_x: i32, scale: f32) -> StripGeom {
    let (cell, gap) = (dip_to_px(THUMB_WIDTH_DIP, scale), dip_to_px(THUMB_GAP_DIP, scale));
    let cols = sizes.len().min(THUMBS_PER_ROW).max(1) as i32;
    let width = cols * cell + (cols - 1) * gap;
    let origin = (center_x - width / 2, dashboard_bottom + dip_to_px(STRIP_GAP_DIP, scale));
    StripGeom { layout: thumb_layout(sizes, origin, scale), origin, scale }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StripGeom {
    pub layout: ThumbLayout,
    pub origin: (i32, i32),
    scale: f32,
}
/// Khung tối của một ô và các vùng con (toạ độ cửa sổ, px).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Card {
    /// Khung tối bo góc bao ô (đã nới `CARD_PAD_DIP`); vùng nhận chuột của ô.
    pub card: Rect,
    /// Ô ảnh thumbnail; `None` với dòng tiêu đề của danh sách.
    pub image: Option<Rect>,
    /// Dòng chữ tiêu đề.
    pub title: Rect,
    /// Nút `×`.
    pub close: Rect,
}

impl StripGeom {
    fn scale(&self) -> f32 {
        self.scale
    }

    /// Ô thứ `i` (theo chỉ số cửa sổ); `None` nếu ô bị cắt khỏi danh sách (rộng 0) hoặc `i` ngoài.
    pub fn card(&self, i: usize) -> Option<Card> {
        let r = *self.layout.rects.get(i)?;
        if r.width() <= 0 || r.height() <= 0 {
            return None;
        }
        let s = self.scale();
        let px = |dip: f32| dip_to_px(dip, s);
        let (pad, close) = (px(CARD_PAD_DIP), px(CLOSE_DIP));
        if self.layout.list_from.is_some_and(|from| i >= from) {
            let c = Rect { left: r.right - px(3.0) - close, top: r.top + (r.height() - close) / 2, right: r.right - px(3.0), bottom: 0 };
            let close = Rect { bottom: c.top + close, ..c };
            let card = Rect { left: r.left - pad, top: r.top, right: r.right + pad, bottom: r.bottom };
            return Some(Card { card, image: None, title: Rect { left: r.left + px(6.0), right: close.left - px(2.0), ..r }, close });
        }
        let (cell, gap, title_h) = (px(THUMB_WIDTH_DIP), px(THUMB_GAP_DIP), px(THUMB_TITLE_DIP));
        let col = (i % THUMBS_PER_ROW) as i32;
        let cell_left = self.origin.0 + col * (cell + gap);
        // Cao của hàng: ảnh cao nhất cùng hàng (mọi ảnh cùng hàng chung `top`).
        let line = i / THUMBS_PER_ROW * THUMBS_PER_ROW;
        let shown = self.layout.list_from.unwrap_or(self.layout.rects.len());
        let row_h = self.layout.rects[line..shown.min(line + THUMBS_PER_ROW)].iter().map(|x| x.height()).max().unwrap_or(0);
        let title_top = r.top + row_h;
        let card = Rect { left: cell_left - pad, top: r.top - pad, right: cell_left + cell + pad, bottom: title_top + title_h + pad };
        let cl = Rect {
            left: cell_left + cell - close - px(2.0),
            top: title_top + (title_h - close) / 2,
            right: cell_left + cell - px(2.0),
            bottom: title_top + (title_h - close) / 2 + close,
        };
        let title = Rect { left: cell_left + px(4.0), top: title_top, right: cl.left - px(2.0), bottom: title_top + title_h };
        Some(Card { card, image: Some(r), title, close: cl })
    }

    /// Dòng `+N cửa sổ khác` cuối danh sách bị cắt: ô và số cửa sổ bị cắt.
    pub fn overflow(&self) -> Option<(Rect, usize)> {
        let from = self.layout.list_from?;
        let hidden = self.layout.rects.iter().skip(from).filter(|r| r.width() <= 0).count();
        if hidden == 0 {
            return None;
        }
        let row = dip_to_px(THUMB_LIST_ROW_DIP, self.scale());
        let width = THUMBS_PER_ROW as i32 * dip_to_px(THUMB_WIDTH_DIP, self.scale())
            + (THUMBS_PER_ROW as i32 - 1) * dip_to_px(THUMB_GAP_DIP, self.scale());
        let bottom = self.layout.rects.iter().skip(from).find(|r| r.width() <= 0)?.top;
        Some((Rect { left: self.origin.0, top: bottom - row, right: self.origin.0 + width, bottom }, hidden))
    }

    /// Đáy của dải (kể cả khung nới): cửa sổ island phải cao tới đây.
    pub fn bottom(&self) -> i32 {
        self.origin.1 + self.layout.height + dip_to_px(CARD_PAD_DIP, self.scale())
    }

    /// Hợp của mọi khung ô (kể cả khe giữa ô): trong vùng này con trỏ vẫn thuộc island.
    pub fn bounds(&self) -> Rect {
        let (cell, gap) = (dip_to_px(THUMB_WIDTH_DIP, self.scale()), dip_to_px(THUMB_GAP_DIP, self.scale()));
        let pad = dip_to_px(CARD_PAD_DIP, self.scale());
        let cols = self.layout.rects.len().min(THUMBS_PER_ROW).max(1) as i32;
        Rect {
            left: self.origin.0 - pad,
            top: self.origin.1 - pad,
            right: self.origin.0 + cols * cell + (cols - 1) * gap + pad,
            bottom: self.bottom(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    /// Thumbnail DWM sống đè lên ô ảnh.
    Preview,
    /// Cửa sổ thu nhỏ: icon app + `Đã thu nhỏ`.
    Minimized,
    /// Đăng ký thumbnail thất bại (cửa sổ chạy quyền cao hơn…): icon app + `Không xem trước được`.
    NoPreview,
    /// Dòng tiêu đề của danh sách (hàng cuối khi > 6 cửa sổ).
    List,
}

/// Một ô cần vẽ (render nhận từ island, đã dựng sẵn toạ độ).
#[derive(Clone, Debug)]
pub struct CardFrame {
    pub(crate) card: Rect,
    pub(crate) image: Option<Rect>,
    pub(crate) title: Rect,
    pub(crate) close: Rect,
    pub(crate) text: String,
    pub(crate) kind: CardKind,
    /// Con trỏ trên ô (hiện `×`) / trên chính nút `×`.
    pub(crate) hover: bool,
    pub(crate) close_hover: bool,
}

/// Cả dải cần vẽ.
#[derive(Clone, Debug, Default)]
pub struct StripFrame {
    pub(crate) cards: Vec<CardFrame>,
    /// Dòng `+N cửa sổ khác`.
    pub(crate) overflow: Option<(Rect, usize)>,
    /// Khoá icon app (bitmap trong cache icon của island) cho ô thu nhỏ.
    pub(crate) icon: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Thumbnail DWM đang đăng ký (handle).
    Live(isize),
    Minimized,
    NoPreview,
    /// Dòng danh sách (không có thumbnail).
    List,
    /// Cửa sổ nguồn đã chết / DWM báo lỗi: không vẽ, không nhận chuột.
    Dead,
}

struct Item {
    wid: isize,
    title: String,
    state: State,
}

/// Dải thumbnail đang hiện. Drop = huỷ mọi thumbnail DWM.
pub(crate) struct Strip {
    items: Vec<Item>,
    /// Cỡ nguồn từng cửa sổ lúc hiện (cố định để bố cục không nhảy khi một cửa sổ chết).
    sizes: Vec<(i32, i32)>,
    /// Gốc dải đã gửi cho DWM (tránh gọi lại khi không đổi).
    applied: Option<(i32, i32)>,
    pub icon: Option<u64>,
    scale: f32,
}

fn hwnd_of(wid: isize) -> HWND {
    HWND(wid as *mut core::ffi::c_void)
}

fn window_alive(wid: isize) -> bool {
    unsafe { IsWindow(Some(hwnd_of(wid))) }.as_bool()
}

fn window_title(wid: isize) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd_of(wid), &mut buf) };
    String::from_utf16_lossy(&buf[..usize::try_from(n).unwrap_or(0).min(buf.len())])
}

fn unregister(h: isize) {
    unsafe {
        let _ = DwmUnregisterThumbnail(h);
    }
}

impl Strip {
    /// Đăng ký thumbnail cho từng cửa sổ trong `wids` trên cửa sổ vẽ `dest`. Chỉ ba cửa sổ đầu của dải > 6 và
    /// sáu cửa sổ đầu còn lại có ảnh; cửa sổ thu nhỏ không đăng ký (vẽ icon + chữ); lỗi thì ô đó chết.
    pub fn show(dest: HWND, wids: &[isize], scale: f32) -> Strip {
        let list_from = thumb_layout(&vec![(1, 1); wids.len()], (0, 0), 1.0).list_from;
        let shown = list_from.unwrap_or(wids.len());
        let mut items = Vec::with_capacity(wids.len());
        let mut sizes = Vec::with_capacity(wids.len());
        for (i, &wid) in wids.iter().enumerate() {
            let title = window_title(wid);
            let (state, size) = if !window_alive(wid) {
                (State::Dead, (0, 0))
            } else if i >= shown {
                (State::List, (0, 0))
            } else if unsafe { IsIconic(hwnd_of(wid)) }.as_bool() {
                (State::Minimized, (0, 0))
            } else {
                match unsafe { DwmRegisterThumbnail(dest, hwnd_of(wid)) } {
                    Ok(h) => match unsafe { DwmQueryThumbnailSourceSize(h) } {
                        Ok(s) if s.cx > 0 && s.cy > 0 => (State::Live(h), (s.cx, s.cy)),
                        res => {
                            // Cửa sổ vừa đóng (hoặc cỡ 0): bỏ thumbnail ngay, không để sót.
                            log::line(&format!("thumb_size_failed ok={}", res.is_ok()));
                            unregister(h);
                            (State::Dead, (0, 0))
                        }
                    },
                    Err(e) => {
                        log::line(&format!("thumb_register_failed {e}"));
                        (State::NoPreview, (0, 0))
                    }
                }
            };
            items.push(Item { wid, title, state });
            sizes.push(size);
        }
        Strip { items, sizes, applied: None, icon: None, scale }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Bố cục theo đáy dashboard hiện tại (px) và tâm ngang.
    pub fn geom(&self, dashboard_bottom: i32, center_x: i32) -> StripGeom {
        strip_layout(&self.sizes, dashboard_bottom, center_x, self.scale)
    }

    /// Huỷ thumbnail của cửa sổ đã chết, cập nhật vị trí các thumbnail còn lại khi gốc dải đổi (hoặc `force`).
    /// Trả về true nếu có ô vừa chết (cần vẽ lại và có thể cần thu cửa sổ).
    pub fn sync(&mut self, geom: &StripGeom, force: bool) -> bool {
        let mut changed = false;
        let moved = force || self.applied != Some(geom.origin);
        for (i, item) in self.items.iter_mut().enumerate() {
            if item.state == State::Dead {
                continue;
            }
            if !window_alive(item.wid) {
                if let State::Live(h) = item.state {
                    unregister(h);
                }
                item.state = State::Dead;
                changed = true;
                continue;
            }
            let State::Live(h) = item.state else { continue };
            if !moved {
                continue;
            }
            let r = geom.layout.rects[i];
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                rcDestination: RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom },
                opacity: 255,
                fVisible: true.into(),
                ..Default::default()
            };
            if let Err(e) = unsafe { DwmUpdateThumbnailProperties(h, &props) } {
                log::line(&format!("thumb_update_failed {e}"));
                unregister(h);
                item.state = State::Dead;
                changed = true;
            }
        }
        self.applied = Some(geom.origin);
        changed
    }

    /// Còn ô nào sống (vẽ / nhận chuột) không.
    pub fn any_alive(&self) -> bool {
        self.items.iter().any(|i| i.state != State::Dead)
    }

    /// Ô `i` còn sống không (chết thì không nhận chuột).
    pub fn alive(&self, i: usize) -> bool {
        self.items.get(i).is_some_and(|it| it.state != State::Dead)
    }

    /// Dựng khung vẽ; `hover_index` / `close_hover` theo con trỏ.
    pub fn frame(&self, geom: &StripGeom, hover: Option<usize>, close_hover: bool) -> StripFrame {
        let mut cards = Vec::with_capacity(self.items.len());
        for (i, item) in self.items.iter().enumerate() {
            if item.state == State::Dead {
                continue;
            }
            let Some(c) = geom.card(i) else { continue };
            let kind = match item.state {
                State::Live(_) => CardKind::Preview,
                State::Minimized => CardKind::Minimized,
                State::NoPreview => CardKind::NoPreview,
                State::List | State::Dead => CardKind::List,
            };
            cards.push(CardFrame {
                card: c.card,
                image: c.image,
                title: c.title,
                close: c.close,
                text: item.title.clone(),
                kind,
                hover: hover == Some(i),
                close_hover: close_hover && hover == Some(i),
            });
        }
        StripFrame { cards, overflow: geom.overflow(), icon: self.icon }
    }
}

impl Drop for Strip {
    fn drop(&mut self) {
        for item in &mut self.items {
            if let State::Live(h) = item.state {
                unregister(h);
                item.state = State::Dead;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FHD: (i32, i32) = (1920, 1080);

    #[test]
    fn rects_follow_dashboard_bottom() {
        let a = strip_layout(&[FHD; 3], 300, 400, 1.0);
        // Origin = đáy dashboard + 6 DIP; khối ba ô (3 × 160 + 2 × 8 = 496) căn giữa quanh 400.
        assert_eq!(a.origin, (400 - 248, 306));
        assert_eq!(a.layout.rects[0].top, 306);
        assert_eq!(a.layout.rects[0].left, 152);
        let b = strip_layout(&[FHD; 3], 340, 400, 1.0);
        for (ra, rb) in a.layout.rects.iter().zip(&b.layout.rects) {
            assert_eq!((rb.left, rb.top, rb.right, rb.bottom), (ra.left, ra.top + 40, ra.right, ra.bottom + 40));
        }
        assert_eq!(b.bottom(), a.bottom() + 40);
        // Một cửa sổ: khối chỉ rộng một ô, vẫn căn giữa.
        assert_eq!(strip_layout(&[FHD], 300, 400, 1.0).layout.rects[0].left, 320);
        // DPI 125%: khe 6 DIP làm tròn theo scale.
        assert_eq!(strip_layout(&[FHD], 300, 400, 1.25).layout.rects[0].top, 300 + 8);
    }

    #[test]
    fn card_surrounds_image_and_close_sits_in_title_row() {
        let g = strip_layout(&[FHD, (1000, 2000), (0, 0)], 300, 400, 1.0);
        for i in 0..3 {
            let c = g.card(i).unwrap();
            let img = c.image.unwrap();
            assert!(c.card.left < img.left && c.card.right > img.right && c.card.top < img.top);
            // Dòng tiêu đề và nút × nằm dưới ảnh cao nhất của hàng, trong khung.
            assert!(c.close.top >= img.bottom && c.close.bottom <= c.card.bottom && c.close.right <= c.card.right);
            assert!(c.title.right <= c.close.left && c.title.left >= c.card.left);
        }
        // Ba ô cùng hàng: khung cùng đỉnh và cùng đáy dù ảnh cao thấp khác nhau.
        let (a, b) = (g.card(0).unwrap().card, g.card(1).unwrap().card);
        assert_eq!((a.top, a.bottom), (b.top, b.bottom));
        assert!(g.card(5).is_none());
    }

    #[test]
    fn long_list_has_rows_overflow_and_no_cards_for_hidden() {
        let g = strip_layout(&[FHD; 12], 300, 400, 1.0);
        let from = g.layout.list_from.unwrap();
        assert_eq!(from, 3);
        let first = g.card(from).unwrap();
        assert!(first.image.is_none());
        assert!(first.close.right <= first.card.right);
        let hidden = 12 - 3 - 5;
        for i in 3 + 5..12 {
            assert!(g.card(i).is_none(), "hidden row {i}");
        }
        let (row, n) = g.overflow().expect("overflow row");
        assert_eq!(n, hidden);
        assert_eq!(row.top, g.card(3 + 4).unwrap().card.bottom);
        assert!(g.bottom() >= row.bottom);
        // Không cắt thì không có dòng `+N`.
        assert!(strip_layout(&[FHD; 7], 300, 400, 1.0).overflow().is_none());
    }

    #[test]
    fn strip_fits_the_reserved_frame() {
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            for n in [1usize, 3, 6, 7, 40] {
                for size in [FHD, (1000, 3000), (0, 0)] {
                    let g = strip_layout(&vec![size; n], 0, 500, scale);
                    assert!(g.bottom() <= strip_frame_px(scale), "n {n} size {size:?} scale {scale}: {} > {}", g.bottom(), strip_frame_px(scale));
                    let b = g.bounds();
                    assert!(b.left < b.right && b.top < b.bottom);
                }
            }
        }
    }

    #[test]
    fn dead_window_handles_do_not_panic_and_leave_no_thumbnails() {
        // HWND chắc chắn không tồn tại: ô chết ngay, không đăng ký gì (Drop không có gì để huỷ).
        let s = Strip::show(HWND(core::ptr::null_mut()), &[0x7FFF_FFF0, 0x7FFF_FFF2], 1.0);
        assert!(!s.any_alive());
        assert!(!s.alive(0) && !s.alive(1) && !s.alive(2));
        let g = s.geom(300, 400);
        let f = s.frame(&g, None, false);
        assert!(f.cards.is_empty(), "dead cells draw nothing");
    }
}

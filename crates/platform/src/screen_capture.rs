//! Chụp toàn bộ màn hình ảo (mọi màn hình) bằng GDI vào RAM; không ghi đĩa.

use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
use windypill_core::log;
use windypill_core::screen_tools::{PxRect, Rgb};

/// Ảnh màn hình BGRA, hàng trên trước. `origin` = toạ độ màn hình của pixel đầu (âm khi có màn hình bên trái / trên).
pub struct Frame {
    pub origin: (i32, i32),
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

impl Frame {
    fn offset(&self, x: u32, y: u32) -> usize {
        (y as usize * self.w as usize + x as usize) * 4
    }

    pub fn pixel(&self, screen_x: i32, screen_y: i32) -> Option<Rgb> {
        let x = u32::try_from(screen_x.checked_sub(self.origin.0)?).ok()?;
        let y = u32::try_from(screen_y.checked_sub(self.origin.1)?).ok()?;
        if x >= self.w || y >= self.h {
            return None;
        }
        let p = self.bgra.get(self.offset(x, y)..self.offset(x, y) + 3)?;
        Some(Rgb { r: p[2], g: p[1], b: p[0] })
    }

    /// Phần của `r` (toạ độ màn hình) nằm trong ảnh: (BGRA, rộng, cao); `None` khi nằm ngoài hẳn.
    pub fn crop(&self, r: PxRect) -> Option<(Vec<u8>, u32, u32)> {
        let (x0, y0) = (i64::from(r.x) - i64::from(self.origin.0), i64::from(r.y) - i64::from(self.origin.1));
        let (x1, y1) = (x0 + i64::from(r.w), y0 + i64::from(r.h));
        let (left, top) = (x0.max(0), y0.max(0));
        let (right, bottom) = (x1.min(i64::from(self.w)), y1.min(i64::from(self.h)));
        if right <= left || bottom <= top {
            return None;
        }
        let (w, h) = ((right - left) as u32, (bottom - top) as u32);
        let mut out = Vec::with_capacity(w as usize * h as usize * 4);
        for y in top as u32..bottom as u32 {
            let start = self.offset(left as u32, y);
            out.extend_from_slice(self.bgra.get(start..start + w as usize * 4)?);
        }
        Some((out, w, h))
    }
}

/// Chụp mọi màn hình; `None` (có log) khi GDI từ chối.
pub fn capture_virtual_screen() -> Option<Frame> {
    unsafe {
        let origin = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let mut frame = None;
        match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bmp) => {
                let old = SelectObject(dc, bmp.into());
                match BitBlt(dc, 0, 0, w, h, Some(screen), origin.0, origin.1, SRCCOPY | CAPTUREBLT) {
                    Ok(()) => {
                        let _ = GdiFlush();
                        let len = w as usize * h as usize * 4;
                        let bgra = std::slice::from_raw_parts(bits as *const u8, len).to_vec();
                        frame = Some(Frame { origin, w: w as u32, h: h as u32, bgra });
                    }
                    Err(e) => log::line(&format!("capture_blit_failed {e}")),
                }
                SelectObject(dc, old);
                let _ = DeleteObject(bmp.into());
            }
            Err(e) => log::line(&format!("capture_bitmap_failed {e}")),
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        let bgra = (0..8u8 * 4).flat_map(|i| [i, 100, 200, 255]).collect();
        Frame { origin: (-4, -2), w: 8, h: 4, bgra }
    }

    #[test]
    fn pixel_uses_screen_coordinates() {
        let f = frame();
        assert_eq!(f.pixel(-4, -2), Some(Rgb { r: 200, g: 100, b: 0 }));
        assert_eq!(f.pixel(-3, -1), Some(Rgb { r: 200, g: 100, b: 9 }));
        assert_eq!(f.pixel(4, 0), None);
        assert_eq!(f.pixel(-5, 0), None);
    }

    #[test]
    fn crop_is_clipped_to_the_frame() {
        let f = frame();
        let (px, w, h) = f.crop(PxRect { x: 2, y: 0, w: 100, h: 100 }).unwrap();
        assert_eq!((w, h, px.len()), (2, 2, 16));
        assert_eq!(px[0], 22);
        assert!(f.crop(PxRect { x: 10, y: 10, w: 8, h: 8 }).is_none());
    }
}

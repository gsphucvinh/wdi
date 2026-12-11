//! Ảnh bìa của bài đang phát (SMTC thumbnail) thành `HICON` vuông, để đi chung đường nạp icon của dashboard.
//! Chặn (WinRT, WIC): chỉ gọi ở luồng phụ.

use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
use windows::Storage::Streams::DataReader;
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};
use windypill_core::log;

/// Cạnh ảnh bìa (px): đủ nét cho ô 56 DIP tới DPI 200%.
const SIDE: u32 = 112;
/// Ảnh bìa lớn hơn mức này thì bỏ (app nhạc gửi ảnh bất thường).
const MAX_BYTES: u64 = 8 * 1024 * 1024;

/// Byte nén (PNG/JPEG…) của ảnh bìa phiên hiện tại.
fn thumbnail_bytes() -> windows::core::Result<Option<Vec<u8>>> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
    let Ok(session) = manager.GetCurrentSession() else { return Ok(None) };
    let props = session.TryGetMediaPropertiesAsync()?.join()?;
    let Ok(reference) = props.Thumbnail() else { return Ok(None) };
    let stream = reference.OpenReadAsync()?.join()?;
    let size = stream.Size()?;
    if size == 0 || size > MAX_BYTES {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream)?;
    let got = reader.LoadAsync(size as u32)?.join()?;
    let mut bytes = vec![0u8; got as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(Some(bytes))
}

/// Giải mã, cắt giữa thành hình vuông, thu về `SIDE`: pixel BGRA hàng trên trước.
pub fn square_pixels(bytes: &[u8]) -> windows::core::Result<Vec<u8>> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = wic.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h)?;
        let side = w.min(h);
        let clip = wic.CreateBitmapClipper()?;
        clip.Initialize(&frame, &WICRect { X: ((w - side) / 2) as i32, Y: ((h - side) / 2) as i32, Width: side as i32, Height: side as i32 })?;
        let scaler = wic.CreateBitmapScaler()?;
        scaler.Initialize(&clip, SIDE, SIDE, WICBitmapInterpolationModeFant)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(&scaler, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u8; (SIDE * SIDE * 4) as usize];
        conv.CopyPixels(std::ptr::null(), SIDE * 4, &mut px)?;
        Ok(px)
    }
}

/// `HICON` từ pixel BGRA `side`×`side` (người gọi `DestroyIcon`).
pub(crate) fn icon_from_pixels(px: &[u8], side: u32) -> Option<HICON> {
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side as i32,
                biHeight: -(side as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let screen = GetDC(None);
        let color = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        ReleaseDC(None, screen);
        let color = color.ok()?;
        std::slice::from_raw_parts_mut(bits as *mut u8, px.len()).copy_from_slice(px);
        // Mặt nạ toàn 0: độ trong suốt lấy từ kênh alpha của ảnh màu.
        let zeros = vec![0u8; (side.div_ceil(16) * 2 * side) as usize];
        let mask = CreateBitmap(side as i32, side as i32, 1, 1, Some(zeros.as_ptr() as *const _));
        let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon.ok()
    }
}

/// Ảnh bìa bài đang phát; `None` khi không có hoặc đọc hỏng.
pub fn icon() -> Option<HICON> {
    let initialised = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let inner = || -> windows::core::Result<Option<HICON>> {
        let Some(bytes) = thumbnail_bytes()? else { return Ok(None) };
        Ok(icon_from_pixels(&square_pixels(&bytes)?, SIDE))
    };
    let out = inner().unwrap_or_else(|e| {
        log::line(&format!("media_art_failed {e}"));
        None
    });
    if initialised {
        unsafe { CoUninitialize() };
    }
    out
}

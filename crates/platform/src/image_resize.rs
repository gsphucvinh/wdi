//! Thu nhỏ ảnh bằng WIC. Luôn ghi file mới cạnh file gốc, không bao giờ ghi đè. Áp hướng xoay EXIF vào điểm ảnh
//! (file mới không mang metadata). Chặn: chỉ gọi ở luồng phụ.

use std::path::{Path, PathBuf};

use windows::core::{w, Interface, Result, HSTRING};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_ContainerFormatPng, GUID_WICPixelFormat24bppBGR,
    GUID_WICPixelFormat32bppBGRA, IWICBitmapFrameDecode, IWICBitmapSource, IWICImagingFactory, WICBitmapCacheOnLoad,
    WICBitmapDitherTypeNone, WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICBitmapTransformFlipHorizontal, WICBitmapTransformFlipVertical, WICBitmapTransformOptions, WICBitmapTransformRotate0,
    WICBitmapTransformRotate180, WICBitmapTransformRotate270, WICBitmapTransformRotate90, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windypill_core::log;
use windypill_core::panel::resize::{fit, Size};

const CF_HDROP: u32 = 15;

/// Đường dẫn các file đang copy trong clipboard (Ctrl+C trong Explorer).
pub fn clipboard_files() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP).is_err() || OpenClipboard(None).is_err() {
            return out;
        }
        if let Ok(handle) = GetClipboardData(CF_HDROP) {
            let drop = HDROP(handle.0);
            let count = DragQueryFileW(drop, u32::MAX, None);
            for i in 0..count.min(500) {
                let mut buf = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
                let n = DragQueryFileW(drop, i, Some(&mut buf)) as usize;
                out.push(String::from_utf16_lossy(&buf[..n]));
            }
        }
        let _ = CloseClipboard();
    }
    out
}

/// Phép xoay / lật ứng với thẻ Orientation của EXIF.
pub(crate) fn transform_of(orientation: u16) -> WICBitmapTransformOptions {
    let both = |a: WICBitmapTransformOptions, b: WICBitmapTransformOptions| WICBitmapTransformOptions(a.0 | b.0);
    match orientation {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => both(WICBitmapTransformRotate90, WICBitmapTransformFlipHorizontal),
        6 => WICBitmapTransformRotate90,
        7 => both(WICBitmapTransformRotate270, WICBitmapTransformFlipHorizontal),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

/// Orientation của ảnh JPEG; thiếu → 1.
pub(crate) unsafe fn orientation(frame: &IWICBitmapFrameDecode) -> u16 {
    let read = || -> Result<u16> {
        let reader = frame.GetMetadataQueryReader()?;
        let mut value = Default::default();
        reader.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut value)?;
        u16::try_from(&value)
    };
    read().unwrap_or(1)
}

/// `ảnh (nho).jpg`, thêm số nếu đã có.
fn target_path(source: &Path, suffix: &str, ext: &str) -> Option<PathBuf> {
    let stem = source.file_stem()?.to_string_lossy().into_owned();
    std::iter::once(format!("{stem} ({suffix}).{ext}"))
        .chain((2..1000).map(|n| format!("{stem} ({suffix} {n}).{ext}")))
        .map(|name| source.with_file_name(name))
        .find(|p| !p.exists())
}

unsafe fn convert(wic: &IWICImagingFactory, source: &Path, size: Size) -> std::result::Result<PathBuf, String> {
    let broken = |e: windows::core::Error| crate::plain_error("không đọc được ảnh", &e);
    let name = HSTRING::from(source.as_os_str());
    let decoder = wic.CreateDecoderFromFilename(&name, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).map_err(broken)?;
    let frame = decoder.GetFrame(0).map_err(broken)?;
    let (mut w, mut h) = (0u32, 0u32);
    frame.GetSize(&mut w, &mut h).map_err(broken)?;
    let (nw, nh) = fit(w, h, size).ok_or("ảnh đã nhỏ hơn cỡ chọn")?;
    let jpeg = source.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    let target = target_path(source, size.suffix, if jpeg { "jpg" } else { "png" }).ok_or("không đặt được tên file")?;
    let write = || -> Result<()> {
        let scaler = wic.CreateBitmapScaler()?;
        scaler.Initialize(&frame, nw, nh, WICBitmapInterpolationModeFant)?;
        // Thu nhỏ trước rồi mới xoay, trên bản đã nằm trong bộ nhớ.
        let mut picture: IWICBitmapSource = wic.CreateBitmapFromSource(&scaler, WICBitmapCacheOnLoad)?.cast()?;
        let turn = transform_of(orientation(&frame));
        if turn != WICBitmapTransformRotate0 {
            let rotator = wic.CreateBitmapFlipRotator()?;
            rotator.Initialize(&picture, turn)?;
            picture = rotator.cast()?;
        }
        let (mut ow, mut oh) = (0u32, 0u32);
        picture.GetSize(&mut ow, &mut oh)?;
        let mut format = if jpeg { GUID_WICPixelFormat24bppBGR } else { GUID_WICPixelFormat32bppBGRA };
        let converter = wic.CreateFormatConverter()?;
        converter.Initialize(&picture, &format, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;

        let stream = wic.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(target.as_os_str()), GENERIC_WRITE.0)?;
        let container = if jpeg { &GUID_ContainerFormatJpeg } else { &GUID_ContainerFormatPng };
        let encoder = wic.CreateEncoder(container, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut out = None;
        let mut options = None;
        encoder.CreateNewFrame(&mut out, &mut options)?;
        let out = out.ok_or_else(windows::core::Error::empty)?;
        out.Initialize(options.as_ref())?;
        out.SetSize(ow, oh)?;
        out.SetPixelFormat(&mut format)?;
        out.WriteSource(&converter, std::ptr::null())?;
        out.Commit()?;
        encoder.Commit()?;
        Ok(())
    };
    match write() {
        Ok(()) => Ok(target),
        Err(e) => {
            // File dở là do chính lần này tạo (tên chưa tồn tại trước đó).
            let _ = std::fs::remove_file(&target);
            Err(crate::plain_error("không ghi được", &e))
        }
    }
}

/// Mỗi file một kết quả, theo thứ tự đưa vào.
pub fn resize(files: &[String], size: Size) -> Vec<std::result::Result<String, String>> {
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let out = {
            let wic: Result<IWICImagingFactory> = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER);
            files
                .iter()
                .map(|f| match &wic {
                    Ok(w) => convert(w, Path::new(f), size).map(|p| p.to_string_lossy().into_owned()),
                    Err(_) => Err("máy không có bộ xử lý ảnh".to_owned()),
                })
                .collect::<Vec<_>>()
        };
        log::line(&format!("resize_images made={} of={}", out.iter().filter(|r| r.is_ok()).count(), out.len()));
        if com {
            CoUninitialize();
        }
        out
    }
}

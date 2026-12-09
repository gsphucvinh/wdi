//! Vào / ra của Chỉnh ảnh: đọc file (WIC) và clipboard, ghi file mới, copy ảnh, hộp chọn file. Dùng trong tiến
//! trình con; tiến trình chính chỉ hỏi cỡ ảnh đang copy.

use std::path::{Path, PathBuf};

use windows::core::{w, Interface, Result, GUID, HSTRING};
use windows::Win32::Foundation::{GlobalFree, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{
    GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatBmp, GUID_ContainerFormatJpeg, GUID_ContainerFormatPng,
    GUID_ContainerFormatTiff, GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGRA, IWICBitmapSource,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapEncoderNoCache, WICBitmapPaletteTypeCustom,
    WICBitmapTransformRotate0, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOLDERID_Pictures, FileOpenDialog, IFileOpenDialog, SHGetKnownFolderPath, FOS_ALLOWMULTISELECT,
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, KF_FLAG_DEFAULT, SIGDN_FILESYSPATH,
};
use windypill_core::image_edit::{copy_name, size_allowed, Picture};

use crate::image_resize::{orientation, transform_of};

const CF_BITMAP: u32 = 2;
const CF_DIB: u32 = 8;

/// Luồng gọi cần COM cho WIC và hộp thoại (gọi lại nhiều lần không sao).
fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

fn factory() -> Result<IWICImagingFactory> {
    com();
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// Đọc một file ảnh, đã áp hướng xoay EXIF.
pub fn load_file(path: &Path) -> std::result::Result<Picture, String> {
    let broken = |e: windows::core::Error| crate::plain_error("Không đọc được ảnh", &e);
    unsafe {
        let wic = factory().map_err(broken)?;
        let name = HSTRING::from(path.as_os_str());
        let decoder = wic.CreateDecoderFromFilename(&name, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).map_err(broken)?;
        let frame = decoder.GetFrame(0).map_err(broken)?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h).map_err(broken)?;
        if !size_allowed(w, h) {
            return Err(format!("Ảnh quá lớn ({w}×{h})."));
        }
        let read = || -> Result<(u32, u32, Vec<u8>)> {
            let mut source: IWICBitmapSource = frame.cast()?;
            let turn = transform_of(orientation(&frame));
            if turn != WICBitmapTransformRotate0 {
                // Xoay trên bản đã nằm trong bộ nhớ (xoay trực tiếp từ bộ giải mã rất chậm).
                let cached = wic.CreateBitmapFromSource(&source, windows::Win32::Graphics::Imaging::WICBitmapCacheOnLoad)?;
                let rotator = wic.CreateBitmapFlipRotator()?;
                rotator.Initialize(&cached, turn)?;
                source = rotator.cast()?;
            }
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(&source, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let (mut w, mut h) = (0u32, 0u32);
            converter.GetSize(&mut w, &mut h)?;
            let mut px = vec![0u8; w as usize * h as usize * 4];
            converter.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            Ok((w, h, px))
        };
        let (w, h, px) = read().map_err(broken)?;
        Picture::new(w, h, px).ok_or_else(|| "Ảnh không hợp lệ".to_owned())
    }
}

/// Mở clipboard (thử vài lần vì app khác có thể đang giữ), làm việc, đóng.
fn with_clipboard<T>(owner: Option<HWND>, work: impl FnOnce() -> Option<T>) -> Option<T> {
    for attempt in 0..5 {
        if unsafe { OpenClipboard(owner) }.is_ok() {
            let out = work();
            let _ = unsafe { CloseClipboard() };
            return out;
        }
        std::thread::sleep(std::time::Duration::from_millis(20 * (attempt + 1)));
    }
    None
}

unsafe fn clipboard_bitmap() -> Option<(HBITMAP, u32, u32)> {
    let handle = HBITMAP(GetClipboardData(CF_BITMAP).ok()?.0);
    let mut info = BITMAP::default();
    let got = GetObjectW(handle.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as *mut _));
    let (w, h) = (info.bmWidth.max(0) as u32, info.bmHeight.unsigned_abs());
    (got != 0 && size_allowed(w, h)).then_some((handle, w, h))
}

/// Cỡ ảnh đang copy (Snip, Print Screen, copy ảnh trên web); `None` khi clipboard không có ảnh.
pub fn clipboard_image_size() -> Option<(u32, u32)> {
    unsafe {
        IsClipboardFormatAvailable(CF_BITMAP).ok()?;
        with_clipboard(None, || clipboard_bitmap().map(|(_, w, h)| (w, h)))
    }
}

pub fn load_clipboard() -> Option<Picture> {
    unsafe {
        IsClipboardFormatAvailable(CF_BITMAP).ok()?;
        with_clipboard(None, || {
            let (bitmap, w, h) = clipboard_bitmap()?;
            let mut px = vec![0u8; w as usize * h as usize * 4];
            let mut info = BITMAPINFO { bmiHeader: header(w, -(h as i32)), ..Default::default() };
            let dc = GetDC(None);
            let lines = GetDIBits(dc, bitmap, 0, h, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            // Kênh alpha của ảnh clipboard thường toàn 0: coi là đặc.
            px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            (lines == h as i32).then(|| Picture::new(w, h, px)).flatten()
        })
    }
}

fn header(w: u32, h: i32) -> BITMAPINFOHEADER {
    BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    }
}

/// Trộn lên nền trắng: nơi không giữ được độ trong suốt (JPEG, BMP, clipboard).
fn on_white(px: &[u8]) -> Vec<u8> {
    px.chunks_exact(4)
        .flat_map(|p| {
            let a = u32::from(p[3]);
            let mix = |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
            [mix(p[0]), mix(p[1]), mix(p[2]), 255]
        })
        .collect()
}

/// Đưa ảnh vào clipboard (CF_DIB). `owner`: cửa sổ đang gọi.
pub fn copy(owner: HWND, picture: &Picture) -> bool {
    let head = header(picture.w, picture.h as i32);
    let head_len = head.biSize as usize;
    let flat = on_white(&picture.px);
    unsafe {
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, head_len + flat.len()) else { return false };
        let target = GlobalLock(memory) as *mut u8;
        if target.is_null() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        std::ptr::copy_nonoverlapping(&head as *const _ as *const u8, target, head_len);
        // DIB xếp từ dưới lên.
        let stride = picture.w as usize * 4;
        for (i, line) in flat.chunks_exact(stride).rev().enumerate() {
            std::ptr::copy_nonoverlapping(line.as_ptr(), target.add(head_len + i * stride), stride);
        }
        let _ = GlobalUnlock(memory);
        let done = with_clipboard(Some(owner), || {
            EmptyClipboard().ok()?;
            SetClipboardData(CF_DIB, Some(HANDLE(memory.0))).ok().map(|_| ())
        })
        .is_some();
        if !done {
            // Hệ thống chỉ giữ vùng nhớ khi SetClipboardData thành công.
            let _ = GlobalFree(Some(memory));
        }
        done
    }
}

/// Đuôi file khi lưu theo đuôi gốc (lạ thì PNG).
fn save_extension(source: &Path) -> &'static str {
    let ext = source.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "jpg",
        "bmp" => "bmp",
        "tif" | "tiff" => "tif",
        _ => "png",
    }
}

/// `Pictures\WindyPill`.
pub fn pictures_folder() -> Option<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const _));
        path.map(|p| p.join("WindyPill"))
    }
}

/// Ghi bản sửa cạnh file gốc `source`; không bao giờ ghi đè.
pub fn save_beside(picture: &Picture, source: &Path) -> std::result::Result<PathBuf, String> {
    let stem = source.file_stem().ok_or("Không đặt được tên file")?.to_string_lossy().into_owned();
    let name = copy_name(&stem, save_extension(source), |n| source.with_file_name(n).exists()).ok_or("Không đặt được tên file")?;
    write(picture, &source.with_file_name(name))
}

/// Ghi ảnh lấy từ clipboard thành PNG trong `folder`; `stem` đã có thì thêm số.
pub fn save_into(picture: &Picture, folder: &Path, stem: &str) -> std::result::Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| {
        windypill_core::log::line(&format!("picture_folder_failed {e}"));
        "Không tạo được thư mục".to_owned()
    })?;
    let target = std::iter::once(format!("{stem}.png"))
        .chain((2..1000).map(|n| format!("{stem} {n}.png")))
        .map(|n| folder.join(n))
        .find(|p| !p.exists())
        .ok_or("Không đặt được tên file")?;
    write(picture, &target)
}

/// `target` phải là file chưa tồn tại; ghi hỏng thì xoá phần dở.
fn write(picture: &Picture, target: &Path) -> std::result::Result<PathBuf, String> {
    let ext = save_extension(target);
    let (container, mut format): (&GUID, GUID) = match ext {
        "jpg" => (&GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR),
        "bmp" => (&GUID_ContainerFormatBmp, GUID_WICPixelFormat24bppBGR),
        "tif" => (&GUID_ContainerFormatTiff, GUID_WICPixelFormat32bppBGRA),
        _ => (&GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA),
    };
    let flat = (format == GUID_WICPixelFormat24bppBGR).then(|| on_white(&picture.px));
    let px = flat.as_deref().unwrap_or(&picture.px);
    let mut encode = || -> Result<()> {
        unsafe {
            let wic = factory()?;
            let bitmap = wic.CreateBitmapFromMemory(picture.w, picture.h, &GUID_WICPixelFormat32bppBGRA, picture.w * 4, px)?;
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(&bitmap, &format, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let stream = wic.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(target.as_os_str()), GENERIC_WRITE.0)?;
            let encoder = wic.CreateEncoder(container, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            let mut options = None;
            encoder.CreateNewFrame(&mut frame, &mut options)?;
            let frame = frame.ok_or_else(windows::core::Error::empty)?;
            frame.Initialize(options.as_ref())?;
            frame.SetSize(picture.w, picture.h)?;
            frame.SetPixelFormat(&mut format)?;
            frame.WriteSource(&converter, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()
        }
    };
    match encode() {
        Ok(()) => Ok(target.to_path_buf()),
        Err(e) => {
            let _ = std::fs::remove_file(target);
            Err(crate::plain_error("Không ghi được file", &e))
        }
    }
}

/// Hộp chọn file ảnh của Windows (chọn nhiều được). Rỗng khi người dùng huỷ.
pub fn pick_images() -> Vec<String> {
    com();
    let run = || -> Result<Vec<String>> {
        unsafe {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
            let filter = [COMDLG_FILTERSPEC { pszName: w!("Ảnh"), pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.tif;*.tiff") }];
            dialog.SetFileTypes(&filter)?;
            dialog.SetTitle(w!("Chọn ảnh để chỉnh"))?;
            dialog.Show(None)?;
            let items = dialog.GetResults()?;
            let mut out = Vec::new();
            for i in 0..items.GetCount()?.min(500) {
                let raw = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                if let Ok(path) = raw.to_string() {
                    out.push(path);
                }
                CoTaskMemFree(Some(raw.0 as *const _));
            }
            Ok(out)
        }
    };
    run().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_pictures_read_back_and_never_overwrite() {
        let dir = std::env::temp_dir().join(format!("windypill-img-{}", std::process::id()));
        let px = vec![10, 20, 30, 255, 40, 50, 60, 255];
        let picture = Picture::new(2, 1, px.clone()).unwrap();
        let first = save_into(&picture, &dir, "a").unwrap();
        assert_eq!(first, dir.join("a.png"));
        assert!(load_file(&first).unwrap().px == px);
        let beside = save_beside(&picture, &first).unwrap();
        assert_eq!(beside, dir.join("a-sua.png"));
        assert_eq!(save_beside(&picture, &first).unwrap(), dir.join("a-sua 2.png"));
        assert_eq!(save_into(&picture, &dir, "a").unwrap(), dir.join("a 2.png"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn transparency_is_flattened_onto_white() {
        assert_eq!(on_white(&[0, 0, 0, 0, 10, 20, 30, 255]), vec![255, 255, 255, 255, 10, 20, 30, 255]);
    }
}

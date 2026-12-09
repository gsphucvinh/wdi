//! Quay màn hình chính thành `.mp4` (H.264, không tiếng): GDI chụp từng khung, Media Foundation mã hoá. Chỉ chạy khi
//! người dùng bấm Quay; một luồng riêng, dừng và đóng file khi bấm Dừng hoặc khi app thoát. Một lúc chỉ một bản quay.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::core::{Result, HSTRING};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, SRCCOPY,
};
use windows::Win32::Media::MediaFoundation::{
    IMFSinkWriter, MFCreateAttributes, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample, MFCreateSinkWriterFromURL,
    MFMediaType_Video, MFShutdown, MFStartup, MFVideoFormat_H264, MFVideoFormat_RGB32, MFSTARTUP_FULL, MF_MT_AVG_BITRATE,
    MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO,
    MF_MT_SUBTYPE, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_VERSION,
};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{
    DrawIconEx, GetCursorInfo, GetIconInfo, GetSystemMetrics, CURSORINFO, CURSOR_SHOWING, DI_NORMAL, ICONINFO, SM_CXSCREEN,
    SM_CYSCREEN,
};
use windypill_core::log;

pub use crate::recorder::Outcome;

pub const FPS: u32 = 20;
/// Quên bấm Dừng thì tự đóng file sau 2 giờ.
const MAX_LENGTH: Duration = Duration::from_secs(2 * 3600);
const FOLDER_NAME: &str = "Quay màn hình WindyPill";
const CLOSE_PANEL_WAIT: Duration = Duration::from_millis(600);

/// Ghi khung BGRA (hàng trên trước) vào file `.mp4`. Gọi trên luồng đã khởi tạo COM.
pub struct Mp4Writer {
    writer: Option<IMFSinkWriter>,
    stream: u32,
    bytes: usize,
    frames: u64,
}

impl Mp4Writer {
    /// `w`, `h` phải chẵn (yêu cầu của H.264).
    pub fn create(path: &Path, w: u32, h: u32) -> Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            // Bộ mã hoá phần cứng trước; máy nào từ chối thì dùng bản phần mềm.
            Self::open(path, w, h, true).or_else(|_| Self::open(path, w, h, false)).inspect_err(|_| {
                let _ = MFShutdown();
            })
        }
    }

    unsafe fn open(path: &Path, w: u32, h: u32, hardware: bool) -> Result<Self> {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1)?;
        let attributes = attributes.ok_or_else(windows::core::Error::empty)?;
        attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, u32::from(hardware))?;
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &attributes)?;
        let pair = |a: u32, b: u32| (u64::from(a) << 32) | u64::from(b);
        let kind = |subtype| -> Result<_> {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            t.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
            t.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?;
            t.SetUINT64(&MF_MT_FRAME_RATE, pair(FPS, 1))?;
            t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
            t.SetUINT32(&MF_MT_INTERLACE_MODE, 2)?; // progressive
            Ok(t)
        };
        let out = kind(MFVideoFormat_H264)?;
        // ~0,1 bit mỗi điểm ảnh mỗi khung: đủ nét cho chữ trên màn hình.
        let bitrate = (u64::from(w) * u64::from(h) * u64::from(FPS) / 10).clamp(1_000_000, 12_000_000) as u32;
        out.SetUINT32(&MF_MT_AVG_BITRATE, bitrate)?;
        let stream = writer.AddStream(&out)?;
        let input = kind(MFVideoFormat_RGB32)?;
        // Bước hàng dương = hàng trên trước.
        input.SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4)?;
        writer.SetInputMediaType(stream, &input, None)?;
        writer.BeginWriting()?;
        Ok(Self { writer: Some(writer), stream, bytes: w as usize * h as usize * 4, frames: 0 })
    }

    /// `bgra`: đúng `w*h*4` byte; `at`: thời điểm của khung tính từ lúc bắt đầu.
    pub fn write(&mut self, bgra: &[u8], at: Duration) -> Result<()> {
        let Some(writer) = &self.writer else { return Ok(()) };
        if bgra.len() != self.bytes {
            return Err(windows::core::Error::empty());
        }
        unsafe {
            let buffer = MFCreateMemoryBuffer(self.bytes as u32)?;
            let mut data = std::ptr::null_mut();
            buffer.Lock(&mut data, None, None)?;
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), data, bgra.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(self.bytes as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            // Đơn vị thời gian của Media Foundation: 100 ns.
            sample.SetSampleTime((at.as_nanos() / 100) as i64)?;
            sample.SetSampleDuration(10_000_000 / i64::from(FPS))?;
            writer.WriteSample(self.stream, &sample)?;
        }
        self.frames += 1;
        Ok(())
    }

    /// Đóng file. File chỉ phát được sau bước này.
    pub fn finish(mut self) -> Result<()> {
        match self.writer.take() {
            Some(w) => {
                let r = unsafe { w.Finalize() };
                drop(w);
                unsafe {
                    let _ = MFShutdown();
                }
                r
            }
            None => Ok(()),
        }
    }
}

impl Drop for Mp4Writer {
    fn drop(&mut self) {
        // Đường lỗi giữa chừng (không qua `finish`): vẫn thả Media Foundation.
        if let Some(w) = self.writer.take() {
            drop(w);
            unsafe {
                let _ = MFShutdown();
            }
        }
    }
}

/// Màn hình chính vào một DIB dùng lại giữa các khung.
struct Grabber {
    screen: HDC,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *const u8,
    w: u32,
    h: u32,
}

impl Grabber {
    fn new() -> Option<Self> {
        unsafe {
            // Bỏ cột / hàng lẻ: H.264 cần cạnh chẵn.
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN) & !1, GetSystemMetrics(SM_CYSCREEN) & !1);
            if w <= 0 || h <= 0 {
                return None;
            }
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
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let mut bits = std::ptr::null_mut();
            match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) => {
                    let old = SelectObject(dc, bitmap.into());
                    Some(Self { screen, dc, bitmap, old, bits: bits as *const u8, w: w as u32, h: h as u32 })
                }
                Err(_) => {
                    let _ = DeleteDC(dc);
                    ReleaseDC(None, screen);
                    None
                }
            }
        }
    }

    /// Khung hiện tại kèm con trỏ chuột. Lỗi khi màn hình bị khoá / đang ở màn UAC.
    fn grab(&mut self) -> Result<&[u8]> {
        unsafe {
            // Không CAPTUREBLT: với DWM cửa sổ trong suốt vẫn có trong ảnh, và cờ đó làm con trỏ thật nhấp nháy.
            BitBlt(self.dc, 0, 0, self.w as i32, self.h as i32, Some(self.screen), 0, 0, SRCCOPY)?;
            self.draw_cursor();
            let _ = GdiFlush();
            Ok(std::slice::from_raw_parts(self.bits, self.w as usize * self.h as usize * 4))
        }
    }

    unsafe fn draw_cursor(&self) {
        let mut cursor = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut cursor).is_err() || cursor.flags.0 & CURSOR_SHOWING.0 == 0 {
            return;
        }
        let mut icon = ICONINFO::default();
        if GetIconInfo(cursor.hCursor.into(), &mut icon).is_err() {
            return;
        }
        let x = cursor.ptScreenPos.x - icon.xHotspot as i32;
        let y = cursor.ptScreenPos.y - icon.yHotspot as i32;
        let _ = DrawIconEx(self.dc, x, y, cursor.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
        // GetIconInfo trả bản sao bitmap, người gọi phải xoá.
        for b in [icon.hbmMask, icon.hbmColor] {
            if !b.is_invalid() {
                let _ = DeleteObject(b.into());
            }
        }
    }
}

impl Drop for Grabber {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
            ReleaseDC(None, self.screen);
        }
    }
}

struct Recording {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Outcome>,
}

static ACTIVE: Mutex<Option<Recording>> = Mutex::new(None);

fn active() -> std::sync::MutexGuard<'static, Option<Recording>> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `Videos\Quay màn hình WindyPill`.
pub fn folder() -> Option<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const _));
        path.map(|p| p.join(FOLDER_NAME))
    }
}

/// Quay tới khi `stop`; `ready` báo đã bắt đầu được hay chưa.
fn record(path: &Path, stop: &AtomicBool, ready: &mpsc::Sender<std::result::Result<(), String>>) -> Outcome {
    let failed = |e: String| {
        let _ = ready.send(Err(e.clone()));
        Outcome { path: None, error: Some(e) }
    };
    let Some(mut grabber) = Grabber::new() else { return failed("Không chụp được màn hình".to_owned()) };
    let mut writer = match Mp4Writer::create(path, grabber.w, grabber.h) {
        Ok(w) => w,
        Err(e) => {
            let _ = std::fs::remove_file(path);
            return failed(crate::plain_error("Máy không mã hoá được video", &e));
        }
    };
    let _ = ready.send(Ok(()));
    // Chờ bảng vừa bấm Quay đóng xong để nó không lọt vào đầu video.
    std::thread::sleep(CLOSE_PANEL_WAIT);

    let start = Instant::now();
    let step = Duration::from_secs(1) / FPS;
    let mut error = None;
    while !stop.load(Ordering::Acquire) && start.elapsed() < MAX_LENGTH {
        let at = start.elapsed();
        // Khoá máy / màn UAC: chụp lỗi thì bỏ khung (video giữ hình cũ), không dừng bản quay.
        if let Ok(frame) = grabber.grab() {
            if let Err(e) = writer.write(frame, at) {
                error = Some(crate::plain_error("Không ghi tiếp được video", &e));
                break;
            }
        }
        std::thread::sleep(step.saturating_sub(start.elapsed() - at));
    }
    let empty = writer.frames == 0;
    match writer.finish() {
        Ok(()) if !empty => Outcome { path: Some(path.to_path_buf()), error },
        _ => {
            let _ = std::fs::remove_file(path);
            Outcome { path: None, error: Some(error.unwrap_or_else(|| "Không quay được khung hình nào".to_owned())) }
        }
    }
}

/// Bắt đầu quay vào `folder()/name`. Đang quay rồi thì không làm gì.
pub fn start(name: &str) -> std::result::Result<(), String> {
    let mut slot = active();
    if slot.is_some() {
        return Ok(());
    }
    let dir = folder().ok_or("Không tìm thấy thư mục Videos")?;
    std::fs::create_dir_all(&dir).map_err(|e| { log::line(&format!("recording_folder_failed {e}")); "Không tạo được thư mục".to_owned() })?;
    let path = crate::recorder::free_path(&dir, name);
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let flag = stop.clone();
    let thread = std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let outcome = record(&path, &flag, &tx);
        if com {
            unsafe { CoUninitialize() };
        }
        outcome
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => {
            *slot = Some(Recording { stop, thread });
            log::line("screen_recording_started");
            Ok(())
        }
        Ok(Err(e)) => Err(e),
        Err(_) => {
            stop.store(true, Ordering::Release);
            Err("Bộ quay màn hình không phản hồi".to_owned())
        }
    }
}

/// Đang có bản quay mà luồng quay đã tự kết thúc (đầy đĩa, quá giờ).
pub fn ended_by_itself() -> bool {
    active().as_ref().is_some_and(|r| r.thread.is_finished())
}

/// Dừng và đóng file; `None` khi không quay gì.
pub fn stop() -> Option<Outcome> {
    // Giữ khoá tới khi file đóng: lần gọi thứ hai (thoát app lúc đang lưu) chờ ở đây.
    let mut slot = active();
    let r = slot.take()?;
    r.stop.store(true, Ordering::Release);
    let outcome = r.thread.join().unwrap_or_else(|_| Outcome { path: None, error: Some("Bộ quay màn hình gặp lỗi".to_owned()) });
    log::line(&format!("screen_recording_stopped saved={} error={}", outcome.path.is_some(), outcome.error.is_some()));
    Some(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chỉ chụp vào RAM, không ghi gì ra đĩa.
    #[test]
    fn grabs_the_primary_screen_at_even_size() {
        let Some(mut g) = Grabber::new() else { return };
        let (w, h) = (g.w, g.h);
        assert_eq!((w % 2, h % 2), (0, 0));
        if let Ok(frame) = g.grab() {
            assert_eq!(frame.len(), (w * h * 4) as usize);
        }
    }
}

//! Ghi âm micro mặc định thành `.m4a` (AAC): WASAPI thu PCM, Media Foundation mã hoá. Chỉ chạy khi người dùng bấm
//! Ghi; một luồng riêng, dừng và đóng file khi bấm Dừng hoặc khi app thoát. Một lúc chỉ một bản ghi.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use windows::core::{Result, HSTRING};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, WAVEFORMATEX,
};
use windows::Win32::Media::MediaFoundation::{
    IMFSinkWriter, MFAudioFormat_AAC, MFAudioFormat_PCM, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample,
    MFCreateSinkWriterFromURL, MFMediaType_Audio, MFShutdown, MFStartup, MFSTARTUP_FULL, MF_MT_AUDIO_AVG_BYTES_PER_SECOND,
    MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_BLOCK_ALIGNMENT, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_VERSION,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windypill_core::log;

const RATE: u32 = 44_100;
/// Mono 16 bit.
const FRAME_BYTES: u32 = 2;
/// AAC 96 kbps.
const AAC_BYTES_PER_SECOND: u32 = 12_000;
/// Quên bấm Dừng thì tự đóng file sau 4 giờ.
const MAX_FRAMES: u64 = RATE as u64 * 4 * 3600;
const FOLDER_NAME: &str = "Ghi âm WindyPill";

/// Ghi PCM 44,1 kHz mono 16 bit vào file `.m4a`. Gọi trên luồng đã khởi tạo COM.
pub struct M4aWriter {
    writer: Option<IMFSinkWriter>,
    stream: u32,
    frames: u64,
}

impl M4aWriter {
    pub fn create(path: &Path) -> Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            Self::open(path).inspect_err(|_| {
                let _ = MFShutdown();
            })
        }
    }

    unsafe fn open(path: &Path) -> Result<Self> {
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, None)?;
        let kind = |subtype, bytes_per_second| -> Result<_> {
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 1)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes_per_second)?;
            Ok(t)
        };
        let stream = writer.AddStream(&kind(MFAudioFormat_AAC, AAC_BYTES_PER_SECOND)?)?;
        let pcm = kind(MFAudioFormat_PCM, RATE * FRAME_BYTES)?;
        pcm.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, FRAME_BYTES)?;
        writer.SetInputMediaType(stream, &pcm, None)?;
        writer.BeginWriting()?;
        Ok(Self { writer: Some(writer), stream, frames: 0 })
    }

    /// `pcm`: số byte chẵn (mỗi mẫu 2 byte).
    pub fn write(&mut self, pcm: &[u8]) -> Result<()> {
        let Some(writer) = &self.writer else { return Ok(()) };
        let frames = pcm.len() as u64 / u64::from(FRAME_BYTES);
        if frames == 0 {
            return Ok(());
        }
        // Đơn vị thời gian của Media Foundation: 100 ns.
        let time = |f: u64| (f * 10_000_000 / u64::from(RATE)) as i64;
        unsafe {
            let buffer = MFCreateMemoryBuffer(pcm.len() as u32)?;
            let mut data = std::ptr::null_mut();
            buffer.Lock(&mut data, None, None)?;
            std::ptr::copy_nonoverlapping(pcm.as_ptr(), data, pcm.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(pcm.len() as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime(time(self.frames))?;
            sample.SetSampleDuration(time(frames))?;
            writer.WriteSample(self.stream, &sample)?;
        }
        self.frames += frames;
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

impl Drop for M4aWriter {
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

/// Kết quả một lần ghi: file đã đóng (nếu có gì để giữ) và lỗi (nếu bị ngắt giữa chừng).
#[derive(Debug)]
pub struct Outcome {
    pub path: Option<PathBuf>,
    pub error: Option<String>,
}

struct Recording {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Outcome>,
}

static ACTIVE: Mutex<Option<Recording>> = Mutex::new(None);

fn active() -> std::sync::MutexGuard<'static, Option<Recording>> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `Documents\Ghi âm WindyPill`.
pub fn folder() -> Option<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(raw.0 as *const _));
        path.map(|p| p.join(FOLDER_NAME))
    }
}

/// Thu từ micro tới khi `stop`; `ready` báo đã mở micro được hay chưa.
fn capture(path: &Path, stop: &AtomicBool, ready: &mpsc::Sender<std::result::Result<(), String>>) -> Outcome {
    let failed = |e: String| {
        let _ = ready.send(Err(e.clone()));
        Outcome { path: None, error: Some(e) }
    };
    let format = WAVEFORMATEX {
        wFormatTag: 1, // WAVE_FORMAT_PCM
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * FRAME_BYTES,
        nBlockAlign: FRAME_BYTES as u16,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    // Mở micro trước, tạo file sau: micro bị chặn thì không để lại file rỗng.
    let opened = (|| -> Result<(IAudioClient, IAudioCaptureClient)> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient = devices.GetDefaultAudioEndpoint(eCapture, eConsole)?.Activate(CLSCTX_ALL, None)?;
            // Windows tự đổi tần số / số kênh của micro về định dạng trên.
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 10_000_000, 0, &format, None)?;
            let capture: IAudioCaptureClient = client.GetService()?;
            Ok((client, capture))
        }
    })();
    let (client, source) = match opened {
        Ok(x) => x,
        Err(e) => return failed(crate::plain_error("Không mở được micro", &e)),
    };
    let mut writer = match M4aWriter::create(path) {
        Ok(w) => w,
        Err(e) => return failed(crate::plain_error("Không tạo được file", &e)),
    };
    if let Err(e) = unsafe { client.Start() } {
        drop(writer);
        let _ = std::fs::remove_file(path);
        return failed(crate::plain_error("Không mở được micro", &e));
    }
    let _ = ready.send(Ok(()));

    let drain = |writer: &mut M4aWriter| -> Result<()> {
        unsafe {
            while source.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                source.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let len = (frames * FRAME_BYTES) as usize;
                let written = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    writer.write(&vec![0u8; len])
                } else {
                    writer.write(std::slice::from_raw_parts(data, len))
                };
                source.ReleaseBuffer(frames)?;
                written?;
            }
        }
        Ok(())
    };
    let mut error = None;
    while !stop.load(Ordering::Acquire) && writer.frames < MAX_FRAMES {
        std::thread::sleep(Duration::from_millis(50));
        if let Err(e) = drain(&mut writer) {
            error = Some(crate::plain_error("Micro bị ngắt", &e));
            break;
        }
    }
    unsafe {
        let _ = client.Stop();
    }
    let _ = drain(&mut writer);
    let empty = writer.frames == 0;
    match writer.finish() {
        Ok(()) if !empty => Outcome { path: Some(path.to_path_buf()), error },
        _ => {
            let _ = std::fs::remove_file(path);
            Outcome { path: None, error: Some(error.unwrap_or_else(|| "Không thu được âm thanh nào".to_owned())) }
        }
    }
}

/// `dir/name`, thêm `-2`, `-3`… nếu đã có (bấm ghi lại trong cùng một giây không ghi đè bản trước).
pub(crate) fn free_path(dir: &Path, name: &str) -> PathBuf {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    std::iter::once(dir.join(name))
        .chain((2..100).map(|n| dir.join(format!("{stem}-{n}.{ext}"))))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(name))
}

/// Bắt đầu ghi vào `folder()/name`. Chờ micro mở xong (vài trăm ms). Đang ghi rồi thì không làm gì.
pub fn start(name: &str) -> std::result::Result<(), String> {
    let mut slot = active();
    if slot.is_some() {
        return Ok(());
    }
    let dir = folder().ok_or("Không tìm thấy thư mục Documents")?;
    std::fs::create_dir_all(&dir).map_err(|e| { log::line(&format!("recording_folder_failed {e}")); "Không tạo được thư mục".to_owned() })?;
    let path = free_path(&dir, name);
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let flag = stop.clone();
    let thread = std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let outcome = capture(&path, &flag, &tx);
        if com {
            unsafe { CoUninitialize() };
        }
        outcome
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => {
            *slot = Some(Recording { stop, thread });
            log::line("recording_started");
            Ok(())
        }
        Ok(Err(e)) => Err(e),
        Err(_) => {
            stop.store(true, Ordering::Release);
            Err("Micro không phản hồi".to_owned())
        }
    }
}

/// Đang có bản ghi mà luồng thu đã tự kết thúc (micro bị rút, quá giờ).
pub fn ended_by_itself() -> bool {
    active().as_ref().is_some_and(|r| r.thread.is_finished())
}

pub fn recording() -> bool {
    active().is_some()
}

/// Dừng và đóng file; `None` khi không ghi gì.
pub fn stop() -> Option<Outcome> {
    // Giữ khoá tới khi file đóng: lần gọi thứ hai (thoát app lúc đang lưu) chờ ở đây.
    let mut slot = active();
    let r = slot.take()?;
    r.stop.store(true, Ordering::Release);
    let outcome = r.thread.join().unwrap_or_else(|_| Outcome { path: None, error: Some("Bộ ghi âm gặp lỗi".to_owned()) });
    log::line(&format!("recording_stopped saved={} error={}", outcome.path.is_some(), outcome.error.is_some()));
    Some(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_recordings_are_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("windypill-free-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(free_path(&dir, "a.m4a"), dir.join("a.m4a"));
        std::fs::write(dir.join("a.m4a"), b"x").unwrap();
        assert_eq!(free_path(&dir, "a.m4a"), dir.join("a-2.m4a"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// App lưu ở luồng phụ; thoát app đúng lúc đó gọi `stop` lần hai và phải chờ tới khi file đã đóng.
    #[test]
    fn a_second_stop_waits_for_the_first_to_finish() {
        let closed = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let (flag, done) = (stop_flag.clone(), closed.clone());
        let thread = std::thread::spawn(move || {
            while !flag.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(5));
            }
            std::thread::sleep(Duration::from_millis(300));
            done.store(true, Ordering::Release);
            Outcome { path: None, error: None }
        });
        *active() = Some(Recording { stop: stop_flag.clone(), thread });
        let first = std::thread::spawn(stop);
        while !stop_flag.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(stop().is_none());
        assert!(closed.load(Ordering::Acquire), "returned while the file was still being written");
        assert!(first.join().unwrap().is_some());
    }
}
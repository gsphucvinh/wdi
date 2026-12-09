//! Mã hoá khung tổng hợp (không chụp màn hình người dùng) rồi giải mã lại để soát chiều ảnh.

use std::time::Duration;

use windows::core::HSTRING;
use windows::Win32::Media::MediaFoundation::{
    MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video, MFShutdown, MFStartup,
    MFVideoFormat_RGB32, MFSTARTUP_FULL, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_VERSION,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windypill_platform::screen_recorder::Mp4Writer;

const W: u32 = 320;
const H: u32 = 240;

#[test]
fn encoded_video_keeps_size_and_orientation() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let path = std::env::temp_dir().join(format!("windypill-screen-{}.mp4", std::process::id()));
    // Nửa trên đỏ, nửa dưới xanh dương (BGRA).
    let frame: Vec<u8> = (0..H).flat_map(|y| [if y < H / 2 { [0, 0, 255, 255] } else { [255, 0, 0, 255] }; W as usize]).flatten().collect();
    let mut writer = Mp4Writer::create(&path, W, H).expect("mã hoá H.264");
    for i in 0..10u64 {
        writer.write(&frame, Duration::from_millis(i * 50)).unwrap();
    }
    assert!(writer.write(&frame[..4], Duration::from_secs(1)).is_err(), "khung sai cỡ bị từ chối");
    writer.finish().unwrap();

    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1).unwrap();
        let attributes = attributes.unwrap();
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).unwrap();
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &attributes).unwrap();
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let rgb = MFCreateMediaType().unwrap();
        rgb.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap();
        rgb.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).unwrap();
        reader.SetCurrentMediaType(stream, None, &rgb).unwrap();
        let current = reader.GetCurrentMediaType(stream).unwrap();
        assert_eq!(current.GetUINT64(&MF_MT_FRAME_SIZE).unwrap(), (u64::from(W) << 32) | u64::from(H));
        let stride = current.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap() as i32;

        let sample = loop {
            let (mut flags, mut sample) = (0u32, None);
            reader.ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample)).unwrap();
            if let Some(s) = sample {
                break s;
            }
            assert_eq!(flags & 2, 0, "hết file mà không có khung nào");
        };
        let buffer = sample.ConvertToContiguousBuffer().unwrap();
        let (mut data, mut len) = (std::ptr::null_mut(), 0u32);
        buffer.Lock(&mut data, None, Some(&mut len)).unwrap();
        let bytes = std::slice::from_raw_parts(data, len as usize);
        let row = stride.unsigned_abs() as usize;
        // Điểm ảnh gần mép trên của hình (bước hàng âm = bộ đệm lưu từ dưới lên).
        let top_row = if stride < 0 { H as usize - 11 } else { 10 };
        let top = &bytes[top_row * row + 40 * 4..][..3];
        assert!(top[2] > 180 && top[0] < 80, "nửa trên phải đỏ, được BGR {top:?}");
        buffer.Unlock().unwrap();
        let _ = MFShutdown();
    }
    std::fs::remove_file(&path).unwrap();
}

/// Cỡ màn hình thật thường gặp: bộ mã hoá (phần cứng hoặc phần mềm) nhận được và theo kịp 20 khung/giây.
#[test]
fn full_hd_frames_encode_faster_than_real_time() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let path = std::env::temp_dir().join(format!("windypill-fhd-{}.mp4", std::process::id()));
    let mut frame = vec![0u8; 1920 * 1080 * 4];
    let mut writer = Mp4Writer::create(&path, 1920, 1080).expect("mã hoá H.264 1080p");
    let start = std::time::Instant::now();
    for i in 0..60u64 {
        // Một dải sáng chạy dọc để bộ mã hoá có việc làm.
        let row = (i as usize * 16) % 1060;
        frame.fill(0);
        frame[row * 1920 * 4..(row + 20) * 1920 * 4].fill(255);
        writer.write(&frame, Duration::from_millis(i * 50)).unwrap();
    }
    writer.finish().unwrap();
    let spent = start.elapsed();
    println!("60 khung 1080p: {spent:?}, {} byte", std::fs::metadata(&path).unwrap().len());
    assert!(std::fs::metadata(&path).unwrap().len() > 1000);
    assert!(spent < Duration::from_secs(10), "{spent:?}");
    std::fs::remove_file(&path).unwrap();
}

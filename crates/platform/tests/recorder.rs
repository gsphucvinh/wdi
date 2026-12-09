//! Mã hoá `.m4a` bằng âm thanh tự tạo. KHÔNG mở micro: test không bao giờ thu âm máy người dùng.

use windows::core::HSTRING;
use windows::Win32::Media::MediaFoundation::{
    MFCreateSourceReaderFromURL, MFShutdown, MFStartup, MFSTARTUP_FULL, MF_PD_DURATION, MF_SOURCE_READER_MEDIASOURCE, MF_VERSION,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windypill_platform::recorder::M4aWriter;

#[test]
fn two_seconds_of_tone_become_a_playable_m4a() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let path = std::env::temp_dir().join(format!("windypill-rec-{}.m4a", std::process::id()));
        let mut w = M4aWriter::create(&path).expect("AAC encoder");
        // 2 giây sóng vuông 441 Hz, chia gói 50 ms như lúc thu thật.
        let packet: Vec<u8> = (0..2205).flat_map(|i: i32| (if (i / 50) % 2 == 0 { 8000i16 } else { -8000 }).to_le_bytes()).collect();
        for _ in 0..40 {
            w.write(&packet).unwrap();
        }
        w.finish().expect("finalize");
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size > 5_000, "{size}");

        MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None).expect("file đọc lại được");
        let duration = reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).unwrap();
        let hundred_ns = u64::try_from(&duration).unwrap();
        drop(reader);
        let _ = MFShutdown();
        let _ = std::fs::remove_file(&path);
        assert!((19_000_000..23_000_000).contains(&hundred_ns), "{hundred_ns}");
        CoUninitialize();
    }
}

//! Chạy thật các API Windows của ảnh bìa, âm lượng từng app và thư mục Tải xuống (chỉ đọc, không đổi gì).

use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windypill_platform::{app_volume, downloads, media_art};

/// BMP 24 bit `w`×`h`: nửa trái đỏ, nửa phải xanh dương.
fn bmp(w: u32, h: u32) -> Vec<u8> {
    let stride = (w * 3).div_ceil(4) * 4;
    let size = 54 + stride * h;
    let mut out = b"BM".to_vec();
    out.extend(size.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(24u16.to_le_bytes());
    out.extend([0u8; 24]);
    for _ in 0..h {
        let mut row = Vec::new();
        for x in 0..w {
            row.extend(if x < w / 2 { [0u8, 0, 255] } else { [255, 0, 0] });
        }
        row.resize(stride as usize, 0);
        out.extend(row);
    }
    out
}

#[test]
fn art_is_cropped_to_a_centred_square() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // Ảnh 300×100: cắt giữa còn cột 100..200, ranh giới màu (cột 150) nằm đúng giữa hình vuông.
        let px = media_art::square_pixels(&bmp(300, 100)).expect("WIC decodes a bitmap");
        assert_eq!(px.len(), 112 * 112 * 4);
        let at = |x: usize, y: usize| &px[(y * 112 + x) * 4..(y * 112 + x) * 4 + 4];
        assert_eq!(at(10, 56), [0, 0, 255, 255], "trái đỏ (BGRA)");
        assert_eq!(at(100, 56), [255, 0, 0, 255], "phải xanh");
        assert!(media_art::square_pixels(b"not an image").is_err());
        CoUninitialize();
    }
}

#[test]
fn app_volume_read_returns_sane_rows() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let apps = app_volume::read();
        println!("app_volume rows={}", apps.len());
        for a in &apps {
            assert!((0.0..=1.0).contains(&a.level));
            assert!(!a.name.is_empty());
        }
        let mut keys: Vec<&str> = apps.iter().map(|a| a.key.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), apps.len(), "mỗi app một dòng");
        CoUninitialize();
    }
}

#[test]
fn downloads_folder_is_found() {
    let (folder, files) = downloads::read();
    println!("downloads found={} files={}", folder.is_some(), files.len());
    assert!(folder.is_some());
}

#[test]
fn claude_report_reads_local_transcripts() {
    // Chỉ in con số, không in nội dung.
    if let Some(r) = windypill_platform::claude_logs::snapshot() {
        println!("claude limits={:?} stats={:?}", r.limits, r.stats);
        assert_eq!((r.hours.len(), r.days.len()), (24, 7));
    }
}

#[test]
fn claude_context_of_this_repository() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
    let c = windypill_platform::claude_logs::context(&repo.to_string_lossy());
    let files: Vec<(&str, u64, usize)> = c.files.iter().map(|f| (f.label.as_str(), f.tokens, f.lines)).collect();
    println!("context files={files:?} agents={} skills={} commands={} mcp={}", c.agents, c.skills, c.commands, c.mcp);
}
/// Gọi được API lịch sử clipboard. Chỉ in loại kết quả và số món, không bao giờ in nội dung.
#[test]
fn clipboard_history_answers_without_exposing_content() {
    use windypill_core::panel::cliphist::{ClipHistory, MAX_ITEMS};
    windypill_core::log::set_sink(|line| println!("log {line}"));
    let kind = std::thread::spawn(windypill_platform::clip_history::read).join().unwrap();
    match kind {
        ClipHistory::Items(v) => {
            assert!(v.len() <= MAX_ITEMS);
            println!("clipboard history: {} mục chữ", v.len());
        }
        ClipHistory::Disabled => println!("clipboard history: đang tắt"),
        ClipHistory::Failed => println!("clipboard history: Windows không cho đọc"),
    }
}

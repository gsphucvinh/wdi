//! Nhạc đang phát qua `GlobalSystemMediaTransportControlsSessionManager` (SMTC): đọc bài + trạng thái và gửi
//! phát/dừng/bài sau/bài trước tới phiên hiện tại. Chặn (WinRT `.join()`): chỉ gọi ở luồng phụ.

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PREV_TRACK,
};
use windypill_core::log;
use windypill_core::module::{MediaCmd, MediaInfo};
use windypill_core::panel::dashboard::icon_key;

fn current() -> windows::core::Result<Option<GlobalSystemMediaTransportControlsSession>> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
    Ok(manager.GetCurrentSession().ok())
}

/// Bài đang phát (hoặc đang dừng giữa chừng) của phiên hiện tại; `None` = không có app nhạc nào.
pub fn read() -> Option<MediaInfo> {
    if let Some(info) = fake() {
        return info;
    }
    let inner = || -> windows::core::Result<Option<MediaInfo>> {
        let Some(session) = current()? else { return Ok(None) };
        let props = session.TryGetMediaPropertiesAsync()?.join()?;
        let title = props.Title()?.to_string();
        let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
        let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
        // Phiên đã đóng hẳn (Closed) hoặc không có tên bài: coi như không có nhạc.
        if status == Status::Closed || (title.is_empty() && artist.is_empty()) {
            return Ok(None);
        }
        // Khoá theo bài: đổi bài thì island nạp ảnh mới.
        let art = props.Thumbnail().is_ok().then(|| icon_key(&format!("media-art\u{1}{title}\u{1}{artist}")));
        Ok(Some(MediaInfo { title, artist, playing: status == Status::Playing, art }))
    };
    match inner() {
        Ok(v) => v,
        Err(e) => {
            log::line(&format!("media_read_failed {e}"));
            None
        }
    }
}

/// Gửi lệnh tới phiên hiện tại; `true` khi app nhạc nhận.
pub fn send(cmd: MediaCmd) -> bool {
    if fake().is_some() {
        return true;
    }
    let inner = || -> windows::core::Result<bool> {
        let Some(session) = current()? else { return Ok(false) };
        match cmd {
            MediaCmd::PlayPause => session.TryTogglePlayPauseAsync()?.join(),
            MediaCmd::Next => session.TrySkipNextAsync()?.join(),
            MediaCmd::Prev => session.TrySkipPreviousAsync()?.join(),
        }
    };
    let ok = match inner() {
        Ok(ok) => ok,
        Err(e) => {
            log::line(&format!("media_send_failed {cmd:?} {e}"));
            false
        }
    };
    // Nhiều app (trình duyệt, vài trình phát) không nhận lệnh bài sau / trước qua phiên SMTC: gửi phím media như
    // phím trên bàn phím, Windows chuyển cho phiên hiện tại.
    if !ok && cmd != MediaCmd::PlayPause {
        log::line(&format!("media_{cmd:?}_smtc_refused: media key fallback"));
        return press_media_key(if cmd == MediaCmd::Next { VK_MEDIA_NEXT_TRACK } else { VK_MEDIA_PREV_TRACK });
    }
    ok
}

/// Nhấn rồi thả một phím media.
fn press_media_key(vk: VIRTUAL_KEY) -> bool {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) == inputs.len() as u32 }
}

/// Thử tay: `WINDYPILL_FAKE_MEDIA=1` giả một bài đang phát (không gọi Windows).
fn fake() -> Option<Option<MediaInfo>> {
    std::env::var("WINDYPILL_FAKE_MEDIA").ok().filter(|v| v == "1").map(|_| {
        Some(MediaInfo { title: "Bài hát thử".to_owned(), artist: "Nghệ sĩ thử".to_owned(), playing: true, art: None })
    })
}

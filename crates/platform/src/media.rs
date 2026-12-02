//! Nhạc đang phát qua `GlobalSystemMediaTransportControlsSessionManager` (SMTC): đọc bài + trạng thái và gửi
//! phát/dừng/bài sau/bài trước tới phiên hiện tại. Chặn (WinRT `.join()`): chỉ gọi ở luồng phụ.

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windypill_core::log;
use windypill_core::module::{MediaCmd, MediaInfo};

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
        Ok(Some(MediaInfo { title, artist, playing: status == Status::Playing }))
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
    match inner() {
        Ok(ok) => ok,
        Err(e) => {
            log::line(&format!("media_send_failed {cmd:?} {e}"));
            false
        }
    }
}

/// Thử tay: `WINDYPILL_FAKE_MEDIA=1` giả một bài đang phát (không gọi Windows).
fn fake() -> Option<Option<MediaInfo>> {
    std::env::var("WINDYPILL_FAKE_MEDIA").ok().filter(|v| v == "1").map(|_| {
        Some(MediaInfo { title: "Bài hát thử".to_owned(), artist: "Nghệ sĩ thử".to_owned(), playing: true })
    })
}

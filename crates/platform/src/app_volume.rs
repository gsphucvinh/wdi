//! Âm lượng từng app trên loa mặc định (`IAudioSessionManager2`). Các phiên cùng một exe gộp làm một dòng.
//! Gọi trên luồng đã khởi tạo COM (luồng giao diện).

use windows::core::{Interface, Result, GUID, PWSTR};
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::{
    eConsole, eRender, AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windypill_core::log;
use windypill_core::panel::volume::{app_display_name, AppVolume, SYSTEM_SOUNDS_KEY};

struct Session {
    key: String,
    volume: ISimpleAudioVolume,
}

fn exe_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn sessions() -> Result<Vec<Session>> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let manager: IAudioSessionManager2 = devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        let mut out = Vec::new();
        for i in 0..list.GetCount()? {
            // Một phiên hỏng (app vừa thoát) không làm mất các phiên còn lại.
            let one = || -> Result<Option<Session>> {
                let control: IAudioSessionControl2 = list.GetSession(i)?.cast()?;
                if control.GetState()? == AudioSessionStateExpired {
                    return Ok(None);
                }
                let key = if control.IsSystemSoundsSession() == S_OK {
                    SYSTEM_SOUNDS_KEY.to_owned()
                } else {
                    match control.GetProcessId().ok().and_then(exe_path) {
                        Some(path) => path.to_lowercase(),
                        None => return Ok(None),
                    }
                };
                Ok(Some(Session { key, volume: control.cast()? }))
            };
            if let Ok(Some(s)) = one() {
                out.push(s);
            }
        }
        Ok(out)
    }
}

/// Mỗi app một dòng (mức của phiên đầu tiên), app hệ thống xếp cuối, còn lại theo tên. Lỗi → rỗng.
pub fn read() -> Vec<AppVolume> {
    let list = match sessions() {
        Ok(l) => l,
        Err(e) => {
            log::line(&format!("app_volume_read_failed {e}"));
            return Vec::new();
        }
    };
    let mut out: Vec<AppVolume> = Vec::new();
    for s in list {
        if out.iter().any(|a| a.key == s.key) {
            continue;
        }
        let level = unsafe { s.volume.GetMasterVolume() };
        let muted = unsafe { s.volume.GetMute() };
        if let (Ok(level), Ok(muted)) = (level, muted) {
            out.push(AppVolume { name: app_display_name(&s.key), key: s.key, level, muted: muted.as_bool() });
        }
    }
    out.sort_by_key(|a| (a.key == SYSTEM_SOUNDS_KEY, a.name.to_lowercase()));
    out
}

/// Làm `f` trên mọi phiên của app `key`.
fn each(key: &str, f: impl Fn(&ISimpleAudioVolume) -> Result<()>) -> Result<()> {
    for s in sessions()?.iter().filter(|s| s.key == key) {
        f(&s.volume)?;
    }
    Ok(())
}

pub fn set_level(key: &str, level: f32) -> Result<()> {
    // Cận hằng: `clamp` không panic; NaN xét trước.
    let level = if level.is_nan() { 0.0 } else { level.clamp(0.0, 1.0) };
    each(key, |v| unsafe { v.SetMasterVolume(level, &GUID::zeroed()) })
}

pub fn set_mute(key: &str, muted: bool) -> Result<()> {
    each(key, |v| unsafe { v.SetMute(muted, &GUID::zeroed()) })
}

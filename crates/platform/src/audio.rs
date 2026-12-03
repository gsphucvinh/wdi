//! Core Audio: mức/tắt tiếng của loa mặc định, danh sách loa ra, đổi loa mặc định (`IPolicyConfig`), và theo dõi
//! thay đổi — chỉ đăng ký khi bảng âm lượng mở (`VolumeWatch`/`DeviceWatch`, Drop huỷ đăng ký).
//!
//! Callback của Core Audio chạy trên luồng của hệ thống: chỉ gọi closure của bên đăng ký (thường là `post_to`),
//! không đụng UI. Lệnh đổi mức/tắt tiếng của chính WindyPill mang `OWN_CONTEXT`, callback bỏ qua chúng (app đã tự
//! cập nhật), nên thanh trượt không giật lùi khi kéo nhanh.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{implement, Result, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eMultimedia, eRender, EDataFlow, ERole, IMMDevice, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, AUDIO_VOLUME_NOTIFICATION_DATA,
    DEVICE_STATE, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};
use windows::Win32::System::Variant::VT_LPWSTR;
use windypill_core::log;
pub use windypill_core::panel::volume::OutputDevice;

/// `guidEventContext` cho lệnh của WindyPill.
const OWN_CONTEXT: GUID = GUID::from_u128(0x5b1c7d2e_9f3a_4c61_8e47_2a9d0f6b3c15);

/// `PKEY_Device_FriendlyName` (functiondiscoverykeys_devpkey.h).
const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };

/// CLSID `PolicyConfigClient` (COM không tài liệu; EarTrumpet/SoundSwitch dùng trên Windows 7–11).
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// `IPolicyConfig` (Windows 7+). Chỉ gọi `SetDefaultEndpoint`; các hàm trước nó chỉ giữ chỗ trong vtable.
#[allow(non_snake_case, dead_code)]
mod policy {
    use windows::core::{interface, IUnknown, IUnknown_Vtbl, HRESULT, PCWSTR};
    use windows::Win32::Media::Audio::ERole;

    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: IUnknown {
        fn GetMixFormat(&self) -> HRESULT;
        fn GetDeviceFormat(&self) -> HRESULT;
        fn ResetDeviceFormat(&self) -> HRESULT;
        fn SetDeviceFormat(&self) -> HRESULT;
        fn GetProcessingPeriod(&self) -> HRESULT;
        fn SetProcessingPeriod(&self) -> HRESULT;
        fn GetShareMode(&self) -> HRESULT;
        fn SetShareMode(&self) -> HRESULT;
        fn GetPropertyValue(&self) -> HRESULT;
        fn SetPropertyValue(&self) -> HRESULT;
        fn SetDefaultEndpoint(&self, device_id: PCWSTR, role: ERole) -> HRESULT;
        fn SetEndpointVisibility(&self) -> HRESULT;
    }

    /// Phương thức do macro sinh ra chỉ thấy trong module này.
    pub fn set_default_endpoint(pc: &IPolicyConfig, device_id: PCWSTR, role: ERole) -> HRESULT {
        unsafe { pc.SetDefaultEndpoint(device_id, role) }
    }
}
use policy::IPolicyConfig;

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn endpoint_volume() -> Result<IAudioEndpointVolume> {
    unsafe {
        let dev = enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
        dev.Activate(CLSCTX_ALL, None)
    }
}

fn read_master(vol: &IAudioEndpointVolume) -> Option<(f32, bool)> {
    unsafe { Some((vol.GetMasterVolumeLevelScalar().ok()?, vol.GetMute().ok()?.as_bool())) }
}

fn write_master(vol: &IAudioEndpointVolume, level: f32) -> Result<()> {
    // Cận hằng: `clamp` không panic; NaN xét trước.
    let level = if level.is_nan() { 0.0 } else { level.clamp(0.0, 1.0) };
    unsafe { vol.SetMasterVolumeLevelScalar(level, &OWN_CONTEXT) }
}

fn write_mute(vol: &IAudioEndpointVolume, m: bool) -> Result<()> {
    unsafe { vol.SetMute(m, &OWN_CONTEXT) }
}

/// Mức âm lượng 0–1 và tắt tiếng của loa mặc định; `None` khi không có loa.
pub fn master() -> Option<(f32, bool)> {
    read_master(&endpoint_volume().ok()?)
}

/// Đặt mức 0..=1 của loa mặc định (giá trị ngoài khoảng/NaN được kẹp).
pub fn set_master(level: f32) -> Result<()> {
    write_master(&endpoint_volume()?, level)
}

pub fn set_mute(m: bool) -> Result<()> {
    write_mute(&endpoint_volume()?, m)
}

fn capture_volume() -> Result<IAudioEndpointVolume> {
    unsafe {
        let dev = enumerator()?.GetDefaultAudioEndpoint(eCapture, eCommunications)?;
        dev.Activate(CLSCTX_ALL, None)
    }
}

/// Micro mặc định đang tắt tiếng không; None khi không có micro.
pub fn mic_muted() -> Option<bool> {
    unsafe { Some(capture_volume().ok()?.GetMute().ok()?.as_bool()) }
}

pub fn set_mic_mute(m: bool) -> Result<()> {
    write_mute(&capture_volume()?, m)
}

fn device_id(d: &IMMDevice) -> Option<String> {
    unsafe {
        let p = d.GetId().ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn friendly_name(d: &IMMDevice) -> Option<String> {
    unsafe {
        let store = d.OpenPropertyStore(STGM_READ).ok()?;
        let mut pv = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME).ok()?;
        let inner = &pv.Anonymous.Anonymous;
        let name = if inner.vt == VT_LPWSTR && !inner.Anonymous.pwszVal.is_null() {
            inner.Anonymous.pwszVal.to_string().ok()
        } else {
            None
        };
        let _ = PropVariantClear(&mut pv);
        name.filter(|n| !n.is_empty())
    }
}

/// Loa ra đang hoạt động (theo thứ tự của Windows), đánh dấu loa mặc định (vai trò Console). Lỗi → rỗng.
pub fn outputs() -> Vec<OutputDevice> {
    devices(eRender)
}

/// Micro đang hoạt động, như `outputs`.
pub fn inputs() -> Vec<OutputDevice> {
    devices(eCapture)
}

fn devices(flow: EDataFlow) -> Vec<OutputDevice> {
    let read = || -> Result<Vec<OutputDevice>> {
        unsafe {
            let en = enumerator()?;
            let default = en.GetDefaultAudioEndpoint(flow, eConsole).ok().and_then(|d| device_id(&d));
            let col = en.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            let mut out = Vec::new();
            for i in 0..col.GetCount()? {
                let Ok(d) = col.Item(i) else { continue };
                let Some(id) = device_id(&d) else { continue };
                let name = friendly_name(&d).unwrap_or_else(|| "Thiết bị âm thanh".to_owned());
                out.push(OutputDevice { is_default: default.as_deref() == Some(id.as_str()), id, name });
            }
            Ok(out)
        }
    };
    read().unwrap_or_else(|e| {
        log::line(&format!("audio_outputs_failed {e}"));
        Vec::new()
    })
}

fn policy_config() -> Result<IPolicyConfig> {
    unsafe { CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) }
}

static POLICY_FAIL_LOGGED: AtomicBool = AtomicBool::new(false);

/// Đổi được loa mặc định không (tạo được `IPolicyConfig`). Lỗi chỉ ghi log lần đầu.
pub fn can_switch_output() -> bool {
    match policy_config() {
        Ok(_) => true,
        Err(e) => {
            if !POLICY_FAIL_LOGGED.swap(true, Ordering::Relaxed) {
                log::line(&format!("audio_policy_config_unavailable {e}"));
            }
            false
        }
    }
}

/// Đặt loa `id` làm mặc định cho cả ba vai trò (Console, Multimedia, Communications), như Settings.
/// Có thể mất vài chục ms (dịch vụ âm thanh): gọi ở luồng phụ.
pub fn set_default_output(id: &str) -> Result<()> {
    let pc = policy_config()?;
    let wide = HSTRING::from(id);
    for role in [eConsole, eMultimedia, eCommunications] {
        policy::set_default_endpoint(&pc, PCWSTR(wide.as_ptr()), role).ok()?;
    }
    Ok(())
}

/// Gọi closure của bên đăng ký từ callback COM: panic không được vượt ra ngoài ranh giới FFI.
fn guarded(f: impl FnOnce()) {
    if crate::worker::guard_callback(f).is_none() {
        log::line("audio_callback_panicked");
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeCallback {
    on_change: Box<dyn Fn(f32, bool) + Send + Sync>,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeCallback_Impl {
    fn OnNotify(&self, p: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if p.is_null() {
            return Ok(());
        }
        let d = unsafe { &*p };
        if d.guidEventContext != OWN_CONTEXT {
            let (level, muted) = (d.fMasterVolume, d.bMuted.as_bool());
            guarded(|| (self.on_change)(level, muted));
        }
        Ok(())
    }
}

/// Đang theo dõi mức/tắt tiếng của loa mặc định (lúc đăng ký). Drop huỷ đăng ký.
pub struct VolumeWatch {
    vol: IAudioEndpointVolume,
    cb: IAudioEndpointVolumeCallback,
}

/// Cùng các lệnh như `master`/`set_master`/`set_mute`, trên endpoint đã giữ (loa mặc định lúc đăng ký): không dựng
/// lại enumerator + GetDefaultAudioEndpoint + Activate mỗi lần (kéo thanh trượt). Loa mặc định đổi → bảng tải lại
/// và đăng ký lại trên loa mới.
impl VolumeWatch {
    pub fn master(&self) -> Option<(f32, bool)> {
        read_master(&self.vol)
    }

    pub fn set_master(&self, level: f32) -> Result<()> {
        write_master(&self.vol, level)
    }

    pub fn set_mute(&self, m: bool) -> Result<()> {
        write_mute(&self.vol, m)
    }
}

impl Drop for VolumeWatch {
    fn drop(&mut self) {
        if let Err(e) = unsafe { self.vol.UnregisterControlChangeNotify(&self.cb) } {
            log::line(&format!("audio_volume_unwatch_failed {e}"));
        }
    }
}

/// `on_change(mức, tắt tiếng)` khi mức/tắt tiếng của loa mặc định đổi do nơi khác (phím âm lượng, flyout,
/// app khác) — không gọi cho lệnh của chính WindyPill. Chạy trên luồng hệ thống.
pub fn watch_master(on_change: Box<dyn Fn(f32, bool) + Send + Sync>) -> Result<VolumeWatch> {
    let vol = endpoint_volume()?;
    let cb: IAudioEndpointVolumeCallback = VolumeCallback { on_change }.into();
    unsafe { vol.RegisterControlChangeNotify(&cb)? };
    Ok(VolumeWatch { vol, cb })
}

#[implement(IMMNotificationClient)]
struct DeviceCallback {
    on_change: Box<dyn Fn() + Send + Sync>,
}

impl IMMNotificationClient_Impl for DeviceCallback_Impl {
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> Result<()> {
        guarded(|| (self.on_change)());
        Ok(())
    }
    // Thêm/bỏ thiết bị luôn kèm đổi trạng thái (đã báo ở trên).
    fn OnDeviceAdded(&self, _id: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _id: &PCWSTR) -> Result<()> {
        // Một lần mỗi lần đổi (Windows báo riêng từng vai trò).
        if flow == eRender && role == eConsole {
            guarded(|| (self.on_change)());
        }
        Ok(())
    }
    // Đổi tên, định dạng…: rất ồn, không cần.
    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// Đang theo dõi thiết bị âm thanh (cắm/rút, đổi loa mặc định). Drop huỷ đăng ký.
pub struct DeviceWatch {
    en: IMMDeviceEnumerator,
    cb: IMMNotificationClient,
}

impl Drop for DeviceWatch {
    fn drop(&mut self) {
        if let Err(e) = unsafe { self.en.UnregisterEndpointNotificationCallback(&self.cb) } {
            log::line(&format!("audio_device_unwatch_failed {e}"));
        }
    }
}

/// `on_change()` khi một thiết bị âm thanh đổi trạng thái hoặc loa mặc định đổi. Chạy trên luồng hệ thống.
pub fn watch_devices(on_change: Box<dyn Fn() + Send + Sync>) -> Result<DeviceWatch> {
    let en = enumerator()?;
    let cb: IMMNotificationClient = DeviceCallback { on_change }.into();
    unsafe { en.RegisterEndpointNotificationCallback(&cb)? };
    Ok(DeviceWatch { en, cb })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    /// Chỉ đọc (không đổi mức/loa của máy): API chạy được, kết quả nhất quán.
    #[test]
    fn read_only_queries_are_consistent() {
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let outs = outputs();
        assert!(outs.iter().filter(|o| o.is_default).count() <= 1, "{outs:?}");
        assert!(outs.iter().all(|o| !o.id.is_empty() && !o.name.is_empty()));
        if let Some((level, _)) = master() {
            assert!((0.0..=1.0).contains(&level));
            assert!(outs.iter().any(|o| o.is_default), "a default speaker exists but is not listed: {outs:?}");
        }
        // Tạo được IPolicyConfig (không gọi SetDefaultEndpoint).
        eprintln!("outputs={} default={:?} can_switch={}", outs.len(), master(), can_switch_output());
        // Đăng ký rồi huỷ (Drop) không lỗi khi có loa.
        if master().is_some() {
            let w = watch_master(Box::new(|_, _| {})).expect("watch_master");
            // Endpoint giữ trong watch đọc cùng giá trị (chỉ đọc).
            assert_eq!(w.master().map(|m| m.1), master().map(|m| m.1));
            drop(w);
        }
        let d = watch_devices(Box::new(|| {})).expect("watch_devices");
        drop(d);
        if com {
            unsafe { CoUninitialize() };
        }
    }
}

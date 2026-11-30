pub mod app_icon;
pub mod appbar;
pub mod crash;
pub mod hotkey;
pub mod keyhook;
pub mod state_store;
pub mod sysstatus;
pub mod taskbar;
pub mod tray_host;

pub use app_icon::AppIcons;
pub use appbar::{decode_appbar_notify, AppBar, AppBarNotify};
pub use crash::{install_crash_restore, restore_taskbar_for_session_end, restore_taskbar_now};
pub use state_store::RegistryStateStore;
pub use hotkey::{register_hotkey, unregister_hotkey, HotkeyError};
pub use keyhook::ChordHook;
pub use taskbar::{watch_taskbar_shows, TaskbarShowWatch, Win32TaskbarOps, Win32TaskbarOpsAsync};
pub use tray_host::{explorer_tray_hwnd, TrayEntry, TrayHost};

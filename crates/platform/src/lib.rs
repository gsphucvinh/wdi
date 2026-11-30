pub mod appbar;
pub mod crash;
pub mod hotkey;
pub mod taskbar;
pub mod tray_host;

pub use appbar::{decode_appbar_notify, AppBar, AppBarNotify};
pub use crash::install_crash_restore;
pub use hotkey::{register_hotkey, unregister_hotkey, HotkeyError, TOGGLE_HOTKEY};
pub use taskbar::{watch_taskbar_shows, TaskbarShowWatch, Win32TaskbarOps};
pub use tray_host::{explorer_tray_hwnd, TrayHost};

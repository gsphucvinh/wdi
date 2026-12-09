pub mod app_icon;
pub mod awake;
pub mod audio;
pub mod appbar;
pub mod bluetooth;
pub mod brightness;
pub mod screenshot;
pub mod confirm;
pub mod context_menu;
mod custom_menu;
pub mod notifications;
pub mod editor;
pub mod ocr;
pub mod overlay;
pub mod screen_capture;
pub mod crash;
pub mod hotkey;
pub mod image_io;
pub mod image_resize;
pub mod keyhook;
pub mod downloads;
pub mod app_volume;
pub mod bookmarks_file;
pub mod claude_logs;
pub mod clip_history;
pub mod media;
pub mod media_art;
pub mod net;
pub mod plain_text;
pub mod recorder;
pub mod screen_recorder;
pub mod power;
pub mod radios;
pub mod search_sources;
pub mod secret;
pub mod session;
pub mod settings;
pub mod state_store;
pub mod sysstatus;
pub mod taskbar;
pub mod toast;
pub mod tray_host;
pub mod usage_file;
pub mod windows_watch;
pub mod wlan;
pub mod worker;

pub use app_icon::AppIcons;
pub use appbar::{decode_appbar_notify, AppBar, AppBarNotify};
pub use context_menu::{open_task_manager, owner_pid, show_island_menu, watch_tray_menu, TrayMenuWatch};
pub use crash::{install_crash_restore, restore_taskbar_for_session_end, restore_taskbar_now};
pub use settings::{load_appearance, save_appearance};
pub use settings::{load_board, save_board};
pub use settings::{load_footer, load_modules, load_prefs, save_footer, save_modules, save_prefs};
pub use context_menu::{show_app_menu, show_board_menu, show_power_menu, show_tile_menu, show_group_menu, AppMenuCmd};
pub use hotkey::{register_dashboard_hotkey, unregister_dashboard_hotkey, AUTOHIDE_HOTKEY_ID, TOOLS_HOTKEY_ID, DASHBOARD_HOTKEY_ID, HIDE_HOTKEY_ID, OCR_HOTKEY_ID, PICK_HOTKEY_ID, RULER_HOTKEY_ID, WAKE_HOTKEY_ID};
pub use session::{open_start, run_power, switch_language, PowerCmd};
pub use state_store::RegistryStateStore;
pub use keyhook::ChordHook;
pub use taskbar::{watch_taskbar_shows, watch_toast_shows, TaskbarShowWatch, Win32TaskbarOps, Win32TaskbarOpsAsync};
pub use tray_host::{explorer_tray_hwnd, TrayEntry, TrayHost};
pub use worker::{discard_posted, post_to, run_in_background, take_posted, WorkerPanicked, WM_WORKER};

/// Chữ lỗi cho người dùng; mã của Windows chỉ vào log.
pub fn plain_error(text: &str, e: &windows::core::Error) -> String {
    windypill_core::log::line(&format!("error {:#010x} {text}", e.code().0));
    text.to_owned()
}

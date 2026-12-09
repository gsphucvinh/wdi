//! Khung module của dashboard (Giai đoạn 1b): id, mức hiển thị và thứ tự ô, ô lõi của trang Điều khiển nhanh,
//! lệnh cho tìm kiếm và kết quả tìm kiếm đa năng. Thuần logic, không phụ thuộc crate `windows`; đọc/ghi registry
//! do tầng platform làm qua `ModuleLayout::from_store` / `to_store`.

mod core_modules;
mod groups;
mod registry;
pub mod search;

pub(crate) use core_modules::{CLAUDE_SVG, RECORDER_SVG, SCREENREC_SVG, SHUTDOWN_SVG, STOPWATCH_SVG, MEDIADL_SVG};
pub use core_modules::{
    commands, fold, is_running, rank, tile, title, ClipState, Cmd, CommandSpec, MediaCmd, MediaInfo, SnapshotFill, SysSnapshot, TextCase, TileSpec,
    cancel_clears_plan, countdown_text, pending_shutdown, shutdown_minutes, TimerInfo, TIMER_SVG, TIMER_DEFAULT_MIN, Brightness, SUN_SVG,
};
pub use groups::{BoardDrop, BoardItem, BoardKey, GroupCmd, ToolBoard, ToolGroup, GROUP_NAME_MAX};
pub use registry::{
    ModuleId, ModuleLayout, ModuleLevel, TileCmd, BATTERY, BLUETOOTH, AWAKE, CLOCK, CORE, MEDIA, MIC, TEXTFX, TIMER, VOLUME, WIFI, AUDIO_IN, AUDIO_OUT, BRIGHTNESS, SCREENSHOT, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL,
};

//! Khung module của dashboard (Giai đoạn 1b): id, mức hiển thị và thứ tự ô, ô lõi của trang Điều khiển nhanh,
//! lệnh cho tìm kiếm và kết quả tìm kiếm đa năng. Thuần logic, không phụ thuộc crate `windows`; đọc/ghi registry
//! do tầng platform làm qua `ModuleLayout::from_store` / `to_store`.

mod core_modules;
mod registry;
pub mod search;

pub use core_modules::{
    commands, fold, rank, tile, title, ClipState, Cmd, CommandSpec, PinInfo, MediaCmd, MediaInfo, SnapshotFill, SysSnapshot, TileSpec,
    countdown_text, TimerInfo, TIMER_SVG, TIMER_DEFAULT_MIN,
};
pub use registry::{
    ModuleId, ModuleLayout, ModuleLevel, TileCmd, BATTERY, BLUETOOTH, AWAKE, CLOCK, CORE, MEDIA, MIC, PIN, PLAIN, TIMER, VOLUME, WIFI,
};

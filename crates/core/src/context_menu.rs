//! Menu chuột phải của island: mục, nhãn, trạng thái (mờ/tick) và mã lệnh. Thuần, không phụ thuộc Win32;
//! platform (`context_menu.rs`) dựng menu thật từ danh sách này.

/// Lệnh của menu. Mã lệnh Win32 = `id()` (khác 0: `TrackPopupMenuEx` trả 0 khi không chọn gì).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuCmd {
    TaskManager,
    QuickCustomize,
    /// Mở dashboard ở màn App chạy nền (chỉ khi footer tắt: footer đã có nút ⌃).
    Tray,
    AutoHide,
    Settings,
    HideIsland,
    Quit,
}

impl MenuCmd {
    pub const ALL: [MenuCmd; 7] = [
        MenuCmd::TaskManager,
        MenuCmd::QuickCustomize,
        MenuCmd::Tray,
        MenuCmd::Settings,
        MenuCmd::HideIsland,
        MenuCmd::AutoHide,
        MenuCmd::Quit,
    ];

    pub fn id(self) -> u32 {
        match self {
            MenuCmd::TaskManager => 1,
            MenuCmd::QuickCustomize => 2,
            MenuCmd::AutoHide => 3,
            MenuCmd::Settings => 4,
            MenuCmd::HideIsland => 5,
            MenuCmd::Quit => 6,
            MenuCmd::Tray => 7,
        }
    }

    pub fn from_id(id: u32) -> Option<MenuCmd> {
        MenuCmd::ALL.into_iter().find(|c| c.id() == id)
    }

    /// Nhãn hiện trên menu (`\t` tách phần phím tắt căn phải).
    pub fn label(self) -> &'static str {
        match self {
            MenuCmd::TaskManager => "Mở Task Manager",
            MenuCmd::QuickCustomize => "Tuỳ chỉnh nhanh…",
            MenuCmd::Tray => "App chạy nền",
            MenuCmd::AutoHide => "Tự động ẩn\tWin + `",
            MenuCmd::Settings => "Cài đặt WindyPill (sắp có)",
            MenuCmd::HideIsland => "Ẩn\tAlt + `",
            MenuCmd::Quit => "Thoát và trả taskbar",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    Item { cmd: MenuCmd, enabled: bool, checked: bool },
    Separator,
}

/// Trạng thái app mà menu cần.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuState {
    pub auto_hide: bool,
    /// Bảng Tuỳ chỉnh đã có chưa (O6); chưa thì mục mờ.
    pub quick_customize: bool,
    /// Footer của dashboard đang bật (tắt thì menu có thêm App chạy nền).
    pub footer: bool,
}

/// Sáu mục theo spec (bảy khi footer tắt: thêm App chạy nền), nhóm bằng đường kẻ:
/// Task Manager | Tuỳ chỉnh, [App chạy nền], Cài đặt | Ẩn, Tự động ẩn | Thoát.
pub fn island_menu(s: MenuState) -> Vec<MenuEntry> {
    let item = |cmd, enabled, checked| MenuEntry::Item { cmd, enabled, checked };
    let mut m = vec![
        item(MenuCmd::TaskManager, true, false),
        MenuEntry::Separator,
        item(MenuCmd::QuickCustomize, s.quick_customize, false),
    ];
    if !s.footer {
        m.push(item(MenuCmd::Tray, true, false));
    }
    m.extend([
        item(MenuCmd::Settings, false, false),
        MenuEntry::Separator,
        item(MenuCmd::HideIsland, true, false),
        item(MenuCmd::AutoHide, true, s.auto_hide),
        MenuEntry::Separator,
        item(MenuCmd::Quit, true, false),
    ]);
    m
}

//! Phím tắt công cụ Win+Shift+T (Trích chữ), Win+Shift+C (Lấy màu) và Win+Shift+M (Thước đo) trên low-level
//! keyboard hook: Windows giữ các tổ hợp này nên `RegisterHotKey` từ chối.

const VK_C: u32 = 0x43;
const VK_M: u32 = 0x4D;
const VK_T: u32 = 0x54;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Ocr,
    PickColor,
    Ruler,
}

/// Phím sửa đang giữ lúc sự kiện tới.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mods {
    pub win: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKeyAction {
    Pass,
    Swallow,
    /// Nuốt sự kiện và mở công cụ.
    Fire(Tool),
}

/// Nhớ phím chữ nào đã bị nuốt lúc nhấn, để nuốt luôn tự lặp và lần nhả.
#[derive(Debug, Default)]
pub struct ToolKeys {
    ocr_held: bool,
    pick_held: bool,
    ruler_held: bool,
}

impl ToolKeys {
    pub fn feed(&mut self, vk: u32, up: bool, injected: bool, mods: Mods) -> ToolKeyAction {
        let (tool, held) = match vk {
            VK_T => (Tool::Ocr, &mut self.ocr_held),
            VK_C => (Tool::PickColor, &mut self.pick_held),
            VK_M => (Tool::Ruler, &mut self.ruler_held),
            _ => return ToolKeyAction::Pass,
        };
        if injected {
            return ToolKeyAction::Pass;
        }
        if up {
            return if std::mem::take(held) { ToolKeyAction::Swallow } else { ToolKeyAction::Pass };
        }
        if !(mods.win && mods.shift && !mods.ctrl && !mods.alt) {
            // Cũng xoá dấu còn sót khi lần nhả không tới hook (Win+L…), để chữ gõ sau đó đi thẳng.
            *held = false;
            return ToolKeyAction::Pass;
        }
        if std::mem::replace(held, true) {
            ToolKeyAction::Swallow
        } else {
            ToolKeyAction::Fire(tool)
        }
    }
}

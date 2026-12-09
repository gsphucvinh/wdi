//! Máy trạng thái tự ẩn (thuần, không timer thật): khi nào island thu về vạch (`PillState::Line`) và khi nào
//! hiện lại. Island giữ hai timer một lần theo lệnh `Cmd` (2 s thu, 300 ms hiện lại) và báo lại khi hết giờ.
//!
//! - Luật ẩn áp dụng khi tự ẩn bật **hoặc** đang có app toàn màn hình.
//! - Idle → vạch: luật ẩn áp dụng, không tương tác liên tục 2 s (timer đặt lại mỗi lần tương tác kết thúc).
//! - Vạch → idle: chuột ở trên vạch liên tục 300 ms.
//! - Toàn màn hình bật: vào vạch ngay (kể cả tự ẩn tắt, kể cả đang tương tác). Hết toàn màn hình hoặc tắt tự
//!   ẩn mà luật ẩn không còn áp dụng: về idle ngay.
//! - Island bị ẩn hẳn (` + Space): mọi timer tắt, island về idle; hiện lại thì đếm 2 s như thường.

/// Tương tác đang diễn ra (bất kỳ cái nào cũng chặn/đặt lại timer 2 s).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Activity {
    /// Chuột đang ở trên island.
    pub pointer: bool,
    /// Viên thuốc đang mở rộng hoặc mở bảng (chỉ idle mới được thu).
    pub open: bool,
    /// Ô nhập đang có focus.
    pub text_focus: bool,
    /// Đang kéo thanh trượt.
    pub dragging: bool,
    /// Menu chuột phải đang mở.
    pub menu_open: bool,
    /// Đang ghi âm: chỉ báo trên pill phải luôn thấy được (toàn màn hình vẫn thu như thường).
    pub recording: bool,
}

impl Activity {
    pub fn busy(&self) -> bool {
        self.pointer || self.open || self.text_focus || self.dragging || self.menu_open || self.recording
    }
}

/// Lệnh cho island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Đặt timer một lần 2 s (`COLLAPSE_MS`); hết giờ gọi `collapse_elapsed`.
    ArmCollapse,
    CancelCollapse,
    /// Đặt timer một lần 300 ms (`REVEAL_MS`); hết giờ gọi `reveal_elapsed`.
    ArmReveal,
    CancelReveal,
    /// Thu về vạch bằng hiệu ứng (từ bảng: đóng bảng).
    EnterLine,
    /// Từ vạch về idle bằng hiệu ứng.
    LeaveLine,
}

pub const COLLAPSE_MS: u32 = 2000;
pub const REVEAL_MS: u32 = 300;

#[derive(Clone, Debug)]
pub struct AutoHide {
    auto_hide: bool,
    fullscreen: bool,
    visible: bool,
    line: bool,
    busy: bool,
    on_line: bool,
    collapse_armed: bool,
    reveal_armed: bool,
}

impl AutoHide {
    /// Island mới tạo: chưa hiện (`set_visible(true)` khi hiện), ở idle, không tương tác.
    pub fn new(auto_hide: bool) -> Self {
        AutoHide {
            auto_hide,
            fullscreen: false,
            visible: false,
            line: false,
            busy: false,
            on_line: false,
            collapse_armed: false,
            reveal_armed: false,
        }
    }

    pub fn auto_hide(&self) -> bool {
        self.auto_hide
    }

    pub fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Luật ẩn đang áp dụng (tự ẩn bật hoặc toàn màn hình).
    pub fn hiding(&self) -> bool {
        self.auto_hide || self.fullscreen
    }

    pub fn is_line(&self) -> bool {
        self.line
    }

    pub fn collapse_armed(&self) -> bool {
        self.collapse_armed
    }

    pub fn reveal_armed(&self) -> bool {
        self.reveal_armed
    }

    pub fn set_auto_hide(&mut self, on: bool) -> Vec<Cmd> {
        let mut out = Vec::new();
        self.auto_hide = on;
        if self.line && !self.hiding() {
            self.leave(&mut out);
        }
        self.settle(&mut out);
        out
    }

    pub fn set_fullscreen(&mut self, on: bool) -> Vec<Cmd> {
        let mut out = Vec::new();
        self.fullscreen = on;
        if on && self.visible && !self.line {
            self.line = true;
            out.push(Cmd::EnterLine);
        } else if !on && self.line && !self.hiding() {
            self.leave(&mut out);
        }
        self.settle(&mut out);
        out
    }

    /// Island hiện/ẩn hẳn. Ẩn: island tự về idle (không hiệu ứng), timer tắt.
    pub fn set_visible(&mut self, on: bool) -> Vec<Cmd> {
        let mut out = Vec::new();
        self.visible = on;
        if !on {
            self.line = false;
            self.on_line = false;
        }
        self.settle(&mut out);
        out
    }

    /// Trạng thái hiện tại của island: đang ở vạch (`line`, kể cả khi island tự rời/vào vạch ngoài máy này),
    /// chuột có đang trên vạch không, tương tác. Gọi sau mỗi lần island đổi trạng thái hay nhận chuột/phím.
    pub fn observe(&mut self, line: bool, on_line: bool, a: Activity) -> Vec<Cmd> {
        let mut out = Vec::new();
        self.line = line;
        self.on_line = line && on_line;
        self.busy = a.busy();
        self.settle(&mut out);
        out
    }

    /// Phím đánh thức (Ctrl+Alt+Space): đang ở vạch do tự ẩn (không phải toàn màn hình) thì hiện lại idle; sau đó
    /// timer 2 s thu lại như thường nếu không tương tác.
    pub fn wake(&mut self) -> Vec<Cmd> {
        let mut out = Vec::new();
        if self.visible && self.line && !self.fullscreen {
            self.leave(&mut out);
        }
        self.settle(&mut out);
        out
    }

    /// Timer 2 s hết giờ.
    pub fn collapse_elapsed(&mut self) -> Vec<Cmd> {
        let mut out = Vec::new();
        let was_armed = std::mem::replace(&mut self.collapse_armed, false);
        if was_armed && self.visible && self.hiding() && !self.line && !self.busy {
            self.line = true;
            out.push(Cmd::EnterLine);
        }
        self.settle(&mut out);
        out
    }

    /// Timer 300 ms hết giờ.
    pub fn reveal_elapsed(&mut self) -> Vec<Cmd> {
        let mut out = Vec::new();
        let was_armed = std::mem::replace(&mut self.reveal_armed, false);
        if was_armed && self.visible && self.line && self.on_line {
            self.leave(&mut out);
        }
        self.settle(&mut out);
        out
    }

    fn leave(&mut self, out: &mut Vec<Cmd>) {
        self.line = false;
        self.on_line = false;
        out.push(Cmd::LeaveLine);
    }

    /// Đặt/huỷ timer cho khớp trạng thái: timer 2 s chạy khi được phép thu mà chưa thu; timer 300 ms chạy khi
    /// chuột đang trên vạch. Timer đang chạy không bị đặt lại (chỉ huỷ khi điều kiện hết).
    fn settle(&mut self, out: &mut Vec<Cmd>) {
        let collapse = self.visible && self.hiding() && !self.line && !self.busy;
        if collapse != self.collapse_armed {
            self.collapse_armed = collapse;
            out.push(if collapse { Cmd::ArmCollapse } else { Cmd::CancelCollapse });
        }
        let reveal = self.visible && self.line && self.on_line;
        if reveal != self.reveal_armed {
            self.reveal_armed = reveal;
            out.push(if reveal { Cmd::ArmReveal } else { Cmd::CancelReveal });
        }
    }
}

//! Bắt phím cho ô nhập của island (mật khẩu Wi-Fi) khi bộ gõ tiếng Việt (EVKey, UniKey…) đang bật.
//!
//! Bộ gõ chặn phím vật lý trong hook bàn phím cấp thấp rồi gửi lại (SendInput) Backspace + ký tự Unicode
//! (`VK_PACKET`). Ô mật khẩu chỉ nhận ASCII nên Backspace xoá chữ cũ mà ký tự có dấu bị bỏ: "aa" thành rỗng.
//! Khi ô có focus, hook của WindyPill (cài lại để đứng đầu chuỗi hook) dịch phím vật lý sang ký tự và đưa thẳng vào
//! ô, nuốt phím đó: bộ gõ không thấy nên không biến đổi. Dự phòng khi một hook khác vẫn đứng trước: cặp
//! "Backspace tiêm + ký tự không phải ASCII tiêm" bị bỏ cả hai (không xoá chữ), và xin cài lại hook.
//! Phím sửa (Backspace, Delete, mũi tên, Home/End, Enter, Esc) cũng đi đường post như ký tự: một hàng có thứ tự.
//! Logic thuần ở đây; hook thật ở `windypill_platform::keyhook`.

/// `VK_BACK`.
pub const VK_BACK: u32 = 0x08;
/// `VK_PACKET`: ký tự Unicode gửi bằng `KEYEVENTF_UNICODE`.
pub const VK_PACKET: u32 = 0xE7;

/// Một sự kiện phím của hook cấp thấp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub vk: u32,
    pub up: bool,
    /// `LLKHF_INJECTED`.
    pub injected: bool,
    /// Ctrl hoặc Alt đang giữ (phím tắt: không dịch).
    pub ctrl_or_alt: bool,
    /// Phím vật lý nhấn xuống: ký tự `ToUnicodeEx` cho (layout và Shift/Caps hiện tại). `VK_PACKET`: ký tự gửi kèm.
    pub ch: Option<char>,
}

/// Phím sửa của ô nhập: khi đang bắt, chúng cũng đi qua đường post (cùng hàng với ký tự đã bắt), vì message post
/// được lấy trước input — đi hai đường thì "x, Backspace, y" gõ nhanh có thể thành "y, Backspace".
/// Backspace, Enter, Esc, End, Home, Left, Right, Delete, và (dashboard 1b) Tab, Up, Down: ô tìm đổi hàng chọn /
/// công cụ web bằng chúng, nên cũng không được đảo thứ tự với chữ vừa gõ. Ctrl+Enter là phím tắt (`ctrl_or_alt`):
/// đi đường thường, island nhận `WM_KEYDOWN` thật và đọc Ctrl lúc xử lý.
pub const EDIT_KEYS: [u32; 11] = [VK_BACK, 0x0D, 0x1B, 0x23, 0x24, 0x25, 0x27, 0x2E, 0x09, 0x26, 0x28];

/// Thứ đưa thẳng vào ô nhập (lớp hệ thống post cho cửa sổ island, theo đúng thứ tự).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deliver {
    /// Ký tự (thành `WM_CHAR`).
    Char(char),
    /// Phím sửa `EDIT_KEYS` (thành `WM_KEYDOWN`).
    Key(u32),
}

/// Quyết định cho một sự kiện: nuốt (không chuyển cho hook sau / ứng dụng), những gì đưa vào ô (trước sự kiện nếu
/// sự kiện đi tiếp), và có cần cài lại hook (để đứng đầu chuỗi) không.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub swallow: bool,
    pub deliver: Vec<Deliver>,
    pub rehook: bool,
}

impl Verdict {
    fn pass(deliver: Vec<Deliver>) -> Self {
        Self { swallow: false, deliver, rehook: false }
    }
    fn swallow(deliver: Vec<Deliver>) -> Self {
        Self { swallow: true, deliver, rehook: false }
    }
}

#[derive(Debug, Default)]
pub struct TextCapture {
    active: bool,
    /// Phím vật lý đã nuốt lúc nhấn (nuốt luôn lúc nhả).
    held: Vec<u32>,
    /// Backspace tiêm đang giữ lại: chờ xem có phải đợt viết lại của bộ gõ không.
    pending_backspace: u32,
    /// Số lần nhả `VK_BACK` / `VK_PACKET` tiêm cần nuốt (cặp với lần nhấn đã nuốt).
    swallow_back_up: u32,
    swallow_packet_up: u32,
    /// Đang trong một đợt viết lại của hook đứng trước: bỏ mọi `VK_PACKET` tiêm tới khi có phím thật.
    rewriting: bool,
}

impl TextCapture {
    /// Bật khi ô nhập của island có focus, tắt khi mất; mỗi lần đổi bắt đầu lại từ đầu. Trả các Backspace tiêm còn
    /// giữ lại (không bị mất): lớp hệ thống đưa cho cửa sổ cũ.
    pub fn set_active(&mut self, on: bool) -> Vec<Deliver> {
        let held = self.flush();
        *self = Self { active: on, ..Self::default() };
        held
    }

    pub fn active(&self) -> bool {
        self.active
    }

    pub fn feed(&mut self, e: KeyEvent) -> Verdict {
        if !self.active {
            return Verdict::pass(Vec::new());
        }
        if e.injected {
            self.injected(e)
        } else {
            self.physical(e)
        }
    }

    fn flush(&mut self) -> Vec<Deliver> {
        let n = std::mem::take(&mut self.pending_backspace);
        vec![Deliver::Key(VK_BACK); n as usize]
    }

    fn physical(&mut self, e: KeyEvent) -> Verdict {
        if e.up {
            if let Some(i) = self.held.iter().position(|&v| v == e.vk) {
                self.held.swap_remove(i);
                return Verdict::swallow(Vec::new());
            }
            return Verdict::pass(Vec::new());
        }
        self.rewriting = false;
        let mut deliver = self.flush();
        let item = match e.ch {
            _ if e.ctrl_or_alt => None,
            _ if EDIT_KEYS.contains(&e.vk) => Some(Deliver::Key(e.vk)),
            Some(c) if !c.is_control() => Some(Deliver::Char(c)),
            _ => None,
        };
        let Some(item) = item else { return Verdict::pass(deliver) };
        if !self.held.contains(&e.vk) {
            self.held.push(e.vk);
        }
        deliver.push(item);
        Verdict::swallow(deliver)
    }

    fn injected(&mut self, e: KeyEvent) -> Verdict {
        match (e.vk, e.up) {
            (VK_BACK, false) => {
                self.pending_backspace += 1;
                self.swallow_back_up += 1;
                Verdict::swallow(Vec::new())
            }
            (VK_BACK, true) if self.swallow_back_up > 0 => {
                self.swallow_back_up -= 1;
                Verdict::swallow(Vec::new())
            }
            (VK_PACKET, false) => {
                let rewrite = self.pending_backspace > 0 && e.ch.is_some_and(|c| !matches!(c, ' '..='~'));
                if rewrite || self.rewriting {
                    let rehook = !self.rewriting;
                    self.pending_backspace = 0;
                    self.rewriting = true;
                    self.swallow_packet_up += 1;
                    return Verdict { swallow: true, deliver: Vec::new(), rehook };
                }
                Verdict::pass(self.flush())
            }
            (VK_PACKET, true) if self.swallow_packet_up > 0 => {
                self.swallow_packet_up -= 1;
                Verdict::swallow(Vec::new())
            }
            _ => Verdict::pass(self.flush()),
        }
    }
}

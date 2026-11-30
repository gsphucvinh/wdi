//! Phím tắt dạng "giữ phím dẫn + bấm Space" (mặc định ` + Space) trên low-level keyboard hook.
//!
//! Phím dẫn bị giữ lại lúc nhấn. Nếu Space tới khi nó còn giữ → bắn phím tắt, nuốt cả cặp.
//! Nếu không → phát lại phím dẫn (và phím vừa tới) bằng `SendInput` để gõ vẫn ra ký tự đúng thứ tự.
//! Sự kiện do `SendInput` tạo (cờ injected) luôn được cho qua.

/// Scan code của phím ` (bên trái phím 1), giống nhau trên mọi bố cục bàn phím.
pub const LEAD_SCAN: u32 = 0x29;
pub const VK_SPACE: u32 = 0x20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub vk: u32,
    pub scan: u32,
    pub extended: bool,
    pub up: bool,
}

/// Một sự kiện từ hook.
#[derive(Clone, Copy, Debug)]
pub struct KeyInput {
    pub key: Key,
    pub injected: bool,
    /// Đang giữ Shift, Ctrl, Alt hoặc Win.
    pub modifiers: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ChordAction {
    Pass,
    Swallow,
    /// Nuốt sự kiện và bật/tắt island.
    Fire,
    /// Nuốt sự kiện rồi phát lại các phím này theo thứ tự.
    Replay(Vec<Key>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Idle,
    /// Phím dẫn đang giữ, đã nuốt lúc nhấn.
    Armed(Key),
    /// Đã bắn; nuốt phần còn lại của cặp phím.
    Chorded { space_held: bool },
    /// Đã nhả phím dẫn, Space vẫn giữ: nuốt lần nhả Space.
    SpaceTail,
}

#[derive(Debug)]
pub struct ChordMachine {
    state: State,
    enabled: bool,
}

impl Default for ChordMachine {
    fn default() -> Self {
        Self { state: State::Idle, enabled: true }
    }
}

fn is_lead(k: &Key) -> bool {
    k.scan == LEAD_SCAN && !k.extended
}

fn is_space(k: &Key) -> bool {
    k.vk == VK_SPACE
}

impl ChordMachine {
    /// Tắt khi có app toàn màn hình (game dùng ` mở console): mọi phím đi thẳng.
    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
    }

    pub fn feed(&mut self, input: KeyInput) -> ChordAction {
        let k = input.key;
        if input.injected {
            return ChordAction::Pass;
        }
        match self.state {
            State::Idle => {
                if self.enabled && is_lead(&k) && !k.up && !input.modifiers {
                    self.state = State::Armed(k);
                    ChordAction::Swallow
                } else {
                    ChordAction::Pass
                }
            }
            State::Armed(lead) => {
                if is_lead(&k) {
                    if k.up {
                        self.state = State::Idle;
                        ChordAction::Replay(vec![lead, k])
                    } else {
                        // Tự lặp phím khi giữ.
                        ChordAction::Swallow
                    }
                } else if is_space(&k) && !k.up {
                    self.state = State::Chorded { space_held: true };
                    ChordAction::Fire
                } else if k.up {
                    // Nhả một phím đã nhấn từ trước.
                    ChordAction::Pass
                } else {
                    // Gõ nhanh "`a": phím dẫn chưa nhả đã sang phím khác. Lần nhả phím dẫn đi qua sau.
                    self.state = State::Idle;
                    ChordAction::Replay(vec![lead, k])
                }
            }
            State::Chorded { space_held } => {
                if is_space(&k) {
                    if k.up {
                        self.state = State::Chorded { space_held: false };
                        ChordAction::Swallow
                    } else if space_held {
                        ChordAction::Swallow
                    } else {
                        self.state = State::Chorded { space_held: true };
                        ChordAction::Fire
                    }
                } else if is_lead(&k) {
                    if k.up {
                        self.state = if space_held { State::SpaceTail } else { State::Idle };
                    }
                    ChordAction::Swallow
                } else {
                    ChordAction::Pass
                }
            }
            State::SpaceTail => {
                if is_space(&k) {
                    if k.up {
                        self.state = State::Idle;
                    }
                    ChordAction::Swallow
                } else {
                    // Sang phím khác: coi như cặp đã xong, xử lý lại như Idle.
                    self.state = State::Idle;
                    self.feed(input)
                }
            }
        }
    }
}

//! Giao thức `Shell_NotifyIcon` (gói WM_COPYDATA gửi tới `Shell_TrayWnd`),
//! trạng thái danh sách icon và cách chuyển click về app khay.
//!
//! Bố cục gói (little-endian, handle luôn 32-bit), 964 byte:
//! ```text
//! 0   u32 signature (0x34753423)      4   u32 message (NIM_*)
//! 8   u32 cbSize                      12  u32 hWnd
//! 16  u32 uID                         20  u32 uFlags
//! 24  u32 uCallbackMessage            28  u32 hIcon
//! 32  [u16;128] szTip                 288 u32 dwState
//! 292 u32 dwStateMask                 296 [u16;256] szInfo
//! 808 u32 uTimeoutOrVersion           812 [u16;64] szInfoTitle
//! 940 u32 dwInfoFlags                 944 [u8;16] guidItem
//! 960 u32 hBalloonIcon
//! ```

pub const SH_TRAY_DATA: usize = 1;
pub const TRAY_SIGNATURE: u32 = 0x3475_3423;
pub const NIF_MESSAGE: u32 = 0x01;
pub const NIF_ICON: u32 = 0x02;
pub const NIF_TIP: u32 = 0x04;
pub const NIF_INFO: u32 = 0x10;
pub const NIF_GUID: u32 = 0x20;
pub const NOTIFYICON_VERSION_4: u32 = 4;

const OFF_SIGNATURE: usize = 0;
const OFF_MESSAGE: usize = 4;
const OFF_CBSIZE: usize = 8;
const OFF_HWND: usize = 12;
const OFF_UID: usize = 16;
const OFF_FLAGS: usize = 20;
const OFF_CALLBACK: usize = 24;
const OFF_ICON: usize = 28;
const OFF_TIP: usize = 32;
const LEN_TIP: usize = 128;
const OFF_INFO: usize = 296;
const LEN_INFO: usize = 256;
const OFF_VERSION: usize = 808;
const OFF_INFO_TITLE: usize = 812;
const LEN_INFO_TITLE: usize = 64;
const OFF_GUID: usize = 944;
const TOTAL_LEN: usize = 964;
const MIN_LEN: usize = 32;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum TrayMessage {
    Add,
    Modify,
    Delete,
    SetFocus,
    SetVersion,
}

impl TrayMessage {
    fn from_u32(v: u32) -> Option<Self> {
        Some(match v {
            0 => Self::Add,
            1 => Self::Modify,
            2 => Self::Delete,
            3 => Self::SetFocus,
            4 => Self::SetVersion,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrayIconData {
    pub owner_hwnd: u32,
    pub uid: u32,
    pub flags: u32,
    pub callback_message: u32,
    pub icon: u32,
    pub tip: Option<String>,
    pub version: u32,
    pub guid: Option<[u8; 16]>,
    pub info_title: Option<String>,
    pub info_text: Option<String>,
}

fn read_u32(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Chuỗi UTF-16 cắt ở ký tự 0; vắng nếu nằm ngoài payload.
fn read_wstr(b: &[u8], off: usize, chars: usize) -> Option<String> {
    let raw = b.get(off..off + chars * 2)?;
    let units: Vec<u16> = raw
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

pub fn parse_tray_copydata(dw_data: usize, bytes: &[u8]) -> Option<(TrayMessage, TrayIconData)> {
    if dw_data != SH_TRAY_DATA || bytes.len() < MIN_LEN {
        return None;
    }
    if read_u32(bytes, OFF_SIGNATURE)? != TRAY_SIGNATURE {
        return None;
    }
    let msg = TrayMessage::from_u32(read_u32(bytes, OFF_MESSAGE)?)?;
    let flags = read_u32(bytes, OFF_FLAGS)?;
    let has = |f: u32| flags & f != 0;
    let data = TrayIconData {
        owner_hwnd: read_u32(bytes, OFF_HWND)?,
        uid: read_u32(bytes, OFF_UID)?,
        flags,
        callback_message: read_u32(bytes, OFF_CALLBACK)?,
        icon: read_u32(bytes, OFF_ICON)?,
        tip: if has(NIF_TIP) { read_wstr(bytes, OFF_TIP, LEN_TIP) } else { None },
        version: if msg == TrayMessage::SetVersion { read_u32(bytes, OFF_VERSION).unwrap_or(0) } else { 0 },
        guid: if has(NIF_GUID) {
            bytes.get(OFF_GUID..OFF_GUID + 16).map(|g| g.try_into().unwrap())
        } else {
            None
        },
        info_title: if has(NIF_INFO) { read_wstr(bytes, OFF_INFO_TITLE, LEN_INFO_TITLE) } else { None },
        info_text: if has(NIF_INFO) { read_wstr(bytes, OFF_INFO, LEN_INFO) } else { None },
    };
    Some((msg, data))
}

/// Id ổn định của một icon khay trong suốt đời nó (từ Add tới Delete/bị bỏ); không bao giờ là 0
/// và không dùng lại. Island nhận `(id, ảnh)` và click trả về id, nên vị trí không thể lệch.
pub type TrayIconId = u64;

#[derive(Debug, Clone, PartialEq)]
pub struct TrayIcon {
    pub id: TrayIconId,
    /// Tăng mỗi gói có `NIF_ICON` (ảnh mới, kể cả cùng giá trị handle). Khoá cache bitmap là `(id, generation)`.
    pub generation: u32,
    pub data: TrayIconData,
}

#[derive(Default)]
pub struct TrayState {
    pub icons: Vec<TrayIcon>,
    next_id: TrayIconId,
}

impl TrayState {
    pub fn get(&self, id: TrayIconId) -> Option<&TrayIcon> {
        self.icons.iter().find(|i| i.id == id)
    }

    /// Bỏ icon có cửa sổ chủ không còn (`alive(owner_hwnd)` sai). Trả `true` nếu có icon bị bỏ.
    pub fn retain_alive(&mut self, mut alive: impl FnMut(u32) -> bool) -> bool {
        let before = self.icons.len();
        self.icons.retain(|i| alive(i.data.owner_hwnd));
        self.icons.len() != before
    }

    /// Khoá nhận dạng: `guid` nếu có, ngược lại `(owner_hwnd, uid)`.
    fn find(&self, d: &TrayIconData) -> Option<usize> {
        match d.guid {
            Some(g) => self.icons.iter().position(|i| i.data.guid == Some(g)),
            None => self
                .icons
                .iter()
                .position(|i| i.data.owner_hwnd == d.owner_hwnd && i.data.uid == d.uid),
        }
    }

    /// Trả `true` nếu danh sách icon đổi.
    pub fn apply(&mut self, msg: TrayMessage, data: TrayIconData) -> bool {
        // Gói không có chủ (hWnd = 0, không GUID) không nhận dạng được icon nào.
        if data.owner_hwnd == 0 && data.guid.is_none() {
            return false;
        }
        match msg {
            TrayMessage::Add | TrayMessage::Modify => match self.find(&data) {
                Some(i) => {
                    let icon = &mut self.icons[i];
                    if data.flags & NIF_ICON != 0 {
                        icon.generation = icon.generation.wrapping_add(1);
                    }
                    let cur = &mut icon.data;
                    let before = cur.clone();
                    cur.owner_hwnd = data.owner_hwnd;
                    cur.uid = data.uid;
                    cur.flags |= data.flags;
                    if data.flags & NIF_MESSAGE != 0 {
                        cur.callback_message = data.callback_message;
                    }
                    if data.flags & NIF_ICON != 0 {
                        cur.icon = data.icon;
                    }
                    if data.flags & NIF_TIP != 0 {
                        cur.tip = data.tip;
                    }
                    if data.flags & NIF_INFO != 0 {
                        cur.info_title = data.info_title;
                        cur.info_text = data.info_text;
                    }
                    if data.guid.is_some() {
                        cur.guid = data.guid;
                    }
                    // Gói NIF_ICON luôn là ảnh mới (bản sao HICON mới), kể cả cùng giá trị handle.
                    *cur != before || data.flags & NIF_ICON != 0
                }
                // NIM_MODIFY cho icon chưa biết mà có icon: app đã đăng ký với Explorer
                // trước khi WindyPill chạy, sau TaskbarCreated chỉ gửi Modify → coi như Add.
                None if msg == TrayMessage::Add || data.flags & NIF_ICON != 0 => {
                    self.next_id += 1;
                    self.icons.push(TrayIcon { id: self.next_id, generation: 0, data });
                    true
                }
                None => false,
            },
            TrayMessage::Delete => match self.find(&data) {
                Some(i) => {
                    self.icons.remove(i);
                    true
                }
                None => false,
            },
            TrayMessage::SetVersion => match self.find(&data) {
                Some(i) if self.icons[i].data.version != data.version => {
                    self.icons[i].data.version = data.version;
                    true
                }
                _ => false,
            },
            TrayMessage::SetFocus => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

const WM_CONTEXTMENU: u32 = 0x007B;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const NIN_SELECT: u32 = 0x0400;

/// Chuỗi callback message gửi về app khay cho một lần bấm.
pub fn click_sequence(version: u32, button: MouseButton) -> Vec<u32> {
    let v4 = version >= NOTIFYICON_VERSION_4;
    match (button, v4) {
        (MouseButton::Left, true) => vec![WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT],
        (MouseButton::Right, true) => vec![WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU],
        (MouseButton::Left, false) => vec![WM_LBUTTONDOWN, WM_LBUTTONUP],
        (MouseButton::Right, false) => vec![WM_RBUTTONDOWN, WM_RBUTTONUP],
    }
}

/// (wParam, lParam) cho callback message. v4: toạ độ màn hình trong wParam,
/// uid trong HIWORD của lParam. Cũ: wParam = uid, lParam = message.
pub fn callback_params(version: u32, uid: u32, msg: u32, x: i16, y: i16) -> (usize, isize) {
    if version >= NOTIFYICON_VERSION_4 {
        let w = (x as u16 as usize) | ((y as u16 as usize) << 16);
        let l = ((msg & 0xFFFF) | ((uid & 0xFFFF) << 16)) as isize;
        (w, l)
    } else {
        (uid as usize, msg as isize)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum CopyDataRoute {
    /// Gói khay (dwData = 1): WindyPill giữ, không chuyển cho Explorer. Explorer nhận gói khay sẽ
    /// xếp lại khay, hiện và đẩy taskbar của nó lên trên cửa sổ khay của WindyPill, làm NIM_ADD
    /// kế tiếp của app đi lạc sang Explorer. Khi WindyPill thoát, phát TaskbarCreated để app
    /// đăng ký lại với Explorer.
    ParseOnly,
    /// Mọi gói khác (AppBar, …) chuyển nguyên cho Explorer.
    ForwardOnly,
}

pub fn route_copydata(dw_data: usize) -> CopyDataRoute {
    if dw_data == SH_TRAY_DATA { CopyDataRoute::ParseOnly } else { CopyDataRoute::ForwardOnly }
}

const WM_COMMAND: u32 = 0x0111;
const WM_USER: u32 = 0x0400;

/// Message (ngoài WM_COPYDATA, xử lý riêng) mà cửa sổ khay của WindyPill chuyển cho `Shell_TrayWnd`
/// của Explorer: chúng nhắm vào Explorer qua `FindWindow`, ví dụ `WM_COMMAND` 407 (Show desktop),
/// 415/416, 401 và message riêng `WM_USER+…`, `WM_APP+…`, message đăng ký.
/// Không chuyển: message chuẩn dưới `WM_USER` (tạo/huỷ, vị trí, timer, và các broadcast hệ thống mà
/// Explorer tự nhận) và `TaskbarCreated` (chính WindyPill phát).
pub fn forward_to_explorer(msg: u32, taskbar_created: u32) -> bool {
    match msg {
        WM_COMMAND => true,
        m if m == taskbar_created => false,
        m => (WM_USER..=0xFFFF).contains(&m),
    }
}

/// Bản sao HICON do khay giữ, theo id icon. `H` là handle của nền tảng (core không biết HICON).
/// `sync` chạy ngay sau mỗi `TrayState::apply` (lúc handle gốc trong gói còn sống) và sau khi bỏ icon chết.
pub struct IconCopies<H> {
    copies: std::collections::HashMap<TrayIconId, (u32, Option<H>)>,
}

impl<H> Default for IconCopies<H> {
    fn default() -> Self {
        Self { copies: std::collections::HashMap::new() }
    }
}

impl<H: Copy> IconCopies<H> {
    /// Chép icon mới hoặc có generation mới (`copy(handle gốc)`), huỷ bản cũ/bản của icon đã mất.
    pub fn sync(&mut self, state: &TrayState, mut copy: impl FnMut(u32) -> Option<H>, mut destroy: impl FnMut(H)) {
        self.copies.retain(|id, (_, h)| {
            let keep = state.get(*id).is_some();
            if !keep {
                if let Some(h) = h.take() {
                    destroy(h);
                }
            }
            keep
        });
        for icon in &state.icons {
            if let Some((g, _)) = self.copies.get(&icon.id) {
                if *g == icon.generation {
                    continue;
                }
            }
            let new = if icon.data.icon != 0 { copy(icon.data.icon) } else { None };
            if let Some((_, Some(old))) = self.copies.insert(icon.id, (icon.generation, new)) {
                destroy(old);
            }
        }
    }

    pub fn get(&self, id: TrayIconId) -> Option<H> {
        self.copies.get(&id).and_then(|(_, h)| *h)
    }

    pub fn clear(&mut self, mut destroy: impl FnMut(H)) {
        for (_, (_, h)) in self.copies.drain() {
            if let Some(h) = h {
                destroy(h);
            }
        }
    }
}

/// Dựng gói 964 byte cho test và log.
#[doc(hidden)]
pub fn fixture_bytes(msg: u32, data: &TrayIconData) -> Vec<u8> {
    let mut b = vec![0u8; TOTAL_LEN];
    let put = |b: &mut [u8], off: usize, v: u32| b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    let put_str = |b: &mut [u8], off: usize, chars: usize, s: &Option<String>| {
        if let Some(s) = s {
            for (i, u) in s.encode_utf16().take(chars - 1).enumerate() {
                b[off + i * 2..off + i * 2 + 2].copy_from_slice(&u.to_le_bytes());
            }
        }
    };
    put(&mut b, OFF_SIGNATURE, TRAY_SIGNATURE);
    put(&mut b, OFF_MESSAGE, msg);
    put(&mut b, OFF_CBSIZE, (TOTAL_LEN - 8) as u32);
    put(&mut b, OFF_HWND, data.owner_hwnd);
    put(&mut b, OFF_UID, data.uid);
    put(&mut b, OFF_FLAGS, data.flags);
    put(&mut b, OFF_CALLBACK, data.callback_message);
    put(&mut b, OFF_ICON, data.icon);
    put_str(&mut b, OFF_TIP, LEN_TIP, &data.tip);
    put_str(&mut b, OFF_INFO, LEN_INFO, &data.info_text);
    put(&mut b, OFF_VERSION, data.version);
    put_str(&mut b, OFF_INFO_TITLE, LEN_INFO_TITLE, &data.info_title);
    if let Some(g) = data.guid {
        b[OFF_GUID..OFF_GUID + 16].copy_from_slice(&g);
    }
    b
}

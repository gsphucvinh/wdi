//! Bảng Bluetooth: nút gạt radio, danh sách thiết bị đã ghép đôi (bấm một thiết bị mở dải nút ngay dưới nó: Kết nối /
//! Ngắt kết nối tai nghe, Quên thiết bị, Cài đặt Bluetooth), hàng Settings. Ghép đôi thiết bị mới làm trong Settings
//! của Windows (Ruling C2: bảng không còn "Thêm thiết bị").
//! Trạng thái đến từ lớp hệ thống qua `posted` (hoặc các hàm `set_*` khi dựng bảng); model đổi thao tác thành
//! lệnh `Bt*`. Một thao tác nối/ngắt/quên tại một thời điểm. Lỗi thao tác đếm ngược 3 s rồi tự tắt (`notice`).

use std::any::Any;

use super::notice::Notice;
use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::glyphs::{bt_device_svg, settings_svg};

/// Nút gạt radio trong tiêu đề.
pub const RADIO: WidgetId = WidgetId(1);
pub const SETTINGS: WidgetId = WidgetId(3);
/// Dải nút dưới thiết bị đang mở: "Kết nối", "Ngắt kết nối", "Quên thiết bị", "Cài đặt Bluetooth".
pub const CONNECT: WidgetId = WidgetId(10);
pub const DISCONNECT: WidgetId = WidgetId(11);
pub const FORGET: WidgetId = WidgetId(12);
pub const OPEN_SETTINGS: WidgetId = WidgetId(13);
/// Thiết bị đã ghép đôi thứ `i` là `WidgetId(PAIRED_BASE + i)`; bấm hàng mở dải nút của nó.
pub const PAIRED_BASE: u32 = 100;
pub const SETTINGS_URI: &str = "ms-settings:bluetooth";

/// Kết quả gửi về bảng Bluetooth (`post_to`/`run_in_background`), payload theo từng tag:
/// `TAG_RADIO`: `Option<bool>` (None = không có adapter).
pub const TAG_RADIO: u32 = 0x0D01;
/// `TAG_PAIRED`: `Vec<BtDevice>`.
pub const TAG_PAIRED: u32 = 0x0D02;
/// `TAG_OP`: `(String, bool)` kết quả nối / ngắt / quên (thao tác đang chạy cho biết là việc nào).
pub const TAG_OP: u32 = 0x0D07;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BtKind {
    Audio,
    Input,
    Phone,
    Other,
}

/// Loại thiết bị theo major class trong class of device (bit 8..=12).
pub fn kind_from_cod(cod: u32) -> BtKind {
    match (cod >> 8) & 0x1F {
        0x04 => BtKind::Audio,
        0x05 => BtKind::Input,
        0x02 => BtKind::Phone,
        _ => BtKind::Other,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BtDevice {
    pub id: String,
    pub name: String,
    pub kind: BtKind,
    pub connected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Connect,
    Disconnect,
    Forget,
}

impl Op {
    fn busy_text(self) -> &'static str {
        match self {
            Op::Connect => "Đang kết nối…",
            Op::Disconnect => "Đang ngắt kết nối…",
            Op::Forget => "Đang quên thiết bị…",
        }
    }

    fn error_text(self) -> &'static str {
        match self {
            Op::Connect => "Không kết nối được",
            Op::Disconnect => "Không ngắt kết nối được",
            Op::Forget => "Không quên được thiết bị",
        }
    }
}

/// Thao tác đang chạy ở luồng phụ (một lúc một thao tác).
struct Busy {
    id: String,
    op: Op,
}

pub struct BluetoothModel {
    can_connect_audio: bool,
    /// `None` = chưa đọc; `Some(None)` = không có adapter; `Some(Some(on))`.
    radio: Option<Option<bool>>,
    /// `None` = chưa đọc danh sách.
    paired: Option<Vec<BtDevice>>,
    busy: Option<Busy>,
    /// Id thiết bị có dải nút đang mở (một hàng một lúc).
    expanded: Option<String>,
    /// Lỗi thao tác dưới thiết bị (khoá = id), đếm ngược rồi tự tắt; trong lúc đếm, dải của thiết bị đó ẩn.
    error: Option<Notice<String>>,
    /// Thiết bị vừa bấm "Quên thiết bị" lần một.
    forget_asked: Option<String>,
}

impl BluetoothModel {
    /// `can_connect_audio`: lớp hệ thống nối/ngắt được tai nghe (Ruling spike BT 2); `false` → "Kết nối" / "Ngắt kết
    /// nối" mở Settings.
    pub fn new(can_connect_audio: bool) -> Self {
        Self { can_connect_audio, radio: None, paired: None, busy: None, expanded: None, error: None, forget_asked: None }
    }

    pub fn set_radio(&mut self, on: Option<bool>) {
        self.radio = Some(on);
        if on == Some(true) {
            return;
        }
        // `busy` giữ tới `op_done`: việc nối/ngắt/quên ở luồng phụ vẫn đang chạy.
        self.expanded = None;
        self.error = None;
    }

    pub fn set_paired(&mut self, v: Vec<BtDevice>) {
        // Thiết bị biến mất (đã quên): bỏ dải nút / lỗi của nó.
        if self.expanded.as_ref().is_some_and(|id| !v.iter().any(|d| d.id == *id)) {
            self.expanded = None;
        }
        if self.error.as_ref().is_some_and(|e| !v.iter().any(|d| d.id == *e.key())) {
            self.error = None;
        }
        self.paired = Some(v);
    }

    /// Chỉ đổi trạng thái. Dùng `posted(TAG_OP, ..)` để nhận thêm `BtRefreshPaired`.
    pub fn op_done(&mut self, id: &str, ok: bool) {
        let _ = self.op_finished(id, ok);
    }

    /// Kết quả nối / ngắt / quên của thiết bị `id` (thao tác khác đang chạy thì bỏ). Được: đổi ngay (lạc quan), đóng
    /// dải, xin đọc lại danh sách (trạng thái thật, icon). Lỗi: dòng đỏ đếm ngược dưới thiết bị, hàng của nó mở (dải
    /// hiện lại khi lỗi tắt).
    fn op_finished(&mut self, id: &str, ok: bool) -> Vec<Action> {
        let Some(b) = self.busy.take_if(|b| b.id == id) else { return Vec::new() };
        crate::log::line(&format!("bt_op_done {:?} ok={ok}", b.op));
        if !ok {
            if self.paired.as_ref().is_some_and(|v| v.iter().any(|d| d.id == id)) {
                self.error = Some(Notice::new(b.id.clone(), b.op.error_text()));
                self.expanded = Some(b.id);
            }
            return Vec::new();
        }
        if self.expanded.as_deref() == Some(id) {
            self.expanded = None;
        }
        if let Some(v) = self.paired.as_mut() {
            match b.op {
                Op::Forget => v.retain(|d| d.id != id),
                Op::Connect | Op::Disconnect => {
                    if let Some(d) = v.iter_mut().find(|d| d.id == id) {
                        d.connected = b.op == Op::Connect;
                    }
                }
            }
        }
        vec![Action::BtRefreshPaired]
    }

    fn radio_on(&self) -> bool {
        self.radio == Some(Some(true))
    }

    /// Bấm hàng thiết bị: mở dải nút của nó (một hàng một lúc), bấm lại thì đóng. Không bao giờ tự thao tác.
    fn click_row(&mut self, i: usize) -> Vec<Action> {
        if !self.radio_on() {
            return Vec::new();
        }
        let Some(id) = self.paired.as_ref().and_then(|v| v.get(i)).map(|d| d.id.clone()) else { return Vec::new() };
        self.expanded = if self.expanded.as_ref() == Some(&id) { None } else { Some(id) };
        Vec::new()
    }

    /// Thiết bị có dải nút đang mở.
    fn expanded_dev(&self) -> Option<&BtDevice> {
        let id = self.expanded.as_ref()?;
        self.paired.as_ref()?.iter().find(|d| d.id == *id)
    }

    /// Nút trong dải của thiết bị đang mở: chạy `op` nếu nút đó có trong dải và không có thao tác nào đang chạy.
    fn strip_op(&mut self, op: Op) -> Vec<Action> {
        if !self.radio_on() || self.busy.is_some() {
            return Vec::new();
        }
        let Some(d) = self.expanded_dev() else { return Vec::new() };
        let audio = d.kind == BtKind::Audio;
        let allowed = match op {
            Op::Connect => audio && !d.connected,
            Op::Disconnect => audio && d.connected,
            Op::Forget => true,
        };
        if !allowed {
            return Vec::new();
        }
        if op != Op::Forget && !self.can_connect_audio {
            return vec![Action::OpenSettings(SETTINGS_URI)];
        }
        let id = d.id.clone();
        self.error = None;
        self.busy = Some(Busy { id: id.clone(), op });
        crate::log::line(&format!("bt_op_start {op:?}"));
        vec![match op {
            Op::Connect => Action::BtConnect(id),
            Op::Disconnect => Action::BtDisconnect(id),
            Op::Forget => Action::BtForget(id),
        }]
    }

    /// "Cài đặt Bluetooth" trong dải của thiết bị không phải âm thanh chưa nối.
    fn strip_settings(&self) -> Vec<Action> {
        match self.expanded_dev() {
            Some(d) if d.kind != BtKind::Audio && !d.connected => vec![Action::OpenSettings(SETTINGS_URI)],
            _ => Vec::new(),
        }
    }

    /// Dải nút của `d`: âm thanh → [Kết nối | Ngắt kết nối] [Quên thiết bị]; loại khác → [Quên thiết bị] (+ [Cài đặt
    /// Bluetooth] khi chưa nối: bảng không nối được loại đó). Đang có thao tác chạy: mọi nút khoá.
    fn strip_for(&self, d: &BtDevice) -> Vec<Button> {
        let idle = self.busy.is_none();
        let button = |id, label: &str| Button { id, label: label.to_owned(), enabled: idle };
        let mut v = Vec::with_capacity(2);
        if d.kind == BtKind::Audio {
            v.push(if d.connected { button(DISCONNECT, "Ngắt kết nối") } else { button(CONNECT, "Kết nối") });
        }
        let asked = self.forget_asked.as_ref() == Some(&d.id);
        v.push(button(FORGET, if asked { "Quên?" } else { "Quên thiết bị" }));
        if d.kind != BtKind::Audio && !d.connected {
            v.push(button(OPEN_SETTINGS, "Cài đặt Bluetooth"));
        }
        v
    }

    fn list_rows(&self, rows: &mut Vec<Row>) {
        match self.paired.as_deref() {
            None => rows.push(Row::Status { text: "Đang đọc thiết bị…".to_owned(), tone: Tone::Busy }),
            Some([]) => rows.push(Row::Status { text: "Chưa ghép đôi thiết bị nào".to_owned(), tone: Tone::Normal }),
            Some(list) => {
                for (i, d) in list.iter().enumerate() {
                    self.paired_rows(i, d, rows);
                }
            }
        }
    }

    /// Hàng thiết bị, rồi ngay dưới: "Đang …" khi có thao tác chạy cho nó (thay dải nút); không thì lỗi đang đếm
    /// (thay dải nút), hoặc dải nút (nếu hàng đang mở).
    fn paired_rows(&self, i: usize, d: &BtDevice, rows: &mut Vec<Row>) {
        let expanded = self.expanded.as_ref() == Some(&d.id);
        rows.push(Row::Item {
            id: WidgetId(PAIRED_BASE + i as u32),
            icon: bt_device_svg(d.kind),
            title: d.name.clone(),
            subtitle: d.connected.then(|| "Đã kết nối".to_owned()),
            trailing: None,
            selected: expanded,
            enabled: true,
        });
        if let Some(b) = self.busy.as_ref().filter(|b| b.id == d.id) {
            rows.push(Row::Status { text: b.op.busy_text().to_owned(), tone: Tone::Busy });
            return;
        }
        if let Some(e) = self.error.as_ref().filter(|e| *e.key() == d.id) {
            rows.push(Row::Status { text: e.label(), tone: Tone::Error });
            return;
        }
        if expanded {
            rows.push(Row::Actions(self.strip_for(d)));
        }
    }
}

impl PanelModel for BluetoothModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Bluetooth
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::with_capacity(8);
        match self.radio {
            None => rows.push(Row::Status { text: "Đang đọc Bluetooth…".to_owned(), tone: Tone::Busy }),
            Some(None) => rows.push(Row::Status { text: "Không tìm thấy Bluetooth".to_owned(), tone: Tone::Normal }),
            Some(Some(false)) => {
                rows.push(Row::Header { title: "Bluetooth".to_owned(), toggle: Some((RADIO, false)) });
                rows.push(Row::Status { text: "Bluetooth đang tắt".to_owned(), tone: Tone::Normal });
            }
            Some(Some(true)) => {
                rows.push(Row::Header { title: "Bluetooth".to_owned(), toggle: Some((RADIO, true)) });
                self.list_rows(&mut rows);
            }
        }
        rows.push(Row::Separator);
        rows.push(Row::Link { id: SETTINGS, icon: settings_svg(), title: "Cài đặt Bluetooth".to_owned() });
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        let PanelInput::Click(id) = i else { return Vec::new() };
        // Thao tác mới của người dùng xoá lỗi ngay (Ruling C1); bấm chính hàng đang lỗi chỉ xoá lỗi (dải hiện lại).
        if let Some(e) = self.error.take() {
            let row = self.paired.as_ref().and_then(|v| v.iter().position(|d| d.id == *e.key()));
            if row.is_some_and(|r| id == WidgetId(PAIRED_BASE + r as u32)) {
                return Vec::new();
            }
        }
        let asked = self.forget_asked.take();
        match id {
            SETTINGS => vec![Action::OpenSettings(SETTINGS_URI)],
            RADIO => match self.radio {
                Some(Some(on)) => {
                    self.set_radio(Some(!on));
                    vec![Action::BtSetRadio(!on)]
                }
                _ => Vec::new(),
            },
            CONNECT => self.strip_op(Op::Connect),
            DISCONNECT => self.strip_op(Op::Disconnect),
            FORGET if self.busy.is_none() && self.expanded.is_some() && asked != self.expanded => {
                self.forget_asked = self.expanded.clone();
                Vec::new()
            }
            FORGET => self.strip_op(Op::Forget),
            OPEN_SETTINGS => self.strip_settings(),
            WidgetId(n) if n >= PAIRED_BASE => self.click_row((n - PAIRED_BASE) as usize),
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }

    fn arm(&mut self, now: u64) {
        if let Some(e) = self.error.as_mut() {
            e.arm(now);
        }
    }

    fn deadline(&self) -> Option<u64> {
        self.error.as_ref().and_then(|e| e.deadline())
    }

    /// Đếm ngược lỗi; hết giờ thì lỗi mất và dải của thiết bị (vẫn mở) hiện lại.
    fn tick(&mut self, now: u64) -> Vec<Action> {
        if self.error.as_mut().is_some_and(|e| !e.tick(now)) {
            self.error = None;
        }
        Vec::new()
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        match tag {
            TAG_RADIO => {
                if let Ok(on) = payload.downcast::<Option<bool>>() {
                    self.set_radio(*on);
                }
                Vec::new()
            }
            TAG_PAIRED => {
                if let Ok(v) = payload.downcast::<Vec<BtDevice>>() {
                    self.set_paired(*v);
                }
                Vec::new()
            }
            TAG_OP => match payload.downcast::<(String, bool)>() {
                Ok(r) => self.op_finished(&r.0, r.1),
                Err(_) => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Việc nối/ngắt/quên panic: coi như thất bại để gỡ trạng thái bận. Việc đọc radio / danh sách hỏng khi chưa có
    /// giá trị: coi như không có adapter / không có thiết bị, để bảng không kẹt ở "Đang đọc…" (giá trị đã biết giữ
    /// nguyên).
    fn worker_failed(&mut self, tag: u32) -> Vec<Action> {
        match tag {
            TAG_OP => {
                if let Some(id) = self.busy.as_ref().map(|b| b.id.clone()) {
                    return self.op_finished(&id, false);
                }
            }
            TAG_RADIO if self.radio.is_none() => self.set_radio(None),
            TAG_PAIRED if self.paired.is_none() => self.set_paired(Vec::new()),
            _ => {}
        }
        Vec::new()
    }
}

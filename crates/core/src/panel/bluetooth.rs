//! Bảng Bluetooth: nút gạt radio, danh sách thiết bị đã ghép đôi (bấm một thiết bị mở dải nút ngay dưới nó: Kết nối /
//! Ngắt kết nối tai nghe, Quên thiết bị, Cài đặt Bluetooth), màn "Thêm thiết bị" (tìm thiết bị chưa ghép đôi, ghép
//! đôi có PIN / mã xác nhận), hàng Settings.
//! Trạng thái đến từ lớp hệ thống qua `posted` (hoặc các hàm `set_*` khi dựng bảng); model đổi thao tác thành
//! lệnh `Bt*`. Một thao tác nối/ngắt/quên và một lượt ghép đôi tại một thời điểm.

use std::any::Any;
use std::fmt;

use super::text_field::{FieldEvent, FieldKind, TextField};
use super::widgets::{Button, Row, Tone};
use super::{Action, PanelInput, PanelKind, PanelModel, WidgetId};
use crate::glyphs::{back_svg, bluetooth_svg, bt_device_svg, settings_svg, BtGlyph};

/// Nút gạt radio trong tiêu đề.
pub const RADIO: WidgetId = WidgetId(1);
/// Hàng "＋ Thêm thiết bị".
pub const ADD: WidgetId = WidgetId(2);
pub const SETTINGS: WidgetId = WidgetId(3);
/// Hàng "Quay lại" của màn thêm thiết bị.
pub const BACK: WidgetId = WidgetId(4);
pub const PIN_INPUT: WidgetId = WidgetId(5);
pub const PIN_REVEAL: WidgetId = WidgetId(6);
pub const PIN_SUBMIT: WidgetId = WidgetId(7);
pub const ACCEPT: WidgetId = WidgetId(8);
pub const CANCEL: WidgetId = WidgetId(9);
/// Dải nút dưới thiết bị đang mở: "Kết nối", "Ngắt kết nối", "Quên thiết bị", "Cài đặt Bluetooth".
pub const CONNECT: WidgetId = WidgetId(10);
pub const DISCONNECT: WidgetId = WidgetId(11);
pub const FORGET: WidgetId = WidgetId(12);
pub const OPEN_SETTINGS: WidgetId = WidgetId(13);
/// Thiết bị đã ghép đôi thứ `i` là `WidgetId(PAIRED_BASE + i)`; bấm hàng mở dải nút của nó.
pub const PAIRED_BASE: u32 = 100;
/// Thiết bị tìm thấy mang số thứ tự riêng (không đổi khi hàng khác mất/thêm): `WidgetId(FOUND_BASE + serial)`.
pub const FOUND_BASE: u32 = 1000;
pub const SETTINGS_URI: &str = "ms-settings:bluetooth";

/// Kết quả gửi về bảng Bluetooth (`post_to`/`run_in_background`), payload theo từng tag:
/// `TAG_RADIO`: `Option<bool>` (None = không có adapter).
pub const TAG_RADIO: u32 = 0x0D01;
/// `TAG_PAIRED`: `Vec<BtDevice>`.
pub const TAG_PAIRED: u32 = 0x0D02;
/// `TAG_FOUND`: `BtDevice` (DeviceWatcher Added/Updated).
pub const TAG_FOUND: u32 = 0x0D03;
/// `TAG_LOST`: `String` id (DeviceWatcher Removed).
pub const TAG_LOST: u32 = 0x0D04;
/// `TAG_PROMPT`: `(String, PairPrompt)`.
pub const TAG_PROMPT: u32 = 0x0D05;
/// `TAG_PAIR_RESULT`: `(String, PairOutcome)`.
pub const TAG_PAIR_RESULT: u32 = 0x0D06;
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

/// Kiểu ghép đôi Windows hỏi (`DevicePairingKinds`).
#[derive(Clone, PartialEq, Eq)]
pub enum PairPrompt {
    ConfirmOnly,
    /// Nhập mã này trên thiết bị (lớp hệ thống tự `Accept`, bảng chỉ hiện mã và nút Huỷ).
    DisplayPin(String),
    /// Mã hai bên có khớp không.
    ConfirmPinMatch(String),
    ProvidePin,
}

/// Mã ghép đôi không ghi log.
impl fmt::Debug for PairPrompt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConfirmOnly => f.write_str("ConfirmOnly"),
            Self::DisplayPin(_) => f.write_str("DisplayPin(<redacted>)"),
            Self::ConfirmPinMatch(_) => f.write_str("ConfirmPinMatch(<redacted>)"),
            Self::ProvidePin => f.write_str("ProvidePin"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairOutcome {
    Paired,
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    List,
    Add,
}

struct Found {
    serial: u32,
    dev: BtDevice,
}

struct Pairing {
    id: String,
    name: String,
    kind: BtKind,
    /// `None` = đang chờ Windows (chưa hỏi, hoặc đã trả lời).
    prompt: Option<PairPrompt>,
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
    /// Lỗi thao tác hiện dưới thiết bị: (id, chữ).
    error: Option<(String, &'static str)>,
    screen: Screen,
    found: Vec<Found>,
    next_serial: u32,
    pairing: Option<Pairing>,
    pair_error: Option<String>,
    /// Không bắt đầu tìm được (màn thêm thiết bị): hiện lỗi thay cho "Đang tìm…" và thôi giữ bảng.
    search_failed: bool,
    pin: TextField,
    reveal: bool,
}

impl BluetoothModel {
    /// `can_connect_audio`: lớp hệ thống nối/ngắt được tai nghe (Ruling spike BT 2); `false` → "Kết nối" / "Ngắt kết
    /// nối" mở Settings.
    pub fn new(can_connect_audio: bool) -> Self {
        Self {
            can_connect_audio,
            radio: None,
            paired: None,
            busy: None,
            expanded: None,
            error: None,
            screen: Screen::List,
            found: Vec::new(),
            next_serial: 0,
            pairing: None,
            pair_error: None,
            search_failed: false,
            pin: TextField::new(FieldKind::Pin),
            reveal: false,
        }
    }

    /// Chỉ đổi trạng thái. Radio tắt / mất adapter khi đang ở màn thêm thiết bị: dùng `posted(TAG_RADIO, ..)`
    /// để nhận thêm lệnh dọn dẹp (`BtStopDiscovery`, huỷ ghép đôi).
    pub fn set_radio(&mut self, on: Option<bool>) {
        let _ = self.radio_changed(on);
    }

    fn radio_changed(&mut self, on: Option<bool>) -> Vec<Action> {
        self.radio = Some(on);
        if on == Some(true) {
            return Vec::new();
        }
        // `busy` giữ tới `op_done`: việc nối/ngắt/quên ở luồng phụ vẫn đang chạy.
        self.expanded = None;
        self.error = None;
        self.leave_add()
    }

    pub fn set_paired(&mut self, v: Vec<BtDevice>) {
        // Thiết bị vừa ghép đôi không còn là "tìm thấy".
        self.found.retain(|f| !v.iter().any(|d| d.id == f.dev.id));
        // Thiết bị biến mất (đã quên): bỏ dải nút / lỗi của nó.
        if self.expanded.as_ref().is_some_and(|id| !v.iter().any(|d| d.id == *id)) {
            self.expanded = None;
        }
        if self.error.as_ref().is_some_and(|(id, _)| !v.iter().any(|d| d.id == *id)) {
            self.error = None;
        }
        self.paired = Some(v);
    }

    pub fn found(&mut self, d: BtDevice) {
        if self.paired.as_ref().is_some_and(|p| p.iter().any(|x| x.id == d.id)) {
            return;
        }
        if let Some(f) = self.found.iter_mut().find(|f| f.dev.id == d.id) {
            f.dev = d;
            return;
        }
        let serial = self.next_serial;
        self.next_serial = self.next_serial.wrapping_add(1);
        self.found.push(Found { serial, dev: d });
    }

    pub fn lost(&mut self, id: &str) {
        self.found.retain(|f| f.dev.id != id);
    }

    pub fn prompt(&mut self, id: &str, p: PairPrompt) {
        let Some(pairing) = self.pairing.as_mut().filter(|x| x.id == id) else { return };
        self.pin.clear();
        self.reveal = false;
        pairing.prompt = Some(p);
    }

    /// Chỉ đổi trạng thái. Ghép đôi xong rời màn thêm thiết bị: dùng `posted(TAG_PAIR_RESULT, ..)` để nhận thêm
    /// `BtStopDiscovery`.
    pub fn pair_result(&mut self, id: &str, o: PairOutcome) {
        let _ = self.pair_finished(id, o);
    }

    fn pair_finished(&mut self, id: &str, o: PairOutcome) -> Vec<Action> {
        let Some(p) = self.pairing.take_if(|p| p.id == id) else { return Vec::new() };
        self.pin.clear();
        self.reveal = false;
        match o {
            PairOutcome::Paired => {
                self.found.retain(|f| f.dev.id != id);
                let list = self.paired.get_or_insert_with(Vec::new);
                if !list.iter().any(|d| d.id == id) {
                    list.push(BtDevice { id: p.id, name: p.name, kind: p.kind, connected: false });
                }
                self.leave_add()
            }
            PairOutcome::Failed(why) => {
                crate::log::line(&format!("bt_pair_failed {why}"));
                self.pair_error = Some(format!("Không ghép đôi được {}", p.name));
                Vec::new()
            }
        }
    }

    /// Chỉ đổi trạng thái. Dùng `posted(TAG_OP, ..)` để nhận thêm `BtRefreshPaired`.
    pub fn op_done(&mut self, id: &str, ok: bool) {
        let _ = self.op_finished(id, ok);
    }

    /// Kết quả nối / ngắt / quên của thiết bị `id` (thao tác khác đang chạy thì bỏ). Được: đổi ngay (lạc quan), đóng
    /// dải, xin đọc lại danh sách (trạng thái thật, icon). Lỗi: dòng đỏ dưới thiết bị, mở dải của nó.
    fn op_finished(&mut self, id: &str, ok: bool) -> Vec<Action> {
        let Some(b) = self.busy.take_if(|b| b.id == id) else { return Vec::new() };
        crate::log::line(&format!("bt_op_done {:?} ok={ok}", b.op));
        if !ok {
            if self.paired.as_ref().is_some_and(|v| v.iter().any(|d| d.id == id)) {
                self.error = Some((b.id.clone(), b.op.error_text()));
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

    /// Đang ghép đôi (kể cả khi đang chờ PIN): bảng phải ở lại dù island không nhận được phím (Ruling M7).
    fn is_pairing(&self) -> bool {
        self.pairing.is_some()
    }

    fn radio_on(&self) -> bool {
        self.radio == Some(Some(true))
    }

    /// Rời màn thêm thiết bị: huỷ ghép đôi đang dở, dừng tìm.
    fn leave_add(&mut self) -> Vec<Action> {
        if self.screen != Screen::Add {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(2);
        if self.pairing.take().is_some() {
            out.push(Action::BtPairRespond { accept: false, pin: None });
        }
        self.pin.clear();
        self.reveal = false;
        self.found.clear();
        self.pair_error = None;
        self.search_failed = false;
        self.screen = Screen::List;
        out.push(Action::BtStopDiscovery);
        out
    }

    /// Bấm hàng thiết bị: mở dải nút của nó (một hàng một lúc), bấm lại thì đóng. Không bao giờ tự thao tác.
    fn click_row(&mut self, i: usize) -> Vec<Action> {
        if !self.radio_on() || self.screen != Screen::List {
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
        if !self.radio_on() || self.screen != Screen::List || self.busy.is_some() {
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
        v.push(button(FORGET, "Quên thiết bị"));
        if d.kind != BtKind::Audio && !d.connected {
            v.push(button(OPEN_SETTINGS, "Cài đặt Bluetooth"));
        }
        v
    }

    fn pair(&mut self, serial: u32) -> Vec<Action> {
        if self.screen != Screen::Add || self.pairing.is_some() {
            return Vec::new();
        }
        let Some(f) = self.found.iter().find(|f| f.serial == serial) else { return Vec::new() };
        self.pair_error = None;
        self.pairing = Some(Pairing { id: f.dev.id.clone(), name: f.dev.name.clone(), kind: f.dev.kind, prompt: None });
        vec![Action::BtPair(f.dev.id.clone())]
    }

    /// Trả lời lời hỏi đang hiện (rồi chờ kết quả ghép đôi).
    fn respond(&mut self, accept: bool) -> Vec<Action> {
        let Some(p) = self.pairing.as_mut() else { return Vec::new() };
        if !accept {
            self.pairing = None;
            self.pin.clear();
            self.reveal = false;
            return vec![Action::BtPairRespond { accept: false, pin: None }];
        }
        let pin = match p.prompt {
            Some(PairPrompt::ConfirmOnly | PairPrompt::ConfirmPinMatch(_)) => None,
            Some(PairPrompt::ProvidePin) if self.pin.is_valid() => Some(self.pin.take()),
            _ => return Vec::new(),
        };
        p.prompt = None;
        self.reveal = false;
        vec![Action::BtPairRespond { accept: true, pin }]
    }

    fn waiting_for_pin(&self) -> bool {
        matches!(self.pairing, Some(Pairing { prompt: Some(PairPrompt::ProvidePin), .. }))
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
        rows.push(Row::Separator);
        rows.push(Row::Link { id: ADD, icon: bluetooth_svg(BtGlyph::On), title: "＋ Thêm thiết bị".to_owned() });
    }

    /// Hàng thiết bị, rồi ngay dưới: "Đang …" khi có thao tác chạy cho nó (thay dải nút); không thì lỗi (nếu có) và
    /// dải nút (nếu hàng đang mở).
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
        if let Some((_, text)) = self.error.as_ref().filter(|(id, _)| *id == d.id) {
            rows.push(Row::Status { text: (*text).to_owned(), tone: Tone::Error });
        }
        if expanded {
            rows.push(Row::Actions(self.strip_for(d)));
        }
    }

    fn add_rows(&self, rows: &mut Vec<Row>) {
        rows.push(Row::Header { title: "Thêm thiết bị".to_owned(), toggle: None });
        if let Some(e) = &self.pair_error {
            rows.push(Row::Status { text: e.clone(), tone: Tone::Error });
        }
        if let Some(p) = &self.pairing {
            rows.push(Row::Item {
                id: WidgetId(0),
                icon: bt_device_svg(p.kind),
                title: p.name.clone(),
                subtitle: Some("Đang ghép đôi…".to_owned()),
                trailing: None,
                selected: true,
                enabled: false,
            });
            self.prompt_rows(p, rows);
        } else if self.search_failed {
            rows.push(Row::Status { text: "Không tìm được thiết bị".to_owned(), tone: Tone::Error });
        } else if self.found.is_empty() {
            rows.push(Row::Status { text: "Đang tìm thiết bị gần đây…".to_owned(), tone: Tone::Busy });
        } else {
            rows.extend(self.found.iter().map(|f| Row::Item {
                id: WidgetId(FOUND_BASE.saturating_add(f.serial)),
                icon: bt_device_svg(f.dev.kind),
                title: f.dev.name.clone(),
                subtitle: None,
                trailing: None,
                selected: false,
                enabled: true,
            }));
        }
        rows.push(Row::Separator);
        rows.push(Row::Link { id: BACK, icon: back_svg(), title: "Quay lại".to_owned() });
    }

    fn prompt_rows(&self, p: &Pairing, rows: &mut Vec<Row>) {
        let ok = || Button { id: ACCEPT, label: "Đồng ý".to_owned(), enabled: true };
        let cancel = || Button { id: CANCEL, label: "Huỷ".to_owned(), enabled: true };
        let status = |text: String| Row::Status { text, tone: Tone::Normal };
        match &p.prompt {
            None => {
                rows.push(Row::Status { text: "Đang chờ thiết bị…".to_owned(), tone: Tone::Busy });
                rows.push(Row::Actions(vec![cancel()]));
            }
            Some(PairPrompt::ConfirmOnly) => {
                rows.push(status(format!("Ghép đôi với {}?", p.name)));
                rows.push(Row::Actions(vec![ok(), cancel()]));
            }
            Some(PairPrompt::DisplayPin(pin)) => {
                rows.push(status(format!("Nhập mã {pin} trên {}", p.name)));
                rows.push(Row::Actions(vec![cancel()]));
            }
            Some(PairPrompt::ConfirmPinMatch(pin)) => {
                rows.push(status(format!("Mã trên {} có phải {pin}?", p.name)));
                rows.push(Row::Actions(vec![ok(), cancel()]));
            }
            Some(PairPrompt::ProvidePin) => {
                rows.push(status(format!("Nhập mã PIN của {}", p.name)));
                rows.push(Row::Input {
                    id: PIN_INPUT,
                    placeholder: "Mã PIN".to_owned(),
                    display: self.pin.display(self.reveal),
                    cursor: self.pin.cursor(),
                    reveal: PIN_REVEAL,
                    submit: Button { id: PIN_SUBMIT, label: "Ghép đôi".to_owned(), enabled: self.pin.is_valid() },
                });
                rows.push(Row::Actions(vec![cancel()]));
            }
        }
    }
}

impl PanelModel for BluetoothModel {
    fn kind(&self) -> PanelKind {
        PanelKind::Bluetooth
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::with_capacity(8);
        let settings = Row::Link { id: SETTINGS, icon: settings_svg(), title: "Cài đặt Bluetooth".to_owned() };
        match self.radio {
            None => rows.push(Row::Status { text: "Đang đọc Bluetooth…".to_owned(), tone: Tone::Busy }),
            Some(None) => rows.push(Row::Status { text: "Không tìm thấy Bluetooth".to_owned(), tone: Tone::Normal }),
            Some(Some(false)) => {
                rows.push(Row::Header { title: "Bluetooth".to_owned(), toggle: Some((RADIO, false)) });
                rows.push(Row::Status { text: "Bluetooth đang tắt".to_owned(), tone: Tone::Normal });
            }
            Some(Some(true)) if self.screen == Screen::Add => {
                self.add_rows(&mut rows);
                return rows;
            }
            Some(Some(true)) => {
                rows.push(Row::Header { title: "Bluetooth".to_owned(), toggle: Some((RADIO, true)) });
                // Danh sách, vạch ngăn, "＋ Thêm thiết bị" rồi "Cài đặt Bluetooth" ngay sau.
                self.list_rows(&mut rows);
                rows.push(settings);
                return rows;
            }
        }
        rows.push(Row::Separator);
        rows.push(settings);
        rows
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        if self.waiting_for_pin() {
            match &i {
                PanelInput::Char(_) | PanelInput::Paste(_) | PanelInput::Key(_) => {
                    return match self.pin.apply(&i) {
                        FieldEvent::Submit => self.respond(true),
                        FieldEvent::Cancel => self.respond(false),
                        FieldEvent::Changed | FieldEvent::Ignored => Vec::new(),
                    };
                }
                _ => {}
            }
        }
        let PanelInput::Click(id) = i else { return Vec::new() };
        match id {
            SETTINGS => vec![Action::OpenSettings(SETTINGS_URI)],
            RADIO => match self.radio {
                Some(Some(on)) if self.screen == Screen::List => {
                    self.radio = Some(Some(!on));
                    vec![Action::BtSetRadio(!on)]
                }
                _ => Vec::new(),
            },
            ADD if self.radio_on() && self.screen == Screen::List => {
                self.screen = Screen::Add;
                self.found.clear();
                self.pair_error = None;
                self.search_failed = false;
                vec![Action::BtStartDiscovery]
            }
            BACK => self.leave_add(),
            ACCEPT => self.respond(true),
            CANCEL => self.respond(false),
            PIN_SUBMIT if self.waiting_for_pin() => self.respond(true),
            PIN_REVEAL if self.waiting_for_pin() => {
                self.reveal = !self.reveal;
                Vec::new()
            }
            CONNECT => self.strip_op(Op::Connect),
            DISCONNECT => self.strip_op(Op::Disconnect),
            FORGET => self.strip_op(Op::Forget),
            OPEN_SETTINGS => self.strip_settings(),
            WidgetId(n) if (PAIRED_BASE..FOUND_BASE).contains(&n) => self.click_row((n - PAIRED_BASE) as usize),
            WidgetId(n) if n >= FOUND_BASE => self.pair(n - FOUND_BASE),
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        self.waiting_for_pin().then_some(PIN_INPUT)
    }

    /// Màn thêm thiết bị (đang tìm hoặc đang ghép đôi) giữ bảng mở; tìm không bắt đầu được thì thôi giữ.
    fn holds_open(&self) -> bool {
        self.screen == Screen::Add && (!self.search_failed || self.is_pairing())
    }

    fn holds_open_without_focus(&self) -> bool {
        self.is_pairing()
    }

    fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>) -> Vec<Action> {
        match tag {
            TAG_RADIO => match payload.downcast::<Option<bool>>() {
                Ok(on) => self.radio_changed(*on),
                Err(_) => Vec::new(),
            },
            TAG_PAIRED => {
                if let Ok(v) = payload.downcast::<Vec<BtDevice>>() {
                    self.set_paired(*v);
                }
                Vec::new()
            }
            TAG_FOUND => {
                if let Ok(d) = payload.downcast::<BtDevice>() {
                    self.found(*d);
                }
                Vec::new()
            }
            TAG_LOST => {
                if let Ok(id) = payload.downcast::<String>() {
                    self.lost(&id);
                }
                Vec::new()
            }
            TAG_PROMPT => {
                if let Ok(p) = payload.downcast::<(String, PairPrompt)>() {
                    let (id, p) = *p;
                    self.prompt(&id, p);
                }
                Vec::new()
            }
            TAG_PAIR_RESULT => match payload.downcast::<(String, PairOutcome)>() {
                Ok(r) => {
                    let (id, o) = *r;
                    self.pair_finished(&id, o)
                }
                Err(_) => Vec::new(),
            },
            TAG_OP => match payload.downcast::<(String, bool)>() {
                Ok(r) => self.op_finished(&r.0, r.1),
                Err(_) => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Việc nối/ngắt/quên panic: coi như thất bại để gỡ trạng thái bận. Việc ghép đôi hỏng (`TAG_PAIR_RESULT`): hết
    /// ghép đôi (hết giữ bảng), báo lỗi, xoá PIN; vẫn ở màn thêm thiết bị để thử lại. Tìm thiết bị không bắt đầu
    /// được (`TAG_FOUND`, lớp hệ thống báo thay cho kết quả tìm): dòng lỗi thay "Đang tìm…", thôi giữ bảng.
    fn worker_failed(&mut self, tag: u32) -> Vec<Action> {
        match tag {
            TAG_FOUND if self.screen == Screen::Add && !self.search_failed => {
                crate::log::line("bt_search_failed");
                self.search_failed = true;
                return vec![Action::BtStopDiscovery];
            }
            TAG_OP => {
                if let Some(id) = self.busy.as_ref().map(|b| b.id.clone()) {
                    return self.op_finished(&id, false);
                }
            }
            TAG_PAIR_RESULT => {
                if let Some(p) = self.pairing.take() {
                    self.pin.clear();
                    self.reveal = false;
                    crate::log::line("bt_pair_worker_failed");
                    self.pair_error = Some(format!("Không ghép đôi được {}", p.name));
                }
            }
            _ => {}
        }
        Vec::new()
    }
}

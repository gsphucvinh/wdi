//! Bộ điều khiển bảng: nối model (logic thuần ở core) ↔ island ↔ lớp hệ thống.
//! Mỗi lần chỉ một bảng; model và mọi tài nguyên của bảng chỉ sống khi bảng mở.

use std::any::Any;

use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windypill_core::geometry::PillState;
use windypill_core::glyphs::settings_svg;
use windypill_core::panel::widgets::{Row, Tone};
use windypill_core::panel::{Action, EditKey, PanelInput, PanelKind, PanelModel, WidgetId};
use windypill_platform::{sysstatus, WorkerPanicked};
use windypill_render::Island;

use crate::log::log_line;

/// Phần island mà `Panels` dùng (tách ra để test không cần cửa sổ thật).
pub trait PanelView {
    fn state(&self) -> PillState;
    fn open_panel(&mut self, kind: PanelKind, rows: Vec<Row>);
    fn set_panel_rows(&mut self, rows: Vec<Row>);
    fn close_panel(&mut self, to: PillState);
    fn set_keyboard_focus(&mut self, on: bool);
    fn set_hold_open(&mut self, hold: bool);
    fn has_keyboard_focus(&self) -> bool;
}

impl PanelView for Island {
    fn state(&self) -> PillState {
        Island::state(self)
    }
    fn open_panel(&mut self, kind: PanelKind, rows: Vec<Row>) {
        Island::open_panel(self, kind, rows)
    }
    fn set_panel_rows(&mut self, rows: Vec<Row>) {
        Island::set_panel_rows(self, rows)
    }
    fn close_panel(&mut self, to: PillState) {
        Island::close_panel(self, to)
    }
    fn set_keyboard_focus(&mut self, on: bool) {
        Island::set_keyboard_focus(self, on)
    }
    fn set_hold_open(&mut self, hold: bool) {
        Island::set_hold_open(self, hold)
    }
    fn has_keyboard_focus(&self) -> bool {
        Island::has_keyboard_focus(self)
    }
}

/// Bảng của icon hệ thống (mở bằng `Panels::toggle`). Tuỳ chỉnh nhanh không thuộc đây: nó cần giao diện đã lưu
/// và mở bằng `Panels::toggle_with`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SysPanel {
    Volume,
    Battery,
    Network,
    Bluetooth,
}

impl SysPanel {
    pub fn kind(self) -> PanelKind {
        match self {
            SysPanel::Volume => PanelKind::Volume,
            SysPanel::Battery => PanelKind::Battery,
            SysPanel::Network => PanelKind::Network,
            SysPanel::Bluetooth => PanelKind::Bluetooth,
        }
    }

    /// Trang Settings của bảng (hàng "Cài đặt …").
    pub fn settings_uri(self) -> &'static str {
        match self {
            SysPanel::Volume => "ms-settings:sound",
            SysPanel::Battery => "ms-settings:batterysaver",
            SysPanel::Network => "ms-settings:network-wifi",
            SysPanel::Bluetooth => "ms-settings:bluetooth",
        }
    }

    /// Tiêu đề bảng và chữ của hàng Settings.
    fn titles(self) -> (&'static str, &'static str) {
        match self {
            SysPanel::Volume => ("Âm lượng", "Cài đặt âm thanh"),
            SysPanel::Battery => ("Pin", "Cài đặt pin"),
            SysPanel::Network => ("Wi-Fi", "Cài đặt Wi-Fi"),
            SysPanel::Bluetooth => ("Bluetooth", "Cài đặt Bluetooth"),
        }
    }
}

/// Model tạm (Task 7) cho cả bốn loại, tới khi Task 8–14 thay bằng model thật: tiêu đề, "Đang làm", hàng Settings.
struct PlaceholderModel {
    panel: SysPanel,
}

const PLACEHOLDER_LINK: WidgetId = WidgetId(1);

impl PanelModel for PlaceholderModel {
    fn kind(&self) -> PanelKind {
        self.panel.kind()
    }

    fn rows(&self) -> Vec<Row> {
        let (title, settings) = self.panel.titles();
        vec![
            Row::Header { title: title.to_owned(), toggle: None },
            Row::Status { text: "Đang làm".to_owned(), tone: Tone::Normal },
            Row::Link { id: PLACEHOLDER_LINK, icon: settings_svg(), title: settings.to_owned() },
        ]
    }

    fn input(&mut self, i: PanelInput) -> Vec<Action> {
        match i {
            // Như flyout của Windows: mở Settings thì bảng đóng.
            PanelInput::Click(PLACEHOLDER_LINK) => vec![Action::OpenSettings(self.panel.settings_uri()), Action::Close],
            _ => Vec::new(),
        }
    }

    fn focused_input(&self) -> Option<WidgetId> {
        None
    }

    fn holds_open(&self) -> bool {
        false
    }
}

fn new_model(panel: SysPanel) -> Box<dyn PanelModel> {
    Box::new(PlaceholderModel { panel })
}

/// Trả RAM đã dùng cho bảng về hệ thống (trang nào cần lại sẽ được nạp lại khi dùng).
pub fn trim_working_set() {
    if let Err(e) = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) } {
        log_line(&format!("trim_working_set_failed {e}"));
    }
}

pub struct Panels {
    model: Option<Box<dyn PanelModel>>,
    new_model: fn(SysPanel) -> Box<dyn PanelModel>,
    open_uri: fn(&str),
    /// Bảng vừa đóng: trả RAM khi hiệu ứng đóng chạy xong (vòng lặp chính hỏi `take_trim_pending`).
    trim_pending: bool,
    /// Lệnh của model dành cho app (giao diện: xem trước/lưu), app lấy bằng `take_actions` sau mỗi event.
    actions: Vec<Action>,
}

impl Panels {
    pub fn new() -> Self {
        Self { model: None, new_model, open_uri: sysstatus::open_settings, trim_pending: false, actions: Vec::new() }
    }

    pub fn open_kind(&self) -> Option<PanelKind> {
        self.model.as_ref().map(|m| m.kind())
    }

    /// Lệnh giao diện đang chờ app làm (theo thứ tự phát).
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    /// Bấm icon hệ thống: mở bảng `panel`; đang mở đúng bảng đó thì về mở rộng; đang mở bảng khác thì đổi.
    pub fn toggle(&mut self, panel: SysPanel, view: &mut impl PanelView) {
        let make = self.new_model;
        self.toggle_with(panel.kind(), move || make(panel), view);
    }

    /// Như `toggle`, model mới dựng bằng `make` (bảng cần dữ liệu của app, vd. Tuỳ chỉnh nhanh cần giao diện đã lưu).
    pub fn toggle_with(
        &mut self,
        kind: PanelKind,
        make: impl FnOnce() -> Box<dyn PanelModel>,
        view: &mut impl PanelView,
    ) {
        if self.open_kind() == Some(kind) {
            log_line(&format!("panel_toggle_close {kind:?}"));
            self.close(view, PillState::Expanded);
            return;
        }
        // Đổi bảng: model và tài nguyên của bảng cũ bỏ trước (island tự thôi nhận phím/giữ mở của bảng cũ).
        self.drop_model();
        let model = make();
        log_line(&format!("panel_open {kind:?}"));
        // Mở lại trước khi hiệu ứng đóng xong: không trả RAM khi bảng đang mở.
        self.trim_pending = false;
        view.open_panel(kind, model.rows());
        self.model = Some(model);
        self.sync(view);
    }

    /// Thao tác trên widget của bảng đang mở.
    pub fn input(&mut self, i: PanelInput, view: &mut impl PanelView) {
        let Some(model) = self.model.as_mut() else { return };
        if i == PanelInput::Key(EditKey::Escape) {
            // Phím chỉ tới khi island đang nhận phím (Ruling R10): Esc đóng bảng như Alt+F4.
            log_line("panel_escape_close");
            self.close(view, PillState::Idle);
            return;
        }
        let actions = model.input(i);
        let mut close = false;
        for a in actions {
            match a {
                Action::OpenSettings(uri) => {
                    log_line(&format!("panel_open_settings {uri}"));
                    (self.open_uri)(uri);
                }
                Action::Close => close = true,
                a @ (Action::PreviewAppearance(_) | Action::SaveAppearance(_)) => self.actions.push(a),
                // Debug của Action che mật khẩu/PIN.
                other => log_line(&format!("panel_action_unhandled {other:?}")),
            }
        }
        if close {
            self.close(view, PillState::Idle);
            return;
        }
        view.set_panel_rows(model.rows());
        self.sync(view);
    }

    /// Kết quả việc nền (`run_in_background` / `post_to`) cho bảng đang mở.
    pub fn posted(&mut self, tag: u32, payload: Box<dyn Any + Send>, _view: &mut impl PanelView) {
        if payload.is::<WorkerPanicked>() {
            log_line(&format!("panel_posted_worker_panicked tag={tag}"));
            return;
        }
        match self.open_kind() {
            None => log_line(&format!("panel_posted_dropped tag={tag} (no panel)")),
            // Model tạm không chạy việc nền; Task 8–14 chuyển kết quả cho model thật theo `tag`.
            Some(kind) => log_line(&format!("panel_posted_unhandled tag={tag} kind={kind:?}")),
        }
    }

    /// Island tự đóng bảng (rời chuột, mất kích hoạt, Alt+F4, ẩn, toàn màn hình → vạch).
    pub fn closed(&mut self, view: &impl PanelView) {
        let Some(kind) = self.open_kind() else { return };
        if view.state() == PillState::Panel(kind) {
            // Phòng thủ: báo đóng do chính lệnh của app gây ra (vd. set_fullscreen) xếp sau một cú bấm icon đã
            // nằm sẵn trong hàng; cú bấm đó mở bảng mới trước khi báo đóng cũ được xử lý.
            log_line(&format!("panel_closed_stale {kind:?}"));
            return;
        }
        log_line(&format!("panel_closed_by_island {kind:?}"));
        self.release();
    }

    /// Island thôi nhận phím. Nếu do Windows từ chối kích hoạt, island đã xoá mọi giữ mở (kể cả đang ghép đôi):
    /// đặt lại theo model — trừ giữ mở vì ô nhập, vì ô nhập không còn nhận phím.
    pub fn on_keyboard_focus(&mut self, on: bool, view: &mut impl PanelView) {
        if on {
            return;
        }
        let Some(model) = self.model.as_ref() else { return };
        if view.state() == PillState::Panel(model.kind()) {
            view.set_hold_open(hold(model.as_ref(), view));
        }
    }

    pub fn take_trim_pending(&mut self) -> bool {
        std::mem::take(&mut self.trim_pending)
    }

    fn close(&mut self, view: &mut impl PanelView, to: PillState) {
        view.close_panel(to);
        self.release();
    }

    /// Drop model và tài nguyên của bảng; trả RAM sau hiệu ứng đóng.
    fn release(&mut self) {
        if self.drop_model() {
            self.trim_pending = true;
        }
    }

    /// Bỏ model (nếu có) sau khi lấy lệnh dọn dẹp của nó (`on_close`, vd. trả giao diện đã lưu).
    fn drop_model(&mut self) -> bool {
        let Some(mut model) = self.model.take() else { return false };
        for a in model.on_close() {
            match a {
                a @ (Action::PreviewAppearance(_) | Action::SaveAppearance(_)) => self.actions.push(a),
                other => log_line(&format!("panel_on_close_unhandled {other:?}")),
            }
        }
        true
    }

    fn sync(&self, view: &mut impl PanelView) {
        let Some(model) = self.model.as_ref() else { return };
        view.set_keyboard_focus(model.focused_input().is_some());
        view.set_hold_open(hold(model.as_ref(), view));
    }
}

/// Giữ bảng mở theo model, nhưng ô nhập có focus mà island không nhận phím (Windows từ chối kích hoạt) thì
/// không giữ: rời chuột vẫn đóng như mọi bảng (Ruling Task 6 M1). Ghép đôi (không có ô nhập) vẫn giữ.
fn hold(model: &dyn PanelModel, view: &impl PanelView) -> bool {
    model.holds_open() && (model.focused_input().is_none() || view.has_keyboard_focus())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use windypill_core::appearance::{Appearance, PillColor};
    use windypill_core::panel::customize::{self, CustomizeModel};

    #[derive(Debug, Clone, PartialEq)]
    enum Call {
        Open(PanelKind, usize),
        Rows(usize),
        Close(PillState),
        Focus(bool),
        Hold(bool),
    }

    struct FakeView {
        state: PillState,
        calls: Vec<Call>,
        /// Như island: đang nhận phím, đang giữ mở; `refuse` = Windows từ chối kích hoạt.
        focus: bool,
        hold: bool,
        refuse: bool,
    }

    impl FakeView {
        fn new() -> Self {
            Self { state: PillState::Expanded, calls: Vec::new(), focus: false, hold: false, refuse: false }
        }
        fn take(&mut self) -> Vec<Call> {
            std::mem::take(&mut self.calls)
        }
        /// Chuột rời bảng hết 0,8 s: island đóng nếu không giữ mở (báo `Closed`).
        fn leave_elapsed(&mut self) -> bool {
            if matches!(self.state, PillState::Panel(_)) && !self.hold {
                self.state = PillState::Idle;
                return true;
            }
            false
        }
    }

    impl PanelView for FakeView {
        fn state(&self) -> PillState {
            self.state
        }
        fn open_panel(&mut self, kind: PanelKind, rows: Vec<Row>) {
            self.state = PillState::Panel(kind);
            self.calls.push(Call::Open(kind, rows.len()));
        }
        fn set_panel_rows(&mut self, rows: Vec<Row>) {
            self.calls.push(Call::Rows(rows.len()));
        }
        fn close_panel(&mut self, to: PillState) {
            self.state = to;
            self.calls.push(Call::Close(to));
        }
        fn set_keyboard_focus(&mut self, on: bool) {
            self.calls.push(Call::Focus(on));
            if on && self.refuse {
                // Island: thôi nhận phím và xoá giữ mở.
                self.focus = false;
                self.hold = false;
            } else {
                self.focus = on;
            }
        }
        fn set_hold_open(&mut self, hold: bool) {
            self.calls.push(Call::Hold(hold));
            self.hold = hold;
        }
        fn has_keyboard_focus(&self) -> bool {
            self.focus
        }
    }

    thread_local! {
        static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn record_uri(uri: &str) {
        OPENED.with(|o| o.borrow_mut().push(uri.to_owned()));
    }

    fn panels() -> Panels {
        Panels { model: None, new_model, open_uri: record_uri, trim_pending: false, actions: Vec::new() }
    }

    /// Model giả: click 9 bật/tắt ô nhập (focus + giữ mở), click 8 bật/tắt ghép đôi (giữ mở, không ô nhập).
    struct HoldModel {
        kind: PanelKind,
        typing: bool,
        pairing: bool,
    }
    impl PanelModel for HoldModel {
        fn kind(&self) -> PanelKind {
            self.kind
        }
        fn rows(&self) -> Vec<Row> {
            vec![Row::Separator]
        }
        fn input(&mut self, i: PanelInput) -> Vec<Action> {
            if i == PanelInput::Click(WidgetId(9)) {
                self.typing = !self.typing;
            }
            if i == PanelInput::Click(WidgetId(8)) {
                self.pairing = !self.pairing;
            }
            vec![Action::WifiConnectNew { ssid: b"x".to_vec(), auth: auth(), password: Some("secret".into()) }]
        }
        fn focused_input(&self) -> Option<WidgetId> {
            self.typing.then_some(WidgetId(9))
        }
        fn holds_open(&self) -> bool {
            self.typing || self.pairing
        }
    }
    fn auth() -> windypill_core::panel::WifiAuth {
        windypill_core::panel::WifiAuth::Wpa2Psk
    }
    fn hold_model(panel: SysPanel) -> Box<dyn PanelModel> {
        Box::new(HoldModel { kind: panel.kind(), typing: false, pairing: false })
    }

    #[test]
    fn toggle_opens_switches_and_closes_to_expanded() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        assert_eq!(v.take(), vec![Call::Open(PanelKind::Volume, 3), Call::Focus(false), Call::Hold(false)]);
        p.toggle(SysPanel::Network, &mut v);
        assert_eq!(v.take(), vec![Call::Open(PanelKind::Network, 3), Call::Focus(false), Call::Hold(false)]);
        assert_eq!(p.open_kind(), Some(PanelKind::Network));
        assert!(!p.take_trim_pending(), "switching panels is not a close");
        p.toggle(SysPanel::Network, &mut v);
        assert_eq!(v.take(), vec![Call::Close(PillState::Expanded)]);
        assert_eq!(p.open_kind(), None);
        assert!(p.take_trim_pending());
        assert!(!p.take_trim_pending());
    }

    #[test]
    fn settings_link_opens_uri_and_closes() {
        OPENED.with(|o| o.borrow_mut().clear());
        for kind in [SysPanel::Volume, SysPanel::Battery, SysPanel::Network, SysPanel::Bluetooth] {
            let (mut p, mut v) = (panels(), FakeView::new());
            p.toggle(kind, &mut v);
            v.take();
            p.input(PanelInput::Click(PLACEHOLDER_LINK), &mut v);
            assert_eq!(v.take(), vec![Call::Close(PillState::Idle)]);
            assert_eq!(p.open_kind(), None);
        }
        let opened = OPENED.with(|o| o.borrow().clone());
        assert_eq!(
            opened,
            vec!["ms-settings:sound", "ms-settings:batterysaver", "ms-settings:network-wifi", "ms-settings:bluetooth"]
        );
    }

    #[test]
    fn other_input_refreshes_rows_and_syncs() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Battery, &mut v);
        v.take();
        p.input(PanelInput::Click(WidgetId(99)), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(3), Call::Focus(false), Call::Hold(false)]);
    }

    #[test]
    fn escape_closes_to_idle() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        v.take();
        p.input(PanelInput::Key(EditKey::Escape), &mut v);
        assert_eq!(v.take(), vec![Call::Close(PillState::Idle)]);
        assert_eq!(p.open_kind(), None);
        assert!(p.take_trim_pending());
    }

    #[test]
    fn island_close_drops_model_unless_stale() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        // Báo đóng cũ tới sau khi bảng này đã mở lại: giữ model.
        p.closed(&v);
        assert_eq!(p.open_kind(), Some(PanelKind::Volume));
        // Island đã đóng (rời chuột / toàn màn hình → vạch).
        v.state = PillState::Line;
        p.closed(&v);
        assert_eq!(p.open_kind(), None);
        assert!(p.take_trim_pending());
        // Không có bảng: không làm gì.
        p.closed(&v);
        assert!(!p.take_trim_pending());
    }

    #[test]
    fn input_without_panel_is_ignored() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.input(PanelInput::Click(PLACEHOLDER_LINK), &mut v);
        p.posted(1, Box::new(5u8), &mut v);
        assert!(v.take().is_empty());
    }

    #[test]
    fn focus_and_hold_follow_model() {
        let mut p = Panels { model: None, new_model: hold_model, open_uri: record_uri, trim_pending: false, actions: Vec::new() };
        let mut v = FakeView::new();
        p.toggle(SysPanel::Network, &mut v);
        v.take();
        p.input(PanelInput::Click(WidgetId(9)), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(1), Call::Focus(true), Call::Hold(true)]);
        assert!(!v.leave_elapsed(), "typing with focus holds the panel open");
        p.on_keyboard_focus(true, &mut v);
        assert!(v.take().is_empty());
        // Bảng không còn trên island (đã đóng, báo đóng chưa tới): không đụng island.
        v.state = PillState::Idle;
        p.on_keyboard_focus(false, &mut v);
        assert!(v.take().is_empty());
    }

    #[test]
    fn refused_focus_releases_typing_hold_so_leave_closes() {
        let mut p = Panels { model: None, new_model: hold_model, open_uri: record_uri, trim_pending: false, actions: Vec::new() };
        let mut v = FakeView::new();
        v.refuse = true;
        p.toggle(SysPanel::Network, &mut v);
        v.take();
        p.input(PanelInput::Click(WidgetId(9)), &mut v);
        // Windows từ chối: ô nhập không nhận phím → không giữ mở.
        assert_eq!(v.take(), vec![Call::Rows(1), Call::Focus(true), Call::Hold(false)]);
        // Island báo focus=false sau đó: vẫn không giữ.
        p.on_keyboard_focus(false, &mut v);
        assert_eq!(v.take(), vec![Call::Hold(false)]);
        // Rời chuột: island đóng, báo về Panels.
        assert!(v.leave_elapsed());
        p.closed(&v);
        assert_eq!(p.open_kind(), None);
        assert!(p.take_trim_pending());
    }

    #[test]
    fn refused_focus_keeps_pairing_hold() {
        let mut p = Panels { model: None, new_model: hold_model, open_uri: record_uri, trim_pending: false, actions: Vec::new() };
        let mut v = FakeView::new();
        v.refuse = true;
        p.toggle(SysPanel::Bluetooth, &mut v);
        p.input(PanelInput::Click(WidgetId(8)), &mut v);
        v.take();
        // Đang ghép đôi và ô PIN có focus nhưng Windows từ chối kích hoạt → không giữ (ô không nhận phím);
        // ô PIN thôi focus, chỉ còn ghép đôi → giữ.
        p.input(PanelInput::Click(WidgetId(9)), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(1), Call::Focus(true), Call::Hold(false)]);
        p.input(PanelInput::Click(WidgetId(9)), &mut v);
        assert_eq!(v.take(), vec![Call::Rows(1), Call::Focus(false), Call::Hold(true)]);
        // Island xoá hold (vd. từ chối kích hoạt lần trước) rồi báo focus=false: ghép đôi được giữ lại.
        v.hold = false;
        p.on_keyboard_focus(false, &mut v);
        assert_eq!(v.take(), vec![Call::Hold(true)]);
        assert!(!v.leave_elapsed());
    }

    fn customize(p: &mut Panels, v: &mut FakeView, saved: Appearance) {
        p.toggle_with(PanelKind::Customize, move || Box::new(CustomizeModel::new(saved)), v);
    }

    #[test]
    fn customize_preview_and_apply_reach_app() {
        let (mut p, mut v) = (panels(), FakeView::new());
        let saved = Appearance::default();
        customize(&mut p, &mut v, saved);
        assert_eq!(p.open_kind(), Some(PanelKind::Customize));
        assert!(p.take_actions().is_empty());
        p.input(PanelInput::Slide(customize::PILL_WIDTH, 1.0), &mut v);
        let wide = Appearance { pill_width_dip: 200.0, ..saved };
        assert_eq!(p.take_actions(), vec![Action::PreviewAppearance(wide)]);
        p.input(PanelInput::Click(customize::APPLY), &mut v);
        assert_eq!(p.take_actions(), vec![Action::SaveAppearance(wide)]);
        assert_eq!(p.open_kind(), Some(PanelKind::Customize), "apply keeps the panel open");
        // Đã áp dụng: đóng không trả về gì.
        p.toggle_with(PanelKind::Customize, || unreachable!(), &mut v);
        assert_eq!(v.take().last(), Some(&Call::Close(PillState::Expanded)));
        assert!(p.take_actions().is_empty());
    }

    #[test]
    fn customize_closed_unapplied_returns_saved_on_every_path() {
        let saved = Appearance { color: PillColor::Moss, ..Appearance::default() };
        let preview = |p: &mut Panels, v: &mut FakeView| {
            p.input(PanelInput::Slide(customize::OPACITY, 0.0), v);
            assert_eq!(p.take_actions().len(), 1);
        };
        let back = vec![Action::PreviewAppearance(saved)];

        // Rời chuột 800 ms: island đóng và báo.
        let (mut p, mut v) = (panels(), FakeView::new());
        customize(&mut p, &mut v, saved);
        preview(&mut p, &mut v);
        assert!(v.leave_elapsed());
        p.closed(&v);
        assert_eq!(p.take_actions(), back);
        assert!(p.take_trim_pending());

        // Đổi sang bảng hệ thống.
        let (mut p, mut v) = (panels(), FakeView::new());
        customize(&mut p, &mut v, saved);
        preview(&mut p, &mut v);
        p.toggle(SysPanel::Volume, &mut v);
        assert_eq!(p.take_actions(), back);
        assert_eq!(p.open_kind(), Some(PanelKind::Volume));

        // Esc.
        let (mut p, mut v) = (panels(), FakeView::new());
        customize(&mut p, &mut v, saved);
        preview(&mut p, &mut v);
        p.input(PanelInput::Key(EditKey::Escape), &mut v);
        assert_eq!(p.take_actions(), back);

        // Hoàn tác: xem trước lại giá trị đã lưu, bảng vẫn mở.
        let (mut p, mut v) = (panels(), FakeView::new());
        customize(&mut p, &mut v, saved);
        preview(&mut p, &mut v);
        p.input(PanelInput::Click(customize::REVERT), &mut v);
        assert_eq!(p.take_actions(), back);
        p.closed(&v);
        assert!(p.take_actions().is_empty(), "stale close report: panel still shown");
    }

    #[test]
    fn reopen_before_close_animation_cancels_trim() {
        let (mut p, mut v) = (panels(), FakeView::new());
        p.toggle(SysPanel::Volume, &mut v);
        p.toggle(SysPanel::Volume, &mut v);
        p.toggle(SysPanel::Volume, &mut v);
        assert!(!p.take_trim_pending(), "a panel is open again: no trim");
    }
}

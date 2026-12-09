//! Gợi ý khi rê: chữ nào ở đâu, hiện / tắt lúc nào, nằm chỗ nào.
use windypill_core::geometry::Rect;
use windypill_core::panel::bookmarks;
use windypill_core::panel::customize::{CustomizeModel, BRIGHTNESS, OPACITY};
use windypill_core::panel::dashboard::{MUSIC_NEXT, MUSIC_PLAY, MUSIC_PREV};
use windypill_core::panel::layout::{layout_panel, PanelLayout, ROW_DIP};
use windypill_core::panel::tips::{self, TipCmd, TipHover};
use windypill_core::panel::widgets::{BoardCell, Button, GroupCell, Row, Tile, Tone};
use windypill_core::panel::{PanelKind, PanelModel, WidgetId};

const W: i32 = 400;

fn tile(id: u32, title: &str) -> Tile {
    Tile { id: WidgetId(id), icon: String::new(), title: title.into(), subtitle: String::new(), live: false }
}

fn lay(rows: &[Row]) -> PanelLayout {
    layout_panel(rows, W, 1.0)
}

fn mid(r: Rect) -> (i32, i32) {
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

fn over(kind: PanelKind, rows: &[Row], l: &PanelLayout, id: WidgetId) -> Option<&'static str> {
    let (x, y) = mid(l.rect_of(id).unwrap());
    tips::at(kind, rows, l, (x, y), 0, 1.0).map(|t| t.text)
}

#[test]
fn a_tool_tile_explains_itself_but_plain_ones_and_groups_stay_quiet() {
    let group = GroupCell { id: WidgetId(3), name: "Hẹn giờ".into(), icons: vec![], live: false };
    let cells = vec![BoardCell::Tool(tile(1, "Giữ máy thức")), BoardCell::Tool(tile(2, "Bấm giờ")), BoardCell::Group(group)];
    let rows = [Row::Board { cells, plus: None }];
    let l = lay(&rows);
    assert_eq!(over(PanelKind::Dashboard, &rows, &l, WidgetId(1)), Some("Máy và màn hình không tự tắt"));
    assert_eq!(over(PanelKind::Dashboard, &rows, &l, WidgetId(2)), None);
    assert_eq!(over(PanelKind::Dashboard, &rows, &l, WidgetId(3)), None, "nhóm người dùng đặt trùng tên tool");
    let inside = [Row::TileGrid { tiles: vec![tile(1, "Giữ máy thức")], plus: None }];
    assert!(over(PanelKind::Dashboard, &inside, &lay(&inside), WidgetId(1)).is_some(), "trong nhóm cũng có");
}

#[test]
fn icon_only_controls_have_names() {
    let m = CustomizeModel::new(Default::default());
    let rows = m.rows();
    let l = lay(&rows);
    let sliders: Vec<_> = rows.iter().filter_map(|r| if let Row::Slider { id, icon, .. } = r { Some((*id, icon.0)) } else { None }).collect();
    assert_eq!(sliders.len(), 6);
    let mut names = Vec::new();
    for (track, icon) in sliders {
        let (r, i) = (l.rect_of(track).unwrap(), l.rect_of(icon).unwrap());
        // Cuộn tới đúng hàng rồi rê: rãnh và icon cùng một tên.
        let scroll = r.top;
        let t = tips::at(PanelKind::Customize, &rows, &l, (mid(r).0, 5), scroll, 1.0).expect("thanh trượt phải có tên");
        assert_eq!(tips::at(PanelKind::Customize, &rows, &l, (mid(i).0, 5), scroll, 1.0).unwrap().text, t.text);
        assert_eq!(t.rect.top, 0, "toạ độ khung nhìn, đã trừ cuộn");
        names.push((track, t.text));
    }
    assert!(names.contains(&(OPACITY, "Độ mờ")) && names.contains(&(BRIGHTNESS, "Độ sáng")));
    let b = |id| Button { id, label: "<svg/>".into(), enabled: true };
    let rows = [Row::Actions(vec![b(MUSIC_PREV), b(MUSIC_PLAY), b(MUSIC_NEXT)])];
    let l = lay(&rows);
    let got = [MUSIC_PREV, MUSIC_PLAY, MUSIC_NEXT].map(|id| over(PanelKind::Dashboard, &rows, &l, id).unwrap());
    assert_eq!(got, ["Bài trước", "Phát/Dừng", "Bài sau"]);
}

#[test]
fn the_same_id_in_another_panel_means_nothing() {
    let rows = [Row::Link { id: bookmarks::ADD, icon: String::new(), title: "Thêm từ clipboard".into() }];
    let l = lay(&rows);
    assert_eq!(over(PanelKind::Bookmarks, &rows, &l, bookmarks::ADD), Some("Copy link hoặc đường dẫn trước"));
    assert_eq!(over(PanelKind::Downloads, &rows, &l, bookmarks::ADD), None);
}

#[test]
fn headings_and_notes_have_tips_by_panel() {
    let head = |t: &str| Row::Header { title: t.into(), toggle: None };
    let note = |t: &str| Row::Status { text: t.into(), tone: Tone::Normal };
    let cases = [
        (PanelKind::Dashboard, head("Claude Code · 10:05"), Some("Đọc từ log trên máy, không gửi đi đâu")),
        (PanelKind::Dashboard, head("Hiệu chỉnh"), Some("Lấy hai số % ở mục Usage của Claude")),
        (PanelKind::Dashboard, head("Theo dự án"), Some("Bấm dự án để xem file nạp đầu phiên")),
        (PanelKind::Dashboard, head("Hẹn tắt máy sau"), Some("Vẫn tắt dù đã thoát WindyPill")),
        (PanelKind::Shutdown, head("Hẹn tắt máy"), Some("Vẫn tắt dù đã thoát WindyPill")),
        (PanelKind::Resize, head("Chỉnh ảnh"), Some("Luôn tạo file mới, ảnh gốc giữ nguyên")),
        (PanelKind::Customize, head("Thứ tự trang"), Some("Trang App luôn đứng đầu")),
        (PanelKind::Customize, head("Hiện ngày"), None),
        (PanelKind::Dashboard, note("Có file trên 200 dòng"), Some("File dài tốn token ở mọi phiên")),
        (PanelKind::Dashboard, note("Nhóm trống"), Some("Kéo một ô thả lên nhóm để thêm")),
        (PanelKind::Battery, note("Gói nguồn: High performance"), Some("Chỉ đổi được chế độ ở gói Balanced")),
        (PanelKind::Dashboard, note("Không có thông báo"), None),
    ];
    for (kind, row, want) in cases {
        let rows = [row];
        let got = tips::at(kind, &rows, &lay(&rows), (40, 10), 0, 1.0).map(|t| t.text);
        assert_eq!(got, want, "{rows:?}");
    }
}

#[test]
fn nothing_outside_the_rows() {
    let rows = [Row::Header { title: "Hiệu chỉnh".into(), toggle: None }];
    let l = lay(&rows);
    for at in [(40, -1), (40, ROW_DIP as i32), (-1, 10), (W, 10)] {
        assert!(tips::at(PanelKind::Dashboard, &rows, &l, at, 0, 1.0).is_none(), "{at:?}");
    }
}

#[test]
fn tips_are_one_short_line() {
    for (title, t) in tips::all() {
        assert!(t.chars().count() <= 60, "{t}");
        assert!(!t.ends_with('.') && !t.contains('—') && !t.contains("0x") && !t.contains("Chạm"), "{t}");
        assert!(title.is_empty() || !t.contains(title), "lặp lại tên: {t}");
    }
}

#[test]
fn shows_after_the_wait_and_survives_rebuilt_rows() {
    let mut h = TipHover::default();
    assert_eq!(h.point(Some("a")), TipCmd::Arm);
    assert_eq!(h.shown(), None);
    // Tool đang chạy dựng lại hàng mỗi giây: không đếm lại từ đầu.
    assert_eq!(h.point(Some("a")), TipCmd::Keep);
    h.elapsed();
    assert_eq!(h.shown(), Some("a"));
    assert_eq!(h.point(Some("a")), TipCmd::Keep);
    assert_eq!(h.shown(), Some("a"));
    assert_eq!(h.point(Some("b")), TipCmd::Arm, "sang mục khác: tắt, chờ lại");
    assert_eq!(h.shown(), None);
    assert_eq!(h.point(None), TipCmd::Cancel);
    h.elapsed();
    assert_eq!(h.shown(), None);
    assert_eq!(h.point(None), TipCmd::Keep, "lúc nghỉ không đụng timer");
}

#[test]
fn a_click_hides_it_until_the_pointer_leaves() {
    let mut h = TipHover::default();
    h.point(Some("a"));
    h.elapsed();
    assert_eq!(h.dismiss(), TipCmd::Cancel);
    assert_eq!(h.shown(), None);
    assert_eq!(h.point(Some("a")), TipCmd::Keep, "còn trên mục vừa bấm: không hiện lại");
    h.elapsed();
    assert_eq!(h.shown(), None);
    h.point(None);
    assert_eq!(h.point(Some("a")), TipCmd::Arm);
    h.elapsed();
    assert_eq!(h.shown(), Some("a"));
}

#[test]
fn sits_above_else_below_and_always_inside() {
    let area = Rect { left: 10, top: 40, right: 390, bottom: 360 };
    let cell = Rect { left: 160, top: 200, right: 230, bottom: 272 };
    assert_eq!(tips::place(cell, (200, 20), 4, area), Rect { left: 95, top: 176, right: 295, bottom: 196 });
    let top = Rect { top: 50, bottom: 86, ..cell };
    assert_eq!(tips::place(top, (200, 20), 4, area).top, 90);
    let left = Rect { left: 10, right: 80, ..cell };
    assert_eq!(tips::place(left, (200, 20), 4, area).left, 10);
    let right = Rect { left: 320, right: 390, ..cell };
    assert_eq!(tips::place(right, (200, 20), 4, area).right, 390);
    // Hàng rộng (tiêu đề): bám đầu chữ, không trôi ra giữa bảng.
    let row = Rect { left: 10, right: 390, ..cell };
    assert_eq!(tips::place(row, (200, 20), 4, area).left, 10);
    // Bảng thấp hơn cả hai chỗ: vẫn nằm trong.
    let low = Rect { left: 10, top: 40, right: 390, bottom: 76 };
    let r = tips::place(low, (200, 20), 4, low);
    assert!(r.top >= 40 && r.bottom <= 76);
}
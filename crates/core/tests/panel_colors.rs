use windypill_core::panel::colors::{value_id, ColorsModel, PICK};
use windypill_core::panel::layout::layout_panel;
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, PanelInput, PanelModel};
use windypill_core::screen_tools::Rgb;

const BLUE: Rgb = Rgb { r: 26, g: 43, b: 60 };

#[test]
fn rows_and_clicks() {
    let mut m = ColorsModel::new(&[BLUE]);
    assert!(matches!(&m.rows()[0], Row::Actions(b) if b[0].label == "Lấy màu"));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Color { values, .. } if values[0].1 == "1a2b3c")));
    assert_eq!(m.input(PanelInput::Click(PICK)), vec![Action::PickColor, Action::Close]);
    assert_eq!(m.input(PanelInput::Click(value_id(0, 1))), vec![Action::CopyColor("rgb(26, 43, 60)".into())]);
    assert!(m.input(PanelInput::Click(value_id(3, 0))).is_empty());
}

#[test]
fn empty_history_says_so() {
    assert!(ColorsModel::new(&[]).rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text == "Chưa lấy màu nào")));
}

#[test]
fn three_values_have_separate_hots_inside_the_row() {
    let rows = ColorsModel::new(&[BLUE, Rgb { r: 0, g: 0, b: 0 }]).rows();
    for scale in [1.0, 1.25, 1.75] {
        let width = (360.0 * scale) as i32;
        let l = layout_panel(&rows, width, scale);
        for row in 0..2 {
            let r: Vec<_> = (0..3).map(|f| l.rect_of(value_id(row, f)).expect("hot")).collect();
            assert!(r[0].left > 0 && r[2].right <= width);
            assert!(r[0].right <= r[1].left && r[1].right <= r[2].left);
        }
    }
}

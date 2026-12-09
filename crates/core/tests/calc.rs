use windypill_core::calc::evaluate;
use windypill_core::module::search::{build_results, FileState, Group, Target, WebEngine};

fn ev(q: &str) -> String {
    evaluate(q).unwrap_or_else(|| "none".to_owned())
}

#[test]
fn arithmetic_and_precedence() {
    assert_eq!(ev("12*45"), "540");
    assert_eq!(ev("2+3*4"), "14");
    assert_eq!(ev("(2+3)*4"), "20");
    assert_eq!(ev("10/4"), "2.5");
    assert_eq!(ev("3x4"), "12");
    assert_eq!(ev("2^10"), "1024");
    assert_eq!(ev("-5+2"), "-3");
    assert_eq!(ev("=1+1"), "2");
    assert_eq!(ev("1/3"), "0.333333333333");
    assert_eq!(ev("0.1+0.2"), "0.3");
}

#[test]
fn percent_like_a_pocket_calculator() {
    assert_eq!(ev("200+10%"), "220");
    assert_eq!(ev("200-10%"), "180");
    assert_eq!(ev("200*15%"), "30");
    assert_eq!(ev("50%"), "0.5");
}

#[test]
fn decimal_comma_and_thousands() {
    assert_eq!(ev("1,5*2"), "3");
    assert_eq!(ev("7,5/2"), "3,75");
    assert_eq!(ev("1.000.000*2"), "2000000");
    assert_eq!(ev("1.234,5+0,5"), "1235");
}

#[test]
fn things_that_are_not_sums() {
    for q in ["2024", "7-zip", "win10", "1.2.3", "5/0", "(1+2", "+", "", "a+1", "192.168.1.1", "12:30"] {
        assert_eq!(evaluate(q), None, "{q}");
    }
}

#[test]
fn search_puts_the_result_first() {
    let r = build_results("6*7", &[], &[], &[], &FileState::Done(Vec::new()), WebEngine::Google);
    assert_eq!(r[0].0, Group::Calc);
    assert_eq!(r[0].1[0].target, Target::Calc("42".to_owned()));
    assert_eq!(r[0].1[0].title, "= 42");
    let r = build_results("chrome", &[], &[], &[], &FileState::Done(Vec::new()), WebEngine::Google);
    assert!(r.iter().all(|(g, _)| *g != Group::Calc));
}

#[test]
fn web_addresses_are_recognised_but_file_names_are_not() {
    use windypill_core::module::search::as_url;
    assert_eq!(as_url("github.com/a?b=1").as_deref(), Some("https://github.com/a?b=1"));
    assert_eq!(as_url("localhost:3000").as_deref(), Some("http://localhost:3000"));
    assert_eq!(as_url("HTTP://x.local").as_deref(), Some("HTTP://x.local"));
    for q in ["readme.md", "a.txt", "1.2.3", "word", "hai chữ.com", "javascript:x", "c:\\a.com", "user@mail.com", ".com"] {
        assert_eq!(as_url(q), None, "{q}");
    }
    let r = build_results("claude.ai", &[], &[], &[], &FileState::Done(Vec::new()), WebEngine::Google);
    assert_eq!(r[0].0, Group::Address);
    assert_eq!(r[0].1[0].target, Target::Url("https://claude.ai".to_owned()));
}

#[test]
fn saved_bookmarks_show_up_in_dashboard_search() {
    use windypill_core::module::{ModuleLayout, SysSnapshot};
    use windypill_core::panel::bookmarks::parse;
    use windypill_core::panel::dashboard::DashboardModel;
    use windypill_core::panel::widgets::Row;
    use windypill_core::panel::{Action, EditKey, PanelInput, PanelModel};
    let mut m = DashboardModel::new(SysSnapshot::default(), ModuleLayout::default_core(), Vec::new(), true, true, false)
        .with_bookmarks(parse("Sổ chi tiêu | https://x.vn/sheet\n"));
    for c in "chi ti".chars() {
        m.input(PanelInput::Char(c));
    }
    assert!(m.rows().iter().any(|r| matches!(r, Row::Result { title, .. } if title == "Sổ chi tiêu")));
    assert!(m.input(PanelInput::Key(EditKey::Enter)).contains(&Action::OpenUrl("https://x.vn/sheet".to_owned())));
}
use windypill_core::ai::*;
use windypill_core::claude_context::{Context, ContextFile};
use windypill_core::claude_usage::*;
use windypill_core::panel::ai::{self, AiState};
use windypill_core::panel::dashboard::{DashboardModel, PageKind, PAGE_BACK};
use windypill_core::panel::widgets::Row;
use windypill_core::panel::{Action, EditKey, PanelInput, PanelModel};

fn line(id: &str, ts: &str, output: u64) -> String {
    format!(
        r#"{{"message":{{"id":"{id}","model":"claude-sonnet-5-5","role":"assistant","content":[{{"type":"text","text":"nói về \"input_tokens\":999"}}],"usage":{{"input_tokens":2,"cache_creation_input_tokens":100,"cache_read_input_tokens":1000,"output_tokens":{output},"cache_creation":{{"ephemeral_5m_input_tokens":5}}}}}},"requestId":"req_1","type":"assistant","timestamp":"{ts}","sessionId":"s1","isSidechain":false,"cwd":"E:\\Claude Code\\WDI"}}"#
    )
}

fn hit(ts: &str, reset: u64) -> String {
    format!(r#"{{"type":"assistant","timestamp":"{ts}","quotaLimits":{{"status":"rejected","resetsAt":{reset},"rateLimitType":"five_hour"}}}}"#)
}

fn at(ts: &str) -> u64 {
    parse_utc(ts).unwrap()
}

#[test]
fn utc_timestamps_and_labels() {
    assert_eq!(parse_utc("1970-01-01T00:00:00.000Z"), Some(0));
    assert_eq!(parse_utc("2000-03-01T00:00:00Z"), Some(951_868_800));
    assert_eq!(parse_utc("hỏng"), None);
    assert_eq!(day_label((at("2026-12-09T00:00:00Z") / 86_400) as i64), "09/12");
    assert_eq!(clock(at("2026-12-09T08:40:00Z"), 7 * 3600), "15:40");
    assert_eq!((left_text(38 * 60), left_text(5880), left_text(3 * 86_400)), ("38p".into(), "1g38p".into(), "3 ngày".into()));
}

#[test]
fn reads_numbers_model_session_and_ignores_text_inside_messages() {
    let e = parse_line(&line("msg_a", "2026-12-08T10:00:00Z", 50)).unwrap();
    assert_eq!(e.tokens, Tokens { input: 2, output: 50, cache_write: 100, cache_read: 1000 });
    assert_eq!((e.project.as_str(), e.key.as_str()), ("E:\\Claude Code\\WDI", "msg_a/req_1"));
    assert_eq!((e.model.as_str(), e.session.as_str(), e.sidechain), ("claude-sonnet-5-5", "s1", false));
    assert_eq!(model_name("claude-sonnet-5-5"), "Sonnet 5.5");
    assert_eq!(model_name("claude-haiku-4-5-20251001"), "Haiku 4.5");
    assert_eq!(model_name("khác"), "khác");
}

#[test]
fn keys_inside_tool_arguments_are_not_mistaken_for_the_line_fields() {
    let line = r#"{"parentUuid":null,"message":{"content":[{"type":"tool_use","input":{"cwd":"C:\\sai","timestamp":"2000-01-01T00:00:00Z","usage":{"input_tokens":999},"requestId":"x","type":"assistant","quotaLimits":{"status":"rejected"},"q":"}\"{"}}],"id":"msg_z","usage":{"output_tokens":3,"input_tokens":1}},"requestId":"req_9","type":"assistant","timestamp":"2026-12-08T10:00:00Z","cwd":"E:\\đúng"}"#;
    let e = parse_line(line).unwrap();
    assert_eq!(e.tokens, Tokens { input: 1, output: 3, cache_write: 0, cache_read: 0 });
    assert_eq!((e.key.as_str(), e.project.as_str()), ("msg_z/req_9", "E:\\đúng"));
    assert_eq!(parse_hit(line), None);
    // Dòng bị cắt dở không làm hỏng parser.
    for cut in (0..line.len()).filter(|i| line.is_char_boundary(*i)) {
        let _ = parse_line(&line[..cut]);
    }
}

#[test]
fn snapshot_splits_days_and_hours_and_counts_a_message_once() {
    let mut c = Collector::default();
    c.add_line(&line("msg_a", "2026-12-08T10:00:00Z", 10));
    c.add_line(&line("msg_a", "2026-12-08T10:00:01Z", 50));
    c.add_line(&line("msg_b", "2026-12-05T10:00:00Z", 8));
    c.add_line(&line("msg_old", "2026-11-01T10:00:00Z", 999));
    let s = c.snapshot(at("2026-12-08T12:00:00Z"), 0, &Calibration::default());
    assert_eq!((s.hours.len(), s.days.len()), (24, 7));
    assert_eq!(s.hours[10], 152);
    assert_eq!(s.days[6], ("08/12".to_owned(), 152));
    assert_eq!(s.days[3], ("05/12".to_owned(), 110));
    assert_eq!(s.models, vec![Share { name: "Sonnet 5.5".into(), path: String::new(), tokens: 262 }]);
    assert_eq!(s.projects[0].name, "WDI");
    assert_eq!(s.stats[0], ("90%".to_owned(), "đọc từ cache".to_owned()));
    assert_eq!(s.stats[2].0, "1");
    // Cửa sổ mở lúc 10:00, hết lúc 15:00; chưa từng bị chặn nên không có %.
    let five = &s.limits[0];
    assert_eq!((five.used, five.resets_at, five.pct()), (152, Some(at("2026-12-08T15:00:00Z")), None));
    assert_eq!(s.alert(), None);
}

#[test]
fn a_rejection_teaches_the_cap_and_later_windows_show_percent() {
    let reset = at("2026-12-06T12:00:00Z");
    let mut c = Collector::default();
    c.add_line(&line("a", "2026-12-06T08:00:00Z", 898));
    c.add_line(&hit("2026-12-06T09:00:00Z", reset));
    // Đang bị chặn: 100%.
    let blocked = c.snapshot(at("2026-12-06T09:30:00Z"), 0, &known(&c));
    assert_eq!((blocked.limits[0].blocked, blocked.limits[0].pct(), blocked.limits[0].resets_at), (true, Some(100), Some(reset)));
    // 4 + 20×898... đơn vị của một tin: (4×2 + 20×898 + 5×100) × 3 / 12 = 4617.
    let k = known(&c);
    assert_eq!(k.caps, vec![Cap { kind: "five_hour".into(), resets_at: reset, units: 4617, reading: false }]);
    // Cửa sổ sau: (8 + 20×818 + 500) / 4 = 4217 đơn vị = 91% mức trần đã học.
    c.add_line(&line("b", "2026-12-08T08:05:00Z", 818));
    let s = c.snapshot(at("2026-12-08T09:00:00Z"), 0, &k);
    assert_eq!((s.limits[0].pct(), s.limits[0].level(), s.limits[0].used), (Some(91), Level::Critical, 920));
    assert_eq!(s.alert(), Some(Alert { pct: 91, until: at("2026-12-08T13:00:00Z") }));
    // Hết cửa sổ: về 0, không còn chip.
    let later = c.snapshot(at("2026-12-08T14:00:00Z"), 0, &k);
    assert_eq!((later.limits[0].used, later.limits[0].resets_at, later.alert()), (0, None, None));
}

#[test]
fn units_weigh_output_and_model_and_ignore_cache_reads() {
    let t = Tokens { input: 100, output: 100, cache_write: 100, cache_read: 1_000_000 };
    assert_eq!((t.units("claude-sonnet-5-5"), t.units("claude-opus-5-5"), t.units("claude-haiku-5-5")), (725, 1208, 241));
}

#[test]
fn a_real_percentage_calibrates_the_window_and_wins_over_the_median() {
    let mut c = Collector::default();
    c.add_line(&line("a", "2026-12-08T08:00:00Z", 818));
    let now = at("2026-12-08T09:00:00Z");
    let end = at("2026-12-08T13:00:00Z");
    let reading = |pct| Reading { kind: "five_hour".into(), resets_at: end, at: now, pct };
    assert_eq!(c.cap_from(&reading(4)), None);
    let mut k = Calibration::default();
    k.merge(&[Cap { kind: "five_hour".into(), resets_at: 1, units: 99, reading: false }]);
    k.merge(&[c.cap_from(&reading(20)).unwrap()]);
    assert_eq!(c.snapshot(now, 0, &k).limits[0].pct(), Some(20));
    // Gõ lại số khác trong cùng cửa sổ: số mới thay số cũ.
    k.merge(&[c.cap_from(&reading(40)).unwrap()]);
    assert_eq!(c.snapshot(now, 0, &k).limits[0].pct(), Some(40));
}

#[test]
fn weekly_percent_needs_a_reset_time_and_repeats_every_seven_days() {
    let mut c = Collector::default();
    c.add_line(&line("a", "2026-12-08T08:00:00Z", 818));
    let now = at("2026-12-08T09:00:00Z");
    assert_eq!(c.snapshot(now, 0, &Calibration::default()).limits[1].label, "7 ngày");
    let mut k = Calibration { week_anchor: Some(at("2026-11-04T05:00:00Z")), ..Default::default() };
    let end = at("2026-12-09T05:00:00Z");
    assert_eq!(k.week_window(now), Some((at("2026-12-02T05:00:00Z"), end)));
    k.merge(&[c.cap_from(&Reading { kind: "seven_day".into(), resets_at: end, at: now, pct: 50 }).unwrap()]);
    let week = c.snapshot(now, 0, &k).limits[1].clone();
    assert_eq!((week.label.as_str(), week.pct(), week.resets_at), ("Tuần", Some(50), Some(end)));
    // Tuần sau: mức trần giữ nguyên, token đếm lại từ đầu.
    assert_eq!(c.snapshot(end + 3600, 0, &k).limits[1].pct(), Some(0));
    assert_eq!(Calibration::parse(&k.serialize()), k);
    assert_eq!(Calibration::parse("rác\n"), Calibration::default());
}

#[test]
fn cached_usage_from_the_config_file() {
    let config = r#"{"x":{"cachedUsageUtilization":1},"cachedUsageUtilization":{"fetchedAtMs":1793290598819,"accountUuid":"u","utilization":{"five_hour":{"utilization":52,"resets_at":"2026-10-29T19:39:59.548376+00:00"},"seven_day":{"utilization":7,"resets_at":"2026-11-04T04:59:59.548404+00:00"},"seven_day_opus":null}}}"#;
    let r = parse_cached(config);
    assert_eq!(r.len(), 2);
    assert_eq!(r[0], Reading { kind: "five_hour".into(), resets_at: at("2026-10-29T19:40:00Z"), at: 1_793_290_598, pct: 52 });
    assert_eq!((r[1].resets_at, r[1].pct), (at("2026-11-04T05:00:00Z"), 7));
    assert!(parse_cached("{}").is_empty());
}

#[test]
fn typed_percents_and_calibration_screen() {
    assert_eq!(ai::parse_percents("16 54"), (Some(16), Some(54)));
    assert_eq!(ai::parse_percents("16%"), (Some(16), None));
    assert_eq!(ai::parse_percents("- 54"), (None, Some(54)));
    assert_eq!(ai::parse_percents("2 150"), (None, None));
    let mut m = DashboardModel::new(Default::default(), windypill_core::module::ModuleLayout::default_core(), Vec::new(), false, false, false);
    m.input(PanelInput::ShowAi);
    let mut c = Collector::default();
    c.add_line(&line("a", "2026-12-08T10:00:00Z", 50));
    m.posted(ai::TAG_AI, Box::new(Some(c.snapshot(at("2026-12-08T12:00:00Z"), 0, &Calibration::default()))));
    m.input(PanelInput::Click(ai::CALIBRATE));
    assert_eq!(m.focused_input(), Some(ai::CALIBRATE_INPUT));
    assert!(m.input(PanelInput::Click(ai::CALIBRATE_SAVE)).is_empty());
    for ch in "16 54".chars() {
        m.input(PanelInput::Char(ch));
    }
    assert_eq!(m.input(PanelInput::Key(EditKey::Enter)), vec![Action::CalibrateAi(Some(16), Some(54))]);
    assert!(m.rows().iter().any(|r| matches!(r, Row::Meter { .. })));
}

fn known(c: &Collector) -> Calibration {
    let mut k = Calibration::default();
    k.merge(&c.learned());
    k
}
#[test]
fn page_shows_loading_then_snapshot_or_missing() {
    assert!(ai::page_rows(&AiState::Loading, None).iter().any(|r| matches!(r, Row::Status { text, .. } if text == "Đang đọc…")));
    assert!(!ai::page_rows(&AiState::Missing, None).iter().any(|r| matches!(r, Row::Meter { .. })));
    let mut c = Collector::default();
    c.add_line(&line("a", "2026-12-08T10:00:00Z", 50));
    let state = AiState::Ready(Box::new(c.snapshot(at("2026-12-08T12:00:00Z"), 0, &Calibration::default())));
    let rows = ai::page_rows(&state, Some(ai::hour_id(10)));
    assert_eq!(rows.iter().filter(|r| matches!(r, Row::Meter { .. })).count(), 2);
    assert!(rows.iter().any(|r| matches!(r, Row::Charts(c) if c[0].title == "10h · 152" && c[1].title == "7 ngày · 152")));
    assert!(rows.iter().any(|r| matches!(r, Row::Stats(s) if s.len() == 4)));
}

#[test]
fn claude_tile_page_project_context_and_back() {
    let mut m = DashboardModel::new(Default::default(), windypill_core::module::ModuleLayout::default_core(), Vec::new(), false, false, false);
    assert_eq!(m.input(PanelInput::ShowAi), vec![Action::LoadAi]);
    assert_eq!(m.page_kind(), PageKind::Ai);
    let mut c = Collector::default();
    c.add_line(&line("a", "2026-12-08T10:00:00Z", 50));
    m.posted(ai::TAG_AI, Box::new(Some(c.snapshot(at("2026-12-08T12:00:00Z"), 0, &Calibration::default()))));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Meter { .. })));
    let path = "E:\\Claude Code\\WDI".to_owned();
    assert_eq!(m.input(PanelInput::Click(ai::project_id(0))), vec![Action::LoadClaudeContext(path.clone())]);
    // Kết quả của dự án khác bị bỏ.
    m.posted(ai::TAG_CONTEXT, Box::new(Context { project: "E:\\khac".into(), ..Default::default() }));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text == "Đang đọc…")));
    let file = ContextFile { label: "CLAUDE.md (dự án)".into(), path: "E:\\app\\CLAUDE.md".into(), tokens: 1200, lines: 300 };
    m.posted(ai::TAG_CONTEXT, Box::new(Context { project: path, files: vec![file], ..Default::default() }));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Status { text, .. } if text == "Có file trên 200 dòng")));
    assert_eq!(
        m.input(PanelInput::Click(ai::file_id(0))),
        vec![Action::OpenPath { path: "E:\\app\\CLAUDE.md".into(), reveal: false }, Action::Close]
    );
    m.input(PanelInput::Click(PAGE_BACK));
    assert!(m.rows().iter().any(|r| matches!(r, Row::Meter { .. })));
}

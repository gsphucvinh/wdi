//! Trang AI của dashboard: dựng hàng từ `ai::AiSnapshot` (không biết nhà cung cấp là ai), và màn context của một
//! dự án (file nạp đầu phiên).

use super::widgets::{Button, Chart, Row, Tone};
use super::{Action, WidgetId};
use crate::ai::{clock, left_text, short, AiSnapshot, Level, Limit, Share};
use crate::claude_context::{Context, LONG_LINES};
use crate::claude_usage::MIN_READING_PCT;
use crate::glyphs::FILE_TEXT_SVG;

/// `Option<AiSnapshot>` đọc ở luồng phụ (`None` = không tìm thấy dữ liệu).
pub const TAG_AI: u32 = 0x0F10;
/// `Context` của dự án vừa bấm.
pub const TAG_CONTEXT: u32 = 0x0F11;

const BASE: u32 = 0xD_0000;
const HOUR: u32 = BASE;
const DAY: u32 = BASE + 0x100;
const MODEL: u32 = BASE + 0x200;
const PROJECT: u32 = BASE + 0x300;
const FILE: u32 = BASE + 0x400;
/// Số model liệt kê tối đa.
const MAX_MODELS: usize = 4;
/// Nút mở màn hiệu chỉnh, ô gõ và nút lưu của màn đó.
pub const CALIBRATE: WidgetId = WidgetId(BASE + 0x500);
pub const CALIBRATE_INPUT: WidgetId = WidgetId(BASE + 0x501);
pub const CALIBRATE_SAVE: WidgetId = WidgetId(BASE + 0x502);

/// `16 54` → (5 giờ 16%, tuần 54%); một số = chỉ 5 giờ; `- 54` = chỉ tuần. Số ngoài 5..=100 bị bỏ.
pub fn parse_percents(s: &str) -> (Option<u32>, Option<u32>) {
    let mut it = s.split_whitespace().map(|p| p.trim_end_matches('%').parse::<u32>().ok().filter(|v| (MIN_READING_PCT..=100).contains(v)));
    (it.next().flatten(), it.next().flatten())
}

/// Màn hiệu chỉnh (hàng quay lại do dashboard thêm); `input` là ô gõ.
pub fn calibrate_rows(input: Row) -> Vec<Row> {
    vec![
        Row::Header { title: "Hiệu chỉnh".to_owned(), toggle: None },
        input,
        Row::Actions(vec![Button { id: CALIBRATE_SAVE, label: "Lưu".to_owned(), enabled: true }]),
    ]
}

pub fn hour_id(i: usize) -> WidgetId {
    WidgetId(HOUR + i as u32)
}
pub fn day_id(i: usize) -> WidgetId {
    WidgetId(DAY + i as u32)
}
pub fn project_id(i: usize) -> WidgetId {
    WidgetId(PROJECT + i as u32)
}
pub fn file_id(i: usize) -> WidgetId {
    WidgetId(FILE + i as u32)
}

#[derive(Default)]
pub enum AiState {
    #[default]
    Loading,
    Ready(Box<AiSnapshot>),
    Missing,
}

fn note(text: impl Into<String>) -> Row {
    Row::Status { text: text.into(), tone: Tone::Normal }
}

fn meter(l: &Limit, s: &AiSnapshot) -> Row {
    let about = if l.estimated { "~" } else { "" };
    let value = match l.pct() {
        Some(_) if l.blocked => "100%".to_owned(),
        Some(p) => format!("{about}{p}%"),
        None => short(l.used),
    };
    let usage = format!("{} token", short(l.used));
    // Màu luôn kèm chữ.
    let left = match l.level() {
        _ if l.blocked => "⚠ Hết hạn mức".to_owned(),
        Level::Critical => format!("⚠ Sắp hết: {usage}"),
        Level::Warn => format!("⚠ Gần chạm: {usage}"),
        Level::Normal if l.share.is_none() && l.resets_at.is_none() && l.label == "7 ngày" => "Chưa rõ giờ reset tuần".to_owned(),
        // Số token đã nằm ở góc phải.
        Level::Normal if l.share.is_none() => "Chưa có %".to_owned(),
        Level::Normal => usage,
    };
    let right = l.resets_at.filter(|r| *r > s.read_at).map_or_else(String::new, |r| {
        // Reset xa hơn một ngày thì giờ trong ngày không đủ nghĩa.
        if r - s.read_at >= 86_400 {
            format!("Reset sau {}", left_text(r - s.read_at))
        } else {
            format!("Reset {} · còn {}", clock(r, s.utc_offset), left_text(r - s.read_at))
        }
    });
    Row::Meter {
        title: l.label.clone(),
        value,
        fraction: l.pct().map(|p| p.min(100) as f32 / 100.0),
        level: l.level(),
        left,
        right,
    }
}

fn charts(s: &AiSnapshot, hover: Option<WidgetId>) -> Row {
    let over = |base: u32, len: usize| hover.and_then(|h| h.0.checked_sub(base)).map(|i| i as usize).filter(|i| *i < len);
    let hours = Chart {
        title: match over(HOUR, s.hours.len()) {
            Some(i) => format!("{i}h · {}", short(s.hours[i])),
            None => format!("Hôm nay · {}", short(s.hours.iter().sum())),
        },
        bars: s.hours.iter().enumerate().map(|(i, v)| (hour_id(i), *v)).collect(),
        ticks: ["0h", "6h", "12h", "18h", "23h"].map(str::to_owned).to_vec(),
    };
    let days = Chart {
        title: match over(DAY, s.days.len()) {
            Some(i) => format!("{} · {}", s.days[i].0, short(s.days[i].1)),
            None => format!("{} ngày · {}", s.days.len(), short(s.days.iter().map(|d| d.1).sum())),
        },
        bars: s.days.iter().enumerate().map(|(i, d)| (day_id(i), d.1)).collect(),
        ticks: s.days.iter().map(|d| d.0.chars().take(2).collect()).collect(),
    };
    Row::Charts(vec![hours, days])
}

fn shares(rows: &mut Vec<Row>, title: &str, list: &[Share], base: u32) {
    let Some(top) = list.iter().map(|s| s.tokens).max().filter(|t| *t > 0) else { return };
    rows.push(note(title));
    rows.extend(list.iter().enumerate().map(|(i, s)| Row::Share {
        id: WidgetId(base + i as u32),
        name: s.name.clone(),
        value: short(s.tokens),
        fraction: s.tokens as f32 / top as f32,
        enabled: !s.path.is_empty(),
    }));
}

/// Hàng của trang AI; `hover` = cột đang rê chuột.
pub fn page_rows(state: &AiState, hover: Option<WidgetId>) -> Vec<Row> {
    let header = |title: String| Row::Header { title, toggle: None };
    match state {
        AiState::Loading => vec![header("AI".to_owned()), Row::Status { text: "Đang đọc…".to_owned(), tone: Tone::Busy }],
        AiState::Missing => vec![header("AI".to_owned()), note("Không có dữ liệu Claude Code")],
        AiState::Ready(s) => {
            let mut rows = vec![header(format!("{} · {}", s.provider, clock(s.read_at, s.utc_offset)))];
            rows.extend(s.limits.iter().map(|l| meter(l, s)));
            rows.push(Row::Actions(vec![Button { id: CALIBRATE, label: "Hiệu chỉnh".to_owned(), enabled: true }]));
            rows.push(charts(s, hover));
            if !s.stats.is_empty() {
                rows.push(Row::Stats(s.stats.clone()));
            }
            shares(&mut rows, "Theo model · 7 ngày", &s.models[..s.models.len().min(MAX_MODELS)], MODEL);
            shares(&mut rows, "Theo dự án", &s.projects, PROJECT);
            rows
        }
    }
}

/// Màn context của dự án `path` (hàng quay lại do dashboard thêm).
pub fn context_rows(path: &str, context: Option<&Context>) -> Vec<Row> {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let mut rows = vec![Row::Header { title: format!("Context: {name}"), toggle: None }];
    let Some(c) = context else {
        rows.push(Row::Status { text: "Đang đọc…".to_owned(), tone: Tone::Busy });
        return rows;
    };
    if c.files.is_empty() {
        rows.push(note("Không có CLAUDE.md hay bộ nhớ"));
    } else {
        rows.push(note(format!("Nạp đầu phiên: ~{} token", short(c.total_tokens()))));
    }
    rows.extend(c.files.iter().enumerate().map(|(i, f)| Row::Item {
        id: file_id(i),
        icon: FILE_TEXT_SVG.to_owned(),
        title: f.label.clone(),
        subtitle: Some(format!("~{} token · {} dòng", short(f.tokens), f.lines)),
        trailing: None,
        selected: false,
        enabled: true,
    }));
    if c.files.iter().any(|f| f.lines > LONG_LINES) {
        rows.push(Row::Status { text: format!("Có file trên {LONG_LINES} dòng"), tone: Tone::Error });
    }
    let mcp = if c.mcp { " · có .mcp.json" } else { "" };
    rows.push(note(format!("{} agent · {} skill · {} lệnh{mcp}", c.agents, c.skills, c.commands)));
    rows
}

/// Đường dẫn dự án của hàng vừa bấm.
pub fn clicked_project(state: &AiState, id: WidgetId) -> Option<String> {
    let AiState::Ready(s) = state else { return None };
    let i = id.0.checked_sub(PROJECT)? as usize;
    s.projects.get(i).filter(|p| !p.path.is_empty()).map(|p| p.path.clone())
}

/// Bấm file ở màn context: mở file.
pub fn clicked_file(context: Option<&Context>, id: WidgetId) -> Option<Vec<Action>> {
    let f = context?.files.get(id.0.checked_sub(FILE)? as usize)?;
    Some(vec![Action::OpenPath { path: f.path.clone(), reveal: false }, Action::Close])
}

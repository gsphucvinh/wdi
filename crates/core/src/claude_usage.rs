//! Token Claude Code đã dùng, đọc từ transcript JSONL trên máy (`~/.claude/projects`). Chỉ lấy con số, thời điểm,
//! tên model và thư mục dự án; không giữ nội dung hội thoại. Định dạng là nội bộ của Claude Code và có thể đổi: mọi
//! trường thiếu đều bị bỏ qua thay vì báo lỗi. Đây là bộ tính đầu tiên cho `ai::AiSnapshot`.

use std::collections::{HashMap, HashSet};

use crate::ai::{day_label, short, AiSnapshot, Limit, Share};

/// Số ngày thống kê (gồm hôm nay).
pub const WINDOW_DAYS: u64 = 7;
/// Số dự án liệt kê tối đa.
pub const MAX_PROJECTS: usize = 6;
const FIVE_HOURS: u64 = 5 * 3600;
const WEEK: u64 = 7 * 86_400;
/// Số lần bị chặn gần nhất dùng để suy ra mức trần.
const CAP_SAMPLES: usize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cache_write: u64,
    pub cache_read: u64,
}

impl Tokens {
    /// Token mới xử lý: vào, ra và ghi cache. Đọc cache để riêng vì lớn hơn nhiều lần và rẻ.
    pub fn fresh(self) -> u64 {
        self.input + self.output + self.cache_write
    }

    /// Đơn vị tính hạn mức: vào + 5×ra + 1,25×ghi cache, nhân hệ số model (Opus 5/3, Haiku 1/3); đọc cache không
    /// tính. Khớp các lần bị chặn và số thật của gói trên máy này trong khoảng ±5% (token thô lệch ±15%).
    pub fn units(self, model: &str) -> u64 {
        let thirds = if model.contains("opus") { 5 } else if model.contains("haiku") { 1 } else { 3 };
        (4 * self.input + 20 * self.output + 5 * self.cache_write) * thirds / 12
    }

    fn max(self, o: Tokens) -> Tokens {
        Tokens {
            input: self.input.max(o.input),
            output: self.output.max(o.output),
            cache_write: self.cache_write.max(o.cache_write),
            cache_read: self.cache_read.max(o.cache_read),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Id tin nhắn + id yêu cầu: một tin nhắn được ghi nhiều dòng với cùng số liệu.
    pub key: String,
    /// Giây Unix.
    pub at: u64,
    /// Đường dẫn dự án, cwd của phiên (rỗng nếu không biết).
    pub project: String,
    pub model: String,
    pub session: String,
    /// Tin của subagent (không tính vào context phiên chính).
    pub sidechain: bool,
    pub tokens: Tokens,
}

/// Một lần bị chặn vì hết hạn mức: loại cửa sổ (`five_hour`, `seven_day`), giờ reset, giờ bị chặn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub kind: String,
    pub resets_at: u64,
    pub at: u64,
}

/// Mức trần suy ra cho một cửa sổ, tính bằng `Tokens::units`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cap {
    pub kind: String,
    pub resets_at: u64,
    pub units: u64,
    /// Suy từ phần trăm thật (người dùng gõ hoặc Claude Code lưu), không phải từ lần bị chặn.
    pub reading: bool,
}

/// Phần trăm thật của một cửa sổ tại thời điểm `at`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub kind: String,
    pub resets_at: u64,
    pub at: u64,
    pub pct: u32,
}

/// Dưới mức này phần trăm làm tròn quá thô để suy ra mức trần.
pub const MIN_READING_PCT: u32 = 5;

fn span(kind: &str) -> u64 {
    if kind == "seven_day" { WEEK } else { FIVE_HOURS }
}

/// Những gì đã học, lưu giữa các lần chạy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calibration {
    pub caps: Vec<Cap>,
    /// Một mốc reset hạn mức tuần bất kỳ (lặp mỗi 7 ngày).
    pub week_anchor: Option<u64>,
}

impl Calibration {
    /// Gộp mức trần mới: mỗi cửa sổ một mục; số từ phần trăm thật thắng số suy từ lần bị chặn và mục mới thắng mục
    /// cũ; giữa hai lần bị chặn giữ số lớn (log cũ bị xoá thì đếm lại ra ít hơn).
    pub fn merge(&mut self, new: &[Cap]) {
        for c in new.iter().filter(|c| c.units > 0) {
            match self.caps.iter_mut().find(|o| o.kind == c.kind && o.resets_at == c.resets_at) {
                Some(old) if c.reading => *old = c.clone(),
                Some(old) if !old.reading => old.units = old.units.max(c.units),
                Some(_) => {}
                None => self.caps.push(c.clone()),
            }
        }
        self.caps.sort_by(|a, b| (a.resets_at, &a.kind).cmp(&(b.resets_at, &b.kind)));
        let skip = self.caps.len().saturating_sub(4 * CAP_SAMPLES);
        self.caps.drain(..skip);
    }

    /// Mức trần cho cửa sổ loại `kind` đang mở tới `resets_at`: số thật của chính cửa sổ đó nếu có; hạn mức tuần
    /// lấy lần gần nhất; còn lại lấy trung vị các cửa sổ gần đây.
    fn cap_of(&self, kind: &str, resets_at: Option<u64>) -> Option<u64> {
        let all: Vec<&Cap> = self.caps.iter().filter(|c| c.kind == kind).collect();
        if let Some(c) = all.iter().find(|c| c.reading && Some(c.resets_at) == resets_at) {
            return Some(c.units);
        }
        if kind == "seven_day" {
            return all.last().map(|c| c.units);
        }
        let mut t: Vec<u64> = all.iter().rev().take(CAP_SAMPLES).map(|c| c.units).collect();
        t.sort_unstable();
        match t.len() {
            0 => None,
            n => Some((t[(n - 1) / 2] + t[n / 2]) / 2),
        }
    }

    /// Cửa sổ tuần chứa `now` theo mốc đã biết.
    pub fn week_window(&self, now: u64) -> Option<(u64, u64)> {
        let phase = self.week_anchor? % WEEK;
        let start = now.checked_sub((now + WEEK - phase) % WEEK)?;
        Some((start, start + WEEK))
    }

    /// Mỗi dòng `loại giờ_reset đơn_vị nguồn`, và `week_anchor giờ`.
    pub fn serialize(&self) -> String {
        let anchor = self.week_anchor.map(|a| format!("week_anchor {a}\n")).unwrap_or_default();
        let caps: String = self.caps.iter().map(|c| format!("{} {} {} {}\n", c.kind, c.resets_at, c.units, u8::from(c.reading))).collect();
        anchor + &caps
    }

    pub fn parse(s: &str) -> Calibration {
        let mut out = Calibration::default();
        for line in s.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            match p[..] {
                ["week_anchor", at] => out.week_anchor = at.parse().ok(),
                [kind, resets_at, units, reading] => {
                    if let (Ok(resets_at), Ok(units)) = (resets_at.parse(), units.parse()) {
                        out.caps.push(Cap { kind: kind.to_owned(), resets_at, units, reading: reading == "1" });
                    }
                }
                _ => {}
            }
        }
        out
    }
}

/// Giờ reset có phần lẻ giây (`04:59:59.5`): làm tròn tới phút.
fn round_minute(at: u64) -> u64 {
    (at + 30) / 60 * 60
}

/// Mức sử dụng thật Claude Code lưu trong `~/.claude.json` (`cachedUsageUtilization`). Chỉ lấy phần trăm và giờ.
pub fn parse_cached(config: &str) -> Vec<Reading> {
    let Some(cached) = field(config, "cachedUsageUtilization") else { return Vec::new() };
    let at = number(cached, "fetchedAtMs") / 1000;
    let Some(utilization) = field(cached, "utilization") else { return Vec::new() };
    ["five_hour", "seven_day"]
        .into_iter()
        .filter_map(|kind| {
            let w = field(utilization, kind)?;
            let resets_at = round_minute(parse_utc(&string(w, "resets_at")?)?);
            let pct = field(w, "utilization")?.parse::<f64>().ok()?.round() as u32;
            Some(Reading { kind: kind.to_owned(), resets_at, at, pct })
        })
        .collect()
}

/// `claude-sonnet-5-5` → `Sonnet 5.5`; tên lạ giữ nguyên.
pub fn model_name(id: &str) -> String {
    let Some(rest) = id.strip_prefix("claude-") else { return id.to_owned() };
    let mut parts = rest.split('-');
    let family = parts.next().unwrap_or_default();
    let version: Vec<&str> = parts.take_while(|p| p.len() <= 2 && p.chars().all(|c| c.is_ascii_digit())).collect();
    let mut name: String = family.chars().take(1).flat_map(char::to_uppercase).chain(family.chars().skip(1)).collect();
    if !version.is_empty() {
        name = format!("{name} {}", version.join("."));
    }
    name
}
/// Giá trị thô của khoá `name` ở ĐÚNG cấp ngoài cùng của object JSON `obj`. Khoá trùng tên nằm sâu hơn (tham số
/// lệnh công cụ trong câu trả lời có thể có `cwd`, `timestamp`, `usage`) không được lấy nhầm.
fn field<'a>(obj: &'a str, name: &str) -> Option<&'a str> {
    let b = obj.as_bytes();
    // Vị trí sau dấu `"` đóng của chuỗi mở tại `i`.
    let skip_string = |mut i: usize| {
        i += 1;
        while i < b.len() && b[i] != b'"' {
            i += if b[i] == b'\\' { 2 } else { 1 };
        }
        (i + 1).min(b.len())
    };
    // Hết giá trị bắt đầu tại `i`: dấu `,` / `}` / `]` ngoài cùng.
    let value_end = |mut i: usize| {
        let mut depth = 0u32;
        while i < b.len() {
            match b[i] {
                b'"' => {
                    i = skip_string(i);
                    continue;
                }
                b'{' | b'[' => depth += 1,
                b'}' | b']' if depth > 0 => depth -= 1,
                b'}' | b']' | b',' if depth == 0 => break,
                _ => {}
            }
            i += 1;
        }
        i
    };
    let mut i = obj.find('{')? + 1;
    while i < b.len() {
        if b[i] != b'"' {
            if b[i] == b'}' {
                break;
            }
            i += 1;
            continue;
        }
        let key_end = skip_string(i);
        let colon = key_end + b.get(key_end..)?.iter().position(|c| *c == b':')?;
        let end = value_end(colon + 1);
        if obj.get(i + 1..key_end.saturating_sub(1)) == Some(name) {
            return obj.get(colon + 1..end).map(str::trim);
        }
        i = end + 1;
    }
    None
}

/// Số nguyên của khoá `name`; thiếu hay không phải số → 0.
fn number(obj: &str, name: &str) -> u64 {
    field(obj, name).and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Chuỗi của khoá `name`, đã bỏ escape đơn giản.
fn string(obj: &str, name: &str) -> Option<String> {
    let mut chars = field(obj, name)?.strip_prefix('"')?.strip_suffix('"')?.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' { chars.next()? } else { c });
    }
    Some(out)
}

/// `2026-12-08T11:54:31.095Z` → giây Unix.
pub fn parse_utc(s: &str) -> Option<u64> {
    let num = |from: usize, len: usize| s.get(from..from + len)?.parse::<i64>().ok();
    let (y, m, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    let (h, min, sec) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Số ngày từ 1970-01-01 (thuật toán days_from_civil của Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + min * 60 + sec).ok()
}

/// Một dòng transcript; `None` nếu không phải câu trả lời có số liệu token.
pub fn parse_line(line: &str) -> Option<Entry> {
    // Lọc rẻ trước khi duyệt JSON.
    if !line.contains("\"usage\"") || string(line, "type")? != "assistant" {
        return None;
    }
    let message = field(line, "message")?;
    let usage = field(message, "usage")?;
    let tokens = Tokens {
        input: number(usage, "input_tokens"),
        output: number(usage, "output_tokens"),
        cache_write: number(usage, "cache_creation_input_tokens"),
        cache_read: number(usage, "cache_read_input_tokens"),
    };
    if tokens == Tokens::default() {
        return None;
    }
    let at = parse_utc(&string(line, "timestamp")?)?;
    let id = string(message, "id").unwrap_or_default();
    let request = string(line, "requestId").unwrap_or_default();
    // Không có id nào: coi mỗi dòng là một lần riêng.
    let key = if id.is_empty() && request.is_empty() { format!("{at}:{}", tokens.output) } else { format!("{id}/{request}") };
    let project = string(line, "cwd").map(|p| p.trim_end_matches(['\\', '/']).to_owned()).unwrap_or_default();
    let model = string(message, "model").unwrap_or_default();
    let session = string(line, "sessionId").unwrap_or_default();
    let sidechain = field(line, "isSidechain") == Some("true");
    Some(Entry { key, at, project, model, session, sidechain, tokens })
}

/// Dòng báo bị chặn vì hết hạn mức.
pub fn parse_hit(line: &str) -> Option<Hit> {
    if !line.contains("\"quotaLimits\"") {
        return None;
    }
    let q = field(line, "quotaLimits")?;
    if string(q, "status")? != "rejected" {
        return None;
    }
    let kind = string(q, "rateLimitType")?;
    let resets_at = number(q, "resetsAt");
    let at = parse_utc(&string(line, "timestamp")?)?;
    (resets_at > 0).then_some(Hit { kind, resets_at, at })
}

/// Gom các dòng đã đọc, bỏ trùng theo `key`.
#[derive(Default)]
pub struct Collector {
    seen: HashMap<String, Entry>,
    /// (loại, giờ reset) → lần bị chặn đầu tiên.
    hits: HashMap<(String, u64), u64>,
}

impl Collector {
    pub fn add_line(&mut self, line: &str) {
        if let Some(h) = parse_hit(line) {
            let at = self.hits.entry((h.kind, h.resets_at)).or_insert(h.at);
            *at = (*at).min(h.at);
        }
        let Some(e) = parse_line(line) else { return };
        match self.seen.get_mut(&e.key) {
            // Dòng sau của cùng tin nhắn có thể mang số đầu ra lớn hơn.
            Some(old) => old.tokens = old.tokens.max(e.tokens),
            None => {
                self.seen.insert(e.key.clone(), e);
            }
        }
    }

    /// Bỏ mọi thứ trước `before` (giữ bộ nhớ nhỏ khi app chạy lâu).
    pub fn prune(&mut self, before: u64) {
        self.seen.retain(|_, e| e.at >= before);
        self.hits.retain(|(_, resets_at), _| *resets_at >= before);
    }

    /// (token mới, đơn vị hạn mức) trong khoảng thời gian.
    fn between(&self, from: u64, to: u64) -> (u64, u64) {
        self.seen
            .values()
            .filter(|e| e.at >= from && e.at <= to)
            .fold((0, 0), |(f, u), e| (f + e.tokens.fresh(), u + e.tokens.units(&e.model)))
    }

    /// Mức trần suy ra từ một phần trăm thật; `None` nếu quá nhỏ, ngoài cửa sổ hoặc log không có gì.
    pub fn cap_from(&self, r: &Reading) -> Option<Cap> {
        let start = r.resets_at.checked_sub(span(&r.kind))?;
        if r.pct < MIN_READING_PCT || r.pct > 100 || r.at < start || r.at > r.resets_at {
            return None;
        }
        let units = self.between(start, r.at).1 * 100 / u64::from(r.pct);
        (units > 0).then(|| Cap { kind: r.kind.clone(), resets_at: r.resets_at, units, reading: true })
    }

    /// Mức trần suy ra từ các lần bị chặn đang có trong bộ nhớ.
    pub fn learned(&self) -> Vec<Cap> {
        self.hits
            .iter()
            .map(|((kind, resets_at), at)| Cap {
                kind: kind.clone(),
                resets_at: *resets_at,
                units: self.between(resets_at.saturating_sub(span(kind)), *at).1,
                reading: false,
            })
            .filter(|c| c.units > 0)
            .collect()
    }

    /// Giờ reset đang chặn loại `kind`.
    fn blocked_until(&self, kind: &str, now: u64) -> Option<u64> {
        self.hits.keys().filter(|(k, r)| k == kind && *r > now).map(|(_, r)| *r).max()
    }

    /// Cửa sổ 5 giờ đang mở: (bắt đầu, hết). Cửa sổ mở ở tin đầu tiên sau cửa sổ trước (làm tròn xuống 10 phút);
    /// lần bị chặn cho biết đúng giờ reset thì theo nó.
    pub fn five_hour_window(&self, now: u64) -> Option<(u64, u64)> {
        let resets: Vec<u64> = self.hits.keys().filter(|(k, _)| k == "five_hour").map(|(_, r)| *r).collect();
        let mut times: Vec<u64> = self.seen.values().map(|e| e.at).filter(|t| *t <= now).collect();
        times.sort_unstable();
        let mut window: Option<(u64, u64)> = None;
        for at in times {
            if let Some(r) = resets.iter().copied().find(|r| at < *r && at + FIVE_HOURS >= *r) {
                window = Some((r - FIVE_HOURS, r));
            } else if window.is_none_or(|(_, end)| at >= end) {
                let start = at - at % 600;
                window = Some((start, start + FIVE_HOURS));
            }
        }
        if let Some(r) = self.blocked_until("five_hour", now) {
            return Some((r.saturating_sub(FIVE_HOURS), r));
        }
        window.filter(|(_, end)| *end > now)
    }

    /// `now`: bây giờ (giây Unix); `utc_offset`: lệch giờ máy; `known`: hiệu chỉnh đã lưu gộp với mới học.
    pub fn snapshot(&self, now: u64, utc_offset: i64, known: &Calibration) -> AiSnapshot {
        let local_day = |at: u64| (at as i64 + utc_offset).div_euclid(86_400);
        let today = local_day(now);
        let first = today - (WINDOW_DAYS as i64 - 1);
        let mut hours = vec![0u64; 24];
        let mut days: Vec<(String, u64)> = (first..=today).map(|d| (day_label(d), 0)).collect();
        let mut models: HashMap<String, u64> = HashMap::new();
        let mut projects: HashMap<&str, u64> = HashMap::new();
        let mut sessions: HashSet<&str> = HashSet::new();
        let (mut read, mut sent) = (0u64, 0u64);
        let mut latest: Option<&Entry> = None;
        for e in self.seen.values() {
            let day = local_day(e.at);
            if day < first || day > today {
                continue;
            }
            let n = e.tokens.fresh();
            days[(day - first) as usize].1 += n;
            if day == today {
                hours[((e.at as i64 + utc_offset).rem_euclid(86_400) / 3600) as usize] += n;
                if !e.session.is_empty() {
                    sessions.insert(&e.session);
                }
            }
            if !e.model.is_empty() {
                *models.entry(model_name(&e.model)).or_default() += n;
            }
            *projects.entry(e.project.as_str()).or_default() += n;
            read += e.tokens.cache_read;
            sent += e.tokens.input + e.tokens.cache_write + e.tokens.cache_read;
            if !e.sidechain && latest.is_none_or(|l| (e.at, &e.key) > (l.at, &l.key)) {
                latest = Some(e);
            }
        }

        let percent = |units: u64, cap: Option<u64>| cap.filter(|c| *c > 0).map(|c| (units.saturating_mul(100) / c).min(999) as u32);
        let window = self.five_hour_window(now);
        let (used, units) = window.map_or((0, 0), |(start, _)| self.between(start, now));
        let five = Limit {
            label: "Cửa sổ 5 giờ".to_owned(),
            used,
            share: percent(units, known.cap_of("five_hour", window.map(|w| w.1))),
            resets_at: window.map(|w| w.1),
            estimated: true,
            blocked: self.blocked_until("five_hour", now).is_some(),
        };
        let blocked_week = self.blocked_until("seven_day", now);
        // Không biết giờ reset tuần thì chỉ hiện tổng 7 ngày, không có %.
        let week = match known.week_window(now) {
            Some((start, end)) => {
                let (used, units) = self.between(start, now);
                Limit {
                    label: "Tuần".to_owned(),
                    used,
                    share: percent(units, known.cap_of("seven_day", Some(end))),
                    resets_at: Some(blocked_week.unwrap_or(end)),
                    estimated: true,
                    blocked: blocked_week.is_some(),
                }
            }
            None => Limit {
                label: "7 ngày".to_owned(),
                used: days.iter().map(|d| d.1).sum(),
                share: None,
                resets_at: blocked_week,
                estimated: true,
                blocked: blocked_week.is_some(),
            },
        };

        let blocked_count = self.hits.values().filter(|at| local_day(**at) >= first).count();
        let mut stats = Vec::new();
        if sent > 0 {
            stats.push((format!("{}%", read * 100 / sent), "đọc từ cache".to_owned()));
        }
        if let Some(e) = latest {
            let context = e.tokens.input + e.tokens.cache_write + e.tokens.cache_read;
            stats.push((short(context), "context mới nhất".to_owned()));
        }
        stats.push((sessions.len().to_string(), "phiên hôm nay".to_owned()));
        stats.push((blocked_count.to_string(), "lần bị chặn".to_owned()));

        let ranked = |mut v: Vec<Share>| {
            v.retain(|s| s.tokens > 0);
            v.sort_by(|a, b| b.tokens.cmp(&a.tokens).then_with(|| (&a.name, &a.path).cmp(&(&b.name, &b.path))));
            v
        };
        let models = ranked(models.into_iter().map(|(name, tokens)| Share { name, path: String::new(), tokens }).collect());
        let mut projects = ranked(
            projects
                .into_iter()
                .map(|(path, tokens)| {
                    let name = path.rsplit(['\\', '/']).next().filter(|n| !n.is_empty()).unwrap_or("Không rõ");
                    Share { name: name.to_owned(), path: path.to_owned(), tokens }
                })
                .collect(),
        );
        projects.truncate(MAX_PROJECTS);
        AiSnapshot {
            provider: "Claude Code".to_owned(),
            read_at: now,
            utc_offset,
            limits: vec![five, week],
            hours,
            days,
            models,
            projects,
            stats,
        }
    }
}
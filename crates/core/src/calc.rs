//! Máy tính của ô tìm: `+ - * / ^`, ngoặc, `x × ÷`, và `%` kiểu máy tính cầm tay (`200+10%` = 220).
//! Dấu `.` hoặc `,` đều là dấu thập phân (một số có nhiều dấu cùng loại thì đó là dấu phân nhóm nghìn).

/// Dài hơn thì không phải phép tính (và chặn đệ quy sâu).
const MAX_LEN: usize = 80;

struct Parser<'a> {
    s: &'a [char],
    at: usize,
    /// Đã gặp ít nhất một phép toán hai ngôi hoặc `%`: số trơ trọi không tính là phép tính.
    operated: bool,
}

#[derive(Clone, Copy)]
struct Value {
    n: f64,
    /// Viết dạng `b%` đứng riêng: cộng / trừ thì tính theo vế trái.
    percent: bool,
}

impl Parser<'_> {
    fn peek(&mut self) -> Option<char> {
        while self.s.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
        self.s.get(self.at).copied()
    }

    fn eat(&mut self, set: &[char]) -> Option<char> {
        let c = self.peek().filter(|c| set.contains(c))?;
        self.at += 1;
        Some(c)
    }

    fn sum(&mut self) -> Option<f64> {
        let mut left = self.product()?.n;
        while let Some(op) = self.eat(&['+', '-', '−']) {
            self.operated = true;
            let right = self.product()?;
            let step = if right.percent { left * right.n } else { right.n };
            left = if op == '+' { left + step } else { left - step };
        }
        Some(left)
    }

    fn product(&mut self) -> Option<Value> {
        let mut left = self.signed()?;
        while let Some(op) = self.eat(&['*', '/', 'x', 'X', '×', '÷']) {
            self.operated = true;
            let right = self.signed()?.n;
            let n = if matches!(op, '/' | '÷') { left.n / right } else { left.n * right };
            left = Value { n, percent: false };
        }
        Some(left)
    }

    fn signed(&mut self) -> Option<Value> {
        match self.eat(&['-', '−', '+']) {
            Some('+') => self.signed(),
            Some(_) => self.signed().map(|v| Value { n: -v.n, ..v }),
            None => self.power(),
        }
    }

    fn power(&mut self) -> Option<Value> {
        let base = self.atom()?;
        if self.eat(&['^']).is_none() {
            return Some(base);
        }
        self.operated = true;
        let exp = self.signed()?.n;
        Some(Value { n: base.n.powf(exp), percent: false })
    }

    fn atom(&mut self) -> Option<Value> {
        let n = if self.eat(&['(']).is_some() {
            let n = self.sum()?;
            self.eat(&[')'])?;
            n
        } else {
            self.number()?
        };
        if self.eat(&['%']).is_some() {
            self.operated = true;
            return Some(Value { n: n / 100.0, percent: true });
        }
        Some(Value { n, percent: false })
    }

    fn number(&mut self) -> Option<f64> {
        self.peek()?;
        let start = self.at;
        while self.s.get(self.at).is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | ',')) {
            self.at += 1;
        }
        let raw: String = self.s[start..self.at].iter().collect();
        let (dots, commas) = (raw.matches('.').count(), raw.matches(',').count());
        let plain = match (dots, commas) {
            (0, 0) => raw,
            (1, 0) => raw,
            (0, 1) => raw.replace(',', "."),
            (_, 0) => grouped(&raw, '.')?,
            (0, _) => grouped(&raw, ',')?,
            // Cả hai: dấu đứng sau cùng là thập phân.
            _ => {
                let (group, dec) = if raw.rfind('.') > raw.rfind(',') { (',', '.') } else { ('.', ',') };
                let (int, frac) = raw.split_once(dec)?;
                format!("{}.{frac}", grouped(int, group)?)
            }
        };
        plain.parse().ok()
    }
}

/// `1.234.567` → `1234567`; nhóm sai độ dài thì không phải số.
fn grouped(raw: &str, sep: char) -> Option<String> {
    let mut parts = raw.split(sep);
    let first = parts.next()?;
    if first.is_empty() || first.len() > 3 {
        return None;
    }
    let mut out = first.to_owned();
    for p in parts {
        if p.len() != 3 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out.push_str(p);
    }
    Some(out)
}

/// Tối đa 12 chữ số có nghĩa, bỏ số 0 thừa.
fn format(n: f64) -> String {
    if n == 0.0 {
        return "0".to_owned();
    }
    let digits = n.abs().log10().floor() as i32 + 1;
    if !(-8..=15).contains(&digits) {
        return format!("{n:e}");
    }
    let decimals = usize::try_from(12 - digits).unwrap_or(0);
    let text = format!("{n:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// Kết quả của `query` nếu cả chuỗi là một phép tính; `None` khi không phải (tên app, số trơ, chia cho 0…).
/// Dấu `=` ở đầu hoặc cuối được bỏ qua. Kết quả dùng `,` thập phân nếu người gõ dùng `,`.
pub fn evaluate(query: &str) -> Option<String> {
    let text = query.trim().trim_start_matches('=').trim_end_matches('=');
    let chars: Vec<char> = text.chars().collect();
    if chars.len() > MAX_LEN {
        return None;
    }
    let mut p = Parser { s: &chars, at: 0, operated: false };
    let n = p.sum()?;
    if p.peek().is_some() || !p.operated || !n.is_finite() {
        return None;
    }
    let out = format(n);
    Some(if text.contains(',') { out.replace('.', ",") } else { out })
}

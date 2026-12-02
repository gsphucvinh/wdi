//! Đếm số lần mở app / chuyển cửa sổ để xếp hạng kết quả tìm (chỉ lưu cục bộ, không gửi đi đâu).
//! Định dạng văn bản: mỗi dòng `"{số lần}\t{khoá}"`. Giữ tối đa `MAX_ENTRIES` khoá (bỏ khoá ít dùng nhất).

use std::collections::HashMap;

pub const MAX_ENTRIES: usize = 400;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    counts: HashMap<String, u32>,
}

impl Usage {
    pub fn new() -> Self {
        Self::default()
    }

    /// Đọc từ văn bản; dòng hỏng bị bỏ qua.
    pub fn parse(text: &str) -> Self {
        let mut counts = HashMap::new();
        for line in text.lines() {
            let Some((n, key)) = line.split_once('\t') else { continue };
            let (Ok(n), false) = (n.trim().parse::<u32>(), key.is_empty()) else { continue };
            counts.insert(key.to_owned(), n);
        }
        Self { counts }
    }

    /// Văn bản lưu (khoá sắp theo số lần giảm dần rồi theo tên, để kết quả ổn định).
    pub fn serialize(&self) -> String {
        let mut v: Vec<(&String, &u32)> = self.counts.iter().collect();
        v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        v.into_iter().map(|(k, n)| format!("{n}\t{k}\n")).collect()
    }

    pub fn count(&self, key: &str) -> u32 {
        self.counts.get(key).copied().unwrap_or(0)
    }

    /// Tăng một lần. Khoá có tab / xuống dòng hay rỗng bị bỏ qua (không phá định dạng lưu).
    pub fn bump(&mut self, key: &str) {
        if key.is_empty() || key.contains(['\t', '\n', '\r']) {
            return;
        }
        let e = self.counts.entry(key.to_owned()).or_insert(0);
        *e = e.saturating_add(1);
        if self.counts.len() > MAX_ENTRIES {
            // Bỏ khoá ít dùng nhất (hoà thì theo tên), trừ khoá vừa tăng.
            if let Some(victim) = self
                .counts
                .iter()
                .filter(|(k, _)| k.as_str() != key)
                .min_by(|a, b| a.1.cmp(b.1).then(a.0.cmp(b.0)))
                .map(|(k, _)| k.clone())
            {
                self.counts.remove(&victim);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.counts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }
}

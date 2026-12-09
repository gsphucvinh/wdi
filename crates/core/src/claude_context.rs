//! Cấu trúc context Claude Code của một dự án: file nạp ngay đầu phiên (CLAUDE.md các cấp, bộ nhớ) kèm số
//! token ước tính, và số agent / skill / lệnh. Chỉ giữ con số và đường dẫn, không giữ nội dung.

/// CLAUDE.md dài hơn mức này (dòng) thì nên rút gọn.
pub const LONG_LINES: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextFile {
    /// Tên ngắn để hiện, vd. `CLAUDE.md (toàn cục)`.
    pub label: String,
    pub path: String,
    pub tokens: u64,
    pub lines: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// Đường dẫn dự án.
    pub project: String,
    pub files: Vec<ContextFile>,
    pub agents: usize,
    pub skills: usize,
    pub commands: usize,
    /// Có `.mcp.json` ở gốc dự án.
    pub mcp: bool,
}

impl Context {
    pub fn total_tokens(&self) -> u64 {
        self.files.iter().map(|f| f.tokens).sum()
    }
}

/// Ước tính (token, dòng) của một file văn bản: khoảng 4 ký tự một token.
pub fn estimate(text: &str) -> (u64, usize) {
    ((text.chars().count() as u64).div_ceil(4), text.lines().count())
}

/// Tên thư mục Claude Code đặt cho dự án ở `~/.claude/projects`: ký tự không phải chữ / số ASCII thành `-`.
pub fn project_dir_name(project: &str) -> String {
    project.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

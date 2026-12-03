//! Trang Tiện ích: một dãy món theo thứ tự người dùng, mỗi món là ô lẻ hoặc nhóm (folder 1×1).
//! Lưu một chuỗi `wifi;Audio=audioout,audioin;pin` ở `HKCU\Software\WindyPill` giá trị `ToolBoard`.

use super::registry::{ModuleId, CORE};

/// Số ký tự tối đa của tên nhóm.
pub const GROUP_NAME_MAX: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolGroup {
    pub name: String,
    pub tiles: Vec<ModuleId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardItem {
    Tool(ModuleId),
    Group(ToolGroup),
}

/// Chỉ một món: ô tiện ích (lẻ hay trong nhóm) hoặc nhóm thứ `n` (đếm theo thứ tự trên lưới).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardKey {
    Tool(ModuleId),
    Group(usize),
}

/// Chỗ thả khi kéo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardDrop {
    /// Giữa một món: ô lẻ → tạo nhóm; nhóm → vào nhóm.
    Onto(BoardKey),
    Before(BoardKey),
    After(BoardKey),
    /// Vùng trống: về cuối lưới.
    End,
    /// Ra khỏi nhóm đang chứa.
    Out,
}

/// Lệnh về nhóm (menu chuột phải khối nhóm hoặc vùng trống).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupCmd {
    New,
    Rename,
    /// Giải tán: tiện ích về lưới tại chỗ nhóm.
    Delete,
}

/// Tên hợp lệ: bỏ ký tự phân cách, cắt khoảng trắng, tối đa `GROUP_NAME_MAX` ký tự; rỗng → `None`.
fn clean(name: &str) -> Option<String> {
    let s: String = name.chars().filter(|c| !matches!(c, '=' | ';') && !c.is_control()).collect();
    let s: String = s.trim().chars().take(GROUP_NAME_MAX).collect();
    let s = s.trim_end().to_owned();
    (!s.is_empty()).then_some(s)
}

fn known(id: &str) -> Option<ModuleId> {
    CORE.iter().find(|k| k.0 == id.trim()).copied()
}

/// Định danh ổn định qua các lần sửa (thứ tự nhóm đổi khi chèn / bớt): tên nhóm không trùng nhau.
#[derive(Clone)]
enum Anchor {
    Tool(ModuleId),
    Group(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolBoard {
    items: Vec<BoardItem>,
    /// Đọc từ chuỗi `ToolGroups` bản cũ: ô lẻ còn thiếu xếp trước các nhóm.
    legacy: bool,
}

impl ToolBoard {
    pub fn items(&self) -> &[BoardItem] {
        &self.items
    }

    pub fn groups(&self) -> impl Iterator<Item = &ToolGroup> {
        self.items.iter().filter_map(|i| match i {
            BoardItem::Group(g) => Some(g),
            BoardItem::Tool(_) => None,
        })
    }

    pub fn group(&self, n: usize) -> Option<&ToolGroup> {
        self.groups().nth(n)
    }

    pub fn names(&self) -> Vec<String> {
        self.groups().map(|g| g.name.clone()).collect()
    }

    /// Nhóm đang chứa ô.
    pub fn group_of(&self, id: ModuleId) -> Option<usize> {
        self.groups().position(|g| g.tiles.contains(&id))
    }

    fn contains(&self, id: ModuleId) -> bool {
        self.group_of(id).is_some() || self.items.contains(&BoardItem::Tool(id))
    }

    /// Vị trí (trong `items`) của nhóm thứ `n`.
    fn group_index(&self, n: usize) -> Option<usize> {
        self.items.iter().enumerate().filter(|(_, i)| matches!(i, BoardItem::Group(_))).nth(n).map(|(i, _)| i)
    }

    fn group_mut(&mut self, n: usize) -> Option<&mut ToolGroup> {
        let i = self.group_index(n)?;
        match &mut self.items[i] {
            BoardItem::Group(g) => Some(g),
            BoardItem::Tool(_) => None,
        }
    }

    /// Khớp với danh sách ô đang ghim: bỏ ô không còn ghim, thêm ô mới ghim vào cuối.
    pub fn sync(&mut self, pinned: &[ModuleId]) -> bool {
        let before = self.items.clone();
        self.items.retain(|i| !matches!(i, BoardItem::Tool(id) if !pinned.contains(id)));
        for i in &mut self.items {
            if let BoardItem::Group(g) = i {
                g.tiles.retain(|id| pinned.contains(id));
            }
        }
        let missing: Vec<BoardItem> = pinned.iter().filter(|id| !self.contains(**id)).map(|id| BoardItem::Tool(*id)).collect();
        if std::mem::take(&mut self.legacy) {
            self.items.splice(0..0, missing);
        } else {
            self.items.extend(missing);
        }
        before != self.items
    }

    /// Gỡ ô khỏi chỗ đang đứng (lẻ hoặc trong nhóm).
    fn take(&mut self, id: ModuleId) {
        self.items.retain(|i| *i != BoardItem::Tool(id));
        for i in &mut self.items {
            if let BoardItem::Group(g) = i {
                g.tiles.retain(|t| *t != id);
            }
        }
    }

    fn default_name(&self) -> String {
        let names = self.names();
        (1..).map(|n| format!("Nhóm {n}")).find(|c| !names.contains(c)).unwrap_or_default()
    }

    /// Tạo nhóm tên mặc định chứa `tools`, đứng tại chỗ ô lẻ đầu tiên của `tools` (không có thì cuối lưới).
    /// Trả số thứ tự nhóm mới.
    pub fn new_group(&mut self, tools: &[ModuleId]) -> usize {
        let name = self.default_name();
        let at = tools.first().and_then(|id| match self.group_of(*id) {
            Some(n) => self.group_index(n).map(|i| i + 1),
            None => self.items.iter().position(|i| *i == BoardItem::Tool(*id)),
        });
        // Số món đứng trước chỗ chèn mà sẽ bị gỡ.
        let removed = at.map_or(0, |at| {
            self.items[..at].iter().filter(|i| matches!(i, BoardItem::Tool(id) if tools.contains(id))).count()
        });
        for id in tools {
            self.take(*id);
        }
        let at = at.map_or(self.items.len(), |a| (a - removed).min(self.items.len()));
        self.items.insert(at, BoardItem::Group(ToolGroup { name: name.clone(), tiles: tools.to_vec() }));
        self.groups().position(|g| g.name == name).unwrap_or(0)
    }

    /// Chuyển ô vào cuối nhóm thứ `n`.
    pub fn move_into(&mut self, id: ModuleId, n: usize) -> bool {
        if self.group(n).is_none() || self.group_of(id) == Some(n) || !self.contains(id) {
            return false;
        }
        self.take(id);
        self.group_mut(n).map(|g| g.tiles.push(id)).is_some()
    }

    /// Đưa ô ra khỏi nhóm, đứng ngay sau nhóm.
    pub fn take_out(&mut self, id: ModuleId) -> bool {
        let Some(i) = self.group_of(id).and_then(|n| self.group_index(n)) else { return false };
        self.take(id);
        self.items.insert(i + 1, BoardItem::Tool(id));
        true
    }

    fn anchor(&self, key: BoardKey) -> Option<Anchor> {
        match key {
            BoardKey::Tool(id) => self.contains(id).then_some(Anchor::Tool(id)),
            BoardKey::Group(n) => self.group(n).map(|g| Anchor::Group(g.name.clone())),
        }
    }

    fn item_index(&self, a: &Anchor) -> Option<usize> {
        self.items.iter().position(|i| match (i, a) {
            (BoardItem::Tool(t), Anchor::Tool(id)) => t == id,
            (BoardItem::Group(g), Anchor::Group(name)) => g.name == *name,
            _ => false,
        })
    }

    /// Dời `src` tới trước (hoặc sau) `dst`. `dst` là ô trong nhóm thì ô được chèn vào nhóm đó.
    fn move_next_to(&mut self, src: BoardKey, dst: BoardKey, after: bool) -> bool {
        let (Some(s), Some(d)) = (self.anchor(src), self.anchor(dst)) else { return false };
        if src == dst {
            return false;
        }
        let before = self.items.clone();
        match s {
            Anchor::Tool(id) => {
                let target_group = match &d {
                    Anchor::Tool(t) => self.group_of(*t).and_then(|n| self.group(n)).map(|g| g.name.clone()),
                    Anchor::Group(_) => None,
                };
                self.take(id);
                if let (Some(name), Anchor::Tool(t)) = (target_group, &d) {
                    for i in &mut self.items {
                        if let BoardItem::Group(g) = i {
                            if g.name == name {
                                let at = g.tiles.iter().position(|x| x == t).map_or(g.tiles.len(), |p| p + usize::from(after));
                                g.tiles.insert(at.min(g.tiles.len()), id);
                            }
                        }
                    }
                } else {
                    let at = self.item_index(&d).map_or(self.items.len(), |p| p + usize::from(after));
                    self.items.insert(at.min(self.items.len()), BoardItem::Tool(id));
                }
            }
            Anchor::Group(name) => {
                // Nhóm không vào nhóm: đích trong nhóm thì tính theo nhóm đó.
                let d = match &d {
                    Anchor::Tool(t) => match self.group_of(*t).and_then(|n| self.group(n)) {
                        Some(g) => Anchor::Group(g.name.clone()),
                        None => d,
                    },
                    Anchor::Group(_) => d,
                };
                if matches!(&d, Anchor::Group(n) if *n == name) {
                    return false;
                }
                let Some(from) = self.item_index(&Anchor::Group(name)) else { return false };
                let item = self.items.remove(from);
                let at = self.item_index(&d).map_or(self.items.len(), |p| p + usize::from(after));
                self.items.insert(at.min(self.items.len()), item);
            }
        }
        before != self.items
    }

    /// Thả `src` vào `to`. Trả `None` khi không đổi gì; `Some(Some(n))` khi vừa tạo nhóm thứ `n`.
    pub fn drop_item(&mut self, src: BoardKey, to: BoardDrop) -> Option<Option<usize>> {
        let changed = match to {
            BoardDrop::Onto(dst) => match (src, dst) {
                _ if src == dst => false,
                (BoardKey::Group(_), _) => self.move_next_to(src, dst, false),
                (BoardKey::Tool(id), BoardKey::Group(n)) => self.move_into(id, n),
                (BoardKey::Tool(id), BoardKey::Tool(t)) => match self.group_of(t) {
                    Some(n) => self.move_into(id, n),
                    None if self.contains(id) && self.contains(t) => {
                        return Some(Some(self.new_group(&[t, id])));
                    }
                    None => false,
                },
            },
            BoardDrop::Before(dst) => self.move_next_to(src, dst, false),
            BoardDrop::After(dst) => self.move_next_to(src, dst, true),
            BoardDrop::End => {
                let before = self.items.clone();
                match src {
                    BoardKey::Tool(id) if self.contains(id) => {
                        self.take(id);
                        self.items.push(BoardItem::Tool(id));
                    }
                    BoardKey::Tool(_) => {}
                    BoardKey::Group(n) => {
                        if let Some(i) = self.group_index(n) {
                            let g = self.items.remove(i);
                            self.items.push(g);
                        }
                    }
                }
                before != self.items
            }
            BoardDrop::Out => matches!(src, BoardKey::Tool(id) if self.take_out(id)),
        };
        changed.then_some(None)
    }

    pub fn rename(&mut self, n: usize, name: &str) -> bool {
        let Some(name) = clean(name) else { return false };
        if self.groups().any(|g| g.name == name) {
            return false;
        }
        self.group_mut(n).map(|g| g.name = name).is_some()
    }

    /// Giải tán nhóm: các ô của nó về lưới tại chỗ nhóm.
    pub fn dissolve(&mut self, n: usize) -> bool {
        let Some(i) = self.group_index(n) else { return false };
        let BoardItem::Group(g) = self.items.remove(i) else { return false };
        self.items.splice(i..i, g.tiles.into_iter().map(BoardItem::Tool));
        true
    }

    pub fn serialize(&self) -> String {
        let one = |i: &BoardItem| match i {
            BoardItem::Tool(id) => id.0.to_owned(),
            BoardItem::Group(g) => format!("{}={}", g.name, g.tiles.iter().map(|t| t.0).collect::<Vec<_>>().join(",")),
        };
        self.items.iter().map(one).collect::<Vec<_>>().join(";")
    }

    /// Đọc chuỗi đã lưu: id lạ, id trùng, tên trùng hoặc rỗng bị bỏ.
    pub fn parse(s: &str) -> Self {
        let mut out = Self::default();
        for part in s.split(';') {
            match part.split_once('=') {
                None => {
                    if let Some(id) = known(part).filter(|id| !out.contains(*id)) {
                        out.items.push(BoardItem::Tool(id));
                    }
                }
                // Bản có cỡ nhóm lưu `Tên=L=ids`: bỏ phần cỡ.
                Some((name, rest)) => out.push_group(name, rest.rsplit('=').next().unwrap_or(rest)),
            }
        }
        out
    }

    /// Chuỗi `ToolGroups` bản trước (`Tên=id,id;…`): thành các nhóm đứng sau ô lẻ.
    pub fn parse_legacy(s: &str) -> Self {
        let mut out = Self::parse(s);
        out.legacy = true;
        out
    }

    fn push_group(&mut self, name: &str, ids: &str) {
        let Some(name) = clean(name) else { return };
        if self.groups().any(|g| g.name == name) {
            return;
        }
        let mut tiles: Vec<ModuleId> = Vec::new();
        for id in ids.split(',').filter_map(known) {
            if !self.contains(id) && !tiles.contains(&id) {
                tiles.push(id);
            }
        }
        self.items.push(BoardItem::Group(ToolGroup { name, tiles }));
    }
}

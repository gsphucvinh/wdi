//! Id module, mức hiển thị (Off / Ẩn / Ghim) và thứ tự ô. Lưu ở `HKCU\Software\WindyPill\Modules`:
//! DWORD mỗi module (0 Off, 1 Ẩn, 2 Ghim) và `Order` (REG_SZ, id cách dấu phẩy).

/// Id ổn định của một module (cũng là tên giá trị trong registry).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModuleId(pub &'static str);

pub const WIFI: ModuleId = ModuleId("wifi");
pub const BLUETOOTH: ModuleId = ModuleId("bluetooth");
pub const VOLUME: ModuleId = ModuleId("volume");
pub const BATTERY: ModuleId = ModuleId("battery");
pub const CLOCK: ModuleId = ModuleId("clock");
pub const MEDIA: ModuleId = ModuleId("media");
pub const TIMER: ModuleId = ModuleId("timer");
pub const MIC: ModuleId = ModuleId("mic");
pub const AWAKE: ModuleId = ModuleId("awake");
pub const TEXTFX: ModuleId = ModuleId("textfx");
pub const SCREENSHOT: ModuleId = ModuleId("screenshot");
pub const BRIGHTNESS: ModuleId = ModuleId("brightness");
pub const AUDIO_OUT: ModuleId = ModuleId("audioout");
pub const AUDIO_IN: ModuleId = ModuleId("audioin");
pub const OCR: ModuleId = ModuleId("ocr");
pub const PICKCOLOR: ModuleId = ModuleId("pickcolor");
pub const SHUTDOWN: ModuleId = ModuleId("shutdown");
pub const RULER: ModuleId = ModuleId("ruler");
pub const DOWNLOADS: ModuleId = ModuleId("downloads");
pub const CLAUDE: ModuleId = ModuleId("claude");
pub const BOOKMARKS: ModuleId = ModuleId("bookmarks");
pub const STOPWATCH: ModuleId = ModuleId("stopwatch");
pub const RECORDER: ModuleId = ModuleId("recorder");
pub const RESIZE: ModuleId = ModuleId("resize");
pub const SCREENREC: ModuleId = ModuleId("screenrec");
pub const CLIPHIST: ModuleId = ModuleId("cliphist");
pub const SHELF: ModuleId = ModuleId("shelf");
pub const MEDIADL: ModuleId = ModuleId("mediadl");

/// Module nhóm Lõi, theo thứ tự mặc định. Lõi chỉ có Ẩn / Ghim.
pub const CORE: [ModuleId; 28] =
    [WIFI, BLUETOOTH, VOLUME, BATTERY, CLOCK, MEDIA, TIMER, MIC, AWAKE, TEXTFX, SCREENSHOT, BRIGHTNESS, AUDIO_OUT, AUDIO_IN, OCR, PICKCOLOR, SHUTDOWN, RULER, DOWNLOADS, CLAUDE, BOOKMARKS, STOPWATCH, RECORDER, RESIZE, SCREENREC, CLIPHIST, SHELF, MEDIADL];

fn is_core(id: ModuleId) -> bool {
    CORE.contains(&id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleLevel {
    Off,
    Hidden,
    Pinned,
}

impl ModuleLevel {
    pub const fn to_dword(self) -> u32 {
        match self {
            ModuleLevel::Off => 0,
            ModuleLevel::Hidden => 1,
            ModuleLevel::Pinned => 2,
        }
    }

    /// DWORD lạ → `None` (người gọi tự chọn mặc định).
    pub const fn from_dword(v: u32) -> Option<ModuleLevel> {
        match v {
            0 => Some(ModuleLevel::Off),
            1 => Some(ModuleLevel::Hidden),
            2 => Some(ModuleLevel::Pinned),
            _ => None,
        }
    }
}

/// Lệnh từ menu chuột phải của ô.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileCmd {
    Unpin,
    /// Vào nhóm thứ `n`.
    Group(u8),
    /// Tạo nhóm mới chứa ô này.
    NewGroup,
    /// Ra khỏi nhóm đang chứa.
    Ungroup,
}

/// Thứ tự và mức của mọi module đã biết. Ô hiện trên trang là các module Ghim theo thứ tự `order`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleLayout {
    entries: Vec<(ModuleId, ModuleLevel)>,
}

impl ModuleLayout {
    /// Năm module lõi, đều Ghim, theo thứ tự mặc định.
    pub fn default_core() -> Self {
        Self { entries: CORE.iter().map(|id| (*id, ModuleLevel::Pinned)).collect() }
    }

    /// Đọc từ registry. `order`: id lạ và id trùng bị bỏ, module đã biết không có trong `order` nối vào cuối theo
    /// thứ tự `known`. Mức: DWORD lạ hoặc thiếu → Ghim cho lõi (Off cho module khác); lõi đọc 0 thành Ghim.
    pub fn from_store(values: &[(String, u32)], order: Option<&str>, known: &[ModuleId]) -> Self {
        let mut ids: Vec<ModuleId> = Vec::with_capacity(known.len());
        for name in order.unwrap_or("").split(',').map(str::trim) {
            if let Some(id) = known.iter().find(|k| k.0 == name) {
                if !ids.contains(id) {
                    ids.push(*id);
                }
            }
        }
        for id in known {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        let entries = ids
            .into_iter()
            .map(|id| {
                let stored = values
                    .iter()
                    .find(|(k, _)| k == id.0)
                    .and_then(|(_, v)| ModuleLevel::from_dword(*v));
                let level = match (stored, is_core(id)) {
                    (Some(ModuleLevel::Off) | None, true) => ModuleLevel::Pinned,
                    (Some(l), _) => l,
                    (None, false) => ModuleLevel::Off,
                };
                (id, level)
            })
            .collect();
        Self { entries }
    }

    /// Giá trị DWORD mỗi module và chuỗi `Order`.
    pub fn to_store(&self) -> (Vec<(String, u32)>, String) {
        let values = self.entries.iter().map(|(id, l)| (id.0.to_owned(), l.to_dword())).collect();
        let order = self.entries.iter().map(|(id, _)| id.0).collect::<Vec<_>>().join(",");
        (values, order)
    }

    fn with_level(&self, level: ModuleLevel) -> Vec<ModuleId> {
        self.entries.iter().filter(|(_, l)| *l == level).map(|(id, _)| *id).collect()
    }

    /// Ô đang ghim, theo thứ tự.
    pub fn pinned(&self) -> Vec<ModuleId> {
        self.with_level(ModuleLevel::Pinned)
    }

    /// Module bị bỏ ghim (danh sách của ô `+`), theo thứ tự.
    pub fn hidden(&self) -> Vec<ModuleId> {
        self.with_level(ModuleLevel::Hidden)
    }

    /// Mức của module; id không biết → Off.
    pub fn level(&self, id: ModuleId) -> ModuleLevel {
        self.entries.iter().find(|(k, _)| *k == id).map_or(ModuleLevel::Off, |(_, l)| *l)
    }

    fn index(&self, id: ModuleId) -> Option<usize> {
        self.entries.iter().position(|(k, _)| *k == id)
    }

    /// Ghim lại: module về cuối dải ô. Id không biết → bỏ qua.
    pub fn pin(&mut self, id: ModuleId) {
        if let Some(i) = self.index(id) {
            self.entries.remove(i);
            self.entries.push((id, ModuleLevel::Pinned));
        }
    }

    /// Bỏ ghim: module thành Ẩn (giữ chỗ trong `order`).
    pub fn unpin(&mut self, id: ModuleId) {
        if let Some(i) = self.index(id) {
            self.entries[i].1 = ModuleLevel::Hidden;
        }
    }

    /// Chỉ số (trong `entries`) của ô ghim liền trước / liền sau ô `id`; `id` không ghim → `(None, None)`.
    fn neighbours(&self, id: ModuleId) -> (Option<usize>, Option<usize>) {
        let Some(i) = self.index(id).filter(|i| self.entries[*i].1 == ModuleLevel::Pinned) else {
            return (None, None);
        };
        let pinned = |j: &usize| self.entries[*j].1 == ModuleLevel::Pinned;
        ((0..i).rev().find(pinned), (i + 1..self.entries.len()).find(pinned))
    }

    /// (dời trái được, dời phải được) trong dải ô ghim.
    pub fn can_move(&self, id: ModuleId) -> (bool, bool) {
        let (l, r) = self.neighbours(id);
        (l.is_some(), r.is_some())
    }

    /// Đổi chỗ với ô ghim liền trước; `false` nếu đã ở đầu hoặc không ghim.
    pub fn move_left(&mut self, id: ModuleId) -> bool {
        match (self.index(id), self.neighbours(id).0) {
            (Some(i), Some(j)) => {
                self.entries.swap(i, j);
                true
            }
            _ => false,
        }
    }

    /// Đổi chỗ với ô ghim liền sau; `false` nếu đã ở cuối hoặc không ghim.
    pub fn move_right(&mut self, id: ModuleId) -> bool {
        match (self.index(id), self.neighbours(id).1) {
            (Some(i), Some(j)) => {
                self.entries.swap(i, j);
                true
            }
            _ => false,
        }
    }
}

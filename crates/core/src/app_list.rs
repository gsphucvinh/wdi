//! Pure app list behind the dashboard's app switcher (spec "Trang 1").
//!
//! Apps keep a fixed place ordered by their oldest live window (open sequence
//! number); windows inside an app are ordered most recently used first.
//! A re-seed of a non-empty list merges (never reorders known apps).
//! Events naming an unknown window are ignored, except `Activated`, which
//! then clears the active app (foreground left the listed windows).

/// Window handle as a number (HWND).
pub type Wid = isize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WinInfo {
    pub wid: Wid,
    pub app_key: String,
    pub app_name: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WinEvent {
    /// Windows present now, in z-order, topmost first. On an empty list this
    /// seeds it (bottom of z-order = oldest); on a non-empty list it merges:
    /// known windows keep order and flags, missing ones are dropped, new ones appended.
    Seed(Vec<WinInfo>),
    Created(WinInfo),
    Destroyed(Wid),
    Renamed(Wid, String),
    Activated(Option<Wid>),
    Flash(Wid),
    Minimized(Wid, bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WinView {
    pub wid: Wid,
    pub title: String,
    pub minimized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub app_key: String,
    pub app_name: String,
    /// Most recently used first.
    pub windows: Vec<WinView>,
    pub active: bool,
    pub flashing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchCmd {
    Activate(Wid),
    Minimize(Wid),
}

#[derive(Debug, Clone)]
struct Win {
    info: WinInfo,
    /// Open sequence number; lower = opened earlier.
    seq: u64,
    /// Last-activation tick; higher = more recent, 0 = never activated.
    mru: u64,
    minimized: bool,
    flashing: bool,
}

/// Most recently activated first; never-activated ties broken by newer open first.
fn mru_first(x: &Win, y: &Win) -> std::cmp::Ordering {
    y.mru.cmp(&x.mru).then(y.seq.cmp(&x.seq))
}

#[derive(Debug, Default)]
pub struct AppList {
    wins: Vec<Win>,
    next_seq: u64,
    tick: u64,
    active: Option<Wid>,
}

impl AppList {
    pub fn new() -> Self {
        Self::default()
    }

    fn find_mut(&mut self, wid: Wid) -> Option<&mut Win> {
        self.wins.iter_mut().find(|w| w.info.wid == wid)
    }

    fn app_of(&self, wid: Wid) -> Option<&str> {
        self.wins
            .iter()
            .find(|w| w.info.wid == wid)
            .map(|w| w.info.app_key.as_str())
    }

    /// Re-seed on a non-empty list: keep every known window as it is (open
    /// order, MRU, minimized, flashing, active), drop windows missing from the
    /// seed, append unknown ones after the existing ones (bottom of z-order first).
    fn merge_seed(&mut self, list: Vec<WinInfo>) {
        self.wins
            .retain(|w| list.iter().any(|i| i.wid == w.info.wid));
        if let Some(a) = self.active {
            if !self.wins.iter().any(|w| w.info.wid == a) {
                self.active = None;
            }
        }
        for info in list.into_iter().rev() {
            if self.wins.iter().any(|w| w.info.wid == info.wid) {
                continue;
            }
            let seq = self.next_seq;
            self.next_seq += 1;
            self.wins.push(Win {
                info,
                seq,
                mru: 0,
                minimized: false,
                flashing: false,
            });
        }
    }

    pub fn apply(&mut self, e: WinEvent) {
        match e {
            WinEvent::Seed(list) => {
                if !self.wins.is_empty() {
                    self.merge_seed(list);
                    return;
                }
                self.wins.clear();
                self.active = None;
                self.next_seq = 0;
                self.tick = 0;
                let n = list.len() as u64;
                for (i, info) in list.into_iter().enumerate() {
                    if self.wins.iter().any(|w| w.info.wid == info.wid) {
                        continue;
                    }
                    // Bottom of the z-order is the oldest and least recent.
                    let rank = n - i as u64;
                    self.wins.push(Win {
                        info,
                        seq: rank,
                        mru: rank,
                        minimized: false,
                        flashing: false,
                    });
                }
                self.next_seq = n + 1;
                self.tick = n + 1;
            }
            WinEvent::Created(info) => {
                if self.wins.iter().any(|w| w.info.wid == info.wid) {
                    return;
                }
                let seq = self.next_seq;
                self.next_seq += 1;
                self.wins.push(Win {
                    info,
                    seq,
                    mru: 0,
                    minimized: false,
                    flashing: false,
                });
            }
            WinEvent::Destroyed(wid) => {
                self.wins.retain(|w| w.info.wid != wid);
                if self.active == Some(wid) {
                    self.active = None;
                }
            }
            WinEvent::Renamed(wid, title) => {
                if let Some(w) = self.find_mut(wid) {
                    w.info.title = title;
                }
            }
            WinEvent::Activated(None) => self.active = None,
            WinEvent::Activated(Some(wid)) => {
                // Foreground moved to a window outside the list: no app is active.
                let Some(app) = self.app_of(wid).map(str::to_owned) else {
                    self.active = None;
                    return;
                };
                self.tick += 1;
                let tick = self.tick;
                for w in self.wins.iter_mut() {
                    if w.info.app_key == app {
                        w.flashing = false;
                    }
                    if w.info.wid == wid {
                        w.mru = tick;
                    }
                }
                self.active = Some(wid);
            }
            WinEvent::Flash(wid) => {
                if let Some(w) = self.find_mut(wid) {
                    w.flashing = true;
                }
            }
            WinEvent::Minimized(wid, m) => {
                if let Some(w) = self.find_mut(wid) {
                    w.minimized = m;
                }
            }
        }
    }

    /// Apps in fixed order (oldest live window first), windows MRU first.
    pub fn apps(&self) -> Vec<AppEntry> {
        let mut order: Vec<&Win> = self.wins.iter().collect();
        order.sort_by_key(|w| w.seq);
        let active_app = self.active.and_then(|a| self.app_of(a));
        let mut out: Vec<(AppEntry, Vec<&Win>)> = Vec::new();
        for w in order {
            match out.iter_mut().find(|(a, _)| a.app_key == w.info.app_key) {
                Some((a, ws)) => {
                    a.flashing |= w.flashing;
                    ws.push(w);
                }
                None => out.push((
                    AppEntry {
                        app_key: w.info.app_key.clone(),
                        app_name: w.info.app_name.clone(),
                        windows: Vec::new(),
                        active: active_app == Some(w.info.app_key.as_str()),
                        flashing: w.flashing,
                    },
                    vec![w],
                )),
            }
        }
        out.into_iter()
            .map(|(mut a, mut ws)| {
                ws.sort_by(|x, y| mru_first(x, y));
                a.windows = ws
                    .into_iter()
                    .map(|w| WinView {
                        wid: w.info.wid,
                        title: w.info.title.clone(),
                        minimized: w.minimized,
                    })
                    .collect();
                a
            })
            .collect()
    }

    /// Left-click decision for an app icon.
    pub fn click(&self, app_key: &str) -> Option<SwitchCmd> {
        let app = self.apps().into_iter().find(|a| a.app_key == app_key)?;
        let first = app.windows.first()?.wid;
        if app.windows.len() == 1 && app.active {
            Some(SwitchCmd::Minimize(first))
        } else {
            Some(SwitchCmd::Activate(first))
        }
    }

    /// Every window as (wid, title, app_name), most recently used first (for search).
    pub fn windows(&self) -> Vec<(Wid, String, String)> {
        let mut ws: Vec<&Win> = self.wins.iter().collect();
        ws.sort_by(|x, y| mru_first(x, y));
        ws.into_iter()
            .map(|w| (w.info.wid, w.info.title.clone(), w.info.app_name.clone()))
            .collect()
    }
}

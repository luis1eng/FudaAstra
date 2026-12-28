use super::anim;
use super::icons::{Fill, Icons};
use super::images::Images;
use super::lyrics::{self, Lyr};
use super::texts::Texts;
use super::theme::{self, Palette};
use super::widgets::{self as w, W};
use crate::core::engine::{Engine, Ev, PState, PTime};
use crate::core::library::{Album, Track, View};
use crate::core::player::Cmd;
use crate::core::store::{self, Settings};
use crate::platform::hotkeys::Hotkeys;
use crate::platform::media::{Media, Meta};
use crate::platform::tray::{Tray, TrayCmd};
use egui::{Align2, Color32, Id, Key, Pos2, Rect, Sense, Ui, Vec2, ViewportCommand};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use crate::core::lists::{suggest, Lists, LIKED};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

pub const TOP: f32 = 64.0;
pub const BAR: f32 = 88.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Home,
    Songs,
    Artists,
    Albums,
    Search(String),
    Album(String),
    Artist(String),
    Playlists,
    Playlist(String),
    Genres,
    Genre(String),
    Folders,
    Folder(String),
}
impl Page {
    pub fn key(&self) -> String {
        match self {
            Page::Home => "home".into(),
            Page::Songs => "songs".into(),
            Page::Artists => "artists".into(),
            Page::Albums => "albums".into(),
            Page::Search(q) => format!("search:{q}"),
            Page::Album(id) => format!("album:{id}"),
            Page::Artist(id) => format!("artist:{id}"),
            Page::Playlists => "playlists".into(),
            Page::Playlist(id) => format!("playlist:{id}"),
            Page::Genres => "genres".into(),
            Page::Genre(k) => format!("genre:{k}"),
            Page::Folders => "folders".into(),
            Page::Folder(k) => format!("folder:{k}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Queue,
    Lyrics,
}

pub enum Ext {
    Tray(TrayCmd),
    Action(String),
    Show,
    Open(Vec<String>),
}

#[derive(Default)]
pub struct Index {
    pub album: HashMap<String, usize>,
    pub artist: HashMap<String, usize>,
    pub by_name: HashMap<String, String>,
    pub albums_sorted: Vec<usize>,
    pub artists_sorted: Vec<usize>,
    pub songs: Arc<Vec<String>>,
    pub exotic: bool,
    pub sorted_songs: Option<(String, Arc<Vec<String>>)>,
    pub sorted_albums: Option<(String, Arc<Vec<usize>>)>,
    pub auto: std::cell::RefCell<HashMap<&'static str, Arc<Vec<String>>>>,
    pub genres: std::cell::RefCell<Option<Arc<Groups>>>,
    pub folders: std::cell::RefCell<Option<Arc<Groups>>>,
    pub home: std::cell::RefCell<Option<Arc<[Vec<usize>; 3]>>>,
    pub memo: std::cell::RefCell<HashMap<&'static str, (String, std::rc::Rc<dyn std::any::Any>)>>,
}

impl Index {
    pub fn memo<T: 'static>(&self, slot: &'static str, key: &str, make: impl FnOnce() -> Option<T>) -> Option<std::rc::Rc<T>> {
        if let Some((k, v)) = self.memo.borrow().get(slot) {
            if k == key { if let Ok(v) = v.clone().downcast::<T>() { return Some(v); } }
        }
        let v = std::rc::Rc::new(make()?);
        self.memo.borrow_mut().insert(slot, (key.to_string(), v.clone()));
        Some(v)
    }
}

pub struct Group {
    pub key: String,
    pub name: String,
    pub tracks: Arc<Vec<String>>,
    pub own: Arc<Vec<String>>,
    pub subs: Vec<usize>,
    pub cover: String,
}
#[derive(Default)]
pub struct Groups {
    pub list: Vec<Group>,
    pub roots: Vec<usize>,
    pub by_key: HashMap<String, usize>,
}

pub const AUTO: [(&str, &str); 3] = [("auto:top", "autoTop"), ("auto:never", "autoNever"), ("auto:new", "autoNew")];
pub fn is_auto(id: &str) -> bool { id.starts_with("auto:") }

pub struct LyrState {
    pub id: String,
    pub lyr: Lyr,
    pub off: f64,
    pub line: i64,
    pub asked_at: f64,
    pub asked: bool,
    pub scroll: f32,
    pub glides: Vec<(f64, f32, i64)>,
    pub touch: f64,
    pub gen: u64,
}

pub struct Now {
    pub open: bool,
    pub at: f64,
    pub leaving: Option<f64>,
    pub from: Rect,
}

pub struct Menu {
    pub pos: Pos2,
    pub at: f64,
    pub items: Vec<(&'static str, MenuAct)>,
    pub row: Option<String>,
}
#[derive(Clone)]
pub enum MenuAct {
    Play(Arc<Vec<String>>, usize),
    Index(usize),
    Move(usize, usize),
    Remove(usize),
    PlayNext(String),
    Add(String),
    Album(String),
    Artist(String),
    Shuffle(Arc<Vec<String>>),
    Many(Arc<Vec<String>>, bool),
    Like(String),
    ShowFile(String),
    Sort(bool, &'static str),
    ToPlaylist(Arc<Vec<String>>),
    PlAdd(String, String, Arc<Vec<String>>),
    NewPlaylist(Arc<Vec<String>>),
    RenamePl(String),
    DeletePl(String),
    PlRemove(String, usize, String),
    PlMove(String, usize, usize),
    ClearQueue,
    SaveQueue,
    MixPlay(usize),
    SleepMenu(String),
    Sleep(u32, String),
    Mini,
    SpeedMenu(String),
    Speed(u32, String),
    EditTags(Arc<Vec<String>>),
    ExportM3u(String),
}

impl MenuAct {
    pub fn label(&self) -> Option<&str> {
        match self { MenuAct::PlAdd(_, name, _) | MenuAct::Sleep(_, name) | MenuAct::SleepMenu(name) | MenuAct::SpeedMenu(name) | MenuAct::Speed(_, name) => Some(name), _ => None }
    }
}

pub enum PromptKind {
    New(Arc<Vec<String>>),
    Rename(String),
    Delete(String),
    Tags(Box<super::editor::Editor>),
}
pub struct Prompt {
    pub kind: PromptKind,
    pub text: String,
    pub at: f64,
}

#[derive(Default)]
pub struct Mix {
    pub key: String,
    pub ids: Vec<String>,
    pub added: String,
}

pub struct Peek {
    pub key: String,
    pub tile: Rect,
    pub pic: Option<Rect>,
    pub at: f64,
    pub leave_at: Option<f64>,
    pub rect: Rect,
    pub scroll: f32,
}
#[derive(Clone)]
pub struct Tile {
    pub key: String,
    pub rect: Rect,
    pub pic: Option<Rect>,
}

pub struct App {
    pub eng: Arc<Engine>,
    rx: Receiver<Ev>,
    ext_rx: Receiver<Ext>,
    pub ext_tx: Sender<Ext>,
    pub t: Texts,
    pub icons: Icons,
    pub img: Images,
    pub lib: Arc<View>,
    pub ix: Index,
    pub hist: HashMap<String, (u64, u64)>,
    pub cfg: Settings,
    pub st: PState,
    pub queue: Arc<Vec<String>>,
    pub keys: Arc<Vec<u64>>,
    pub time: PTime,
    pub time_at: f64,
    pub current: Option<String>,
    pub page: Page,
    pub back: Vec<Page>,
    pub page_at: f64,
    pub search: String,
    pub search_at: Option<f64>,
    pub focus_search: bool,
    pub tab: Tab,
    pub tab_at: f64,
    pub side_tab: Tab,
    pub now_tab: Tab,
    pub bare: bool,
    pub now: Now,
    pub ly: LyrState,
    pub menu: Option<Menu>,
    pub toast: Option<(String, f64)>,
    pub peek: Option<Peek>,
    pub peek_hold: bool,
    pub outside: HashMap<String, Track>,
    pub open_at_start: Vec<String>,
    pub keep_peek: bool,
    pub hover: Option<Tile>,
    pub pending: Option<(Tile, f64)>,
    pub center_queue: bool,
    pub settings: bool,
    pub capture: Option<(String, bool)>,
    pub defaults: (store::Keys, store::Keys),
    pub failed: Vec<String>,
    pub pal_from: Palette,
    pub pal_to: Palette,
    pub pal_at: f64,
    pub pal_key: String,
    pub devices: Vec<(String, String)>,
    pub scanning: Option<(usize, usize)>,
    pub engine_ver: String,
    pub missing: bool,
    pub media: Media,
    tray: Option<Tray>,
    hotkeys: Hotkeys,
    hwnd: Option<isize>,
    pub hidden: bool,
    quitting: bool,
    fonts_exotic: bool,
    pub drag: Option<(usize, f32)>,
    pub lyrics_cleared: bool,
    pub lists: Lists,
    pub prompt: Option<Prompt>,
    pub edited: Option<String>,
    pub mix: Mix,
    pub list_ctx: Option<String>,
    pub last_menu_pos: Pos2,
    pub popup: Option<super::popup::Popup>,
    pub mini: bool,
    taskbar: crate::platform::taskbar::Taskbar,
    pub mini_shaped: bool,
    mini_due: bool,
    pub minimized: bool,
    popup_due: bool,
    pub test: Option<super::test::Script>,
    last_tray_playing: Option<(bool, Option<String>)>,
    t0: std::time::Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, eng: Arc<Engine>, rx: Receiver<Ev>) -> Self {
        let ctx = cc.egui_ctx.clone();
        let t = Texts::new(&locale(&eng.store.get().lang));
        theme::fonts(&ctx, cjk(&t.lang), t.lang == "zh");
        style(&ctx);
        let c2 = ctx.clone();
        eng.set_wake(Arc::new(move || c2.request_repaint()));
        let (ext_tx, ext_rx) = channel();
        let (tx, c3) = (ext_tx.clone(), ctx.clone());
        let mut hotkeys = Hotkeys::new(move |a| { let _ = tx.send(Ext::Action(a)); c3.request_repaint(); });
        let cfg = eng.store.get();
        let failed = hotkeys.set(&cfg.global);
        let (tx, c4) = (ext_tx.clone(), ctx.clone());
        let tray = Tray::new(&t, move |c| { let _ = tx.send(Ext::Tray(c)); c4.request_repaint(); });
        let (tx, c5) = (ext_tx.clone(), ctx.clone());
        crate::platform::instance::listen(&eng.data, move |a| {
            use crate::platform::instance::Ask;
            let _ = tx.send(match a { Ask::Quit => Ext::Tray(TrayCmd::Quit), Ask::Show => Ext::Show, Ask::Open(f) => Ext::Open(f) });
            c5.request_repaint();
        });
        let hwnd = window_handle(cc);
        let media = if cfg.media_keys { media_on(hwnd, &eng, &ext_tx, &ctx) } else { Media::off() };
        let c6 = ctx.clone();
        let tips = [t.get("prev").to_string(), t.get("play1").to_string(), t.get("pause1").to_string(), t.get("next").to_string()];
        let taskbar = crate::platform::taskbar::Taskbar::on(hwnd, eng.player.clone(), tips, move || c6.request_repaint());
        let lib = eng.view();
        let hist = eng.plays().into_iter().filter_map(|(k, v)| Some((k, (v[0].as_u64()?, v[1].as_u64()?)))).collect();
        let (ver, missing) = eng.engine_info();
        let lists = Lists::open(eng.data.join("playlists.json"));
        let mut app = Self {
            img: Images::new(&ctx, eng.lib.cover_dir.clone()),
            eng, rx, ext_rx, ext_tx, t, icons: Icons::default(), lib: Arc::new(View::default()), ix: Index::default(), hist, cfg: cfg.clone(),
            st: PState { index: -1, paused: true, volume: cfg.volume, repeat: cfg.repeat.clone(), speed: 1.0, ..Default::default() },
            queue: Arc::new(vec![]), keys: Arc::new(vec![]), time: PTime::default(), time_at: 0.0, current: None,
            page: Page::Home, back: vec![], page_at: 0.0, search: String::new(), search_at: None, focus_search: false,
            tab: Tab::Queue, tab_at: -10.0, side_tab: Tab::Queue, now_tab: Tab::Lyrics, bare: false,
            now: Now { open: false, at: 0.0, leaving: None, from: Rect::NOTHING },
            ly: LyrState { id: String::new(), lyr: Lyr::Note("emptyQueue"), off: 0.0, line: -1, asked_at: 0.0, asked: true, scroll: 0.0, glides: vec![], touch: -100.0, gen: 0 },
            menu: None, toast: None, peek: None, peek_hold: false, keep_peek: false, outside: HashMap::new(), open_at_start: crate::platform::instance::startup().to_vec(), hover: None, pending: None, center_queue: true, settings: false, capture: None,
            defaults: (store::default_keys(), store::default_global()), failed,
            pal_from: Palette::default(), pal_to: Palette::default(), pal_at: -10.0, pal_key: String::new(),
            devices: vec![], scanning: None, engine_ver: ver, missing, media, tray, hotkeys, hwnd, hidden: false, quitting: false,
            fonts_exotic: false, drag: None, lyrics_cleared: false, lists, prompt: None, edited: None, mix: Mix::default(), list_ctx: None, last_menu_pos: Pos2::ZERO, popup: None, taskbar, mini: false, mini_shaped: false, mini_due: false, minimized: false, popup_due: false, test: super::test::Script::load(), last_tray_playing: None, t0: std::time::Instant::now(),
        };
        app.use_library(lib);
        app
    }

    pub fn use_library(&mut self, lib: Arc<View>) {
        let mut ix = Index::default();
        for (i, a) in lib.albums.iter().enumerate() { ix.album.insert(a.id.clone(), i); }
        for (i, r) in lib.artists.iter().enumerate() {
            ix.artist.insert(r.id.clone(), i);
            ix.by_name.insert(w::fold(&r.name), r.id.clone());
        }
        let mut al: Vec<usize> = (0..lib.albums.len()).collect();
        al.sort_by(|&a, &b| by_artist(&lib.albums[a], &lib.albums[b]));
        ix.songs = Arc::new(al.iter().flat_map(|&i| lib.albums[i].tracks.iter().map(|&t| lib.tracks[t].id.clone())).collect());
        ix.albums_sorted = al;
        let mut ar: Vec<usize> = (0..lib.artists.len()).collect();
        ar.sort_by_cached_key(|&i| w::fold(&lib.artists[i].name));
        ix.artists_sorted = ar;
        ix.exotic = lib.tracks.iter().take(50_000).any(|t| t.title.chars().chain(t.artist.chars()).chain(t.album.chars()).any(|c| c as u32 >= 0x2E80));
        self.lib = lib;
        self.ix = ix;
    }
    pub fn track(&self, id: &str) -> Option<&Track> {
        self.lib.by_id.get(id).map(|&i| &self.lib.tracks[i]).or_else(|| self.outside.get(id))
    }
    pub fn open_files(&mut self, files: &[String], now: f64) {
        let mut ids = Vec::new();
        let mut outside = 0;
        let fold = |s: &str| if cfg!(windows) { s.to_lowercase() } else { s.to_string() };
        let wanted: std::collections::HashSet<String> = files.iter().map(|f| fold(f)).collect();
        let mut found: HashMap<String, String> = HashMap::new();
        for t in self.lib.tracks.iter() { let k = fold(&t.path); if wanted.contains(&k) { found.insert(k, t.id.clone()); } }
        for f in files.iter().take(500) {
            if let Some(id) = found.get(&fold(f)) { ids.push(id.clone()); continue; }
            if let Some(t) = self.eng.lib.open_outside(std::path::Path::new(f)) { outside += 1; ids.push(t.id.clone()); self.outside.insert(t.id.clone(), t); }
        }
        if ids.is_empty() { return; }
        let n = ids.len();
        let first = self.track(&ids[0]).map(|t| t.title.clone()).unwrap_or_default();
        self.play_list(&Arc::new(ids), 0);
        let s = if outside > 0 { self.t.get("fileOutside").to_string() } else if n == 1 { self.t.fmt("openedFile", &[&first]) } else { self.t.fmt("openedN", &[&n.to_string()]) };
        self.toast(s, now);
    }
    pub fn album(&self, id: &str) -> Option<&Album> {
        self.ix.album.get(id).map(|&i| &self.lib.albums[i])
    }
    pub fn album_artist(&self, a: &Album) -> String {
        if a.artist.is_empty() { self.t.get("various").to_string() } else { a.artist.clone() }
    }
    pub fn artist_name(&self, t: &Track) -> String {
        if t.artist.is_empty() { self.t.get("unknownArtist").to_string() } else { t.artist.clone() }
    }
    pub fn cover_of_album(&self, id: &str) -> String {
        self.album(id).map(|a| a.cover.clone()).unwrap_or_default()
    }
    pub fn cover_of(&self, track: &str) -> String {
        self.track(track).map(|t| self.cover_of_album(&t.album_id)).unwrap_or_default()
    }
    pub fn artist_of(&self, name: &str) -> Option<String> {
        self.ix.by_name.get(&w::fold(name)).cloned()
    }
    pub fn quality(t: &Track) -> String {
        let mut parts = vec![t.codec.clone()];
        if t.lossless && t.bits > 0 { parts.push(format!("{} bits", t.bits)); }
        if t.rate > 0 {
            let k = t.rate as f64 / 1000.0;
            parts.push(if t.rate % 1000 == 0 { format!("{k:.0} kHz") } else { format!("{k:.1} kHz") });
        }
        if !t.lossless && t.bitrate > 0 { parts.push(format!("{} kbps", t.bitrate)); }
        parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
    }
    pub fn album_secs(&self, a: &Album) -> f64 {
        a.tracks.iter().map(|&i| self.lib.tracks[i].duration).sum()
    }
    pub fn last_played(&self, a: &Album) -> u64 {
        a.tracks.iter().filter_map(|&i| self.hist.get(&self.lib.tracks[i].id).map(|x| x.1)).max().unwrap_or(0)
    }
    pub fn plays(&self, a: &Album) -> u64 {
        a.tracks.iter().filter_map(|&i| self.hist.get(&self.lib.tracks[i].id).map(|x| x.0)).sum()
    }
    pub fn home_lists(&self) -> Arc<[Vec<usize>; 3]> {
        if let Some(h) = self.ix.home.borrow().as_ref() { return h.clone(); }
        let lib = &self.lib;
        let mut recent: Vec<(u64, usize)> = (0..lib.albums.len()).filter_map(|i| { let l = self.last_played(&lib.albums[i]); (l > 0).then_some((l, i)) }).collect();
        recent.sort_by(|a, b| b.0.cmp(&a.0));
        let mut added: Vec<usize> = (0..lib.albums.len()).collect();
        added.sort_by(|&a, &b| lib.albums[b].added.total_cmp(&lib.albums[a].added));
        added.truncate(24);
        let mut mine: Vec<(u64, usize)> = self.ix.albums_sorted.iter().map(|&i| (self.plays(&lib.albums[i]), i)).collect();
        mine.sort_by(|a, b| b.0.cmp(&a.0));
        let h = Arc::new([recent.into_iter().take(24).map(|x| x.1).collect(), added, mine.into_iter().take(48).map(|x| x.1).collect()]);
        *self.ix.home.borrow_mut() = Some(h.clone());
        h
    }

    pub fn mono(&self) -> f64 {
        self.t0.elapsed().as_secs_f64()
    }
    pub fn pos(&self, _now: f64) -> f64 {
        let p = if self.time.paused { self.time.pos } else { self.time.pos + (self.mono() - self.time_at).min(1.0) * self.st.speed };
        let d = self.duration();
        if d > 0.0 { p.min(d) } else { p }
    }
    pub fn duration(&self) -> f64 {
        if self.time.duration > 0.0 { self.time.duration } else { self.current.as_deref().and_then(|id| self.track(id)).map(|t| t.duration).unwrap_or(0.0) }
    }
    pub fn playing(&self) -> bool {
        !self.st.paused && !self.st.ended
    }

    pub fn pal(&self, now: f64) -> Palette {
        let t = ((now - self.pal_at) as f32 / 0.9).clamp(0.0, 1.0);
        self.pal_from.lerp(&self.pal_to, anim::ease(t))
    }

    pub fn cmd(&self, c: Cmd) {
        self.eng.player.send(c);
    }
    pub fn play_list(&self, ids: &Arc<Vec<String>>, i: usize) {
        if !ids.is_empty() { self.cmd(Cmd::Play(ids.to_vec(), i.min(ids.len() - 1))); }
    }
    pub fn go(&mut self, p: Page, now: f64) {
        if self.page != p {
            self.back.push(std::mem::replace(&mut self.page, p));
            if self.back.len() > 60 { self.back.remove(0); }
        }
        self.page_at = now;
        self.peek = None;
        self.menu = None;
        if !matches!(self.page, Page::Search(_)) { self.search.clear(); }
    }
    pub fn go_back(&mut self, now: f64) {
        if let Some(p) = self.back.pop() {
            self.page = p;
            self.page_at = now;
            self.peek = None;
            if !matches!(self.page, Page::Search(_)) { self.search.clear(); }
        }
    }
    pub fn open_album(&mut self, id: &str, now: f64) {
        if self.ix.album.contains_key(id) { self.close_now(now, true); self.go(Page::Album(id.into()), now); }
    }
    pub fn open_artist(&mut self, id: &str, now: f64) {
        if self.ix.artist.contains_key(id) { self.close_now(now, true); self.go(Page::Artist(id.into()), now); }
    }
    pub fn album_tracks(&self, id: &str) -> Arc<Vec<String>> {
        Arc::new(self.album(id).map(|a| a.tracks.iter().map(|&t| self.lib.tracks[t].id.clone()).collect()).unwrap_or_default())
    }
    pub fn artist_tracks(&self, id: &str) -> Arc<Vec<String>> {
        let Some(&ri) = self.ix.artist.get(id) else { return Arc::new(vec![]) };
        let mut albums: Vec<usize> = self.lib.artists[ri].albums.iter().filter_map(|x| self.ix.album.get(x).copied()).collect();
        albums.sort_by(|&x, &y| self.lib.albums[y].year.cmp(&self.lib.albums[x].year));
        Arc::new(albums.iter().flat_map(|&a| self.lib.albums[a].tracks.iter().copied()).filter(|&t| self.lib.tracks[t].artist_ids.iter().any(|x| x == id)).map(|t| self.lib.tracks[t].id.clone()).collect())
    }
    pub fn playlist_tracks(&self, id: &str) -> Arc<Vec<String>> {
        if is_auto(id) { return self.auto_tracks(id); }
        Arc::new(self.lists.tracks_of(id, &self.lib))
    }
    pub fn auto_tracks(&self, id: &str) -> Arc<Vec<String>> {
        let Some(&(key, _)) = AUTO.iter().find(|a| a.0 == id) else { return Arc::new(vec![]) };
        if let Some(l) = self.ix.auto.borrow().get(key) { return l.clone(); }
        let lib = &self.lib;
        let list: Vec<String> = match key {
            "auto:top" => {
                let mut v: Vec<(&String, u64, u64)> = self.ix.songs.iter().filter_map(|id| self.hist.get(id).map(|h| (id, h.0, h.1))).filter(|x| x.1 >= 2).collect();
                v.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
                v.into_iter().take(50).map(|x| x.0.clone()).collect()
            }
            "auto:never" => self.ix.songs.iter().filter(|id| !self.hist.contains_key(*id)).take(500).cloned().collect(),
            _ => {
                let since = (crate::core::store::now_secs() - 30.0 * 86400.0) * 1000.0;
                let mut albums: Vec<usize> = (0..lib.albums.len()).filter(|&i| lib.albums[i].added >= since).collect();
                albums.sort_by(|&a, &b| lib.albums[b].added.partial_cmp(&lib.albums[a].added).unwrap_or(std::cmp::Ordering::Equal));
                albums.iter().flat_map(|&a| lib.albums[a].tracks.iter()).take(500).map(|&t| lib.tracks[t].id.clone()).collect()
            }
        };
        let l = Arc::new(list);
        self.ix.auto.borrow_mut().insert(key, l.clone());
        l
    }
    pub fn genres(&self) -> Arc<Groups> {
        if let Some(g) = self.ix.genres.borrow().as_ref() { return g.clone(); }
        let lib = &self.lib;
        let mut map: HashMap<String, (String, Vec<String>)> = HashMap::new();
        for id in self.ix.songs.iter() {
            let Some(&i) = lib.by_id.get(id) else { continue };
            let g = &lib.tracks[i].genre;
            let mut any = false;
            for part in g.split([';', '\0']).map(str::trim).filter(|x| !x.is_empty()) {
                any = true;
                let e = map.entry(w::fold(part)).or_insert_with(|| (part.to_string(), vec![]));
                if e.1.last() != Some(id) { e.1.push(id.clone()); }
            }
            if !any { map.entry(String::new()).or_insert_with(|| (self.t.get("noGenre").to_string(), vec![])).1.push(id.clone()); }
        }
        let mut keys: Vec<String> = map.keys().cloned().collect();
        keys.sort_by(|a, b| (a.is_empty(), a).cmp(&(b.is_empty(), b)));
        let mut out = Groups::default();
        for k in keys {
            let (name, ids) = map.remove(&k).unwrap();
            let cover = ids.iter().filter_map(|t| self.track(t)).map(|t| self.cover_of_album(&t.album_id)).find(|c| !c.is_empty()).unwrap_or_default();
            let ids = Arc::new(ids);
            out.by_key.insert(k.clone(), out.list.len());
            out.roots.push(out.list.len());
            out.list.push(Group { key: k, name, tracks: ids.clone(), own: ids, subs: vec![], cover });
        }
        let g = Arc::new(out);
        *self.ix.genres.borrow_mut() = Some(g.clone());
        g
    }
    pub fn folders(&self) -> Arc<Groups> {
        if let Some(g) = self.ix.folders.borrow().as_ref() { return g.clone(); }
        use std::path::{Path, PathBuf};
        let lib = &self.lib;
        let roots: Vec<PathBuf> = self.cfg.folders.iter().map(PathBuf::from).collect();
        let mut dirs: HashMap<PathBuf, (Vec<usize>, Vec<PathBuf>)> = HashMap::new();
        let mut tops: Vec<PathBuf> = vec![];
        for (i, t) in lib.tracks.iter().enumerate() {
            let p = Path::new(&t.path);
            let Some(dir) = p.parent() else { continue };
            let Some(root) = roots.iter().filter(|r| dir.starts_with(r)).max_by_key(|r| r.as_os_str().len()) else { continue };
            dirs.entry(dir.to_path_buf()).or_default().0.push(i);
            let mut d = dir.to_path_buf();
            while d != *root {
                let Some(up) = d.parent().map(Path::to_path_buf) else { break };
                let e = dirs.entry(up.clone()).or_default();
                if !e.1.contains(&d) { e.1.push(d.clone()); }
                d = up;
            }
            if !tops.contains(root) { tops.push(root.clone()); }
        }
        let mut out = Groups::default();
        fn add(app: &App, dirs: &HashMap<PathBuf, (Vec<usize>, Vec<PathBuf>)>, d: &Path, out: &mut Groups) -> usize {
            let lib = &app.lib;
            let (own, subs) = dirs.get(d).cloned().unwrap_or_default();
            let mut own = own;
            own.sort_by_cached_key(|&i| { let t = &lib.tracks[i]; (t.disc, t.track, w::fold(&t.title)) });
            let mut subs = subs;
            subs.sort_by_cached_key(|s| w::fold(&s.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default()));
            let me = out.list.len();
            let name = d.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| d.to_string_lossy().into_owned());
            let own_ids: Arc<Vec<String>> = Arc::new(own.iter().map(|&i| lib.tracks[i].id.clone()).collect());
            out.list.push(Group { key: d.to_string_lossy().into_owned(), name, tracks: own_ids.clone(), own: own_ids.clone(), subs: vec![], cover: String::new() });
            out.by_key.insert(d.to_string_lossy().into_owned(), me);
            let kids: Vec<usize> = subs.iter().map(|s| add(app, dirs, s, out)).collect();
            let mut all: Vec<String> = own_ids.to_vec();
            for &k in &kids { all.extend(out.list[k].tracks.iter().cloned()); }
            let cover = all.iter().filter_map(|t| app.track(t)).map(|t| app.cover_of_album(&t.album_id)).find(|c| !c.is_empty()).unwrap_or_default();
            let g = &mut out.list[me];
            g.tracks = Arc::new(all);
            g.subs = kids;
            g.cover = cover;
            me
        }
        tops.sort();
        for t in &tops { let i = add(self, &dirs, t, &mut out); out.roots.push(i); }
        let g = Arc::new(out);
        *self.ix.folders.borrow_mut() = Some(g.clone());
        g
    }
    pub fn playlist_name(&self, id: &str) -> String {
        if let Some((_, k)) = AUTO.iter().find(|a| a.0 == id) { return self.t.get(k).to_string(); }
        if id == LIKED { self.t.get("likedSongs").to_string() } else { self.lists.get(id).map(|p| p.name.clone()).unwrap_or_default() }
    }
    pub fn add_many(&mut self, ids: &Arc<Vec<String>>, next: bool, now: f64) {
        if ids.is_empty() { return; }
        self.cmd(Cmd::AddMany(ids.to_vec(), next));
        let n = ids.len().to_string();
        let s = if next { self.t.fmt("addedNext", &[&n]) } else { self.t.fmt("addedQueue", &[&n]) };
        self.toast(s, now);
    }
    pub fn like(&mut self, id: &str, now: f64) {
        let on = self.lists.toggle_like(id);
        let s = self.t.get(if on { "favAdded" } else { "favRemoved" }).to_string();
        self.toast(s, now);
    }
    pub fn show_file(&mut self, id: &str, now: f64) {
        let Some(path) = self.track(id).map(|t| t.path.clone()) else { return };
        let p = std::path::Path::new(&path);
        if !p.exists() { let s = self.t.get("fileGone").to_string(); self.toast(s, now); return; }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.replace('"', ""))).spawn();
        }
        #[cfg(not(windows))]
        if let Some(dir) = p.parent() { let _ = std::process::Command::new("xdg-open").arg(dir).spawn(); }
    }
    pub fn songs_sorted(&mut self) -> Arc<Vec<String>> {
        let mode = self.cfg.sort_songs.clone();
        if let Some((m, l)) = &self.ix.sorted_songs { if *m == mode { return l.clone(); } }
        let lib = self.lib.clone();
        let list: Arc<Vec<String>> = if mode == "artist" { self.ix.songs.clone() } else {
            let mut v: Vec<usize> = self.ix.songs.iter().filter_map(|id| lib.by_id.get(id).copied()).collect();
            let added = |t: &Track| self.ix.album.get(&t.album_id).map(|&a| lib.albums[a].added).unwrap_or(0.0);
            match mode.as_str() {
                "title" => v.sort_by_cached_key(|&i| w::fold(&lib.tracks[i].title)),
                "album" => v.sort_by_cached_key(|&i| (w::fold(&lib.tracks[i].album), lib.tracks[i].disc, lib.tracks[i].track)),
                "year" => v.sort_by(|&a, &b| lib.tracks[b].year.cmp(&lib.tracks[a].year)),
                "added" => v.sort_by(|&a, &b| added(&lib.tracks[b]).partial_cmp(&added(&lib.tracks[a])).unwrap_or(std::cmp::Ordering::Equal)),
                _ => {}
            }
            Arc::new(v.into_iter().map(|i| lib.tracks[i].id.clone()).collect())
        };
        self.ix.sorted_songs = Some((mode, list.clone()));
        list
    }
    pub fn albums_sorted(&mut self) -> Arc<Vec<usize>> {
        let mode = self.cfg.sort_albums.clone();
        if let Some((m, l)) = &self.ix.sorted_albums { if *m == mode { return l.clone(); } }
        let lib = self.lib.clone();
        let mut v = self.ix.albums_sorted.clone();
        match mode.as_str() {
            "title" => v.sort_by_cached_key(|&i| w::fold(&lib.albums[i].title)),
            "year" => v.sort_by(|&a, &b| lib.albums[b].year.cmp(&lib.albums[a].year)),
            "added" => v.sort_by(|&a, &b| lib.albums[b].added.partial_cmp(&lib.albums[a].added).unwrap_or(std::cmp::Ordering::Equal)),
            _ => {}
        }
        let list = Arc::new(v);
        self.ix.sorted_albums = Some((mode, list.clone()));
        list
    }
    pub fn set_autoplay(&mut self, on: bool) {
        self.set_opt("autoplay", json!(on));
        self.mix = Mix::default();
    }
    fn autoplay(&mut self) {
        if !self.cfg.autoplay || self.st.repeat != "NONE" || self.queue.is_empty() { self.mix.ids.clear(); self.mix.key.clear(); return; }
        let last = self.queue.last().cloned().unwrap_or_default();
        let key = format!("{last}|{}|{}", self.queue.len(), self.lib.tracks.len());
        if key != self.mix.key {
            let skip: HashSet<String> = self.queue.iter().cloned().collect();
            let recent: Vec<String> = self.queue.iter().rev().take(4).cloned().collect();
            let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
            let hist = &self.hist;
            let ids = suggest(&self.lib, &self.lists, &recent, &skip, |id| hist.get(id).map(|h| now_ms.saturating_sub(h.1) as f64 / 1000.0), 20);
            self.mix = Mix { key: key.clone(), ids, added: std::mem::take(&mut self.mix.added) };
        }
        let at_end = self.st.index >= 0 && self.st.index as usize + 1 >= self.queue.len();
        if at_end && !self.mix.ids.is_empty() && self.mix.added != key {
            self.mix.added = key;
            self.cmd(Cmd::AddMany(self.mix.ids.clone(), false));
        }
    }
    pub fn tracks_n(&self, n: usize) -> String {
        if n == 1 { self.t.get("track1").to_string() } else { self.t.fmt("tracksN", &[&n.to_string()]) }
    }
    pub fn toast(&mut self, s: String, now: f64) {
        self.toast = Some((s, now));
    }
    pub fn set_opt(&mut self, k: &str, v: Value) {
        if self.eng.set(k, v) { self.cfg = self.eng.store.get(); }
    }
    pub fn show_tab(&mut self, k: Tab, now: f64, animate: bool) {
        if self.tab != k && animate { self.tab_at = now; }
        self.tab = k;
        self.bare = false;
        if k == Tab::Lyrics { self.ly.line = -1; } else { self.center_queue = true; }
    }
    pub fn open_now(&mut self, now: f64, from: Rect) {
        if self.current.is_none() || self.now.open || self.now.leaving.is_some() { return; }
        self.now = Now { open: true, at: now, leaving: None, from };
        self.peek = None;
        self.menu = None;
        self.side_tab = self.tab;
        let t = self.now_tab;
        self.show_tab(t, now, false);
        self.ly.line = -1;
    }
    pub fn close_now(&mut self, now: f64, instant: bool) {
        if !self.now.open || self.now.leaving.is_some() { return; }
        if instant { self.finish_close(now); } else { self.now.leaving = Some(now); }
    }
    pub fn finish_close(&mut self, now: f64) {
        self.now.open = false;
        self.now.leaving = None;
        self.now_tab = self.tab;
        let t = self.side_tab;
        self.show_tab(t, now, false);
        self.tab_at = now;
        self.ly.line = -1;
    }
    pub fn quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        self.eng.quit();
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
    pub fn hide(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        self.hidden = true;
        self.peek = None;
        self.menu = None;
    }
    pub fn set_lang(&mut self, code: &str, ctx: &egui::Context) {
        self.set_opt("lang", json!(code));
        self.t = Texts::new(&locale(&self.cfg.lang));
        if cjk(&self.t.lang) || self.ix.exotic { theme::fonts(ctx, true, self.t.lang == "zh"); self.fonts_exotic = true; }
        if self.tray.is_some() {
            self.tray = None;
            let (tx, c) = (self.ext_tx.clone(), ctx.clone());
            self.tray = Tray::new(&self.t, move |cmd| { let _ = tx.send(Ext::Tray(cmd)); c.request_repaint(); });
        }
    }
    pub fn set_mini(&mut self, on: bool) {
        self.mini_due = on;
        if !on { self.mini = false; }
    }
    pub fn show(&mut self, ctx: &egui::Context) {
        self.mini = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        #[cfg(windows)]
        if let Some(h) = self.hwnd {
            use windows_sys::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_SHOW};
            unsafe { ShowWindow(h as _, SW_SHOW); SetForegroundWindow(h as _); }
        }
        self.hidden = false;
        ctx.request_repaint();
    }
    pub fn close_window(&mut self, ctx: &egui::Context) {
        if self.cfg.close_to_tray { self.hide(ctx); } else { self.quit(ctx); }
    }
    pub fn set_global(&mut self, map: store::Keys) {
        let v = serde_json::to_value(&map).unwrap_or(json!({}));
        if self.eng.set("global", v) {
            self.cfg = self.eng.store.get();
            self.failed = self.hotkeys.set(&self.cfg.global);
        }
    }
    pub fn set_media_keys(&mut self, on: bool, ctx: &egui::Context) {
        self.set_opt("mediaKeys", json!(on));
        self.media = if on { media_on(self.hwnd, &self.eng, &self.ext_tx, ctx) } else { Media::off() };
    }
    pub fn run_action(&mut self, a: &str, ctx: &egui::Context, now: f64) {
        match a {
            "search" => { self.close_now(now, true); self.focus_search = true; }
            "nowPlaying" => { if self.now.open { self.close_now(now, false) } else { self.open_now(now, Rect::NOTHING) } }
            "showApp" => { if self.hidden || !ctx.input(|i| i.viewport().focused.unwrap_or(true)) { self.show(ctx) } else { self.hide(ctx) } }
            _ => self.eng.action(a),
        }
    }

    fn drain(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Ev::State(s) => self.on_state(s, now),
                Ev::Time(t) => {
                    self.time = t;
                    self.time_at = self.mono();
                }
                Ev::FileError(id) => {
                    let name = self.track(&id).map(|t| t.title.clone()).unwrap_or_default();
                    let s = self.t.fmt("fileError", &[&name]);
                    self.toast(s, now);
                }
                Ev::EngineError => { let s = self.t.get("engineError").to_string(); self.toast(s, now); }
                Ev::Missing => self.missing = true,
                Ev::Ready(v) => { self.engine_ver = v; self.missing = false; }
                Ev::Resumed(p) => { let s = self.t.fmt("resumed", &[&w::clock(p)]); self.toast(s, now); }
                Ev::Played(id, n, at) => { self.hist.insert(id, (n, at)); self.ix.auto.borrow_mut().clear(); *self.ix.home.borrow_mut() = None; }
                Ev::Progress(d, t, end) => self.scanning = if end || t == 0 { None } else { Some((d, t)) },
                Ev::Library => {
                    let v = self.eng.view();
                    let (before, after) = (self.lib.tracks.len(), v.tracks.len());
                    if before > 0 && after > before { let s = self.t.fmt("newMusic", &[&(after - before).to_string()]); self.toast(s, now); }
                    self.use_library(v);
                    self.img.forget_missing();
                    if let (Page::Album(a), Some(t)) = (&self.page, self.edited.take()) {
                        if self.album(a).is_none() { if let Some(n) = self.track(&t).map(|t| t.album_id.clone()) { self.page = Page::Album(n); } }
                    }
                }
                Ev::Edited(ok, failed) => {
                    let mut s = match ok { 0 => String::new(), 1 => self.t.get("tagSaved1").to_string(), n => self.t.fmt("tagSaved", &[&n.to_string()]) };
                    if let Some((name, why)) = failed {
                        let f = if why == "unsupported" { self.t.get("tagUnsupported").to_string() } else { self.t.fmt("tagFailed", &[&name]) };
                        s = if s.is_empty() { f } else { format!("{s}. {f}") };
                    }
                    self.toast(s, now);
                }
                Ev::Lyrics(id, v) => {
                    if self.current.as_deref() == Some(id.as_str()) {
                        let (l, off) = lyrics::build(&v);
                        self.ly.lyr = l;
                        self.ly.off = off;
                        self.ly.gen += 1;
                        self.ly.line = -1;
                        self.ly.scroll = 0.0;
                        self.ly.glides.clear();
                    }
                }
                Ev::Devices(d) => self.devices = d,
                Ev::Folders(f) => { self.cfg.folders = f; *self.ix.folders.borrow_mut() = None; }
                Ev::MpvPicked(ok) => {
                    if ok {
                        self.missing = false;
                        self.settings = false;
                        let s = self.t.fmt("engineOk", &[""]);
                        self.toast(s, now);
                    }
                }
            }
        }
        while let Ok(e) = self.ext_rx.try_recv() {
            match e {
                Ext::Tray(TrayCmd::Toggle) => self.cmd(Cmd::Toggle),
                Ext::Tray(TrayCmd::Next) => self.cmd(Cmd::Next),
                Ext::Tray(TrayCmd::Prev) => self.cmd(Cmd::Prev),
                Ext::Tray(TrayCmd::Show) | Ext::Show => self.show(ctx),
                Ext::Open(files) => { self.open_files(&files, now); self.show(ctx); }
                Ext::Tray(TrayCmd::Quit) => self.quit(ctx),
                Ext::Action(a) => self.run_action(&a, ctx, now),
            }
        }
        if (self.ix.exotic || self.settings) && !self.fonts_exotic && !cjk(&self.t.lang) {
            self.fonts_exotic = true;
            theme::fonts(ctx, true, self.t.lang == "zh");
        }
    }

    fn on_state(&mut self, s: PState, now: f64) {
        if let Some(q) = &s.queue { self.queue = q.clone(); }
        if let Some(k) = &s.keys { self.keys = k.clone(); }
        let id = usize::try_from(s.index).ok().and_then(|i| self.queue.get(i).cloned()).filter(|id| self.lib.by_id.contains_key(id));
        let other = id != self.current;
        self.st = s;
        if other {
            if id.is_some() && self.current.is_some() && !self.st.paused && self.cfg.popup && (self.hidden || self.minimized) { self.popup_due = true; }
            self.current = id.clone();
            self.center_queue = true;
            match id {
                Some(id) => {
                    self.time = PTime { pos: 0.0, duration: self.track(&id).map(|t| t.duration).unwrap_or(0.0), paused: self.st.paused };
                    self.time_at = self.mono();
                    let gen = self.ly.gen + 1;
                    self.ly = LyrState { id: id.clone(), lyr: Lyr::Note("searching"), off: 0.0, line: -1, asked_at: self.mono(), asked: false, scroll: 0.0, glides: vec![], touch: -100.0, gen };
                }
                None => {
                    self.ly.lyr = Lyr::Note("emptyQueue");
                    self.ly.gen += 1;
                    self.close_now(now, true);
                }
            }
        }
    }

    fn ask_lyrics(&mut self) {
        if !self.ly.asked && self.mono() - self.ly.asked_at > 0.3 {
            self.ly.asked = true;
            if let Some(id) = self.current.clone() { self.eng.lyrics(&id); }
        }
    }

    fn follow_palette(&mut self, now: f64) {
        let key = self.current.as_deref().map(|id| self.cover_of(id)).unwrap_or_default();
        let target = if key.is_empty() { Some(Palette::default()) } else { self.img.palette(&key) };
        if let Some(p) = target {
            if key != self.pal_key || p != self.pal_to {
                self.pal_from = self.pal(now);
                self.pal_to = p;
                self.pal_at = now;
                self.pal_key = key;
            }
        }
    }

    fn update_system(&mut self, now: f64) {
        let playing = self.playing();
        let (media, tray) = (self.media.needs(self.current.as_deref(), playing), self.last_tray_playing.as_ref() != Some(&(playing, self.current.clone())));
        if !media && !(tray && self.tray.is_some()) { return; }
        let meta = self.current.as_deref().and_then(|id| self.track(id)).map(|t| Meta {
            id: t.id.clone(), title: t.title.clone(), artist: t.artist.clone(), album: t.album.clone(), duration: t.duration,
            cover: { let c = self.cover_of_album(&t.album_id); (!c.is_empty()).then(|| self.eng.lib.cover_dir.join(format!("{c}.jpg"))) },
        });
        let pos = self.pos(now);
        self.media.update(meta.as_ref(), playing, pos);
        if let Some(tray) = &self.tray {
            let key = (playing, self.current.clone());
            if self.last_tray_playing.as_ref() != Some(&key) {
                tray.playing(playing);
                tray.tooltip(&meta.as_ref().map(|m| if m.artist.is_empty() { m.title.clone() } else { format!("{} · {}", m.title, m.artist) }).unwrap_or_else(|| crate::NAME.into()).chars().take(120).collect::<String>());
                self.last_tray_playing = Some(key);
            }
        }
    }

    fn keyboard(&mut self, ctx: &egui::Context, now: f64) {
        let events = ctx.input(|i| i.events.clone());
        let search = Id::new("buscar");
        let name_box = Id::new("nombre-playlist");
        if let Some(f) = ctx.memory(|m| m.focused()) { if f != search && f != name_box && self.prompt.is_none() { ctx.memory_mut(|m| m.surrender_focus(f)); } }
        let typing = ctx.memory(|m| m.has_focus(search) || m.has_focus(name_box)) || self.prompt.is_some();
        for e in events {
            let egui::Event::Key { key, physical_key, pressed: true, modifiers, repeat, .. } = e else { continue };
            let k = physical_key.unwrap_or(key);
            if let Some((action, global)) = self.capture.clone() {
                super::settings::capture_key(self, &action, global, k, modifiers, now);
                continue;
            }
            if k == Key::Escape {
                if self.prompt.is_some() { self.prompt = None; }
                else if self.settings { self.settings = false; }
                else if self.menu.is_some() { self.menu = None; }
                else if self.now.open { self.close_now(now, false); }
                else if typing || !self.search.is_empty() {
                    self.search.clear();
                    ctx.memory_mut(|m| m.surrender_focus(Id::new("buscar")));
                    if matches!(self.page, Page::Search(_)) { self.go_back(now); }
                }
                continue;
            }
            if k == Key::F11 { let f = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)); ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!f)); continue; }
            if modifiers.alt && k == Key::ArrowLeft { self.go_back(now); continue; }
            let Some(acc) = accel(k, modifiers) else { continue };
            let Some(action) = self.cfg.keys.iter().find(|(_, v)| **v == acc).map(|(a, _)| a.clone()) else { continue };
            if typing && action != "search" { continue; }
            if self.settings && action != "playPause" { continue; }
            if repeat && !matches!(action.as_str(), "seekFwd" | "seekBack" | "volUp" | "volDown") { continue; }
            self.run_action(&action, ctx, now);
        }
    }

    fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let full = ctx.content_rect();
        let black = self.cfg.theme == "black";
        let pal = self.pal(now);
        if now - self.pal_at < 0.95 { ctx.request_repaint(); }
        let p = ui.painter().clone();
        if black { p.rect_filled(full, 0.0, Color32::BLACK); } else { background(&p, full, &pal); }
        let full_w = (full.width() * 0.27).clamp(330.0, 470.0);
        let narrow = full.width() < 900.0;
        let idle = self.queue.is_empty() && self.current.is_none();
        let shown = !self.cfg.panel_off && !narrow && !idle;
        let k = super::anim::to(&ctx, Id::new("panel-visible"), if shown { 1.0 } else { 0.0 }, 300.0, super::anim::ease);
        let panel_w = (full_w * k).round();
        let main = Rect::from_min_max(Pos2::new(full.left(), full.top() + TOP), Pos2::new(full.right() - panel_w, full.bottom() - BAR));
        if let Page::Album(id) = &self.page {
            if !black {
                let c = self.cover_of_album(id);
                super::pages::blurred_bg(self, &p, full, &c, now, true);
            }
        }
        super::pages::show(self, ui, main, now, &pal);
        if panel_w > 0.5 && !self.now.open {
            let pr = Rect::from_min_size(Pos2::new(full.right() - panel_w, full.top() + TOP), Vec2::new(full_w, full.height() - TOP - BAR));
            let mut pu = ui.new_child(egui::UiBuilder::new().max_rect(pr).id_salt("panel-capa"));
            pu.set_clip_rect(pr.intersect(full));
            super::panel::show(self, &mut pu, pr, now, &pal, false);
        }
        self.top_bar(ui, full, now, &pal, black);
        super::bar::show(self, ui, Rect::from_min_max(Pos2::new(full.left(), full.bottom() - BAR), full.max), now, &pal, black);
        if self.now.open { super::bar::big(self, ui, full, now, &pal, black); }
        let mut top = ui.new_child(egui::UiBuilder::new().max_rect(full).layer_id(egui::LayerId::new(egui::Order::Foreground, Id::new("encima"))));
        self.window_controls(&mut top, full);
        super::overlay::show(self, &mut top, full, now, &pal, black, panel_w);
        resize_edges(&mut top, full);
    }

    fn top_bar(&mut self, ui: &mut Ui, full: Rect, now: f64, pal: &Palette, black: bool) {
        let p = ui.painter().clone();
        let r = Rect::from_min_size(full.min, Vec2::new(full.width(), TOP));
        if self.now.open { return; }
        p.rect_filled(r, 0.0, if black { Color32::BLACK } else { theme::alpha(pal.base, 0.62) });
        let drag = ui.interact(r, Id::new("arrastrar"), Sense::click_and_drag());
        if drag.drag_started() { ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag); }
        if drag.double_clicked() { let m = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false)); ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!m)); }
        let mut x = r.left() + 20.0;
        if let Some(t) = &self.logo(ui.ctx()) {
            p.image(t.id(), Rect::from_center_size(Pos2::new(x + 13.0, r.center().y), Vec2::splat(26.0)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        x += 35.0;
        let lr = w::text(ui, &p, Pos2::new(x, r.center().y), crate::NAME, 17.0, W::Bold, Color32::WHITE, 140.0, Align2::LEFT_CENTER);
        x = lr.right() + 10.0;
        let head_end = x;
        if !self.back.is_empty() {
            let b = w::icon_btn(ui, &mut self.icons, Id::new("atras"), Pos2::new(x + 20.0, r.center().y), 40.0, "back", 20.0, 1.6, Fill::None, Color32::WHITE, None, theme::card2());
            if b.clicked() { self.go_back(now); }
            b.on_hover_text(self.t.get("back"));
        }
        let names = [(Page::Home, "home"), (Page::Songs, "songs"), (Page::Artists, "artists"), (Page::Albums, "albums"), (Page::Playlists, "playlists")];
        let widths: Vec<f32> = names.iter().map(|(_, k)| w::galley(ui, self.t.get(k), 14.0, W::Regular, Color32::WHITE, 300.0).size().x + 26.0).collect();
        let total: f32 = widths.iter().sum::<f32>() + 4.0 * (names.len() - 1) as f32;
        let start = head_end + if self.back.is_empty() { 4.0 } else { 46.0 };
        let mut nx = if full.width() > 1500.0 { (full.center().x - total / 2.0).max(start) } else { start };
        for ((pg, k), wdt) in names.iter().zip(widths) {
            let br = Rect::from_min_size(Pos2::new(nx, r.center().y - 18.0), Vec2::new(wdt, 36.0));
            let h = w::hit(ui, br, Id::new(("nav", *k)));
            if h.hovered() { p.rect_filled(br, 5.0, theme::card()); }
            w::text(ui, &p, br.center(), self.t.get(k), 14.0, W::Regular, Color32::WHITE, 300.0, Align2::CENTER_CENTER);
            let here = self.page == *pg || (matches!(self.page, Page::Playlist(_)) && *pg == Page::Playlists)
                || (matches!(self.page, Page::Genres | Page::Genre(_) | Page::Folders | Page::Folder(_)) && *pg == Page::Songs);
            if here { p.rect_filled(Rect::from_center_size(Pos2::new(br.center().x, br.bottom() - 3.5), Vec2::new(18.0, 3.0)), 2.0, pal.accent); }
            if h.clicked() { self.back.clear(); self.page = pg.clone(); self.page_at = now; self.search.clear(); self.peek = None; }
            nx += wdt + 4.0;
        }
        let right = full.right() - 144.0;
        let gear = w::icon_btn(ui, &mut self.icons, Id::new("ajustes"), Pos2::new(right - 20.0, r.center().y), 40.0, "gear", 20.0, 1.6, Fill::None, Color32::WHITE, None, theme::card2());
        if gear.clicked() { self.settings = true; self.menu = None; self.peek = None; self.eng.devices(); }
        let sw = (full.width() * 0.18).clamp(170.0, 300.0);
        let sr = Rect::from_min_size(Pos2::new(right - 46.0 - sw, r.center().y - 19.0), Vec2::new(sw, 38.0));
        self.search_box(ui, sr, now);
        if let Some((d, t)) = self.scanning {
            let s = self.t.fmt("scanning", &[&d.to_string(), &t.to_string()]);
            w::text(ui, &p, Pos2::new(sr.left() - 12.0, r.center().y), &s, 12.0, W::Regular, theme::dim(), 260.0, Align2::RIGHT_CENTER);
        }
    }

    fn logo(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let id = Id::new("logo");
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) { return Some(t); }
        let img = image::load_from_memory(include_bytes!("../../assets/icon.png")).ok()?.resize(64, 64, image::imageops::FilterType::Lanczos3).to_rgba8();
        let t = ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()), egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        Some(t)
    }

    fn search_box(&mut self, ui: &mut Ui, r: Rect, now: f64) {
        let id = Id::new("buscar");
        let focused = ui.ctx().memory(|m| m.has_focus(id));
        let p = ui.painter().clone();
        p.rect_filled(r, 5.0, if focused { theme::card2() } else { theme::card() });
        self.icons.paint(ui.ctx(), &p, "search", Rect::from_center_size(Pos2::new(r.left() + 21.0, r.center().y), Vec2::splat(18.0)), 1.6, Fill::None, if focused { Color32::WHITE } else { theme::dim() });
        let tr = Rect::from_min_max(Pos2::new(r.left() + 38.0, r.top() + 9.0), Pos2::new(r.right() - 10.0, r.bottom() - 9.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(tr));
        let before = self.search.clone();
        let te = egui::TextEdit::singleline(&mut self.search).id(id).frame(egui::Frame::NONE).hint_text(egui::RichText::new(self.t.get("search")).color(theme::dim())).font(w::font(14.0, W::Regular)).text_color(Color32::WHITE).char_limit(120).desired_width(tr.width());
        child.add(te);
        if self.focus_search {
            self.focus_search = false;
            ui.ctx().memory_mut(|m| m.request_focus(id));
        }
        if self.search != before { self.search_at = Some(now); }
        if let Some(at) = self.search_at {
            if now - at > 0.22 {
                self.search_at = None;
                let q = self.search.trim().to_string();
                if q.is_empty() {
                    if matches!(self.page, Page::Search(_)) { self.go_back(now); }
                } else if matches!(self.page, Page::Search(_)) {
                    self.page = Page::Search(q);
                    self.page_at = now;
                } else {
                    self.go(Page::Search(q), now);
                    self.search = self.search.trim_start().to_string();
                }
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
            }
        }
    }

    fn window_controls(&mut self, ui: &mut Ui, full: Rect) {
        let p = ui.painter().clone();
        let small = self.now.open;
        let (bw, bh) = if small { (42.0, 32.0) } else { (46.0, TOP) };
        let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        let items = [("wmin", "minimize"), (if max { "wres" } else { "wmax" }, "maximize"), ("wclose", "close")];
        for (i, (ic, label)) in items.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(full.right() - bw * (3 - i) as f32, full.top()), Vec2::new(bw, bh));
            let h = ui.interact(r, Id::new(("ventana", i)), Sense::click());
            if h.hovered() { p.rect_filled(r, 0.0, if i == 2 { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { theme::card2() }); }
            self.icons.paint(ui.ctx(), &p, ic, Rect::from_center_size(r.center(), Vec2::splat(16.0)), 1.2, Fill::None, Color32::WHITE);
            let clicked = h.clicked();
            h.on_hover_text(self.t.get(label));
            if clicked {
                match i {
                    0 => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                    1 => ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max)),
                    _ => { let c = ui.ctx().clone(); self.close_window(&c); }
                }
            }
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(t) = self.test.as_mut() {
            if let Some(evs) = t.inject.pop_front() { raw.events.extend(evs); ctx.request_repaint(); }
        }
    }
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        self.drain(ctx);
        if std::mem::take(&mut self.popup_due) && !self.mini { super::popup::ask(self, ctx); }
        if std::mem::take(&mut self.mini_due) {
            self.hide(ctx);
            self.mini = true;
            self.mini_shaped = false;
            self.popup = None;
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        }
        let now = ctx.input(|i| i.time);
        if !self.open_at_start.is_empty() { let f = std::mem::take(&mut self.open_at_start); self.open_files(&f, now); }
        self.ask_lyrics();
        self.update_system(now);
        self.taskbar.update(self.playing(), self.current.is_some());
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if self.cfg.close_to_tray {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.hide(ctx);
            } else {
                self.quitting = true;
                self.eng.quit();
            }
        }
        self.autoplay();
        if !self.ly.asked { ctx.request_repaint_after(std::time::Duration::from_millis(320)); }
        if self.hidden && self.playing() { ctx.request_repaint_after(std::time::Duration::from_secs(1)); }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        self.img.poll(&ctx);
        self.follow_palette(now);
        if !self.hidden && !self.minimized {
            self.keyboard(&ctx, now);
            self.frame(ui);
        }
        super::popup::show(self, &ctx);
        super::mini::show(self, &ctx);
        if self.playing() && self.current.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(250)); }
        if let Some(mut s) = self.test.take() {
            if s.step(self, &ctx, now) { self.test = Some(s); }
        }
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.eng.quit();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.07, 0.078, 0.09, 1.0]
    }
}

fn by_artist(a: &Album, b: &Album) -> std::cmp::Ordering {
    let name = |x: &Album| w::fold(&x.artist);
    name(a).cmp(&name(b)).then(a.year.cmp(&b.year)).then_with(|| w::fold(&a.title).cmp(&w::fold(&b.title)))
}

fn style(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.visuals = egui::Visuals::dark();
        s.visuals.panel_fill = Color32::TRANSPARENT;
        s.visuals.window_fill = theme::BASE;
        s.visuals.selection.bg_fill = theme::white(0.25);
        s.visuals.selection.stroke = egui::Stroke::new(1.0, Color32::WHITE);
        s.visuals.text_cursor.stroke = egui::Stroke::new(1.5, Color32::WHITE);
        s.visuals.extreme_bg_color = Color32::TRANSPARENT;
        s.spacing.scroll = egui::style::ScrollStyle { bar_width: 6.0, floating: true, ..egui::style::ScrollStyle::thin() };
        // The bounce at the end of a list looked like a jump with trackpads
        s.spacing.scroll.kinetic.rubber_band = false;
        s.visuals.widgets.inactive.bg_fill = theme::white(0.25);
        s.interaction.selectable_labels = false;
        s.animation_time = 0.18;
        s.url_in_tooltip = false;
    });
}

pub fn background(p: &egui::Painter, r: Rect, pal: &Palette) {
    let (cols, rows) = (28, 18);
    let mut m = egui::Mesh::default();
    let base = egui::Rgba::from(pal.base);
    let spots = [
        (Pos2::new(0.08, -0.08), Vec2::new(0.95, 1.05), egui::Rgba::from(pal.deep[0]), 0.84),
        (Pos2::new(1.04, 1.04), Vec2::new(0.85, 0.95), egui::Rgba::from(pal.deep[1]), 0.82),
        (Pos2::new(0.38, 1.16), Vec2::new(0.90, 0.70), egui::Rgba::from(pal.deep[2]), 0.80),
    ];
    for j in 0..=rows {
        for i in 0..=cols {
            let (u, v) = (i as f32 / cols as f32, j as f32 / rows as f32);
            let mut c = base;
            for (at, size, col, stop) in spots.iter().rev() {
                let d = (((u - at.x) / size.x).powi(2) + ((v - at.y) / size.y).powi(2)).sqrt();
                let a = (1.0 - d / stop).clamp(0.0, 1.0);
                let a = a * a * (3.0 - 2.0 * a) * 0.5 + a * 0.5;
                c = *col * a + c * (1.0 - a);
            }
            m.colored_vertex(Pos2::new(r.left() + u * r.width(), r.top() + v * r.height()), Color32::from(c));
        }
    }
    let wv = cols + 1;
    for j in 0..rows {
        for i in 0..cols {
            let a = (j * wv + i) as u32;
            m.add_triangle(a, a + 1, a + wv as u32 + 1);
            m.add_triangle(a, a + wv as u32 + 1, a + wv as u32);
        }
    }
    p.add(egui::Shape::mesh(m));
}

fn resize_edges(ui: &mut Ui, r: Rect) {
    use egui::{CursorIcon, ResizeDirection as D};
    let vp = ui.ctx().input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
    if vp.0 || vp.1 { return; }
    let e = 5.0;
    let zones = [
        (Rect::from_min_max(r.min, Pos2::new(r.left() + e, r.bottom())), D::West, CursorIcon::ResizeWest),
        (Rect::from_min_max(Pos2::new(r.right() - e, r.top()), r.max), D::East, CursorIcon::ResizeEast),
        (Rect::from_min_max(r.min, Pos2::new(r.right(), r.top() + e)), D::North, CursorIcon::ResizeNorth),
        (Rect::from_min_max(Pos2::new(r.left(), r.bottom() - e), r.max), D::South, CursorIcon::ResizeSouth),
        (Rect::from_min_size(r.min, Vec2::splat(e * 2.0)), D::NorthWest, CursorIcon::ResizeNorthWest),
        (Rect::from_min_size(Pos2::new(r.right() - e * 2.0, r.top()), Vec2::splat(e * 2.0)), D::NorthEast, CursorIcon::ResizeNorthEast),
        (Rect::from_min_size(Pos2::new(r.left(), r.bottom() - e * 2.0), Vec2::splat(e * 2.0)), D::SouthWest, CursorIcon::ResizeSouthWest),
        (Rect::from_min_size(Pos2::new(r.right() - e * 2.0, r.bottom() - e * 2.0), Vec2::splat(e * 2.0)), D::SouthEast, CursorIcon::ResizeSouthEast),
    ];
    for (i, (z, d, c)) in zones.into_iter().enumerate() {
        let h = ui.interact(z, Id::new(("borde", i)), Sense::drag());
        if h.hovered() || h.dragged() { ui.ctx().set_cursor_icon(c); }
        if h.drag_started() { ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(d)); }
    }
}

pub fn accel(k: Key, m: egui::Modifiers) -> Option<String> {
    use Key::*;
    let name = match k {
        ArrowDown => "ArrowDown", ArrowLeft => "ArrowLeft", ArrowRight => "ArrowRight", ArrowUp => "ArrowUp",
        Space => "Space", Enter => "Enter", Tab => "Tab", Backspace => "Backspace", Delete => "Delete", Insert => "Insert",
        Home => "Home", End => "End", PageUp => "PageUp", PageDown => "PageDown", Escape => "Escape",
        Minus => "Minus", Equals => "Equal", Comma => "Comma", Period => "Period", Slash => "Slash", Semicolon => "Semicolon",
        Quote => "Quote", Backslash => "Backslash", OpenBracket => "BracketLeft", CloseBracket => "BracketRight", Backtick => "Backquote",
        Num0 => "0", Num1 => "1", Num2 => "2", Num3 => "3", Num4 => "4", Num5 => "5", Num6 => "6", Num7 => "7", Num8 => "8", Num9 => "9",
        F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6", F7 => "F7", F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F12 => "F12",
        F13 => "F13", F14 => "F14", F15 => "F15", F16 => "F16", F17 => "F17", F18 => "F18", F19 => "F19", F20 => "F20", F21 => "F21", F22 => "F22", F23 => "F23", F24 => "F24",
        other => {
            let n = other.name();
            if n.len() == 1 && n.chars().all(|c| c.is_ascii_alphabetic()) { return Some(mods(m, &n.to_uppercase())); }
            return None;
        }
    };
    Some(mods(m, name))
}
fn mods(m: egui::Modifiers, k: &str) -> String {
    let mut s = String::new();
    if m.ctrl || (m.command && !cfg!(target_os = "macos")) { s.push_str("Ctrl+"); }
    if m.alt { s.push_str("Alt+"); }
    if m.shift { s.push_str("Shift+"); }
    if m.mac_cmd { s.push_str("Super+"); }
    s.push_str(k);
    s
}

fn locale(choice: &str) -> String {
    if choice != "auto" && !choice.is_empty() { return choice.to_string(); }
    std::env::var("MELO_LANG").ok().filter(|_| cfg!(debug_assertions)).or_else(sys_locale::get_locale).unwrap_or_else(|| "en".into())
}
fn cjk(lang: &str) -> bool { matches!(lang, "zh" | "ja") }

fn window_handle(cc: &eframe::CreationContext) -> Option<isize> {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(h) = cc.window_handle() {
            if let RawWindowHandle::Win32(w) = h.as_raw() { return Some(w.hwnd.get()); }
        }
        None
    }
    #[cfg(not(windows))]
    {
        let _ = cc;
        None
    }
}

fn media_on(hwnd: Option<isize>, eng: &Arc<Engine>, tx: &Sender<Ext>, ctx: &egui::Context) -> Media {
    let (tx, c) = (tx.clone(), ctx.clone());
    Media::on(hwnd.map(|h| h as *mut std::ffi::c_void), eng.player.clone(), move || { let _ = tx.send(Ext::Show); c.request_repaint(); })
}

pub fn lyr_key(l: &Lyr) -> Option<&'static str> {
    if let Lyr::Note(k) = l { Some(k) } else { None }
}

pub use self::App as FudaAstraApp;

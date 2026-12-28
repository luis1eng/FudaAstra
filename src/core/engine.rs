use super::library::{self, Library, View};
use super::lyrics::{self, Lyrics};
use super::player::{self, Cmd, Handle, Out};
use super::store::{self, Later, Settings, Store};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct PState {
    pub queue: Option<Arc<Vec<String>>>,
    pub keys: Option<Arc<Vec<u64>>>,
    pub index: i64,
    pub paused: bool,
    pub volume: f64,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: String,
    pub ended: bool,
    pub ready: bool,
    pub missing: bool,
    pub sleep_at: Option<f64>,
    pub sleep_end: bool,
    pub speed: f64,
}
impl PState {
    fn from(v: &Value) -> Self {
        Self {
            queue: v["queue"].as_array().map(|q| Arc::new(q.iter().filter_map(|x| x.as_str().map(String::from)).collect())),
            keys: v["keys"].as_array().map(|q| Arc::new(q.iter().filter_map(|x| x.as_u64()).collect())),
            index: v["index"].as_i64().unwrap_or(-1),
            paused: v["paused"].as_bool().unwrap_or(true),
            volume: v["volume"].as_f64().unwrap_or(80.0),
            muted: v["muted"].as_bool().unwrap_or(false),
            shuffle: v["shuffle"].as_bool().unwrap_or(false),
            repeat: v["repeat"].as_str().unwrap_or("NONE").to_string(),
            ended: v["ended"].as_bool().unwrap_or(false),
            ready: v["ready"].as_bool().unwrap_or(false),
            missing: v["missing"].as_bool().unwrap_or(false),
            sleep_at: v["sleepAt"].as_f64(),
            sleep_end: v["sleepEnd"].as_bool().unwrap_or(false),
            speed: v["speed"].as_f64().unwrap_or(1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PTime {
    pub pos: f64,
    pub duration: f64,
    pub paused: bool,
}

#[derive(Debug)]
pub enum Ev {
    State(PState),
    Time(PTime),
    FileError(String),
    EngineError,
    Missing,
    Ready(String),
    Played(String, u64, u64),
    Resumed(f64),
    Progress(usize, usize, bool),
    Library,
    Lyrics(String, Value),
    Devices(Vec<(String, String)>),
    Folders(Vec<String>),
    MpvPicked(bool),
    Edited(usize, Option<(String, String)>),
}

struct Mirror {
    queue: Arc<Vec<String>>,
    index: i64,
    shuffle: bool,
    pos: f64,
    playing: bool,
    long: Option<String>,
    saved: f64,
}

const LONG: f64 = 20.0 * 60.0;

pub struct Engine {
    pub store: Arc<Store>,
    pub lib: Arc<Library>,
    pub lyrics: Arc<Lyrics>,
    pub player: Handle,
    pub data: PathBuf,
    plays: Mutex<Map<String, Value>>,
    history: Later<Map<String, Value>>,
    places: Mutex<Map<String, Value>>,
    places_file: Later<Map<String, Value>>,
    session: Later<Value>,
    mirror: Mutex<Mirror>,
    power: Mutex<Option<Sender<bool>>>,
    tx: Mutex<Sender<Ev>>,
    wake: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    quitting: AtomicBool,
    version: Mutex<(String, bool)>,
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
    changed_at: Arc<Mutex<Option<std::time::Instant>>>,
}

/// Only for automated tests, never in release builds
pub fn test_dir() -> Option<PathBuf> {
    if cfg!(debug_assertions) { std::env::var_os("MELO_TEST_DIR").map(PathBuf::from) } else { None }
}

pub const DATA_FILE: &str = "data.txt";

/// Data folder: the one chosen in the installer (data.txt next to the exe), else `Data` next to the exe
/// (portable; on Linux only if it already exists), else the system data folder
pub fn data_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        if let Some(d) = test_dir() { return d.join("datos"); }
        let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
        let chosen = exe_dir.as_ref().and_then(|d| read_data_file(&d.join(DATA_FILE)).or_else(|| read_data_file(&d.join("datos.txt"))));
        let wanted = chosen.or_else(|| exe_dir.map(|d| { rename_old(&d.join("Datos"), &d.join("Data")); d.join("Data") }).filter(|d| cfg!(windows) || d.is_dir()));
        let dir = match wanted {
            Some(d) if writable(&d) => d,
            _ => dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("FudaAstra"),
        };
        migrate(&dir);
        dir
    }).clone()
}

/// Reads the installer's data.txt (UTF-16 with BOM or UTF-8). Accepts only one clean absolute path
/// File names used before 1.0.0, renamed once so earlier data is kept
const OLD_NAMES: [(&str, &str); 8] = [("ajustes.json", "settings.json"), ("biblioteca.json", "library.json"), ("historial.json", "history.json"), ("sesion.json", "session.json"), ("posiciones.json", "positions.json"), ("letras.json", "lyrics.json"), ("ventana.ron", "window.ron"), ("portadas", "covers")];

fn migrate(dir: &Path) {
    for (old, new) in OLD_NAMES { rename_old(&dir.join(old), &dir.join(new)); }
}

fn rename_old(old: &Path, new: &Path) {
    if old.exists() && !new.exists() { let _ = std::fs::rename(old, new); }
}

pub fn read_data_file(file: &Path) -> Option<PathBuf> {
    let bytes = std::fs::read(file).ok()?;
    if bytes.len() > 4096 { return None; }
    let text = if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16(&units).ok()?
    } else {
        String::from_utf8(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes).to_vec()).ok()?
    };
    let line = text.lines().next()?.trim();
    if line.is_empty() || line.len() > 1000 || line.chars().any(char::is_control) { return None; }
    let p = PathBuf::from(line);
    p.is_absolute().then_some(p)
}

fn writable(d: &Path) -> bool {
    if std::fs::create_dir_all(d).is_err() { return false; }
    let probe = d.join(format!(".write-test-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

pub fn is_id(v: &str) -> bool {
    v.len() == 20 && v.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn find_mpv(chosen: &str) -> String {
    let exe = if cfg!(windows) { "mpv.exe" } else { "mpv" };
    let mut list: Vec<PathBuf> = vec![];
    if !chosen.is_empty() { list.push(PathBuf::from(chosen)); }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        list.push(d.join("mpv").join(exe));
        list.push(d.join(exe));
    }
    #[cfg(debug_assertions)]
    list.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/mpv").join(exe));
    if cfg!(windows) {
        let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
        if let Some(p) = env("ProgramFiles") { list.push(p.join("mpv").join(exe)); }
        if let Some(p) = env("LOCALAPPDATA") { list.push(p.join("Programs").join("mpv").join(exe)); }
        if let Some(p) = env("USERPROFILE") { list.push(p.join("scoop").join("apps").join("mpv").join("current").join(exe)); }
    }
    if let Some(path) = std::env::var_os("PATH") {
        list.extend(std::env::split_paths(&path).map(|d| d.join(exe)));
    }
    list.into_iter().find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn mpv_args(s: &Settings) -> Vec<String> {
    let mut out = vec![];
    if test_dir().is_some() { out.push("--ao=null".to_string()); }
    if s.exclusive { out.push("--audio-exclusive=yes".into()); }
    if !s.device.is_empty() && s.device != "auto" && !s.device.contains(['\r', '\n']) { out.push(format!("--audio-device={}", s.device)); }
    if s.replaygain == "track" || s.replaygain == "album" { out.push(format!("--replaygain={}", s.replaygain)); }
    let af = player::af_chain(player::eq_filter(s.eq_on, &s.eq).as_deref(), s.crossfade > 0.0 && !s.exclusive);
    if !af.is_empty() { out.push(format!("--af={af}")); }
    out
}

fn power_thread() -> Sender<bool> {
    let (tx, rx) = channel::<bool>();
    std::thread::Builder::new().name("fudaastra-energia".into()).spawn(move || {
        while let Ok(on) = rx.recv() {
            #[cfg(windows)]
            unsafe {
                use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
                SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
            }
            #[cfg(not(windows))]
            let _ = on;
        }
    }).ok();
    tx
}

impl Engine {
    pub fn start() -> (Arc<Self>, Receiver<Ev>) {
        let data = data_dir();
        let _ = std::fs::create_dir_all(&data);
        let store = Arc::new(Store::open(data.join("settings.json")));
        if let Some(d) = test_dir() {
            if store.get().folders.is_empty() { store.update(|s| s.folders = vec![library::path_str(&d.join("musica"))]); }
            if std::env::var_os("MELO_NO_MPV").is_some() { store.update(|s| s.mpv_path.clear()); }
        }
        let lib = Library::open(&data);
        let lyr = Lyrics::open(&data, lyrics::http_fetch());
        let cfg = store.get();
        let (tx, rx) = channel();
        let plays = store::read_json::<Map<String, Value>>(&data.join("history.json")).unwrap_or_default();
        let places = store::read_json::<Map<String, Value>>(&data.join("positions.json")).unwrap_or_default();
        let eng = Arc::new_cyclic(|me: &std::sync::Weak<Engine>| {
            let (l2, s2, s3) = (lib.clone(), store.clone(), store.clone());
            let me2 = me.clone();
            let player = player::spawn(
                Arc::new(move |id: &str| if is_id(id) { l2.path_of(id) } else { None }),
                Arc::new(move || if test_dir().is_some() && std::env::var_os("MELO_NO_MPV").is_some() { String::new() } else { find_mpv(&s2.get().mpv_path) }),
                Arc::new(move || mpv_args(&s3.get())),
                Arc::new(move |o| { if let Some(e) = me2.upgrade() { e.on_player(o); } }),
                player::Init { volume: cfg.volume, muted: cfg.muted, repeat: cfg.repeat.clone(), xfade: if cfg.exclusive { 0.0 } else { cfg.crossfade }, eq: player::eq_filter(cfg.eq_on, &cfg.eq) },
            );
            Engine {
                store: store.clone(), lib: lib.clone(), lyrics: lyr, player, data: data.clone(), plays: Mutex::new(plays), places: Mutex::new(places), places_file: Later::new(data.join("positions.json")),
                history: Later::new(data.join("history.json")), session: Later::new(data.join("session.json")),
                mirror: Mutex::new(Mirror { queue: Arc::new(vec![]), index: -1, shuffle: false, pos: 0.0, playing: false, long: None, saved: 0.0 }),
                power: Mutex::new(Some(power_thread())), tx: Mutex::new(tx), wake: Mutex::new(None),
                quitting: AtomicBool::new(false), version: Mutex::new((String::new(), false)),
                watcher: Mutex::new(None), changed_at: Arc::new(Mutex::new(None)),
            }
        });
        let e2 = eng.clone();
        std::thread::Builder::new().name("fudaastra-guardar".into()).spawn(move || loop {
            std::thread::sleep(Duration::from_secs(2));
            e2.flush();
            let due = { let mut c = e2.changed_at.lock().unwrap(); match *c { Some(t) if t.elapsed() >= Duration::from_secs(3) => { *c = None; true } _ => false } };
            if due { e2.scan(); }
        }).ok();
        let e3 = eng.clone();
        crate::rt::spawn(async move {
            e3.player.boot().await;
            if crate::platform::instance::startup().is_empty() {
                if let Some(s) = store::read_json::<Value>(&e3.data.join("session.json")) { e3.player.send(Cmd::Restore(s)); }
            }
            e3.scan();
            e3.watch();
        });
        (eng, rx)
    }

    pub fn set_wake(&self, f: Arc<dyn Fn() + Send + Sync>) {
        *self.wake.lock().unwrap() = Some(f);
    }
    fn send(&self, e: Ev) {
        let wake = !matches!(&e, Ev::Time(t) if !t.paused);
        let _ = self.tx.lock().unwrap().send(e);
        if wake { if let Some(w) = self.wake.lock().unwrap().clone() { w(); } }
    }

    pub fn view(&self) -> Arc<View> {
        self.lib.view()
    }
    pub fn engine_info(&self) -> (String, bool) {
        self.version.lock().unwrap().clone()
    }
    pub fn plays(&self) -> Map<String, Value> {
        self.plays.lock().unwrap().clone()
    }

    pub fn scan(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new().name("fudaastra-biblioteca".into()).spawn(move || {
            let folders = me.store.get().folders;
            let m2 = me.clone();
            me.lib.scan(folders, move |d, t, end| m2.send(Ev::Progress(d, t, end)), || me.send(Ev::Library));
        }).ok();
    }
    pub fn watch(&self) {
        let folders = self.store.get().folders;
        let c = self.changed_at.clone();
        let w = super::watch::start(&folders, self.data.clone(), move || { *c.lock().unwrap() = Some(std::time::Instant::now()); });
        *self.watcher.lock().unwrap() = w;
    }
    pub fn add_folder(self: &Arc<Self>, f: &Path) {
        let f = library::path_str(f);
        self.store.update(|s| {
            s.folders.retain(|x| *x != f);
            s.folders.push(f);
            s.folders.truncate(50);
        });
        self.send(Ev::Folders(self.store.get().folders));
        self.scan();
        self.watch();
    }
    pub fn remove_folder(self: &Arc<Self>, i: usize) {
        if i < self.store.get().folders.len() {
            self.store.update(|s| { s.folders.remove(i); });
            self.scan();
            self.watch();
        }
        self.send(Ev::Folders(self.store.get().folders));
    }
    pub fn set(&self, k: &str, v: Value) -> bool {
        if !self.store.set_from_window(k, &v) { return false; }
        let s = self.store.get();
        match k {
            "exclusive" => { self.player.send(Cmd::SetOption("audio-exclusive".into(), json!(s.exclusive))); self.sound(&s); }
            "device" => self.player.send(Cmd::SetOption("audio-device".into(), json!(if s.device.is_empty() { "auto".to_string() } else { s.device.clone() }))),
            "replaygain" => self.player.send(Cmd::SetOption("replaygain".into(), json!(if s.replaygain == "off" { "no" } else { s.replaygain.as_str() }))),
            "eqOn" | "eq" | "crossfade" => self.sound(&s),
            _ => {}
        }
        true
    }
    fn sound(&self, s: &Settings) {
        self.player.send(Cmd::Sound(player::eq_filter(s.eq_on, &s.eq), if s.exclusive { 0.0 } else { s.crossfade }));
    }
    pub fn pick_mpv(self: &Arc<Self>, f: PathBuf) {
        let name = f.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if name != "mpv" && name != "mpv.exe" { return self.send(Ev::MpvPicked(false)); }
        self.store.update(|s| s.mpv_path = library::path_str(&f));
        let me = self.clone();
        crate::rt::spawn(async move {
            me.player.quit().await;
            let ok = me.player.boot().await;
            me.send(Ev::MpvPicked(ok));
        });
    }
    pub fn devices(self: &Arc<Self>) {
        let me = self.clone();
        crate::rt::spawn(async move {
            let list = me.player.devices().await;
            let out = list.as_array().map(|a| a.iter().filter_map(|d| {
                let name = d["name"].as_str()?;
                Some((name.chars().take(400).collect(), d["description"].as_str().unwrap_or(name).chars().take(200).collect()))
            }).collect()).unwrap_or_default();
            me.send(Ev::Devices(out));
        });
    }
    pub fn edit_tags(self: &Arc<Self>, ids: Vec<String>, e: super::tags::Edit) {
        let me = self.clone();
        std::thread::Builder::new().name("fudaastra-etiquetas".into()).spawn(move || {
            let (mut ok, mut failed) = (0, None);
            for id in ids.iter().filter(|i| is_id(i)) {
                let Some(p) = me.lib.path_of(id) else { continue };
                match super::tags::apply(Path::new(&p), &e) {
                    Ok(()) => ok += 1,
                    Err(x) => if failed.is_none() { failed = Some((Path::new(&p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), x)); },
                }
            }
            me.send(Ev::Edited(ok, failed));
            if ok > 0 { me.scan(); }
        }).ok();
    }
    pub fn lyrics(self: &Arc<Self>, id: &str) {
        if !is_id(id) { return; }
        let Some(t) = self.lib.track(id) else { return };
        let (me, id) = (self.clone(), id.to_string());
        let online = self.store.get().online;
        crate::rt::spawn(async move {
            let v = me.lyrics.get(&id, t, online).await;
            me.send(Ev::Lyrics(id, v));
        });
    }

    pub fn lyrics_offset(&self, id: &str, off: f64) {
        if is_id(id) && off.is_finite() { self.lyrics.set_offset(id, off.clamp(-30.0, 30.0)); }
    }
    pub fn clear_lyrics(&self) {
        self.lyrics.clear();
    }

    pub fn action(&self, name: &str) {
        let p = &self.player;
        match name {
            "playPause" => p.send(Cmd::Toggle),
            "next" => p.send(Cmd::Next),
            "prev" => p.send(Cmd::Prev),
            "seekFwd" => p.send(Cmd::SeekBy(5.0)),
            "seekBack" => p.send(Cmd::SeekBy(-5.0)),
            "volUp" => p.send(Cmd::VolumeBy(5.0)),
            "volDown" => p.send(Cmd::VolumeBy(-5.0)),
            "mute" => p.send(Cmd::ToggleMute),
            "shuffle" => p.send(Cmd::ToggleShuffle),
            "repeat" => p.send(Cmd::CycleRepeat),
            _ => {}
        }
    }

    pub fn flush(&self) {
        self.session.flush();
        self.history.flush();
        self.places_file.flush();
        self.store.flush();
        self.lyrics.flush();
        self.lib.flush();
    }
    pub fn save_all(&self) {
        let m = self.mirror.lock().unwrap();
        self.session.save(json!({ "queue": *m.queue, "index": m.index, "pos": m.pos.round(), "shuffle": m.shuffle }));
        drop(m);
        self.flush();
    }
    pub fn quit(&self) {
        if self.quitting.swap(true, Ordering::SeqCst) { return; }
        self.save_all();
        if let Some(tx) = self.power.lock().unwrap().take() { let _ = tx.send(false); }
        let p = self.player.clone();
        crate::rt::block_on(async move { p.quit().await });
    }

    fn on_player(&self, o: Out) {
        match o {
            Out::State(s) => {
                let st = PState::from(&s);
                let mut m = self.mirror.lock().unwrap();
                if let Some(q) = &st.queue { m.queue = q.clone(); }
                m.index = st.index;
                m.shuffle = st.shuffle;
                let playing = !st.paused && !st.ended;
                let changed = playing != m.playing;
                m.playing = playing;
                let session = json!({ "queue": *m.queue, "index": m.index, "pos": m.pos.round(), "shuffle": m.shuffle });
                drop(m);
                self.session.save(session);
                if changed {
                    if let Some(tx) = self.power.lock().unwrap().as_ref() { let _ = tx.send(playing); }
                }
                let cfg = self.store.get();
                if cfg.volume != st.volume || cfg.muted != st.muted || cfg.shuffle != st.shuffle || cfg.repeat != st.repeat {
                    let (v, mu, sh, r) = (st.volume, st.muted, st.shuffle, st.repeat.clone());
                    self.store.update(|c| { c.volume = v; c.muted = mu; c.shuffle = sh; c.repeat = r; });
                }
                self.send(Ev::State(st));
            }
            Out::Time(t) => {
                let pos = t["pos"].as_f64().unwrap_or(0.0);
                let mut m = self.mirror.lock().unwrap();
                let jump = (pos - m.pos).abs() > 2.0;
                m.pos = pos;
                if (pos.round() as i64) % 5 == 0 || jump {
                    self.session.save(json!({ "queue": *m.queue, "index": m.index, "pos": pos.round(), "shuffle": m.shuffle }));
                }
                let dur = t["duration"].as_f64().unwrap_or(0.0);
                if let (Some(id), true) = (m.long.clone(), dur > LONG) {
                    let mut pl = self.places.lock().unwrap();
                    if pos > 30.0 && pos < dur - 30.0 && (pos - m.saved).abs() >= 10.0 {
                        m.saved = pos;
                        pl.insert(id, json!(pos.round()));
                        while pl.len() > 200 { if let Some(k) = pl.keys().next().cloned() { pl.remove(&k); } }
                        self.places_file.save(pl.clone());
                    } else if pos >= dur - 30.0 && pl.remove(&id).is_some() {
                        self.places_file.save(pl.clone());
                    }
                }
                drop(m);
                self.send(Ev::Time(PTime { pos, duration: t["duration"].as_f64().unwrap_or(0.0), paused: t["paused"].as_bool().unwrap_or(true) }));
            }
            Out::Error(e) => {
                if e["kind"] == "file" { self.send(Ev::FileError(e["id"].as_str().unwrap_or("").to_string())); } else { self.send(Ev::EngineError); }
            }
            Out::Missing(_) => {
                self.version.lock().unwrap().1 = true;
                self.send(Ev::Missing);
            }
            Out::Ready(v) => {
                *self.version.lock().unwrap() = (v.clone(), false);
                self.send(Ev::Ready(v));
            }
            Out::Started(id) => {
                if !is_id(&id) { return; }
                let long = self.lib.track(&id).is_some_and(|t| t.duration > LONG);
                {
                    let mut m = self.mirror.lock().unwrap();
                    m.long = long.then(|| id.clone());
                    m.saved = 0.0;
                    if long {
                        if let Some(p) = self.places.lock().unwrap().get(&id).and_then(|v| v.as_f64()).filter(|&p| p > 30.0) {
                            m.saved = p;
                            self.player.send(Cmd::Seek(p));
                            self.send(Ev::Resumed(p));
                        }
                    }
                }
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                let mut plays = self.plays.lock().unwrap();
                let n = plays.get(&id).and_then(|x| x[0].as_u64()).unwrap_or(0) + 1;
                plays.insert(id.clone(), json!([n, now]));
                self.history.save(plays.clone());
                drop(plays);
                self.send(Ev::Played(id, n, now));
            }
            Out::Duration(id, d) => self.lib.learn_duration(&id, d),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn old_names_are_renamed_once() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("ajustes.json"), "old").unwrap();
        std::fs::create_dir(d.path().join("portadas")).unwrap();
        std::fs::write(d.path().join("letras.json"), "old").unwrap();
        std::fs::write(d.path().join("lyrics.json"), "new").unwrap();
        super::migrate(d.path());
        assert_eq!(std::fs::read_to_string(d.path().join("settings.json")).unwrap(), "old");
        assert!(d.path().join("covers").is_dir() && !d.path().join("portadas").exists());
        // An existing new file is never replaced
        assert_eq!(std::fs::read_to_string(d.path().join("lyrics.json")).unwrap(), "new");
    }
}

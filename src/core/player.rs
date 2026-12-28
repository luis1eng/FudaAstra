use super::mpv::{Mpv, Msg};
use rand::seq::SliceRandom;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub k: u64,
    pub id: String,
}

#[derive(Default)]
pub struct Queue {
    pub list: Vec<Entry>,
    pub index: Option<usize>,
    orig: Option<Vec<Entry>>,
    pub shuffle: bool,
    pub repeat: String,
    pub v: u64,
    seq: u64,
}

impl Queue {
    pub fn new() -> Self {
        Self { repeat: "NONE".into(), ..Default::default() }
    }
    fn entry(&mut self, id: String) -> Entry {
        self.seq += 1;
        Entry { k: self.seq, id }
    }
    pub fn current(&self) -> Option<&Entry> {
        self.index.and_then(|i| self.list.get(i))
    }
    pub fn set(&mut self, ids: Vec<String>, start: usize, shuffle: bool) {
        self.v += 1;
        self.list = ids.into_iter().map(|id| self.entry(id)).collect();
        self.index = if self.list.is_empty() { None } else { Some(start.min(self.list.len() - 1)) };
        self.orig = None;
        self.shuffle = false;
        if shuffle { self.set_shuffle(true); }
    }
    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle { return; }
        self.shuffle = on;
        self.v += 1;
        let cur = self.current().cloned();
        if on {
            self.orig = Some(self.list.clone());
            let mut rest: Vec<Entry> = self.list.iter().filter(|e| Some(*e) != cur.as_ref()).cloned().collect();
            rest.shuffle(&mut rand::thread_rng());
            if let Some(c) = cur {
                rest.insert(0, c);
                self.index = Some(0);
            } else {
                self.index = None;
            }
            self.list = rest;
        } else if let Some(orig) = self.orig.take() {
            let keep: std::collections::HashSet<u64> = self.list.iter().map(|e| e.k).collect();
            let mut back: Vec<Entry> = orig.into_iter().filter(|e| keep.contains(&e.k)).collect();
            for e in &self.list {
                if !back.iter().any(|b| b.k == e.k) { back.push(e.clone()); }
            }
            self.list = back;
            self.index = cur.and_then(|c| self.list.iter().position(|e| e.k == c.k));
        }
    }
    pub fn next_index(&self) -> Option<usize> {
        if self.list.is_empty() { return None; }
        let i = self.index.map(|i| i + 1).unwrap_or(0);
        if i < self.list.len() { Some(i) } else if self.repeat == "ALL" { Some(0) } else { None }
    }
    pub fn prev_index(&self) -> Option<usize> {
        if self.list.is_empty() { return None; }
        match self.index {
            Some(i) if i > 0 => Some(i - 1),
            _ if self.repeat == "ALL" => Some(self.list.len() - 1),
            _ => None,
        }
    }
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.list.len() || to >= self.list.len() || from == to { return false; }
        self.v += 1;
        let cur = self.current().map(|e| e.k);
        let e = self.list.remove(from);
        self.list.insert(to, e);
        self.index = cur.and_then(|k| self.list.iter().position(|e| e.k == k));
        true
    }
    pub fn remove(&mut self, i: usize) -> bool {
        if i >= self.list.len() || Some(i) == self.index { return false; }
        self.v += 1;
        let e = self.list.remove(i);
        if let Some(x) = self.index { if i < x { self.index = Some(x - 1); } }
        if let Some(o) = self.orig.as_mut() { o.retain(|x| x.k != e.k); }
        true
    }
    pub fn insert_next(&mut self, id: String) {
        self.v += 1;
        let e = self.entry(id);
        let at = self.index.map(|i| i + 1).unwrap_or(0).min(self.list.len());
        self.list.insert(at, e.clone());
        if self.index.is_none() { self.index = Some(0); }
        if let Some(o) = self.orig.as_mut() { o.push(e); }
    }
    pub fn keep_current(&mut self) -> bool {
        let Some(i) = self.index else { return false };
        if self.list.len() <= 1 { return false; }
        self.v += 1;
        let e = self.list[i].clone();
        self.list = vec![e.clone()];
        self.index = Some(0);
        if self.orig.is_some() { self.orig = Some(vec![e]); }
        true
    }
    pub fn append(&mut self, id: String) {
        self.v += 1;
        let e = self.entry(id);
        self.list.push(e.clone());
        if self.index.is_none() { self.index = Some(0); }
        if let Some(o) = self.orig.as_mut() { o.push(e); }
    }
}

#[derive(Debug, Clone)]
pub enum Out {
    State(Value),
    Time(Value),
    Error(Value),
    Missing(String),
    Ready(String),
    Started(String),
    Duration(String, f64),
}

#[derive(Debug)]
pub enum Cmd {
    Play(Vec<String>, usize),
    ShufflePlay(Vec<String>),
    Index(usize),
    Toggle,
    Resume,
    Pause,
    Next,
    Prev,
    Seek(f64),
    SeekBy(f64),
    Volume(f64),
    VolumeBy(f64),
    Mute(bool),
    ToggleMute,
    Shuffle(bool),
    ToggleShuffle,
    Repeat(String),
    CycleRepeat,
    Move(usize, usize),
    Remove(usize),
    PlayNext(String),
    Add(String),
    AddMany(Vec<String>, bool),
    Clear,
    SetOption(String, Value),
    Sound(Option<String>, f64),
    Sleep(u32),
    Speed(f64),
    Devices(oneshot::Sender<Value>),
    Restore(Value),
    Boot(oneshot::Sender<bool>),
    Snapshot(oneshot::Sender<(Value, Value)>),
    Session(oneshot::Sender<Value>),
    Retry(usize, u64),
    Quit(oneshot::Sender<()>),
    KillForTest,
}

pub const EQ_BANDS: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

pub fn eq_filter(on: bool, eq: &[f64]) -> Option<String> {
    if !on || eq.len() != 10 || eq.iter().all(|g| g.abs() < 0.01) { return None; }
    let bands: Vec<String> = EQ_BANDS.iter().zip(eq).map(|(f, g)| format!("equalizer=f={f}:t=o:w=1:g={:.1}", g.clamp(-12.0, 12.0))).collect();
    let pre = eq.iter().cloned().fold(0.0f64, f64::max).min(12.0);
    Some(format!("@eq:lavfi=[{},volume={:.1}dB]", bands.join(","), -pre))
}
pub fn af_chain(eq: Option<&str>, fade: bool) -> String {
    let mut v: Vec<&str> = vec![];
    if let Some(e) = eq { v.push(e); }
    if fade { v.push("@xf:lavfi=[volume=volume=1]"); }
    v.join(",")
}

pub type Resolve = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
pub type FindBin = Arc<dyn Fn() -> String + Send + Sync>;
pub type Args = Arc<dyn Fn() -> Vec<String> + Send + Sync>;
pub type Emit = Arc<dyn Fn(Out) + Send + Sync>;

#[derive(Clone)]
pub struct Handle {
    tx: mpsc::UnboundedSender<Cmd>,
}
impl Handle {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    async fn ask<T>(&self, f: impl FnOnce(oneshot::Sender<T>) -> Cmd) -> Option<T> {
        let (tx, rx) = oneshot::channel();
        self.tx.send(f(tx)).ok()?;
        rx.await.ok()
    }
    pub async fn boot(&self) -> bool {
        self.ask(Cmd::Boot).await.unwrap_or(false)
    }
    pub async fn snapshot(&self) -> (Value, Value) {
        self.ask(Cmd::Snapshot).await.unwrap_or((Value::Null, Value::Null))
    }
    pub async fn devices(&self) -> Value {
        self.ask(Cmd::Devices).await.unwrap_or(json!([]))
    }
    pub async fn session(&self) -> Value {
        self.ask(Cmd::Session).await.unwrap_or(Value::Null)
    }
    pub async fn quit(&self) {
        let _ = tokio::time::timeout(Duration::from_secs(2), self.ask(Cmd::Quit)).await;
    }
}

struct Pending {
    i: usize,
    at: f64,
}

pub struct Player {
    resolve: Resolve,
    find_bin: FindBin,
    args: Args,
    emit: Emit,
    me: mpsc::UnboundedSender<Cmd>,
    ev_tx: mpsc::UnboundedSender<(u64, Msg)>,
    pub q: Queue,
    mpv: Option<Arc<Mpv>>,
    paused: bool,
    pos: f64,
    duration: f64,
    volume: f64,
    muted: bool,
    ended: bool,
    armed: Option<usize>,
    loaded: bool,
    loading: bool,
    expect: Option<usize>,
    resume_at: f64,
    pending: Option<Pending>,
    errors: usize,
    restarts: Vec<Instant>,
    last_time: Option<Instant>,
    version: String,
    missing: bool,
    sent_v: Option<u64>,
    load_seq: u64,
    xfade: f64,
    eq: Option<String>,
    tail: Option<Arc<Mpv>>,
    xf: Option<(u64, u8)>,
    xf_seq: Arc<std::sync::atomic::AtomicU64>,
    sleep_at: Option<f64>,
    sleep_end: Option<String>,
    sleep_fading: bool,
    speed: f64,
}

pub struct Init {
    pub volume: f64,
    pub muted: bool,
    pub repeat: String,
    pub xfade: f64,
    pub eq: Option<String>,
}

pub fn spawn(resolve: Resolve, find_bin: FindBin, args: Args, emit: Emit, init: Init) -> Handle {
    let (tx, mut rx) = mpsc::unbounded_channel::<Cmd>();
    let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<(u64, Msg)>();
    let mut q = Queue::new();
    q.repeat = init.repeat;
    let mut p = Player {
        resolve, find_bin, args, emit, me: tx.clone(), ev_tx, q, mpv: None, paused: true, pos: 0.0, duration: 0.0,
        volume: init.volume.clamp(0.0, 100.0), muted: init.muted, ended: false, armed: None, loaded: false, loading: false, expect: None,
        resume_at: 0.0, pending: None, errors: 0, restarts: vec![], last_time: None, version: String::new(), missing: false, sent_v: None, load_seq: 0,
        xfade: init.xfade.clamp(0.0, 12.0), eq: init.eq, tail: None, xf: None, xf_seq: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        sleep_at: None, sleep_end: None, sleep_fading: false, speed: 1.0,
    };
    crate::rt::spawn(async move {
        loop {
            tokio::select! {
                c = rx.recv() => match c {
                    Some(Cmd::Quit(done)) => { p.quit(); let _ = done.send(()); }
                    Some(c) => p.on_cmd(c).await,
                    None => break,
                },
                Some((gen, m)) = ev_rx.recv() => p.on_msg(gen, m).await,
            }
        }
        p.quit();
    });
    Handle { tx }
}

impl Player {
    fn path(&self, i: usize) -> Option<String> {
        self.q.list.get(i).and_then(|e| (self.resolve)(&e.id))
    }
    fn mpv_cmd(&self, v: Value) {
        if let Some(m) = &self.mpv { m.cmd(v); }
    }
    fn mpv_set(&self, name: &str, v: Value) {
        if let Some(m) = &self.mpv { m.set(name, v); }
    }

    async fn boot(&mut self) -> bool {
        let bin = (self.find_bin)();
        if bin.is_empty() {
            self.missing = true;
            (self.emit)(Out::Missing(String::new()));
            return false;
        }
        match Mpv::start(&bin, &(self.args)(), self.ev_tx.clone()).await {
            Ok(m) => {
                self.mpv = Some(m);
                self.missing = false;
            }
            Err(e) => {
                self.missing = true;
                (self.emit)(Out::Missing(e.chars().take(300).collect()));
                return false;
            }
        }
        let m = self.mpv.clone().unwrap();
        for (i, p) in ["pause", "time-pos", "duration", "volume", "mute", "idle-active"].iter().enumerate() {
            m.cmd(json!(["observe_property", i + 1, p]));
        }
        m.set("volume", json!(self.volume));
        m.set("mute", json!(self.muted));
        m.set("speed", json!(self.speed));
        m.set("loop-file", json!(if self.q.repeat == "ONE" { "inf" } else { "no" }));
        if self.pending.is_some() || !self.loaded { m.set("pause", json!(true)); }
        self.version = m.ask(json!(["get_property", "mpv-version"])).await.ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        (self.emit)(Out::Ready(self.version.clone()));
        self.ensure_tail().await;
        true
    }

    async fn ensure_tail(&mut self) {
        if self.xfade <= 0.0 { if let Some(t) = self.tail.take() { t.stop(); } return; }
        if self.tail.is_some() || self.mpv.is_none() { return; }
        let bin = (self.find_bin)();
        if bin.is_empty() { return; }
        if let Ok(t) = Mpv::start(&bin, &(self.args)(), self.ev_tx.clone()).await {
            t.set("volume", json!(self.volume));
            t.set("mute", json!(self.muted));
            t.set("speed", json!(self.speed));
            t.set("af", json!(af_chain(self.eq.as_deref(), true)));
            self.tail = Some(t);
        }
    }
    fn cancel_xfade(&mut self) {
        if self.xf.take().is_none() { return; }
        self.xf_seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Some(t) = &self.tail { t.cmd(json!(["stop"])); }
        self.mpv_cmd(json!(["af-command", "xf", "volume", "1"]));
    }
    fn check_xfade(&mut self) {
        if self.xfade <= 0.0 || self.paused || !self.loaded || self.pending.is_some() || self.armed.is_none() || self.q.repeat == "ONE" { return; }
        let (Some(tail), Some(main)) = (self.tail.clone(), self.mpv.clone()) else { return };
        let d = self.duration;
        if d < 12.0 { return; }
        let x = self.xfade.min(d / 3.0);
        match self.xf {
            None if self.pos >= d - x - 2.0 && self.pos < d - x - 0.2 => {
                let Some(file) = self.q.index.and_then(|i| self.path(i)) else { return };
                let seq = self.xf_seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                tail.set("pause", json!(true));
                tail.set("volume", json!(self.volume));
                tail.set("mute", json!(self.muted));
                tail.set("start", json!(format!("{:.3}", d - x)));
                tail.cmd(json!(["af-command", "xf", "volume", "1"]));
                tail.cmd(json!(["loadfile", file, "replace"]));
                self.xf = Some((seq, 1));
            }
            Some((seq, 1)) if self.pos >= d - x => {
                tail.set("pause", json!(false));
                main.cmd(json!(["af-command", "xf", "volume", "0"]));
                main.cmd(json!(["playlist-next", "force"]));
                self.xf = Some((seq, 2));
                let cell = self.xf_seq.clone();
                crate::rt::spawn(async move {
                    let steps = ((x / 0.04).ceil() as u32).max(1);
                    for k in 0..=steps {
                        if cell.load(std::sync::atomic::Ordering::SeqCst) != seq { return; }
                        let t = k as f64 / steps as f64 * std::f64::consts::FRAC_PI_2;
                        main.cmd(json!(["af-command", "xf", "volume", format!("{:.4}", t.sin())]));
                        tail.cmd(json!(["af-command", "xf", "volume", format!("{:.4}", t.cos())]));
                        tokio::time::sleep(Duration::from_millis(40)).await;
                    }
                    if cell.load(std::sync::atomic::Ordering::SeqCst) == seq {
                        main.cmd(json!(["af-command", "xf", "volume", "1"]));
                        tail.cmd(json!(["stop"]));
                    }
                });
            }
            _ => {}
        }
    }

    // If mpv crashes more than 5 times in a minute, stop instead of looping
    async fn on_crash(&mut self) {
        self.mpv = None;
        let now = Instant::now();
        self.restarts.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        self.restarts.push(now);
        if self.restarts.len() > 5 {
            (self.emit)(Out::Error(json!({ "kind": "engine" })));
            self.paused = true;
            self.emit_state();
            return;
        }
        let at = self.pos;
        let was_playing = !self.paused;
        self.loaded = false;
        if self.boot().await && self.pending.is_none() {
            if let Some(i) = self.q.index {
                self.mpv_set("pause", json!(!was_playing));
                self.paused = !was_playing;
                self.load(i, at, true);
            }
        }
    }

    fn load(&mut self, i: usize, at: f64, keep: bool) {
        if self.mpv.is_none() { return; }
        self.cancel_xfade();
        self.load_seq += 1;
        let file = self.path(i);
        self.q.index = Some(i);
        self.ended = false;
        self.pending = None;
        self.armed = None;
        self.loaded = false;
        self.loading = true;
        self.expect = Some(i);
        self.resume_at = at;
        self.pos = at;
        self.duration = 0.0;
        self.emit_state();
        let Some(file) = file else { return self.fail(Some(i)) };
        if !keep {
            self.paused = false;
            self.mpv_set("pause", json!(false));
        }
        self.mpv_cmd(json!(["loadfile", file, "replace"]));
        self.arm();
    }

    fn arm(&mut self) {
        if self.mpv.is_none() || self.pending.is_some() { return; }
        let n = if self.q.repeat == "ONE" { None } else { self.q.next_index() };
        self.mpv_cmd(json!(["playlist-clear"]));
        self.armed = None;
        if let Some(n) = n {
            if let Some(file) = self.path(n) {
                self.armed = Some(n);
                self.mpv_cmd(json!(["loadfile", file, "append"]));
            }
        }
    }

    async fn on_msg(&mut self, gen: u64, m: Msg) {
        let current = self.mpv.as_ref().map(|m| m.gen) == Some(gen);
        if !current {
            if matches!(m, Msg::Exit) && self.tail.as_ref().map(|t| t.gen) == Some(gen) { self.tail = None; self.xf = None; self.ensure_tail().await; }
            return;
        }
        match m {
            Msg::Exit => self.on_crash().await,
            Msg::Prop(name, v) => self.on_prop(&name, v),
            Msg::Event(e) => self.on_event(e),
        }
    }

    fn on_prop(&mut self, name: &str, v: Value) {
        match name {
            "time-pos" => {
                let Some(t) = v.as_f64() else { return };
                if self.pending.is_some() { return; }
                self.pos = t.max(0.0);
                self.check_xfade();
                self.check_sleep();
                let now = Instant::now();
                if self.last_time.is_none_or(|l| now.duration_since(l) > Duration::from_millis(250)) {
                    self.last_time = Some(now);
                    self.emit_time();
                }
            }
            "pause" => {
                if self.pending.is_some() { return; }
                self.paused = v.as_bool().unwrap_or(false);
                self.emit_time();
                self.emit_state();
            }
            "duration" => {
                if let Some(d) = v.as_f64() {
                    self.duration = d;
                    self.emit_time();
                    if self.loaded && self.expect == self.q.index {
                        if let Some(e) = self.q.current() { (self.emit)(Out::Duration(e.id.clone(), d)); }
                    }
                }
            }
            "volume" => {
                if self.sleep_fading { return; }
                if let Some(x) = v.as_f64() {
                    self.volume = x;
                    self.emit_state();
                }
            }
            "mute" => {
                self.muted = v.as_bool().unwrap_or(false);
                self.emit_state();
            }
            "idle-active" => {
                if v.as_bool() == Some(true) && self.loaded && self.armed.is_none() && self.pending.is_none() {
                    if self.sleep_end.is_some() || self.sleep_fading { self.sleep_end = None; self.sleep_fading = false; self.mpv_set("volume", json!(self.volume)); }
                    self.ended = true;
                    self.loaded = false;
                    self.pos = 0.0;
                    self.paused = true;
                    self.emit_time();
                    self.emit_state();
                }
            }
            _ => {}
        }
    }

    fn on_event(&mut self, e: Value) {
        match e["event"].as_str() {
            Some("start-file") => {
                self.expect = if self.loaded && self.armed.is_some() { self.armed } else { self.q.index };
            }
            Some("file-loaded") => {
                if !self.loading && !self.loaded { return; }
                self.errors = 0;
                self.loading = false;
                if self.loaded && self.armed.is_some() {
                    if matches!(self.xf, Some((_, 2))) { self.xf = None; }
                    let ended = self.q.current().map(|e| e.id.clone());
                    if self.sleep_end.is_some() && self.sleep_end == ended { self.sleep_pause(); }
                    self.q.index = self.armed;
                    self.pos = 0.0;
                    self.duration = 0.0;
                    self.mpv_cmd(json!(["playlist-remove", 0]));
                    self.arm();
                } else if self.sleep_end.is_some() {
                    self.sleep_end = self.q.current().map(|e| e.id.clone());
                    if self.sleep_fading { self.sleep_fading = false; self.mpv_set("volume", json!(self.volume)); }
                }
                self.loaded = true;
                if self.resume_at > 0.0 {
                    self.mpv_cmd(json!(["seek", self.resume_at, "absolute+exact"]));
                    self.resume_at = 0.0;
                }
                if let Some(c) = self.q.current() { (self.emit)(Out::Started(c.id.clone())); }
                self.emit_state();
            }
            Some("end-file") if e["reason"] == "error" => self.fail(self.expect),
            _ => {}
        }
    }

    fn fail(&mut self, i: Option<usize>) {
        self.loading = false;
        self.loaded = false;
        self.armed = None;
        self.mpv_cmd(json!(["playlist-clear"]));
        let id = i.and_then(|i| self.q.list.get(i)).map(|e| e.id.clone());
        (self.emit)(Out::Error(json!({ "kind": "file", "id": id })));
        self.errors += 1;
        if i.is_some() { self.q.index = i; }
        let n = self.q.next_index();
        if n.is_none() || n == i || self.errors > self.q.list.len().min(25) {
            self.loaded = false;
            self.armed = None;
            self.paused = true;
            self.ended = true;
            self.emit_state();
            return;
        }
        let (me, n, seq) = (self.me.clone(), n.unwrap(), self.load_seq);
        crate::rt::spawn(async move {
            tokio::time::sleep(Duration::from_millis(150)).await;
            let _ = me.send(Cmd::Retry(n, seq));
        });
    }

    fn emit_time(&self) {
        (self.emit)(Out::Time(self.time_now()));
    }
    fn emit_state(&mut self) {
        let full = self.sent_v != Some(self.q.v);
        self.sent_v = Some(self.q.v);
        (self.emit)(Out::State(self.snapshot(full)));
    }
    fn snapshot(&self, full: bool) -> Value {
        let mut s = json!({
            "v": self.q.v, "index": self.q.index.map(|i| i as i64).unwrap_or(-1), "paused": self.paused, "volume": self.volume,
            "muted": self.muted, "shuffle": self.q.shuffle, "repeat": self.q.repeat, "ended": self.ended, "ready": self.mpv.is_some(), "missing": self.missing,
            "sleepAt": self.sleep_at, "sleepEnd": self.sleep_end.is_some(), "speed": self.speed
        });
        if full {
            s["queue"] = json!(self.q.list.iter().map(|e| &e.id).collect::<Vec<_>>());
            s["keys"] = json!(self.q.list.iter().map(|e| e.k).collect::<Vec<_>>());
        }
        s
    }
    fn time_now(&self) -> Value {
        json!({ "pos": self.pos, "duration": self.duration, "paused": self.paused })
    }

    fn play(&mut self, ids: Vec<String>, start: usize, shuffle: Option<bool>) {
        let want = ids.get(start).cloned();
        let ok: Vec<String> = ids.into_iter().filter(|id| (self.resolve)(id).is_some()).collect();
        if ok.is_empty() { return; }
        let i = want.and_then(|w| ok.iter().position(|x| *x == w)).unwrap_or(0);
        let sh = shuffle.unwrap_or(self.q.shuffle);
        self.q.set(ok, i, sh);
        if let Some(i) = self.q.index { self.load(i, 0.0, false); }
    }
    fn check_sleep(&mut self) {
        const FADE: f64 = 10.0;
        let left = if let Some(at) = self.sleep_at {
            at - crate::core::store::now_secs()
        } else if self.sleep_end.is_some() && self.duration > 0.0 {
            let x = if self.xfade > 0.0 && self.duration >= 12.0 { self.xfade.min(self.duration / 3.0) } else { 0.0 };
            self.duration - x - self.pos
        } else { return };
        if self.sleep_at.is_some() && left <= 0.0 {
            if left < -2.0 { return self.set_sleep(0); }
            return self.sleep_pause();
        }
        if left < FADE {
            self.sleep_fading = true;
            let k = (left / FADE).clamp(0.0, 1.0);
            self.mpv_set("volume", json!((self.volume * k * k).max(0.0)));
        }
    }
    fn sleep_pause(&mut self) {
        self.sleep_at = None;
        self.sleep_end = None;
        self.cancel_xfade();
        self.mpv_set("pause", json!(true));
        if self.sleep_fading {
            self.sleep_fading = false;
            self.mpv_set("volume", json!(self.volume));
        }
        self.emit_state();
    }
    fn set_sleep(&mut self, min: u32) {
        let was = self.sleep_fading;
        self.sleep_fading = false;
        if was { self.mpv_set("volume", json!(self.volume)); }
        self.sleep_at = None;
        self.sleep_end = None;
        match min {
            0 => {}
            u32::MAX => self.sleep_end = self.q.current().map(|e| e.id.clone()),
            m => self.sleep_at = Some(crate::core::store::now_secs() + m.min(24 * 60) as f64 * 60.0),
        }
        self.emit_state();
    }

    fn toggle(&mut self) {
        if self.mpv.is_none() || self.q.current().is_none() { return; }
        if let Some(p) = self.pending.take() { return self.load(p.i, p.at, false); }
        if self.ended || (!self.loaded && !self.loading) {
            if let Some(i) = self.q.index { self.load(i, 0.0, false); }
            return;
        }
        self.cancel_xfade();
        if self.sleep_fading || self.sleep_at.is_some_and(|a| a <= crate::core::store::now_secs()) { self.set_sleep(0); }
        self.mpv_cmd(json!(["cycle", "pause"]));
    }
    fn seek(&mut self, t: f64) {
        if !t.is_finite() { return; }
        self.cancel_xfade();
        if let Some(p) = self.pending.as_mut() {
            p.at = t.max(0.0);
            self.pos = p.at;
            return self.emit_time();
        }
        if !self.loaded { return; }
        self.mpv_cmd(json!(["seek", t.max(0.0), "absolute+exact"]));
    }
    fn set_volume(&mut self, v: f64) {
        if !v.is_finite() { return; }
        self.volume = v.clamp(0.0, 100.0).round();
        self.mpv_set("volume", json!(self.volume));
        if let Some(t) = &self.tail { t.set("volume", json!(self.volume)); }
        if self.mpv.is_none() { self.emit_state(); }
    }
    fn set_mute(&mut self, b: bool) {
        self.muted = b;
        self.mpv_set("mute", json!(b));
        if let Some(t) = &self.tail { t.set("mute", json!(b)); }
        self.emit_state();
    }
    fn set_repeat(&mut self, r: &str) {
        if !["NONE", "ALL", "ONE"].contains(&r) { return; }
        self.q.repeat = r.into();
        self.mpv_set("loop-file", json!(if r == "ONE" { "inf" } else { "no" }));
        self.arm();
        self.emit_state();
    }
    fn changed(&mut self) {
        self.arm();
        self.emit_state();
    }

    fn restore(&mut self, s: Value) {
        let Some(queue) = s["queue"].as_array() else { return };
        let want = s["index"].as_u64().and_then(|i| queue.get(i as usize)).and_then(|v| v.as_str()).map(String::from);
        let ids: Vec<String> = queue.iter().filter_map(|v| v.as_str()).filter(|id| (self.resolve)(id).is_some()).take(5000).map(String::from).collect();
        if ids.is_empty() { return; }
        let i = want.and_then(|w| ids.iter().position(|x| *x == w)).unwrap_or(0);
        self.q.set(ids, i, false);
        if s["shuffle"].as_bool() == Some(true) { self.q.shuffle = true; }
        let at = s["pos"].as_f64().filter(|p| p.is_finite()).unwrap_or(0.0).max(0.0);
        self.pending = Some(Pending { i, at });
        self.pos = at;
        self.duration = 0.0;
        self.paused = true;
        self.mpv_set("pause", json!(true));
        self.emit_time();
        self.emit_state();
    }
    fn session(&self) -> Value {
        json!({ "queue": self.q.list.iter().map(|e| &e.id).collect::<Vec<_>>(), "index": self.q.index.map(|i| i as i64).unwrap_or(-1), "pos": self.pos.round(), "shuffle": self.q.shuffle })
    }
    fn quit(&mut self) {
        if let Some(m) = self.mpv.take() { m.stop(); }
        if let Some(t) = self.tail.take() { t.stop(); }
    }

    async fn on_cmd(&mut self, c: Cmd) {
        match c {
            Cmd::Play(ids, start) => self.play(ids, start, None),
            Cmd::ShufflePlay(ids) => {
                if ids.is_empty() { return; }
                self.q.shuffle = false;
                let i = rand::random::<usize>() % ids.len();
                self.play(ids, i, Some(true));
            }
            Cmd::Index(i) => if i < self.q.list.len() { self.load(i, 0.0, false) },
            Cmd::Sleep(m) => self.set_sleep(m),
            Cmd::Speed(v) => {
                self.speed = v.clamp(0.25, 4.0);
                self.mpv_set("speed", json!(self.speed));
                if let Some(t) = &self.tail { t.set("speed", json!(self.speed)); }
                self.emit_state();
            }
            Cmd::Toggle => self.toggle(),
            Cmd::Resume => if self.paused || self.ended || self.pending.is_some() { self.toggle() },
            Cmd::Pause => if !self.paused && self.pending.is_none() && self.loaded { self.cancel_xfade(); self.mpv_set("pause", json!(true)) },
            Cmd::Sound(eq, x) => {
                self.cancel_xfade();
                self.eq = eq;
                self.xfade = x.clamp(0.0, 12.0);
                let chain = af_chain(self.eq.as_deref(), self.xfade > 0.0);
                self.mpv_set("af", json!(chain));
                self.ensure_tail().await;
                if let Some(t) = &self.tail { t.set("af", json!(af_chain(self.eq.as_deref(), true))); }
            }
            Cmd::Next => if let Some(n) = self.q.next_index() { self.load(n, 0.0, false) },
            Cmd::Prev => {
                if self.pos > 3.0 && self.loaded { return self.seek(0.0); }
                match self.q.prev_index() {
                    Some(p) => self.load(p, 0.0, false),
                    None => self.seek(0.0),
                }
            }
            Cmd::Seek(t) => self.seek(t),
            Cmd::SeekBy(d) => {
                let max = if self.duration > 1.0 { self.duration - 1.0 } else { f64::MAX };
                self.seek((self.pos + d).clamp(0.0, max));
            }
            Cmd::Volume(v) => self.set_volume(v),
            Cmd::VolumeBy(d) => { let v = self.volume + d; self.set_volume(v); if self.muted && d > 0.0 { self.set_mute(false); } }
            Cmd::Mute(b) => self.set_mute(b),
            Cmd::ToggleMute => { let m = !self.muted; self.set_mute(m); }
            Cmd::Shuffle(b) => { self.q.set_shuffle(b); self.changed(); }
            Cmd::ToggleShuffle => { let s = !self.q.shuffle; self.q.set_shuffle(s); self.changed(); }
            Cmd::Repeat(r) => self.set_repeat(&r),
            Cmd::CycleRepeat => {
                let r = match self.q.repeat.as_str() { "NONE" => "ALL", "ALL" => "ONE", _ => "NONE" };
                self.set_repeat(r);
            }
            Cmd::Move(a, b) => if self.q.move_item(a, b) { self.changed() },
            Cmd::Remove(i) => if self.q.remove(i) { self.changed() },
            Cmd::PlayNext(id) | Cmd::Add(id) if (self.resolve)(&id).is_none() => {}
            Cmd::PlayNext(id) => {
                let empty = self.q.current().is_none();
                self.q.insert_next(id);
                if empty { self.load(0, 0.0, false) } else { self.changed() }
            }
            Cmd::Add(id) => {
                let empty = self.q.current().is_none();
                self.q.append(id);
                if empty { self.load(0, 0.0, false) } else { self.changed() }
            }
            Cmd::AddMany(ids, next) => {
                let ids: Vec<String> = ids.into_iter().take(50_000).filter(|id| (self.resolve)(id).is_some()).collect();
                if ids.is_empty() { return; }
                let empty = self.q.current().is_none();
                if next && !empty {
                    for id in ids.into_iter().rev() { self.q.insert_next(id); }
                } else {
                    for id in ids { self.q.append(id); }
                }
                if empty { self.load(0, 0.0, false) } else { self.changed() }
            }
            Cmd::Clear => if self.q.keep_current() { self.changed() },
            Cmd::SetOption(name, v) => self.mpv_set(&name, v),
            Cmd::Devices(tx) => {
                let list = match &self.mpv { Some(m) => m.ask(json!(["get_property", "audio-device-list"])).await.unwrap_or(json!([])), None => json!([]) };
                let _ = tx.send(list);
            }
            Cmd::Restore(s) => self.restore(s),
            Cmd::Boot(tx) => { let ok = self.boot().await; let _ = tx.send(ok); }
            Cmd::Snapshot(tx) => { let _ = tx.send((self.snapshot(true), self.time_now())); }
            Cmd::Session(tx) => { let _ = tx.send(self.session()); }
            Cmd::Retry(n, seq) => if seq == self.load_seq && n < self.q.list.len() { self.load(n, 0.0, false) },
            Cmd::Quit(_) => {}
            Cmd::KillForTest => if let Some(m) = &self.mpv { m.kill_hard() },
        }
    }
    #[allow(dead_code)]
    fn version(&self) -> &str {
        &self.version
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("{i:020}")).collect()
    }
    #[test]
    fn ecualizador_y_fundido_como_filtros_de_mpv() {
        assert_eq!(eq_filter(false, &[3.0; 10]), None);
        assert_eq!(eq_filter(true, &[0.0; 10]), None);
        assert_eq!(eq_filter(true, &[1.0; 3]), None);
        let mut g = [0.0; 10];
        g[0] = 6.0;
        g[9] = 20.0;
        let f = eq_filter(true, &g).unwrap();
        assert!(f.starts_with("@eq:lavfi=[equalizer=f=31:t=o:w=1:g=6.0,"));
        assert!(f.contains("f=16000:t=o:w=1:g=12.0") && f.ends_with(",volume=-12.0dB]"));
        assert_eq!(af_chain(None, false), "");
        assert_eq!(af_chain(Some("@eq:x"), true), "@eq:x,@xf:lavfi=[volume=volume=1]");
    }
    #[test]
    fn cola_siguiente_anterior_repetir_mover_quitar_aleatorio() {
        let mut q = Queue::new();
        q.set(ids(5), 2, false);
        assert_eq!(q.index, Some(2));
        assert_eq!(q.next_index(), Some(3));
        assert_eq!(q.prev_index(), Some(1));
        q.index = Some(4);
        assert_eq!(q.next_index(), None);
        q.repeat = "ALL".into();
        assert_eq!(q.next_index(), Some(0));
        q.index = Some(0);
        assert_eq!(q.prev_index(), Some(4));
        q.repeat = "NONE".into();
        assert_eq!(q.prev_index(), None);
        q.index = Some(1);
        let cur = q.current().unwrap().clone();
        assert!(q.move_item(1, 3));
        assert_eq!(q.current(), Some(&cur));
        assert_eq!(q.index, Some(3));
        assert!(!q.move_item(9, 0));
        assert!(!q.remove(3));
        assert!(q.remove(0));
        assert_eq!(q.index, Some(2));
        assert_eq!(q.current(), Some(&cur));
        let before: Vec<String> = q.list.iter().map(|e| e.id.clone()).collect();
        q.set_shuffle(true);
        assert_eq!(q.index, Some(0));
        assert_eq!(q.current(), Some(&cur));
        q.append("x".repeat(20));
        q.set_shuffle(false);
        let after: Vec<String> = q.list.iter().map(|e| e.id.clone()).collect();
        assert_eq!(&after[..before.len()], &before[..]);
        assert_eq!(after.last().unwrap(), &"x".repeat(20));
        assert_eq!(q.current(), Some(&cur));
        q.insert_next("y".repeat(20));
        assert_eq!(q.list[q.index.unwrap() + 1].id, "y".repeat(20));
        let mut e = Queue::new();
        e.append("z".into());
        assert_eq!(e.index, Some(0));
    }
}

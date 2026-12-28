use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot};

/// mpv runs isolated: no user config, scripts, ytdl, video or input bindings
pub const BASE_ARGS: &[&str] = &[
    "--idle=yes", "--no-config", "--no-terminal", "--vid=no", "--audio-display=no", "--force-window=no", "--ytdl=no", "--load-scripts=no",
    "--osc=no", "--input-default-bindings=no", "--input-vo-keyboard=no", "--gapless-audio=weak", "--prefetch-playlist=yes", "--volume-max=100",
    "--replaygain=no", "--hr-seek=yes", "--keep-open=no", "--audio-client-name=FudaAstra", "--msg-level=all=error",
];

#[derive(Debug)]
pub enum Msg {
    Prop(String, Value),
    Event(Value),
    Exit,
}

type Waiting = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

pub struct Mpv {
    out: mpsc::UnboundedSender<String>,
    waiting: Waiting,
    seq: AtomicU64,
    child: Mutex<Option<Child>>,
    pub gen: u64,
}

static GEN: AtomicU64 = AtomicU64::new(0);

/// A random IPC name per run, so other programs can't guess it
fn pipe_name() -> String {
    let id: u64 = rand::random();
    if cfg!(windows) {
        format!(r"\\.\pipe\fudaastra-{id:016x}")
    } else {
        std::env::temp_dir().join(format!("fudaastra-{id:016x}.sock")).to_string_lossy().into_owned()
    }
}

#[cfg(windows)]
async fn connect(name: &str) -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    tokio::net::windows::named_pipe::ClientOptions::new().open(name)
}
#[cfg(not(windows))]
async fn connect(name: &str) -> std::io::Result<tokio::net::UnixStream> {
    tokio::net::UnixStream::connect(name).await
}

#[cfg(windows)]
fn tie_to_us(child: std::os::windows::io::RawHandle) {
    use windows_sys::Win32::System::JobObjects::*;
    static JOB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let j = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if j.is_null() { return 0; }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(j, JobObjectExtendedLimitInformation, &info as *const _ as *const _, std::mem::size_of_val(&info) as u32);
        j as usize
    });
    if job != 0 { unsafe { AssignProcessToJobObject(job as _, child as _); } }
}

impl Mpv {
    pub async fn start(bin: &str, extra: &[String], events: mpsc::UnboundedSender<(u64, Msg)>) -> Result<Arc<Self>, String> {
        let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
        let pipe = pipe_name();
        let mut cmd = Command::new(bin);
        cmd.args(BASE_ARGS).args(extra).arg(format!("--input-ipc-server={pipe}"));
        cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);
        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        #[cfg(windows)]
        if let Some(h) = child.raw_handle() { tie_to_us(h); }
        let err_text = Arc::new(Mutex::new(String::new()));
        if let Some(mut se) = child.stderr.take() {
            let et = err_text.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 1024];
                while let Ok(n) = se.read(&mut buf).await {
                    if n == 0 { break; }
                    let mut e = et.lock().unwrap();
                    e.push_str(&String::from_utf8_lossy(&buf[..n]));
                    if e.len() > 2000 { let cut = e.len() - 2000; *e = e[e.char_indices().find(|(i, _)| *i >= cut).map(|x| x.0).unwrap_or(0)..].to_string(); }
                }
            });
        }
        let mut conn = None;
        for _ in 0..60 {
            if let Ok(Some(_)) = child.try_wait() {
                let e = err_text.lock().unwrap().trim().to_string();
                return Err(if e.is_empty() { "mpv no arrancó".into() } else { e });
            }
            match connect(&pipe).await {
                Ok(c) => { conn = Some(c); break; }
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
        let Some(conn) = conn else {
            let _ = child.start_kill();
            return Err("mpv no respondió".into());
        };
        let (rd, wr) = tokio::io::split(conn);
        let (out, rx) = mpsc::unbounded_channel::<String>();
        let waiting: Waiting = Arc::new(Mutex::new(HashMap::new()));
        tokio::spawn(writer(wr, rx));
        let w2 = waiting.clone();
        let mpv = Arc::new(Self { out, waiting, seq: AtomicU64::new(0), child: Mutex::new(Some(child)), gen });
        let weak = Arc::downgrade(&mpv);
        tokio::spawn(async move {
            reader(rd, w2.clone(), events.clone(), gen).await;
            for (_, w) in w2.lock().unwrap().drain() {
                let _ = w.send(Err("mpv cerrado".into()));
            }
            if let Some(m) = weak.upgrade() {
                let c = m.child.lock().unwrap().take();
                if let Some(mut c) = c {
                    let _ = tokio::time::timeout(Duration::from_secs(2), c.wait()).await;
                }
            }
            let _ = events.send((gen, Msg::Exit));
        });
        Ok(mpv)
    }

    pub fn cmd(&self, args: Value) {
        let _ = self.out.send(json!({ "command": args }).to_string() + "\n");
    }

    pub async fn ask(&self, args: Value) -> Result<Value, String> {
        let id = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = oneshot::channel();
        self.waiting.lock().unwrap().insert(id, tx);
        if self.out.send(json!({ "command": args, "request_id": id }).to_string() + "\n").is_err() {
            self.waiting.lock().unwrap().remove(&id);
            return Err("mpv no está conectado".into());
        }
        match tokio::time::timeout(Duration::from_secs(8), rx).await {
            Ok(Ok(r)) => r,
            _ => {
                self.waiting.lock().unwrap().remove(&id);
                Err("mpv tardó demasiado".into())
            }
        }
    }

    pub fn set(&self, name: &str, v: Value) {
        self.cmd(json!(["set_property", name, v]));
    }

    pub fn stop(&self) {
        self.cmd(json!(["quit"]));
        let child = self.child.lock().unwrap().take();
        if let Some(mut c) = child {
            tokio::spawn(async move {
                if tokio::time::timeout(Duration::from_millis(800), c.wait()).await.is_err() {
                    let _ = c.kill().await;
                }
            });
        }
    }

    pub fn kill_hard(&self) {
        if let Some(c) = self.child.lock().unwrap().as_mut() {
            let _ = c.start_kill();
        }
    }
}

async fn writer(mut w: impl AsyncWrite + Unpin, mut rx: mpsc::UnboundedReceiver<String>) {
    while let Some(line) = rx.recv().await {
        if w.write_all(line.as_bytes()).await.is_err() { break; }
        let _ = w.flush().await;
    }
}

async fn reader(r: impl AsyncRead + Unpin, waiting: Waiting, events: mpsc::UnboundedSender<(u64, Msg)>, gen: u64) {
    let mut lines = BufReader::new(r);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match lines.read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if buf.len() > 4_000_000 { continue; }
        let Ok(m) = serde_json::from_slice::<Value>(&buf) else { continue };
        if let Some(id) = m["request_id"].as_u64().filter(|i| *i > 0) {
            if let Some(w) = waiting.lock().unwrap().remove(&id) {
                let r = if m["error"] == "success" { Ok(m["data"].clone()) } else { Err(m["error"].as_str().unwrap_or("error").to_string()) };
                let _ = w.send(r);
            }
            continue;
        }
        match m["event"].as_str() {
            Some("property-change") => {
                let name = m["name"].as_str().unwrap_or("").to_string();
                let _ = events.send((gen, Msg::Prop(name, m["data"].clone())));
            }
            Some(_) => { let _ = events.send((gen, Msg::Event(m))); }
            None => {}
        }
    }
}

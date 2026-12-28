use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Show,
    Quit,
    Open(Vec<String>),
}
/// One running copy per user, through a local channel that is not reachable from the network.
/// Requests from another copy are size-limited and only accept absolute paths
const MAX_BYTES: usize = 64 * 1024;
const MAX_FILES: usize = 500;
impl Ask {
    fn bytes(&self) -> Vec<u8> {
        match self {
            Ask::Show => b"show\n".to_vec(),
            Ask::Quit => b"quit\n".to_vec(),
            Ask::Open(files) => {
                let mut v = b"open\n".to_vec();
                for f in files.iter().take(MAX_FILES) {
                    if v.len() + f.len() + 1 > MAX_BYTES { break; }
                    v.extend_from_slice(f.as_bytes());
                    v.push(b'\n');
                }
                v
            }
        }
    }
    fn read(b: &[u8]) -> Option<Self> {
        match b {
            b"show\n" => Some(Ask::Show),
            b"quit\n" => Some(Ask::Quit),
            _ => {
                let rest = b.strip_prefix(b"open\n")?;
                let text = std::str::from_utf8(rest).ok()?;
                let files: Vec<String> = text.lines().filter(|l| !l.is_empty() && l.len() < 1024 && !l.chars().any(char::is_control) && Path::new(l).is_absolute()).take(MAX_FILES).map(String::from).collect();
                (!files.is_empty()).then_some(Ask::Open(files))
            }
        }
    }
}

static STARTUP: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
pub fn set_startup(files: Vec<String>) { let _ = STARTUP.set(files); }
pub fn startup() -> &'static [String] { STARTUP.get().map(Vec::as_slice).unwrap_or(&[]) }

async fn read_all<R: tokio::io::AsyncRead + Unpin>(r: &mut R) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    let _ = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            match r.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(k) => { out.extend_from_slice(&buf[..k]); if out.len() >= MAX_BYTES || out == b"show\n" || out == b"quit\n" { break; } }
            }
        }
    }).await;
    out.truncate(MAX_BYTES);
    out
}

fn name(data: &Path) -> String {
    let h = crate::core::library::hash(&data.to_string_lossy());
    if cfg!(windows) { format!(r"\\.\pipe\fudaastra-{h}") } else { data.join("fudaastra.sock").to_string_lossy().into_owned() }
}

pub fn other_running(data: &Path, ask: Ask) -> bool {
    let n = name(data);
    crate::rt::block_on(async move {
        #[cfg(windows)]
        let c = tokio::net::windows::named_pipe::ClientOptions::new().open(&n);
        #[cfg(not(windows))]
        let c = tokio::net::UnixStream::connect(&n).await;
        match c {
            Ok(mut c) => {
                let _ = tokio::time::timeout(std::time::Duration::from_secs(2), async { let _ = c.write_all(&ask.bytes()).await; let _ = c.shutdown().await; }).await;
                true
            }
            Err(_) => false,
        }
    })
}

pub fn listen(data: &Path, on: impl Fn(Ask) + Send + Sync + 'static) {
    let n = name(data);
    crate::rt::spawn(async move {
        #[cfg(windows)]
        {
            use tokio::net::windows::named_pipe::ServerOptions;
            let Ok(mut server) = ServerOptions::new().first_pipe_instance(true).reject_remote_clients(true).create(&n) else { return };
            loop {
                if server.connect().await.is_err() { break; }
                let got = read_all(&mut server).await;
                if let Some(a) = Ask::read(&got) { on(a); }
                let _ = server.disconnect();
                let Ok(next) = ServerOptions::new().reject_remote_clients(true).create(&n) else { break };
                server = next;
            }
        }
        #[cfg(not(windows))]
        {
            let _ = std::fs::remove_file(&n);
            let Ok(l) = tokio::net::UnixListener::bind(&n) else { return };
            while let Ok((mut c, _)) = l.accept().await {
                let got = read_all(&mut c).await;
                if let Some(a) = Ask::read(&got) { on(a); }
            }
        }
    });
}

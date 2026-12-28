use super::library::Track;
use super::store::{read_json, write_json};
use lofty::config::ParseOptions;
use lofty::file::TaggedFileExt;
use lofty::prelude::ItemKey;
use lofty::probe::Probe;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;
use unicode_normalization::UnicodeNormalization;

const API: &str = "https://lrclib.net/api/";
pub const VER: u64 = 2;
const DAY: f64 = 864e5;

pub type Fetch = Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = Result<(u16, String), String>> + Send>> + Send + Sync>;

pub fn http_fetch() -> Fetch {
    let client = reqwest::Client::builder()
        .user_agent(concat!("FudaAstra/", env!("CARGO_PKG_VERSION"), " (desktop music player)"))
        .redirect(reqwest::redirect::Policy::none())
        // The only network access: lrclib.net, with a timeout and a size cap on the answer
        .timeout(Duration::from_secs(12))
        .build()
        .expect("cliente http");
    Arc::new(move |url| {
        let c = client.clone();
        Box::pin(async move {
            let mut r = c.get(url).send().await.map_err(|e| e.to_string())?;
            let code = r.status().as_u16();
            let mut body: Vec<u8> = vec![];
            while let Some(part) = r.chunk().await.map_err(|e| e.to_string())? {
                if body.len() + part.len() > 2_000_000 { return Err("respuesta demasiado grande".into()); }
                body.extend_from_slice(&part);
            }
            Ok((code, String::from_utf8_lossy(&body).into_owned()))
        })
    })
}

static NON_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]+").unwrap());
static TAGS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*[(\[][^)\]]*\b(feat|ft|with|con|official|oficial|video|audio|lyrics?|letra|visuali[sz]er|remaster(ed)?|remasterizado|hd|4k|mv)\b[^)\]]*[)\]]").unwrap()
});
static REMASTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s+[-–]\s+(\d{4}\s+)?remaster(ed)?(\s+\d{4})?$").unwrap());
static FEAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s+(feat|ft)\.?\s.+$").unwrap());
static SPLIT_ARTIST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s*(?:,|&|•| y | and | x | feat\.? )\s*").unwrap());
static DASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r" [-–] ").unwrap());
static IS_LRC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*\[\d{1,3}:\d{1,2}([.:]\d{1,3})?\]").unwrap());

pub fn norm(s: &str) -> String {
    let base: String = s.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>().to_lowercase();
    NON_WORD.replace_all(&base, " ").trim().to_string()
}
pub fn clean(t: &str) -> String {
    let a = TAGS.replace_all(t, "");
    let b = REMASTER.replace(&a, "");
    let c = FEAT.replace(&b, "");
    let c = c.trim();
    if c.is_empty() { t.to_string() } else { c.to_string() }
}
pub fn is_lrc(s: &str) -> bool {
    IS_LRC.is_match(s)
}

fn str_of(v: &Value) -> String {
    v.as_str().filter(|s| s.len() < 60000).unwrap_or("").to_string()
}

fn scalar(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        return s[1..s.len() - 1].replace("''", "'");
    }
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        return serde_json::from_str::<String>(s).unwrap_or_else(|_| s[1..s.len() - 1].to_string());
    }
    s.to_string()
}

pub fn word_times(src: &str) -> Option<Value> {
    if src.len() > 600_000 || !src.contains("words:") {
        return None;
    }
    let mut lines: Vec<(u64, u64, Vec<(u64, String)>)> = Vec::new();
    let mut in_line = false;
    let num = |s: &str| -> Option<u64> { if s.len() <= 8 && !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) { s.parse().ok() } else { None } };
    for raw in src.split('\n') {
        let raw = raw.trim_end_matches('\r');
        if raw.starts_with("- ") {
            lines.push((0, 0, Vec::new()));
            in_line = true;
            continue;
        }
        if !in_line { continue; }
        let l = lines.last_mut().unwrap();
        if let Some(t) = raw.strip_prefix("  - text: ") {
            l.2.push((0, scalar(t).chars().take(80).collect()));
        } else if let Some(v) = raw.strip_prefix("    start_ms: ") {
            if let (Some(n), Some(w)) = (num(v), l.2.last_mut()) { w.0 = n; }
        } else if let Some(v) = raw.strip_prefix("  start_ms: ") {
            if let Some(n) = num(v) { l.0 = n; }
        } else if let Some(v) = raw.strip_prefix("  end_ms: ") {
            if let Some(n) = num(v) { l.1 = n; }
        }
    }
    let out: Vec<Value> = lines.into_iter().filter(|l| !l.2.is_empty()).take(600)
        .map(|(t, e, w)| json!({ "t": t, "e": e, "w": w.into_iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>() }))
        .collect();
    if out.is_empty() { None } else { Some(Value::Array(out)) }
}

fn pack(x: &Value) -> Value {
    let words = if x["hasWordSync"].as_bool() == Some(true) { x["lyricsfile"].as_str().and_then(word_times) } else { None };
    json!({
        "synced": str_of(&x["syncedLyrics"]), "plain": str_of(&x["plainLyrics"]),
        "instrumental": x["instrumental"].as_bool() == Some(true), "words": words
    })
}

pub struct Query {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
}

async fn ask(fetch: &Fetch, p: &str, params: &[(&str, String)]) -> Result<Option<Value>, String> {
    let mut url = url::Url::parse(&format!("{API}{p}")).unwrap();
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in params { q.append_pair(k, v); }
    }
    let mut again = true;
    loop {
        let (code, body) = fetch(url.to_string()).await?;
        if code == 404 { return Ok(None); }
        if code == 503 && again {
            again = false;
            tokio::time::sleep(Duration::from_millis(1200)).await;
            continue;
        }
        if !(200..300).contains(&code) { return Err(format!("http {code}")); }
        return serde_json::from_str(&body).map(Some).map_err(|e| e.to_string());
    }
}

pub async fn lrclib(fetch: &Fetch, q: &Query) -> Result<Option<Value>, String> {
    let lead = SPLIT_ARTIST.split(&q.artist).next().filter(|s| !s.is_empty()).unwrap_or(&q.artist).to_string();
    let mut name = clean(&q.title);
    if norm(&name).starts_with(&(norm(&lead) + " ")) && DASH.is_match(&name) {
        name = DASH.split(&name).skip(1).collect::<Vec<_>>().join(" - ");
    }
    let dur = q.duration.round();
    let mut exact: Option<Value> = None;
    if !q.album.is_empty() && dur > 0.0 {
        exact = ask(fetch, "get", &[("track_name", name.clone()), ("artist_name", lead.clone()), ("album_name", q.album.clone()), ("duration", format!("{dur}"))]).await?;
        if let Some(e) = &exact {
            if (e["syncedLyrics"].is_string() && e["hasWordSync"].as_bool() == Some(true)) || e["instrumental"].as_bool() == Some(true) {
                return Ok(Some(pack(e)));
            }
        }
    }
    let found = ask(fetch, "search", &[("track_name", name.clone()), ("artist_name", lead.clone())]).await?;
    let (want_t, want_a) = (norm(&name), norm(&lead));
    let mut same: Vec<(&Value, f64)> = found.as_ref().and_then(Value::as_array).map(|a| a.iter().filter(|x| {
        let t = norm(&clean(&str_of(&x["trackName"])));
        let a = norm(&str_of(&x["artistName"]));
        !t.is_empty() && !a.is_empty() && (t == want_t || t.starts_with(&(want_t.clone() + " "))) && (a.contains(&want_a) || want_a.contains(&a))
    }).map(|x| (x, (x["duration"].as_f64().unwrap_or(0.0) - dur).abs())).collect()).unwrap_or_default();
    same.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    let synced = |x: &Value| x["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty());
    if let Some(s) = same.iter().find(|s| synced(s.0) && s.0["hasWordSync"].as_bool() == Some(true) && s.1 <= 2.0) {
        return Ok(Some(pack(s.0)));
    }
    if let Some(e) = exact.as_ref().filter(|e| synced(e)) { return Ok(Some(pack(e))); }
    if let Some(s) = same.iter().find(|s| synced(s.0) && s.1 <= 3.0) { return Ok(Some(pack(s.0))); }
    if let Some(e) = &exact { return Ok(Some(pack(e))); }
    if let Some(s) = same.iter().find(|s| s.0["plainLyrics"].as_str().is_some_and(|p| !p.is_empty()) && s.1 <= 30.0) {
        return Ok(Some(json!({ "synced": "", "plain": str_of(&s.0["plainLyrics"]), "instrumental": false })));
    }
    Ok(None)
}

pub fn from_file(file: &Path) -> Option<Value> {
    for ext in ["lrc", "LRC"] {
        let p = file.with_extension(ext);
        if let Ok(m) = std::fs::metadata(&p) {
            if m.len() > 0 && m.len() < 1_000_000 {
                if let Ok(b) = std::fs::read(&p) {
                    let txt = String::from_utf8_lossy(&b);
                    let txt = txt.trim_start_matches('\u{feff}');
                    if is_lrc(txt) {
                        return Some(json!({ "synced": txt, "plain": "", "src": "lrc-file" }));
                    }
                }
            }
        }
    }
    let tagged = Probe::open(file).ok()?.guess_file_type().ok()?.options(ParseOptions::new().read_cover_art(false)).read().ok()?;
    for tag in tagged.tags() {
        for key in [ItemKey::Lyrics, ItemKey::UnsyncLyrics] {
            if let Some(txt) = tag.get_string(key).filter(|t| !t.trim().is_empty()) {
                let txt: String = txt.chars().take(60000).collect();
                return Some(if is_lrc(&txt) { json!({ "synced": txt, "plain": "", "src": "tag" }) } else { json!({ "synced": "", "plain": txt, "src": "tag" }) });
            }
        }
    }
    None
}

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
}

pub struct Lyrics {
    file: PathBuf,
    store: Mutex<Map<String, Value>>,
    dirty: Mutex<bool>,
    fetch: Fetch,
    busy: Mutex<HashMap<String, broadcast::Sender<Value>>>,
}

impl Lyrics {
    pub fn open(data_dir: &Path, fetch: Fetch) -> Arc<Self> {
        let file = data_dir.join("lyrics.json");
        let store = read_json::<Map<String, Value>>(&file).unwrap_or_default();
        Arc::new(Self { file, store: Mutex::new(store), dirty: Mutex::new(false), fetch, busy: Mutex::new(HashMap::new()) })
    }

    fn fresh(v: &Value) -> bool {
        if !v.is_object() || v.as_object().unwrap().keys().all(|k| k == "off") { return false; }
        let synced = v["synced"].as_str().is_some_and(|s| !s.is_empty());
        if synced { return v["ver"].as_u64() == Some(VER); }
        if v["instrumental"].as_bool() == Some(true) { return true; }
        let days = if v["none"].as_bool() == Some(true) { 3.0 } else { 14.0 };
        now_ms() - v["at"].as_f64().unwrap_or(0.0) < days * DAY
    }

    fn save(&self, id: &str, v: Value) {
        let mut s = self.store.lock().unwrap();
        s.insert(id.to_string(), v);
        if s.len() > 4000 {
            let mut keys: Vec<(String, f64)> = s.iter().map(|(k, v)| (k.clone(), v["at"].as_f64().unwrap_or(0.0))).collect();
            keys.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
            let n = keys.len() - 3000;
            for (k, _) in keys.into_iter().take(n) { s.remove(&k); }
        }
        *self.dirty.lock().unwrap() = true;
    }

    pub async fn get(self: &Arc<Self>, id: &str, t: Track, online: bool) -> Value {
        let mut rx = {
            let mut busy = self.busy.lock().unwrap();
            if let Some(tx) = busy.get(id) {
                Some(tx.subscribe())
            } else {
                busy.insert(id.to_string(), broadcast::channel(1).0);
                None
            }
        };
        if let Some(rx) = rx.as_mut() {
            return rx.recv().await.unwrap_or(json!({ "none": true }));
        }
        let v = self.load(id, &t, online).await;
        if let Some(tx) = self.busy.lock().unwrap().remove(id) {
            let _ = tx.send(v.clone());
        }
        v
    }

    async fn load(&self, id: &str, t: &Track, online: bool) -> Value {
        let saved = self.store.lock().unwrap().get(id).cloned().unwrap_or(Value::Null);
        let path = PathBuf::from(&t.path);
        let own = tokio::task::spawn_blocking(move || from_file(&path)).await.ok().flatten();
        let off = saved["off"].as_f64().unwrap_or(0.0);
        if let Some(o) = own.as_ref().filter(|o| o["src"] == "lrc-file") {
            let mut o = o.clone();
            o["off"] = json!(off);
            return o;
        }
        let own_synced = own.as_ref().is_some_and(|o| o["synced"].as_str().is_some_and(|s| !s.is_empty()));
        let saved_synced = saved["synced"].as_str().is_some_and(|s| !s.is_empty());
        if Self::fresh(&saved) && !(own_synced && !saved_synced) {
            return saved;
        }
        let (mut net, mut ok) = (None, true);
        if online {
            let q = Query { title: t.title.clone(), artist: t.artist.clone(), album: t.album.clone(), duration: t.duration };
            match lrclib(&self.fetch, &q).await {
                Ok(v) => net = v,
                Err(_) => ok = false,
            }
        }
        let has = |v: &Option<Value>, k: &str| v.as_ref().is_some_and(|x| x[k].as_str().is_some_and(|s| !s.is_empty()) || (k == "instrumental" && x[k] == true));
        let mut v = if has(&net, "synced") || has(&net, "instrumental") {
            let mut n = net.clone().unwrap();
            n["src"] = json!("lrc");
            n
        } else if own_synced || has(&own, "plain") {
            own.clone().unwrap()
        } else if has(&net, "plain") {
            let mut n = net.clone().unwrap();
            n["src"] = json!("lrc");
            n
        } else if ok {
            json!({ "none": true })
        } else {
            json!({ "none": true, "offline": true })
        };
        if off != 0.0 { v["off"] = json!(off); }
        if ok && online {
            let mut s = v.clone();
            s["at"] = json!(now_ms());
            s["ver"] = json!(VER);
            self.save(id, s);
        }
        v
    }

    pub fn set_offset(&self, id: &str, off: f64) {
        if !off.is_finite() { return; }
        let mut s = self.store.lock().unwrap();
        let e = s.entry(id.to_string()).or_insert_with(|| json!({}));
        if !e.is_object() { *e = json!({}); }
        e["off"] = json!(off.clamp(-30.0, 30.0));
        *self.dirty.lock().unwrap() = true;
    }
    pub fn clear(&self) {
        self.store.lock().unwrap().clear();
        *self.dirty.lock().unwrap() = true;
        self.flush();
    }
    pub fn flush(&self) {
        if std::mem::take(&mut *self.dirty.lock().unwrap()) {
            let s = self.store.lock().unwrap().clone();
            let _ = write_json(&self.file, &s);
        }
    }
}

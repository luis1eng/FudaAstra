use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// A damaged file is set aside as `.json.corrupt` instead of being overwritten
pub fn read_json<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let bytes = fs::read(file).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(v) => Some(v),
        Err(_) => {
            let _ = fs::rename(file, file.with_extension("json.corrupt"));
            None
        }
    }
}

/// Atomic save: write a temp file, then rename it over the old one
pub fn write_json<T: Serialize>(file: &Path, data: &T) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    let done = fs::write(&tmp, serde_json::to_vec(data)?).and_then(|_| fs::rename(&tmp, file));
    if done.is_err() { let _ = fs::remove_file(&tmp); }
    done
}

pub struct Later<T: Serialize + Clone> {
    file: PathBuf,
    data: Mutex<Option<T>>,
}
impl<T: Serialize + Clone> Later<T> {
    pub fn new(file: PathBuf) -> Self {
        Self { file, data: Mutex::new(None) }
    }
    pub fn save(&self, v: T) {
        *self.data.lock().unwrap() = Some(v);
    }
    pub fn flush(&self) {
        let v = self.data.lock().unwrap().take();
        if let Some(v) = v {
            let _ = write_json(&self.file, &v);
        }
    }
}

pub type Keys = BTreeMap<String, String>;

pub const ACTIONS: &[&str] = &[
    "playPause", "next", "prev", "seekFwd", "seekBack", "volUp", "volDown", "mute", "shuffle", "repeat", "nowPlaying", "search", "showApp",
];
pub const GLOBAL_ACTIONS: &[&str] = &["playPause", "next", "prev", "seekFwd", "seekBack", "volUp", "volDown", "mute", "shuffle", "repeat", "showApp"];

pub fn default_keys() -> Keys {
    [
        ("playPause", "Space"), ("next", "Ctrl+ArrowRight"), ("prev", "Ctrl+ArrowLeft"),
        ("seekFwd", "ArrowRight"), ("seekBack", "ArrowLeft"), ("volUp", "Ctrl+ArrowUp"), ("volDown", "Ctrl+ArrowDown"),
        ("mute", "M"), ("shuffle", "Ctrl+S"), ("repeat", "Ctrl+R"), ("search", "Ctrl+F"),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect()
}
pub fn default_global() -> Keys {
    [("playPause", "Ctrl+Alt+Home"), ("next", "Ctrl+Alt+PageDown"), ("prev", "Ctrl+Alt+PageUp")]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    pub online: bool,
    pub panel_off: bool,
    pub volume: f64,
    pub muted: bool,
    pub exclusive: bool,
    pub device: String,
    pub mpv_path: String,
    pub folders: Vec<String>,
    pub shuffle: bool,
    pub repeat: String,
    pub close_to_tray: bool,
    pub media_keys: bool,
    pub autoplay: bool,
    pub popup: bool,
    pub sort_songs: String,
    pub lang: String,
    pub sort_albums: String,
    pub eq_on: bool,
    pub eq: Vec<f64>,
    pub replaygain: String,
    pub crossfade: f64,
    pub keys: Keys,
    pub global: Keys,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dynamic".into(), online: true, panel_off: false, volume: 80.0, muted: false, exclusive: false,
            device: "auto".into(), mpv_path: String::new(), folders: vec![], shuffle: false, repeat: "NONE".into(),
            close_to_tray: cfg!(windows), media_keys: true, autoplay: true, popup: true, sort_songs: "artist".into(), lang: "auto".into(), sort_albums: "artist".into(), eq_on: false, eq: vec![0.0; 10], replaygain: "album".into(), crossfade: 0.0, keys: default_keys(), global: default_global(),
        }
    }
}

pub fn valid_accel(s: &str) -> bool {
    if s.is_empty() || s.len() > 40 {
        return false;
    }
    let parts: Vec<&str> = s.split('+').collect();
    let (key, mods) = parts.split_last().unwrap();
    let mods_ok = mods.iter().all(|m| matches!(*m, "Ctrl" | "Alt" | "Shift" | "Super"));
    let key_ok = !key.is_empty() && key.len() <= 20 && key.chars().all(|c| c.is_ascii_alphanumeric()) && !matches!(*key, "Ctrl" | "Alt" | "Shift" | "Super");
    mods_ok && key_ok
}

fn keys_ok(v: &Value, allowed: &[&str]) -> Option<Keys> {
    let o = v.as_object()?;
    if o.len() > 20 {
        return None;
    }
    let mut out = Keys::new();
    for (k, v) in o {
        let s = v.as_str()?;
        if !allowed.contains(&k.as_str()) || !(s.is_empty() || valid_accel(s)) {
            return None;
        }
        if !s.is_empty() {
            out.insert(k.clone(), s.to_string());
        }
    }
    Some(out)
}

pub struct Store {
    file: PathBuf,
    data: Mutex<Settings>,
    dirty: AtomicBool,
}
impl Store {
    pub fn open(file: PathBuf) -> Self {
        let data: Settings = read_json(&file).unwrap_or_default();
        let s = Self { file, data: Mutex::new(data), dirty: AtomicBool::new(false) };
        s.sanitize();
        s
    }
    fn sanitize(&self) {
        let mut d = self.data.lock().unwrap();
        if d.theme != "dynamic" && d.theme != "black" {
            d.theme = "dynamic".into();
        }
        if !["NONE", "ALL", "ONE"].contains(&d.repeat.as_str()) {
            d.repeat = "NONE".into();
        }
        d.volume = d.volume.clamp(0.0, 100.0);
        d.folders.truncate(50);
        d.keys.retain(|k, v| ACTIONS.contains(&k.as_str()) && valid_accel(v));
        d.global.retain(|k, v| GLOBAL_ACTIONS.contains(&k.as_str()) && valid_accel(v));
    }
    pub fn get(&self) -> Settings {
        self.data.lock().unwrap().clone()
    }
    pub fn update(&self, f: impl FnOnce(&mut Settings)) {
        f(&mut self.data.lock().unwrap());
        self.dirty.store(true, Ordering::SeqCst);
    }
    pub fn set_from_window(&self, key: &str, v: &Value) -> bool {
        let mut d = self.data.lock().unwrap();
        let ok = match key {
            "theme" => v.as_str().filter(|s| *s == "dynamic" || *s == "black").map(|s| d.theme = s.into()).is_some(),
            "online" => v.as_bool().map(|b| d.online = b).is_some(),
            "panelOff" => v.as_bool().map(|b| d.panel_off = b).is_some(),
            "exclusive" => v.as_bool().map(|b| d.exclusive = b).is_some(),
            "closeToTray" => v.as_bool().map(|b| d.close_to_tray = b).is_some(),
            "mediaKeys" => v.as_bool().map(|b| d.media_keys = b).is_some(),
            "autoplay" => v.as_bool().map(|b| d.autoplay = b).is_some(),
            "popup" => v.as_bool().map(|b| d.popup = b).is_some(),
            "lang" => v.as_str().filter(|s| *s == "auto" || crate::ui::texts::LANGS.iter().any(|l| l.0 == *s)).map(|s| d.lang = s.into()).is_some(),
            "sortSongs" => v.as_str().filter(|s| matches!(*s, "artist" | "title" | "album" | "year" | "added")).map(|s| d.sort_songs = s.into()).is_some(),
            "eqOn" => v.as_bool().map(|b| d.eq_on = b).is_some(),
            "eq" => v.as_array().filter(|a| a.len() == 10 && a.iter().all(|x| x.as_f64().is_some_and(f64::is_finite))).map(|a| d.eq = a.iter().map(|x| (x.as_f64().unwrap().clamp(-12.0, 12.0) * 2.0).round() / 2.0).collect()).is_some(),
            "replaygain" => v.as_str().filter(|s| matches!(*s, "off" | "track" | "album")).map(|s| d.replaygain = s.into()).is_some(),
            "crossfade" => v.as_f64().filter(|x| x.is_finite() && (0.0..=12.0).contains(x)).map(|x| d.crossfade = x.round()).is_some(),
            "sortAlbums" => v.as_str().filter(|s| matches!(*s, "artist" | "title" | "year" | "added")).map(|s| d.sort_albums = s.into()).is_some(),
            "device" => v.as_str().filter(|s| s.len() < 400 && !s.contains(['\r', '\n'])).map(|s| d.device = s.into()).is_some(),
            "keys" => keys_ok(v, ACTIONS).map(|k| d.keys = k).is_some(),
            "global" => keys_ok(v, GLOBAL_ACTIONS).map(|k| d.global = k).is_some(),
            _ => false,
        };
        if ok {
            self.dirty.store(true, Ordering::SeqCst);
        }
        ok
    }
    pub fn flush(&self) {
        if self.dirty.swap(false, Ordering::SeqCst) {
            let d = self.get();
            let _ = write_json(&self.file, &d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn un_json_danado_se_aparta_y_no_se_pisa() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("settings.json");
        fs::write(&f, b"{\"volume\": 50, \"fol").unwrap();
        assert!(read_json::<Settings>(&f).is_none());
        assert!(!f.exists());
        assert_eq!(fs::read(f.with_extension("json.corrupt")).unwrap(), b"{\"volume\": 50, \"fol");
        let bad = dir.path().join("settings.json.corrupt").join("x.json");
        assert!(write_json(&bad, &1).is_err());
    }
    #[test]
    fn solo_acepta_valores_validos() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path().join("a.json"));
        assert!(s.set_from_window("theme", &json!("black")));
        assert!(!s.set_from_window("theme", &json!("rosa")));
        assert!(s.set_from_window("sortSongs", &json!("year")));
        assert!(!s.set_from_window("sortAlbums", &json!("album")));
        assert!(s.set_from_window("eq", &json!([1, 2, 3, 4, 5, 6, 7, 8, 9, 40])));
        assert_eq!(s.get().eq[9], 12.0);
        assert!(!s.set_from_window("eq", &json!([1, 2])));
        assert!(!s.set_from_window("replaygain", &json!("loud")));
        assert!(!s.set_from_window("crossfade", &json!(30)));
        assert!(!s.set_from_window("mpvPath", &json!("C:/malo.exe")));
        assert!(!s.set_from_window("folders", &json!(["/"])));
        assert!(s.set_from_window("global", &json!({"playPause": "Ctrl+Alt+Home", "next": ""})));
        assert!(!s.set_from_window("global", &json!({"search": "Ctrl+F"})), "buscar no es global");
        assert!(!s.set_from_window("keys", &json!({"playPause": "Ctrl+<script>"})));
        s.flush();
        let again = Store::open(dir.path().join("a.json"));
        assert_eq!(again.get().theme, "black");
        assert_eq!(again.get().global.len(), 1);
        assert!(valid_accel("Ctrl+Alt+PageDown") && valid_accel("Space") && valid_accel("F13"));
        assert!(!valid_accel("Ctrl+") && !valid_accel("Hyper+A") && !valid_accel("Ctrl+Alt"));
    }
}

pub fn now_secs() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

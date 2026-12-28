use super::engine::is_id;
use super::library::View;
use super::store::{read_json, write_json};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;

const MAX_LISTS: usize = 1000;
const MAX_TRACKS: usize = 20_000;
const MAX_NAME: usize = 120;
pub const LIKED: &str = "liked";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub tracks: Vec<String>,
    pub created: u64,
    pub changed: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Lists {
    pub liked: Vec<String>,
    pub playlists: Vec<Playlist>,
    #[serde(skip)]
    file: PathBuf,
    #[serde(skip)]
    liked_set: HashSet<String>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn clean_name(s: &str) -> String {
    let one: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let t = one.split_whitespace().collect::<Vec<_>>().join(" ");
    t.chars().take(MAX_NAME).collect()
}

fn clean_ids(v: &mut Vec<String>, unique: bool) {
    let mut seen = HashSet::new();
    v.retain(|id| is_id(id) && (!unique || seen.insert(id.clone())));
    v.truncate(MAX_TRACKS);
}

impl Lists {
    pub fn open(file: PathBuf) -> Self {
        let mut l: Lists = read_json(&file).unwrap_or_default();
        l.file = file;
        clean_ids(&mut l.liked, true);
        l.playlists.truncate(MAX_LISTS);
        let mut ids = HashSet::new();
        l.playlists.retain(|p| is_id(&p.id) && ids.insert(p.id.clone()));
        for p in l.playlists.iter_mut() {
            p.name = clean_name(&p.name);
            clean_ids(&mut p.tracks, false);
        }
        l.reindex();
        l
    }
    fn reindex(&mut self) {
        self.liked_set = self.liked.iter().cloned().collect();
    }
    pub fn save(&self) {
        let _ = write_json(&self.file, self);
    }

    pub fn is_liked(&self, id: &str) -> bool { self.liked_set.contains(id) }

    pub fn toggle_like(&mut self, id: &str) -> bool {
        if !is_id(id) { return false; }
        let on = !self.is_liked(id);
        self.liked.retain(|x| x != id);
        if on { self.liked.insert(0, id.to_string()); self.liked.truncate(MAX_TRACKS); }
        self.reindex();
        self.save();
        on
    }

    pub fn get(&self, id: &str) -> Option<&Playlist> { self.playlists.iter().find(|p| p.id == id) }

    pub fn create(&mut self, name: &str, tracks: &[String]) -> Option<String> {
        if self.playlists.len() >= MAX_LISTS { return None; }
        let name = clean_name(name);
        if name.is_empty() { return None; }
        let t = now_ms();
        let id = super::library::hash(&format!("pl|{t}|{}|{name}", rand::random::<u64>()));
        let mut tr = tracks.to_vec();
        clean_ids(&mut tr, false);
        self.playlists.insert(0, Playlist { id: id.clone(), name, tracks: tr, created: t, changed: t });
        self.save();
        Some(id)
    }
    pub fn rename(&mut self, id: &str, name: &str) -> bool {
        let name = clean_name(name);
        let Some(p) = self.playlists.iter_mut().find(|p| p.id == id) else { return false };
        if name.is_empty() { return false; }
        p.name = name;
        p.changed = now_ms();
        self.save();
        true
    }
    pub fn delete(&mut self, id: &str) -> bool {
        let n = self.playlists.len();
        self.playlists.retain(|p| p.id != id);
        let done = self.playlists.len() != n;
        if done { self.save(); }
        done
    }
    pub fn add(&mut self, id: &str, tracks: &[String]) -> usize {
        let Some(p) = self.playlists.iter_mut().find(|p| p.id == id) else { return 0 };
        let have: HashSet<String> = p.tracks.iter().cloned().collect();
        let mut added = 0;
        let mut seen = HashSet::new();
        for t in tracks {
            if p.tracks.len() >= MAX_TRACKS { break; }
            if is_id(t) && !have.contains(t) && seen.insert(t.clone()) { p.tracks.push(t.clone()); added += 1; }
        }
        if added > 0 { p.changed = now_ms(); self.save(); }
        added
    }
    pub fn remove(&mut self, id: &str, i: usize, track: &str) -> bool {
        let Some(p) = self.playlists.iter_mut().find(|p| p.id == id) else { return false };
        if p.tracks.get(i).map(String::as_str) != Some(track) { return false; }
        p.tracks.remove(i);
        p.changed = now_ms();
        self.save();
        true
    }
    pub fn move_track(&mut self, id: &str, from: usize, to: usize) -> bool {
        let Some(p) = self.playlists.iter_mut().find(|p| p.id == id) else { return false };
        if from >= p.tracks.len() || to >= p.tracks.len() || from == to { return false; }
        let t = p.tracks.remove(from);
        p.tracks.insert(to, t);
        p.changed = now_ms();
        self.save();
        true
    }
    pub fn tracks_of(&self, id: &str, lib: &View) -> Vec<String> {
        let list = if id == LIKED { &self.liked } else { match self.get(id) { Some(p) => &p.tracks, None => return vec![] } };
        list.iter().filter(|t| lib.by_id.contains_key(*t)).cloned().collect()
    }
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1 && !matches!(*w, "and" | "the" | "de" | "y" | "la" | "el")).map(String::from).collect()
}

pub fn suggest(lib: &View, lists: &Lists, recent: &[String], skip: &HashSet<String>, played: impl Fn(&str) -> Option<f64>, n: usize) -> Vec<String> {
    let seeds: Vec<usize> = recent.iter().take(4).filter_map(|id| lib.by_id.get(id).copied()).collect();
    let Some(&main) = seeds.first() else { return vec![] };
    let mut genre_w: std::collections::HashMap<String, f32> = Default::default();
    let mut genre_exact: std::collections::HashMap<String, f32> = Default::default();
    let mut artists: std::collections::HashMap<String, f32> = Default::default();
    let mut years = (0.0f32, 0.0f32);
    for (k, &i) in seeds.iter().enumerate() {
        let t = &lib.tracks[i];
        let w = 1.0 / (k as f32 + 1.0);
        let g = t.genre.trim().to_lowercase();
        if !g.is_empty() { *genre_exact.entry(g.clone()).or_default() += w; }
        for word in words(&g) { *genre_w.entry(word).or_default() += w; }
        for a in &t.artist_ids { *artists.entry(a.clone()).or_default() += w; }
        if t.year > 0 { years.0 += t.year as f32 * w; years.1 += w; }
    }
    let year = if years.1 > 0.0 { Some(years.0 / years.1) } else { None };
    let m = &lib.tracks[main];
    let mut rng = rand::thread_rng();
    let mut scored: Vec<(f32, usize)> = Vec::new();
    for (i, t) in lib.tracks.iter().enumerate() {
        if seeds.contains(&i) || skip.contains(&t.id) { continue; }
        let mut sc = 0.0f32;
        let g = t.genre.trim().to_lowercase();
        if let Some(w) = genre_exact.get(&g) { sc += 5.0 * w; }
        let gw = words(&g);
        let shared: f32 = gw.iter().filter_map(|w| genre_w.get(w)).sum();
        sc += 2.5 * shared.min(2.0);
        let art: f32 = t.artist_ids.iter().filter_map(|a| artists.get(a)).sum();
        sc += 3.0 * art.min(1.5);
        if !m.album_artist.is_empty() && t.album_artist == m.album_artist { sc += 0.8; }
        if t.album_id == m.album_id { sc += 1.0; }
        if let (Some(y), true) = (year, t.year > 0) {
            let d = (t.year as f32 - y).abs();
            sc += if d <= 2.0 { 1.5 } else if d <= 6.0 { 0.9 } else if d <= 12.0 { 0.3 } else { 0.0 };
        }
        if !t.folder.is_empty() && t.folder == m.folder { sc += 0.4; }
        if lists.is_liked(&t.id) { sc += 1.0; }
        if let Some(ago) = played(&t.id) {
            sc -= if ago < 3600.0 { 4.0 } else if ago < 6.0 * 3600.0 { 2.0 } else if ago < 86400.0 { 0.8 } else { 0.0 };
        }
        sc += rng.gen::<f32>() * 1.2;
        scored.push((sc, i));
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<String> = Vec::with_capacity(n);
    let mut per: std::collections::HashMap<&str, usize> = Default::default();
    let mut rest: Vec<usize> = vec![];
    for &(_, i) in &scored {
        if out.len() >= n { break; }
        let t = &lib.tracks[i];
        let a = t.artist_ids.first().map(String::as_str).unwrap_or("");
        let last_two = out.len() >= 2 && out[out.len() - 2..].iter().all(|x| lib.by_id.get(x).and_then(|&j| lib.tracks[j].artist_ids.first()).map(String::as_str) == Some(a));
        if a.is_empty() || (per.get(a).copied().unwrap_or(0) < 3 && !last_two) {
            *per.entry(a).or_default() += 1;
            out.push(t.id.clone());
        } else {
            rest.push(i);
        }
    }
    for i in rest { if out.len() >= n { break; } out.push(lib.tracks[i].id.clone()); }
    out
}

pub fn write_m3u(file: &std::path::Path, songs: &[(f64, String, String)]) -> std::io::Result<()> {
    let mut out = String::from("#EXTM3U\n");
    for (secs, name, path) in songs {
        let name: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        out.push_str(&format!("#EXTINF:{},{name}\n{path}\n", secs.round() as i64));
    }
    std::fs::write(file, out)
}

/// Paths in an M3U/M3U8 file, made absolute and without `.`/`..` so they compare with library paths.
/// URLs are skipped; only files already in the library are ever played
pub fn read_m3u(file: &std::path::Path) -> Vec<PathBuf> {
    let Ok(m) = std::fs::metadata(file) else { return vec![] };
    if m.len() > 20_000_000 { return vec![]; }
    let Ok(raw) = std::fs::read(file) else { return vec![] };
    let text = String::from_utf8_lossy(&raw);
    let dir = file.parent().unwrap_or(std::path::Path::new(""));
    text.lines().map(|l| l.trim().trim_start_matches('\u{feff}')).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| {
        let p = if l.starts_with("file:") { url::Url::parse(l).ok()?.to_file_path().ok()? } else if l.contains("://") { return None } else { PathBuf::from(l) };
        let p = if p.is_absolute() { p } else { dir.join(p) };
        let mut out = PathBuf::new();
        for c in p.components() {
            match c { std::path::Component::ParentDir => { out.pop(); } std::path::Component::CurDir => {} c => out.push(c) }
        }
        Some(out)
    }).take(100_000).collect()
}

pub fn path_key(p: &str) -> String {
    if cfg!(windows) { p.replace('/', "\\").to_lowercase() } else { p.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guarda_y_limpia() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("playlists.json");
        let a = "0123456789abcdef0123".to_string();
        let b = "abcdef0123456789abcd".to_string();
        {
            let mut l = Lists::open(f.clone());
            assert!(l.toggle_like(&a));
            assert!(!l.toggle_like("no es un id"));
            let id = l.create("  Mi\nlista  ", &[a.clone(), b.clone(), "malo".into()]).unwrap();
            assert_eq!(l.get(&id).unwrap().name, "Mi lista");
            assert_eq!(l.get(&id).unwrap().tracks.len(), 2);
            assert_eq!(l.add(&id, &[a.clone(), b.clone()]), 0);
            assert!(l.move_track(&id, 0, 1));
            assert!(!l.remove(&id, 0, &a));
            assert!(l.remove(&id, 0, &b));
            assert!(!l.toggle_like(&a));
            assert!(!l.is_liked(&a));
        }
        let l = Lists::open(f.clone());
        assert!(l.liked.is_empty());
        assert_eq!(l.playlists.len(), 1);
        assert_eq!(l.playlists[0].tracks, vec![a.clone()]);
        std::fs::write(&f, b"{\"playlists\": [{\"id\": \"x\", \"name\": 5}]}").unwrap();
        let l = Lists::open(f);
        assert!(l.playlists.is_empty());
    }

    #[test]
    fn m3u_ida_y_vuelta() {
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("Canción 1.flac");
        std::fs::write(&song, b"x").unwrap();
        let f = dir.path().join("lista.m3u8");
        write_m3u(&f, &[(61.4, "Artista - Canción\n1".into(), song.to_string_lossy().into_owned())]).unwrap();
        let txt = std::fs::read_to_string(&f).unwrap();
        assert!(txt.starts_with("#EXTM3U\n#EXTINF:61,Artista - Canción 1\n"));
        assert_eq!(read_m3u(&f), vec![song.clone()]);
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        let rel = sub.join("rel.m3u");
        let url = url::Url::from_file_path(&song).unwrap();
        std::fs::write(&rel, format!("\u{feff}#EXTM3U\r\n../Canción 1.flac\r\n{url}\r\nhttps://radio.example/stream\r\n\r\n# nota\r\n")).unwrap();
        let got = read_m3u(&rel);
        assert_eq!(got.len(), 2);
        assert_eq!(got, vec![song.clone(), song]);
        assert!(read_m3u(&dir.path().join("no.m3u")).is_empty());
    }

    #[test]
    fn automatica_elige_lo_parecido() {
        use crate::core::library::{Track, View};
        let mk = |n: usize, genre: &str, artist: &str, year: u32| Track { id: format!("{n:020x}"), title: format!("t{n}"), genre: genre.into(), artist_ids: vec![artist.into()], year, album_id: format!("al{artist}"), ..Default::default() };
        let mut tracks = vec![mk(1, "Indie Rock", "a", 2010)];
        for n in 2..8 { tracks.push(mk(n, "Rock", if n % 2 == 0 { "b" } else { "c" }, 2011)); }
        for n in 8..40 { tracks.push(mk(n, "Reggaeton", "d", 2022)); }
        let by_id = tracks.iter().enumerate().map(|(i, t)| (t.id.clone(), i)).collect();
        let lib = View { tracks, albums: vec![], artists: vec![], by_id };
        let dir = tempfile::tempdir().unwrap();
        let lists = Lists::open(dir.path().join("p.json"));
        let seed = format!("{:020x}", 1);
        let out = suggest(&lib, &lists, &[seed.clone()], &HashSet::new(), |_| None, 6);
        assert_eq!(out.len(), 6);
        assert!(!out.contains(&seed));
        let rock = out.iter().filter(|id| lib.tracks[lib.by_id[*id]].genre == "Rock").count();
        // The artist variety rule can push one rock song after a reggaeton one
        assert!(rock >= 4, "{rock}");
        let tired = format!("{:020x}", 2);
        let out2 = suggest(&lib, &lists, &[seed], &HashSet::new(), |id| (id == tired).then_some(60.0), 4);
        assert!(!out2.contains(&tired));
    }
}

use super::{asf, mkv};
use super::store::{read_json, write_json};
use lofty::file::{FileType, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::prelude::{Accessor, AudioFile, ItemKey};
use lofty::probe::Probe;
use lofty::config::ParseOptions;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::UNIX_EPOCH;
use unicode_normalization::UnicodeNormalization;

pub const AUDIO: &[&str] = &[
    "mp3", "mp2", "m4a", "m4b", "aac", "mp4", "alac", "flac", "wav", "wave", "w64", "aif", "aiff", "aifc", "ogg", "oga", "opus", "spx", "wma", "asf",
    "ape", "wv", "tta", "tak", "mpc", "dsf", "dff", "mka", "webm", "caf", "ac3", "eac3", "dts", "amr", "au",
];
const INDEX_VERSION: u32 = 5;

pub fn hash(s: &str) -> String {
    sha1_smol::Sha1::from(s).digest().to_string()[..20].to_string()
}
pub fn norm(s: &str) -> String {
    s.nfkc().collect::<String>().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}
fn clip(s: &str, n: usize) -> String {
    s.trim().chars().take(n).collect()
}
fn ext_of(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}
pub fn is_cover_name(n: &str) -> bool {
    let l = n.to_lowercase();
    let Some((stem, ext)) = l.rsplit_once('.') else { return false };
    matches!(ext, "jpg" | "jpeg" | "png" | "webp") && matches!(stem, "cover" | "folder" | "front" | "album" | "albumart" | "portada" | "caratula" | "carátula")
}
pub fn mtime_ms(m: &fs::Metadata) -> f64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs_f64() * 1000.0).map(|v| (v * 1000.0).round() / 1000.0).unwrap_or(0.0)
}
pub fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Track {
    pub path: String,
    pub size: u64,
    pub mtime: f64,
    pub title: String,
    pub artist: String,
    pub artists: Vec<String>,
    pub album_artist: String,
    pub album: String,
    pub year: u32,
    pub track: u32,
    pub disc: u32,
    pub genre: String,
    pub kind: String,
    pub duration: f64,
    pub codec: String,
    pub lossless: bool,
    pub rate: u32,
    pub bits: u32,
    pub bitrate: u32,
    pub channels: u32,
    pub folder: String,
    #[serde(skip)]
    pub id: String,
    #[serde(skip)]
    pub album_id: String,
    #[serde(skip)]
    pub artist_ids: Vec<String>,
}

fn base_track(file: &Path, size: u64, mtime: f64) -> Track {
    let ext = ext_of(file);
    Track {
        path: path_str(file),
        size,
        mtime,
        title: file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        codec: ext.to_uppercase(),
        folder: file.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        ..Default::default()
    }
}

fn year_from(s: &str) -> u32 {
    let y: u32 = s.trim().get(..4).and_then(|x| x.parse().ok()).unwrap_or(0);
    if y > 1000 && y < 3000 { y } else { 0 }
}
fn first_num(s: Option<&str>) -> u32 {
    s.and_then(|v| v.split('/').next()).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

pub fn read_track(file: &Path, size: u64, mtime: f64) -> Track {
    let mut t = base_track(file, size, mtime);
    let ext = ext_of(file);
    let other = match ext.as_str() {
        "wma" | "asf" => asf::read(file).map(|a| (a.title, a.artist, a.album_artist, a.album, a.year, a.track, a.genre, a.duration, a.codec.to_string(), a.lossless, a.rate, a.bits, a.bitrate / 1000, a.channels)),
        "mka" | "webm" => mkv::read(file).map(|a| (a.title, a.artist, a.album_artist, a.album, a.year, a.track, a.genre, a.duration, a.codec, a.lossless, a.rate, a.bits, 0, a.channels)),
        _ => None,
    };
    if matches!(ext.as_str(), "wma" | "asf" | "mka" | "webm") {
        if let Some((title, artist, album_artist, album, year, track, genre, duration, codec, lossless, rate, bits, bitrate, channels)) = other {
            if !title.is_empty() { t.title = clip(&title, 300); }
            t.artist = clip(&artist, 300);
            if !t.artist.is_empty() { t.artists = vec![clip(&artist, 200)]; }
            t.album_artist = clip(&album_artist, 300);
            t.album = clip(&album, 300);
            t.year = year_from(&year);
            t.track = first_num(Some(&track));
            t.genre = clip(&genre, 80);
            t.duration = (duration * 1000.0).round() / 1000.0;
            if !codec.is_empty() { t.codec = codec; }
            t.lossless = lossless;
            t.rate = rate;
            t.bits = bits;
            t.bitrate = bitrate;
            t.channels = channels;
        }
        return t;
    }
    let opts = ParseOptions::new().read_cover_art(false);
    let Ok(probe) = Probe::open(file).and_then(|p| p.guess_file_type().map_err(Into::into)) else { return t };
    let Ok(tagged) = probe.options(opts).read() else { return t };
    let p = tagged.properties();
    let ft = tagged.file_type();
    let secs = p.duration().as_secs_f64();
    t.duration = (secs * 1000.0).round() / 1000.0;
    t.rate = p.sample_rate().unwrap_or(0);
    t.bits = p.bit_depth().unwrap_or(0) as u32;
    t.bitrate = p.audio_bitrate().or(p.overall_bitrate()).unwrap_or(0);
    t.channels = p.channels().unwrap_or(0) as u32;
    let (codec, lossless): (&str, bool) = match ft {
        FileType::Flac => ("FLAC", true),
        FileType::Mpeg => (match ext.as_str() { "mp2" => "MP2", "mp1" => "MP1", _ => "MP3" }, false),
        FileType::Mp4 => if p.bit_depth().is_some() { ("ALAC", true) } else { ("AAC", false) },
        FileType::Aac => ("AAC", false),
        FileType::Aiff => ("PCM", true),
        FileType::Wav => ("PCM", true),
        FileType::Ape => ("Monkey's Audio", true),
        FileType::WavPack => ("WavPack", true),
        FileType::Mpc => ("Musepack", false),
        FileType::Opus => ("Opus", false),
        FileType::Vorbis => ("Vorbis", false),
        FileType::Speex => ("Speex", false),
        FileType::Dsf | FileType::Dff => ("DSD", true),
        _ => ("", false),
    };
    if !codec.is_empty() { t.codec = codec.into(); }
    t.lossless = lossless;
    if !lossless { t.bits = 0; }
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else { return t };
    if let Some(v) = tag.title() { if !v.trim().is_empty() { t.title = clip(&v, 300); } }
    let mut artists: Vec<String> = tag.get_strings(ItemKey::TrackArtists).map(|a| clip(a, 200)).filter(|a| !a.is_empty()).collect();
    if artists.is_empty() {
        artists = tag.get_strings(ItemKey::TrackArtist).map(|a| clip(a, 200)).filter(|a| !a.is_empty()).collect();
    }
    t.artist = tag.artist().map(|a| clip(&a, 300)).filter(|a| !a.is_empty()).unwrap_or_else(|| artists.join(", "));
    t.artists = artists;
    t.album_artist = tag.get_string(ItemKey::AlbumArtist).map(|a| clip(a, 300)).unwrap_or_default();
    t.album = tag.album().map(|a| clip(&a, 300)).unwrap_or_default();
    t.year = tag.date().map(|d| d.year as u32).filter(|y| *y > 1000 && *y < 3000)
        .or_else(|| tag.get_string(ItemKey::OriginalReleaseDate).map(year_from).filter(|y| *y > 0))
        .or_else(|| tag.get_string(ItemKey::Year).map(year_from).filter(|y| *y > 0))
        .unwrap_or(0);
    t.track = tag.track().unwrap_or(0);
    t.disc = tag.disk().unwrap_or(0);
    t.genre = tag.genre().map(|g| clip(&g, 80)).unwrap_or_default();
    t.kind = tag.get_string(ItemKey::MusicBrainzReleaseType).map(|k| clip(k, 40)).unwrap_or_default();
    t
}

pub fn embedded_cover(file: &Path) -> Option<Vec<u8>> {
    if matches!(ext_of(file).as_str(), "wma" | "asf" | "mka" | "webm") {
        return None;
    }
    let tagged = Probe::open(file).ok()?.guess_file_type().ok()?.options(ParseOptions::new()).read().ok()?;
    for tag in tagged.tags() {
        let pics = tag.pictures();
        if let Some(p) = pics.iter().find(|p| p.pic_type() == PictureType::CoverFront).or(pics.first()) {
            if !p.data().is_empty() {
                return Some(p.data().to_vec());
            }
        }
    }
    None
}

const COVER_VERSION: &str = "2";

pub fn make_cover(buf: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    use image::{imageops::FilterType, ImageFormat};
    let img = image::load_from_memory(buf).ok()?;
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 || w > 12000 || h > 12000 {
        return None;
    }
    let side = w.min(h);
    let sq = img.crop_imm((w - side) / 2, (h - side) / 2, side, side).to_rgb8();
    let big = if side > 1800 { image::imageops::resize(&sq, 1800, 1800, FilterType::Lanczos3) } else { sq.clone() };
    let small = image::imageops::resize(&sq, 160, 160, FilterType::Lanczos3);
    let enc = |im: &image::RgbImage, q: u8| -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let mut e = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q);
        e.encode_image(im).ok()?;
        let _ = ImageFormat::Jpeg;
        Some(out)
    };
    Some((enc(&big, 95)?, enc(&small, 92)?))
}

#[derive(Clone, Debug, Default)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: u32,
    pub kind: String,
    pub genre: String,
    pub tracks: Vec<usize>,
    pub cover: String,
    pub dir: PathBuf,
    pub added: f64,
}
#[derive(Clone, Debug, Serialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub albums: Vec<String>,
}

pub fn group(tracks: &mut [Track]) -> (Vec<Album>, Vec<Artist>) {
    let mut albums: Vec<Album> = Vec::new();
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for (i, t) in tracks.iter_mut().enumerate() {
        t.id = hash(&t.path);
        let dir = Path::new(&t.path).parent().map(Path::to_path_buf).unwrap_or_default();
        let who = if t.album_artist.is_empty() { t.artist.clone() } else { t.album_artist.clone() };
        let key = if t.album.is_empty() {
            format!("f|{}", path_str(&dir))
        } else {
            let lead = if !t.album_artist.is_empty() { t.album_artist.clone() } else { t.artists.first().cloned().unwrap_or_else(|| t.artist.clone()) };
            format!("a|{}|{}", norm(&t.album), norm(&lead))
        };
        t.album_id = hash(&key);
        let k = *by_id.entry(t.album_id.clone()).or_insert_with(|| {
            albums.push(Album {
                id: t.album_id.clone(),
                title: if t.album.is_empty() { t.folder.clone() } else { t.album.clone() },
                artist: who.clone(),
                dir: dir.clone(),
                ..Default::default()
            });
            albums.len() - 1
        });
        let a = &mut albums[k];
        a.tracks.push(i);
        if a.artist.is_empty() && !who.is_empty() { a.artist = who; }
        if a.year == 0 { a.year = t.year; }
        if a.kind.is_empty() { a.kind = t.kind.clone(); }
        if a.genre.is_empty() { a.genre = t.genre.clone(); }
        if t.mtime > a.added { a.added = t.mtime; }
    }
    for a in albums.iter_mut() {
        a.tracks.sort_by(|&x, &y| {
            let (x, y) = (&tracks[x], &tracks[y]);
            x.disc.cmp(&y.disc).then(x.track.cmp(&y.track)).then_with(|| x.path.cmp(&y.path))
        });
        let names: HashSet<String> = a.tracks.iter().map(|&i| norm(if tracks[i].album_artist.is_empty() { &tracks[i].artist } else { &tracks[i].album_artist })).collect();
        if names.len() > 1 && !a.tracks.iter().any(|&i| !tracks[i].album_artist.is_empty()) {
            a.artist.clear();
        }
    }
    let mut artists: Vec<Artist> = Vec::new();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    let mut add = |name: &str, album: &str, artists: &mut Vec<Artist>| {
        let k = norm(name);
        if k.is_empty() { return; }
        let i = *by_name.entry(k.clone()).or_insert_with(|| {
            artists.push(Artist { id: hash(&format!("r|{k}")), name: name.to_string(), albums: vec![] });
            artists.len() - 1
        });
        if !artists[i].albums.iter().any(|x| x == album) {
            artists[i].albums.push(album.to_string());
        }
    };
    for a in &albums {
        if !a.artist.is_empty() { add(&a.artist, &a.id, &mut artists); }
        for &i in &a.tracks {
            let t = &tracks[i];
            if t.artists.is_empty() { add(&t.artist, &a.id, &mut artists); } else { for n in &t.artists { add(n, &a.id, &mut artists); } }
        }
    }
    let index: HashMap<String, String> = artists.iter().map(|r| (norm(&r.name), r.id.clone())).collect();
    for t in tracks.iter_mut() {
        let names: Vec<&String> = if t.artists.is_empty() { vec![&t.artist] } else { t.artists.iter().collect() };
        t.artist_ids = names.iter().filter_map(|n| index.get(&norm(n)).cloned()).collect();
    }
    (albums, artists)
}

#[derive(Default, Clone)]
pub struct View {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub by_id: HashMap<String, usize>,
}

#[derive(Serialize, Deserialize, Default)]
struct Index {
    v: u32,
    tracks: Vec<Track>,
    covers: HashMap<String, String>,
}

pub struct Library {
    index_file: PathBuf,
    pub cover_dir: PathBuf,
    view: RwLock<Arc<View>>,
    outside: Mutex<HashMap<String, Track>>,
    scanning: AtomicBool,
    again: AtomicBool,
    dirty: Mutex<bool>,
}

pub fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let it = walkdir::WalkDir::new(dir).follow_links(false).max_depth(24).into_iter().filter_entry(|e| {
        let n = e.file_name().to_string_lossy();
        e.depth() == 0 || !(n.starts_with('.') || (n.starts_with('$') && e.file_type().is_dir()))
    });
    for e in it.flatten() {
        if out.len() > 300_000 { break; }
        if e.file_type().is_file() && e.path().to_str().is_some() && AUDIO.contains(&ext_of(e.path()).as_str()) {
            out.push(e.into_path());
        }
    }
}

impl Library {
    pub fn open(data_dir: &Path) -> Arc<Self> {
        let cover_dir = data_dir.join("covers");
        let _ = fs::create_dir_all(&cover_dir);
        let index_file = data_dir.join("library.json");
        let lib = Arc::new(Self { index_file, cover_dir, view: RwLock::new(Arc::new(View::default())), outside: Mutex::new(HashMap::new()), scanning: AtomicBool::new(false), again: AtomicBool::new(false), dirty: Mutex::new(false) });
        if let Some(saved) = read_json::<Index>(&lib.index_file) {
            if saved.v == INDEX_VERSION {
                lib.rebuild(saved.tracks.into_iter().filter(|t| !t.path.is_empty()).collect(), &saved.covers);
            }
        }
        lib
    }

    fn rebuild(&self, mut tracks: Vec<Track>, covers: &HashMap<String, String>) {
        let (mut albums, artists) = group(&mut tracks);
        for a in albums.iter_mut() {
            a.cover = covers.get(&a.id).cloned().unwrap_or_default();
        }
        let by_id = tracks.iter().enumerate().map(|(i, t)| (t.id.clone(), i)).collect();
        *self.view.write().unwrap() = Arc::new(View { tracks, albums, artists, by_id });
    }

    pub fn path_of(&self, id: &str) -> Option<String> {
        let v = self.view.read().unwrap();
        v.by_id.get(id).map(|&i| v.tracks[i].path.clone()).or_else(|| self.outside.lock().unwrap().get(id).map(|t| t.path.clone()))
    }
    pub fn track(&self, id: &str) -> Option<Track> {
        let v = self.view.read().unwrap();
        v.by_id.get(id).map(|&i| v.tracks[i].clone()).or_else(|| self.outside.lock().unwrap().get(id).cloned())
    }
    pub fn open_outside(&self, path: &Path) -> Option<Track> {
        let m = fs::metadata(path).ok()?;
        if !m.is_file() || !AUDIO.contains(&ext_of(path).as_str()) { return None; }
        let mut t = read_track(path, m.len(), mtime_ms(&m));
        t.id = hash(&t.path);
        let mut o = self.outside.lock().unwrap();
        if o.len() > 1000 { o.clear(); }
        o.insert(t.id.clone(), t.clone());
        Some(t)
    }
    pub fn cover_of_track(&self, id: &str) -> Option<String> {
        let v = self.view.read().unwrap();
        let t = &v.tracks[*v.by_id.get(id)?];
        v.albums.iter().find(|a| a.id == t.album_id).map(|a| a.cover.clone()).filter(|c| !c.is_empty())
    }
    pub fn learn_duration(&self, id: &str, d: f64) {
        if !(d.is_finite() && d > 0.0) { return; }
        let needed = { let v = self.view.read().unwrap(); v.by_id.get(id).is_some_and(|&i| v.tracks[i].duration == 0.0) };
        if !needed { return; }
        let mut g = self.view.write().unwrap();
        let v = Arc::make_mut(&mut g);
        if let Some(&i) = v.by_id.get(id) {
            if v.tracks[i].duration == 0.0 {
                v.tracks[i].duration = (d * 1000.0).round() / 1000.0;
                *self.dirty.lock().unwrap() = true;
            }
        }
    }
    pub fn view(&self) -> Arc<View> {
        self.view.read().unwrap().clone()
    }
    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::SeqCst)
    }

    pub fn snapshot(&self) -> Value {
        let v = self.view.read().unwrap();
        let tracks: Vec<Value> = v.tracks.iter().map(|t| json!({
            "id": t.id, "title": t.title, "artist": t.artist, "artistIds": t.artist_ids, "album": t.album, "albumId": t.album_id,
            "year": t.year, "track": t.track, "disc": t.disc, "duration": t.duration, "codec": t.codec, "lossless": t.lossless,
            "rate": t.rate, "bits": t.bits, "bitrate": t.bitrate, "genre": t.genre, "added": t.mtime
        })).collect();
        let albums: Vec<Value> = v.albums.iter().map(|a| json!({
            "id": a.id, "title": a.title, "artist": a.artist, "year": a.year, "kind": a.kind, "genre": a.genre,
            "cover": a.cover, "added": a.added, "tracks": a.tracks.iter().map(|&i| &v.tracks[i].id).collect::<Vec<_>>()
        })).collect();
        json!({ "tracks": tracks, "albums": albums, "artists": v.artists })
    }

    fn save_index(&self) {
        let v = self.view.read().unwrap();
        let covers: HashMap<String, String> = v.albums.iter().filter(|a| !a.cover.is_empty()).map(|a| (a.id.clone(), a.cover.clone())).collect();
        let _ = write_json(&self.index_file, &Index { v: INDEX_VERSION, tracks: v.tracks.clone(), covers });
    }
    pub fn flush(&self) {
        let d = std::mem::take(&mut *self.dirty.lock().unwrap());
        if d { self.save_index(); }
    }

    fn cover_for(&self, dir: &Path, files: &[(String, f64)]) -> String {
        let mut found: Option<(Vec<u8>, String)> = None;
        if let Ok(rd) = fs::read_dir(dir) {
            let mut names: Vec<_> = rd.flatten().filter(|e| is_cover_name(&e.file_name().to_string_lossy())).collect();
            names.sort_by_key(|e| e.file_name());
            if let Some(e) = names.first() {
                if let Ok(m) = e.metadata() {
                    if m.len() < 30_000_000 {
                        if let Ok(b) = fs::read(e.path()) {
                            found = Some((b, format!("{}|{}", path_str(&e.path()), mtime_ms(&m))));
                        }
                    }
                }
            }
        }
        if found.is_none() {
            for (p, mt) in files.iter().take(3) {
                if let Some(b) = embedded_cover(Path::new(p)) {
                    found = Some((b, format!("{p}|{mt}")));
                    break;
                }
            }
        }
        let Some((buf, stamp)) = found else { return String::new() };
        let name = hash(&format!("{COVER_VERSION}|{stamp}"));
        let big = self.cover_dir.join(format!("{name}.jpg"));
        if big.exists() { return name; }
        let Some((b, s)) = make_cover(&buf) else { return String::new() };
        if fs::write(self.cover_dir.join(format!("{name}_s.jpg")), s).is_err() || fs::write(&big, b).is_err() {
            return String::new();
        }
        name
    }

    fn prune_covers(&self) {
        let used: HashSet<String> = self.view.read().unwrap().albums.iter().filter(|a| !a.cover.is_empty()).map(|a| a.cover.clone()).collect();
        let Ok(rd) = fs::read_dir(&self.cover_dir) else { return };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let Some(stem) = n.strip_suffix(".jpg") else { continue };
            let base = stem.strip_suffix("_s").unwrap_or(stem);
            if base.len() == 20 && base.bytes().all(|b| b.is_ascii_hexdigit()) && !used.contains(base) {
                let _ = fs::remove_file(e.path());
            }
        }
    }

    pub fn scan(self: &Arc<Self>, folders: Vec<String>, progress: impl Fn(usize, usize, bool) + Send + Sync, changed: impl Fn()) {
        if self.scanning.swap(true, Ordering::SeqCst) {
            self.again.store(true, Ordering::SeqCst);
            return;
        }
        loop {
            self.again.store(false, Ordering::SeqCst);
            self.scan_once(&folders, &progress, &changed);
            if !self.again.load(Ordering::SeqCst) { break; }
        }
        self.scanning.store(false, Ordering::SeqCst);
    }

    fn scan_once(&self, folders: &[String], progress: &(impl Fn(usize, usize, bool) + Send + Sync), changed: &impl Fn()) {
        let mut files = Vec::new();
        for f in folders {
            walk(Path::new(f), &mut files);
        }
        let (old, old_covers): (HashMap<String, Track>, HashMap<String, String>) = {
            let v = self.view.read().unwrap();
            (v.tracks.iter().map(|t| (t.path.clone(), t.clone())).collect(), v.albums.iter().map(|a| (a.id.clone(), a.cover.clone())).collect())
        };
        let stats: Vec<(PathBuf, u64, f64, Option<Track>)> = files.par_iter().filter_map(|f| {
            let m = fs::metadata(f).ok()?;
            let (size, mt) = (m.len(), mtime_ms(&m));
            let keep = old.get(&path_str(f)).filter(|t| t.size == size && t.mtime == mt).cloned();
            Some((f.clone(), size, mt, keep))
        }).collect();
        let total = stats.iter().filter(|s| s.3.is_none()).count();
        progress(0, total, false);
        let done = AtomicUsize::new(0);
        let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let fresh: HashSet<String> = stats.iter().filter(|s| s.3.is_none()).map(|s| path_str(&s.0)).collect();
        let tracks: Vec<Track> = pool.install(|| {
            stats.into_par_iter().map(|(f, size, mt, keep)| match keep {
                Some(t) => t,
                None => {
                    let t = read_track(&f, size, mt);
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if n % 25 == 0 { progress(n, total, false); }
                    t
                }
            }).collect()
        });
        let changed_any = total > 0 || tracks.len() != old.len();
        self.rebuild(tracks, &old_covers);
        let need: Vec<(String, PathBuf, Vec<(String, f64)>)> = {
            let v = self.view.read().unwrap();
            v.albums.iter().filter(|a| {
                a.cover.is_empty() || !self.cover_dir.join(format!("{}.jpg", a.cover)).exists() || a.tracks.iter().any(|&i| fresh.contains(&v.tracks[i].path))
            }).map(|a| (a.id.clone(), a.dir.clone(), a.tracks.iter().map(|&i| (v.tracks[i].path.clone(), v.tracks[i].mtime)).collect())).collect()
        };
        let pool3 = rayon::ThreadPoolBuilder::new().num_threads(3).build().unwrap();
        let got: Vec<(String, String)> = pool3.install(|| need.par_iter().map(|(id, dir, files)| (id.clone(), self.cover_for(dir, files))).collect());
        let mut covers_changed = false;
        {
            let mut g = self.view.write().unwrap();
            let v = Arc::make_mut(&mut g);
            let map: HashMap<String, String> = got.into_iter().collect();
            for a in v.albums.iter_mut() {
                if let Some(c) = map.get(&a.id) {
                    if *c != a.cover { covers_changed = true; }
                    a.cover = c.clone();
                }
            }
        }
        progress(total, total, true);
        self.prune_covers();
        if changed_any || covers_changed || !need.is_empty() {
            self.save_index();
            *self.dirty.lock().unwrap() = false;
            changed();
        }
    }
}

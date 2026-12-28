use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Default, Debug)]
pub struct Info {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub year: String,
    pub track: String,
    pub genre: String,
    pub duration: f64,
    pub codec: String,
    pub lossless: bool,
    pub rate: u32,
    pub bits: u32,
    pub channels: u32,
}

const SEGMENT: u32 = 0x1853_8067;
const INFO: u32 = 0x1549_A966;
const TRACKS: u32 = 0x1654_AE6B;
const TAGS: u32 = 0x1254_C367;
const SEEKHEAD: u32 = 0x114D_9B74;
const UNKNOWN: u64 = u64::MAX;

fn vint(r: &mut impl Read, keep_marker: bool) -> Option<(u64, usize)> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b).ok()?;
    let len = b[0].leading_zeros() as usize + 1;
    if len > 8 { return None; }
    let mut v = if keep_marker { b[0] as u64 } else { (b[0] as u64) & ((1u64 << (8 - len)) - 1) };
    let mut all_ones = v == (1u64 << (8 - len)) - 1;
    for _ in 1..len {
        r.read_exact(&mut b).ok()?;
        v = (v << 8) | b[0] as u64;
        all_ones &= b[0] == 0xFF;
    }
    if !keep_marker && all_ones { return Some((UNKNOWN, len)); }
    Some((v, len))
}

fn children(mut b: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = vec![];
    while !b.is_empty() {
        let mut c = std::io::Cursor::new(b);
        let Some((id, _)) = vint(&mut c, true) else { break };
        let Some((size, _)) = vint(&mut c, false) else { break };
        let start = c.position() as usize;
        if size == UNKNOWN || start + size as usize > b.len() { break; }
        let end = start + size as usize;
        out.push((id as u32, &b[start..end]));
        b = &b[end..];
    }
    out
}
fn uint(b: &[u8]) -> u64 {
    b.iter().take(8).fold(0, |a, x| (a << 8) | *x as u64)
}
fn float(b: &[u8]) -> f64 {
    match b.len() {
        4 => f32::from_be_bytes(b.try_into().unwrap()) as f64,
        8 => f64::from_be_bytes(b.try_into().unwrap()),
        _ => 0.0,
    }
}
fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_end_matches('\0').trim().to_string()
}

pub fn read(path: &Path) -> Option<Info> {
    let mut f = File::open(path).ok()?;
    let total = f.metadata().ok()?.len();
    let (id, _) = vint(&mut f, true)?;
    if id != 0x1A45_DFA3 { return None; }
    let (size, _) = vint(&mut f, false)?;
    f.seek(SeekFrom::Current(size as i64)).ok()?;
    let (id, _) = vint(&mut f, true)?;
    if id as u32 != SEGMENT { return None; }
    let (seg_size, _) = vint(&mut f, false)?;
    let seg_start = f.stream_position().ok()?;
    let seg_end = if seg_size == UNKNOWN { total } else { (seg_start + seg_size).min(total) };
    let mut info = Info::default();
    let mut scale = 1_000_000u64;
    let mut raw_duration = 0.0;
    let mut pending: Vec<u64> = vec![];
    let mut seen_tags = false;
    let mut pos = seg_start;
    let mut steps = 0;
    loop {
        steps += 1;
        if pos >= seg_end || steps > 4000 {
            match pending.pop() { Some(p) if !seen_tags => pos = p, _ => break }
        }
        f.seek(SeekFrom::Start(pos)).ok()?;
        let Some((id, _)) = vint(&mut f, true) else { break };
        let Some((size, _)) = vint(&mut f, false) else { break };
        let body = f.stream_position().ok()?;
        if size == UNKNOWN { if let Some(p) = pending.pop().filter(|_| !seen_tags) { pos = p; continue; } break; }
        let id = id as u32;
        if matches!(id, INFO | TRACKS | TAGS | SEEKHEAD) && size < 4_000_000 {
            let mut b = vec![0u8; size as usize];
            f.read_exact(&mut b).ok()?;
            match id {
                INFO => for (k, v) in children(&b) {
                    match k { 0x2A_D7B1 => scale = uint(v).max(1), 0x4489 => raw_duration = float(v), 0x7BA9 if info.title.is_empty() => info.title = text(v), _ => {} }
                },
                TRACKS => for (k, t) in children(&b) {
                    if k != 0xAE { continue; }
                    let kids = children(t);
                    if kids.iter().any(|(k, v)| *k == 0x83 && uint(v) != 2) { continue; }
                    for (k, v) in kids {
                        match k {
                            0x86 => info.codec = text(v),
                            0xE1 => for (a, x) in children(v) {
                                match a { 0xB5 => info.rate = float(x) as u32, 0x9F => info.channels = uint(x) as u32, 0x6264 => info.bits = uint(x) as u32, _ => {} }
                            },
                            _ => {}
                        }
                    }
                    break;
                },
                TAGS => {
                    seen_tags = true;
                    for (k, tag) in children(&b) {
                        if k != 0x7373 { continue; }
                        let mut level = 50u64;
                        let kids = children(tag);
                        for (k, v) in &kids {
                            if *k == 0x63C0 {
                                level = children(v).iter().find(|(k, _)| *k == 0x68CA).map(|(_, x)| uint(x)).unwrap_or(50);
                                if children(v).iter().any(|(k, _)| *k == 0x63C5) { level = 30; }
                            }
                        }
                        for (k, st) in kids {
                            if k != 0x67C8 { continue; }
                            let s = children(st);
                            let name = s.iter().find(|(k, _)| *k == 0x45A3).map(|(_, v)| text(v).to_uppercase()).unwrap_or_default();
                            let val = s.iter().find(|(k, _)| *k == 0x4487).map(|(_, v)| text(v)).unwrap_or_default();
                            match (name.as_str(), level >= 50) {
                                ("TITLE", false) => info.title = val,
                                ("TITLE", true) if info.album.is_empty() => info.album = val,
                                ("ALBUM", _) => info.album = val,
                                ("ARTIST", false) => info.artist = val,
                                ("ARTIST", true) => { if info.artist.is_empty() { info.artist = val.clone(); } info.album_artist = val; }
                                ("ALBUM_ARTIST" | "ALBUMARTIST", _) => info.album_artist = val,
                                ("PART_NUMBER" | "TRACK", _) => info.track = val,
                                ("DATE_RELEASED" | "DATE" | "DATE_RECORDED", _) => info.year = val,
                                ("GENRE", _) => info.genre = val,
                                _ => {}
                            }
                        }
                    }
                }
                _ => for (k, s) in children(&b) {
                    if k != 0x4DBB { continue; }
                    let s = children(s);
                    let id = s.iter().find(|(k, _)| *k == 0x53AB).map(|(_, v)| uint(v) as u32);
                    let at = s.iter().find(|(k, _)| *k == 0x53AC).map(|(_, v)| uint(v));
                    if let (Some(TAGS), Some(at)) = (id, at) { pending.push(seg_start + at); }
                },
            }
        }
        pos = body + size;
    }
    info.duration = raw_duration * scale as f64 / 1e9;
    let (name, lossless) = match info.codec.as_str() {
        "A_FLAC" => ("FLAC", true),
        "A_ALAC" => ("ALAC", true),
        "A_WAVPACK4" => ("WavPack", true),
        "A_TTA1" => ("TTA", true),
        c if c.starts_with("A_PCM") => ("PCM", true),
        "A_OPUS" => ("Opus", false),
        "A_VORBIS" => ("Vorbis", false),
        c if c.starts_with("A_AAC") => ("AAC", false),
        "A_MPEG/L3" => ("MP3", false),
        "A_AC3" | "A_EAC3" => ("AC3", false),
        "A_DTS" => ("DTS", false),
        _ => ("", false),
    };
    info.codec = name.to_string();
    info.lossless = lossless;
    if !lossless { info.bits = 0; }
    Some(info)
}

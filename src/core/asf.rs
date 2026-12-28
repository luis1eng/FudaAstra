use std::fs::File;
use std::io::Read;
use std::path::Path;

const HEADER: [u8; 16] = [0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C];
const FILE_PROPS: [u8; 16] = [0xA1, 0xDC, 0xAB, 0x8C, 0x47, 0xA9, 0xCF, 0x11, 0x8E, 0xE4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65];
const CONTENT: [u8; 16] = [0x33, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C];
const EXT_CONTENT: [u8; 16] = [0x40, 0xA4, 0xD0, 0xD2, 0x07, 0xE3, 0xD2, 0x11, 0x97, 0xF0, 0x00, 0xA0, 0xC9, 0x5E, 0xA8, 0x50];
const STREAM: [u8; 16] = [0x91, 0x07, 0xDC, 0xB7, 0xB7, 0xA9, 0xCF, 0x11, 0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65];
const AUDIO: [u8; 16] = [0x40, 0x9E, 0x69, 0xF8, 0x4D, 0x5B, 0xCF, 0x11, 0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B];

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
    pub codec: &'static str,
    pub lossless: bool,
    pub rate: u32,
    pub bits: u32,
    pub bitrate: u32,
    pub channels: u32,
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}
fn u64_at(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}
fn utf16(b: &[u8]) -> String {
    let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&v).trim_end_matches('\0').trim().to_string()
}

pub fn read(path: &Path) -> Option<Info> {
    let mut f = File::open(path).ok()?;
    let mut head = [0u8; 30];
    f.read_exact(&mut head).ok()?;
    if head[..16] != HEADER {
        return None;
    }
    let size = u64_at(&head, 16)? as usize;
    if !(30..=16_000_000).contains(&size) {
        return None;
    }
    let mut body = vec![0u8; size - 30];
    f.read_exact(&mut body).ok()?;
    parse(&body)
}

pub fn parse(b: &[u8]) -> Option<Info> {
    let mut out = Info { codec: "WMA", ..Default::default() };
    let mut i = 0;
    let mut preroll = 0.0;
    while i + 24 <= b.len() {
        let guid = &b[i..i + 16];
        let len = u64_at(b, i + 16)? as usize;
        if len < 24 || i + len > b.len() {
            break;
        }
        let o = &b[i + 24..i + len];
        if guid == FILE_PROPS {
            let play = u64_at(o, 40).unwrap_or(0) as f64 / 1e7;
            preroll = u64_at(o, 56).unwrap_or(0) as f64 / 1000.0;
            out.duration = (play - preroll).max(0.0);
            out.bitrate = u32_at(o, 76).unwrap_or(0);
        } else if guid == CONTENT {
            let lens: Vec<usize> = (0..5).map(|k| u16_at(o, k * 2).unwrap_or(0) as usize).collect();
            let mut p = 10;
            let mut vals = Vec::new();
            for l in lens {
                vals.push(o.get(p..p + l).map(utf16).unwrap_or_default());
                p += l;
            }
            out.title = vals[0].clone();
            out.artist = vals[1].clone();
        } else if guid == EXT_CONTENT {
            let n = u16_at(o, 0).unwrap_or(0) as usize;
            let mut p = 2;
            for _ in 0..n.min(512) {
                let nl = u16_at(o, p)? as usize;
                let name = utf16(o.get(p + 2..p + 2 + nl)?);
                p += 2 + nl;
                let kind = u16_at(o, p)?;
                let vl = u16_at(o, p + 2)? as usize;
                let raw = o.get(p + 4..p + 4 + vl)?;
                p += 4 + vl;
                let val = match kind {
                    0 => utf16(raw),
                    3 => u32_at(raw, 0).map(|v| v.to_string()).unwrap_or_default(),
                    4 => u64_at(raw, 0).map(|v| v.to_string()).unwrap_or_default(),
                    5 => u16_at(raw, 0).map(|v| v.to_string()).unwrap_or_default(),
                    _ => String::new(),
                };
                match name.as_str() {
                    "WM/AlbumTitle" => out.album = val,
                    "WM/AlbumArtist" => out.album_artist = val,
                    "WM/Year" => out.year = val,
                    "WM/Genre" => out.genre = val,
                    "WM/TrackNumber" => out.track = val,
                    "WM/Track" if out.track.is_empty() => out.track = val.parse::<u32>().map(|v| (v + 1).to_string()).unwrap_or_default(),
                    "Author" if out.artist.is_empty() => out.artist = val,
                    "Title" if out.title.is_empty() => out.title = val,
                    _ => {}
                }
            }
        } else if guid == STREAM && o.get(..16) == Some(&AUDIO[..]) {
            let w = 54;
            let tag = u16_at(o, w).unwrap_or(0);
            out.channels = u16_at(o, w + 2).unwrap_or(0) as u32;
            out.rate = u32_at(o, w + 4).unwrap_or(0);
            out.bits = u16_at(o, w + 14).unwrap_or(0) as u32;
            (out.codec, out.lossless) = match tag {
                0x0163 => ("WMA Lossless", true),
                0x0162 => ("WMA Pro", false),
                _ => ("WMA", false),
            };
            if !out.lossless { out.bits = 0; }
        }
        i += len;
    }
    let _ = preroll;
    Some(out)
}

use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Debug)]
pub struct Word {
    pub t: f64,
    pub d: f64,
    pub s: String,
}
#[derive(Clone, Debug)]
pub struct Line {
    pub t: f64,
    pub txt: String,
    pub gap: f64,
    pub w: Vec<Word>,
}

#[derive(Clone, Debug)]
pub enum Lyr {
    Note(&'static str),
    Synced { lines: Vec<Line>, words: bool, src: &'static str },
    Plain { text: Vec<String>, src: &'static str },
}

static STAMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(\d{1,3}):(\d{1,2}(?:[.:]\d{1,3})?)\]").unwrap());
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[[^\]]*\]").unwrap());
static WORDTAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<\d+:[\d.]+>").unwrap());
static OFFSET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\[offset:\s*([+-]?\d+)").unwrap());
static ENH_TEST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<\d+:\d{1,2}(?:\.\d{1,3})?>").unwrap());
static ENH_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\[(\d{1,3}):(\d{1,2}(?:\.\d{1,3})?)\](.*)$").unwrap());
static ENH_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<(\d+):(\d{1,2}(?:\.\d{1,3})?)>([^<]*)").unwrap());
static PARTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\S+\s*").unwrap());
static NONWORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]+").unwrap());

pub fn parse_lrc(src: &str) -> Vec<(f64, String)> {
    let shift = OFFSET.captures(src).and_then(|c| c[1].parse::<f64>().ok()).unwrap_or(0.0);
    let mut out = vec![];
    for raw in src.lines() {
        let stamps: Vec<_> = STAMP.captures_iter(raw).collect();
        if stamps.is_empty() { continue; }
        let txt = WORDTAG.replace_all(&TAG.replace_all(raw, ""), "").trim().to_string();
        for s in stamps {
            let m: f64 = s[1].parse().unwrap_or(0.0);
            let sec: f64 = s[2].replace(':', ".").parse().unwrap_or(0.0);
            out.push((m * 60.0 + sec - shift / 1000.0, txt.clone()));
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn enhanced(src: &str) -> Option<Vec<(f64, f64, Vec<(f64, String)>)>> {
    if !ENH_TEST.is_match(src) { return None; }
    let mut out = vec![];
    for raw in src.lines() {
        let Some(m) = ENH_LINE.captures(raw) else { continue };
        let t = m[1].parse::<f64>().unwrap_or(0.0) * 60000.0 + m[2].parse::<f64>().unwrap_or(0.0) * 1000.0;
        let w: Vec<(f64, String)> = ENH_WORD.captures_iter(&m[3]).map(|x| (x[1].parse::<f64>().unwrap_or(0.0) * 60000.0 + x[2].parse::<f64>().unwrap_or(0.0) * 1000.0, x[3].to_string())).filter(|x| !x.1.trim().is_empty()).collect();
        if !w.is_empty() { out.push((t, 0.0, w)); }
    }
    if out.is_empty() { None } else { Some(out) }
}

fn bare(s: &str) -> String {
    NONWORD.replace_all(&s.nfkd().collect::<String>().to_lowercase(), "").into_owned()
}

fn from_words(words: Vec<(f64, f64, Vec<(f64, String)>)>, plain: &[(f64, String)]) -> Option<Vec<(f64, String, Vec<Word>)>> {
    if words.is_empty() { return None; }
    let mut list = words;
    list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<(f64, String, Vec<Word>)> = vec![];
    for (i, (t, e, w)) in list.iter().enumerate() {
        let end = if *e > 0.0 { *e } else { w.last().map(|x| x.0).unwrap_or(*t) + 500.0 };
        let next = list.get(i + 1).map(|x| x.0);
        let ws: Vec<Word> = w.iter().enumerate().map(|(j, (at, s))| {
            let to = w.get(j + 1).map(|x| x.0).unwrap_or(end);
            Word { t: at / 1000.0, d: ((to - at) / 1000.0).clamp(0.09, 4.0), s: s.clone() }
        }).collect();
        let txt = ws.iter().map(|x| x.s.as_str()).collect::<String>().trim().to_string();
        out.push((t / 1000.0, txt, ws));
        if let Some(n) = next {
            if n - end >= 4000.0 { out.push((end / 1000.0, String::new(), vec![])); }
        }
    }
    let size = |it: &mut dyn Iterator<Item = &String>| it.map(|s| bare(s).chars().count()).sum::<usize>();
    let a = size(&mut out.iter().map(|x| &x.1));
    let b = size(&mut plain.iter().map(|x| &x.1)).max(1);
    let ratio = a as f64 / b as f64;
    if ratio > 0.8 && ratio < 1.25 { Some(out) } else { None }
}

fn with_pauses(all: Vec<(f64, String, Vec<Word>)>) -> Vec<Line> {
    let mut src = all;
    if let Some(f) = src.first() {
        if !f.1.is_empty() && f.0 > 5.0 { src.insert(0, (0.0, String::new(), vec![])); }
    }
    let n = src.len();
    let times: Vec<f64> = src.iter().map(|x| x.0).collect();
    src.into_iter().enumerate().map(|(i, (t, txt, w))| {
        let gap = if i + 1 < n { times[i + 1] - t } else { 0.0 };
        Line { t, txt, gap, w }
    }).filter(|l| !l.txt.is_empty() || l.gap >= 4.0).collect()
}

fn guess_words(l: &Line, next: Option<f64>) -> Vec<Word> {
    let parts: Vec<&str> = PARTS.find_iter(&l.txt).map(|m| m.as_str()).collect();
    let size = |s: &str| bare(s).chars().count() as f64 + 1.5;
    let all: f64 = parts.iter().map(|s| size(s)).sum::<f64>().max(0.001);
    let span = ((next.unwrap_or(l.t + 4.0) - l.t) * 0.94).min(all * 0.115 + 0.35);
    let mut t = l.t;
    parts.into_iter().map(|s| { let d = span * size(s) / all; let w = Word { t, d, s: s.to_string() }; t += d; w }).collect()
}

fn src_name(v: &Value) -> &'static str {
    match v["src"].as_str() { Some("lrc-file") => "lrcFile", Some("tag") => "tagFile", _ => "LRCLIB" }
}

pub fn build(v: &Value) -> (Lyr, f64) {
    let off = v["off"].as_f64().unwrap_or(0.0);
    if v["offline"] == true { return (Lyr::Note("offline"), off); }
    if v["none"] == true { return (Lyr::Note("notFound"), off); }
    if v["instrumental"] == true { return (Lyr::Note("instrumental"), off); }
    let synced = v["synced"].as_str().unwrap_or("");
    let plain = if synced.is_empty() { vec![] } else { parse_lrc(synced) };
    let words = words_of(&v["words"]).or_else(|| if synced.is_empty() { None } else { enhanced(synced) });
    let timed = words.and_then(|w| from_words(w, &plain));
    let has_words = timed.is_some();
    let base: Vec<(f64, String, Vec<Word>)> = match timed {
        Some(t) => t,
        None => plain.into_iter().map(|(t, s)| (t, s, vec![])).collect(),
    };
    let mut lines = with_pauses(base);
    if !lines.is_empty() {
        if !has_words {
            let times: Vec<f64> = lines.iter().map(|l| l.t).collect();
            for (i, l) in lines.iter_mut().enumerate() {
                if !l.txt.is_empty() { l.w = guess_words(l, times.get(i + 1).copied()); }
            }
        }
        return (Lyr::Synced { lines, words: has_words, src: src_name(v) }, off);
    }
    if let Some(p) = v["plain"].as_str().filter(|p| !p.trim().is_empty()) {
        return (Lyr::Plain { text: p.lines().map(String::from).collect(), src: src_name(v) }, off);
    }
    (Lyr::Note("notFound"), off)
}

fn words_of(v: &Value) -> Option<Vec<(f64, f64, Vec<(f64, String)>)>> {
    let a = v.as_array()?;
    let out: Vec<_> = a.iter().filter_map(|l| {
        let w: Vec<(f64, String)> = l["w"].as_array()?.iter().filter_map(|x| Some((x[0].as_f64()?, x[1].as_str()?.to_string()))).collect();
        if w.is_empty() { return None; }
        Some((l["t"].as_f64().unwrap_or(0.0), l["e"].as_f64().unwrap_or(0.0), w))
    }).collect();
    if out.is_empty() { None } else { Some(out) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn lineas_pausas_y_palabras() {
        let (l, off) = build(&json!({ "synced": "[00:08.00]Hola mundo\n[00:10.00]Adiós\n[00:30.00]Fin", "off": 1.5, "src": "lrc-file" }));
        assert_eq!(off, 1.5);
        let Lyr::Synced { lines, words, src } = l else { panic!() };
        assert!(!words);
        assert_eq!(src, "lrcFile");
        assert_eq!(lines[0].txt, "", "pausa al principio");
        assert_eq!(lines[1].w.len(), 2, "palabras repartidas");
        assert!(lines.iter().any(|x| x.txt == "Adiós" && (x.gap - 20.0).abs() < 0.01), "la pausa larga queda en el hueco de Adiós");
        let (l, _) = build(&json!({ "synced": "[00:01.00]Ho la", "words": [{ "t": 1000, "e": 2500, "w": [[1000, "Ho "], [1600, "la"]] }] }));
        let Lyr::Synced { lines, words, .. } = l else { panic!() };
        assert!(words);
        assert!((lines[0].w[1].t - 1.6).abs() < 1e-6);
        assert!(matches!(build(&json!({ "none": true })).0, Lyr::Note("notFound")));
        assert!(matches!(build(&json!({ "plain": "a\nb" })).0, Lyr::Plain { .. }));
        let (l, _) = build(&json!({ "synced": "[00:01.00]<00:01.00>Ho <00:01.50>la" }));
        let Lyr::Synced { words, .. } = l else { panic!() };
        assert!(words);
    }
}

use super::theme::{self, Palette};
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
pub enum Kind {
    Pal,
    Fit(u16),
    Blur,
}

const SIZES: [u16; 12] = [48, 64, 96, 128, 160, 224, 320, 448, 640, 896, 1280, 1800];
fn bucket(px: f32) -> u16 {
    SIZES.iter().copied().find(|&b| b as f32 >= px * 0.97).unwrap_or(SIZES[SIZES.len() - 1])
}

struct Done {
    key: (String, Kind),
    img: Option<ColorImage>,
    pal: Option<Palette>,
}

pub struct Tex {
    pub tex: TextureHandle,
    pub at: f64,
    used: u64,
}

pub struct Images {
    jobs: Sender<(String, Kind)>,
    done: Receiver<Done>,
    tex: HashMap<(String, Kind), Tex>,
    missing: HashSet<(String, Kind)>,
    pending: HashSet<(String, Kind)>,
    pal: HashMap<String, Palette>,
    frame: u64,
}

fn valid(name: &str) -> bool {
    name.len() == 20 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Images {
    pub fn new(ctx: &Context, dir: PathBuf) -> Self {
        let (jobs, rx) = channel::<(String, Kind)>();
        let (tx, done) = channel::<Done>();
        let rx = Arc::new(Mutex::new(rx));
        for n in 0..2 {
            let (rx, tx, dir, ctx) = (rx.clone(), tx.clone(), dir.clone(), ctx.clone());
            std::thread::Builder::new().name(format!("fudaastra-portadas-{n}")).spawn(move || loop {
                let job = { rx.lock().unwrap().recv() };
                let Ok((name, kind)) = job else { break };
                let (img, pal) = load(&dir, &name, kind);
                if tx.send(Done { key: (name, kind), img, pal }).is_err() { break; }
                ctx.request_repaint();
            }).ok();
        }
        Self { jobs, done, tex: HashMap::new(), missing: HashSet::new(), pending: HashSet::new(), pal: HashMap::new(), frame: 0 }
    }

    pub fn poll(&mut self, ctx: &Context) {
        self.frame += 1;
        let now = ctx.input(|i| i.time);
        for _ in 0..16 {
            let Ok(d) = self.done.try_recv() else { break };
            self.pending.remove(&d.key);
            if let Some(p) = d.pal { self.pal.insert(d.key.0.clone(), p); }
            match d.img {
                None if d.key.1 == Kind::Pal && self.pal.contains_key(&d.key.0) => {}
                Some(img) => {
                    let opts = TextureOptions { magnification: egui::TextureFilter::Linear, minification: egui::TextureFilter::Linear, mipmap_mode: Some(egui::TextureFilter::Linear), ..Default::default() };
                    let tex = ctx.load_texture(format!("portada-{}-{:?}", d.key.0, d.key.1), img, opts);
                    self.tex.insert(d.key, Tex { tex, at: now, used: self.frame });
                }
                None => { self.missing.insert(d.key); }
            }
        }
        if self.frame % 120 == 0 {
            let group = |k: Kind| match k { Kind::Fit(n) if n <= 160 => 0, Kind::Fit(n) if n <= 448 => 1, Kind::Fit(_) => 2, _ => 3 };
            let limit = [900usize, 160, 24, 10];
            for g in 0..4 {
                let mut list: Vec<((String, Kind), u64)> = self.tex.iter().filter(|(k, _)| group(k.1) == g).map(|(k, v)| (k.clone(), v.used)).collect();
                if list.len() > limit[g] {
                    list.sort_by_key(|x| x.1);
                    let extra = list.len() - limit[g];
                    for (k, _) in list.into_iter().take(extra) { self.tex.remove(&k); }
                }
            }
        }
    }

    fn ask(&mut self, name: &str, kind: Kind) {
        let key = (name.to_string(), kind);
        if self.pending.contains(&key) || self.missing.contains(&key) || !valid(name) { return; }
        self.pending.insert(key.clone());
        let _ = self.jobs.send(key);
    }

    pub fn get(&mut self, name: &str, kind: Kind) -> Option<&Tex> {
        if name.is_empty() { return None; }
        let key = (name.to_string(), kind);
        if !self.tex.contains_key(&key) {
            self.ask(name, kind);
            return None;
        }
        let f = self.frame;
        let t = self.tex.get_mut(&key).unwrap();
        t.used = f;
        Some(t)
    }

    pub fn cover(&mut self, name: &str, px: f32) -> Option<(egui::TextureHandle, f64)> {
        if name.is_empty() { return None; }
        let want = bucket(px);
        if let Some(t) = self.get(name, Kind::Fit(want)) { return Some((t.tex.clone(), t.at)); }
        let f = self.frame;
        let best = SIZES.iter().rev().filter(|&&b| b > want).chain(SIZES.iter().rev().filter(|&&b| b < want))
            .find(|&&b| self.tex.contains_key(&(name.to_string(), Kind::Fit(b))))?;
        let t = self.tex.get_mut(&(name.to_string(), Kind::Fit(*best)))?;
        t.used = f;
        Some((t.tex.clone(), -100.0))
    }

    pub fn palette(&mut self, name: &str) -> Option<Palette> {
        if name.is_empty() { return None; }
        if let Some(p) = self.pal.get(name) { return Some(*p); }
        self.ask(name, Kind::Pal);
        None
    }
    pub fn is_missing(&self, name: &str, kind: Kind) -> bool {
        self.missing.contains(&(name.to_string(), kind))
    }
    pub fn forget_missing(&mut self) {
        self.missing.clear();
    }
}

fn load(dir: &std::path::Path, name: &str, kind: Kind) -> (Option<ColorImage>, Option<Palette>) {
    use image::imageops::FilterType;
    let small = match kind { Kind::Pal => true, Kind::Fit(n) => n <= 160, Kind::Blur => false };
    let file = if small { dir.join(format!("{name}_s.jpg")) } else { dir.join(format!("{name}.jpg")) };
    let Ok(bytes) = std::fs::read(&file) else { return (None, None) };
    if bytes.len() > 30_000_000 { return (None, None); }
    let Ok(img) = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).or_else(|_| image::load_from_memory(&bytes)) else { return (None, None) };
    if img.width() > 4096 || img.height() > 4096 { return (None, None); }
    match kind {
        Kind::Pal => {
            let tiny = img.resize_exact(24, 24, FilterType::Triangle).to_rgba8();
            (None, Some(theme::analyse(tiny.as_raw())))
        }
        Kind::Fit(n) => {
            let n = n as u32;
            let out = if img.width() > n || img.height() > n { img.resize(n, n, FilterType::Lanczos3) } else { img };
            (Some(to_color(&out.to_rgba8())), None)
        }
        Kind::Blur => (Some(to_color(&blurred(&img))), None),
    }
}

fn to_color(img: &image::RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

pub fn blurred(img: &image::DynamicImage) -> image::RgbaImage {
    let (w, h) = (480u32, 270u32);
    let k = (w as f32 / img.width() as f32).max(h as f32 / img.height() as f32) * 1.12;
    let (sw, sh) = ((img.width() as f32 * k).round() as u32, (img.height() as f32 * k).round() as u32);
    let scaled = img.resize_exact(sw.max(1), sh.max(1), image::imageops::FilterType::Triangle).to_rgba8();
    let mut canvas = image::RgbaImage::from_pixel(w, h, image::Rgba([18, 20, 23, 255]));
    image::imageops::overlay(&mut canvas, &scaled, -(sw as i64 - w as i64) / 2, -(sh as i64 - h as i64) / 2);
    let mut out = image::imageops::blur(&canvas, 6.0);
    for p in out.pixels_mut() {
        let [r, g, b, _] = p.0;
        let l = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
        let sat = |c: u8| (l + (c as f32 - l) * 1.1).clamp(0.0, 255.0) as u8;
        p.0 = [sat(r), sat(g), sat(b), 255];
    }
    out
}

use egui::{Color32, Context, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;

pub fn path(name: &str) -> &'static str {
    match name {
        "down" => "M5 9l7 7 7-7",
        "prev" => "M6 5v14M19 5.5v13L9 12z",
        "next" => "M18 5v14M5 5.5v13L15 12z",
        "play" => "M8 5v14l11-7z",
        "pause" => "M7.5 5.5h2.6v13H7.5zM13.9 5.5h2.6v13h-2.6z",
        "shuffle" => "M3 7h4l9 10h5M3 17h4l2.6-2.9M13.5 9.8L16 7h5M18.5 4.5L21 7l-2.5 2.5M18.5 14.5L21 17l-2.5 2.5",
        "repeat" => "M4 12V9.5A2.5 2.5 0 016.5 7H19M16.5 4.5L19 7l-2.5 2.5M20 12v2.5a2.5 2.5 0 01-2.5 2.5H5M7.5 14.5L5 17l2.5 2.5",
        "sound" => "M4 9.5v5h3.5L12 18V6L7.5 9.5zM15.5 9a4.2 4.2 0 010 6M18 6.5a7.8 7.8 0 010 11",
        "mute" => "M4 9.5v5h3.5L12 18V6L7.5 9.5zM16 9.5l5 5M21 9.5l-5 5",
        "full" => "M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7",
        "list" => "M4 7h16M4 12h16M4 17h10",
        "dots" => "M5.5 12h.01M12 12h.01M18.5 12h.01",
        "up" => "M5 15l7-7 7 7",
        "theme" => "M12 4a8 8 0 100 16zM12 4a8 8 0 010 16",
        "back" => "M15 5l-7 7 7 7",
        "search" => "M10.5 17a6.5 6.5 0 110-13 6.5 6.5 0 010 13zM15.5 15.5L20 20",
        "gear" => "M12 15.2a3.2 3.2 0 100-6.4 3.2 3.2 0 000 6.4zM19.4 13.5l1.6 1.2-1.8 3.1-1.9-.7a7.6 7.6 0 01-2 1.2l-.3 2h-3.6l-.3-2a7.6 7.6 0 01-2-1.2l-1.9.7L4.4 14.7l1.6-1.2a7.4 7.4 0 010-3L4.4 9.3l1.8-3.1 1.9.7a7.6 7.6 0 012-1.2l.3-2h3.6l.3 2a7.6 7.6 0 012 1.2l1.9-.7 1.8 3.1-1.6 1.2a7.4 7.4 0 010 3z",
        "note" => "M9 18.5a2.5 2.5 0 11-5 0 2.5 2.5 0 015 0zM9 18.5V5l11-2v13.5M20 16.5a2.5 2.5 0 11-5 0 2.5 2.5 0 015 0zM9 9l11-2",
        "wmin" => "M5 12h14",
        "wmax" => "M6 6h12v12H6z",
        "wres" => "M8.5 8.5h9.5v9.5H8.5zM6 15.5V6h9.5",
        "wclose" => "M6 6l12 12M18 6L6 18",
        "check" => "M5 12.5l4.5 4.5L19 7.5",
        "star" => "M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z",
        _ => "",
    }
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Fill {
    None,
    Solid,
    Soft,
}

#[derive(Default)]
pub struct Icons {
    cache: HashMap<(String, u32, u32, u8), TextureHandle>,
}

impl Icons {
    pub fn paint(&mut self, ctx: &Context, painter: &egui::Painter, name: &str, rect: Rect, stroke: f32, fill: Fill, color: Color32) {
        let px = (rect.width() * ctx.pixels_per_point()).round().max(8.0) as u32;
        let key = (name.to_string(), px, (stroke * 100.0) as u32, fill as u8);
        if !self.cache.contains_key(&key) {
            let Some(img) = render(name, px, stroke, fill) else { return };
            let tex = ctx.load_texture(format!("icono-{name}-{px}-{}", key.2), img, TextureOptions::LINEAR);
            if self.cache.len() > 300 { self.cache.clear(); }
            self.cache.insert(key.clone(), tex);
        }
        let tex = &self.cache[&key];
        painter.image(tex.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), color);
    }
}

fn render(name: &str, px: u32, stroke: f32, fill: Fill) -> Option<egui::ColorImage> {
    let d = path(name);
    if d.is_empty() { return None; }
    let fill_attr = match fill { Fill::None => "none", Fill::Solid => "white", Fill::Soft => "rgba(255,255,255,0.35)" };
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{d}" fill="{fill_attr}" stroke="white" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#);
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default(), &resvg::usvg::Resolvers::default()).ok()?;
    let mut pix = resvg::tiny_skia::Pixmap::new(px, px)?;
    let s = px as f32 / 24.0;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pix.as_mut());
    let rgba: Vec<Color32> = pix.pixels().iter().map(|p| Color32::from_rgba_premultiplied(p.red(), p.green(), p.blue(), p.alpha())).collect();
    Some(egui::ColorImage::new([px as usize, px as usize], rgba))
}

pub fn png(name: &str, px: u32, stroke: f32, fill: Fill) -> Option<Vec<u8>> {
    let d = path(name);
    if d.is_empty() { return None; }
    let fill_attr = match fill { Fill::None => "none", Fill::Solid => "white", Fill::Soft => "rgba(255,255,255,0.35)" };
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{d}" fill="{fill_attr}" stroke="white" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#);
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default(), &resvg::usvg::Resolvers::default()).ok()?;
    let mut pix = resvg::tiny_skia::Pixmap::new(px, px)?;
    let s = px as f32 / 24.0;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pix.as_mut());
    pix.encode_png().ok()
}

use super::icons::{Fill, Icons};
use super::theme;
use egui::{text::LayoutJob, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Galley, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, TextFormat, Ui, Vec2};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub enum W {
    Regular,
    Semi,
    Bold,
    Italic,
}
pub fn font(size: f32, w: W) -> FontId {
    let fam = match w {
        W::Regular => FontFamily::Proportional,
        W::Semi => FontFamily::Name("semi".into()),
        W::Bold => FontFamily::Name("bold".into()),
        W::Italic => FontFamily::Name("italic".into()),
    };
    FontId::new(size, fam)
}

pub fn galley(ui: &Ui, s: &str, size: f32, w: W, color: Color32, max_w: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(s.to_string(), TextFormat { font_id: font(size, w), color, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: max_w.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}
pub fn wrapped(ui: &Ui, s: &str, size: f32, w: W, color: Color32, max_w: f32, rows: usize, line_h: Option<f32>) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(s.to_string(), TextFormat { font_id: font(size, w), color, line_height: line_h, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: max_w.max(1.0), max_rows: rows, break_anywhere: false, overflow_character: Some('…') };
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}
pub fn text(ui: &Ui, p: &Painter, pos: Pos2, s: &str, size: f32, w: W, color: Color32, max_w: f32, align: Align2) -> Rect {
    let g = galley(ui, s, size, w, color, max_w);
    let r = align.anchor_size(pos, g.size());
    p.galley(r.min, g, color);
    r
}

pub fn pointer(ui: &Ui, r: &Response) {
    if r.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
}

pub fn hit(ui: &Ui, rect: Rect, id: Id) -> Response {
    let r = ui.interact(rect, id, Sense::click());
    pointer(ui, &r);
    r
}

#[allow(clippy::too_many_arguments)]
pub fn icon_btn(ui: &Ui, icons: &mut Icons, id: Id, center: Pos2, size: f32, icon: &str, icon_size: f32, stroke: f32, fill: Fill, color: Color32, bg: Option<Color32>, hover_bg: Color32) -> Response {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    let r = hit(ui, rect, id);
    let p = ui.painter();
    let h = super::anim::flag(ui.ctx(), id.with("h"), r.hovered(), 120.0);
    if let Some(b) = bg { p.circle_filled(center, size / 2.0, b); }
    if h > 0.0 { p.circle_filled(center, size / 2.0, theme::alpha(hover_bg, hover_bg.a() as f32 / 255.0 * h)); }
    icons.paint(ui.ctx(), p, icon, Rect::from_center_size(center, Vec2::splat(icon_size)), stroke, fill, color);
    r
}

pub fn mini(ui: &Ui, id: Id, at: Pos2, label: &str, strong: bool, accent: Color32) -> Response {
    let g = galley(ui, label, 13.0, if strong { W::Semi } else { W::Regular }, Color32::WHITE, 400.0);
    let rect = Rect::from_min_size(at, Vec2::new(g.size().x + 22.0, 32.0));
    let r = hit(ui, rect, id);
    let p = ui.painter();
    let (bg, fg) = if strong {
        (if r.hovered() { Color32::WHITE } else { accent }, Color32::from_rgb(0x10, 0x12, 0x14))
    } else {
        (if r.hovered() { theme::card2() } else { theme::card() }, Color32::WHITE)
    };
    p.rect_filled(rect, 5.0, bg);
    let gp = Align2::CENTER_CENTER.anchor_size(rect.center(), g.size()).min;
    p.galley_with_override_text_color(gp, g, fg);
    r
}
pub fn mini_icon(ui: &Ui, icons: &mut Icons, id: Id, at: Pos2, icon: &str) -> Response {
    let rect = Rect::from_min_size(at, Vec2::new(35.0, 32.0));
    let r = hit(ui, rect, id);
    let p = ui.painter();
    p.rect_filled(rect, 5.0, if r.hovered() { theme::card2() } else { theme::card() });
    icons.paint(ui.ctx(), p, icon, Rect::from_center_size(rect.center(), Vec2::splat(15.0)), if icon == "dots" { 2.8 } else { 1.8 }, Fill::None, Color32::WHITE);
    r
}
pub fn mini_width(ui: &Ui, label: &str, strong: bool) -> f32 {
    galley(ui, label, 13.0, if strong { W::Semi } else { W::Regular }, Color32::WHITE, 400.0).size().x + 22.0
}

pub fn link(ui: &Ui, id: Id, pos: Pos2, s: &str, size: f32, w: W, color: Color32, hover: Color32, max_w: f32, enabled: bool) -> (Rect, bool) {
    let g = galley(ui, s, size, w, color, max_w);
    let rect = Rect::from_min_size(pos, g.size());
    if !enabled {
        ui.painter().galley(pos, g, color);
        return (rect, false);
    }
    let r = hit(ui, rect, id);
    let c = if r.hovered() { hover } else { color };
    let under = r.hovered();
    ui.painter().galley_with_override_text_color(pos, g.clone(), c);
    if under {
        let y = rect.bottom() - 1.5;
        ui.painter().line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, c));
    }
    (rect, r.clicked())
}

pub fn cover(p: &Painter, icons: &mut Icons, ctx: &egui::Context, rect: Rect, radius: f32, tex: Option<&egui::TextureHandle>, alpha: f32, k1: Color32, k3: Color32) {
    match tex {
        Some(t) => {
            let shape = egui::epaint::RectShape::filled(rect, CornerRadius::same(radius.round() as u8), Color32::WHITE.gamma_multiply(alpha))
                .with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)));
            p.add(shape);
        }
        None => {
            gradient_rect(p, rect, radius, k1, k3);
            let s = rect.width() * 0.34;
            icons.paint(ctx, p, "note", Rect::from_center_size(rect.center(), Vec2::splat(s)), if rect.width() < 60.0 { 1.6 } else { 1.2 }, Fill::None, theme::white(0.35));
        }
    }
}

pub fn gradient_rect(p: &Painter, rect: Rect, radius: f32, a: Color32, b: Color32) {
    if radius > 0.0 {
        p.rect_filled(rect, radius, theme::mix(a, b, 0.5));
    }
    let mut m = egui::Mesh::default();
    let inset = rect.shrink(radius * 0.3);
    m.colored_vertex(inset.left_top(), a);
    m.colored_vertex(inset.right_top(), theme::mix(a, b, 0.6));
    m.colored_vertex(inset.right_bottom(), b);
    m.colored_vertex(inset.left_bottom(), theme::mix(a, b, 0.4));
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    if radius <= 0.0 { p.add(Shape::mesh(m)); } else { p.with_clip_rect(rect.shrink(radius * 0.3)).add(Shape::mesh(m)); }
}

// shortcut: one 24x24 texture per color set, never freed; a few MB even with thousands of albums
pub fn shade(p: &Painter, ctx: &egui::Context, rect: Rect, radius: f32, stops: &[Color32]) {
    let key = Id::new(("degradado", stops));
    let tex = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        const N: usize = 24;
        let last = stops.len().saturating_sub(1).max(1) as f32;
        let px = (0..N * N).map(|i| {
            let t = ((i % N) + (i / N)) as f32 / (2 * (N - 1)) as f32 * last;
            let j = (t.floor() as usize).min(stops.len().saturating_sub(2));
            theme::mix(stops[(j + 1).min(stops.len() - 1)], stops[j], t - j as f32)
        }).collect();
        let t = ctx.load_texture("degradado", egui::ColorImage::new([N, N], px), egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(key, t.clone()));
        t
    });
    p.add(egui::epaint::RectShape::filled(rect, CornerRadius::same(radius.round() as u8), Color32::WHITE).with_texture(tex.id(), Rect::from_min_max(Pos2::new(0.5 / 24.0, 0.5 / 24.0), Pos2::new(23.5 / 24.0, 23.5 / 24.0))));
}

pub fn strip(p: &Painter, rect: Rect, k: &[Color32; 5], radius: f32) {
    let w = rect.width() / 5.0;
    for (i, c) in k.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(rect.left() + w * i as f32, rect.top()), Vec2::new(w + 0.5, rect.height()));
        let cr = if radius > 0.0 && i == 0 { CornerRadius { nw: radius as u8, sw: radius as u8, ne: 0, se: 0 } } else if radius > 0.0 && i == 4 { CornerRadius { ne: radius as u8, se: radius as u8, nw: 0, sw: 0 } } else { CornerRadius::ZERO };
        p.rect_filled(r, cr, *c);
    }
}

pub fn shadow(p: &Painter, rect: Rect, radius: f32, blur: f32, offset: Vec2, color: Color32) {
    let s = egui::epaint::RectShape::filled(rect.translate(offset), radius, color).with_blur_width(blur);
    p.add(s);
}

pub struct Slide {
    pub value: Option<f32>,
    pub released: bool,
    pub hovered: bool,
}
pub fn slider(ui: &Ui, id: Id, rect: Rect, value: f32, fill: Color32, rest: Color32, thumb: Color32, ring: Option<Color32>, thumb_r: f32) -> Slide {
    let r = ui.interact(rect, id, Sense::click_and_drag());
    pointer(ui, &r);
    let mut v = value.clamp(0.0, 1.0);
    let mut out = Slide { value: None, released: false, hovered: r.hovered() || r.dragged() };
    if r.dragged() || r.drag_started() || r.clicked() || r.drag_stopped() {
        if let Some(pos) = r.interact_pointer_pos().or(ui.ctx().pointer_latest_pos()) {
            v = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            out.value = Some(v);
        }
    }
    if r.drag_stopped() || r.clicked() { out.released = true; }
    let p = ui.painter();
    let y = rect.center().y;
    let track = Rect::from_min_max(Pos2::new(rect.left(), y - 1.5), Pos2::new(rect.right(), y + 1.5));
    p.rect_filled(track, 2.0, rest);
    p.rect_filled(Rect::from_min_max(track.min, Pos2::new(track.left() + track.width() * v, track.bottom())), 2.0, fill);
    let grow = super::anim::flag(ui.ctx(), id.with("t"), out.hovered, 150.0);
    let c = Pos2::new(rect.left() + rect.width() * v, y);
    let tr = thumb_r * (1.0 + 0.18 * grow);
    if let Some(ring) = ring { p.circle_filled(c, tr + 4.0, ring); }
    p.circle_filled(c, tr, thumb);
    out
}
pub fn ring_thumb(p: &Painter, c: Pos2, r: f32, base: Color32, border: Color32) {
    p.circle(c, r, base, Stroke::new(2.0, border));
}

pub fn clock(x: f64) -> String {
    let v = if x.is_finite() { x.max(0.0).floor() as u64 } else { 0 };
    format!("{}:{:02}", v / 60, v % 60)
}
pub fn total(secs: f64) -> String {
    if secs <= 0.0 { return String::new(); }
    let all = ((secs / 60.0).round() as u64).max(1);
    let h = all / 60;
    if h > 0 { format!("{h} h {} min", all % 60) } else { format!("{all} min") }
}
pub fn fold(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect::<String>().to_lowercase()
}

pub fn panel_box(p: &Painter, rect: Rect, radius: f32, fill: Color32) {
    shadow(p, rect, radius, 50.0, Vec2::new(0.0, 18.0), theme::black(0.5));
    p.rect(rect, radius, fill, Stroke::new(1.0, theme::line()), StrokeKind::Inside);
}

pub fn switch(ui: &Ui, id: Id, rect: Rect, on: bool, accent: Color32) -> Response {
    let r = hit(ui, rect, id);
    let t = ui.ctx().animate_bool_with_time(id.with("anim"), on, 0.16);
    let p = ui.painter();
    let track = Rect::from_center_size(rect.center(), Vec2::new(34.0, 19.0));
    let off = theme::white(if r.hovered() { 0.28 } else { 0.2 });
    p.rect_filled(track, 9.5, theme::mix(accent, off, t));
    let x = egui::lerp(track.left() + 9.5..=track.right() - 9.5, t);
    p.circle_filled(Pos2::new(x, track.center().y), 7.0, Color32::WHITE);
    r
}

pub fn wheel_src(wheel: bool) -> egui::containers::scroll_area::ScrollSource {
    egui::containers::scroll_area::ScrollSource { mouse_wheel: wheel, ..Default::default() }
}

/// The wheel scrolls the area under the pointer, even over a list nested in another scroll area
pub fn wheel_on_top(ui: &Ui, sa: egui::ScrollArea, key: Id, area: Rect) -> egui::ScrollArea {
    let sd = ui.input(|i| i.smooth_scroll_delta().y);
    if sd != 0.0 && ui.ctx().pointer_hover_pos().is_some_and(|p| area.contains(p)) {
        let (prev, max): (f32, f32) = ui.ctx().data(|d| d.get_temp(key)).unwrap_or((0.0, f32::MAX));
        return sa.vertical_scroll_offset((prev - sd).clamp(0.0, max));
    }
    sa
}
pub fn wheel_keep<R>(ui: &Ui, key: Id, out: &egui::scroll_area::ScrollAreaOutput<R>) {
    let max = (out.content_size.y - out.inner_rect.height()).max(0.0);
    ui.ctx().data_mut(|d| d.insert_temp(key, (out.state.offset().y.min(max), max)));
}

pub fn wheel_taken(ui: &Ui, modal: bool, peek: bool) -> bool {
    modal || (peek && ui.ctx().pointer_hover_pos().is_some_and(|p| ui.ctx().data(|d| d.get_temp::<Rect>(Id::new("carta-rect"))).is_some_and(|r| r.contains(p))))
}

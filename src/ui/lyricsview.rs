use super::anim;
use super::app::App;
use super::lyrics::{Line, Lyr};
use super::theme;
use super::widgets::{self as w, W};
use egui::emath::TSTransform;
use egui::{Align2, Color32, Galley, Id, Pos2, Rect, Sense, Shape, Ui, Vec2};
use std::sync::Arc;

#[derive(Clone)]
struct LLine {
    top: f32,
    h: f32,
    words: Vec<(Vec2, Arc<Galley>)>,
}
#[derive(Clone)]
struct Lay {
    gen: u64,
    width: f32,
    size: f32,
    lines: Vec<LLine>,
    total: f32,
}

fn layout(ui: &Ui, lines: &[Line], width: f32, size: f32, big: bool) -> Vec<LLine> {
    let lh = size * if big { 1.18 } else { 1.28 };
    let pad_y = if big { size * 0.32 } else { 9.0 };
    let pad_x = if big { 8.0 } else { 6.0 };
    let font = w::font(size, W::Bold);
    let space = ui.ctx().fonts_mut(|f| f.glyph_width(&font, ' '));
    let max = width - pad_x * 2.0;
    let mut out = Vec::with_capacity(lines.len());
    let mut top = 0.0;
    for l in lines {
        if l.txt.is_empty() {
            let h = size * 1.9 + pad_y * 2.0;
            out.push(LLine { top, h, words: vec![] });
            top += h;
            continue;
        }
        let mut words = Vec::with_capacity(l.w.len());
        let (mut x, mut row) = (0.0f32, 0usize);
        for wd in &l.w {
            let s = wd.s.trim_end();
            let g = ui.ctx().fonts_mut(|f| f.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE));
            let gw = g.size().x;
            if x > 0.0 && x + gw > max { x = 0.0; row += 1; }
            words.push((Vec2::new(pad_x + x, pad_y + row as f32 * lh + (lh - g.size().y) / 2.0), g));
            x += gw + if wd.s.ends_with(char::is_whitespace) { space } else { 0.0 };
        }
        let h = (row + 1) as f32 * lh + pad_y * 2.0;
        out.push(LLine { top, h, words });
        top += h;
    }
    out
}

pub fn show(app: &mut App, ui: &mut Ui, r: Rect, now: f64, big: bool) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let (src, synced) = match &app.ly.lyr {
        Lyr::Synced { words, src, .. } => (app.t.fmt(if *words { "wordSync" } else { "synced" }, &[src_name(app, src)]), true),
        Lyr::Plain { src, .. } => (app.t.fmt("unsynced", &[src_name(app, src)]), false),
        Lyr::Note(_) => (String::new(), false),
    };
    let head_h = 36.0;
    let head = Rect::from_min_size(r.min, Vec2::new(r.width(), head_h));
    let hover_head = ctx.pointer_hover_pos().map(|pp| head.contains(pp)).unwrap_or(false);
    let head_a = if big { anim::flag(&ctx, Id::new("cab-letra"), hover_head, 200.0) * 0.25 + 0.75 } else { 1.0 };
    let mut hp = p.clone();
    hp.multiply_opacity(head_a);
    let mut x = head.right();
    let cy = head.top() + 16.0;
    if !big {
        x -= 35.0;
        let b = w::mini_icon(ui, &mut app.icons, Id::new("zoom-letra"), Pos2::new(x, cy - 16.0), "full");
        if b.clicked() { app.now_tab = super::app::Tab::Lyrics; app.open_now(now, Rect::NOTHING); }
        b.on_hover_text(app.t.get("zoom"));
        x -= 8.0;
    }
    if synced {
        let plus = w::mini_width(ui, "+", false);
        x -= plus;
        let b = w::mini(ui, Id::new(("mas", big)), Pos2::new(x, cy - 16.0), "+", false, app.pal_to.accent);
        if b.clicked() { shift(app, 0.5); }
        b.on_hover_text(app.t.get("earlier"));
        let off = format!("{}{:.1} s", if app.ly.off > 0.0 { "+" } else { "" }, app.ly.off);
        x -= 4.0 + 44.0;
        w::text(ui, &hp, Pos2::new(x + 22.0, cy), &off, 12.0, W::Regular, Color32::WHITE, 60.0, Align2::CENTER_CENTER);
        x -= 4.0;
        let minus = w::mini_width(ui, "−", false);
        x -= minus;
        let b = w::mini(ui, Id::new(("menos", big)), Pos2::new(x, cy - 16.0), "−", false, app.pal_to.accent);
        if b.clicked() { shift(app, -0.5); }
        b.on_hover_text(app.t.get("later"));
        x -= 8.0;
    }
    if !big { w::text(ui, &hp, Pos2::new(head.left(), cy), &src, 12.0, W::Regular, theme::dim(), (x - head.left()).max(10.0), Align2::LEFT_CENTER); }
    let view = Rect::from_min_max(Pos2::new(r.left(), r.top() + head_h + 4.0), r.max);
    let lyr = app.ly.lyr.clone();
    match lyr {
        Lyr::Note(k) => {
            let g = w::wrapped(ui, app.t.get(k), 14.0, W::Regular, theme::dim(), view.width() - 8.0, 4, Some(21.0));
            p.galley(Pos2::new(view.left() + 4.0, view.top() + 14.0), g, theme::dim());
        }
        Lyr::Plain { text, .. } => {
            let vw = ctx.content_rect().width();
            let (size, wt, lh) = if big { ((vw * 0.017).clamp(20.0, 30.0), W::Semi, 1.5) } else { (16.0, W::Regular, 1.55) };
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(view).id_salt(("letra-sin", big)));
            egui::ScrollArea::vertical().id_salt(("sin-tiempo", app.ly.gen, big)).auto_shrink([false, false]).show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for l in &text {
                    let s = if l.is_empty() { " " } else { l.as_str() };
                    let g = w::wrapped(ui, s, size, wt, Color32::WHITE, view.width() - 18.0, 40, Some(size * lh));
                    let (rr, _) = ui.allocate_exact_size(Vec2::new(view.width() - 6.0, g.size().y + 4.0), Sense::hover());
                    ui.painter().galley(Pos2::new(rr.left() + 6.0, rr.top() + 2.0), g, Color32::WHITE);
                }
            });
        }
        Lyr::Synced { lines, .. } => synced_view(app, ui, view, &lines, now, big),
    }
}

fn src_name<'a>(app: &'a App, src: &'a str) -> &'a str {
    if src == "LRCLIB" { src } else { app.t.get(src) }
}

fn shift(app: &mut App, d: f64) {
    let Some(id) = app.current.clone() else { return };
    if !matches!(app.ly.lyr, Lyr::Synced { .. }) { return; }
    app.ly.off = (app.ly.off + d).clamp(-30.0, 30.0);
    app.ly.line = -1;
    app.eng.lyrics_offset(&id, app.ly.off);
}

fn synced_view(app: &mut App, ui: &mut Ui, view: Rect, lines: &[Line], now: f64, big: bool) {
    let ctx = ui.ctx().clone();
    let vw = ctx.content_rect().width();
    let size = if big { (vw * 0.033).clamp(28.0, 58.0) } else { 21.0 };
    let key = Id::new(("letra-lay", big));
    let gen = app.ly.gen;
    let lay = ctx.data(|d| d.get_temp::<Lay>(key)).filter(|l| l.gen == gen && (l.width - view.width()).abs() < 0.5 && l.size == size);
    let lay = match lay {
        Some(l) => l,
        None => {
            let ls = layout(ui, lines, view.width(), size, big);
            let total = ls.last().map(|l| l.top + l.h).unwrap_or(0.0);
            let l = Lay { gen, width: view.width(), size, lines: ls, total };
            ctx.data_mut(|d| d.insert_temp(key, l.clone()));
            l
        }
    };
    let vh = view.height();
    let spacer = vh * 0.34;
    let over = ctx.pointer_hover_pos().is_some_and(|pp| view.contains(pp)) && !w::wheel_taken(ui, app.settings || app.prompt.is_some(), app.peek.is_some());
    if over {
        let dy = ctx.input(|i| i.smooth_scroll_delta.y);
        if dy != 0.0 {
            app.ly.touch = now;
            app.ly.scroll = (app.ly.scroll - dy).clamp(0.0, lay.total);
            app.ly.glides.clear();
        }
    }
    let browsing = now - app.ly.touch < 4.0;
    let time = app.pos(now) + app.ly.off;
    let mut i = lines.len() as i64 - 1;
    while i >= 0 && lines[i as usize].t > time + 0.2 { i -= 1; }
    if i != app.ly.line {
        app.ly.line = i;
        if !browsing {
            let target = if i >= 0 { lay.lines[i as usize].top } else { 0.0 };
            let d = target - app.ly.scroll;
            app.ly.scroll = target;
            if d != 0.0 && d.abs() <= vh { app.ly.glides.push((now, d, i)); }
        }
    }
    app.ly.glides.retain(|g| now - g.0 < 0.78 + 0.42);
    let playing = app.playing();
    let lit = usize::try_from(i).ok().and_then(|k| lines.get(k)).map(|l| {
        let end = l.w.last().map(|w| w.t + w.d).unwrap_or(l.t);
        l.txt.is_empty() || (time >= l.t - 0.05 && time <= end + 0.05)
    }).unwrap_or(false);
    if !app.ly.glides.is_empty() || (playing && lit) { ctx.request_repaint(); }
    else if playing {
        let next = lines.iter().map(|l| l.t).find(|t| *t > time + 0.2).map(|t| (t - 0.2 - time).max(0.0)).unwrap_or(0.25);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(next.min(0.25)));
    }
    let scroll = app.ly.scroll;
    let cur = i;
    let paused = app.time.paused || app.st.paused;
    let painter = ui.painter().with_clip_rect(view.intersect(ui.clip_rect()));
    let first = lay.lines.partition_point(|l| l.top + l.h < scroll - spacer - vh);
    for (j, (l, ll)) in lines.iter().zip(&lay.lines).enumerate().skip(first) {
        let mut off = 0.0;
        for (start, d, gi) in &app.ly.glides {
            let rel = j as i64 - gi;
            if !(-5..12).contains(&rel) { continue; }
            let delay = (rel + 2).clamp(0, 9) as f64 * 0.042;
            let t = (((now - start - delay) / 0.78) as f32).clamp(0.0, 1.0);
            off += d * (1.0 - anim::spring(t));
        }
        let y = view.top() + spacer + ll.top - scroll + off;
        if y > view.bottom() + 40.0 { break; }
        if y + ll.h < view.top() - 40.0 { continue; }
        let lr = Rect::from_min_size(Pos2::new(view.left(), y), Vec2::new(view.width(), ll.h));
        let id = Id::new(("linea", app.ly.gen, j, big));
        let h = ui.interact(lr.intersect(view), id, Sense::click());
        w::pointer(ui, &h);
        if h.clicked() {
            app.cmd(crate::core::player::Cmd::Seek((l.t - app.ly.off).max(0.0)));
            app.ly.touch = -100.0;
        }
        let is_cur = j as i64 == cur;
        let rest = if big { 0.4 } else { 0.42 };
        let op_target = if is_cur { 1.0 } else if h.hovered() || (big && browsing) { if big { 0.75 } else { 0.8 } } else { rest };
        let near = (j as i64 - cur.max(0)).abs();
        let animate = near < 14;
        let op = if animate { anim::to(&ctx, id.with("o"), op_target, 450.0, anim::ease) } else { op_target };
        let sc = if animate { anim::to(&ctx, id.with("s"), if is_cur { 1.0 } else if big { 0.93 } else { 0.96 }, 600.0, anim::spring) } else if big { 0.93 } else { 0.96 };
        let f = (lr.center().y - view.top()) / vh;
        let mask = (f / 0.09).clamp(0.0, 1.0) * (if f > 0.78 { 1.0 - (f - 0.78) / 0.22 } else { 1.0 }).clamp(0.0, 1.0);
        let alpha = op * mask;
        if alpha <= 0.003 { continue; }
        let tf = TSTransform::new(Vec2::new(lr.left() * (1.0 - sc), lr.center().y * (1.0 - sc)), sc);
        if l.txt.is_empty() {
            if is_cur { dots(&painter, lr, l, time, size, big, alpha, paused, &ctx); }
            continue;
        }
        let blur = if big && !is_cur && !browsing && !h.hovered() && (-6..13).contains(&(j as i64 - cur.max(0))) { near.min(5) as f32 * 0.75 } else { 0.0 };
        let shadow = big;
        if is_cur && !l.w.is_empty() {
            words(&painter, lr, l, ll, time, size, alpha, tf, shadow);
        } else {
            for (pos, g) in &ll.words {
                let at = lr.min + *pos;
                if blur > 0.0 {
                    let taps = [Vec2::new(blur * 0.6, 0.0), Vec2::new(-blur * 0.6, 0.0), Vec2::new(0.0, blur * 0.6), Vec2::new(0.0, -blur * 0.6), Vec2::new(blur * 0.42, blur * 0.42), Vec2::new(-blur * 0.42, -blur * 0.42)];
                    paint_word(&painter, at, g, theme::white(alpha * 0.4), tf, None, false);
                    for t in taps { paint_word(&painter, at + t, g, theme::white(alpha * 0.11), tf, None, false); }
                } else {
                    paint_word(&painter, at, g, theme::white(alpha), tf, None, shadow);
                }
            }
        }
    }
}

fn paint_word(p: &egui::Painter, at: Pos2, g: &Arc<Galley>, color: Color32, tf: TSTransform, clip: Option<Rect>, shadow: bool) {
    if shadow && color.a() > 40 {
        let mut s = Shape::Text(egui::epaint::TextShape::new(at + Vec2::new(0.0, 1.0), g.clone(), color).with_override_text_color(theme::black(0.07 * color.a() as f32 / 255.0)));
        s.transform(tf);
        p.add(s);
    }
    let mut s = Shape::Text(egui::epaint::TextShape::new(at, g.clone(), color).with_override_text_color(color));
    s.transform(tf);
    match clip {
        Some(c) => { p.with_clip_rect(c.intersect(p.clip_rect())).add(s); }
        None => { p.add(s); }
    }
}

#[allow(clippy::too_many_arguments)]
fn words(p: &egui::Painter, lr: Rect, l: &Line, ll: &LLine, time: f64, size: f32, alpha: f32, tf: TSTransform, shadow: bool) {
    for (wd, (pos, g)) in l.w.iter().zip(&ll.words) {
        let q = (((time - wd.t) / wd.d.max(0.09)) as f32).clamp(0.0, 1.0);
        let held = wd.d > 0.7;
        let scale = if held { if q < 0.55 { 1.0 + 0.05 * q / 0.55 } else { 1.05 - 0.05 * (q - 0.55) / 0.45 } } else { 1.0 };
        let lift = -0.05 * size * q;
        let at = lr.min + *pos;
        let gr = Rect::from_min_size(at, g.size());
        let origin = Pos2::new(gr.center().x, gr.top() + gr.height() * 0.8);
        let local = TSTransform::new(Vec2::new(origin.x * (1.0 - scale), origin.y * (1.0 - scale) + lift), scale);
        let t = tf * local;
        paint_word(p, at, g, theme::white(alpha * 0.5), t, None, shadow);
        if q <= 0.0 { continue; }
        let wdt = gr.width();
        let solid = wdt * (1.2 * q - 0.199);
        let fade = wdt * 0.187;
        let full = t * Rect::from_min_max(Pos2::new(gr.left() - 4.0, gr.top() - 8.0), Pos2::new(gr.left() + solid.max(0.0), gr.bottom() + 8.0));
        if solid > 0.0 { paint_word(p, at, g, theme::white(alpha), t, Some(full), false); }
        for k in 0..4 {
            let a = 1.0 - (k as f32 + 0.5) / 4.0;
            let x0 = gr.left() + solid + fade * k as f32 / 4.0;
            let x1 = gr.left() + solid + fade * (k + 1) as f32 / 4.0;
            if x1 <= gr.left() || x0 >= gr.right() { continue; }
            let band = t * Rect::from_min_max(Pos2::new(x0.max(gr.left()), gr.top() - 8.0), Pos2::new(x1.min(gr.right()), gr.bottom() + 8.0));
            paint_word(p, at, g, theme::white(alpha * a), t, Some(band), false);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn dots(p: &egui::Painter, lr: Rect, l: &Line, time: f64, size: f32, big: bool, alpha: f32, _paused: bool, ctx: &egui::Context) {
    let elapsed = (time - l.t).max(0.0);
    let third = (l.gap / 3.0).max(0.01);
    let phase = (elapsed / 3.0).fract() as f32;
    let breathe = 1.0 + 0.1 * anim::ease((1.0 - (phase * 2.0 - 1.0).abs()).clamp(0.0, 1.0));
    let r = size * 0.21;
    let gap = size * 0.3;
    let x0 = lr.left() + if big { 8.0 } else { 6.0 } + r;
    let cy = lr.center().y;
    let c = lr.center();
    for k in 0..3 {
        let fill = (((elapsed - k as f64 * third) / third) as f32).clamp(0.0, 1.0);
        let a = 0.25 + 0.75 * fill;
        let x = x0 + k as f32 * (r * 2.0 + gap);
        let pos = Pos2::new(c.x + (x - c.x) * breathe, c.y + (cy - c.y) * breathe);
        p.circle_filled(pos, r * breathe, theme::white(a * alpha));
    }
    let _ = ctx;
}

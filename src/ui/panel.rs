use super::anim;
use super::app::{App, MenuAct, Tab};
use super::icons::Fill;
use super::theme::{self, Palette};
use super::widgets::{self as w, W};
use crate::core::player::Cmd;
use egui::{Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn show(app: &mut App, ui: &mut Ui, r: Rect, now: f64, pal: &Palette, big: bool) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let inner = if big { r } else {
        p.line_segment([Pos2::new(r.left() + 0.5, r.top() + 14.0), Pos2::new(r.left() + 0.5, r.bottom() - 10.0)], Stroke::new(1.0, theme::line()));
        Rect::from_min_max(Pos2::new(r.left() + 18.0, r.top() + 12.0), Pos2::new(r.right() - 12.0, r.bottom()))
    };
    let tabs = [(Tab::Queue, "queue"), (Tab::Lyrics, "lyrics")];
    let size = if big { 14.0 } else { 13.0 };
    let widths: Vec<f32> = tabs.iter().map(|(k, key)| w::galley(ui, app.t.get(key), size, if app.tab == *k { W::Semi } else { W::Regular }, Color32::WHITE, 300.0).size().x + 28.0).collect();
    let mut x = if big { inner.right() - widths.iter().sum::<f32>() - 6.0 } else { inner.left() };
    for ((k, key), tw) in tabs.into_iter().zip(widths) {
        let sel = app.tab == k;
        let on = sel && !(big && app.bare);
        let g = w::galley(ui, app.t.get(key), size, if sel { W::Semi } else { W::Regular }, Color32::WHITE, 300.0);
        let tr = Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(tw, 33.0));
        let h = w::hit(ui, tr, Id::new(("pestana", key, big)));
        p.rect_filled(tr, 5.0, if on { pal.accent } else if h.hovered() { theme::card2() } else { theme::card() });
        let gp = Align2::CENTER_CENTER.anchor_size(tr.center(), g.size()).min;
        p.galley_with_override_text_color(gp, g, if on { Color32::from_rgb(0x10, 0x12, 0x14) } else { Color32::WHITE });
        if h.clicked() {
            if sel && big { app.bare = !app.bare; } else if !sel { app.show_tab(k, now, true); }
        }
        x += tw + 6.0;
    }
    if big && app.bare { return; }
    let top = inner.top() + 33.0 + if big { 16.0 } else { 10.0 };
    let view = Rect::from_min_max(Pos2::new(inner.left(), top), inner.max);
    let t = anim::out(anim::progress(&ctx, app.tab_at, 260.0, 0.0));
    let dx = if app.tab == Tab::Lyrics { 16.0 } else { -16.0 } * (1.0 - t);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(view.translate(Vec2::new(dx, 0.0))).id_salt(("vista", big)));
    child.set_clip_rect(if big { view.expand2(Vec2::new(40.0, 0.0)) } else { Rect::from_min_max(Pos2::new(r.left() + 1.0, view.top()), Pos2::new(r.right(), view.bottom())) });
    child.set_opacity(t);
    let vr = view.translate(Vec2::new(dx, 0.0));
    match app.tab {
        Tab::Queue => queue(app, &mut child, vr, now, pal, big),
        Tab::Lyrics => super::lyricsview::show(app, &mut child, vr, now, big),
    }
}

const QROW: f32 = 55.0;

fn queue(app: &mut App, ui: &mut Ui, r: Rect, now: f64, pal: &Palette, big: bool) {
    let p = ui.painter().clone();
    let black = app.cfg.theme == "black";
    let mut area = r;
    if big {
        let bg = if black { Color32::from_rgb(0x16, 0x16, 0x16) } else {
            let c1 = pal.deep[0];
            let a = 0.25 + 0.72 * 0.75;
            let m = |c: u8, g: u8| ((c as f32 * 0.25 + g as f32 * 0.72 * 0.75) / a) as u8;
            theme::rgba(m(c1.r(), 66), m(c1.g(), 68), m(c1.b(), 72), a)
        };
        p.rect_filled(r, 8.0, bg);
        area = Rect::from_min_max(Pos2::new(r.left() + 4.0, r.top() + 14.0), Pos2::new(r.right() - 4.0, r.bottom() - 6.0));
    }
    let n = app.queue.len();
    let count = if n > 0 { app.t.fmt("inQueue", &[&n.to_string()]) } else { String::new() };
    let hx = if big { area.left() + 18.0 } else { area.left() };
    let label = if big { count.to_uppercase() } else { count };
    let hy = area.top() + if big { 9.0 } else { 13.0 };
    w::text(ui, &p, Pos2::new(hx, hy), &label, 13.0, W::Semi, Color32::WHITE, area.width() - 100.0, Align2::LEFT_CENTER);
    let mut mx = area.right() - 14.0;
    if big {
        let hide = app.t.get("hide");
        let g = w::galley(ui, hide, 13.0, W::Semi, Color32::WHITE, 200.0);
        let hr = Rect::from_min_size(Pos2::new(area.right() - 18.0 - g.size().x, area.top()), Vec2::new(g.size().x, 18.0));
        let h = w::hit(ui, hr, Id::new("ocultar"));
        p.galley_with_override_text_color(hr.min, g, if h.hovered() { Color32::WHITE } else { theme::white(0.9) });
        if h.clicked() { app.bare = true; }
        mx = hr.left() - 22.0;
    }
    if n > 0 {
        let b = w::icon_btn(ui, &mut app.icons, Id::new(("opciones-cola", big)), Pos2::new(mx, hy), 30.0, "dots", 16.0, 2.6, Fill::None, theme::white(0.85), None, theme::card2());
        b.clone().on_hover_text(app.t.get("options"));
        if b.clicked() {
            let items: Vec<(&'static str, MenuAct)> = vec![("saveQueue", MenuAct::SaveQueue), ("clearQueue", MenuAct::ClearQueue)];
            super::overlay::open_menu(app, Pos2::new(b.rect.left(), b.rect.bottom() + 4.0), items, None, now);
        }
    }
    let list = Rect::from_min_max(Pos2::new(area.left(), area.top() + if big { 28.0 } else { 32.0 }), area.max);
    if n == 0 {
        let g = w::wrapped(ui, app.t.get("emptyQueue"), 14.0, W::Regular, theme::dim(), list.width() - 8.0, 6, Some(21.0));
        p.galley(Pos2::new(list.left() + 4.0, list.top() + 14.0), g, theme::dim());
        return;
    }
    let step = if big { QROW + 1.0 } else { QROW + 8.0 };
    let mut sa = egui::ScrollArea::vertical().id_salt(("cola", big)).auto_shrink([false, false]).scroll_source(crate::ui::widgets::wheel_src(!w::wheel_taken(ui, app.settings || app.prompt.is_some(), app.peek.is_some())));
    if app.center_queue {
        app.center_queue = false;
        if let Ok(i) = usize::try_from(app.st.index) {
            sa = sa.vertical_scroll_offset((i as f32 * step - list.height() / 3.0).max(0.0));
        }
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list).id_salt(("lista-cola", big)));
    let queue = app.queue.clone();
    let keys = app.keys.clone();
    let mix: Vec<String> = if app.cfg.autoplay { app.mix.ids.clone() } else { vec![] };
    let mix_head = 40.0;
    let mut drop: Option<(usize, usize)> = None;
    sa.show_viewport(&mut child, |ui, vp| {
        let o = ui.max_rect().min;
        let width = ui.max_rect().width() - 6.0;
        let idle_h = if app.cfg.autoplay { 0.0 } else { 36.0 };
        let mix_h = mix_head + idle_h + mix.len() as f32 * step;
        ui.allocate_rect(Rect::from_min_size(o, Vec2::new(width, n as f32 * step + mix_h)), Sense::hover());
        {
            let my = o.y + n as f32 * step;
            let label = app.t.get("autoBtn");
            let label = if big { label.to_uppercase() } else { label.to_string() };
            let lx = o.x + if big { 18.0 } else { 2.0 };
            w::text(ui, ui.painter(), Pos2::new(lx, my + mix_head / 2.0 + 2.0), &label, 13.0, W::Semi, Color32::WHITE, width - 60.0, Align2::LEFT_CENTER);
            let on = app.cfg.autoplay;
            let sw = Rect::from_center_size(Pos2::new(o.x + width - if big { 30.0 } else { 22.0 }, my + mix_head / 2.0 + 2.0), Vec2::new(44.0, 28.0));
            let accent = app.pal(now).accent;
            let r = w::switch(ui, Id::new(("auto-switch", big)), sw, on, accent);
            r.clone().on_hover_text(app.t.get("autoHint"));
            if r.clicked() {
                app.set_autoplay(!on);
                let s = app.t.get(if on { "autoOff" } else { "autoOn" }).to_string();
                app.toast(s, now);
            }
            if !on {
                let g = w::wrapped(ui, app.t.get("autoIdle"), 13.0, W::Regular, theme::dim(), width - lx + o.x - 8.0, 2, Some(18.0));
                ui.painter().galley(Pos2::new(lx, my + mix_head - 4.0), g, theme::dim());
            }
            for (k, id) in mix.iter().enumerate() {
                let rr = Rect::from_min_size(Pos2::new(o.x, my + mix_head + k as f32 * step), Vec2::new(width, QROW));
                if !vp.translate(o.to_vec2()).expand(200.0).intersects(rr) { continue; }
                row(app, ui, rr, id, n + k, u64::MAX - k as u64, now, big);
            }
        }
        let from = ((vp.top() / step).floor().max(0.0) as usize).saturating_sub(2);
        let to = (((vp.bottom() / step).ceil() as usize) + 2).min(n);
        let pointer = ui.ctx().pointer_latest_pos();
        let mut target: Option<(usize, bool)> = None;
        for i in from..to {
            let rr = Rect::from_min_size(Pos2::new(o.x, o.y + i as f32 * step), Vec2::new(width, QROW));
            let key = keys.get(i).copied().unwrap_or(i as u64);
            if let Some((d, _)) = app.drag {
                if let Some(pp) = pointer {
                    if d != i && rr.expand2(Vec2::new(0.0, (step - QROW) / 2.0)).contains(pp) { target = Some((i, pp.y > rr.center().y)); }
                }
            }
            row(app, ui, rr, &queue[i], i, key, now, big);
        }
        if let (Some((d, _)), Some((i, after))) = (app.drag, target) {
            let y = o.y + i as f32 * step + if after { QROW } else { 0.0 };
            ui.painter().line_segment([Pos2::new(o.x, y), Pos2::new(o.x + width, y)], Stroke::new(2.0, app.pal_to.vivid));
            if ui.ctx().input(|x| x.pointer.any_released()) {
                let mut to = i + after as usize;
                if to > d { to -= 1; }
                if to != d { drop = Some((d, to)); }
            }
        }
        if app.drag.is_some() {
            if let Some(pp) = pointer {
                let clip = ui.clip_rect();
                if pp.y < clip.top() + 30.0 { ui.scroll_with_delta(Vec2::new(0.0, 8.0)); }
                if pp.y > clip.bottom() - 30.0 { ui.scroll_with_delta(Vec2::new(0.0, -8.0)); }
            }
        }
    });
    if ui.ctx().input(|x| x.pointer.any_released()) { app.drag = None; }
    if let Some((a, b)) = drop { app.cmd(Cmd::Move(a, b)); }
}

#[allow(clippy::too_many_arguments)]
fn row(app: &mut App, ui: &Ui, r: Rect, tid: &str, i: usize, key: u64, now: f64, big: bool) {
    let Some(t) = app.track(tid) else { return };
    let (title, artist, album, album_id, artist_id, dur) = (t.title.clone(), app.artist_name(t), t.album.clone(), t.album_id.clone(), t.artist_ids.first().cloned().unwrap_or_default(), t.duration);
    let cover = app.cover_of_album(&album_id);
    let id = Id::new(("fila-cola", key, big));
    let mixed = i >= app.queue.len();
    let resp = ui.interact(r, id, if mixed { Sense::click() } else { Sense::click_and_drag() });
    w::pointer(ui, &resp);
    let current = app.st.index == i as i64;
    let open = app.menu.as_ref().and_then(|m| m.row.as_deref()) == Some(&format!("q{key}"));
    let dragging = app.drag.map(|d| d.0) == Some(i);
    let hot = resp.hovered() || ui.rect_contains_pointer(r) || open;
    let pal = app.img.palette(&cover);
    let rowc = pal.map(|p| p.strip[0]).unwrap_or(Color32::from_rgb(0x77, 0x77, 0x77));
    let p = ui.painter().clone();
    let p = if dragging { let mut p = p; p.multiply_opacity(0.4); p } else { p };
    let radius = if big { 0.0 } else { 5.0 };
    let bg = if big {
        if current { theme::white(0.14) } else if hot { theme::white(0.08) } else { Color32::TRANSPARENT }
    } else if current {
        let k = 0.62 * 0.06 * 255.0;
        Color32::from_rgba_premultiplied((rowc.r() as f32 * 0.38 + k) as u8, (rowc.g() as f32 * 0.38 + k) as u8, (rowc.b() as f32 * 0.38 + k) as u8, ((0.38 + 0.62 * 0.06) * 255.0) as u8)
    } else if open || hot { theme::card2() } else { theme::card() };
    p.rect_filled(r, radius, bg);
    if big { p.line_segment([Pos2::new(r.left(), r.bottom() + 0.5), Pos2::new(r.right(), r.bottom() + 0.5)], Stroke::new(1.0, theme::white(0.09))); }
    let wide = {
        let id2 = id.with("abre");
        let since: Option<f64> = ui.ctx().data(|d| d.get_temp(id2));
        let since = match (hot, since) { (true, None) => { ui.ctx().data_mut(|d| d.insert_temp(id2, now)); Some(now) } (true, s) => s, (false, _) => { ui.ctx().data_mut(|d| d.remove::<f64>(id2)); None } };
        let target = since.map(|s| now - s > 0.07).unwrap_or(false);
        if hot && !target { ui.ctx().request_repaint(); }
        anim::to(ui.ctx(), id.with("ancho"), if target { 1.0 } else { 0.0 }, 280.0, anim::out)
    };
    let sw = 3.0 + 55.0 * wide;
    let stripe = Rect::from_min_size(r.min, Vec2::new(sw, r.height()));
    let cr = if big { CornerRadius::ZERO } else { CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 } };
    p.rect_filled(stripe, cr, rowc);
    if wide > 0.02 {
        if let Some((tex, _)) = app.img.cover(&cover, r.height().max(sw) * ui.ctx().pixels_per_point()) {
            let side = r.height().max(sw);
            let u = (sw / side).min(1.0);
            let uv = Rect::from_min_max(Pos2::new(0.5 - u / 2.0, 0.5 - r.height() / side / 2.0), Pos2::new(0.5 + u / 2.0, 0.5 + r.height() / side / 2.0));
            let shape = egui::epaint::RectShape::filled(stripe, cr, Color32::WHITE.gamma_multiply(wide.min(1.0))).with_texture(tex.id(), uv);
            p.add(shape);
        }
    }
    let x = r.left() + sw + 13.0;
    let tw = if dur > 0.0 { w::galley(ui, &w::clock(dur), 12.5, W::Regular, theme::dim(), 100.0).size().x } else { 0.0 };
    let right = r.right() - 14.0 - if tw > 0.0 { tw + 13.0 } else { 0.0 };
    let width = (right - x).max(30.0);
    let (l1, sub_c) = if big { (16.5, theme::white(0.86)) } else { (14.5, theme::dim()) };
    let ty = r.top() + if big { 11.0 } else { 9.0 };
    let tr = w::text(ui, &p, Pos2::new(x, ty), &title, l1, W::Regular, Color32::WHITE, width, Align2::LEFT_TOP);
    if !big && tr.right() + 10.0 < x + width - 20.0 {
        w::text(ui, &p, Pos2::new(tr.right() + 10.0, tr.bottom() - 2.0), &artist, 12.5, W::Regular, theme::dim(), x + width - tr.right() - 10.0, Align2::LEFT_BOTTOM);
    }
    let sy = ty + if big { 23.0 } else { 20.0 };
    let mut sx = x;
    if big {
        let ar = w::text(ui, &p, Pos2::new(sx, sy), &artist, 12.0, W::Regular, sub_c, width * 0.55, Align2::LEFT_TOP);
        sx = ar.right();
        w::text(ui, &p, Pos2::new(sx + 9.0, sy), "•", 12.0, W::Regular, sub_c, 20.0, Align2::LEFT_TOP);
        sx += 9.0 + 4.0 + 9.0;
    }
    let mut go_album = false;
    if album.is_empty() {
        w::text(ui, &p, Pos2::new(sx, sy), app.t.get("noAlbum2"), 12.0, W::Italic, sub_c, (x + width - sx).max(10.0), Align2::LEFT_TOP);
    } else {
        let (_, c) = w::link(ui, id.with("album"), Pos2::new(sx, sy), &album, 12.0, W::Regular, sub_c, Color32::WHITE, (x + width - sx).max(10.0), true);
        go_album = c;
    }
    let dots = anim::flag(ui.ctx(), id.with("puntos"), hot, 150.0);
    if tw > 0.0 && dots < 1.0 {
        w::text(ui, &p, Pos2::new(r.right() - 14.0, r.center().y), &w::clock(dur), 12.5, W::Regular, theme::alpha(if big { theme::white(0.86) } else { theme::dim() }, 1.0 - dots), 100.0, Align2::RIGHT_CENTER);
    }
    let mut menu_at = None;
    if dots > 0.0 {
        let c = Pos2::new(r.right() - 6.0 - 17.0, r.center().y);
        let bgc = theme::alpha(theme::mix(app.pal_to.base, Color32::WHITE, 0.867), 0.9 * dots);
        let b = w::icon_btn(ui, &mut app.icons, id.with("opciones"), c, 34.0, "dots", 18.0, 2.8, Fill::None, theme::alpha(Color32::WHITE, dots), Some(bgc), theme::card2());
        if b.clicked() { menu_at = Some(Pos2::new(b.rect.right(), b.rect.bottom())); }
    }
    if resp.secondary_clicked() { menu_at = ui.ctx().pointer_latest_pos(); }
    if resp.drag_started() && !big && !mixed { app.drag = Some((i, 0.0)); app.menu = None; }
    if go_album { app.close_now(now, true); app.open_album(&album_id, now); return; }
    if let Some(pos) = menu_at {
        let at = usize::try_from(app.st.index).ok();
        let n = app.queue.len();
        let mut items: Vec<(&'static str, MenuAct)> = vec![("mPlay", if mixed { MenuAct::MixPlay(i - n) } else { MenuAct::Index(i) })];
        if !mixed {
            if let Some(a) = at { if i != a && i != a + 1 { items.push(("mNext", MenuAct::Move(i, if i > a { a + 1 } else { a }))); } }
            if i > 0 { items.push(("mUp", MenuAct::Move(i, i - 1))); }
            if i + 1 < n { items.push(("mDown", MenuAct::Move(i, i + 1))); }
            if at != Some(i) { items.push(("mRemove", MenuAct::Remove(i))); }
        }
        for it in super::overlay::song_items(app, tid) {
            if !mixed && matches!(it.1, MenuAct::PlayNext(_) | MenuAct::Add(_)) { continue; }
            items.push(it);
        }
        let _ = (&album, &album_id, &artist_id);
        super::overlay::open_menu(app, pos, items, Some(format!("q{key}")), now);
        return;
    }
    if resp.clicked() {
        if mixed { let n = app.queue.len(); super::overlay::run_act(app, MenuAct::MixPlay(i - n), now); } else { app.cmd(Cmd::Index(i)); }
    }
}

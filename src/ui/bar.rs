use super::anim;
use super::app::{App, MenuAct, Tab, BAR};
use super::icons::{Fill, Icons};
use super::theme::{self, Palette};
use super::widgets::{self as w, W};
use crate::core::player::Cmd;
use egui::emath::TSTransform;
use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2, ViewportCommand};

struct Now {
    id: String,
    title: String,
    artist: String,
    artist_id: String,
    album: String,
    album_id: String,
    cover: String,
    quality: String,
}

fn now_info(app: &App) -> Option<Now> {
    let t = app.track(app.current.as_deref()?)?;
    Some(Now {
        id: t.id.clone(), title: t.title.clone(), artist: app.artist_name(t), artist_id: t.artist_ids.first().cloned().unwrap_or_default(),
        album: t.album.clone(), album_id: t.album_id.clone(), cover: app.cover_of_album(&t.album_id), quality: App::quality(t),
    })
}

fn transport(app: &mut App, ui: &Ui, center: Pos2, big: bool, pal: &Palette) {
    let gap = if big { (ui.ctx().content_rect().width() * 0.01).clamp(6.0, 16.0) } else { 12.0 };
    let (small, play) = if big { (40.0, 62.0) } else { (34.0, 40.0) };
    let extra = if big { 8.0 } else { 0.0 };
    let total = small * 4.0 + play + gap * 4.0 + extra;
    let mut x = center.x - total / 2.0;
    let playing = app.playing();
    let items = ["shuffle", "prev", "play", "next", "repeat"];
    for name in items {
        let size = if name == "play" { play } else { small };
        if name == "play" { x += extra / 2.0; }
        let c = Pos2::new(x + size / 2.0, center.y);
        let id = Id::new(("control", name, big));
        let on = match name { "shuffle" => app.st.shuffle, "repeat" => app.st.repeat != "NONE", _ => false };
        let dark = Color32::from_rgb(0x10, 0x12, 0x14);
        let (fg, bg, hover) = match name {
            "play" => (dark, Some(pal.accent), theme::mix(Color32::WHITE, pal.accent, 0.25)),
            "shuffle" | "repeat" if on => (pal.accent, Some(theme::alpha(pal.accent, 0.2)), theme::alpha(pal.accent, 0.3)),
            "shuffle" | "repeat" => (theme::white(0.72), None, theme::card2()),
            _ => (Color32::WHITE, None, theme::card2()),
        };
        let (icon, isz, fill) = match name {
            "play" => (if playing { "pause" } else { "play" }, if big { 28.0 } else { 20.0 }, Fill::Solid),
            "prev" | "next" => (name, if big { 20.0 } else { 18.0 }, Fill::Solid),
            _ => (name, if big { 20.0 } else { 18.0 }, Fill::None),
        };
        let r = w::icon_btn(ui, &mut app.icons, id, c, size, icon, isz, 1.6, fill, fg, bg, hover);
        if name == "repeat" && app.st.repeat == "ONE" {
            w::text(ui, ui.painter(), c, "1", 9.0, W::Bold, fg, 20.0, Align2::CENTER_CENTER);
        }
        let label = match name { "play" => "playPause", "shuffle" => "shuffle", "repeat" => "repeat", "prev" => "prev", _ => "next" };
        let clicked = r.clicked();
        r.on_hover_text(app.t.get(label));
        if clicked {
            match name {
                "shuffle" => app.cmd(Cmd::Shuffle(!app.st.shuffle)),
                "prev" => app.cmd(Cmd::Prev),
                "play" => app.cmd(Cmd::Toggle),
                "next" => app.cmd(Cmd::Next),
                _ => app.cmd(Cmd::Repeat(match app.st.repeat.as_str() { "NONE" => "ALL", "ALL" => "ONE", _ => "NONE" }.into())),
            }
        }
        x += size + gap;
        if name == "play" { x += extra / 2.0; }
    }
}

fn time_row(app: &mut App, ui: &Ui, r: Rect, now: f64, big: bool, pal: &Palette) {
    let id = Id::new(("tiempo", big));
    let dur = app.duration();
    let drag: Option<f32> = ui.ctx().data(|d| d.get_temp(id));
    let pos = app.pos(now);
    let frac = drag.unwrap_or(if dur > 0.0 { (pos / dur) as f32 } else { 0.0 });
    let shown = drag.map(|f| f as f64 * dur).unwrap_or(pos);
    let (size, color, gap) = if big { (13.0, Color32::WHITE, 11.0) } else { (12.0, theme::white(0.8), 10.0) };
    let p = ui.painter();
    let at = w::clock(shown);
    let end = w::clock(dur);
    let lw = w::galley(ui, &at, size, W::Regular, color, 80.0).size().x.max(34.0);
    let rw = w::galley(ui, &end, size, W::Regular, color, 80.0).size().x.max(34.0);
    w::text(ui, p, Pos2::new(r.left() + lw, r.center().y), &at, size, W::Regular, color, 80.0, Align2::RIGHT_CENTER);
    w::text(ui, p, Pos2::new(r.right() - rw, r.center().y), &end, size, W::Regular, color, 80.0, Align2::LEFT_CENTER);
    let sr = Rect::from_min_max(Pos2::new(r.left() + lw + gap, r.top()), Pos2::new(r.right() - rw - gap, r.bottom()));
    let s = if big {
        let s = w::slider(ui, id.with("s"), sr, frac, Color32::WHITE, theme::white(0.32), Color32::WHITE, Some(theme::rgba(20, 22, 24, 0.5)), 8.0);
        s
    } else {
        let s = w::slider(ui, id.with("s"), sr, frac, pal.vivid, theme::white(0.3), Color32::TRANSPARENT, None, 7.0);
        let grow = anim::flag(ui.ctx(), id.with("s").with("t"), s.hovered, 150.0);
        let c = Pos2::new(sr.left() + sr.width() * s.value.unwrap_or(frac), sr.center().y);
        w::ring_thumb(p, c, 6.0 * (1.0 + 0.18 * grow), pal.base, pal.vivid);
        s
    };
    if let Some(v) = s.value { ui.ctx().data_mut(|d| d.insert_temp(id, v)); }
    if s.released {
        let v = s.value.unwrap_or(frac);
        if dur > 0.0 {
            let t = v as f64 * dur;
            app.cmd(Cmd::Seek(t));
            app.time.pos = t;
            app.time_at = app.mono();
            app.ly.touch = -100.0;
        }
        ui.ctx().data_mut(|d| d.remove::<f32>(id));
    }
    let _ = BAR;
}

fn volume(app: &mut App, ui: &Ui, r: Rect, now: f64, big: bool, pal: &Palette) {
    let id = Id::new(("volumen", big));
    let local: Option<(f32, f64)> = ui.ctx().data(|d| d.get_temp(id));
    let v = match local { Some((v, until)) if now < until => v, _ => (app.st.volume / 100.0) as f32 };
    let s = if big {
        w::slider(ui, id.with("s"), r, v, Color32::WHITE, theme::white(0.32), Color32::WHITE, Some(theme::rgba(20, 22, 24, 0.5)), 8.0)
    } else {
        let s = w::slider(ui, id.with("s"), r, v, pal.vivid, theme::white(0.3), Color32::TRANSPARENT, None, 7.0);
        let grow = anim::flag(ui.ctx(), id.with("s").with("t"), s.hovered, 150.0);
        w::ring_thumb(ui.painter(), Pos2::new(r.left() + r.width() * s.value.unwrap_or(v), r.center().y), 6.0 * (1.0 + 0.18 * grow), pal.base, pal.vivid);
        s
    };
    if let Some(nv) = s.value {
        if (nv - v).abs() > 0.001 || s.released {
            ui.ctx().data_mut(|d| d.insert_temp(id, (nv, now + 0.7)));
            app.cmd(Cmd::Volume((nv as f64 * 100.0).round()));
        }
    }
}

pub fn show(app: &mut App, ui: &mut Ui, r: Rect, now: f64, pal: &Palette, black: bool) {
    let p = ui.painter().clone();
    let bg = if black { Color32::BLACK } else { theme::alpha(pal.base, 0.76) };
    p.rect_filled(r, 0.0, bg);
    if black { p.line_segment([r.left_top(), r.right_top()], Stroke::new(1.0, theme::white(0.1))); }
    ui.interact(r, Id::new("barra-fondo"), Sense::click());
    let Some(n) = now_info(app) else { idle(app, ui, r, pal); return };
    if app.now.open && app.now.leaving.is_none() && anim::progress(ui.ctx(), app.now.at, 260.0, 0.0) >= 1.0 { return; }
    let narrow = ui.ctx().content_rect().width() < 900.0;
    let inner = r.shrink2(Vec2::new(if narrow { 12.0 } else { 22.0 }, 0.0));
    let gap = if narrow { 14.0 } else { 28.0 };
    let mid_w = if narrow { (inner.width() * 0.45).max(220.0) } else { (inner.width() - gap * 2.0).clamp(280.0, 640.0) };
    let side = (inner.width() - mid_w - gap * 2.0) / 2.0;
    let left = Rect::from_min_size(inner.min, Vec2::new(side, r.height()));
    let mid = Rect::from_min_size(Pos2::new(left.right() + gap, r.top()), Vec2::new(mid_w, r.height()));
    let right = Rect::from_min_max(Pos2::new(mid.right() + gap, r.top()), inner.max);
    let cr = Rect::from_min_size(Pos2::new(left.left(), r.center().y - 33.0), Vec2::splat(66.0));
    w::shadow(&p, cr, 5.0, 16.0, Vec2::new(0.0, 4.0), theme::black(0.35));
    p.rect_filled(cr, 5.0, theme::white(0.08));
    let ch = w::hit(ui, cr, Id::new("portada-barra"));
    let grow = anim::flag(ui.ctx(), Id::new("portada-barra-g"), ch.hovered(), 300.0);
    if let Some((tex, _)) = app.img.cover(&n.cover, cr.width() * 1.06 * ui.ctx().pixels_per_point()) {
        let k = 1.0 + 0.06 * grow;
        let uw = 1.0 / k;
        let uv = Rect::from_min_max(Pos2::new((1.0 - uw) / 2.0, (1.0 - uw) / 2.0), Pos2::new((1.0 + uw) / 2.0, (1.0 + uw) / 2.0));
        p.add(egui::epaint::RectShape::filled(cr, 5.0, Color32::WHITE).with_texture(tex.id(), uv));
    }
    let open_big = ch.clicked();
    ch.on_hover_text(app.t.get("expand"));
    let wx = cr.right() + 13.0;
    let ww = (left.right() - wx).max(20.0);
    let y0 = r.center().y - 27.0;
    w::text(ui, &p, Pos2::new(wx, y0), &n.title, 14.5, W::Semi, Color32::WHITE, ww, Align2::LEFT_TOP);
    let (_, go_artist) = w::link(ui, Id::new("barra-artista"), Pos2::new(wx, y0 + 20.0), &n.artist, 12.5, W::Regular, theme::white(0.86), theme::white(0.86), ww, !n.artist_id.is_empty());
    let (_, go_album) = w::link(ui, Id::new("barra-album"), Pos2::new(wx, y0 + 37.0), &n.album, 12.5, W::Regular, theme::dim(), theme::dim(), ww, !n.album.is_empty());
    transport(app, ui, Pos2::new(mid.center().x, r.center().y - 12.0), false, pal);
    time_row(app, ui, Rect::from_min_size(Pos2::new(mid.left(), r.center().y + 10.0 - 2.0), Vec2::new(mid.width(), 20.0)), now, false, pal);
    let mut x = right.right();
    let cy = r.center().y;
    let up = w::icon_btn(ui, &mut app.icons, Id::new("subir"), Pos2::new(x - 17.0, cy), 34.0, "up", 18.0, 1.6, Fill::None, Color32::WHITE, None, theme::card2());
    let up_click = up.clicked();
    up.on_hover_text(app.t.get("expand"));
    x -= 38.0;
    let more = w::icon_btn(ui, &mut app.icons, Id::new("mas-barra"), Pos2::new(x - 17.0, cy), 34.0, "dots", 18.0, 2.8, Fill::None, Color32::WHITE, None, theme::card2());
    let more_at = more.clicked().then(|| Pos2::new(more.rect.left(), more.rect.top() - 8.0));
    more.on_hover_text(app.t.get("options"));
    x -= 38.0;
    if !narrow {
        let fav = app.lists.is_liked(&n.id);
        let on = !app.cfg.panel_off;
        let list = w::icon_btn(ui, &mut app.icons, Id::new("panel"), Pos2::new(x - 17.0, cy), 34.0, "list", 18.0, 1.6, Fill::None, if on { Color32::WHITE } else { theme::white(0.55) }, None, theme::card2());
        if list.clicked() {
            app.set_opt("panelOff", serde_json::json!(on));
            if on { app.peek = None; } else { let t = app.tab; app.show_tab(t, now, true); }
        }
        list.on_hover_text(app.t.get("togglePanel"));
        x -= 38.0;
        let vid = Id::new("vol-abierto");
        let was: bool = ui.ctx().data(|d| d.get_temp(vid)).unwrap_or(false);
        let open = anim::to(ui.ctx(), vid.with("a"), if was { 1.0 } else { 0.0 }, 250.0, anim::ease);
        let sw = 86.0 * open;
        let group = Rect::from_min_max(Pos2::new(x - 34.0 - (sw + 12.0) * open, cy - 17.0), Pos2::new(x, cy + 17.0));
        let mc = Pos2::new(group.left() + 17.0, cy);
        let mute = w::icon_btn(ui, &mut app.icons, Id::new("silencio"), mc, 34.0, if app.st.muted { "mute" } else { "sound" }, 18.0, 1.6, Fill::None, Color32::WHITE, None, theme::card2());
        let st = w::icon_btn(ui, &mut app.icons, Id::new("favorita"), Pos2::new(group.left() - 4.0 - 17.0, cy), 34.0, "star", 18.0, 1.6, if fav { Fill::Solid } else { Fill::None }, if fav { pal.accent } else { Color32::WHITE }, None, theme::card2());
        if st.clicked() { app.like(&n.id, now); }
        st.on_hover_text(app.t.get(if fav { "favOff" } else { "favOn" }));
        if mute.clicked() { app.cmd(Cmd::Mute(!app.st.muted)); }
        let hovering = ui.ctx().pointer_hover_pos().map(|pp| group.expand(2.0).contains(pp)).unwrap_or(false) || ui.ctx().is_being_dragged(Id::new(("volumen", false)).with("s"));
        ui.ctx().data_mut(|d| d.insert_temp(vid, hovering));
        mute.on_hover_text(app.t.get("mute"));
        if open > 0.02 {
            let mut vp = ui.new_child(egui::UiBuilder::new().max_rect(group));
            vp.set_opacity(open.min(1.0));
            let sr = Rect::from_min_size(Pos2::new(mc.x + 17.0 + 4.0, cy - 9.0), Vec2::new(sw, 18.0));
            volume(app, &vp, sr, now, false, pal);
        }
    }
    if open_big || up_click { app.open_now(now, cr); }
    if go_artist { app.open_artist(&n.artist_id, now); }
    if go_album { app.open_album(&n.album_id, now); }
    if let Some(pos) = more_at { now_menu(app, &n, pos, now); }
}

fn idle(app: &mut App, ui: &Ui, r: Rect, pal: &Palette) {
    let p = ui.painter().clone();
    let narrow = ui.ctx().content_rect().width() < 900.0;
    let x0 = r.left() + if narrow { 12.0 } else { 22.0 };
    let cr = Rect::from_min_size(Pos2::new(x0, r.center().y - 33.0), Vec2::splat(66.0));
    p.rect_filled(cr, 5.0, theme::white(0.07));
    app.icons.paint(ui.ctx(), &p, "note", Rect::from_center_size(cr.center(), Vec2::splat(30.0)), 1.4, Fill::None, theme::white(0.35));
    let has = !app.ix.songs.is_empty();
    let tx = cr.right() + 13.0;
    let mid = r.center().x;
    let tl = Rect::from_center_size(Pos2::new(mid, r.center().y + 18.0), Vec2::new(((r.width() - 2.0 * x0) * 0.4).clamp(220.0, 560.0), 4.0));
    let tw = (tl.left().min(mid - 120.0) - 20.0 - tx).max(60.0);
    let hint = if has { w::wrapped(ui, app.t.get("idleHint"), 12.0, W::Regular, theme::dim(), tw, 2, Some(16.0)) } else { w::wrapped(ui, "", 12.0, W::Regular, theme::dim(), tw, 1, None) };
    let hh = if has { hint.size().y } else { 0.0 };
    let ty = r.center().y - (20.0 + hh) / 2.0;
    w::text(ui, &p, Pos2::new(tx, ty + 9.0), app.t.get("idleTitle"), 14.5, W::Semi, Color32::WHITE, tw, Align2::LEFT_CENTER);
    if has { p.galley(Pos2::new(tx, ty + 21.0), hint, theme::dim()); }
    let cy = r.center().y - 12.0;
    for (dx, name) in [(-96.0, "shuffle"), (-50.0, "prev"), (50.0, "next"), (96.0, "repeat")] {
        let fill = if matches!(name, "prev" | "next") { Fill::Solid } else { Fill::None };
        app.icons.paint(ui.ctx(), &p, name, Rect::from_center_size(Pos2::new(mid + dx, cy), Vec2::splat(18.0)), 1.6, fill, theme::white(0.25));
    }
    let play = w::icon_btn(ui, &mut app.icons, Id::new("barra-play-todo"), Pos2::new(mid, cy), 42.0, "play", 25.0, 1.6, Fill::Solid, if has { Color32::WHITE } else { theme::white(0.3) }, Some(theme::white(0.08)), if has { theme::alpha(pal.accent, 0.35) } else { theme::white(0.08) });
    if has {
        let go = play.clicked();
        play.on_hover_text(app.t.get("playAllShuffle"));
        if go { let ids = app.ix.songs.to_vec(); app.cmd(Cmd::ShufflePlay(ids)); }
    }
    p.rect_filled(tl, 2.0, theme::white(0.12));
}

fn now_menu(app: &mut App, n: &Now, pos: Pos2, now: f64) {
    let mut items: Vec<(&'static str, MenuAct)> = super::overlay::song_items(app, &n.id).into_iter().filter(|it| !matches!(it.1, MenuAct::PlayNext(_) | MenuAct::Add(_))).collect();
    let left = app.st.sleep_at.map(|at| (at - crate::core::store::now_secs()).max(0.0));
    match (left, app.st.sleep_end) {
        (Some(l), _) => { let m = (l / 60.0).ceil() as u64; let s = app.t.fmt("sleepLeft", &[&format!("{m} min")]); items.push(("@", MenuAct::SleepMenu(s))); }
        (None, true) => { let s = app.t.get("sleepSetEnd").to_string(); items.push(("@", MenuAct::SleepMenu(s))); }
        _ => items.push(("sleep", MenuAct::SleepMenu(String::new()))),
    }
    let sp = app.t.fmt("speedN", &[&super::overlay::speed_label(app.st.speed)]);
    items.push(("@", MenuAct::SpeedMenu(sp)));
    items.push(("mini", MenuAct::Mini));
    super::overlay::open_menu(app, pos, items, None, now);
}

pub fn big(app: &mut App, ui: &mut Ui, full: Rect, now: f64, pal: &Palette, black: bool) {
    let ctx = ui.ctx().clone();
    let Some(n) = now_info(app) else { app.finish_close(now); return };
    let (fade, drop) = match app.now.leaving {
        Some(t0) => {
            let t = anim::ease_in(((now - t0) as f32 / 0.2).clamp(0.0, 1.0));
            if t >= 1.0 {
                app.finish_close(now);
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                return;
            }
            ctx.request_repaint();
            (1.0 - t, 30.0 * t)
        }
        None => (anim::progress(&ctx, app.now.at, 260.0, 0.0), 0.0),
    };
    let mut layer = ui.new_child(egui::UiBuilder::new().max_rect(full).id_salt("vista-grande").layer_id(egui::LayerId::new(egui::Order::Middle, Id::new("capa-grande"))));
    layer.set_opacity(fade);
    let p = layer.painter().clone();
    layer.interact(full, Id::new("grande-fondo"), Sense::click());
    p.rect_filled(full, 0.0, if black { Color32::BLACK } else { pal.base });
    if !black { super::pages::blurred_bg(app, &p, full, &n.cover, now, false); }
    let p = {
        let mut q = p.clone();
        q.set_layer_id(p.layer_id());
        q
    };
    let tf = TSTransform::from_translation(Vec2::new(0.0, drop));
    if drop > 0.0 { ctx.set_transform_layer(p.layer_id(), tf); }
    let drag = layer.interact(Rect::from_min_size(full.min, Vec2::new(full.width() - 130.0, 22.0)), Id::new("arrastrar-grande"), Sense::click_and_drag());
    if drag.drag_started() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
    let vw = full.width();
    let vh = full.height();
    let lx = (vw * 0.034).clamp(20.0, 60.0);
    let down = w::icon_btn(&layer, &mut app.icons, Id::new("bajar"), Pos2::new(full.left() + lx + 20.0, full.top() + 26.0 + 20.0), 40.0, "down", 20.0, 1.6, Fill::None, Color32::WHITE, None, theme::card2());
    let close = down.clicked();
    down.on_hover_text(app.t.get("back"));
    let narrow = vw < 900.0;
    let lyrics = app.tab == Tab::Lyrics;
    let np = if app.bare { 0.0 } else if lyrics { (vw * 0.5).min(1000.0) } else { (vw * 0.36).min(520.0) };
    let ng = (vw * 0.026).clamp(20.0, 48.0);
    let cv_mid = if app.bare { vw * 0.6 } else if lyrics { vw * 0.36 } else { vw * 0.42 };
    let cv_max = if app.bare { 760.0 } else if lyrics { 640.0 } else { 700.0 };
    let cv = (vh - 390.0).min(cv_mid).clamp(180.0, cv_max);
    let boxr = if narrow {
        Rect::from_min_max(Pos2::new(full.left() + 20.0, full.bottom() - 14.0 - 272.0), Pos2::new(full.right() - 20.0, full.bottom() - 14.0))
    } else {
        Rect::from_min_max(Pos2::new(full.left(), full.top() + 72.0), Pos2::new(full.right() - if app.bare { 0.0 } else { np + ng }, full.bottom() - 28.0))
    };
    let (cover_r, col) = if narrow {
        let c = Rect::from_min_size(boxr.min, Vec2::splat(84.0));
        (c, Rect::from_min_max(Pos2::new(boxr.left(), boxr.top()), boxr.max))
    } else {
        let info_h = 20.0 + 34.0 + 25.0 + 20.0 + 19.0 + 16.0;
        let col_h = cv + info_h + 20.0 + 10.0 + 66.0 + 10.0 + 40.0;
        let top = boxr.center().y - col_h / 2.0;
        let c = Rect::from_min_size(Pos2::new(boxr.center().x - cv / 2.0, top), Vec2::splat(cv));
        (c, Rect::from_min_max(Pos2::new(c.left(), top), Pos2::new(c.right(), top + col_h)))
    };
    let steps: [f32; 4] = std::array::from_fn(|i| if app.now.leaving.is_some() { 1.0 } else { anim::out(anim::progress(&ctx, app.now.at, 380.0, 60.0 + i as f32 * 35.0)) });
    let enter = |i: usize| -> f32 { 22.0 * (1.0 - steps[i]) };
    let ent_a = |i: usize| -> f32 { steps[i] };
    let grow_t = if app.now.leaving.is_some() || app.now.from == Rect::NOTHING { 1.0 } else { anim::bezier(0.2, 0.9, 0.3, 1.0, anim::progress(&ctx, app.now.at, 460.0, 0.0)) };
    let shown_cover = if grow_t < 1.0 {
        let f = app.now.from;
        Rect::from_min_size(f.min.lerp(cover_r.min, grow_t), Vec2::splat(f.width() + (cover_r.width() - f.width()) * grow_t))
    } else { cover_r };
    let radius = if narrow { 6.0 } else { 10.0 } * (shown_cover.width() / cover_r.width());
    w::shadow(&p, shown_cover, radius, 60.0, Vec2::new(0.0, 22.0), theme::black(0.45));
    let tex = app.img.cover(&n.cover, cover_r.width() * ctx.pixels_per_point()).map(|t| t.0);
    match tex {
        Some(t) => { p.add(egui::epaint::RectShape::filled(shown_cover, radius, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)))); }
        None => { p.rect_filled(shown_cover, radius, theme::white(0.06)); }
    }
    let (ix, iw, iy) = if narrow { (cover_r.right() + 14.0, col.right() - cover_r.right() - 14.0, cover_r.top()) } else { (col.left(), col.width(), cover_r.bottom() + 20.0) };
    let title_size = (vw * 0.015).clamp(19.0, 27.0);
    let mut sub = layer.new_child(egui::UiBuilder::new().max_rect(full));
    sub.set_opacity(ent_a(0));
    let dy = enter(0);
    let sp = sub.painter().clone();
    let more_w = 40.0 * 2.0;
    w::text(&sub, &sp, Pos2::new(ix, iy + dy), &n.title, title_size, W::Bold, Color32::WHITE, iw - more_w - 12.0, Align2::LEFT_TOP);
    let ay = iy + dy + title_size * 1.25 + 3.0;
    let (_, go_artist) = w::link(&sub, Id::new("grande-artista"), Pos2::new(ix, ay), &n.artist, 16.5, W::Italic, Color32::WHITE, Color32::WHITE, iw - more_w - 12.0, !n.artist_id.is_empty());
    let album_label = if n.album.is_empty() { app.t.get("noAlbum2").to_string() } else { n.album.clone() };
    let (_, go_album) = w::link(&sub, Id::new("grande-album"), Pos2::new(ix, ay + 24.0), &album_label, 15.0, W::Regular, theme::white(0.88), theme::white(0.88), iw - more_w - 12.0, !n.album.is_empty());
    w::text(&sub, &sp, Pos2::new(ix, ay + 24.0 + 20.0 + 4.0), &n.quality, 12.0, W::Regular, theme::white(0.7), iw - more_w - 12.0, Align2::LEFT_TOP);
    let more = w::icon_btn(&sub, &mut app.icons, Id::new("grande-mas"), Pos2::new(ix + iw - 20.0, iy + dy + 34.0), 40.0, "dots", 20.0, 2.8, Fill::None, Color32::WHITE, None, theme::card2());
    let fav = app.lists.is_liked(&n.id);
    let st = w::icon_btn(&sub, &mut app.icons, Id::new("grande-favorita"), Pos2::new(ix + iw - 20.0 - 42.0, iy + dy + 34.0), 40.0, "star", 20.0, 1.6, if fav { Fill::Solid } else { Fill::None }, if fav { pal.accent } else { Color32::WHITE }, None, theme::card2());
    if st.clicked() { app.like(&n.id, now); }
    let more_at = more.clicked().then(|| Pos2::new(more.rect.left(), more.rect.bottom()));
    let mut y = if narrow { cover_r.bottom() + 14.0 } else { iy + 34.0 + 25.0 + 20.0 + 19.0 + 16.0 };
    {
        let mut u = layer.new_child(egui::UiBuilder::new().max_rect(full));
        u.set_opacity(ent_a(1));
        let dy = enter(1);
        time_row(app, &u, Rect::from_min_size(Pos2::new(col.left(), y + dy), Vec2::new(col.width(), 20.0)), now, true, pal);
    }
    y += 20.0 + 10.0;
    {
        let mut u = layer.new_child(egui::UiBuilder::new().max_rect(full));
        u.set_opacity(ent_a(2));
        let dy = enter(2);
        transport(app, &u, Pos2::new(col.center().x, y + 33.0 + dy), true, pal);
    }
    y += 66.0 + 10.0;
    let full_click;
    {
        let mut u = layer.new_child(egui::UiBuilder::new().max_rect(full));
        u.set_opacity(ent_a(3));
        let dy = enter(3);
        let cy = y + 20.0 + dy;
        let mute = w::icon_btn(&u, &mut app.icons, Id::new("grande-silencio"), Pos2::new(col.left() + 20.0, cy), 40.0, if app.st.muted { "mute" } else { "sound" }, 20.0, 1.6, Fill::None, Color32::WHITE, None, theme::card2());
        if mute.clicked() { app.cmd(Cmd::Mute(!app.st.muted)); }
        let fb = w::icon_btn(&u, &mut app.icons, Id::new("grande-completa"), Pos2::new(col.right() - 20.0, cy), 40.0, "full", 20.0, 1.6, Fill::None, Color32::WHITE, None, theme::card2());
        full_click = fb.clicked();
        fb.on_hover_text(app.t.get("full"));
        let sr = Rect::from_min_max(Pos2::new(col.left() + 46.0, cy - 8.0), Pos2::new(col.right() - 40.0 - 6.0 - 8.0, cy + 8.0));
        volume(app, &u, sr, now, true, pal);
    }
    let panel_r = if narrow {
        Rect::from_min_max(Pos2::new(full.left() + 20.0, full.top() + 80.0), Pos2::new(full.right() - 20.0, full.bottom() - 286.0))
    } else if app.bare {
        let w0 = 260.0;
        Rect::from_min_max(Pos2::new(full.right() - ng - w0, full.top() + 44.0), Pos2::new(full.right() - ng, full.top() + 44.0 + 40.0))
    } else {
        Rect::from_min_max(Pos2::new(full.right() - ng - np, full.top() + 44.0), Pos2::new(full.right() - ng, full.bottom() - 32.0))
    };
    {
        let t = if app.now.leaving.is_some() { 1.0 } else { anim::out(anim::progress(&ctx, app.now.at, 440.0, 60.0)) };
        let mut u = layer.new_child(egui::UiBuilder::new().max_rect(panel_r.translate(Vec2::new(0.0, 34.0 * (1.0 - t)))).id_salt("panel-grande"));
        u.set_opacity(t);
        super::panel::show(app, &mut u, panel_r.translate(Vec2::new(0.0, 34.0 * (1.0 - t))), now, pal, true);
    }
    if drop <= 0.0 { ctx.set_transform_layer(p.layer_id(), TSTransform::IDENTITY); }
    if close { app.close_now(now, false); }
    if full_click { let f = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)); ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!f)); }
    if go_artist { let id = n.artist_id.clone(); app.close_now(now, true); app.open_artist(&id, now); }
    if go_album { let id = n.album_id.clone(); app.close_now(now, true); app.open_album(&id, now); }
    if let Some(pos) = more_at { now_menu(app, &n, pos, now); }
    let _ = Icons::default;
}

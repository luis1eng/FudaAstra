use super::anim;
use super::app::{App, Menu, MenuAct, Page, Peek, Prompt, PromptKind, BAR};
use super::icons::Fill;
use super::theme::{self, Palette};
use super::widgets::{self as w, W};
use crate::core::player::Cmd;
use egui::emath::TSTransform;
use egui::{Align2, Color32, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use std::sync::Arc;

pub fn open_menu(app: &mut App, pos: Pos2, items: Vec<(&'static str, MenuAct)>, row: Option<String>, now: f64) {
    app.peek_hold = std::mem::take(&mut app.keep_peek) && app.peek.is_some() && !items.is_empty();
    if !app.peek_hold { app.peek = None; }
    app.pending = None;
    if items.is_empty() { app.menu = None; return; }
    app.last_menu_pos = pos;
    app.menu = Some(Menu { pos, at: now, items, row });
}

pub fn run_act(app: &mut App, a: MenuAct, now: f64) { run(app, a, now) }

pub fn song_items(app: &App, tid: &str) -> Vec<(&'static str, MenuAct)> {
    let Some(t) = app.track(tid) else { return vec![] };
    let mut items: Vec<(&'static str, MenuAct)> = vec![
        ("mNext", MenuAct::PlayNext(tid.to_string())),
        ("mAdd", MenuAct::Add(tid.to_string())),
        ("mAddPl", MenuAct::ToPlaylist(Arc::new(vec![tid.to_string()]))),
        (if app.lists.is_liked(tid) { "favOff" } else { "favOn" }, MenuAct::Like(tid.to_string())),
    ];
    if !t.album.is_empty() && !matches!(&app.page, Page::Album(a) if *a == t.album_id) { items.push(("openAlbum", MenuAct::Album(t.album_id.clone()))); }
    if let Some(a) = t.artist_ids.first() { if !matches!(&app.page, Page::Artist(x) if x == a) { items.push(("mArtist", MenuAct::Artist(a.clone()))); } }
    if crate::core::tags::can_edit(&t.path) { items.push(("editTags", MenuAct::EditTags(Arc::new(vec![tid.to_string()])))); }
    items.push(("showFile", MenuAct::ShowFile(tid.to_string())));
    items
}

pub fn speed_label(v: f64) -> String {
    format!("{}×", (v * 100.0).round() / 100.0)
}

fn export_m3u(app: &mut App, id: &str, now: f64) {
    let name = app.playlist_name(id);
    let safe: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let title = app.t.get("m3uExport").to_string();
    let Some(f) = rfd::FileDialog::new().set_title(&title).set_file_name(format!("{safe}.m3u8")).add_filter("M3U", &["m3u8", "m3u"]).save_file() else { return };
    let ids = app.playlist_tracks(id);
    let songs: Vec<(f64, String, String)> = ids.iter().filter_map(|t| app.track(t)).map(|t| (t.duration, format!("{} - {}", app.artist_name(t), t.title), t.path.clone())).collect();
    let s = match crate::core::lists::write_m3u(&f, &songs) { Ok(()) => app.t.fmt("m3uExported", &[&name]), Err(_) => app.t.get("m3uFailed").to_string() };
    app.toast(s, now);
}

pub fn import_m3u(app: &mut App, now: f64) {
    let title = app.t.get("m3uImport").to_string();
    let Some(f) = rfd::FileDialog::new().set_title(&title).add_filter("M3U", &["m3u8", "m3u"]).pick_file() else { return };
    let paths = crate::core::lists::read_m3u(&f);
    let by_path: std::collections::HashMap<String, &str> = app.lib.tracks.iter().map(|t| (crate::core::lists::path_key(&t.path), t.id.as_str())).collect();
    let ids: Vec<String> = paths.iter().filter_map(|p| by_path.get(&crate::core::lists::path_key(&crate::core::library::path_str(p))).map(|s| s.to_string())).collect();
    let missing = paths.len() - ids.len();
    if ids.is_empty() { let s = app.t.get("m3uNone").to_string(); app.toast(s, now); return; }
    let name = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = crate::core::lists::clean_name(&name);
    let name = if name.is_empty() { app.t.get("playlists").to_string() } else { name };
    let Some(pid) = app.lists.create(&name, &ids) else { return };
    let mut s = app.t.fmt("m3uImported", &[&name, &ids.len().to_string()]);
    if missing > 0 { s = format!("{s}. {}", app.t.fmt("m3uMissing", &[&missing.to_string()])); }
    app.toast(s, now);
    app.go(Page::Playlist(pid), now);
}

fn run(app: &mut App, a: MenuAct, now: f64) {
    match a {
        MenuAct::SleepMenu(_) => {
            let pos = app.menu.as_ref().map(|m| m.pos).unwrap_or(app.last_menu_pos);
            let mut items: Vec<(&'static str, MenuAct)> = [15u32, 30, 45, 60, 90].iter().map(|&m| ("@", MenuAct::Sleep(m, app.t.fmt("sleepMin", &[&m.to_string()])))).collect();
            items.push(("sleepEnd", MenuAct::Sleep(u32::MAX, String::new())));
            if app.st.sleep_at.is_some() || app.st.sleep_end { items.push(("sleepOff", MenuAct::Sleep(0, String::new()))); }
            open_menu(app, pos, items, None, now);
        }
        MenuAct::Sleep(m, _) => {
            app.cmd(Cmd::Sleep(m));
            let s = match m { 0 => app.t.get("sleepCancel").to_string(), u32::MAX => app.t.get("sleepSetEnd").to_string(), m => app.t.fmt("sleepSet", &[&m.to_string()]) };
            app.toast(s, now);
        }
        MenuAct::Mini => app.set_mini(true),
        MenuAct::SpeedMenu(_) => {
            let pos = app.menu.as_ref().map(|m| m.pos).unwrap_or(app.last_menu_pos);
            let items = [50u32, 75, 100, 125, 150, 200].iter().map(|&v| ("@", MenuAct::Speed(v, speed_label(v as f64 / 100.0)))).collect();
            open_menu(app, pos, items, None, now);
        }
        MenuAct::Speed(v, _) => app.cmd(Cmd::Speed(v as f64 / 100.0)),
        MenuAct::EditTags(ids) => super::editor::open(app, &ids, now),
        MenuAct::ExportM3u(id) => export_m3u(app, &id, now),
        MenuAct::MixPlay(k) => {
            if k < app.mix.ids.len() {
                let base = app.queue.len();
                app.mix.added = app.mix.key.clone();
                app.cmd(Cmd::AddMany(app.mix.ids.clone(), false));
                app.cmd(Cmd::Index(base + k));
            }
        }
        MenuAct::Play(ids, i) => app.play_list(&ids, i),
        MenuAct::Index(i) => app.cmd(Cmd::Index(i)),
        MenuAct::Move(a, b) => app.cmd(Cmd::Move(a, b)),
        MenuAct::Remove(i) => app.cmd(Cmd::Remove(i)),
        MenuAct::PlayNext(id) => app.add_many(&Arc::new(vec![id]), true, now),
        MenuAct::Add(id) => app.add_many(&Arc::new(vec![id]), false, now),
        MenuAct::Album(id) => { app.close_now(now, true); app.open_album(&id, now); }
        MenuAct::Artist(id) => { app.close_now(now, true); app.open_artist(&id, now); }
        MenuAct::Shuffle(ids) => if !ids.is_empty() { app.cmd(Cmd::ShufflePlay(ids.to_vec())) },
        MenuAct::Many(ids, next) => app.add_many(&ids, next, now),
        MenuAct::Like(id) => app.like(&id, now),
        MenuAct::ShowFile(id) => app.show_file(&id, now),
        MenuAct::Sort(songs, mode) => app.set_opt(if songs { "sortSongs" } else { "sortAlbums" }, serde_json::json!(mode)),
        MenuAct::ToPlaylist(ids) => {
            let pos = app.menu.as_ref().map(|m| m.pos).unwrap_or(app.last_menu_pos);
            let mut lists: Vec<(u64, String, String)> = app.lists.playlists.iter().map(|p| (p.changed, p.id.clone(), p.name.clone())).collect();
            lists.sort_by(|a, b| b.0.cmp(&a.0));
            let mut items: Vec<(&'static str, MenuAct)> = vec![("newPl", MenuAct::NewPlaylist(ids.clone()))];
            items.extend(lists.into_iter().take(10).map(|(_, id, name)| ("@", MenuAct::PlAdd(id, name, ids.clone()))));
            open_menu(app, pos, items, None, now);
        }
        MenuAct::PlAdd(id, name, ids) => {
            let n = app.lists.add(&id, &ids);
            let s = if n == 0 { app.t.fmt("alreadyIn", &[&name]) } else { app.t.fmt("addedTo", &[&name, &n.to_string()]) };
            app.toast(s, now);
        }
        MenuAct::NewPlaylist(ids) => app.prompt = Some(Prompt { kind: PromptKind::New(ids), text: String::new(), at: now }),
        MenuAct::RenamePl(id) => { let t = app.playlist_name(&id); app.prompt = Some(Prompt { kind: PromptKind::Rename(id), text: t, at: now }); }
        MenuAct::DeletePl(id) => app.prompt = Some(Prompt { kind: PromptKind::Delete(id), text: String::new(), at: now }),
        MenuAct::PlRemove(id, i, t) => { app.lists.remove(&id, i, &t); }
        MenuAct::PlMove(id, a, b) => { app.lists.move_track(&id, a, b); }
        MenuAct::ClearQueue => { app.cmd(Cmd::Clear); let s = app.t.get("queueCleared").to_string(); app.toast(s, now); }
        MenuAct::SaveQueue => {
            let ids = app.queue.clone();
            app.prompt = Some(Prompt { kind: PromptKind::New(ids), text: app.t.get("queueName").to_string(), at: now });
        }
    }
}

fn prompt(app: &mut App, ui: &mut Ui, full: Rect, now: f64, pal: &Palette, black: bool) {
    let Some(pr) = &app.prompt else { return };
    let ctx = ui.ctx().clone();
    let t = anim::out(anim::progress(&ctx, pr.at, 180.0, 0.0));
    let layer = egui::LayerId::new(egui::Order::Foreground, Id::new("ventanita"));
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(full).layer_id(layer).id_salt("ventanita-ui"));
    u.set_opacity(t);
    let p = u.painter().clone();
    p.rect_filled(full, 0.0, theme::black(0.45));
    u.interact(full, Id::new("ventanita-fondo"), Sense::click());
    if matches!(pr.kind, PromptKind::Tags(_)) { return super::editor::show(app, &mut u, full, now, pal, black, t); }
    let del = matches!(pr.kind, PromptKind::Delete(_));
    let (title, body) = match &pr.kind {
        PromptKind::New(_) => (app.t.get("newPl").to_string(), String::new()),
        PromptKind::Rename(_) => (app.t.get("renamePl").to_string(), String::new()),
        PromptKind::Delete(id) => (app.t.get("deletePl").to_string(), app.t.fmt("deleteAsk", &[&app.playlist_name(id)])),
        PromptKind::Tags(_) => return,
    };
    let wdt = 380.0;
    let body_g = (!body.is_empty()).then(|| w::wrapped(&u, &body, 14.0, W::Regular, theme::white(0.85), wdt - 40.0, 4, Some(20.0)));
    let body_h = body_g.as_ref().map(|g| g.size().y + 14.0).unwrap_or(0.0);
    let h = 20.0 + 26.0 + 14.0 + if del { 0.0 } else { 44.0 + 18.0 } + body_h + 34.0 + 20.0;
    let r = Rect::from_center_size(full.center() - Vec2::new(0.0, 40.0 * (1.0 - t) - 0.0), Vec2::new(wdt, h));
    w::panel_box(&p, r, 12.0, super::overlay::box_fill(pal, black));
    u.interact(r, Id::new("ventanita-caja"), Sense::click());
    let mut y = r.top() + 20.0;
    w::text(&u, &p, Pos2::new(r.left() + 20.0, y + 13.0), &title, 18.0, W::Bold, Color32::WHITE, wdt - 40.0, Align2::LEFT_CENTER);
    y += 26.0 + 14.0;
    if let Some(g) = body_g { p.galley(Pos2::new(r.left() + 20.0, y), g, Color32::WHITE); y += body_h; }
    let mut enter = false;
    if !del {
        let fr = Rect::from_min_size(Pos2::new(r.left() + 20.0, y), Vec2::new(wdt - 40.0, 44.0));
        p.rect(fr, 8.0, theme::black(0.25), Stroke::new(1.0, theme::alpha(pal.accent, 0.8)), StrokeKind::Inside);
        let text = &mut app.prompt.as_mut().unwrap().text;
        let mut cu = u.new_child(egui::UiBuilder::new().max_rect(fr.shrink2(Vec2::new(12.0, 10.0))));
        let te = egui::TextEdit::singleline(text).id(Id::new("nombre-playlist")).frame(egui::Frame::NONE).font(w::font(15.0, W::Regular))
            .text_color(Color32::WHITE).hint_text(app.t.get("plNameHint")).char_limit(120).desired_width(fr.width() - 24.0);
        let resp = cu.add(te);
        enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
        if !resp.has_focus() && !enter { resp.request_focus(); }
        y += 44.0 + 18.0;
    }
    let ok_label = app.t.get(match app.prompt.as_ref().map(|p| &p.kind) { Some(PromptKind::Delete(_)) => "delete", Some(PromptKind::New(_)) => "create", _ => "save" }).to_string();
    let cancel = app.t.get("cancel").to_string();
    let ow = w::mini_width(&u, &ok_label, true);
    let cw = w::mini_width(&u, &cancel, false);
    let okp = Pos2::new(r.right() - 20.0 - ow, y);
    let ok = w::mini(&u, Id::new("ventanita-ok"), okp, &ok_label, true, pal.accent).clicked() || enter;
    let no = w::mini(&u, Id::new("ventanita-no"), Pos2::new(okp.x - 8.0 - cw, y), &cancel, false, pal.accent).clicked();
    let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().map(|pp| !r.contains(pp)).unwrap_or(false)) && now - app.prompt.as_ref().map(|p| p.at).unwrap_or(0.0) > 0.2;
    if no || outside { app.prompt = None; return; }
    if !ok { return; }
    let Some(pr) = app.prompt.take() else { return };
    match pr.kind {
        PromptKind::New(ids) => {
            let name = crate::core::lists::clean_name(&pr.text);
            if name.is_empty() { app.prompt = Some(Prompt { kind: PromptKind::New(ids), text: pr.text, at: pr.at }); return; }
            if let Some(id) = app.lists.create(&name, &ids) {
                let s = if ids.is_empty() { app.t.fmt("plCreated", &[&name]) } else { app.t.fmt("addedTo", &[&name, &app.lists.get(&id).map(|p| p.tracks.len()).unwrap_or(0).to_string()]) };
                app.toast(s, now);
                if ids.is_empty() { app.go(Page::Playlist(id), now); }
            }
        }
        PromptKind::Rename(id) => { if !app.lists.rename(&id, &pr.text) { app.prompt = Some(Prompt { kind: PromptKind::Rename(id), text: pr.text, at: pr.at }); } }
        PromptKind::Delete(id) => {
            let name = app.playlist_name(&id);
            if app.lists.delete(&id) {
                let s = app.t.fmt("deletedPl", &[&name]);
                app.toast(s, now);
                if app.page == Page::Playlist(id) { app.go_back(now); if matches!(app.page, Page::Playlist(_)) { app.page = Page::Playlists; } }
            }
        }
        PromptKind::Tags(_) => {}
    }
}

pub fn box_fill(pal: &Palette, black: bool) -> Color32 {
    if black { Color32::from_rgb(0x16, 0x16, 0x16) } else { theme::mix(pal.deep[0], pal.base, 0.45) }
}

pub fn show(app: &mut App, ui: &mut Ui, full: Rect, now: f64, pal: &Palette, black: bool, panel_w: f32) {
    let ctx = ui.ctx().clone();
    if ctx.input(|i| i.pointer.button_released(egui::PointerButton::Extra1)) { app.go_back(now); }
    peek(app, ui, full, now, panel_w);
    menu(app, ui, full, now, pal, black);
    toast(app, ui, full, now, pal, black, panel_w);
    prompt(app, ui, full, now, pal, black);
    if app.settings { super::settings::show(app, ui, full, now, pal, black); }
}

fn menu(app: &mut App, ui: &mut Ui, full: Rect, now: f64, pal: &Palette, black: bool) {
    let Some(m) = &app.menu else { return };
    let labels: Vec<String> = m.items.iter().map(|(k, a)| if *k == "@" { a.label().unwrap_or("").to_string() } else { app.t.get(k).to_string() }).collect();
    let width = labels.iter().map(|l| w::galley(ui, l, 14.0, W::Regular, Color32::WHITE, 400.0).size().x + 24.0).fold(210.0, f32::max) + 12.0;
    let height = labels.len() as f32 * 38.0 + 12.0;
    let x = m.pos.x.min(full.right() - width - 8.0).max(8.0);
    let y = m.pos.y.min(full.bottom() - height - 8.0).max(8.0);
    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, height));
    let t = anim::out(anim::progress(&ui.ctx().clone(), m.at, 160.0, 0.0));
    let mu = ui.new_child(egui::UiBuilder::new().max_rect(full).layer_id(egui::LayerId::new(egui::Order::Tooltip, Id::new("capa-menu"))).id_salt("menu-ui"));
    let ui = &mu;
    let mut p = ui.painter().clone();
    p.multiply_opacity(t);
    let sc = 0.95 + 0.05 * t;
    let tf = TSTransform::new(Vec2::new(r.center().x * (1.0 - sc), r.center().y * (1.0 - sc)), sc);
    let rr = tf * r;
    w::panel_box(&p, rr, 10.0, box_fill(pal, black));
    ui.interact(rr, Id::new("menu-fondo"), Sense::click());
    let mut chosen = None;
    for (i, l) in labels.iter().enumerate() {
        let ir = tf * Rect::from_min_size(Pos2::new(r.left() + 6.0, r.top() + 6.0 + i as f32 * 38.0), Vec2::new(width - 12.0, 38.0));
        let h = w::hit(ui, ir, Id::new(("menu", i)));
        if h.hovered() { p.rect_filled(ir, 6.0, theme::card2()); }
        w::text(ui, &p, Pos2::new(ir.left() + 12.0, ir.center().y), l, 14.0 * sc, W::Regular, Color32::WHITE, ir.width(), Align2::LEFT_CENTER);
        if h.clicked() { chosen = Some(i); }
    }
    let pressed_outside = ui.ctx().input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().map(|pp| !rr.contains(pp)).unwrap_or(false));
    if let Some(i) = chosen {
        let a = app.menu.take().map(|m| m.items[i].1.clone());
        if let Some(a) = a { run(app, a, now); }
    } else if pressed_outside && now - app.menu.as_ref().map(|m| m.at).unwrap_or(0.0) > 0.05 {
        app.menu = None;
    }
}

fn toast(app: &mut App, ui: &Ui, full: Rect, now: f64, pal: &Palette, black: bool, panel_w: f32) {
    let Some((msg, at)) = app.toast.clone() else { return };
    let age = now - at;
    if age > 5.5 + 0.25 { app.toast = None; return; }
    let t = if age < 0.25 { (age / 0.25) as f32 } else if age > 5.5 { 1.0 - ((age - 5.5) / 0.25) as f32 } else { 1.0 };
    let t = anim::ease(t.clamp(0.0, 1.0));
    ui.ctx().request_repaint();
    let g = w::wrapped(ui, &msg, 13.5, W::Regular, Color32::WHITE, 420.0 - 28.0, 6, Some(19.0));
    let size = g.size() + Vec2::new(28.0, 22.0);
    let right = if app.now.open { 20.0 } else { panel_w + 20.0 };
    let r = Rect::from_min_size(Pos2::new(full.right() - right - size.x, full.bottom() - BAR - 14.0 - size.y + 8.0 * (1.0 - t)), size);
    let mut p = ui.painter().clone();
    p.multiply_opacity(t);
    w::panel_box(&p, r, 10.0, box_fill(pal, black));
    p.galley(r.min + Vec2::new(14.0, 11.0), g, Color32::WHITE);
}

struct PeekData {
    album: bool,
    key: String,
    title: String,
    by: String,
    by_id: Option<String>,
    tag: String,
    cover: String,
    ids: Arc<Vec<String>>,
    facts: Vec<(String, String)>,
    rows: Vec<(String, String, String)>,
}

fn read(app: &App, key: &str) -> Option<std::rc::Rc<PeekData>> {
    app.ix.memo("carta", &format!("{key}|{}", app.t.lang), || build(app, key))
}

fn build(app: &App, key: &str) -> Option<PeekData> {
    let (kind, id) = key.split_once(':')?;
    if kind == "album" {
        let a = app.album(id)?;
        let ids: Arc<Vec<String>> = Arc::new(a.tracks.iter().map(|&t| app.lib.tracks[t].id.clone()).collect());
        let mut facts = vec![];
        if a.year > 0 { facts.push((a.year.to_string(), app.t.get("year").to_string())); }
        facts.push((a.tracks.len().to_string(), app.t.get(if a.tracks.len() == 1 { "song1" } else { "songN" }).to_string()));
        let len = w::total(app.album_secs(a));
        if !len.is_empty() { facts.push((len, app.t.get("duration").to_string())); }
        let kind = if a.kind.is_empty() { app.t.get("albumKind").to_string() } else { let mut c = a.kind.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
        facts.push((kind, app.t.get("type").to_string()));
        let rows = a.tracks.iter().map(|&t| {
            let t = &app.lib.tracks[t];
            let who = if !a.artist.is_empty() && t.artist == a.artist { String::new() } else { app.artist_name(t) };
            (t.title.clone(), who, if t.duration > 0.0 { w::clock(t.duration) } else { String::new() })
        }).collect();
        let by_id = if a.artist.is_empty() { None } else { app.artist_of(&a.artist) };
        Some(PeekData { album: true, key: id.to_string(), title: a.title.clone(), by: app.album_artist(a), by_id, tag: String::new(), cover: a.cover.clone(), ids, facts, rows })
    } else {
        let &ri = app.ix.artist.get(id)?;
        let r = &app.lib.artists[ri];
        let mut albums: Vec<usize> = r.albums.iter().filter_map(|x| app.ix.album.get(x).copied()).collect();
        albums.sort_by(|&x, &y| app.lib.albums[y].year.cmp(&app.lib.albums[x].year));
        let tracks: Vec<usize> = albums.iter().flat_map(|&a| app.lib.albums[a].tracks.iter().copied()).filter(|&t| app.lib.tracks[t].artist_ids.iter().any(|x| x == id)).collect();
        if tracks.is_empty() { return None; }
        let ids = Arc::new(tracks.iter().map(|&t| app.lib.tracks[t].id.clone()).collect());
        let cover = albums.iter().map(|&a| app.lib.albums[a].cover.clone()).find(|c| !c.is_empty()).unwrap_or_default();
        let n = albums.len();
        let tag = [if n == 1 { app.t.get("album1").to_string() } else { app.t.fmt("albumsN", &[&n.to_string()]) }, app.tracks_n(tracks.len())].join(" · ");
        let rows = tracks.iter().map(|&t| { let t = &app.lib.tracks[t]; (t.title.clone(), t.album.clone(), if t.duration > 0.0 { w::clock(t.duration) } else { String::new() }) }).collect();
        Some(PeekData { album: false, key: id.to_string(), title: r.name.clone(), by: String::new(), by_id: None, tag, cover, ids, facts: vec![], rows })
    }
}

const OPEN_MS: f32 = 420.0;
const CLOSE_S: f64 = 0.16;

/// The cover's color bar under the card's cover, and the gap after it
const STRIP: f32 = 8.0 + 9.0;

fn reopen(p: &mut super::app::Peek, now: f64) {
    let Some(l) = p.leave_at.take() else { return };
    let curve = |t: f32| anim::bezier(0.2, 0.9, 0.3, 1.0, t);
    let open = curve(((now - p.at) as f32 * 1000.0 / OPEN_MS).clamp(0.0, 1.0));
    let k = open.min(1.0 - anim::ease_in(((now - l) / CLOSE_S).clamp(0.0, 1.0) as f32));
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..20 { let m = (lo + hi) / 2.0; if curve(m) < k { lo = m } else { hi = m } }
    p.at = now - (lo * OPEN_MS / 1000.0) as f64;
}

fn peek(app: &mut App, ui: &mut Ui, full: Rect, now: f64, panel_w: f32) {
    let ctx = ui.ctx().clone();
    let pointer = ctx.pointer_hover_pos();
    let hover = app.hover.take();
    if app.menu.is_none() { app.peek_hold = false; }
    let frozen = app.peek_hold && app.menu.is_some() && app.peek.is_some();
    if app.now.open || app.settings || (app.menu.is_some() && !frozen) || !ctx.input(|i| i.pointer.has_pointer()) {
        app.peek = None;
        app.pending = None;
        app.peek_hold = false;
        return;
    }
    if frozen {
        app.pending = None;
        if let Some(p) = &mut app.peek { reopen(p, now); }
    }
    let over = frozen || app.peek.as_ref().map(|p| pointer.map(|pp| p.rect.contains(pp)).unwrap_or(false)).unwrap_or(false);
    let same = matches!((&hover, &app.peek), (Some(h), Some(p)) if h.key == p.key);
    if over || same {
        app.pending = None;
        if let Some(p) = &mut app.peek { reopen(p, now); }
    } else {
        if let Some(p) = &mut app.peek { if p.leave_at.is_none() { p.leave_at = Some(now); } }
        match hover {
            Some(h) => {
                if app.pending.as_ref().map(|x| x.0.key != h.key).unwrap_or(true) { app.pending = Some((h, now)); } else if let Some(pd) = &mut app.pending { pd.0.rect = h.rect; pd.0.pic = h.pic; }
            }
            None => app.pending = None,
        }
    }
    if let Some(p) = &app.peek { if let Some(l) = p.leave_at { if now - l > CLOSE_S { app.peek = None; } else { ctx.request_repaint(); } } }
    if let Some((h, since)) = app.pending.clone() {
        let wait = if app.peek.is_none() { 0.12 } else { 0.09 };
        if now - since >= wait {
            if read(app, &h.key).is_some() {
                app.peek = Some(Peek { key: h.key.clone(), tile: h.rect, pic: h.pic, at: now, leave_at: None, rect: Rect::NOTHING, scroll: 0.0 });
            }
            app.pending = None;
        } else {
            if let Some(d) = read(app, &h.key) { let _ = app.img.palette(&d.cover); let _ = app.img.cover(&d.cover, 266.0 * ctx.pixels_per_point()); }
            ctx.request_repaint();
        }
    }
    let Some(pk) = &app.peek else { return };
    let Some(d) = read(app, &pk.key) else { app.peek = None; return };
    let pal = app.img.palette(&d.cover).unwrap_or_default();
    let vh = full.height();
    let wdt = 284.0;
    let art_h = if d.album { (vh * 0.31).min(264.0) } else { (vh * 0.28).min(230.0) };
    let tg = w::wrapped(ui, &d.title, 17.0, W::Bold, Color32::WHITE, wdt - 18.0 - 12.0, 4, Some(20.7));
    let th = tg.size().y;
    let name_h = 12.0 + if d.album { 0.0 } else { 18.0 } + th + 4.0 + 44.0 + 4.0;
    let facts_h = if d.album { 10.0 + 34.0 + 10.0 } else { 3.0 + 17.0 + 8.0 };
    let list_full = d.rows.iter().map(|r| if r.1.is_empty() { 28.0 } else { 43.0 }).sum::<f32>() + 8.0;
    let fixed = 9.0 + art_h + 9.0 + STRIP + 4.0 + name_h + facts_h + 9.0;
    let max_h = (vh - 176.0).min(640.0);
    let list_h = list_full.min((max_h - fixed).max(84.0)).max(84.0_f32.min(list_full));
    let h = fixed + list_h;
    let edge = if panel_w > 0.0 { full.right() - panel_w } else { full.right() } - 8.0;
    let t = pk.tile;
    let x = match pk.pic { Some(pc) => pc.right() - 4.0, None => t.left() + t.width().min(400.0) / 2.0 - wdt / 2.0 }.min(edge - wdt).max(8.0);
    let y = (t.center().y - h / 2.0).min(full.bottom() - 98.0 - h).max(74.0);
    let r = Rect::from_min_size(Pos2::new(x.round(), y.round()), Vec2::new(wdt, h));
    let (at, leave, pic) = (pk.at, pk.leave_at, pk.pic);
    if let Some(p) = &mut app.peek { p.rect = r; }
    #[cfg(debug_assertions)]
    let slow: f32 = std::env::var("FA_LENTO").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    #[cfg(not(debug_assertions))]
    let slow = 1.0;
    let open = anim::bezier(0.2, 0.9, 0.3, 1.0, anim::progress(&ctx, at, OPEN_MS * slow, 0.0));
    let k = match leave { Some(l) => open.min(1.0 - anim::ease_in(((now - l) as f32 / (CLOSE_S as f32 * slow)).clamp(0.0, 1.0))), None => open };
    let from = pic.unwrap_or_else(|| super::pages::tile_cover(t));
    let lerp = |a: Rect, b: Rect| Rect::from_min_max(a.min.lerp(b.min, k), a.max.lerp(b.max, k));
    let cur = lerp(from, r);
    let layer = egui::LayerId::new(egui::Order::Foreground, Id::new("carta"));
    ctx.set_transform_layer(layer, TSTransform::IDENTITY);
    let mut cu = ui.new_child(egui::UiBuilder::new().max_rect(r).layer_id(layer).id_salt("carta-ui"));
    let pf = cu.painter().clone();
    cu.set_clip_rect(cur.intersect(full));
    cu.set_opacity(((k - 0.35) / 0.65).clamp(0.0, 1.0));
    let p = cu.painter().clone();
    let back = cu.interact(r, Id::new("carta-fondo"), Sense::click());
    let mut group_at: Option<Pos2> = if back.secondary_clicked() { ctx.pointer_latest_pos() } else { None };
    let radius = egui::lerp(super::pages::TILE_R..=14.0, k);
    w::shadow(&pf, cur, radius, 60.0, Vec2::new(0.0, 22.0), theme::black(0.55 * k));
    w::shadow(&pf, cur, radius, 12.0, Vec2::new(0.0, 3.0), theme::black(0.35 * k));
    let sw = theme::swatch(&pal);
    w::shade(&pf, &ctx, cur, radius, &sw.shade);
    pf.rect_stroke(cur, radius, Stroke::new(1.0, theme::white(0.14 * k)), StrokeKind::Inside);
    let inner = r.shrink(9.0);
    let mut yy = inner.top();
    let art = Rect::from_min_size(Pos2::new(inner.left(), yy), Vec2::new(inner.width(), art_h));
    let ah = w::hit(&cu, art, Id::new(("carta-portada", &d.key)));
    let hov = ah.hovered() && k >= 1.0;
    let (tx, ty) = match (hov, ctx.pointer_hover_pos()) {
        (true, Some(pp)) => (((pp.x - art.left()) / art.width() - 0.5).clamp(-0.5, 0.5), ((pp.y - art.top()) / art.height() - 0.5).clamp(-0.5, 0.5)),
        _ => (0.0, 0.0),
    };
    let ms = if hov { 140.0 } else { 500.0 };
    let curve: fn(f32) -> f32 = |t| anim::bezier(0.2, 0.9, 0.3, 1.0, t);
    let ry = anim::to(&ctx, Id::new("carta-ry"), tx * 30.0, ms, curve);
    let rx = anim::to(&ctx, Id::new("carta-rx"), -ty * 30.0, ms, curve);
    let lift = anim::to(&ctx, Id::new("carta-lift"), if hov { 1.0 } else { 0.0 }, ms, curve);
    let tex = app.img.cover(&d.cover, art.width().max(art.height()) * 1.03 * ctx.pixels_per_point()).map(|t| t.0);
    let sx = -(ry / 30.0) * 26.0 * lift;
    let sy = (-(rx / -30.0) * 26.0 + 14.0) * lift;
    if lift > 0.01 { w::shadow(&pf, art.translate(Vec2::new(sx, sy)).shrink(4.0), 7.0, 30.0, Vec2::ZERO, theme::black(0.5 * lift)); }
    let art_now = lerp(from, art);
    match &tex {
        Some(tx) => tilted(&pf, art_now, tx, rx, ry, 1.0 + 0.03 * lift),
        None => {
            let kk = pal.strip;
            w::gradient_rect(&pf, art_now, 7.0, kk[0], kk[2]);
            app.icons.paint(&ctx, &pf, "note", Rect::from_center_size(art_now.center(), Vec2::splat(art_now.height() * 0.34)), 1.2, Fill::None, theme::white(0.35));
        }
    }
    let open_page = ah.clicked();
    if ah.secondary_clicked() { group_at = ctx.pointer_latest_pos(); }
    yy += art_h + 9.0;
    w::strip(&p, Rect::from_min_size(Pos2::new(inner.left(), yy), Vec2::new(inner.width(), 8.0)), &pal.strip, 2.0);
    yy += STRIP;
    p.rect_filled(Rect::from_min_max(Pos2::new(inner.left(), yy), inner.max), 6.0, sw.paper);
    yy += 4.0;
    let (ink, soft) = (sw.ink, theme::white(0.72));
    let name = Rect::from_min_size(Pos2::new(inner.left(), yy), Vec2::new(inner.width(), name_h));
    let mut ty0 = yy + 12.0;
    if !d.album {
        w::text(&cu, &p, Pos2::new(inner.left() + 6.0, ty0), &d.tag, 11.5, W::Semi, pal.accent, inner.width() - 12.0, Align2::LEFT_TOP);
        ty0 += 18.0;
    }
    p.galley(Pos2::new(inner.left() + 6.0, ty0), tg, ink);
    let row_c = ty0 + th + 4.0 + 22.0;
    let mut go_artist = false;
    if d.album {
        let (_, c) = w::link(&cu, Id::new(("carta-artista", &d.key)), Pos2::new(inner.left() + 6.0, row_c - 9.0), &d.by, 13.0, W::Regular, soft, ink, inner.width() - 104.0, d.by_id.is_some());
        go_artist = c;
    }
    p.line_segment([Pos2::new(name.left() + 6.0, name.bottom() - 0.5), Pos2::new(name.right() - 6.0, name.bottom() - 0.5)], Stroke::new(1.0, theme::white(0.12)));
    let play = w::icon_btn(&cu, &mut app.icons, Id::new(("carta-play", &d.key)), Pos2::new(name.right() - 6.0 - 20.0, row_c), 40.0, "play", 18.0, 1.6, Fill::Solid, Color32::from_rgb(0x10, 0x12, 0x14), Some(pal.accent), theme::mix(Color32::WHITE, pal.accent, 0.25));
    let play_all = play.clicked();
    play.on_hover_text(app.t.get("mPlay"));
    let more = w::icon_btn(&cu, &mut app.icons, Id::new(("carta-opciones", &d.key)), Pos2::new(name.right() - 6.0 - 20.0 - 44.0, row_c), 36.0, "dots", 17.0, 2.6, Fill::None, ink, None, theme::white(0.14));
    if more.clicked() { group_at = Some(Pos2::new(more.rect.left(), more.rect.bottom() + 4.0)); }
    more.on_hover_text(app.t.get("options"));
    yy += name_h;
    if d.album {
        let n = d.facts.len().max(1);
        let fw = (inner.width() - 12.0) / n as f32;
        for (i, (v, l)) in d.facts.iter().enumerate() {
            let fx = inner.left() + 6.0 + i as f32 * fw;
            let (anchor, px) = if i == 0 { (Align2::LEFT_TOP, fx) } else if i + 1 == n && n > 1 { (Align2::RIGHT_TOP, inner.right() - 6.0) } else { (Align2::CENTER_TOP, fx + fw / 2.0) };
            w::text(&cu, &p, Pos2::new(px, yy + 10.0), v, 14.0, W::Semi, ink, fw, anchor);
            w::text(&cu, &p, Pos2::new(px, yy + 28.0), l, 11.5, W::Regular, soft, fw, anchor);
        }
    } else {
        w::text(&cu, &p, Pos2::new(inner.left() + 6.0, yy + 3.0), app.t.get("songs"), 12.5, W::Semi, ink, inner.width(), Align2::LEFT_TOP);
    }
    yy += facts_h;
    let lr = Rect::from_min_size(Pos2::new(inner.left(), yy), Vec2::new(inner.width(), list_h));
    p.rect_filled(lr, 7.0, theme::alpha(ink, 0.06));
    let mut chosen = None;
    let mut song_at: Option<(usize, Pos2)> = None;
    let menu_row = app.menu.as_ref().and_then(|m| m.row.clone());
    let mut lu = cu.new_child(egui::UiBuilder::new().max_rect(lr.shrink(4.0)).id_salt("carta-lista"));
    lu.set_clip_rect(lr.shrink(4.0).intersect(cu.clip_rect()));
    let wk = Id::new(("carta-rueda", &d.key));
    let sa = w::wheel_on_top(&lu, egui::ScrollArea::vertical().id_salt(("carta-desp", &d.key)).auto_shrink([false, false]), wk, lr);
    let lout = sa.show(&mut lu, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, (title, small, time)) in d.rows.iter().enumerate() {
            let rh = if small.is_empty() { 28.0 } else { 43.0 };
            let (rr, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), rh), Sense::click());
            w::pointer(ui, &resp);
            let pp = ui.painter();
            if resp.hovered() || menu_row.as_deref() == Some(format!("carta:{}:{i}", d.key).as_str()) { pp.rect_filled(rr, 5.0, theme::alpha(ink, 0.09)); }
            w::text(ui, pp, Pos2::new(rr.left() + 7.0 + 20.0, rr.top() + 6.0), &(i + 1).to_string(), 12.0, W::Regular, soft, 20.0, Align2::RIGHT_TOP);
            let tw = if time.is_empty() { 0.0 } else { w::galley(ui, time, 12.0, W::Regular, soft, 60.0).size().x + 8.0 };
            let nx = rr.left() + 7.0 + 28.0;
            let nw = rr.right() - 7.0 - tw - nx;
            w::text(ui, pp, Pos2::new(nx, rr.top() + 5.0), title, 13.0, W::Regular, ink, nw, Align2::LEFT_TOP);
            if !small.is_empty() { w::text(ui, pp, Pos2::new(nx, rr.top() + 23.0), small, 11.5, W::Regular, soft, nw, Align2::LEFT_TOP); }
            if !time.is_empty() { w::text(ui, pp, Pos2::new(rr.right() - 7.0, rr.top() + 6.0), time, 12.0, W::Regular, soft, 60.0, Align2::RIGHT_TOP); }
            if resp.clicked() { chosen = Some(i); }
            if resp.secondary_clicked() { if let Some(pp) = resp.ctx.pointer_latest_pos() { song_at = Some((i, pp)); } }
        }
    });
    w::wheel_keep(&lu, wk, &lout);
    ctx.data_mut(|dd| dd.insert_temp(Id::new("carta-rect"), r));
    let pressed_outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().map(|pp| !r.contains(pp)).unwrap_or(false));
    let (album, key, ids, by_id) = (d.album, d.key.clone(), d.ids.clone(), d.by_id.clone());
    if frozen { return; }
    if let Some((i, pos)) = song_at {
        if let Some(tid) = ids.get(i).cloned() {
            let mut items: Vec<(&'static str, MenuAct)> = vec![("mPlay", MenuAct::Play(ids.clone(), i))];
            items.extend(song_items(app, &tid));
            app.keep_peek = true;
            open_menu(app, pos, items, Some(format!("carta:{key}:{i}")), now);
        }
        return;
    }
    if let Some(pos) = group_at {
        let (al, ar) = if album { (Some(key.clone()), by_id.clone()) } else { (None, Some(key.clone())) };
        app.keep_peek = true;
        super::pages::group_menu(app, pos, ids.clone(), al, ar, None, now);
        return;
    }
    if open_page { app.peek = None; if album { app.open_album(&key, now); } else { app.open_artist(&key, now); } return; }
    if go_artist { app.peek = None; if let Some(a) = by_id { app.open_artist(&a, now); } return; }
    if play_all { app.peek = None; app.play_list(&ids, 0); return; }
    if let Some(i) = chosen { app.peek = None; app.play_list(&ids, i); return; }
    if pressed_outside { app.peek = None; }
}

fn tilted(p: &egui::Painter, r: Rect, tex: &egui::TextureHandle, rx_deg: f32, ry_deg: f32, scale: f32) {
    let (rx, ry) = (rx_deg.to_radians(), ry_deg.to_radians());
    let c = r.center();
    let d = 620.0;
    let [tw, th] = tex.size();
    let k = (r.width() / tw as f32).max(r.height() / th as f32);
    let (uw, uh) = (r.width() / (tw as f32 * k), r.height() / (th as f32 * k));
    let (u0, v0) = ((1.0 - uw) / 2.0, (1.0 - uh) / 2.0);
    let (hw, hh) = (r.width() / 2.0, r.height() / 2.0);
    let radius = 7.0_f32.min(hw).min(hh);
    let mut outline: Vec<(f32, f32)> = Vec::with_capacity(36);
    for (cx, cy, a0) in [(hw - radius, -hh + radius, -90.0_f32), (hw - radius, hh - radius, 0.0), (-hw + radius, hh - radius, 90.0), (-hw + radius, -hh + radius, 180.0)] {
        for i in 0..9 {
            let a = (a0 + i as f32 * 90.0 / 8.0).to_radians();
            outline.push((cx + radius * a.cos(), cy + radius * a.sin()));
        }
    }
    let project = |x: f32, y: f32| -> Pos2 {
        let (x, y) = (x * scale, y * scale);
        let (x1, z1) = (x * ry.cos(), -x * ry.sin());
        let (y2, z2) = (y * rx.cos() - z1 * rx.sin(), y * rx.sin() + z1 * rx.cos());
        let f = d / (d - z2);
        Pos2::new(c.x + x1 * f, c.y + y2 * f)
    };
    let uv = |x: f32, y: f32| Pos2::new(u0 + (x / r.width() + 0.5) * uw, v0 + (y / r.height() + 0.5) * uh);
    let rings = 7;
    let n = outline.len() as u32;
    let mut m = Mesh::with_texture(tex.id());
    m.vertices.push(egui::epaint::Vertex { pos: project(0.0, 0.0), uv: uv(0.0, 0.0), color: Color32::WHITE });
    for k in 1..=rings {
        let t = k as f32 / rings as f32;
        for &(x, y) in &outline {
            m.vertices.push(egui::epaint::Vertex { pos: project(x * t, y * t), uv: uv(x * t, y * t), color: Color32::WHITE });
        }
    }
    let feather = 1.0 / scale.max(0.1);
    for &(x, y) in &outline {
        let l = (x * x + y * y).sqrt().max(1.0);
        let (fx, fy) = (x + x / l * feather, y + y / l * feather);
        m.vertices.push(egui::epaint::Vertex { pos: project(fx, fy), uv: uv(x, y), color: Color32::TRANSPARENT });
    }
    let ring = |k: u32, j: u32| 1 + (k - 1) * n + (j % n);
    for j in 0..n { m.add_triangle(0, ring(1, j), ring(1, j + 1)); }
    for k in 1..=rings as u32 {
        for j in 0..n {
            let (a, b, c2, d2) = (ring(k, j), ring(k, j + 1), ring(k + 1, j + 1), ring(k + 1, j));
            m.add_triangle(a, b, c2);
            m.add_triangle(a, c2, d2);
        }
    }
    p.add(Shape::mesh(m));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn la_carta_se_reabre_desde_donde_iba() {
        let mut p = super::super::app::Peek { key: String::new(), tile: Rect::NOTHING, pic: None, at: 0.0, leave_at: Some(10.0), rect: Rect::NOTHING, scroll: 0.0 };
        let now = 10.08;
        let closing = 1.0 - anim::ease_in((0.08 / CLOSE_S) as f32);
        reopen(&mut p, now);
        assert!(p.leave_at.is_none());
        let open = anim::bezier(0.2, 0.9, 0.3, 1.0, ((now - p.at) as f32 * 1000.0 / OPEN_MS).clamp(0.0, 1.0));
        assert!((open - closing).abs() < 0.01, "{open} vs {closing}");
    }
}

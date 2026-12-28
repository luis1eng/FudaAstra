use super::anim;
use super::app::{App, MenuAct, Page, Prompt, PromptKind, Tile};
use crate::core::lists::LIKED;
use super::icons::Fill;
use super::images::Kind;
use super::theme::{self, Palette};
use super::widgets::{self as w, W};
use egui::{Align2, Color32, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use std::sync::Arc;

const PAD: f32 = 24.0;
const ROW: f32 = 62.0;
const CARD_EXTRA: f32 = 64.0;

#[derive(Clone, Copy)]
pub enum Card {
    Album(usize),
    Artist(usize),
    Playlist(usize),
    Liked,
    Auto(usize),
    Genre(usize),
    Folder(usize),
}

pub fn group_menu(app: &mut App, pos: Pos2, ids: Arc<Vec<String>>, album: Option<String>, artist: Option<String>, playlist: Option<String>, now: f64) {
    if ids.is_empty() && playlist.is_none() { return; }
    let mut items: Vec<(&'static str, MenuAct)> = vec![];
    if !ids.is_empty() {
        items.push(("mPlay", MenuAct::Play(ids.clone(), 0)));
        items.push(("shuffle", MenuAct::Shuffle(ids.clone())));
        items.push(("mNext", MenuAct::Many(ids.clone(), true)));
        items.push(("mAdd", MenuAct::Many(ids.clone(), false)));
        items.push(("mAddPl", MenuAct::ToPlaylist(ids.clone())));
    }
    let in_album = album.is_some();
    if let Some(a) = album { if !matches!(&app.page, Page::Album(x) if *x == a) { items.push(("openAlbum", MenuAct::Album(a))); } }
    if let Some(a) = artist { if !matches!(&app.page, Page::Artist(x) if *x == a) { items.push(("mArtist", MenuAct::Artist(a))); } }
    if in_album { if let Some(first) = ids.first() { items.push(("showFile", MenuAct::ShowFile(first.clone()))); } }
    if in_album { items.push(("editAlbum", MenuAct::EditTags(ids.clone()))); }
    if let Some(pl) = playlist {
        if !ids.is_empty() { items.push(("m3uExport", MenuAct::ExportM3u(pl.clone()))); }
        if pl != LIKED && !super::app::is_auto(&pl) {
            items.push(("renamePl", MenuAct::RenamePl(pl.clone())));
            items.push(("deletePl", MenuAct::DeletePl(pl)));
        }
    }
    super::overlay::open_menu(app, pos, items, None, now);
}

pub fn show(app: &mut App, ui: &mut Ui, area: Rect, now: f64, pal: &Palette) {
    let page = app.page.clone();
    let ctx = ui.ctx().clone();
    let wide = ctx.content_rect().width() > 1180.0;
    if let (Page::Album(id), true) = (&page, wide) {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt("pagina-album"));
        child.set_clip_rect(area);
        album_wide(app, &mut child, area, id, now, pal);
        return;
    }
    let t = anim::progress(&ctx, app.page_at, 340.0, 0.0);
    let k = anim::out(t);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt("pagina"));
    child.set_clip_rect(area);
    child.set_opacity(k);
    let salt = (page.key(), (app.page_at * 1000.0) as i64);
    let modal = app.now.open || w::wheel_taken(ui, app.settings || app.prompt.is_some(), app.peek.is_some());
    let out = egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).scroll_source(crate::ui::widgets::wheel_src(!modal)).show_viewport(&mut child, |ui, _vp| {
        let origin = ui.max_rect().min + Vec2::new(0.0, 18.0 * (1.0 - k));
        let width = ui.max_rect().width();
        let h = match &page {
            Page::Home => home(app, ui, origin, width, now),
            Page::Songs => songs(app, ui, origin, width, now),
            Page::Artists => artists(app, ui, origin, width, now),
            Page::Albums => albums(app, ui, origin, width, now),
            Page::Search(q) => search(app, ui, origin, width, q, now),
            Page::Album(id) => album_narrow(app, ui, origin, width, id, now, pal),
            Page::Artist(id) => artist(app, ui, origin, width, id, now),
            Page::Playlists => playlists(app, ui, origin, width, now),
            Page::Playlist(id) => playlist(app, ui, origin, width, id, now),
            Page::Genres => groups(app, ui, origin, width, false, now),
            Page::Folders => groups(app, ui, origin, width, true, now),
            Page::Genre(k) => group(app, ui, origin, width, false, k, now),
            Page::Folder(k) => group(app, ui, origin, width, true, k, now),
        };
        ui.allocate_rect(Rect::from_min_size(ui.max_rect().min, Vec2::new(width, h.max(1.0))), Sense::hover());
    });
    let key = Id::new("desplazamiento");
    let before = ctx.data(|d| d.get_temp::<f32>(key)).unwrap_or(out.state.offset().y);
    if (before - out.state.offset().y).abs() > 0.5 { app.peek = None; app.pending = None; app.menu = None; }
    ctx.data_mut(|d| d.insert_temp(key, out.state.offset().y));
}

fn head(app: &mut App, ui: &Ui, at: Pos2, width: f32, title: &str, sub: Option<String>, acts: &[(&str, bool)], first: bool) -> (f32, Option<usize>) {
    let top = if first { 0.0 } else { 20.0 };
    let y = at.y + top;
    let p = ui.painter();
    let tr = w::text(ui, p, Pos2::new(at.x, y + 17.0), title, 20.0, W::Bold, Color32::WHITE, width * 0.6, Align2::LEFT_CENTER);
    if let Some(s) = sub { w::text(ui, p, Pos2::new(tr.right() + 10.0, y + 18.5), &s, 13.0, W::Regular, theme::dim(), 200.0, Align2::LEFT_CENTER); }
    let mut x = at.x + width;
    let mut hit = None;
    for (i, (label, strong)) in acts.iter().enumerate().rev() {
        let bw = w::mini_width(ui, label, *strong);
        x -= bw;
        if w::mini(ui, Id::new(("cab", title, i)), Pos2::new(x, y + 1.0), label, *strong, app.pal_to.accent).clicked() { hit = Some(i); }
        x -= 8.0;
    }
    (top + 34.0 + 12.0, hit)
}

fn columns(width: f32) -> (usize, f32) {
    let cols = (((width + 16.0) / 186.0).floor() as usize).max(1);
    (cols, (width - 16.0 * (cols as f32 - 1.0)) / cols as f32)
}

fn grid(app: &mut App, ui: &Ui, at: Pos2, width: f32, items: &[Card], rows: Option<usize>, now: f64, salt: &str) -> f32 {
    if items.is_empty() { return 0.0; }
    let (cols, cw) = columns(width);
    let n = items.len();
    let show = match rows {
        Some(r) if n >= cols * r => cols * r,
        Some(_) if n >= cols => n / cols * cols,
        _ => n,
    };
    let ch = cw + CARD_EXTRA;
    let clip = ui.clip_rect().expand(250.0);
    for (i, c) in items.iter().take(show).enumerate() {
        let r = Rect::from_min_size(Pos2::new(at.x + (i % cols) as f32 * (cw + 16.0), at.y + (i / cols) as f32 * (ch + 16.0)), Vec2::new(cw, ch));
        if !clip.intersects(r) { continue; }
        card(app, ui, r, *c, now, salt);
    }
    let lines = show.div_ceil(cols);
    lines as f32 * ch + (lines.saturating_sub(1)) as f32 * 16.0
}

const TILE_M: f32 = 8.0;
pub const TILE_R: f32 = 6.0;
pub fn tile_cover(r: Rect) -> Rect { Rect::from_min_size(r.min + Vec2::splat(TILE_M), Vec2::splat(r.width() - TILE_M * 2.0)) }

fn card(app: &mut App, ui: &Ui, r: Rect, c: Card, now: f64, salt: &str) {
    let (key, title, by, cover, person) = match c {
        Card::Album(i) => {
            let a = &app.lib.albums[i];
            (format!("album:{}", a.id), a.title.clone(), app.album_artist(a), a.cover.clone(), false)
        }
        Card::Artist(i) => {
            let r = &app.lib.artists[i];
            let first = r.albums.iter().filter_map(|id| app.album(id)).find(|a| !a.cover.is_empty()).map(|a| a.cover.clone()).unwrap_or_default();
            let n = r.albums.len();
            let by = if n == 1 { app.t.get("album1").to_string() } else { app.t.fmt("albumsN", &[&n.to_string()]) };
            (format!("artist:{}", r.id), r.name.clone(), by, first, true)
        }
        Card::Genre(i) | Card::Folder(i) => {
            let folder = matches!(c, Card::Folder(_));
            let gs = if folder { app.folders() } else { app.genres() };
            let Some(g) = gs.list.get(i) else { return };
            (format!("{}:{}", if folder { "folder" } else { "genre" }, g.key), g.name.clone(), app.tracks_n(g.tracks.len()), g.cover.clone(), false)
        }
        Card::Auto(i) => {
            let (aid, k) = super::app::AUTO[i];
            let list = app.auto_tracks(aid);
            let cover = list.iter().filter_map(|t| app.track(t)).map(|t| app.cover_of_album(&t.album_id)).find(|c| !c.is_empty()).unwrap_or_default();
            (format!("playlist:{aid}"), app.t.get(k).to_string(), app.tracks_n(list.len()), cover, false)
        }
        Card::Playlist(_) | Card::Liked => {
            let (key, name, list) = match c {
                Card::Playlist(i) => { let pl = &app.lists.playlists[i]; (pl.id.clone(), pl.name.clone(), &pl.tracks) }
                _ => (LIKED.to_string(), app.t.get("likedSongs").to_string(), &app.lists.liked),
            };
            let count = list.iter().filter(|t| app.track(t).is_some()).count();
            let cover = if matches!(c, Card::Liked) { String::new() } else { list.iter().filter_map(|t| app.track(t)).map(|t| app.cover_of_album(&t.album_id)).find(|c| !c.is_empty()).unwrap_or_default() };
            (format!("playlist:{key}"), name, app.tracks_n(count), cover, false)
        }
    };
    let liked = matches!(c, Card::Liked);
    let id = Id::new(("tarjeta", salt, &key));
    let resp = ui.interact(r, id, Sense::click());
    w::pointer(ui, &resp);
    let over = ui.rect_contains_pointer(r) && app.menu.is_none();
    let img = tile_cover(r);
    let side = img.width();
    let label = Rect::from_min_max(Pos2::new(r.left() + TILE_M, img.bottom() + TILE_M), Pos2::new(r.right() - TILE_M, r.bottom() - TILE_M));
    let play_c = Pos2::new(img.right() - 8.0 - 22.0, img.bottom() - 8.0 - 22.0);
    let dots_c = Pos2::new(play_c.x - 42.0, play_c.y);
    let on_btns = ui.ctx().pointer_latest_pos().map(|pp| Rect::from_min_max(Pos2::new(dots_c.x - 20.0, play_c.y - 22.0), Pos2::new(play_c.x + 22.0, play_c.y + 22.0)).contains(pp)).unwrap_or(false);
    if over && !on_btns && matches!(c, Card::Album(_) | Card::Artist(_)) { app.hover = Some(Tile { key: key.clone(), rect: r, pic: None }); }
    let pal = app.img.palette(&cover);
    let mut sw = theme::swatch(&pal.unwrap_or_default());
    if liked {
        let a = theme::mix(app.pal_to.accent, Color32::from_rgb(0x6a, 0x3d, 0xe8), 0.5);
        sw.shade = [theme::mix(a, Color32::from_rgb(0x2a, 0x24, 0x4a), 0.6), Color32::from_rgb(0x3a, 0x30, 0x6e), Color32::from_rgb(0x26, 0x22, 0x40), theme::BASE];
    }
    let k = pal.map(|p| p.strip).unwrap_or(Palette::default().strip);
    let lit = ui.ctx().animate_bool_with_time(id.with("luz"), resp.hovered(), 0.15);
    let p = ui.painter();
    w::shadow(p, r, 10.0, 14.0, Vec2::new(0.0, 4.0 + 4.0 * lit), theme::black(0.28 + 0.12 * lit));
    w::shade(p, ui.ctx(), r, 10.0, &sw.shade);
    if lit > 0.0 { p.rect_filled(r, 10.0, theme::white(0.06 * lit)); }
    p.rect_stroke(r, 10.0, Stroke::new(1.0, theme::white(0.07)), egui::StrokeKind::Inside);
    p.rect_filled(label, 4.0, sw.paper);
    let tw = label.width() - 20.0;
    w::text(ui, p, Pos2::new(label.left() + 10.0, label.top() + 15.0), &title, 14.5, W::Bold, sw.ink, tw, Align2::LEFT_CENTER);
    let strip_w = (tw * 0.22).min(34.0);
    w::strip(p, Rect::from_min_size(Pos2::new(label.left() + 10.0, label.top() + 34.5), Vec2::new(strip_w, 6.0)), &k, 2.0);
    w::text(ui, p, Pos2::new(label.left() + 10.0 + strip_w + 7.0, label.top() + 37.5), &by, 12.0, W::Regular, theme::white(0.74), tw - strip_w - 7.0, Align2::LEFT_CENTER);
    let tex = app.img.cover(&cover, img.width() * ui.ctx().pixels_per_point());
    let fade = tex.as_ref().map(|t| ((now - t.1) as f32 / 0.2).clamp(0.0, 1.0)).unwrap_or(1.0);
    if fade < 1.0 { ui.ctx().request_repaint(); }
    let (k1, k3) = if pal.is_some() { (k[0], k[2]) } else { (Color32::from_rgb(0x3a, 0x40, 0x46), Color32::from_rgb(0x1d, 0x20, 0x24)) };
    if liked {
        w::gradient_rect(p, img, TILE_R, theme::mix(app.pal_to.accent, Color32::from_rgb(0x6a, 0x3d, 0xe8), 0.5), Color32::from_rgb(0x1d, 0x20, 0x34));
        app.icons.paint(ui.ctx(), p, "star", Rect::from_center_size(img.center(), Vec2::splat(side * 0.4)), 1.4, Fill::Solid, theme::white(0.92));
    } else {
        w::cover(p, &mut app.icons, ui.ctx(), img, if person { side / 2.0 } else { TILE_R }, tex.as_ref().map(|t| &t.0), fade, k1, k3);
    }
    let shown = ui.ctx().animate_bool_with_time(id.with("botones"), over, 0.15);
    let mut play_now = false;
    let mut menu_btn: Option<Pos2> = None;
    if shown > 0.01 {
        let pal2 = app.pal(now);
        let f = |c: Color32| c.gamma_multiply(shown);
        let more = w::icon_btn(ui, &mut app.icons, id.with("opciones"), dots_c, 36.0, "dots", 17.0, 2.6, Fill::None, f(Color32::WHITE), Some(f(theme::black(0.55))), f(theme::black(0.75)));
        more.clone().on_hover_text(app.t.get("options"));
        if more.clicked() { menu_btn = Some(Pos2::new(more.rect.left(), more.rect.bottom() + 4.0)); }
        let play = w::icon_btn(ui, &mut app.icons, id.with("reproducir"), play_c, 44.0, "play", 20.0, 1.6, Fill::Solid, f(Color32::from_rgb(0x10, 0x12, 0x14)), Some(f(pal2.accent)), f(Color32::WHITE));
        play.clone().on_hover_text(app.t.get("mPlay"));
        play_now = play.clicked();
    }
    if play_now {
        let ids = card_ids(app, c);
        if !ids.is_empty() { app.play_list(&ids, 0); }
    } else if resp.clicked() {
        match c {
            Card::Album(i) => { let id = app.lib.albums[i].id.clone(); app.open_album(&id, now); }
            Card::Artist(i) => { let id = app.lib.artists[i].id.clone(); app.open_artist(&id, now); }
            Card::Playlist(i) => { let id = app.lists.playlists[i].id.clone(); app.go(Page::Playlist(id), now); }
            Card::Liked => app.go(Page::Playlist(LIKED.into()), now),
            Card::Auto(i) => app.go(Page::Playlist(super::app::AUTO[i].0.into()), now),
            Card::Genre(i) => { if let Some(g) = app.genres().list.get(i) { let k = g.key.clone(); app.go(Page::Genre(k), now); } }
            Card::Folder(i) => { if let Some(g) = app.folders().list.get(i) { let k = g.key.clone(); app.go(Page::Folder(k), now); } }
        }
    }
    let menu_at = if resp.secondary_clicked() { Some(ui.ctx().pointer_latest_pos().unwrap_or(r.center())) } else { menu_btn };
    if let Some(pos) = menu_at {
        app.keep_peek = app.peek.as_ref().map(|p| p.key == key).unwrap_or(false);
        match c {
            Card::Album(i) => {
                let a = &app.lib.albums[i];
                let (id, artist) = (a.id.clone(), if a.artist.is_empty() { None } else { app.artist_of(&a.artist) });
                let ids = app.album_tracks(&id);
                group_menu(app, pos, ids, Some(id), artist, None, now);
            }
            Card::Artist(i) => { let id = app.lib.artists[i].id.clone(); let ids = app.artist_tracks(&id); group_menu(app, pos, ids, None, Some(id), None, now); }
            Card::Playlist(i) => { let id = app.lists.playlists[i].id.clone(); let ids = app.playlist_tracks(&id); group_menu(app, pos, ids, None, None, Some(id), now); }
            Card::Liked => { let ids = app.playlist_tracks(LIKED); group_menu(app, pos, ids, None, None, Some(LIKED.into()), now); }
            Card::Auto(i) => { let id = super::app::AUTO[i].0; let ids = app.playlist_tracks(id); group_menu(app, pos, ids, None, None, Some(id.into()), now); }
            Card::Genre(_) | Card::Folder(_) => { let ids = card_ids(app, c); group_menu(app, pos, ids, None, None, None, now); }
        }
    }
    let _ = title;
}

fn card_ids(app: &mut App, c: Card) -> Arc<Vec<String>> {
    match c {
        Card::Album(i) => { let id = app.lib.albums[i].id.clone(); app.album_tracks(&id) }
        Card::Artist(i) => { let id = app.lib.artists[i].id.clone(); app.artist_tracks(&id) }
        Card::Playlist(i) => { let id = app.lists.playlists[i].id.clone(); app.playlist_tracks(&id) }
        Card::Liked => app.playlist_tracks(LIKED),
        Card::Auto(i) => app.playlist_tracks(super::app::AUTO[i].0),
        Card::Genre(i) => app.genres().list.get(i).map(|g| g.tracks.clone()).unwrap_or_default(),
        Card::Folder(i) => app.folders().list.get(i).map(|g| g.tracks.clone()).unwrap_or_default(),
    }
}

fn song_list(app: &mut App, ui: &Ui, at: Pos2, width: f32, ids: &Arc<Vec<String>>, num: bool, now: f64, discs: bool) -> f32 {
    let clip = ui.clip_rect();
    let mut y = at.y;
    let mut disc: Option<u32> = None;
    let multi = discs && {
        let mut set = std::collections::HashSet::new();
        for id in ids.iter() { if let Some(t) = app.track(id) { set.insert(t.disc); } }
        set.len() > 1
    };
    let row_h = if num { 54.0 } else { ROW };
    if !multi {
        let n = ids.len();
        let first = (((clip.top() - 60.0 - at.y) / row_h).floor().max(0.0) as usize).min(n);
        let last = (((clip.bottom() + 60.0 - at.y) / row_h).ceil().max(0.0) as usize).min(n);
        for i in first..last {
            song_row(app, ui, Rect::from_min_size(Pos2::new(at.x, at.y + i as f32 * row_h), Vec2::new(width, 54.0)), ids, i, num, now);
        }
        return n as f32 * row_h;
    }
    for (i, id) in ids.iter().enumerate() {
        if multi {
            let d = app.track(id).map(|t| t.disc).unwrap_or(0);
            if disc != Some(d) {
                disc = Some(d);
                w::text(ui, ui.painter(), Pos2::new(at.x + 10.0, y + 22.0), &format!("CD {}", d.max(1)), 12.0, W::Semi, theme::dim(), 200.0, Align2::LEFT_CENTER);
                y += 33.0;
            }
        }
        let r = Rect::from_min_size(Pos2::new(at.x, y), Vec2::new(width, 54.0));
        if r.bottom() >= clip.top() - 60.0 && r.top() <= clip.bottom() + 60.0 {
            song_row(app, ui, r, ids, i, num, now);
        }
        y += row_h;
    }
    y - at.y
}

fn song_row(app: &mut App, ui: &Ui, r: Rect, ids: &Arc<Vec<String>>, i: usize, num: bool, now: f64) {
    let Some(t) = app.track(&ids[i]) else { return };
    let (tid, title, artist, album, album_id, artist_id, dur, track_no) = (t.id.clone(), t.title.clone(), app.artist_name(t), t.album.clone(), t.album_id.clone(), t.artist_ids.first().cloned().unwrap_or_default(), t.duration, t.track);
    let cover = app.cover_of_album(&album_id);
    let id = Id::new(("cancion", &tid, i, num));
    let resp = ui.interact(r, id, Sense::click());
    w::pointer(ui, &resp);
    let current = app.current.as_deref() == Some(tid.as_str());
    let open = app.menu.as_ref().and_then(|m| m.row.as_deref()) == Some(&format!("{}:{i}", tid));
    let inside = ui.rect_contains_pointer(r);
    let p = ui.painter();
    let bg = if num {
        if current { theme::white(0.15) } else if inside || open { theme::white(0.09) } else { Color32::TRANSPARENT }
    } else if current {
        theme::mix(theme::alpha(app.pal_to.vivid, 1.0), theme::white(0.06), 0.78)
    } else if inside || open { theme::card2() } else { theme::card() };
    let radius = if num { 0.0 } else { 5.0 };
    if current && !num {
        let v = app.pal_to.vivid;
        let c = Color32::from_rgba_premultiplied((v.r() as f32 * 0.22 + 255.0 * 0.06 * 0.78) as u8, (v.g() as f32 * 0.22 + 255.0 * 0.06 * 0.78) as u8, (v.b() as f32 * 0.22 + 255.0 * 0.06 * 0.78) as u8, ((0.22 + 0.06 * 0.78) * 255.0) as u8);
        p.rect_filled(r, radius, c);
    } else {
        p.rect_filled(r, radius, bg);
    }
    if num { p.line_segment([Pos2::new(r.left(), r.bottom() - 0.5), Pos2::new(r.right(), r.bottom() - 0.5)], Stroke::new(1.0, theme::white(0.09))); }
    let time = if dur > 0.0 { w::clock(dur) } else { String::new() };
    let tw = if time.is_empty() { 0.0 } else { w::galley(ui, &time, 12.5, W::Regular, theme::dim(), 100.0).size().x };
    let lead_w = if num { 32.0 } else { 40.0 };
    let mut x = r.left() + 7.0;
    let cy = r.center().y;
    let mut pic_hit = false;
    if num {
        let n = if track_no > 0 { track_no as usize } else { i + 1 };
        w::text(ui, p, Pos2::new(x + lead_w / 2.0, cy), &n.to_string(), 13.0, W::Regular, theme::dim(), lead_w, Align2::CENTER_CENTER);
    } else {
        let pr = Rect::from_min_size(Pos2::new(x, cy - 20.0), Vec2::splat(40.0));
        let tex = app.img.cover(&cover, pr.width() * ui.ctx().pixels_per_point()).map(|t| t.0);
        let pal = app.img.palette(&cover);
        let (k1, k3) = pal.map(|p| (p.strip[0], p.strip[2])).unwrap_or((Color32::from_rgb(0x3a, 0x40, 0x46), Color32::from_rgb(0x1d, 0x20, 0x24)));
        w::cover(p, &mut app.icons, ui.ctx(), pr, 3.0, tex.as_ref(), 1.0, k1, k3);
        if let Some(pos) = ui.ctx().pointer_hover_pos() {
            if pr.contains(pos) && inside {
                pic_hit = true;
                app.hover = Some(Tile { key: format!("album:{album_id}"), rect: r, pic: Some(pr) });
            }
        }
    }
    x += lead_w + 13.0;
    let right = r.right() - 6.0 - 34.0 - 13.0 - if tw > 0.0 { tw + 13.0 } else { 0.0 };
    let avail = (right - x).max(40.0);
    let (title_w, album_w) = if num { (avail, 0.0) } else { (avail * 1.3 / 2.3, avail / 2.3) };
    w::text(ui, p, Pos2::new(x, cy - 8.5), &title, 14.5, W::Regular, Color32::WHITE, title_w, Align2::LEFT_CENTER);
    let (_, open_artist) = w::link(ui, id.with("artista"), Pos2::new(x, cy + 2.0), &artist, 12.5, W::Regular, theme::dim(), Color32::WHITE, title_w, !artist_id.is_empty());
    if !num {
        let ax = x + title_w + 13.0;
        let label = if album.is_empty() { app.t.get("noAlbum2").to_string() } else { album.clone() };
        let g = w::galley(ui, &label, 12.5, W::Regular, theme::dim(), album_w);
        let (_, open_album) = w::link(ui, id.with("album"), Pos2::new(ax, cy - g.size().y / 2.0), &label, 12.5, W::Regular, theme::dim(), Color32::WHITE, album_w, !album.is_empty());
        if open_album { app.open_album(&album_id, now); return; }
    }
    if tw > 0.0 { w::text(ui, p, Pos2::new(r.right() - 6.0 - 34.0 - 13.0, cy), &time, 12.5, W::Regular, theme::dim(), 100.0, Align2::RIGHT_CENTER); }
    let dots_c = Pos2::new(r.right() - 6.0 - 17.0, cy);
    let show_dots = anim::flag(ui.ctx(), id.with("puntos"), inside || open, 150.0);
    let mut menu_at = None;
    if show_dots > 0.0 {
        let b = w::icon_btn(ui, &mut app.icons, id.with("opciones"), dots_c, 34.0, "dots", 18.0, 2.8, Fill::None, theme::alpha(Color32::WHITE, show_dots), None, theme::card2());
        if b.clicked() { menu_at = Some(Pos2::new(b.rect.right(), b.rect.bottom())); }
    }
    if resp.secondary_clicked() { menu_at = ui.ctx().pointer_latest_pos(); }
    if open_artist { app.open_artist(&artist_id, now); return; }
    if let Some(pos) = menu_at {
        let mut items: Vec<(&'static str, MenuAct)> = vec![("mPlay", MenuAct::Play(ids.clone(), i))];
        items.extend(super::overlay::song_items(app, &tid));
        if let Some(pl) = app.list_ctx.clone() {
            if pl != LIKED {
                if i > 0 { items.push(("mUp", MenuAct::PlMove(pl.clone(), i, i - 1))); }
                if i + 1 < ids.len() { items.push(("mDown", MenuAct::PlMove(pl.clone(), i, i + 1))); }
                items.push(("mRemovePl", MenuAct::PlRemove(pl, i, tid.clone())));
            }
        }
        let _ = (&album, &album_id, &artist_id);
        super::overlay::open_menu(app, pos, items, Some(format!("{tid}:{i}")), now);
        return;
    }
    if resp.clicked() || (pic_hit && resp.clicked()) {
        app.play_list(ids, i);
        app.peek = None;
    }
}

fn banner(app: &mut App, ui: &Ui, at: Pos2, width: f32) -> f32 {
    let p = ui.painter();
    let g = w::wrapped(ui, app.t.get("mpvMissing2"), 14.0, W::Regular, Color32::WHITE, width - 200.0, 4, Some(20.0));
    let h = g.size().y.max(32.0) + 24.0;
    let r = Rect::from_min_size(at, Vec2::new(width, h));
    p.rect_filled(r, 8.0, theme::mix(Color32::from_rgb(0xd9, 0x82, 0x2b), theme::card(), 0.2));
    p.galley(Pos2::new(r.left() + 16.0, r.center().y - g.size().y / 2.0), g, Color32::WHITE);
    let label = app.t.get("mpvPick").to_string();
    let bw = w::mini_width(ui, &label, true);
    if w::mini(ui, Id::new("aviso-mpv"), Pos2::new(r.right() - 16.0 - bw, r.center().y - 16.0), &label, true, app.pal_to.accent).clicked() {
        super::settings::pick_mpv(app);
    }
    h + 18.0
}

fn home(app: &mut App, ui: &Ui, o: Pos2, width: f32, now: f64) -> f32 {
    let at = Pos2::new(o.x + PAD, o.y + 18.0);
    let width = width - PAD * 2.0;
    let mut y = at.y;
    if app.missing { y += banner(app, ui, Pos2::new(at.x, y), width); }
    if app.cfg.folders.is_empty() {
        let bw = width.min(520.0);
        let g = w::wrapped(ui, app.t.get("emptyLib"), 14.0, W::Regular, theme::dim(), bw - 48.0, 6, Some(21.0));
        let r = Rect::from_min_size(Pos2::new(at.x + (width - bw) / 2.0, y + ui.ctx().content_rect().height() * 0.12), Vec2::new(bw, 24.0 * 2.0 + 30.0 + 14.0 + g.size().y + 14.0 + 32.0 + if dirs::audio_dir().map(|d| d.is_dir()).unwrap_or(false) { 26.0 } else { 0.0 }));
        let p = ui.painter();
        p.rect_filled(r, 10.0, theme::card());
        w::text(ui, p, Pos2::new(r.left() + 24.0, r.top() + 24.0), crate::NAME, 22.0, W::Bold, Color32::WHITE, bw, Align2::LEFT_TOP);
        let gy = r.top() + 24.0 + 30.0 + 14.0;
        let gh = g.size().y;
        p.galley(Pos2::new(r.left() + 24.0, gy), g, theme::dim());
        let music = dirs::audio_dir().filter(|d| d.is_dir());
        let by = gy + gh + 14.0;
        let bx = r.left() + 24.0;
        if let Some(m) = &music {
            let label = app.t.get("useMusic").to_string();
            if w::mini(ui, Id::new("usar-musica"), Pos2::new(bx, by), &label, true, app.pal_to.accent).clicked() { app.eng.add_folder(m); }
            let lw = w::mini_width(ui, &label, true);
            let other = app.t.get("otherFolder").to_string();
            if w::mini(ui, Id::new("primera-carpeta"), Pos2::new(bx + lw + 8.0, by), &other, false, app.pal_to.accent).clicked() { super::settings::add_folder(app); }
            w::text(ui, ui.painter(), Pos2::new(bx, by + 40.0), &crate::core::library::path_str(m), 12.0, W::Regular, theme::dim(), bw - 48.0, Align2::LEFT_TOP);
        } else {
            let label = app.t.get("addFolder").to_string();
            if w::mini(ui, Id::new("primera-carpeta"), Pos2::new(bx, by), &label, true, app.pal_to.accent).clicked() { super::settings::add_folder(app); }
        }
        return r.bottom() - o.y + 28.0;
    }
    if app.lib.albums.is_empty() {
        let s = match app.scanning { Some((d, t)) => app.t.fmt("scanning", &[&d.to_string(), &t.to_string()]), None => app.t.get("emptyLib").to_string() };
        let g = w::wrapped(ui, &s, 14.0, W::Regular, theme::dim(), width - 8.0, 6, Some(21.0));
        let h = g.size().y;
        ui.painter().galley(Pos2::new(at.x + 4.0, y + 14.0), g, theme::dim());
        return y - o.y + h + 60.0;
    }
    let lists = app.home_lists();
    let recent: Vec<Card> = lists[0].iter().map(|&i| Card::Album(i)).collect();
    let mut first = true;
    if !recent.is_empty() {
        let (h, _) = head(app, ui, Pos2::new(at.x, y), width, &app.t.get("recent").to_string(), None, &[], first);
        first = false;
        y += h;
        y += grid(app, ui, Pos2::new(at.x, y), width, &recent, Some(1), now, "recientes");
    }
    let added: Vec<Card> = lists[1].iter().map(|&i| Card::Album(i)).collect();
    let (h, _) = head(app, ui, Pos2::new(at.x, y), width, &app.t.get("added").to_string(), None, &[], first);
    y += h;
    y += grid(app, ui, Pos2::new(at.x, y), width, &added, Some(1), now, "agregados");
    let mine: Vec<Card> = lists[2].iter().map(|&i| Card::Album(i)).collect();
    let see = app.t.get("seeAll").to_string();
    let (h, hit) = head(app, ui, Pos2::new(at.x, y), width, &app.t.get("myAlbums").to_string(), None, &[(&see, false)], false);
    if hit.is_some() { app.go(Page::Albums, now); }
    y += h;
    y += grid(app, ui, Pos2::new(at.x, y), width, &mine, Some(2), now, "mios");
    y - o.y + 28.0
}

fn sort_label(app: &App, songs: bool) -> String {
    let mode = if songs { &app.cfg.sort_songs } else { &app.cfg.sort_albums };
    let k = match mode.as_str() { "title" => "sTitle", "album" => "sAlbum", "year" => "sYear", "added" => "sAdded", _ => "sArtist" };
    app.t.fmt("sortBy", &[app.t.get(k)])
}
fn sort_menu(app: &mut App, ui: &Ui, songs: bool, now: f64) {
    let modes: &[(&'static str, &'static str)] = if songs {
        &[("sArtist", "artist"), ("sTitle", "title"), ("sAlbum", "album"), ("sYear", "year"), ("sAdded", "added")]
    } else { &[("sArtist", "artist"), ("sTitle", "title"), ("sYear", "year"), ("sAdded", "added")] };
    let items = modes.iter().map(|&(k, m)| (k, MenuAct::Sort(songs, m))).collect();
    let pos = ui.ctx().pointer_latest_pos().unwrap_or_default() + Vec2::new(-20.0, 16.0);
    super::overlay::open_menu(app, pos, items, None, now);
}

fn albums(app: &mut App, ui: &Ui, o: Pos2, width: f32, now: f64) -> f32 {
    let at = Pos2::new(o.x + PAD, o.y + 18.0);
    let width = width - PAD * 2.0;
    let list: Vec<Card> = app.albums_sorted().iter().map(|&i| Card::Album(i)).collect();
    let sl = sort_label(app, false);
    let (h, hit) = head(app, ui, at, width, &app.t.get("albums").to_string(), Some(list.len().to_string()), &[(&sl, false)], true);
    if hit == Some(0) { sort_menu(app, ui, false, now); }
    let g = grid(app, ui, Pos2::new(at.x, at.y + h), width, &list, None, now, "todos");
    18.0 + h + g + 28.0
}

fn artists(app: &mut App, ui: &Ui, o: Pos2, width: f32, now: f64) -> f32 {
    let at = Pos2::new(o.x + PAD, o.y + 18.0);
    let width = width - PAD * 2.0;
    let list: Vec<Card> = app.ix.artists_sorted.iter().map(|&i| Card::Artist(i)).collect();
    let (h, _) = head(app, ui, at, width, &app.t.get("artists").to_string(), Some(list.len().to_string()), &[], true);
    let g = grid(app, ui, Pos2::new(at.x, at.y + h), width, &list, None, now, "todos");
    18.0 + h + g + 28.0
}

fn play_buttons(app: &mut App, hit: Option<usize>, ids: &Arc<Vec<String>>) {
    match hit {
        Some(0) if !ids.is_empty() => app.play_list(ids, 0),
        Some(1) if !ids.is_empty() => app.cmd(crate::core::player::Cmd::ShufflePlay(ids.to_vec())),
        _ => {}
    }
}

fn song_tabs(app: &mut App, ui: &Ui, at: Pos2, now: f64) -> f32 {
    let cur = match app.page { Page::Genres | Page::Genre(_) => 1, Page::Folders | Page::Folder(_) => 2, _ => 0 };
    let mut x = at.x;
    for (i, k) in ["allSongs", "genres", "folderView"].iter().enumerate() {
        let l = app.t.get(k).to_string();
        if w::mini(ui, Id::new(("vista-canciones", i)), Pos2::new(x, at.y), &l, i == cur, app.pal_to.accent).clicked() && i != cur {
            let pg = match i { 1 => Page::Genres, 2 => Page::Folders, _ => Page::Songs };
            app.back.clear();
            app.go(pg, now);
        }
        x += w::mini_width(ui, &l, i == cur) + 8.0;
    }
    40.0
}

fn groups(app: &mut App, ui: &Ui, o: Pos2, width: f32, folders: bool, now: f64) -> f32 {
    let at = Pos2::new(o.x + PAD, o.y + 18.0);
    let width = width - PAD * 2.0;
    let th = song_tabs(app, ui, at, now);
    let gs = if folders { app.folders() } else { app.genres() };
    let list: Vec<usize> = if folders && gs.roots.len() == 1 { let r = &gs.list[gs.roots[0]]; if r.own.is_empty() { r.subs.clone() } else { gs.roots.clone() } } else { gs.roots.clone() };
    let title = app.t.get(if folders { "folderView" } else { "genres" }).to_string();
    let (h, _) = head(app, ui, Pos2::new(at.x, at.y + th), width, &title, Some(list.len().to_string()), &[], true);
    let cards: Vec<Card> = list.iter().map(|&i| if folders { Card::Folder(i) } else { Card::Genre(i) }).collect();
    let g = grid(app, ui, Pos2::new(at.x, at.y + th + h), width, &cards, None, now, if folders { "carpetas" } else { "generos" });
    18.0 + th + h + g + 28.0
}

fn group(app: &mut App, ui: &Ui, o: Pos2, width: f32, folders: bool, key: &str, now: f64) -> f32 {
    let at = Pos2::new(o.x + PAD, o.y + 18.0);
    let width = width - PAD * 2.0;
    let gs = if folders { app.folders() } else { app.genres() };
    let Some(&gi) = gs.by_key.get(key) else { app.page = if folders { Page::Folders } else { Page::Genres }; return 0.0 };
    let g = &gs.list[gi];
    let th = song_tabs(app, ui, at, now);
    let secs: f64 = g.tracks.iter().filter_map(|t| app.track(t)).map(|t| t.duration).sum();
    let mut sub = vec![app.tracks_n(g.tracks.len()), w::total(secs)];
    if !g.subs.is_empty() { sub.insert(0, app.t.fmt("subfolders", &[&g.subs.len().to_string()])); }
    let sub = sub.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" • ");
    let (pa, sh) = (app.t.get("playAll").to_string(), app.t.get("shuffle").to_string());
    let ids = g.tracks.clone();
    let (h, hit) = head(app, ui, Pos2::new(at.x, at.y + th), width, &g.name, Some(sub), &[(&pa, true), (&sh, false)], true);
    play_buttons(app, hit, &ids);
    let mut y = at.y + th + h;
    if !g.subs.is_empty() {
        let cards: Vec<Card> = g.subs.iter().map(|&i| Card::Folder(i)).collect();
        y += grid(app, ui, Pos2::new(at.x, y), width, &cards, None, now, "subcarpetas");
    }
    let own = g.own.clone();
    if !own.is_empty() {
        if !g.subs.is_empty() {
            let (h2, _) = head(app, ui, Pos2::new(at.x, y), width, &app.t.get("songs").to_string(), Some(own.len().to_string()), &[], false);
            y += h2;
        }
        y += song_list(app, ui, Pos2::new(at.x, y), width, &own, false, now, false);
    }
    y - o.y + 28.0
}

fn songs(app: &mut App, ui: &Ui, o: Pos2, width: f32, now: f64) -> f32 {
    let at = Pos2::new(o.x + PAD, o.y + 18.0);
    let width = width - PAD * 2.0;
    let th = song_tabs(app, ui, at, now);
    let at = Pos2::new(at.x, at.y + th);
    let ids = app.songs_sorted();
    let (pa, sh, sl) = (app.t.get("playAll").to_string(), app.t.get("shuffle").to_string(), sort_label(app, true));
    let (h, hit) = head(app, ui, at, width, &app.t.get("songs").to_string(), Some(ids.len().to_string()), &[(&sl, false), (&pa, true), (&sh, false)], true);
    match hit { Some(0) => sort_menu(app, ui, true, now), Some(i) => play_buttons(app, Some(i - 1), &ids), None => {} }
    let l = song_list(app, ui, Pos2::new(at.x, at.y + h), width, &ids, false, now, false);
    18.0 + th + h + l + 28.0
}

fn playlists(app: &mut App, ui: &Ui, o: Pos2, width: f32, now: f64) -> f32 {
    let at = Pos2::new(o.x + PAD, o.y + 18.0);
    let width = width - PAD * 2.0;
    let mut list: Vec<Card> = vec![Card::Liked];
    list.extend((0..app.lists.playlists.len()).map(Card::Playlist));
    let (np, imp) = (app.t.get("newPl").to_string(), app.t.get("m3uImport").to_string());
    let (h, hit) = head(app, ui, at, width, &app.t.get("playlists").to_string(), Some(app.lists.playlists.len().to_string()), &[(&imp, false), (&np, true)], true);
    if hit == Some(1) { app.prompt = Some(Prompt { kind: PromptKind::New(Arc::new(vec![])), text: String::new(), at: now }); }
    if hit == Some(0) { super::overlay::import_m3u(app, now); }
    let g = grid(app, ui, Pos2::new(at.x, at.y + h), width, &list, None, now, "listas");
    let mut y = at.y + h + g;
    if app.lists.playlists.is_empty() {
        let note = w::wrapped(ui, app.t.get("emptyPls"), 14.0, W::Regular, theme::dim(), width.min(560.0), 4, Some(20.0));
        y += 18.0;
        let nh = note.size().y;
        ui.painter().galley(Pos2::new(at.x, y), note, theme::dim());
        y += nh;
    }
    if !app.lib.tracks.is_empty() {
        y += 18.0;
        let (h2, _) = head(app, ui, Pos2::new(at.x, y), width, &app.t.get("autoLists").to_string(), None, &[], false);
        y += h2;
        let auto: Vec<Card> = (0..super::app::AUTO.len()).map(Card::Auto).collect();
        y += grid(app, ui, Pos2::new(at.x, y), width, &auto, None, now, "automaticas");
    }
    y - o.y + 28.0
}

fn playlist(app: &mut App, ui: &Ui, o: Pos2, width: f32, id: &str, now: f64) -> f32 {
    let auto = super::app::is_auto(id);
    if id != LIKED && !auto && app.lists.get(id).is_none() { app.page = Page::Playlists; return 0.0; }
    let at = Pos2::new(o.x + PAD, o.y + 18.0);
    let width = width - PAD * 2.0;
    let ids = app.playlist_tracks(id);
    let name = app.playlist_name(id);
    let secs: f64 = ids.iter().filter_map(|t| app.track(t)).map(|t| t.duration).sum();
    let sub = [app.tracks_n(ids.len()), w::total(secs)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" • ");
    let (pa, sh) = (app.t.get("playAll").to_string(), app.t.get("shuffle").to_string());
    let (h, hit) = head(app, ui, at, width - 43.0, &name, Some(sub), &[(&pa, true), (&sh, false)], true);
    play_buttons(app, hit, &ids);
    let more = w::mini_icon(ui, &mut app.icons, Id::new(("pl-mas", id)), Pos2::new(at.x + width - 35.0, at.y + 1.0), "dots");
    if more.clicked() { group_menu(app, Pos2::new(more.rect.left(), more.rect.bottom() + 4.0), ids.clone(), None, None, Some(id.to_string()), now); }
    let mut y = at.y + h;
    if ids.is_empty() {
        let note = w::wrapped(ui, app.t.get(if id == LIKED { "emptyLiked" } else if auto { "autoEmpty" } else { "emptyPl" }), 14.0, W::Regular, theme::dim(), width.min(560.0), 4, Some(20.0));
        let nh = note.size().y;
        ui.painter().galley(Pos2::new(at.x, y + 6.0), note, theme::dim());
        y += nh + 6.0;
    } else {
        if !auto { app.list_ctx = Some(id.to_string()); }
        y += song_list(app, ui, Pos2::new(at.x, y), width, &ids, false, now, false);
        app.list_ctx = None;
    }
    y - o.y + 28.0
}

fn search(app: &mut App, ui: &Ui, o: Pos2, width: f32, q: &str, now: f64) -> f32 {
    let at = Pos2::new(o.x + PAD, o.y + 18.0);
    let width = width - PAD * 2.0;
    let key = Id::new("busqueda");
    #[derive(Clone)]
    struct Found { q: String, artists: Vec<usize>, albums: Vec<usize>, songs: Arc<Vec<String>>, lib: usize }
    let lib_ptr = Arc::as_ptr(&app.lib) as usize;
    let found = ui.ctx().data(|d| d.get_temp::<Found>(key)).filter(|f| f.lib == lib_ptr && f.q == q).unwrap_or_else(|| {
        let wq = w::fold(q).trim().to_string();
        let has = |s: &[&str]| s.iter().any(|x| w::fold(x).contains(&wq));
        let artists: Vec<usize> = app.ix.artists_sorted.iter().copied().filter(|&i| has(&[&app.lib.artists[i].name])).take(24).collect();
        let albums: Vec<usize> = app.ix.albums_sorted.iter().copied().filter(|&i| { let a = &app.lib.albums[i]; has(&[&a.title, &a.artist]) }).take(48).collect();
        let songs: Vec<String> = app.lib.tracks.iter().filter(|t| has(&[&t.title, &t.artist, &t.album])).take(400).map(|t| t.id.clone()).collect();
        let f = Found { q: q.to_string(), artists, albums, songs: Arc::new(songs), lib: lib_ptr };
        ui.ctx().data_mut(|d| d.insert_temp(key, f.clone()));
        f
    });
    if found.artists.is_empty() && found.albums.is_empty() && found.songs.is_empty() {
        let s = app.t.fmt("noResults", &[q]);
        w::text(ui, ui.painter(), Pos2::new(at.x + 4.0, at.y + 24.0), &s, 14.0, W::Regular, theme::dim(), width, Align2::LEFT_CENTER);
        return 80.0;
    }
    let mut y = at.y;
    let mut first = true;
    if !found.artists.is_empty() {
        let (h, _) = head(app, ui, Pos2::new(at.x, y), width, &app.t.get("artists").to_string(), None, &[], first);
        first = false;
        y += h;
        let c: Vec<Card> = found.artists.iter().map(|&i| Card::Artist(i)).collect();
        y += grid(app, ui, Pos2::new(at.x, y), width, &c, Some(1), now, "b-artistas");
    }
    if !found.albums.is_empty() {
        let (h, _) = head(app, ui, Pos2::new(at.x, y), width, &app.t.get("albums").to_string(), None, &[], first);
        first = false;
        y += h;
        let c: Vec<Card> = found.albums.iter().map(|&i| Card::Album(i)).collect();
        y += grid(app, ui, Pos2::new(at.x, y), width, &c, Some(2), now, "b-albumes");
    }
    if !found.songs.is_empty() {
        let (h, _) = head(app, ui, Pos2::new(at.x, y), width, &app.t.get("songs").to_string(), Some(found.songs.len().to_string()), &[], first);
        y += h;
        y += song_list(app, ui, Pos2::new(at.x, y), width, &found.songs, false, now, false);
    }
    y - o.y + 28.0
}

fn artist(app: &mut App, ui: &Ui, o: Pos2, width: f32, id: &str, now: f64) -> f32 {
    let Some(&ri) = app.ix.artist.get(id) else { return 0.0 };
    let lib = app.lib.clone();
    let r = &lib.artists[ri];
    let Some(memo) = app.ix.memo("artista", id, || {
        let mut albums: Vec<usize> = r.albums.iter().filter_map(|x| app.ix.album.get(x).copied()).collect();
        albums.sort_by_cached_key(|&a| (std::cmp::Reverse(lib.albums[a].year), w::fold(&lib.albums[a].title)));
        let songs: Arc<Vec<String>> = Arc::new(albums.iter().flat_map(|&a| lib.albums[a].tracks.iter()).map(|&t| &lib.tracks[t]).filter(|t| t.artist_ids.iter().any(|x| x == id)).map(|t| t.id.clone()).collect());
        Some((albums, songs))
    }) else { return 0.0 };
    let (albums, songs) = (&memo.0, memo.1.clone());
    let wh = ui.ctx().content_rect().height();
    let hh = (wh * 0.34).clamp(220.0, 380.0);
    let hr = Rect::from_min_size(o, Vec2::new(width, hh));
    let cover = albums.iter().map(|&a| lib.albums[a].cover.clone()).find(|c| !c.is_empty()).unwrap_or_default();
    let p = ui.painter();
    if let Some(t) = app.img.get(&cover, Kind::Blur).map(|t| (t.tex.clone(), t.at)) {
        let a = ((now - t.1) as f32 / 1.1).clamp(0.0, 1.0) * if app.cfg.theme == "black" { 0.55 } else { 1.0 };
        if a < 1.0 { ui.ctx().request_repaint(); }
        masked_image(p, hr, &t.0, a);
    }
    vgrad(p, hr, &[(0.0, theme::rgba(8, 9, 11, 0.25)), (0.38, theme::rgba(8, 9, 11, 0.06)), (1.0, theme::rgba(8, 9, 11, 0.5))]);
    let name_size = (ui.ctx().content_rect().width() * 0.03).clamp(30.0, 54.0);
    let sub = [if albums.len() == 1 { app.t.get("album1").to_string() } else { app.t.fmt("albumsN", &[&albums.len().to_string()]) }, app.tracks_n(songs.len())].join(" · ");
    let by = hr.bottom() - 22.0 - 32.0;
    w::text(ui, p, Pos2::new(hr.left() + PAD, by - 14.0), &sub, 14.0, W::Regular, theme::white(0.85), width - PAD * 2.0, Align2::LEFT_BOTTOM);
    let g = w::wrapped(ui, &r.name, name_size, W::Bold, Color32::WHITE, width - PAD * 2.0, 2, Some(name_size * 1.15));
    let gy = by - 14.0 - 20.0 - 6.0 - g.size().y;
    p.galley(Pos2::new(hr.left() + PAD, gy), g, Color32::WHITE);
    let (pa, sh) = (app.t.get("playAll").to_string(), app.t.get("shuffle").to_string());
    let x0 = hr.left() + PAD;
    if w::mini(ui, Id::new("art-todo"), Pos2::new(x0, by), &pa, true, app.pal_to.accent).clicked() { play_buttons(app, Some(0), &songs); }
    let x1 = x0 + w::mini_width(ui, &pa, true) + 8.0;
    if w::mini(ui, Id::new("art-mezcla"), Pos2::new(x1, by), &sh, false, app.pal_to.accent).clicked() { play_buttons(app, Some(1), &songs); }
    let more = w::mini_icon(ui, &mut app.icons, Id::new("art-mas"), Pos2::new(x1 + w::mini_width(ui, &sh, false) + 8.0, by), "dots");
    if more.clicked() { group_menu(app, Pos2::new(more.rect.left(), more.rect.bottom() + 4.0), songs.clone(), None, None, None, now); }
    let at = Pos2::new(o.x + PAD, hr.bottom() + 8.0);
    let iw = width - PAD * 2.0;
    let mut y = at.y;
    let (h, _) = head(app, ui, Pos2::new(at.x, y), iw, &app.t.get("albums").to_string(), None, &[], false);
    y += h;
    let cards: Vec<Card> = albums.iter().map(|&a| Card::Album(a)).collect();
    y += grid(app, ui, Pos2::new(at.x, y), iw, &cards, None, now, "discos");
    let (h, _) = head(app, ui, Pos2::new(at.x, y), iw, &app.t.get("songs").to_string(), Some(songs.len().to_string()), &[], false);
    y += h;
    y += song_list(app, ui, Pos2::new(at.x, y), iw, &songs, false, now, false);
    y - o.y + 28.0
}

struct AlbumInfo {
    id: String,
    title: String,
    artist: String,
    artist_id: Option<String>,
    kind: String,
    cover: String,
    ids: Arc<Vec<String>>,
    facts: Vec<(String, String)>,
    sub1: String,
    sub2: String,
    more: Vec<usize>,
}

fn album_info(app: &App, id: &str) -> Option<AlbumInfo> {
    let a = app.album(id)?;
    let ids: Arc<Vec<String>> = Arc::new(a.tracks.iter().map(|&t| app.lib.tracks[t].id.clone()).collect());
    let mut kinds: Vec<String> = vec![];
    for &t in &a.tracks {
        let q = App::quality(&app.lib.tracks[t]);
        if !kinds.contains(&q) { kinds.push(q); }
    }
    let secs = app.album_secs(a);
    let mut facts = vec![];
    let mut fact = |k: &str, v: String| if !v.is_empty() { facts.push((app.t.get(k).to_string(), v)); };
    fact("quality", kinds.into_iter().take(3).collect::<Vec<_>>().join(" / "));
    fact("genre", a.genre.clone());
    fact("year", if a.year > 0 { a.year.to_string() } else { String::new() });
    fact("duration", w::total(secs));
    let kind = if a.kind.is_empty() { app.t.get("albumKind").to_string() } else { let mut c = a.kind.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
    let artist_id = if a.artist.is_empty() { None } else { app.artist_of(&a.artist) };
    let more = artist_id.as_ref().and_then(|r| app.ix.artist.get(r)).map(|&ri| {
        let mut m: Vec<usize> = app.lib.artists[ri].albums.iter().filter(|x| *x != &a.id).filter_map(|x| app.ix.album.get(x).copied()).collect();
        m.sort_by(|&x, &y| app.lib.albums[y].year.cmp(&app.lib.albums[x].year));
        m
    }).unwrap_or_default();
    Some(AlbumInfo {
        id: a.id.clone(), title: a.title.clone(), artist: app.album_artist(a), artist_id, cover: a.cover.clone(), ids,
        sub1: [kind.clone(), if a.year > 0 { a.year.to_string() } else { String::new() }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" • "),
        sub2: [app.tracks_n(a.tracks.len()), w::total(secs)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" • "),
        kind, facts, more,
    })
}

fn album_head(app: &mut App, ui: &Ui, r: Rect, info: &AlbumInfo, now: f64, fill: bool) -> f32 {
    let vw = ui.ctx().content_rect().width();
    let vh = ui.ctx().content_rect().height();
    let p = ui.painter();
    let art_w = (vw * 0.12).clamp(130.0, 210.0);
    let kind_size = (vw * 0.021).clamp(22.0, 38.0);
    let mut y = r.top() + 24.0;
    w::text(ui, p, Pos2::new(r.left(), y), &info.kind.to_uppercase(), kind_size, W::Semi, theme::white(0.75), r.width(), Align2::LEFT_TOP);
    y += kind_size * 1.1;
    let title_size = (vw * 0.016).clamp(19.0, 28.0);
    let col2 = r.width() - art_w - 18.0;
    let tg = w::wrapped(ui, &info.title, title_size, W::Bold, Color32::WHITE, col2, 4, Some(title_size * 1.2));
    let s1 = w::galley(ui, &info.sub1, 13.0, W::Regular, theme::dim(), col2);
    let s2 = w::galley(ui, &info.sub2, 13.0, W::Regular, theme::dim(), col2);
    let words_h = tg.size().y + 6.0 + 22.0 + 4.0 + 39.0;
    let block = art_w.max(words_h);
    let acts_h = 18.0 + 32.0;
    let bottom_pad = (vh * 0.04).clamp(20.0, 40.0);
    let block_top = if fill { (r.bottom() - bottom_pad - acts_h - block).max(y + 24.0) } else { y + 24.0 + facts_height(ui, info, r.width()) + 22.0 };
    let fh = facts_height(ui, info, r.width());
    let facts_bottom = block_top - 22.0;
    let facts_top = (facts_bottom - fh).max(y + 24.0);
    let fclip = Rect::from_min_max(Pos2::new(r.left(), y + 24.0), Pos2::new(r.right(), facts_bottom));
    draw_facts(ui, &p.with_clip_rect(fclip.intersect(ui.clip_rect())), Pos2::new(r.left(), facts_top), info, r.width());
    let art = Rect::from_min_size(Pos2::new(r.left(), block_top + (block - art_w) / 2.0), Vec2::splat(art_w));
    w::shadow(p, art, 6.0, 34.0, Vec2::new(0.0, 10.0), theme::black(0.4));
    let tex = app.img.cover(&info.cover, art.width() * ui.ctx().pixels_per_point()).map(|t| t.0);
    let pal = app.img.palette(&info.cover);
    let (k1, k3) = pal.map(|p| (p.strip[0], p.strip[2])).unwrap_or((Color32::from_rgb(0x3a, 0x40, 0x46), Color32::from_rgb(0x1d, 0x20, 0x24)));
    w::cover(p, &mut app.icons, ui.ctx(), art, 6.0, tex.as_ref(), 1.0, k1, k3);
    if w::hit(ui, art, Id::new(("portada-album", &info.id))).clicked() { app.play_list(&info.ids, 0); }
    let x2 = r.left() + art_w + 18.0;
    let text_h = tg.size().y + 6.0 + 22.0 + 4.0 + s1.size().y + s2.size().y;
    let ty = art.center().y + (art_w / 2.0).min(block / 2.0) - text_h - 4.0;
    let ty = ty.max(block_top);
    let th = tg.size().y;
    p.galley(Pos2::new(x2, ty), tg, Color32::WHITE);
    let by = ty + th + 6.0;
    let (_, go_artist) = w::link(ui, Id::new(("alby", &info.id)), Pos2::new(x2, by), &info.artist, 17.0, W::Italic, Color32::WHITE, Color32::WHITE, col2, info.artist_id.is_some());
    let sy = by + 22.0 + 4.0;
    let s1h = s1.size().y;
    p.galley(Pos2::new(x2, sy), s1, theme::dim());
    p.galley(Pos2::new(x2, sy + s1h), s2, theme::dim());
    let ay = block_top + block + 18.0;
    let (pa, sh) = (app.t.get("playAll").to_string(), app.t.get("shuffle").to_string());
    if w::mini(ui, Id::new(("al-todo", &info.id)), Pos2::new(r.left(), ay), &pa, true, app.pal_to.accent).clicked() { play_buttons(app, Some(0), &info.ids); }
    let x1 = r.left() + w::mini_width(ui, &pa, true) + 8.0;
    if w::mini(ui, Id::new(("al-mezcla", &info.id)), Pos2::new(x1, ay), &sh, false, app.pal_to.accent).clicked() { play_buttons(app, Some(1), &info.ids); }
    let x2b = x1 + w::mini_width(ui, &sh, false) + 8.0;
    let more = w::mini_icon(ui, &mut app.icons, Id::new(("al-mas", &info.id)), Pos2::new(x2b, ay), "dots");
    if more.clicked() { group_menu(app, Pos2::new(more.rect.left(), more.rect.bottom() + 4.0), info.ids.clone(), None, info.artist_id.clone(), None, now); }
    if go_artist { if let Some(a) = info.artist_id.clone() { app.open_artist(&a, now); } }
    ay + 32.0 + bottom_pad - r.top()
}

fn facts_height(ui: &Ui, info: &AlbumInfo, width: f32) -> f32 {
    let kw = info.facts.iter().map(|(k, _)| w::galley(ui, k, 14.5, W::Regular, theme::dim(), 300.0).size().x).fold(0.0, f32::max);
    info.facts.iter().map(|(_, v)| w::wrapped(ui, v, 14.5, W::Regular, Color32::WHITE, width - kw - 28.0, 3, Some(21.75)).size().y + 6.0).sum::<f32>()
}
fn draw_facts(ui: &Ui, p: &egui::Painter, at: Pos2, info: &AlbumInfo, width: f32) {
    let kw = info.facts.iter().map(|(k, _)| w::galley(ui, k, 14.5, W::Regular, theme::dim(), 300.0).size().x).fold(0.0, f32::max);
    let mut y = at.y;
    for (k, v) in &info.facts {
        let g = w::galley(ui, k, 14.5, W::Regular, theme::dim(), 300.0);
        p.galley(Pos2::new(at.x, y + 2.0), g, theme::dim());
        let vg = w::wrapped(ui, v, 14.5, W::Regular, theme::white(0.92), width - kw - 28.0, 3, Some(21.75));
        let h = vg.size().y;
        p.galley(Pos2::new(at.x + kw + 18.0, y), vg, theme::white(0.92));
        y += h + 6.0;
    }
}

fn album_list(app: &mut App, ui: &Ui, at: Pos2, width: f32, info: &AlbumInfo, now: f64) -> f32 {
    let al = app.img.palette(&info.cover).map(|p| p.deep[0]).unwrap_or(app.pal_to.deep[0]);
    let n = info.ids.len();
    let multi = {
        let mut set = std::collections::HashSet::new();
        for id in info.ids.iter() { if let Some(t) = app.track(id) { set.insert(t.disc); } }
        set.len() > 1
    };
    let discs = if multi { let mut d = 0; let mut last = None; for id in info.ids.iter() { let x = app.track(id).map(|t| t.disc); if x != last { d += 1; last = x; } } d } else { 0 };
    let inner_h = n as f32 * 54.0 + discs as f32 * 33.0;
    let box_r = Rect::from_min_size(at, Vec2::new(width, inner_h + 14.0));
    let bg = if app.cfg.theme == "black" { Color32::from_rgb(0x12, 0x12, 0x12) } else {
        let a = 0.25 + 0.42 * 0.75;
        let mixc = |c: u8, g: u8| ((c as f32 * 0.25 + g as f32 * 0.42 * 0.75) / a) as u8;
        theme::rgba(mixc(al.r(), 66), mixc(al.g(), 68), mixc(al.b(), 72), a)
    };
    ui.painter().rect_filled(box_r, 8.0, bg);
    let l = song_list(app, ui, Pos2::new(at.x + 6.0, at.y + 6.0), width - 12.0, &info.ids, true, now, true);
    let mut y = at.y + l + 14.0;
    if !info.more.is_empty() {
        y += 28.0;
        w::text(ui, ui.painter(), Pos2::new(at.x, y), &info.artist, 22.0, W::Bold, Color32::WHITE, width, Align2::LEFT_TOP);
        y += 29.0 + 12.0;
        let cards: Vec<Card> = info.more.iter().map(|&i| Card::Album(i)).collect();
        y += grid(app, ui, Pos2::new(at.x, y), width, &cards, None, now, "discos");
    }
    y - at.y + 28.0
}

fn album_wide(app: &mut App, ui: &mut Ui, area: Rect, id: &str, now: f64, _pal: &Palette) {
    let Some(info) = app.ix.memo("album", &format!("{id}|{}", app.t.lang), || album_info(app, id)) else { return };
    let ctx = ui.ctx().clone();
    let vw = ctx.content_rect().width();
    let left_pad = (vw * 0.034).clamp(20.0, 60.0);
    let gap = (vw * 0.03).clamp(24.0, 48.0);
    let inner = Rect::from_min_max(Pos2::new(area.left() + left_pad, area.top()), Pos2::new(area.right() - 24.0, area.bottom()));
    let head_w = (inner.width() * 0.38).min(480.0);
    let t1 = anim::out(anim::progress(&ctx, app.page_at, 420.0, 0.0));
    let t2 = anim::out(anim::progress(&ctx, app.page_at, 460.0, 50.0));
    let hr = Rect::from_min_size(Pos2::new(inner.left() - 26.0 * (1.0 - t1), inner.top()), Vec2::new(head_w, inner.height()));
    {
        let mut hu = ui.new_child(egui::UiBuilder::new().max_rect(hr).id_salt("cabeza-album"));
        hu.set_clip_rect(Rect::from_min_max(Pos2::new(area.left(), hr.top()), Pos2::new(hr.right(), hr.bottom())).intersect(area));
        hu.set_opacity(t1);
        album_head(app, &hu, hr, &info, now, true);
    }
    let lr = Rect::from_min_max(Pos2::new(inner.left() + head_w + gap, inner.top() + 34.0 * (1.0 - t2)), Pos2::new(inner.right() + 24.0, inner.bottom() + 34.0 * (1.0 - t2)));
    let mut lu = ui.new_child(egui::UiBuilder::new().max_rect(lr).id_salt("lista-album"));
    lu.set_clip_rect(Rect::from_min_max(Pos2::new(lr.left(), area.top()), area.max));
    lu.set_opacity(t2);
    let salt = (app.page.key(), (app.page_at * 1000.0) as i64);
    let modal = app.now.open || w::wheel_taken(ui, app.settings || app.prompt.is_some(), app.peek.is_some());
    let out = egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).scroll_source(crate::ui::widgets::wheel_src(!modal)).show_viewport(&mut lu, |ui, _| {
        let o = ui.max_rect().min;
        let width = ui.max_rect().width() - 8.0 - 8.0;
        let h = album_list(app, ui, Pos2::new(o.x, o.y + 24.0), width, &info, now);
        ui.allocate_rect(Rect::from_min_size(o, Vec2::new(width, h + 24.0)), Sense::hover());
    });
    let key = Id::new("desplazamiento");
    let before = ctx.data(|d| d.get_temp::<f32>(key)).unwrap_or(out.state.offset().y);
    if (before - out.state.offset().y).abs() > 0.5 { app.peek = None; app.pending = None; app.menu = None; }
    ctx.data_mut(|d| d.insert_temp(key, out.state.offset().y));
}

fn album_narrow(app: &mut App, ui: &Ui, o: Pos2, width: f32, id: &str, now: f64, _pal: &Palette) -> f32 {
    let Some(info) = app.ix.memo("album", &format!("{id}|{}", app.t.lang), || album_info(app, id)) else { return 0.0 };
    let vw = ui.ctx().content_rect().width();
    let left_pad = (vw * 0.034).clamp(20.0, 60.0);
    let r = Rect::from_min_size(Pos2::new(o.x + left_pad, o.y), Vec2::new(width - left_pad - 24.0, 2000.0));
    let h = album_head(app, ui, r, &info, now, false);
    let l = album_list(app, ui, Pos2::new(r.left(), o.y + h + 24.0), r.width(), &info, now);
    h + 24.0 + l
}

pub fn blurred_bg(app: &mut App, p: &egui::Painter, r: Rect, cover: &str, now: f64, album: bool) {
    #[derive(Clone, Default)]
    struct Fade { prev: String, cur: String, start: Option<f64> }
    let key = Id::new(("fondo", album));
    let mut f = p.ctx().data(|d| d.get_temp::<Fade>(key)).unwrap_or_default();
    if f.cur != cover {
        if f.start.is_some() { f.prev = std::mem::take(&mut f.cur); }
        f.cur = cover.to_string();
        f.start = None;
    }
    let cur = app.img.get(cover, Kind::Blur).map(|t| t.tex.clone());
    if cur.is_some() && f.start.is_none() { f.start = Some(now); }
    let a = f.start.map(|s| ((now - s) as f32 / 1.1).clamp(0.0, 1.0)).unwrap_or(0.0);
    if a < 1.0 {
        if let Some(t) = app.img.get(&f.prev.clone(), Kind::Blur).map(|t| t.tex.clone()) { cover_image(p, r, &t, 1.0); }
        if f.start.is_some() { p.ctx().request_repaint(); }
    }
    if let Some(t) = &cur { cover_image(p, r, t, a); }
    p.ctx().data_mut(|d| d.insert_temp(key, f));
    if album {
        vgrad(p, r, &[(0.0, theme::rgba(8, 9, 11, 0.5)), (0.4, theme::rgba(8, 9, 11, 0.36)), (1.0, theme::rgba(8, 9, 11, 0.68))]);
        hgrad(p, r, &[(0.0, theme::rgba(8, 9, 11, 0.34)), (0.46, theme::rgba(8, 9, 11, 0.0)), (1.0, theme::rgba(8, 9, 11, 0.0))]);
        p.rect_filled(r, 0.0, theme::rgba(8, 9, 11, 0.32));
    } else {
        vgrad(p, r, &[(0.0, theme::rgba(8, 9, 11, 0.4)), (0.4, theme::rgba(8, 9, 11, 0.22)), (1.0, theme::rgba(8, 9, 11, 0.62))]);
        p.rect_filled(r, 0.0, theme::rgba(8, 9, 11, 0.34));
    }
}

pub fn cover_image(p: &egui::Painter, r: Rect, tex: &egui::TextureHandle, alpha: f32) {
    let [tw, th] = tex.size();
    let (tw, th) = (tw as f32, th as f32);
    let k = (r.width() / tw).max(r.height() / th);
    let (uw, uh) = (r.width() / (tw * k), r.height() / (th * k));
    let uv = Rect::from_min_max(Pos2::new((1.0 - uw) / 2.0, (1.0 - uh) / 2.0), Pos2::new((1.0 + uw) / 2.0, (1.0 + uh) / 2.0));
    p.image(tex.id(), r, uv, Color32::WHITE.gamma_multiply(alpha));
}

fn masked_image(p: &egui::Painter, r: Rect, tex: &egui::TextureHandle, alpha: f32) {
    let [tw, th] = tex.size();
    let (tw, th) = (tw as f32, th as f32);
    let k = (r.width() / tw).max(r.height() / th);
    let (uw, uh) = (r.width() / (tw * k), r.height() / (th * k));
    let (u0, v0) = ((1.0 - uw) / 2.0, (1.0 - uh) / 2.0);
    let n = 12;
    let mut m = Mesh::with_texture(tex.id());
    for j in 0..=n {
        for i in 0..=n {
            let (fx, fy) = (i as f32 / n as f32, j as f32 / n as f32);
            let a = (if fy < 0.45 { 1.0 } else { 1.0 - (fy - 0.45) / 0.55 }) * (if fx < 0.68 { 1.0 } else { 1.0 - (fx - 0.68) / 0.32 });
            m.vertices.push(egui::epaint::Vertex { pos: Pos2::new(r.left() + fx * r.width(), r.top() + fy * r.height()), uv: Pos2::new(u0 + fx * uw, v0 + fy * uh), color: Color32::WHITE.gamma_multiply(a * alpha) });
        }
    }
    let wv = n + 1;
    for j in 0..n {
        for i in 0..n {
            let a = (j * wv + i) as u32;
            m.add_triangle(a, a + 1, a + wv as u32 + 1);
            m.add_triangle(a, a + wv as u32 + 1, a + wv as u32);
        }
    }
    p.add(Shape::mesh(m));
}

pub fn vgrad(p: &egui::Painter, r: Rect, stops: &[(f32, Color32)]) {
    let mut m = Mesh::default();
    for (i, (t, c)) in stops.iter().enumerate() {
        let y = r.top() + r.height() * t;
        m.colored_vertex(Pos2::new(r.left(), y), *c);
        m.colored_vertex(Pos2::new(r.right(), y), *c);
        if i > 0 {
            let b = (i * 2) as u32;
            m.add_triangle(b - 2, b - 1, b + 1);
            m.add_triangle(b - 2, b + 1, b);
        }
    }
    p.add(Shape::mesh(m));
}
pub fn hgrad(p: &egui::Painter, r: Rect, stops: &[(f32, Color32)]) {
    let mut m = Mesh::default();
    for (i, (t, c)) in stops.iter().enumerate() {
        let x = r.left() + r.width() * t;
        m.colored_vertex(Pos2::new(x, r.top()), *c);
        m.colored_vertex(Pos2::new(x, r.bottom()), *c);
        if i > 0 {
            let b = (i * 2) as u32;
            m.add_triangle(b - 2, b - 1, b + 1);
            m.add_triangle(b - 2, b + 1, b);
        }
    }
    p.add(Shape::mesh(m));
}

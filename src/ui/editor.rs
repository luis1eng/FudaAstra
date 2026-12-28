use super::app::{App, Prompt, PromptKind};
use super::theme::{self, Palette};
use super::widgets::{self as w, W};
use crate::core::tags::{self, Edit};
use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::sync::Arc;

pub struct Editor {
    pub ids: Arc<Vec<String>>,
    pub fields: Vec<(&'static str, String, String)>,
    pub cover: Option<Option<Vec<u8>>>,
    pub preview: Option<egui::TextureHandle>,
    pub cover_name: String,
    pub folder_img: bool,
}

pub fn open(app: &mut App, ids: &Arc<Vec<String>>, now: f64) {
    let tracks: Vec<_> = ids.iter().filter_map(|id| app.track(id)).filter(|t| tags::can_edit(&t.path)).cloned().collect();
    let Some(first) = tracks.first() else { let s = app.t.get("tagUnsupported").to_string(); app.toast(s, now); return };
    let same = |f: &dyn Fn(&crate::core::library::Track) -> String| { let v = f(first); if tracks.iter().all(|t| f(t) == v) { v } else { String::new() } };
    let num = |n: u32| if n > 0 { n.to_string() } else { String::new() };
    let mut fields: Vec<(&'static str, String)> = vec![];
    if tracks.len() == 1 { fields.push(("tagTitle", first.title.clone())); }
    fields.push(("tagArtist", same(&|t| t.artist.clone())));
    fields.push(("tagAlbum", same(&|t| t.album.clone())));
    fields.push(("tagAlbumArtist", same(&|t| t.album_artist.clone())));
    fields.push(("tagYear", same(&|t| num(t.year))));
    if tracks.len() == 1 { fields.push(("tagTrack", num(first.track))); }
    fields.push(("tagGenre", same(&|t| t.genre.clone())));
    let cover_name = app.cover_of_album(&first.album_id);
    let folder_img = app.album(&first.album_id).and_then(|a| std::fs::read_dir(&a.dir).ok())
        .is_some_and(|mut rd| rd.any(|e| e.is_ok_and(|e| crate::core::library::is_cover_name(&e.file_name().to_string_lossy()))));
    let ed = Editor {
        ids: Arc::new(tracks.iter().map(|t| t.id.clone()).collect()),
        fields: fields.into_iter().map(|(k, v)| (k, v.clone(), v)).collect(),
        cover: None, preview: None, cover_name, folder_img,
    };
    app.menu = None;
    app.peek = None;
    app.prompt = Some(Prompt { kind: PromptKind::Tags(Box::new(ed)), text: String::new(), at: now });
}

fn edit(ed: &Editor) -> Edit {
    let mut e = Edit { cover: ed.cover.clone(), ..Default::default() };
    for (k, old, new) in &ed.fields {
        if new.trim() == old.trim() { continue; }
        let text = Some(new.trim().to_string());
        let n = if new.trim().is_empty() { Some(0) } else { new.trim().parse::<u32>().ok() };
        match *k {
            "tagTitle" => e.title = text,
            "tagArtist" => e.artist = text,
            "tagAlbum" => e.album = text,
            "tagAlbumArtist" => e.album_artist = text,
            "tagGenre" => e.genre = text,
            "tagYear" => e.year = n.filter(|y| *y == 0 || (1000..3000).contains(y)),
            _ => e.track = n,
        }
    }
    e
}

fn pick_cover(app: &mut App, ctx: &egui::Context, now: f64) {
    let title = app.t.get("coverChange").to_string();
    let Some(f) = rfd::FileDialog::new().set_title(&title).add_filter("Image", &["jpg", "jpeg", "png", "webp", "bmp", "gif"]).pick_file() else { return };
    match tags::cover_jpeg(&f) {
        Ok(jpg) => {
            let preview = image::load_from_memory(&jpg).ok().map(|i| {
                let i = i.thumbnail(320, 320).to_rgba8();
                ctx.load_texture("portada-nueva", egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i), egui::TextureOptions::LINEAR)
            });
            if let Some(PromptKind::Tags(ed)) = app.prompt.as_mut().map(|p| &mut p.kind) { ed.cover = Some(Some(jpg)); ed.preview = preview; }
        }
        Err(_) => { let s = app.t.get("coverBad").to_string(); app.toast(s, now); }
    }
}

pub fn show(app: &mut App, u: &mut Ui, full: Rect, now: f64, pal: &Palette, black: bool, t: f32) {
    let ctx = u.ctx().clone();
    let p = u.painter().clone();
    let Some(PromptKind::Tags(ed)) = app.prompt.as_ref().map(|p| &p.kind) else { return };
    let (n, nf, folder_img, cover_name) = (ed.ids.len(), ed.fields.len(), ed.folder_img, ed.cover_name.clone());
    let preview = ed.preview.clone();
    let cover_state = ed.cover.as_ref().map(|c| c.is_some());
    let wdt = 560.0;
    let side = 150.0;
    let row = 58.0;
    let note = folder_img.then(|| w::wrapped(u, app.t.get("coverFolder"), 12.0, W::Regular, theme::white(0.66), side, 6, Some(16.0)));
    let left_h = side + 12.0 + 32.0 + 8.0 + 32.0 + note.as_ref().map(|g| g.size().y + 10.0).unwrap_or(0.0);
    let body_h = (nf as f32 * row).max(left_h);
    let h = 20.0 + 26.0 + 22.0 + 16.0 + body_h + 18.0 + 34.0 + 20.0;
    let r = Rect::from_center_size(full.center() - Vec2::new(0.0, 40.0 * (1.0 - t)), Vec2::new(wdt, h));
    w::panel_box(&p, r, 12.0, super::overlay::box_fill(pal, black));
    u.interact(r, Id::new("editor-caja"), Sense::click());
    let title = app.t.get(if n == 1 { "editTags" } else { "editAlbum" }).to_string();
    w::text(u, &p, Pos2::new(r.left() + 20.0, r.top() + 33.0), &title, 18.0, W::Bold, Color32::WHITE, wdt - 40.0, Align2::LEFT_CENTER);
    let sub = if n == 1 { app.track(&ed.ids[0]).and_then(|t| std::path::Path::new(&t.path).file_name().map(|f| f.to_string_lossy().into_owned())).unwrap_or_default() } else { app.tracks_n(n) };
    w::text(u, &p, Pos2::new(r.left() + 20.0, r.top() + 57.0), &sub, 12.5, W::Regular, theme::white(0.66), wdt - 40.0, Align2::LEFT_CENTER);
    let top = r.top() + 20.0 + 26.0 + 22.0 + 16.0;
    let art = Rect::from_min_size(Pos2::new(r.left() + 20.0, top), Vec2::splat(side));
    match (cover_state, &preview) {
        (Some(true), Some(tx)) => super::pages::cover_image(&p, art, tx, 1.0),
        (Some(false), _) => w::cover(&p, &mut app.icons, &ctx, art, 7.0, None, 1.0, pal.strip[0], pal.strip[2]),
        _ => {
            let tex = app.img.cover(&cover_name, side * ctx.pixels_per_point()).map(|t| t.0);
            w::cover(&p, &mut app.icons, &ctx, art, 7.0, tex.as_ref(), 1.0, pal.strip[0], pal.strip[2]);
        }
    }
    let (ch, rm) = (app.t.get("coverChange").to_string(), app.t.get("coverRemove").to_string());
    let change = w::mini(u, Id::new("editor-cambiar"), Pos2::new(art.left(), art.bottom() + 12.0), &ch, false, pal.accent).clicked();
    let remove = w::mini(u, Id::new("editor-quitar"), Pos2::new(art.left(), art.bottom() + 12.0 + 40.0), &rm, false, pal.accent).clicked();
    if let Some(g) = note { p.galley(Pos2::new(art.left(), art.bottom() + 12.0 + 80.0 + 4.0), g, theme::white(0.66)); }
    let fx = art.right() + 24.0;
    let fw = r.right() - 20.0 - fx;
    let mut enter = false;
    let mixed = app.t.get("tagMixed").to_string();
    for i in 0..nf {
        let y = top + i as f32 * row;
        let Some(PromptKind::Tags(ed)) = app.prompt.as_mut().map(|p| &mut p.kind) else { return };
        let (key, old, val) = &mut ed.fields[i];
        let label = app.t.get(key).to_string();
        let hint = if n > 1 && old.is_empty() { mixed.clone() } else { String::new() };
        w::text(u, &p, Pos2::new(fx, y + 7.0), &label, 12.0, W::Semi, theme::white(0.7), fw, Align2::LEFT_CENTER);
        let fr = Rect::from_min_size(Pos2::new(fx, y + 16.0), Vec2::new(fw, 34.0));
        let id = Id::new(("etiqueta", i));
        let focused = ctx.memory(|m| m.has_focus(id));
        p.rect(fr, 7.0, theme::black(0.25), Stroke::new(1.0, if focused { theme::alpha(pal.accent, 0.8) } else { theme::white(0.12) }), StrokeKind::Inside);
        let mut cu = u.new_child(egui::UiBuilder::new().max_rect(fr.shrink2(Vec2::new(10.0, 7.0))));
        let numeric = matches!(*key, "tagYear" | "tagTrack");
        let te = egui::TextEdit::singleline(val).id(id).frame(egui::Frame::NONE).font(w::font(14.0, W::Regular)).text_color(Color32::WHITE)
            .hint_text(hint).char_limit(if numeric { 4 } else { 300 }).desired_width(fw - 20.0);
        let resp = cu.add(te);
        if numeric { val.retain(|c| c.is_ascii_digit()); }
        if resp.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) { enter = true; }
        if i == 0 && old.is_empty() && val.is_empty() && !ctx.memory(|m| m.focused().is_some()) { resp.request_focus(); }
    }
    let y = r.bottom() - 20.0 - 34.0;
    let (ok_l, no_l) = (app.t.get("save").to_string(), app.t.get("cancel").to_string());
    let ow = w::mini_width(u, &ok_l, true);
    let cw = w::mini_width(u, &no_l, false);
    let okp = Pos2::new(r.right() - 20.0 - ow, y);
    let ok = w::mini(u, Id::new("editor-ok"), okp, &ok_l, true, pal.accent).clicked() || enter;
    let no = w::mini(u, Id::new("editor-no"), Pos2::new(okp.x - 8.0 - cw, y), &no_l, false, pal.accent).clicked();
    if change { pick_cover(app, &ctx, now); return; }
    if remove { if let Some(PromptKind::Tags(ed)) = app.prompt.as_mut().map(|p| &mut p.kind) { ed.cover = Some(None); ed.preview = None; } return; }
    if no { app.prompt = None; return; }
    if ok { save(app); }
}

pub fn save(app: &mut App) {
    let Some(Prompt { kind: PromptKind::Tags(ed), .. }) = app.prompt.take() else { return };
    let e = edit(&ed);
    let nothing = e.title.is_none() && e.artist.is_none() && e.album.is_none() && e.album_artist.is_none() && e.genre.is_none() && e.year.is_none() && e.track.is_none() && e.cover.is_none();
    if !nothing { app.edited = ed.ids.first().cloned(); app.eng.edit_tags(ed.ids.to_vec(), e); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solo_se_escribe_lo_que_cambio() {
        let f = |k: &'static str, a: &str, b: &str| (k, a.to_string(), b.to_string());
        let ed = Editor { ids: Arc::new(vec![]), fields: vec![f("tagTitle", "A", "A "), f("tagAlbum", "", "Nuevo"), f("tagYear", "2001", ""), f("tagTrack", "3", "x7")], cover: None, preview: None, cover_name: String::new(), folder_img: false };
        let e = edit(&ed);
        assert_eq!(e.title, None, "un espacio al final no es un cambio");
        assert_eq!(e.album.as_deref(), Some("Nuevo"));
        assert_eq!(e.year, Some(0), "vaciar el año lo quita");
        assert_eq!(e.track, None, "un número que no se entiende no cambia nada");
    }
}

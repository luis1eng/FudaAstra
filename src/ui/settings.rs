use super::app::App;
use super::icons::Fill;
use super::theme::{self, Palette};
use super::widgets::{self as w, W};
use crate::core::store;
use egui::{Align2, Color32, Id, Key, Modifiers, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};

static DIALOG: AtomicBool = AtomicBool::new(false);

pub fn add_folder(app: &mut App) {
    if DIALOG.swap(true, Ordering::SeqCst) { return; }
    let eng = app.eng.clone();
    let title = app.t.get("chooseFolder").to_string();
    std::thread::Builder::new().name("fudaastra-dialogo".into()).spawn(move || {
        if let Some(f) = rfd::FileDialog::new().set_title(&title).pick_folder() { eng.add_folder(&f); }
        DIALOG.store(false, Ordering::SeqCst);
    }).ok();
}

pub fn pick_mpv(app: &mut App) {
    if DIALOG.swap(true, Ordering::SeqCst) { return; }
    let eng = app.eng.clone();
    let title = app.t.get("mpvPick").to_string();
    std::thread::Builder::new().name("fudaastra-dialogo".into()).spawn(move || {
        let mut d = rfd::FileDialog::new().set_title(&title);
        if cfg!(windows) { d = d.add_filter("mpv", &["exe"]); }
        if let Some(f) = d.pick_file() { eng.pick_mpv(f); }
        DIALOG.store(false, Ordering::SeqCst);
    }).ok();
}

const ACTION_NAME: &[(&str, &str)] = &[
    ("playPause", "playPause"), ("next", "next"), ("prev", "prev"), ("seekFwd", "aSeekFwd"), ("seekBack", "aSeekBack"), ("volUp", "aVolUp"),
    ("volDown", "aVolDown"), ("mute", "mute"), ("shuffle", "shuffle"), ("repeat", "repeat"), ("nowPlaying", "aNowPlaying"), ("search", "search"), ("showApp", "aShowApp"),
];
fn action_name<'a>(app: &'a App, a: &str) -> &'a str {
    app.t.get(ACTION_NAME.iter().find(|x| x.0 == a).map(|x| x.1).unwrap_or(a))
}
const FIXED: &[&str] = &["Escape", "F11", "Tab", "Shift+Tab", "Alt+ArrowLeft", "Alt+F4"];

pub fn show_key(lang: &str, a: &str) -> String {
    if a.is_empty() { return String::new(); }
    a.split('+').map(|p| {
        let s = match p { "ArrowLeft" => "←", "ArrowRight" => "→", "ArrowUp" => "↑", "ArrowDown" => "↓", "Super" => if cfg!(windows) { "Win" } else { "Super" }, _ => "" };
        if !s.is_empty() { return s.to_string(); }
        let named = match (lang, p) {
            ("es", "Space") => "Espacio", ("es", "PageUp") => "Re Pág", ("es", "PageDown") => "Av Pág", ("es", "Home") => "Inicio", ("es", "End") => "Fin",
            ("es", "Delete") => "Supr", ("es", "Enter") => "Intro", ("es", "Shift") => "Mayús", (_, "PageUp") => "Page Up", (_, "PageDown") => "Page Down", _ => p,
        };
        named.to_string()
    }).collect::<Vec<_>>().join(" + ")
}

pub fn capture_key(app: &mut App, action: &str, global: bool, k: Key, m: Modifiers, now: f64) {
    let lang = app.t.lang.clone();
    if k == Key::Escape { app.capture = None; return; }
    if (k == Key::Delete || k == Key::Backspace) && !m.any() { app.capture = None; assign(app, action, global, "", now); return; }
    let Some(acc) = super::app::accel(k, m) else { return };
    app.capture = None;
    if FIXED.contains(&acc.as_str()) { let s = app.t.fmt("keyReserved", &[&show_key(&lang, &acc)]); app.toast(s, now); return; }
    if acc.contains("Super") { let s = app.t.get("keyWin").to_string(); app.toast(s, now); return; }
    if global {
        let f = acc.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()).map(|n| (13..=24).contains(&n)).unwrap_or(false);
        if !f && !(acc.starts_with("Ctrl+") || acc.starts_with("Alt+") || acc.contains("+Alt+")) { let s = app.t.get("keyNeedsMod").to_string(); app.toast(s, now); return; }
        let altgr = acc.strip_prefix("Ctrl+Alt+").map(|k| k.len() == 1 && k.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or(false);
        if altgr { let s = app.t.get("keyAltGr").to_string(); app.toast(s, now); return; }
    }
    assign(app, action, global, &acc, now);
}

fn assign(app: &mut App, action: &str, global: bool, acc: &str, now: f64) {
    let lang = app.t.lang.clone();
    let mut map = if global { app.cfg.global.clone() } else { app.cfg.keys.clone() };
    if !acc.is_empty() {
        let old: Vec<String> = map.iter().filter(|(k, v)| *v == acc && *k != action).map(|(k, _)| k.clone()).collect();
        for k in old {
            map.remove(&k);
            let s = app.t.fmt("keyMoved", &[&show_key(&lang, acc), action_name(app, &k), action_name(app, action)]);
            app.toast(s, now);
        }
        map.insert(action.to_string(), acc.to_string());
    } else {
        map.remove(action);
    }
    if global { save_global(app, map, now); } else { app.set_opt("keys", json!(map)); }
}

fn save_global(app: &mut App, map: store::Keys, now: f64) {
    let lang = app.t.lang.clone();
    app.set_global(map);
    for a in app.failed.clone() {
        let k = app.cfg.global.get(&a).cloned().unwrap_or_default();
        let s = app.t.fmt("keyTaken", &[&show_key(&lang, &k)]);
        app.toast(s, now);
    }
}

fn check(ui: &mut Ui, app: &App, id: &str, label: &str, hint: &str, on: bool, accent: Color32, width: f32) -> bool {
    let g = w::wrapped(ui, label, 14.0, W::Regular, Color32::WHITE, width - 40.0, 3, None);
    let hg = (!hint.is_empty()).then(|| w::wrapped(ui, hint, 12.0, W::Regular, theme::dim(), width - 40.0, 6, Some(16.8)));
    let h = g.size().y + hg.as_ref().map(|x| x.size().y + 2.0).unwrap_or(0.0) + 18.0;
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    w::pointer(ui, &resp);
    let p = ui.painter();
    let gh = g.size().y;
    p.galley(Pos2::new(r.left(), r.top() + 9.0), g, Color32::WHITE);
    if let Some(hg) = hg { p.galley(Pos2::new(r.left(), r.top() + 9.0 + gh + 2.0), hg, theme::dim()); }
    let b = Rect::from_center_size(Pos2::new(r.right() - 9.0, r.center().y), Vec2::splat(18.0));
    if on {
        p.rect_filled(b, 3.0, accent);
        let pts = [Pos2::new(b.left() + 4.0, b.center().y), Pos2::new(b.left() + 7.5, b.bottom() - 4.5), Pos2::new(b.right() - 3.5, b.top() + 4.5)];
        p.line(pts.to_vec(), Stroke::new(2.0, Color32::from_rgb(0x10, 0x12, 0x14)));
    } else {
        p.rect(b.shrink(0.5), 3.0, theme::white(0.04), Stroke::new(1.0, theme::white(0.55)), StrokeKind::Inside);
    }
    let _ = (app, id);
    resp.clicked()
}

fn section(ui: &mut Ui, title: &str, width: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 16.0 + 18.0 + 4.0), Sense::hover());
    let mut job = egui::text::LayoutJob::single_section(title.to_uppercase(), egui::TextFormat { font_id: w::font(13.0, W::Semi), color: theme::dim(), extra_letter_spacing: 0.4, ..Default::default() });
    job.wrap.max_width = width;
    let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(Pos2::new(r.left(), r.top() + 16.0), g, theme::dim());
}

fn note(ui: &mut Ui, s: &str, width: f32, size: f32) {
    let g = w::wrapped(ui, s, size, W::Regular, theme::dim(), width - 8.0, 8, Some(size * 1.5));
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, g.size().y + 12.0), Sense::hover());
    ui.painter().galley(Pos2::new(r.left() + 4.0, r.top() + 4.0), g, theme::dim());
}

fn buttons(ui: &mut Ui, list: &[(&str, bool, &str)], accent: Color32, width: f32) -> Option<usize> {
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::hover());
    let mut x = r.left();
    let mut hit = None;
    for (i, (label, strong, id)) in list.iter().enumerate() {
        if w::mini(ui, Id::new(("ajuste-boton", *id)), Pos2::new(x, r.top() + 8.0), label, *strong, accent).clicked() { hit = Some(i); }
        x += w::mini_width(ui, label, *strong) + 8.0;
    }
    hit
}

pub fn show(app: &mut App, ui: &mut Ui, full: Rect, now: f64, pal: &Palette, black: bool) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    p.rect_filled(full, 0.0, theme::black(0.45));
    let back = ui.interact(full, Id::new("ajustes-fondo"), Sense::click());
    let bw = (full.width() - 40.0).min(480.0);
    let max_h = full.height() - 80.0;
    let h_key = Id::new("ajustes-alto");
    let content_h: f32 = ctx.data(|d| d.get_temp(h_key)).unwrap_or(max_h);
    let bh = (content_h + 38.0).min(max_h);
    let r = Rect::from_center_size(full.center(), Vec2::new(bw, bh));
    w::panel_box(&p, r, 10.0, super::overlay::box_fill(pal, black));
    let inside = ui.interact(r, Id::new("ajustes-caja"), Sense::click());
    if back.clicked() && !inside.hovered() && ctx.pointer_interact_pos().map(|pp| !r.contains(pp)).unwrap_or(true) { app.settings = false; app.capture = None; return; }
    let inner = Rect::from_min_max(Pos2::new(r.left() + 20.0, r.top() + 18.0), Pos2::new(r.right() - 20.0, r.bottom() - 20.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).id_salt("ajustes"));
    child.set_clip_rect(inner.expand2(Vec2::new(8.0, 4.0)));
    let accent = pal.accent;
    let lang = app.t.lang.clone();
    let mut close = false;
    let wk = Id::new("ajustes-rueda");
    let sa = w::wheel_on_top(&child, egui::ScrollArea::vertical().id_salt("ajustes-desp").auto_shrink([false, true]), wk, inner);
    let out = sa.show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
        let width = inner.width() - 8.0;
        let (hr, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
        let hp = ui.painter().clone();
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(Id::new("logo"))) {
            hp.image(t.id(), Rect::from_min_size(Pos2::new(hr.left(), hr.center().y - 13.0), Vec2::splat(26.0)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        w::text(ui, &hp, Pos2::new(hr.left() + 35.0, hr.center().y), app.t.get("settings"), 17.0, W::Bold, Color32::WHITE, width, Align2::LEFT_CENTER);
        let x = w::icon_btn(ui, &mut app.icons, Id::new("cerrar-ajustes"), Pos2::new(hr.right() - 20.0, hr.center().y), 40.0, "wclose", 20.0, 1.6, Fill::None, Color32::WHITE, None, theme::card2());
        if x.clicked() { close = true; }
        section(ui, app.t.get("folders"), width);
        let folders = app.cfg.folders.clone();
        let mut remove = None;
        for (i, f) in folders.iter().enumerate() {
            let (fr, _) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::hover());
            let row = Rect::from_min_max(Pos2::new(fr.left(), fr.top() + 3.0), Pos2::new(fr.right(), fr.bottom() - 3.0));
            let fp = ui.painter().clone();
            fp.rect_filled(row, 5.0, theme::card());
            let label = app.t.get("removeFolder").to_string();
            let qw = w::mini_width(ui, &label, false);
            if w::mini(ui, Id::new(("quitar", i)), Pos2::new(row.right() - 8.0 - qw, row.center().y - 16.0), &label, false, accent).clicked() { remove = Some(i); }
            let avail = row.width() - 12.0 - qw - 18.0;
            let chars: Vec<char> = f.chars().collect();
            let mut shown = f.clone();
            let mut cut = 0;
            while w::galley(ui, &shown, 13.0, W::Regular, Color32::WHITE, 4000.0).size().x > avail && cut + 4 < chars.len() {
                cut += 2;
                shown = format!("…{}", chars[cut..].iter().collect::<String>());
            }
            let tr = w::text(ui, &fp, Pos2::new(row.left() + 12.0, row.center().y), &shown, 13.0, W::Regular, Color32::WHITE, avail, Align2::LEFT_CENTER);
            ui.interact(tr, Id::new(("ruta", i)), Sense::hover()).on_hover_text(f);
        }
        if let Some(i) = remove { app.eng.remove_folder(i); }
        let (af, rs) = (app.t.get("addFolder").to_string(), app.t.get("rescan").to_string());
        match buttons(ui, &[(&af, true, "agregar"), (&rs, false, "releer")], accent, width) {
            Some(0) => add_folder(app),
            Some(1) => app.eng.scan(),
            _ => {}
        }
        section(ui, app.t.get("pBg"), width);
        {
            let (sr, _) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::hover());
            let mut x = sr.left();
            for (v, k) in [("dynamic", "pDyn"), ("black", "pBlack")] {
                let label = app.t.get(k).to_string();
                let g = w::galley(ui, &label, 14.0, W::Regular, Color32::WHITE, 300.0);
                let rr = Rect::from_min_size(Pos2::new(x, sr.top() + 6.0), Vec2::new(16.0 + 7.0 + g.size().x, 24.0));
                let h = w::hit(ui, rr, Id::new(("fondo-op", v)));
                let on = app.cfg.theme == v;
                let c = Pos2::new(rr.left() + 8.0, rr.center().y);
                let sp = ui.painter();
                if on { sp.circle(c, 7.5, accent, Stroke::NONE); sp.circle_filled(c, 3.5, Color32::from_rgb(0x10, 0x12, 0x14)); } else { sp.circle_stroke(c, 7.0, Stroke::new(1.0, theme::white(0.55))); }
                sp.galley(Pos2::new(rr.left() + 23.0, rr.center().y - g.size().y / 2.0), g, Color32::WHITE);
                if h.clicked() && !on { app.set_opt("theme", json!(v)); }
                x = rr.right() + 22.0;
            }
        }
        section(ui, app.t.get("lyricsSrc"), width);
        let (a, b) = (app.t.get("pOnline").to_string(), app.t.get("pOnlineHint").to_string());
        if check(ui, app, "online", &a, &b, app.cfg.online, accent, width) { let v = !app.cfg.online; app.set_opt("online", json!(v)); }
        let clear = app.t.get(if app.lyrics_cleared { "pCleared" } else { "pClear" }).to_string();
        if buttons(ui, &[(&clear, false, "borrar-letras")], accent, width).is_some() {
            app.eng.clear_lyrics();
            app.lyrics_cleared = true;
            if let Some(id) = app.current.clone() { app.ly.lyr = super::lyrics::Lyr::Note("searching"); app.ly.gen += 1; app.eng.lyrics(&id); }
        }
        section(ui, app.t.get("language"), width);
        let langs = super::texts::LANGS;
        let mut list: Vec<(String, bool)> = vec![(app.t.get("langAuto").to_string(), app.cfg.lang == "auto")];
        list.extend(langs.iter().map(|l| (l.1.to_string(), app.cfg.lang == l.0)));
        if let Some(i) = chips(ui, "idioma", &list, accent, width) {
            let code = if i == 0 { "auto" } else { langs[i - 1].0 };
            let c = ui.ctx().clone();
            app.set_lang(code, &c);
        }
        sound(app, ui, width, accent);
        section(ui, app.t.get("background"), width);
        let (a, b) = (app.t.get("bgPlay").to_string(), app.t.get("bgPlayHint").to_string());
        if check(ui, app, "bandeja", &a, &b, app.cfg.close_to_tray, accent, width) { let v = !app.cfg.close_to_tray; app.set_opt("closeToTray", json!(v)); }
        let (a, b) = (app.t.get("mediaKeys").to_string(), app.t.get("mediaKeysHint").to_string());
        if check(ui, app, "multimedia", &a, &b, app.cfg.media_keys, accent, width) { let v = !app.cfg.media_keys; app.set_media_keys(v, &ctx); }
        let (a, b) = (app.t.get("pPopup").to_string(), app.t.get("pPopupHint").to_string());
        if check(ui, app, "aviso", &a, &b, app.cfg.popup, accent, width) { let v = !app.cfg.popup; app.set_opt("popup", json!(v)); }
        let (a, b) = (app.t.get("pAutoplay").to_string(), app.t.get("pAutoplayHint").to_string());
        if check(ui, app, "automatica", &a, &b, app.cfg.autoplay, accent, width) { let v = !app.cfg.autoplay; app.set_autoplay(v); }
        section(ui, app.t.get("shortcuts"), width);
        note(ui, app.t.get("keyHint"), width, 12.0);
        keys_table(app, ui, width, &lang, now, accent);
        note(ui, app.t.get("globalHint"), width, 12.0);
        let reset = app.t.get("keysReset").to_string();
        if buttons(ui, &[(&reset, false, "restablecer")], accent, width).is_some() {
            let (k, g) = app.defaults.clone();
            app.set_opt("keys", json!(k));
            save_global(app, g, now);
        }
        section(ui, app.t.get("engine"), width);
        if app.missing {
            let g = w::wrapped(ui, app.t.get("mpvMissing2"), 13.0, W::Regular, Color32::WHITE, width - 24.0, 8, Some(18.85));
            let (wr, _) = ui.allocate_exact_size(Vec2::new(width, g.size().y + 20.0 + 16.0), Sense::hover());
            let box_r = Rect::from_min_size(Pos2::new(wr.left(), wr.top() + 8.0), Vec2::new(width, g.size().y + 20.0));
            ui.painter().rect_filled(box_r, 5.0, theme::alpha(Color32::from_rgb(0xd9, 0x82, 0x2b), 0.22));
            ui.painter().galley(box_r.min + Vec2::new(12.0, 10.0), g, Color32::WHITE);
            let pick = app.t.get("mpvPick").to_string();
            if buttons(ui, &[(&pick, true, "elegir-mpv")], accent, width).is_some() { pick_mpv(app); }
        } else {
            let ver = app.engine_ver.trim_start_matches("mpv").trim().split(' ').next().unwrap_or("").to_string();
            note(ui, &app.t.fmt("engineOk", &[&ver]), width, 14.0);
            let (orow, _) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::hover());
            w::text(ui, ui.painter(), Pos2::new(orow.left(), orow.center().y), app.t.get("output"), 14.0, W::Regular, Color32::WHITE, width - 250.0, Align2::LEFT_CENTER);
            let mut list = vec![("auto".to_string(), app.t.get("outputAuto").to_string())];
            list.extend(app.devices.iter().filter(|d| d.0 != "auto").cloned());
            let cur = if list.iter().any(|d| d.0 == app.cfg.device) { app.cfg.device.clone() } else { "auto".into() };
            let cur_label = list.iter().find(|d| d.0 == cur).map(|d| d.1.clone()).unwrap_or_default();
            let sel = Rect::from_min_size(Pos2::new(orow.right() - 240.0, orow.center().y - 15.0), Vec2::new(240.0, 30.0));
            let mut su = ui.new_child(egui::UiBuilder::new().max_rect(sel));
            let mut chosen = None;
            egui::ComboBox::from_id_salt("salida").width(232.0).selected_text(egui::RichText::new(cur_label).font(w::font(13.0, W::Regular)).color(Color32::WHITE)).show_ui(&mut su, |ui| {
                for (k, label) in &list {
                    if ui.selectable_label(*k == cur, egui::RichText::new(label).font(w::font(13.0, W::Regular))).clicked() { chosen = Some(k.clone()); }
                }
            });
            if let Some(k) = chosen { if k != app.cfg.device { app.set_opt("device", json!(k)); } }
            let (a, b) = (app.t.get("exclusive").to_string(), app.t.get("exclusiveHint").to_string());
            if check(ui, app, "exclusivo", &a, &b, app.cfg.exclusive, accent, width) { let v = !app.cfg.exclusive; app.set_opt("exclusive", json!(v)); }
        }
        let (cr, _) = ui.allocate_exact_size(Vec2::new(width, 52.0), Sense::hover());
        let credit = concat!("FudaAstra ", env!("CARGO_PKG_VERSION"), " · © 2026 luis1eng · GPL-3.0");
        let (_, open) = w::link(ui, Id::new("creditos"), Pos2::new(cr.left(), cr.top() + 20.0), credit, 12.5, W::Regular, theme::dim(), Color32::WHITE, width, true);
        if open {
            // eframe is built without its link opener, so the system opens the page
            let url = "https://github.com/luis1eng";
            let _ = if cfg!(windows) { std::process::Command::new("explorer.exe").arg(url).spawn() } else { std::process::Command::new("xdg-open").arg(url).spawn() };
        }
    });
    ctx.data_mut(|d| d.insert_temp(h_key, out.content_size.y));
    w::wheel_keep(&child, wk, &out);
    if close { app.settings = false; app.capture = None; }
}

const PRESETS: &[(&str, [f64; 10])] = &[
    ("eqFlat", [0.0; 10]),
    ("eqBass", [6.0, 5.0, 4.0, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("eqTreble", [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 4.0, 5.0, 6.0]),
    ("eqVoice", [-2.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.0, 1.0, 0.0, -1.0]),
    ("eqRock", [4.0, 3.0, 2.0, 0.0, -1.0, -1.0, 0.0, 2.0, 3.0, 4.0]),
    ("eqPop", [-1.0, 1.0, 2.0, 3.0, 2.0, 0.0, -1.0, -1.0, 0.0, 1.0]),
    ("eqElectronic", [5.0, 4.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, 4.0, 5.0]),
    ("eqClassical", [3.0, 2.0, 1.0, 0.0, 0.0, 0.0, -1.0, -1.0, 1.0, 2.0]),
    ("eqAcoustic", [3.0, 2.0, 1.0, 1.0, 2.0, 2.0, 3.0, 2.0, 2.0, 1.0]),
];

fn chips(ui: &mut Ui, id: &str, list: &[(String, bool)], accent: Color32, width: f32) -> Option<usize> {
    let mut rows: Vec<Vec<usize>> = vec![vec![]];
    let mut x = 0.0;
    for (i, (l, on)) in list.iter().enumerate() {
        let wdt = w::mini_width(ui, l, *on) + 8.0;
        if x + wdt > width && !rows.last().unwrap().is_empty() { rows.push(vec![]); x = 0.0; }
        rows.last_mut().unwrap().push(i);
        x += wdt;
    }
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, rows.len() as f32 * 40.0), Sense::hover());
    let mut hit = None;
    for (ri, row) in rows.iter().enumerate() {
        let mut x = r.left();
        for &i in row {
            let (l, on) = &list[i];
            if w::mini(ui, Id::new(("chip", id, i)), Pos2::new(x, r.top() + 4.0 + ri as f32 * 40.0), l, *on, accent).clicked() { hit = Some(i); }
            x += w::mini_width(ui, l, *on) + 8.0;
        }
    }
    hit
}

fn sound(app: &mut App, ui: &mut Ui, width: f32, accent: Color32) {
    section(ui, app.t.get("sound"), width);
    note_title(ui, app.t.get("rgTitle"), app.t.get("rgHint"), width);
    let rg = [("off", "rgOff"), ("track", "rgTrack"), ("album", "rgAlbum")];
    let list: Vec<(String, bool)> = rg.iter().map(|(v, k)| (app.t.get(k).to_string(), app.cfg.replaygain == *v)).collect();
    if let Some(i) = chips(ui, "rg", &list, accent, width) { app.set_opt("replaygain", json!(rg[i].0)); }
    let hint = if app.cfg.exclusive { format!("{} {}", app.t.get("xfHint"), app.t.get("xfExclusive")) } else { app.t.get("xfHint").to_string() };
    note_title(ui, app.t.get("xfTitle"), &hint, width);
    let xs = [0.0, 2.0, 4.0, 6.0, 8.0, 10.0];
    let list: Vec<(String, bool)> = xs.iter().map(|&x| (if x == 0.0 { app.t.get("rgOff").to_string() } else { app.t.fmt("secs", &[&format!("{x:.0}")]) }, (app.cfg.crossfade - x).abs() < 0.5)).collect();
    if let Some(i) = chips(ui, "xf", &list, accent, width) { app.set_opt("crossfade", json!(xs[i])); }
    let (a, b) = (app.t.get("eqTitle").to_string(), app.t.get("eqHint").to_string());
    if check(ui, app, "ecualizador", &a, &b, app.cfg.eq_on, accent, width) { let v = !app.cfg.eq_on; app.set_opt("eqOn", json!(v)); }
    if !app.cfg.eq_on { return; }
    let cur: Vec<f64> = if app.cfg.eq.len() == 10 { app.cfg.eq.clone() } else { vec![0.0; 10] };
    let list: Vec<(String, bool)> = PRESETS.iter().map(|(k, g)| (app.t.get(k).to_string(), g.iter().zip(&cur).all(|(a, b)| (a - b).abs() < 0.01))).collect();
    if let Some(i) = chips(ui, "eq", &list, accent, width) { app.set_opt("eq", json!(PRESETS[i].1.to_vec())); }
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 190.0), Sense::hover());
    let p = ui.painter().clone();
    let col = width / 10.0;
    let (top, bot) = (r.top() + 24.0, r.bottom() - 30.0);
    let edit_id = Id::new("eq-edicion");
    let mut gains: Vec<f64> = ui.ctx().data(|d| d.get_temp::<Vec<f64>>(edit_id)).unwrap_or_else(|| cur.clone());
    let mut commit = false;
    let zero_y = (top + bot) / 2.0;
    p.line_segment([Pos2::new(r.left() + 4.0, zero_y), Pos2::new(r.right() - 4.0, zero_y)], Stroke::new(1.0, theme::white(0.12)));
    for (i, f) in crate::core::player::EQ_BANDS.iter().enumerate() {
        let cx = r.left() + col * (i as f32 + 0.5);
        let track = Rect::from_min_max(Pos2::new(cx - 2.0, top), Pos2::new(cx + 2.0, bot));
        let hit = Rect::from_min_max(Pos2::new(cx - col / 2.0 + 2.0, top - 10.0), Pos2::new(cx + col / 2.0 - 2.0, bot + 10.0));
        let resp = ui.interact(hit, Id::new(("eq-banda", i)), Sense::click_and_drag());
        w::pointer(ui, &resp);
        if resp.dragged() || resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                let k = ((zero_y - pp.y) / ((bot - top) / 2.0)).clamp(-1.0, 1.0);
                gains[i] = ((k as f64 * 12.0) * 2.0).round() / 2.0;
            }
        }
        if resp.drag_stopped() || resp.clicked() { commit = true; }
        if resp.double_clicked() { gains[i] = 0.0; commit = true; }
        let g = gains[i];
        let ky = zero_y - (g as f32 / 12.0) * ((bot - top) / 2.0);
        p.rect_filled(track, 2.0, theme::white(0.14));
        let fill = Rect::from_min_max(Pos2::new(cx - 2.0, ky.min(zero_y)), Pos2::new(cx + 2.0, ky.max(zero_y)));
        p.rect_filled(fill, 2.0, accent);
        p.circle_filled(Pos2::new(cx, ky), if resp.hovered() || resp.dragged() { 8.0 } else { 7.0 }, Color32::WHITE);
        w::text(ui, &p, Pos2::new(cx, r.top() + 8.0), &format!("{}{:.1}", if g > 0.0 { "+" } else { "" }, g).replace(".0", ""), 11.0, W::Regular, theme::dim(), col, Align2::CENTER_CENTER);
        let lab = if *f >= 1000 { format!("{}k", f / 1000) } else { f.to_string() };
        w::text(ui, &p, Pos2::new(cx, r.bottom() - 12.0), &lab, 11.0, W::Regular, theme::dim(), col, Align2::CENTER_CENTER);
    }
    if commit {
        ui.ctx().data_mut(|d| d.remove::<Vec<f64>>(edit_id));
        if gains != cur { app.set_opt("eq", json!(gains)); }
    } else if gains != cur {
        ui.ctx().data_mut(|d| d.insert_temp(edit_id, gains));
    }
}

fn note_title(ui: &mut Ui, title: &str, hint: &str, width: f32) {
    let g = w::wrapped(ui, title, 14.0, W::Regular, Color32::WHITE, width, 3, None);
    let hg = w::wrapped(ui, hint, 12.0, W::Regular, theme::dim(), width, 6, Some(16.8));
    let (r, _) = ui.allocate_exact_size(Vec2::new(width, g.size().y + hg.size().y + 14.0), Sense::hover());
    let gh = g.size().y;
    ui.painter().galley(Pos2::new(r.left(), r.top() + 9.0), g, Color32::WHITE);
    ui.painter().galley(Pos2::new(r.left(), r.top() + 11.0 + gh), hg, theme::dim());
}

fn keys_table(app: &mut App, ui: &mut Ui, width: f32, lang: &str, _now: f64, accent: Color32) {
    let col = 128.0;
    let (hr, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    let hp = ui.painter().clone();
    w::text(ui, &hp, Pos2::new(hr.right() - col * 1.5 - 8.0, hr.center().y), app.t.get("inApp"), 12.0, W::Regular, theme::dim(), col, Align2::CENTER_CENTER);
    w::text(ui, &hp, Pos2::new(hr.right() - col / 2.0, hr.center().y), app.t.get("everywhere"), 12.0, W::Regular, theme::dim(), col, Align2::CENTER_CENTER);
    for a in store::ACTIONS {
        let (rr, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
        let p = ui.painter().clone();
        w::text(ui, &p, Pos2::new(rr.left(), rr.center().y), action_name(app, a), 13.0, W::Regular, Color32::WHITE, width - col * 2.0 - 24.0, Align2::LEFT_CENTER);
        for global in [false, true] {
            let x = if global { rr.right() - col } else { rr.right() - col * 2.0 - 8.0 };
            let br = Rect::from_min_size(Pos2::new(x, rr.center().y - 14.0), Vec2::new(col, 28.0));
            if global && !store::GLOBAL_ACTIONS.contains(a) {
                w::text(ui, &p, br.center(), "—", 13.0, W::Regular, theme::dim(), col, Align2::CENTER_CENTER);
                continue;
            }
            let v = if global { app.cfg.global.get(*a) } else { app.cfg.keys.get(*a) }.cloned().unwrap_or_default();
            let waiting = app.capture.as_ref().map(|(x, g)| x == a && *g == global).unwrap_or(false);
            let bad = global && app.failed.iter().any(|x| x == a);
            let h = w::hit(ui, br, Id::new(("tecla", *a, global)));
            let bg = if h.hovered() { theme::mix(theme::card2(), Color32::WHITE, 0.88) } else { theme::card2() };
            let border = if waiting { accent } else if bad { Color32::from_rgb(0xe0, 0x60, 0x5a) } else { Color32::TRANSPARENT };
            p.rect(br, 5.0, bg, Stroke::new(1.0, border), StrokeKind::Inside);
            let (label, color) = if waiting { (app.t.get("pressKey").to_string(), accent) } else if v.is_empty() { (app.t.get("noKey").to_string(), theme::dim()) } else if bad { (show_key(lang, &v), Color32::from_rgb(0xf2, 0xa2, 0x9d)) } else { (show_key(lang, &v), Color32::WHITE) };
            w::text(ui, &p, br.center(), &label, 12.0, W::Regular, color, col - 16.0, Align2::CENTER_CENTER);
            let clicked = h.clicked();
            if bad { h.on_hover_text(app.t.fmt("keyTaken", &[&show_key(lang, &v)])); }
            if clicked && app.capture.is_none() { app.capture = Some((a.to_string(), global)); }
        }
    }
}

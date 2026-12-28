//! Scripted UI steps for tests (MELO_TEST_SCRIPT), only in debug builds
use super::app::{App, Page, Tab};
use super::lyrics::Lyr;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;

pub struct Script {
    steps: Vec<Value>,
    i: usize,
    since: f64,
    dir: PathBuf,
    shot: Option<(String, std::sync::Arc<std::sync::atomic::AtomicBool>)>,
    frames: Vec<f64>,
    last: f64,
    pub inject: std::collections::VecDeque<Vec<egui::Event>>,
}

impl Script {
    pub fn load() -> Option<Self> {
        if !cfg!(debug_assertions) { return None; }
        let dir = crate::core::engine::test_dir()?;
        let file = std::env::var_os("MELO_TEST_SCRIPT")?;
        let steps: Vec<Value> = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        let _ = std::fs::create_dir_all(dir.join("capturas"));
        Some(Self { steps, i: 0, since: -1.0, dir, shot: None, frames: vec![], last: 0.0, inject: Default::default() })
    }

    fn report(&self, app: &App, label: &str, now: f64) {
        let (kind, line, lines) = match &app.ly.lyr {
            Lyr::Note(k) => (k.to_string(), -1, 0),
            Lyr::Synced { lines, words, .. } => (if *words { "palabras" } else { "sincronizada" }.into(), app.ly.line, lines.len()),
            Lyr::Plain { text, .. } => ("sin-tiempo".into(), -1, text.len()),
        };
        let mut fr = self.frames.clone();
        fr.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let p95 = fr.get(fr.len() * 95 / 100).copied().unwrap_or(0.0);
        let mut acc = 0.0;
        let recent = self.frames.iter().rev().take_while(|d| { acc += **d; acc <= 4.0 }).count();
        let v = json!({
            "paso": label, "t": now, "pagina": app.page.key(), "pestana": format!("{:?}", app.tab), "grande": app.now.open,
            "actual": app.current.as_deref().and_then(|id| app.track(id)).map(|t| t.title.clone()),
            "pausa": app.st.paused, "temporizador": app.st.sleep_at.is_some() || app.st.sleep_end, "oculta": app.hidden, "mini": app.mini, "pos": app.pos(now), "volumen": app.st.volume, "silencio": app.st.muted, "aleatorio": app.st.shuffle, "velocidad": app.st.speed,
            "repetir": app.st.repeat, "cola": app.queue.len(), "letra": kind, "linea": line, "lineas": lines, "oculta": app.hidden,
            "ajustes": app.settings, "aviso": app.toast.as_ref().map(|t| t.0.clone()), "carta": app.peek.as_ref().map(|p| p.key.clone()),
            "menu": app.menu.is_some(), "falta_mpv": app.missing, "albumes": app.lib.albums.len(), "canciones": app.lib.tracks.len(),
            "tema": app.cfg.theme, "atajos": app.cfg.keys, "globales": app.cfg.global, "fallidos": app.failed, "cuadro_p95_ms": p95 * 1000.0, "cuadros_4s": recent,
            "favoritas": app.lists.liked.len(), "playlists": app.lists.playlists.iter().map(|p| (p.name.clone(), p.tracks.len())).collect::<Vec<_>>(),
            "sugeridas": app.mix.ids.len(), "ventanita": app.prompt.is_some(),
        });
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.dir.join("informe.jsonl")) {
            let _ = writeln!(f, "{v}");
        }
    }

    pub fn step(&mut self, app: &mut App, ctx: &egui::Context, now: f64) -> bool {
        if self.last > 0.0 { self.frames.push(now - self.last); if self.frames.len() > 600 { self.frames.remove(0); } }
        self.last = now;
        if let Some((_, done)) = &self.shot {
            if done.load(std::sync::atomic::Ordering::SeqCst) { self.shot = None; self.next(now); } else { ctx.request_repaint(); }
            return true;
        }
        let Some(s) = self.steps.get(self.i).cloned() else { return false };
        if self.since < 0.0 { self.since = now; }
        let age = now - self.since;
        if let Some(t) = s["wait"].as_f64() {
            if age >= t { self.next(now); ctx.request_repaint(); } else { ctx.request_repaint_after(std::time::Duration::from_secs_f64(t - age)); }
            return true;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if let Some(f) = s["until_file"].as_str() {
            if std::path::Path::new(f).exists() || age > 20.0 { self.next(now); }
            return true;
        }
        if let Some(f) = s["touch"].as_str() { let _ = std::fs::write(f, b"1"); }
        if let Some(c) = s["until"].as_str() {
            let ok = match c {
                "playing" => app.playing() && app.time.pos > 0.2,
                "ready" => !app.engine_ver.is_empty(),
                "library" => !app.lib.albums.is_empty(),
                "lyrics" => matches!(app.ly.lyr, Lyr::Synced { .. } | Lyr::Plain { .. }),
                "line" => app.ly.line >= 0,
                "hidden" => app.hidden,
                "missing" => app.missing,
                _ => true,
            };
            if ok || age > s["max"].as_f64().unwrap_or(15.0) { if !ok { self.report(app, &format!("tiempo agotado: {c}"), now); } self.next(now); }
            return true;
        }
        if let Some(a) = s["action"].as_str() { app.run_action(a, ctx, now); }
        if let Some(p) = s["go"].as_str() {
            let pg = match p { "songs" => Page::Songs, "artists" => Page::Artists, "albums" => Page::Albums, "playlists" => Page::Playlists, "genres" => Page::Genres, "folders" => Page::Folders, x if x.starts_with("playlist:") => Page::Playlist(x[9..].to_string()), _ => Page::Home };
            app.back.clear(); app.page = pg; app.page_at = now; app.peek = None; app.pending = None;
        }
        if let Some(i) = s["album"].as_u64() { if let Some(&a) = app.ix.albums_sorted.get(i as usize) { let id = app.lib.albums[a].id.clone(); app.open_album(&id, now); } }
        if let Some(i) = s["artist"].as_u64() { if let Some(&a) = app.ix.artists_sorted.get(i as usize) { let id = app.lib.artists[a].id.clone(); app.open_artist(&id, now); } }
        if let Some(i) = s["play_album"].as_u64() {
            if let Some(&a) = app.ix.albums_sorted.get(i as usize) {
                let ids: std::sync::Arc<Vec<String>> = std::sync::Arc::new(app.lib.albums[a].tracks.iter().map(|&t| app.lib.tracks[t].id.clone()).collect());
                app.play_list(&ids, s["track"].as_u64().unwrap_or(0) as usize);
            }
        }
        if let Some(q) = s["play_title"].as_str() {
            if let Some(t) = app.lib.tracks.iter().find(|t| t.title == q) {
                let a = t.album_id.clone();
                if let Some(al) = app.album(&a) {
                    let ids: std::sync::Arc<Vec<String>> = std::sync::Arc::new(al.tracks.iter().map(|&t| app.lib.tracks[t].id.clone()).collect());
                    let i = ids.iter().position(|x| app.track(x).map(|t| t.title == q).unwrap_or(false)).unwrap_or(0);
                    app.play_list(&ids, i);
                }
            }
        }
        if let Some(q) = s["edit"].as_str() { if let Some(id) = app.lib.tracks.iter().find(|t| t.title == q).map(|t| t.id.clone()) { super::editor::open(app, &std::sync::Arc::new(vec![id]), now); } }
        if let Some(i) = s["edit_album"].as_u64() { if let Some(&a) = app.ix.albums_sorted.get(i as usize) { let ids = std::sync::Arc::new(app.lib.albums[a].tracks.iter().map(|&t| app.lib.tracks[t].id.clone()).collect()); super::editor::open(app, &ids, now); } }
        if let Some(v) = s["edit_set"].as_array() {
            if let (Some(i), Some(t), Some(super::app::PromptKind::Tags(ed))) = (v[0].as_u64(), v[1].as_str(), app.prompt.as_mut().map(|p| &mut p.kind)) { if let Some(f) = ed.fields.get_mut(i as usize) { f.2 = t.to_string(); } }
        }
        if s["edit_save"].as_bool() == Some(true) { super::editor::save(app); }
        if let Some(v) = s["speed"].as_f64() { app.cmd(crate::core::player::Cmd::Speed(v)); }
        if let Some(t) = s["tab"].as_str() { app.show_tab(if t == "lyrics" { Tab::Lyrics } else { Tab::Queue }, now, true); }
        if let Some(b) = s["now"].as_bool() { if b { app.open_now(now, egui::Rect::NOTHING) } else { app.close_now(now, false) } }
        if let Some(b) = s["settings"].as_bool() { app.settings = b; if b { app.eng.devices(); } }
        if let Some(q) = s["search"].as_str() { app.search = q.to_string(); app.search_at = Some(now - 1.0); }
        if let Some(t) = s["seek"].as_f64() { app.cmd(crate::core::player::Cmd::Seek(t)); }
        if let Some(b) = s["black"].as_bool() { app.set_opt("theme", json!(if b { "black" } else { "dynamic" })); }
        if s["close"].as_bool() == Some(true) { app.close_window(ctx); }
        if s["show"].as_bool() == Some(true) { app.show(ctx); }
        if let Some(k) = s["capture"].as_str() { app.settings = true; app.capture = Some((k.to_string(), s["global"].as_bool().unwrap_or(false))); }
        if let Some(m) = s["mouse"].as_array() {
            let pos = egui::Pos2::new(m[0].as_f64().unwrap_or(0.0) as f32, m[1].as_f64().unwrap_or(0.0) as f32);
            self.inject.push_back(vec![egui::Event::PointerMoved(pos)]);
        }
        if let Some(d) = s["scroll"].as_f64() {
            self.inject.push_back(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::Vec2::new(0.0, -d as f32), modifiers: Default::default(), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown }]);
        }
        if let Some(m) = s["click"].as_array() {
            let pos = egui::Pos2::new(m[0].as_f64().unwrap_or(0.0) as f32, m[1].as_f64().unwrap_or(0.0) as f32);
            let button = if s["right"].as_bool() == Some(true) { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
            let ev = |pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
            self.inject.push_back(vec![egui::Event::PointerMoved(pos)]);
            self.inject.push_back(vec![ev(true)]);
            self.inject.push_back(vec![ev(false)]);
        }
        if let Some(t) = s["type"].as_str() { self.inject.push_back(vec![egui::Event::Text(t.to_string())]); }
        if let Some(k) = s["key"].as_str() {
            if let Some(key) = egui::Key::from_name(k) {
                let ev = |pressed| egui::Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Default::default() };
                self.inject.push_back(vec![ev(true)]);
                self.inject.push_back(vec![ev(false)]);
            }
        }
        if let Some(l) = s["report"].as_str() { self.report(app, l, now); }
        if s["quit"].as_bool() == Some(true) { self.report(app, "fin", now); app.quit(ctx); self.next(now); return false; }
        if let Some(on) = s["mini"].as_bool() { app.set_mini(on); }
        if s["play_all"].as_bool() == Some(true) { let ids = app.ix.songs.clone(); app.play_list(&ids, 0); }
        if s["next"].as_bool() == Some(true) { app.cmd(crate::core::player::Cmd::Next); }
        if s["kill_mpv"].as_bool() == Some(true) { app.cmd(crate::core::player::Cmd::KillForTest); }
        if let Some(m) = s["sleep"].as_u64() { app.cmd(crate::core::player::Cmd::Sleep(m.min(u32::MAX as u64) as u32)); }
        if let Some(n) = s["rootshot"].as_str() {
            let file = self.dir.join("capturas").join(format!("{n}.png"));
            let _ = std::fs::create_dir_all(self.dir.join("capturas"));
            let _ = std::process::Command::new("import").args(["-window", "root"]).arg(file).status();
        }
        if let Some(n) = s["shot"].as_str() {
            let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (d2, file, c2) = (done.clone(), self.dir.join("capturas").join(format!("{n}.png")), ctx.clone());
            ctx.request_screenshot(move |img| {
                let [w, h] = img.size();
                let buf: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
                if let Some(rgba) = image::RgbaImage::from_raw(w as u32, h as u32, buf) { let _ = rgba.save(file); }
                d2.store(true, std::sync::atomic::Ordering::SeqCst);
                c2.request_repaint();
            });
            self.shot = Some((n.to_string(), done));
            return true;
        }
        self.next(now);
        true
    }
    fn next(&mut self, _now: f64) {
        self.i += 1;
        self.since = -1.0;
    }
}

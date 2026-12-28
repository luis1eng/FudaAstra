use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};

fn matters(p: &Path, own: &Path) -> bool {
    if p.starts_with(own) { return false; }
    match p.extension().and_then(|e| e.to_str()) {
        Some(e) => super::library::AUDIO.contains(&e.to_ascii_lowercase().as_str()),
        None => true,
    }
}

pub fn start(folders: &[String], own: PathBuf, changed: impl Fn() + Send + 'static) -> Option<RecommendedWatcher> {
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        let kind_ok = matches!(ev.kind, EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(notify::event::ModifyKind::Name(_)) | EventKind::Modify(notify::event::ModifyKind::Data(_)) | EventKind::Modify(notify::event::ModifyKind::Any));
        if kind_ok && ev.paths.iter().any(|p| matters(p, &own)) { changed(); }
    }).ok()?;
    let mut any = false;
    for f in folders {
        if w.watch(Path::new(f), RecursiveMode::Recursive).is_ok() { any = true; }
    }
    any.then_some(w)
}

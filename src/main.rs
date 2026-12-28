#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use fudaastra::core::engine::{self, Engine};
use std::sync::{Arc, Mutex};

fn options(renderer: eframe::Renderer) -> eframe::NativeOptions {
    eframe::NativeOptions {
        persistence_path: Some(engine::data_dir().join("window.ron")),
        viewport: egui::ViewportBuilder::default()
            .with_title(fudaastra::NAME)
            .with_app_id("fudaastra")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([940.0, 620.0])
            .with_decorations(false)
            .with_icon(fudaastra::ui::icon()),
        renderer,
        centered: true,
        ..Default::default()
    }
}

fn main() -> eframe::Result {
    let data = engine::data_dir();
    let _ = std::fs::create_dir_all(&data);
    use fudaastra::platform::instance::{other_running, Ask};
    if std::env::args().any(|a| a == "--quit" || a == "--salir") {
        other_running(&data, Ask::Quit);
        return Ok(());
    }
    let files: Vec<String> = std::env::args_os().skip(1).filter_map(|a| a.into_string().ok()).filter(|a| !a.starts_with("--"))
        .filter_map(|a| std::fs::canonicalize(&a).ok().map(|p| fudaastra::core::library::path_str(&p))).collect();
    if other_running(&data, if files.is_empty() { Ask::Show } else { Ask::Open(files.clone()) }) { return Ok(()); }
    fudaastra::platform::instance::set_startup(files);
    let (eng, rx) = Engine::start();
    let rx = Arc::new(Mutex::new(Some(rx)));
    let run = |renderer| {
        let (e2, rx2) = (eng.clone(), rx.clone());
        eframe::run_native(fudaastra::NAME, options(renderer), Box::new(move |cc| {
            let rx = rx2.lock().unwrap().take().ok_or("sin canal")?;
            Ok(Box::new(fudaastra::ui::app::App::new(cc, e2, rx)))
        }))
    };
    let mut r = run(eframe::Renderer::Wgpu);
    if r.is_err() && rx.lock().unwrap().is_some() { r = run(eframe::Renderer::Glow); }
    eng.quit();
    r
}

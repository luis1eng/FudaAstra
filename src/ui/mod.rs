#![allow(deprecated)]
pub mod anim;
pub mod app;
pub mod bar;
pub mod editor;
pub mod icons;
pub mod images;
pub mod lyrics;
pub mod lyricsview;
pub mod overlay;
pub mod pages;
pub mod panel;
pub mod popup;
pub mod mini;
pub mod settings;
pub mod test;
pub mod texts;
pub mod theme;
pub mod widgets;

pub fn icon() -> std::sync::Arc<egui::IconData> {
    static ICON: std::sync::OnceLock<std::sync::Arc<egui::IconData>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let img = image::load_from_memory(include_bytes!("../../assets/icon.png")).map(|i| i.resize(256, 256, image::imageops::FilterType::Lanczos3).to_rgba8()).ok();
        std::sync::Arc::new(match img {
            Some(i) => egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() },
            None => egui::IconData::default(),
        })
    }).clone()
}

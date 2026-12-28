use super::app::App;
use super::icons::Fill;
use super::theme;
use super::widgets::{self as w, W};
use crate::core::player::Cmd;
use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId};

pub const SIZE: Vec2 = Vec2::new(392.0, 140.0);
const STAY: f64 = 6.0;
const IN: f64 = 0.26;
const OUT: f64 = 0.45;

pub struct Popup {
    pub at: f64,
    pub hold: Option<f64>,
    pub shaped: bool,
}

pub fn id() -> ViewportId {
    ViewportId::from_hash_of("fudaastra-aviso")
}

pub fn ask(app: &mut App, ctx: &egui::Context) {
    let at = app.mono();
    match &mut app.popup {
        Some(p) => { p.at = at; p.hold = None; }
        None => app.popup = Some(Popup { at, hold: None, shaped: false }),
    }
    ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
    ctx.request_repaint();
}

fn place(ctx: &egui::Context) -> Pos2 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) } != 0;
        if ok && r.right > r.left {
            let k = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0).max(0.5);
            return Pos2::new(r.right as f32 / k - SIZE.x - 14.0, r.bottom as f32 / k - SIZE.y - 14.0);
        }
    }
    let m = ctx.input(|i| i.viewport().monitor_size).unwrap_or(Vec2::new(1280.0, 800.0));
    Pos2::new(m.x - SIZE.x - 16.0, m.y - SIZE.y - 56.0)
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(p) = &app.popup else { return };
    let t = app.mono();
    let held = p.hold.is_some();
    let age = t - p.at;
    let shown = ((age / IN) as f32).clamp(0.0, 1.0);
    let leaving = if held { 0.0 } else { (((age - STAY) / OUT) as f32).clamp(0.0, 1.0) };
    let visible = !app.hidden && !app.minimized;
    if leaving >= 1.0 || visible || app.mini || !app.cfg.popup || app.current.is_none() {
        app.popup = None;
        return;
    }
    let alpha = super::anim::out(shown) * (1.0 - leaving);
    let builder = ViewportBuilder::default()
        .with_title("FudaAstra · aviso")
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        .with_active(false)
        .with_always_on_top()
        .with_inner_size(SIZE)
        .with_position(place(ctx));
    let mut act: Option<Cmd> = None;
    let mut open_app = false;
    let mut close = false;
    let mut hovering = false;
    ctx.show_viewport_immediate(id(), builder, |ui, _class| {
        let full = ui.max_rect();
        hovering = ui.ctx().input(|i| i.pointer.has_pointer());
        let (a, b, c) = draw(app, ui, full, alpha, shown);
        act = a;
        open_app = b;
        close = c;
    });
    #[cfg(windows)]
    if let Some(p) = app.popup.as_mut() {
        if !p.shaped { p.shaped = round_corners(); }
    }
    if let Some(p) = app.popup.as_mut() {
        match (hovering, p.hold) {
            (true, None) => p.hold = Some(t),
            (false, Some(_)) => { p.hold = None; p.at = t - IN; }
            _ => {}
        }
    }
    if let Some(c) = act { app.cmd(c); }
    if open_app { app.popup = None; app.show(ctx); return; }
    if close { app.popup = None; return; }
    let moving = shown < 1.0 || (age > STAY - 0.05 && !held);
    ctx.request_repaint_after(std::time::Duration::from_millis(if moving { 16 } else { 200 }));
}

#[cfg(windows)]
fn round_corners() -> bool { round_corners_of("FudaAstra · aviso") }
#[cfg(windows)]
pub fn round_corners_of(name: &str) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let title: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let h = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if h.is_null() { return false; }
    let pref = DWMWCP_ROUND;
    unsafe { DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &pref as *const _ as *const _, std::mem::size_of_val(&pref) as u32) };
    true
}

fn draw(app: &mut App, ui: &mut Ui, full: Rect, alpha: f32, shown: f32) -> (Option<Cmd>, bool, bool) {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let pal = app.pal(now);
    let Some(id) = app.current.clone() else { return (None, false, false) };
    let Some(t) = app.track(&id) else { return (None, false, false) };
    let (title, artist, cover) = (t.title.clone(), app.artist_name(t), app.cover_of(&id));
    let next = usize::try_from(app.st.index).ok().and_then(|i| app.queue.get(i + 1)).or_else(|| app.mix.ids.first()).and_then(|n| app.track(n)).map(|n| (n.title.clone(), app.artist_name(n)));
    ui.set_opacity(alpha);
    let p = ui.painter().clone();
    let r = full.translate(Vec2::new(0.0, 10.0 * (1.0 - super::anim::out(shown))));
    let radius = 8.0;
    p.rect_filled(r, radius, pal.base);
    super::pages::vgrad(&p.with_clip_rect(r.shrink(1.5)), r.shrink(1.5), &[(0.0, pal.deep[0]), (0.6, pal.deep[2]), (1.0, pal.base)]);
    p.rect_stroke(r, radius, Stroke::new(1.0, theme::alpha(pal.accent, 0.45)), StrokeKind::Inside);
    let pad = 12.0;
    let side = 92.0;
    let art = Rect::from_min_size(Pos2::new(r.left() + pad, r.top() + pad), Vec2::splat(side));
    let tex = app.img.cover(&cover, side * ctx.pixels_per_point()).map(|t| t.0);
    let (k1, k3) = (pal.strip[0], pal.strip[2]);
    w::cover(&p, &mut app.icons, &ctx, art, 7.0, tex.as_ref(), 1.0, k1, k3);
    let x = art.right() + 14.0;
    let tw = r.right() - pad - 26.0 - x;
    w::text(ui, &p, Pos2::new(x, r.top() + 14.0), &app.t.get("nowPlaying").to_uppercase(), 10.5, W::Semi, pal.accent, tw, Align2::LEFT_TOP);
    w::text(ui, &p, Pos2::new(x, r.top() + 31.0), &title, 15.5, W::Bold, Color32::WHITE, tw + 22.0, Align2::LEFT_TOP);
    w::text(ui, &p, Pos2::new(x, r.top() + 52.0), &artist, 13.0, W::Regular, theme::white(0.82), tw + 22.0, Align2::LEFT_TOP);
    let close = w::icon_btn(ui, &mut app.icons, Id::new("aviso-cerrar"), Pos2::new(r.right() - pad - 9.0, r.top() + pad + 7.0), 24.0, "wclose", 12.0, 1.6, Fill::None, theme::white(0.75), None, theme::white(0.12)).clicked();
    let cy = art.bottom() - 16.0;
    let mut act = None;
    let prev = w::icon_btn(ui, &mut app.icons, Id::new("aviso-ant"), Pos2::new(x + 15.0, cy), 30.0, "prev", 16.0, 1.6, Fill::Solid, Color32::WHITE, None, theme::white(0.12));
    let playing = app.playing();
    let play = w::icon_btn(ui, &mut app.icons, Id::new("aviso-play"), Pos2::new(x + 15.0 + 38.0, cy), 32.0, if playing { "pause" } else { "play" }, 16.0, 1.6, Fill::Solid, Color32::from_rgb(0x10, 0x12, 0x14), Some(pal.accent), Color32::WHITE);
    let nextb = w::icon_btn(ui, &mut app.icons, Id::new("aviso-sig"), Pos2::new(x + 15.0 + 76.0, cy), 30.0, "next", 16.0, 1.6, Fill::Solid, Color32::WHITE, None, theme::white(0.12));
    if prev.clicked() { act = Some(Cmd::Prev); }
    if play.clicked() { act = Some(Cmd::Toggle); }
    if nextb.clicked() { act = Some(Cmd::Next); }
    let d = app.duration();
    if d > 0.0 {
        let pr = Rect::from_min_size(Pos2::new(x + 15.0 + 76.0 + 26.0, cy - 1.5), Vec2::new((r.right() - pad - (x + 15.0 + 76.0 + 26.0)).max(10.0), 3.0));
        p.rect_filled(pr, 1.5, theme::white(0.25));
        let k = (app.pos(now) / d).clamp(0.0, 1.0) as f32;
        p.rect_filled(Rect::from_min_size(pr.min, Vec2::new(pr.width() * k, 3.0)), 1.5, pal.vivid);
    }
    let ly = art.bottom() + 10.0;
    p.line_segment([Pos2::new(r.left() + pad, ly), Pos2::new(r.right() - pad, ly)], Stroke::new(1.0, theme::white(0.14)));
    let (label, rest) = match next {
        Some((nt, na)) => (app.t.get("nextUp").to_string(), format!("{nt} · {na}")),
        None => (app.t.get("endOfQueue").to_string(), String::new()),
    };
    let lr = w::text(ui, &p, Pos2::new(r.left() + pad, ly + 13.0), &label, 12.0, W::Semi, Color32::WHITE, 120.0, Align2::LEFT_CENTER);
    if !rest.is_empty() { w::text(ui, &p, Pos2::new(lr.right() + 8.0, ly + 13.0), &rest, 12.0, W::Regular, theme::white(0.75), r.right() - pad - lr.right() - 8.0, Align2::LEFT_CENTER); }
    let info = Rect::from_min_max(art.min, Pos2::new(r.right() - pad - 26.0, r.top() + 68.0));
    let open = ui.interact(art, Id::new("aviso-portada"), Sense::click()).clicked() || ui.interact(Rect::from_min_max(Pos2::new(x, info.top()), info.max), Id::new("aviso-titulo"), Sense::click()).clicked();
    if open || close { ctx.request_repaint(); }
    (act, open, close)
}

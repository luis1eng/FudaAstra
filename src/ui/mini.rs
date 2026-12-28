use super::app::App;
use super::icons::Fill;
use super::theme;
use super::widgets::{self as w, W};
use crate::core::player::Cmd;
use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, ViewportBuilder, ViewportCommand, ViewportId};

pub const SIZE: Vec2 = Vec2::new(360.0, 104.0);
const TITLE: &str = "FudaAstra · mini";

pub fn id() -> ViewportId {
    ViewportId::from_hash_of("fudaastra-mini")
}

fn place(ctx: &egui::Context) -> Pos2 {
    if let Some(p) = ctx.data(|d| d.get_temp::<Pos2>(Id::new("mini-pos"))) { return p; }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) } != 0;
        if ok && r.right > r.left {
            let k = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(1.0).max(0.5);
            return Pos2::new(r.right as f32 / k - SIZE.x - 18.0, r.bottom as f32 / k - SIZE.y - 18.0);
        }
    }
    let m = ctx.input(|i| i.viewport().monitor_size).unwrap_or(Vec2::new(1280.0, 800.0));
    Pos2::new(m.x - SIZE.x - 20.0, m.y - SIZE.y - 60.0)
}

enum Out { Back, Close }

pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.mini { return; }
    let builder = ViewportBuilder::default()
        .with_title(TITLE)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(true)
        .with_always_on_top()
        .with_inner_size(SIZE)
        .with_position(place(ctx))
        .with_icon(super::icon());
    let mut act: Option<Cmd> = None;
    let mut out: Option<Out> = None;
    let mut moved: Option<Pos2> = None;
    ctx.show_viewport_immediate(id(), builder, |ui, _class| {
        let c = ui.ctx().clone();
        if c.input(|i| i.viewport().close_requested()) { out = Some(Out::Close); }
        if let Some(r) = c.input(|i| i.viewport().outer_rect) { moved = Some(r.min); }
        let full = ui.max_rect();
        let (a, o) = draw(app, ui, full);
        act = a;
        if o.is_some() { out = o; }
    });
    if let Some(p) = moved { ctx.data_mut(|d| d.insert_temp(Id::new("mini-pos"), p)); }
    #[cfg(windows)]
    if !app.mini_shaped { app.mini_shaped = super::popup::round_corners_of(TITLE); }
    if let Some(c) = act { app.cmd(c); }
    match out {
        Some(Out::Back) => { app.mini = false; app.show(ctx); }
        Some(Out::Close) => { app.mini = false; if !app.cfg.close_to_tray { app.quit(ctx); } }
        None => {}
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(if app.playing() { 250 } else { 600 }));
}

fn draw(app: &mut App, ui: &mut egui::Ui, full: Rect) -> (Option<Cmd>, Option<Out>) {
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let pal = app.pal(now);
    let p = ui.painter().clone();
    let r = full.shrink(0.5);
    let radius = 9.0;
    let bg = ui.interact(r, Id::new("mini-fondo"), Sense::click_and_drag());
    if bg.drag_started() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
    let mut out = None;
    if bg.double_clicked() { out = Some(Out::Back); }
    p.rect_filled(r, radius, pal.base);
    super::pages::vgrad(&p.with_clip_rect(r.shrink(1.5)), r.shrink(1.5), &[(0.0, pal.deep[0]), (0.6, pal.deep[2]), (1.0, pal.base)]);
    p.rect_stroke(r, radius, Stroke::new(1.0, theme::alpha(pal.accent, 0.45)), StrokeKind::Inside);
    let pad = 12.0;
    let side = r.height() - pad * 2.0;
    let art = Rect::from_min_size(Pos2::new(r.left() + pad, r.top() + pad), Vec2::splat(side));
    let cur = app.current.clone();
    let info = cur.as_ref().and_then(|id| app.track(id).map(|t| (t.title.clone(), app.artist_name(t))));
    let tex = cur.as_ref().and_then(|id| { let c = app.cover_of(id); app.img.cover(&c, side * ctx.pixels_per_point()).map(|t| t.0) });
    let (k1, k3) = (pal.strip[0], pal.strip[2]);
    w::cover(&p, &mut app.icons, &ctx, art, 7.0, tex.as_ref(), 1.0, k1, k3);
    let x = art.right() + 12.0;
    let right = r.right() - pad;
    let back = w::icon_btn(ui, &mut app.icons, Id::new("mini-volver"), Pos2::new(right - 38.0, r.top() + pad + 6.0), 24.0, "wmax", 12.0, 1.6, Fill::None, theme::white(0.8), None, theme::white(0.12));
    if back.clicked() { out = Some(Out::Back); }
    back.on_hover_text(app.t.get("miniBack"));
    let close = w::icon_btn(ui, &mut app.icons, Id::new("mini-cerrar"), Pos2::new(right - 9.0, r.top() + pad + 6.0), 24.0, "wclose", 12.0, 1.6, Fill::None, theme::white(0.8), None, theme::white(0.12));
    if close.clicked() { out = Some(Out::Close); }
    close.on_hover_text(app.t.get("close"));
    let tw = right - 56.0 - x;
    let (title, artist) = info.unwrap_or_else(|| (app.t.get("idleTitle").to_string(), String::new()));
    w::text(ui, &p, Pos2::new(x, r.top() + pad + 1.0), &title, 14.5, W::Bold, Color32::WHITE, tw, Align2::LEFT_TOP);
    if !artist.is_empty() { w::text(ui, &p, Pos2::new(x, r.top() + pad + 21.0), &artist, 12.5, W::Regular, theme::white(0.8), tw + 50.0, Align2::LEFT_TOP); }
    let cy = art.bottom() - 14.0;
    let mut act = None;
    let has = cur.is_some();
    let dim = if has { Color32::WHITE } else { theme::white(0.3) };
    let prev = w::icon_btn(ui, &mut app.icons, Id::new("mini-ant"), Pos2::new(x + 14.0, cy), 30.0, "prev", 16.0, 1.6, Fill::Solid, dim, None, theme::white(0.12));
    let playing = app.playing();
    let play = w::icon_btn(ui, &mut app.icons, Id::new("mini-play"), Pos2::new(x + 14.0 + 38.0, cy), 32.0, if playing { "pause" } else { "play" }, 16.0, 1.6, Fill::Solid, Color32::from_rgb(0x10, 0x12, 0x14), Some(pal.accent), Color32::WHITE);
    let nextb = w::icon_btn(ui, &mut app.icons, Id::new("mini-sig"), Pos2::new(x + 14.0 + 76.0, cy), 30.0, "next", 16.0, 1.6, Fill::Solid, dim, None, theme::white(0.12));
    if has {
        if prev.clicked() { act = Some(Cmd::Prev); }
        if play.clicked() { act = Some(Cmd::Toggle); }
        if nextb.clicked() { act = Some(Cmd::Next); }
    } else if play.clicked() && !app.ix.songs.is_empty() {
        act = Some(Cmd::ShufflePlay(app.ix.songs.to_vec()));
    }
    let d = app.duration();
    let bx = x + 14.0 + 76.0 + 26.0;
    if d > 0.0 && bx + 30.0 < right {
        let pos = app.pos(now);
        let tl = w::clock(pos);
        let tg = w::galley(ui, &tl, 11.0, W::Regular, theme::dim(), 60.0);
        let pr = Rect::from_min_size(Pos2::new(bx, cy - 1.5), Vec2::new((right - bx - tg.size().x - 8.0).max(10.0), 3.0));
        p.rect_filled(pr, 1.5, theme::white(0.25));
        let k = (pos / d).clamp(0.0, 1.0) as f32;
        p.rect_filled(Rect::from_min_size(pr.min, Vec2::new(pr.width() * k, 3.0)), 1.5, pal.vivid);
        p.galley(Pos2::new(right - tg.size().x, cy - tg.size().y / 2.0), tg, theme::dim());
        let hit = ui.interact(pr.expand2(Vec2::new(0.0, 8.0)), Id::new("mini-avance"), Sense::click());
        w::pointer(ui, &hit);
        if hit.clicked() { if let Some(pp) = hit.interact_pointer_pos() { act = Some(Cmd::Seek(((pp.x - pr.left()) / pr.width()).clamp(0.0, 1.0) as f64 * d)); } }
    }
    (act, out)
}

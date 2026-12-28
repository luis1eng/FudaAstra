use egui::{Context, Id};

pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0.0 { return 0.0; }
    if t >= 1.0 { return 1.0; }
    let (cx, bx) = (3.0 * x1, 3.0 * (x2 - x1) - 3.0 * x1);
    let ax = 1.0 - cx - bx;
    let (cy, by) = (3.0 * y1, 3.0 * (y2 - y1) - 3.0 * y1);
    let ay = 1.0 - cy - by;
    let sx = |u: f32| ((ax * u + bx) * u + cx) * u;
    let mut u = t;
    for _ in 0..8 {
        let d = (3.0 * ax * u + 2.0 * bx) * u + cx;
        let e = sx(u) - t;
        if e.abs() < 1e-5 { break; }
        if d.abs() < 1e-6 { break; }
        u -= e / d;
    }
    if !(0.0..=1.0).contains(&u) || (sx(u) - t).abs() > 1e-3 {
        let (mut lo, mut hi) = (0.0, 1.0);
        u = t;
        for _ in 0..30 {
            if sx(u) < t { lo = u; } else { hi = u; }
            u = (lo + hi) / 2.0;
        }
    }
    ((ay * u + by) * u + cy) * u
}
pub fn out(t: f32) -> f32 {
    bezier(0.2, 0.8, 0.2, 1.0, t)
}
pub fn spring(t: f32) -> f32 {
    bezier(0.22, 1.04, 0.36, 1.0, t)
}
pub fn ease(t: f32) -> f32 {
    bezier(0.25, 0.1, 0.25, 1.0, t)
}
pub fn ease_in(t: f32) -> f32 {
    bezier(0.42, 0.0, 1.0, 1.0, t)
}

pub fn progress(ctx: &Context, start: f64, ms: f32, delay_ms: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let t = ((now - start) as f32 * 1000.0 - delay_ms) / ms;
    if t < 1.0 { ctx.request_repaint(); }
    t.clamp(0.0, 1.0)
}

pub fn to(ctx: &Context, id: Id, target: f32, ms: f32, curve: fn(f32) -> f32) -> f32 {
    #[derive(Clone, Copy)]
    struct S { from: f32, to: f32, start: f64 }
    let now = ctx.input(|i| i.time);
    let s = ctx.data_mut(|d| {
        let s = d.get_temp_mut_or_insert_with(id, || S { from: target, to: target, start: now });
        if s.to != target {
            let t = (((now - s.start) as f32 * 1000.0) / ms).clamp(0.0, 1.0);
            s.from = s.from + (s.to - s.from) * curve(t);
            s.to = target;
            s.start = now;
        }
        *s
    });
    let t = (((now - s.start) as f32 * 1000.0) / ms).clamp(0.0, 1.0);
    if t < 1.0 { ctx.request_repaint(); }
    s.from + (s.to - s.from) * curve(t)
}

pub fn flag(ctx: &Context, id: Id, on: bool, ms: f32) -> f32 {
    to(ctx, id, if on { 1.0 } else { 0.0 }, ms, ease)
}

#[cfg(test)]
mod tests {
    #[test]
    fn curvas() {
        assert!((super::bezier(0.0, 0.0, 1.0, 1.0, 0.5) - 0.5).abs() < 1e-3);
        assert!(super::out(0.5) > 0.8);
        assert!((1..100).any(|i| super::spring(i as f32 / 100.0) > 1.0), "la de las letras pasa un poco y vuelve");
        assert_eq!(super::out(1.0), 1.0);
    }
}

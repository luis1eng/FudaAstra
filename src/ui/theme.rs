use egui::Color32;

pub const BASE: Color32 = Color32::from_rgb(0x12, 0x14, 0x17);
pub const WHITE: Color32 = Color32::WHITE;

pub fn dim() -> Color32 {
    Color32::from_white_alpha(173)
}
pub fn card() -> Color32 {
    Color32::from_white_alpha(17)
}
pub fn card2() -> Color32 {
    Color32::from_white_alpha(31)
}
pub fn line() -> Color32 {
    Color32::from_white_alpha(36)
}
pub fn white(a: f32) -> Color32 {
    Color32::from_white_alpha((a.clamp(0.0, 1.0) * 255.0).round() as u8)
}
pub fn black(a: f32) -> Color32 {
    Color32::from_black_alpha((a.clamp(0.0, 1.0) * 255.0).round() as u8)
}
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}
pub fn mix(a: Color32, b: Color32, p: f32) -> Color32 {
    let p = p.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 * p + y as f32 * (1.0 - p)).round() as u8;
    Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}
pub fn alpha(c: Color32, a: f32) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    rgba(r, g, b, a)
}
pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    mix(b, a, t.clamp(0.0, 1.0))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub strip: [Color32; 5],
    pub deep: [Color32; 3],
    pub base: Color32,
    pub vivid: Color32,
    pub accent: Color32,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            strip: [rgb(0x77), rgb(0x6a), rgb(0x5c), rgb(0x4e), rgb(0x40)],
            deep: [Color32::from_rgb(0x33, 0x39, 0x3f), Color32::from_rgb(0x2a, 0x2f, 0x36), Color32::from_rgb(0x26, 0x2b, 0x31)],
            base: BASE,
            vivid: Color32::from_rgb(0xd3, 0xdc, 0xe1),
            accent: Color32::from_rgb(0xbc, 0xd3, 0xdc),
        }
    }
}
fn rgb(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}
impl Palette {
    pub fn lerp(&self, o: &Palette, t: f32) -> Palette {
        let f = |a: Color32, b: Color32| lerp(a, b, t);
        Palette {
            strip: std::array::from_fn(|i| f(self.strip[i], o.strip[i])),
            deep: std::array::from_fn(|i| f(self.deep[i], o.deep[i])),
            base: f(self.base, o.base),
            vivid: f(self.vivid, o.vivid),
            accent: f(self.accent, o.accent),
        }
    }
}

fn lin(v: f32) -> f32 {
    let v = v / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
fn unlin(v: f32) -> f32 {
    let v = if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    v.clamp(0.0, 1.0)
}
fn lch(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let bb = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, a.hypot(bb), (bb.atan2(a).to_degrees() + 360.0) % 360.0)
}
pub fn oklch(l: f32, c: f32, h: f32) -> Color32 {
    let to = |c: f32| {
        let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
        let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [
            4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_,
            -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_,
            -0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_,
        ]
    };
    let mut cc = c;
    let mut v = to(cc);
    for _ in 0..24 {
        if v.iter().all(|x| (-0.0005..=1.0005).contains(x)) { break; }
        cc *= 0.9;
        v = to(cc);
    }
    let q = |x: f32| (unlin(x) * 255.0).round() as u8;
    Color32::from_rgb(q(v[0]), q(v[1]), q(v[2]))
}

fn hue_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).abs();
    d.min(360.0 - d)
}

pub fn analyse(data: &[u8]) -> Palette {
    struct X { n: f32, l: f32, c: f32, h: f32, w: f32 }
    let mut bins: std::collections::HashMap<u32, [f32; 4]> = std::collections::HashMap::new();
    for p in data.chunks_exact(4) {
        let k = ((p[0] as u32 >> 5) << 6) | ((p[1] as u32 >> 5) << 3) | (p[2] as u32 >> 5);
        let b = bins.entry(k).or_insert([0.0; 4]);
        b[0] += p[0] as f32;
        b[1] += p[1] as f32;
        b[2] += p[2] as f32;
        b[3] += 1.0;
    }
    let total = (data.len() / 4).max(1) as f32;
    let mut all: Vec<X> = bins.values().map(|[r, g, b, n]| {
        let (l, c, h) = lch(r / n, g / n, b / n);
        let nn = n / total;
        let w = nn.powf(0.6) * (0.012 + c.min(0.2)) * if !(0.16..=0.96).contains(&l) { 0.25 } else { 1.0 };
        X { n: nn, l, c, h, w }
    }).collect();
    if all.is_empty() { return Palette::default(); }
    all.sort_by(|a, b| b.w.partial_cmp(&a.w).unwrap_or(std::cmp::Ordering::Equal));
    let main = &all[0];
    let mut pick: Vec<&X> = vec![main];
    for x in &all {
        if pick.len() == 5 { break; }
        if pick.iter().all(|p| (p.l - x.l).abs() > 0.1 || (hue_gap(p.h, x.h) > 28.0 && x.c > 0.03)) { pick.push(x); }
    }
    while pick.len() < 5 { pick.push(pick[pick.len() - 1]); }
    let colour: f32 = all.iter().map(|x| x.n * x.c).sum();
    let tone = |x: &X, max: f32| if x.c < 0.02 || colour < 0.012 { x.c.min(0.008) } else { x.c.clamp(0.035, max) };
    let second = all.iter().find(|x| x.c > 0.05 && x.n > 0.03 && hue_gap(x.h, main.h) > 35.0 && x.w > main.w * 0.22);
    let same = second.is_none();
    let second = second.unwrap_or(main);
    let warm = |h: f32| if h > 68.0 && h < 118.0 { 62.0 + (h - 68.0) * 0.22 } else { h };
    Palette {
        strip: std::array::from_fn(|i| oklch(pick[i].l.clamp(0.42, 0.84), pick[i].c.min(0.15), pick[i].h)),
        deep: [
            oklch(0.385, tone(main, 0.088), warm(main.h)),
            oklch(if same { 0.31 } else { 0.34 }, tone(second, 0.078), warm(second.h)),
            oklch(0.315, tone(main, 0.07), warm(main.h)),
        ],
        base: oklch(0.195, tone(main, 0.088) * 0.4, warm(main.h)),
        vivid: oklch(0.7, if main.c < 0.02 || colour < 0.012 { 0.01 } else { (main.c * 1.15).clamp(0.08, 0.165) }, main.h),
        accent: oklch(0.84, tone(main, 0.1), main.h),
    }
}

pub struct Swatch { pub shade: [Color32; 4], pub paper: Color32, pub ink: Color32 }
pub fn swatch(p: &Palette) -> Swatch {
    Swatch { shade: [mix(p.vivid, p.deep[0], 0.45), p.deep[0], p.deep[2], p.base], paper: black(0.22), ink: WHITE }
}

#[cfg(not(windows))]
fn fc_match(pattern: &str) -> Option<String> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}", pattern]).output().ok()?;
    let f = String::from_utf8(out.stdout).ok()?;
    (out.status.success() && !f.is_empty()).then_some(f)
}
#[cfg(windows)]
fn fc_match(_: &str) -> Option<String> { None }

pub fn fonts(ctx: &egui::Context, extra_scripts: bool, zh: bool) {
    use egui::{FontData, FontDefinitions, FontFamily};
    let mut defs = FontDefinitions::default();
    let read = |paths: &[&str]| paths.iter().find_map(|p| std::fs::read(p).ok());
    let win = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()) + r"\Fonts\";
    let wf = |n: &str| format!("{win}{n}");
    let (r, s, b, i) = if cfg!(windows) {
        (vec![wf("segoeui.ttf")], vec![wf("seguisb.ttf")], vec![wf("segoeuib.ttf")], vec![wf("segoeuii.ttf")])
    } else {
        let d = "/usr/share/fonts/opentype/inter/";
        let with = |inter: &str, pattern: &str| [format!("{d}{inter}")].into_iter().chain(fc_match(pattern)).collect::<Vec<_>>();
        (with("Inter-Regular.otf", "sans-serif"), with("Inter-SemiBold.otf", "sans-serif:semibold"), with("Inter-Bold.otf", "sans-serif:bold"), with("Inter-Italic.otf", "sans-serif:italic"))
    };
    let put = |name: &str, paths: &[String], defs: &mut FontDefinitions| -> bool {
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        match read(&refs) {
            Some(bytes) => { defs.font_data.insert(name.into(), FontData::from_owned(bytes).into()); true }
            None => false,
        }
    };
    let has_r = put("m-regular", &r, &mut defs);
    let has_s = put("m-semi", &s, &mut defs);
    let has_b = put("m-bold", &b, &mut defs);
    let has_i = put("m-italic", &i, &mut defs);
    let mut fallbacks: Vec<String> = vec![];
    if extra_scripts {
        let list: Vec<(&str, Vec<String>)> = if cfg!(windows) {
            let (a, b) = (("m-ja", vec![wf("YuGothR.ttc"), wf("msgothic.ttc")]), ("m-cjk", vec![wf("msyh.ttc"), wf("simsun.ttc")]));
            let (first, second) = if zh { (b, a) } else { (a, b) };
            vec![first, second, ("m-kr", vec![wf("malgun.ttf")]), ("m-sym", vec![wf("seguisym.ttf")])]
        } else {
            vec![("m-cjk", fc_match("sans-serif:lang=zh-cn").into_iter().collect()), ("m-ja", fc_match("sans-serif:lang=ja").into_iter().collect()), ("m-kr", fc_match("sans-serif:lang=ko").into_iter().collect())]
        };
        let mut seen: Vec<String> = vec![];
        for (n, p) in list {
            if p.first().is_some_and(|f| seen.contains(f)) { continue; }
            if put(n, &p, &mut defs) { fallbacks.push(n.into()); seen.extend(p.first().cloned()); }
        }
    }
    let base_fallback: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let fam = |main: Option<&str>| -> Vec<String> {
        let mut v: Vec<String> = main.map(|m| vec![m.to_string()]).unwrap_or_default();
        v.extend(fallbacks.iter().cloned());
        v.extend(base_fallback.iter().cloned());
        v
    };
    let regular = fam(has_r.then_some("m-regular"));
    defs.families.insert(FontFamily::Proportional, regular.clone());
    defs.families.insert(FontFamily::Name("semi".into()), fam(if has_s { Some("m-semi") } else if has_r { Some("m-regular") } else { None }));
    defs.families.insert(FontFamily::Name("bold".into()), fam(if has_b { Some("m-bold") } else if has_s { Some("m-semi") } else if has_r { Some("m-regular") } else { None }));
    defs.families.insert(FontFamily::Name("italic".into()), fam(if has_i { Some("m-italic") } else if has_r { Some("m-regular") } else { None }));
    ctx.set_fonts(defs);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paleta_de_una_portada() {
        let mut px = vec![];
        for i in 0..24 * 24 {
            if i % 24 < 12 { px.extend([40, 90, 200, 255]); } else { px.extend([15, 15, 15, 255]); }
        }
        let p = analyse(&px);
        let [r, g, b, _] = p.strip[0].to_array();
        assert!(b > r && b > g, "azul primero");
        let [r, g, b, _] = p.base.to_array();
        assert!(r < 40 && g < 45 && b < 60, "fondo oscuro");
        let gray: Vec<u8> = (0..24 * 24).flat_map(|i| { let v = (i % 200) as u8; [v, v, v, 255] }).collect();
        let p = analyse(&gray);
        let [r, g, b, _] = p.deep[0].to_array();
        assert!(r.abs_diff(b) < 8 && r.abs_diff(g) < 8);
        assert_eq!(oklch(1.0, 0.0, 0.0), Color32::from_rgb(255, 255, 255));
        assert_eq!(oklch(0.0, 0.0, 0.0), Color32::from_rgb(0, 0, 0));
    }
}

use std::collections::HashMap;

pub const LANGS: &[(&str, &str, &str)] = &[
    ("en", "English", include_str!("../../assets/i18n/en.json")),
    ("es", "Español", include_str!("../../assets/i18n/es.json")),
    ("pt", "Português", include_str!("../../assets/i18n/pt.json")),
    ("fr", "Français", include_str!("../../assets/i18n/fr.json")),
    ("de", "Deutsch", include_str!("../../assets/i18n/de.json")),
    ("it", "Italiano", include_str!("../../assets/i18n/it.json")),
    ("ru", "Русский", include_str!("../../assets/i18n/ru.json")),
    ("id", "Bahasa Indonesia", include_str!("../../assets/i18n/id.json")),
    ("zh", "中文（简体）", include_str!("../../assets/i18n/zh.json")),
    ("ja", "日本語", include_str!("../../assets/i18n/ja.json")),
];

#[cfg(not(windows))]
const LINUX: &[(&str, &str)] = &[("mpvMissing2", "mpvMissingLinux"), ("mpvPick", "mpvPickLinux"), ("mediaKeysHint", "mediaKeysHintLinux"), ("keyWin", "keyWinLinux")];

pub struct Texts {
    pub lang: String,
    map: HashMap<String, String>,
}

fn parse(json: &str) -> HashMap<String, String> {
    serde_json::from_str(json).unwrap_or_default()
}

impl Texts {
    pub fn new(locale: &str) -> Self {
        let code = locale.split(['-', '_', '.']).next().unwrap_or("").to_lowercase();
        let (lang, _, json) = LANGS.iter().find(|l| l.0 == code).unwrap_or(&LANGS[0]);
        let mut map = parse(LANGS[0].2);
        if *lang != "en" { map.extend(parse(json)); }
        #[cfg(not(windows))]
        for (k, linux) in LINUX { if let Some(v) = map.get(*linux).cloned() { map.insert(k.to_string(), v); } }
        Self { lang: lang.to_string(), map }
    }
    pub fn get(&self, k: &str) -> &str {
        self.map.get(k).map(String::as_str).unwrap_or("")
    }
    pub fn fmt(&self, k: &str, args: &[&str]) -> String {
        let mut s = self.get(k).to_string();
        for (i, a) in args.iter().enumerate() {
            s = s.replace(&format!("{{{i}}}"), a);
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn todos_los_idiomas_completos() {
        let en = parse(LANGS[0].2);
        assert!(en.len() > 200);
        for (code, _, json) in LANGS {
            let m = parse(json);
            assert_eq!(m.len(), en.len(), "{code}");
            for (k, v) in &en {
                let t = m.get(k).unwrap_or_else(|| panic!("{code}: falta {k}"));
                assert!(!t.trim().is_empty(), "{code}: {k} vacío");
                for i in 0..4 { assert_eq!(v.contains(&format!("{{{i}}}")), t.contains(&format!("{{{i}}}")), "{code}: {k} {{{i}}}"); }
            }
        }
        let t = Texts::new("es-ES");
        assert_eq!(t.fmt("keyMoved", &["Ctrl + S", "A", "B"]), "Ctrl + S pasó de «A» a «B»");
        assert_eq!(Texts::new("zh-Hans-CN").lang, "zh");
        assert_eq!(Texts::new("ko-KR").lang, "en");
    }
}

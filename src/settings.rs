use std::{collections::BTreeMap, fs, io, path::PathBuf};
pub const DEFAULT: &str = "All other apps";
pub const GESTURES: [&str; 6] = [
    "Turn right",
    "Turn left",
    "Press",
    "Hold 600 ms",
    "Press + turn right",
    "Press + turn left",
];
pub const ACTIONS: [&str; 10] = [
    "None",
    "Volume up",
    "Volume down",
    "Mute",
    "Play / pause",
    "Previous track",
    "Next track",
    "Scroll up",
    "Scroll down",
    "Custom shortcut",
];
pub const MODES: [&str; 5] = [
    "Follow volume",
    "Half brightness",
    "Off",
    "Manual",
    "Full brightness",
];
#[derive(Clone, Debug, PartialEq)]
pub struct Binding(pub usize, pub String);
impl Binding {
    pub fn title(&self) -> String {
        if self.0 == 9 && !self.1.is_empty() {
            self.1.clone()
        } else {
            ACTIONS[self.0].to_owned()
        }
    }
}
pub type Map = [Binding; 6];
#[derive(Debug, PartialEq)]
pub struct Settings {
    pub theme: usize,
    pub mode: usize,
    pub pulse: bool,
    pub enabled: bool,
    pub reverse: bool,
    pub axis: usize,
    pub profiles: BTreeMap<String, Map>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: 0,
            mode: 0,
            pulse: true,
            enabled: true,
            reverse: false,
            axis: 0,
            profiles: BTreeMap::from([(
                DEFAULT.into(),
                [1, 2, 3, 0, 0, 0].map(|v| Binding(v, String::new())),
            )]),
        }
    }
}
fn flag(s: &str) -> Option<bool> {
    s.to_ascii_lowercase().parse().ok()
}
impl Settings {
    pub fn profile(&self, name: &str) -> &str {
        self.profiles
            .keys()
            .find(|k| k.eq_ignore_ascii_case(name))
            .map(String::as_str)
            .unwrap_or(DEFAULT)
    }
    pub fn add(&mut self, app: &str) {
        if !app.is_empty() && !app.contains(['\t', '\n', '\r']) && self.profile(app) == DEFAULT {
            let base = self.profiles[DEFAULT].clone();
            self.profiles.insert(app.to_owned(), base);
        }
    }
    fn path() -> PathBuf {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join("PowerMateExplorer")
            .join("desktop.txt")
    }
    pub fn load() -> io::Result<Self> {
        match fs::read_to_string(Self::path()) {
            Ok(text) => Self::parse(&text).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Unreadable settings. Saving disabled.",
                )
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    fn parse(text: &str) -> Option<Self> {
        let mut rows = text.trim_start_matches('\u{feff}').lines();
        let f: Vec<_> = rows.next()?.split('\t').collect();
        if !(5..=6).contains(&f.len()) {
            return None;
        }
        let mut cfg = Self {
            theme: f.get(5).unwrap_or(&"0").parse().ok()?,
            mode: f[0].parse().ok()?,
            pulse: flag(f[1])?,
            enabled: flag(f[2])?,
            reverse: flag(f[3])?,
            axis: f[4].parse().ok()?,
            profiles: BTreeMap::new(),
        };
        if cfg.mode >= MODES.len() || cfg.axis > 3 || cfg.theme > 2 {
            return None;
        }
        for line in rows {
            let mut parts = line.split('\t');
            let name = parts.next()?.to_owned();
            let mut map = Vec::new();
            for p in parts {
                let (n, k) = p.split_once('|')?;
                let n = n.parse().ok()?;
                if n >= ACTIONS.len() {
                    return None;
                }
                map.push(Binding(n, k.into()))
            }
            cfg.profiles.insert(name, map.try_into().ok()?);
        }
        cfg.profiles.contains_key(DEFAULT).then_some(cfg)
    }
    fn encode(&self) -> String {
        let mut s = format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            self.mode, self.pulse, self.enabled, self.reverse, self.axis, self.theme
        );
        for (name, map) in &self.profiles {
            s.push_str(name);
            for Binding(n, k) in map {
                s.push_str(&format!("\t{n}|{k}"))
            }
            s.push('\n')
        }
        s
    }
    pub fn save(&self) -> io::Result<()> {
        let path = Self::path();
        fs::create_dir_all(path.parent().unwrap())?;
        let temp = path.with_extension("redux.tmp");
        fs::write(&temp, self.encode())?;
        fs::rename(temp, path)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_roundtrip() {
        let mut s = Settings::default();
        s.add("Paint.exe");
        s.profiles.get_mut("Paint.exe").unwrap()[1] = Binding(9, "Z, Control".into());
        assert_eq!(s.profile("PAINT.EXE"), "Paint.exe");
        assert_eq!(s.profiles[DEFAULT][1].0, 2);
        assert_eq!(Some(s),Settings::parse(&format!("\u{feff}{}",Settings::parse("0\tTrue\tTrue\tFalse\t0\r\nAll other apps\t1|\t2|\t3|\t0|\t0|\t0|\r\nPaint.exe\t1|\t9|Z, Control\t3|\t0|\t0|\t0|\r\n").unwrap().encode())));
    }
    #[test]
    fn themes_roundtrip() {
        for theme in 0..3 {
            let cfg = Settings {
                theme,
                ..Default::default()
            };
            assert_eq!(Settings::parse(&cfg.encode()), Some(cfg));
        }
    }
    #[test]
    fn reject_invalid() {
        assert!(Settings::parse("99\tfalse").is_none());
    }
}

//! User-facing customization: every knob the UI exposes, plus its plain-text
//! `key = value` file format (hand-parsed — no dependencies).

use crate::color::{parse_hex, to_hex};
use crate::theme;
use argus_geometry::Color;
use std::io;
use std::path::PathBuf;

macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $($var:ident => $label:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($var),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$var),+];
            pub fn label(self) -> &'static str {
                match self { $($name::$var => $label),+ }
            }
            /// Case-insensitive lookup by label.
            pub fn parse(s: &str) -> Option<$name> {
                let s = s.trim();
                Self::ALL.iter().copied().find(|v| v.label().eq_ignore_ascii_case(s))
            }
            /// The next (`dir > 0`) or previous (`dir < 0`) value, wrapping around.
            pub fn step(self, dir: i32) -> $name {
                let n = Self::ALL.len() as i32;
                let i = Self::ALL.iter().position(|v| *v == self).unwrap_or(0) as i32;
                Self::ALL[(i + dir.signum()).rem_euclid(n) as usize]
            }
        }
    };
}

choice!(
    /// Which edge of the window the tab strip sits on.
    TabPosition { Top => "Top", Bottom => "Bottom", Left => "Left", Right => "Right" }
);
choice!(
    /// How tabs are drawn.
    TabStyle { Rounded => "Rounded", Flat => "Flat", Underline => "Underline", Pill => "Pill" }
);
choice!(
    /// Height of the bars (a Vivaldi-style UI density).
    Density { Compact => "Compact", Normal => "Normal", Spacious => "Spacious" }
);
choice!(
    /// Corner style of the address field.
    OmniShape { Pill => "Pill", Rounded => "Rounded", Square => "Square" }
);
choice!(
    /// Whether the toolbar sits above or below the page.
    ToolbarPosition { Top => "Top", Bottom => "Bottom" }
);
choice!(
    /// Where typed text that is not an address is searched.
    SearchEngine {
        DuckDuckGo => "DuckDuckGo",
        Google => "Google",
        Bing => "Bing",
        Yandex => "Yandex",
        Brave => "Brave",
    }
);

impl SearchEngine {
    /// The search URL for an already percent-encoded query.
    pub fn query_url(self, encoded: &str) -> String {
        match self {
            SearchEngine::DuckDuckGo => format!("https://duckduckgo.com/?q={encoded}"),
            SearchEngine::Google => format!("https://www.google.com/search?q={encoded}"),
            SearchEngine::Bing => format!("https://www.bing.com/search?q={encoded}"),
            SearchEngine::Yandex => format!("https://yandex.com/search/?text={encoded}"),
            SearchEngine::Brave => format!("https://search.brave.com/search?q={encoded}"),
        }
    }
}

/// One adjustable setting in the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Radius,
    TabPosition,
    TabStyle,
    Density,
    TabWidth,
    TabClose,
    ToolbarPosition,
    OmniShape,
    ShowHome,
    Search,
    Bookmarks,
    Status,
    FontSize,
}

/// How a [`Field`] is edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Toggle,
    Cycle,
    Step,
}

impl Field {
    pub const ALL: [Field; 13] = [
        Field::Radius,
        Field::TabPosition,
        Field::TabStyle,
        Field::Density,
        Field::TabWidth,
        Field::TabClose,
        Field::ToolbarPosition,
        Field::OmniShape,
        Field::ShowHome,
        Field::Search,
        Field::Bookmarks,
        Field::Status,
        Field::FontSize,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Radius => "Corner radius",
            Field::TabPosition => "Position",
            Field::TabStyle => "Style",
            Field::Density => "Density",
            Field::TabWidth => "Tab width",
            Field::TabClose => "Close buttons",
            Field::ToolbarPosition => "Position",
            Field::OmniShape => "Address bar",
            Field::ShowHome => "Home button",
            Field::Search => "Search engine",
            Field::Bookmarks => "Bookmarks bar",
            Field::Status => "Status bar",
            Field::FontSize => "Font size",
        }
    }

    pub fn kind(self) -> Kind {
        match self {
            Field::TabClose | Field::ShowHome | Field::Bookmarks | Field::Status => Kind::Toggle,
            Field::Radius | Field::TabWidth | Field::FontSize => Kind::Step,
            _ => Kind::Cycle,
        }
    }
}

/// Everything the user can customize about the browser UI.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Index into [`theme::PRESET_NAMES`].
    pub preset: usize,
    /// Accent color replacing the preset's own, if set.
    pub accent: Option<Color>,
    /// Per-role color overrides (`color.<role> = #rrggbb` in the file).
    pub overrides: Vec<(String, Color)>,
    pub radius: u32,
    pub tab_position: TabPosition,
    pub tab_style: TabStyle,
    pub density: Density,
    pub tab_width: u32,
    pub tab_close: bool,
    pub toolbar_position: ToolbarPosition,
    pub omni_shape: OmniShape,
    pub show_home: bool,
    pub search: SearchEngine,
    pub bookmarks_bar: bool,
    pub status_bar: bool,
    pub font_size: u32,
    pub bookmarks: Vec<(String, String)>,
    /// Initial window size in points.
    pub window: (u32, u32),
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            preset: 0,
            accent: None,
            overrides: Vec::new(),
            radius: 8,
            tab_position: TabPosition::Top,
            tab_style: TabStyle::Rounded,
            density: Density::Normal,
            tab_width: 200,
            tab_close: true,
            toolbar_position: ToolbarPosition::Top,
            omni_shape: OmniShape::Pill,
            show_home: true,
            search: SearchEngine::DuckDuckGo,
            bookmarks_bar: true,
            status_bar: false,
            font_size: 13,
            bookmarks: vec![
                ("Example".into(), "https://example.com".into()),
                ("Rust".into(), "https://www.rust-lang.org".into()),
                ("Wikipedia".into(), "https://en.wikipedia.org".into()),
                ("Hacker News".into(), "https://news.ycombinator.com".into()),
            ],
            window: (1280, 800),
        }
    }
}

fn step(v: u32, delta: i32, lo: u32, hi: u32) -> u32 {
    (v as i32 + delta).clamp(lo as i32, hi as i32) as u32
}

impl Settings {
    /// Change one field: toggles flip, cycles wrap, steppers clamp.
    pub fn adjust(&mut self, f: Field, dir: i32) {
        let d = if dir < 0 { -1 } else { 1 };
        match f {
            Field::Radius => self.radius = step(self.radius, d * 2, 0, 16),
            Field::TabPosition => self.tab_position = self.tab_position.step(d),
            Field::TabStyle => self.tab_style = self.tab_style.step(d),
            Field::Density => self.density = self.density.step(d),
            Field::TabWidth => self.tab_width = step(self.tab_width, d * 20, 120, 280),
            Field::TabClose => self.tab_close = !self.tab_close,
            Field::ToolbarPosition => self.toolbar_position = self.toolbar_position.step(d),
            Field::OmniShape => self.omni_shape = self.omni_shape.step(d),
            Field::ShowHome => self.show_home = !self.show_home,
            Field::Search => self.search = self.search.step(d),
            Field::Bookmarks => self.bookmarks_bar = !self.bookmarks_bar,
            Field::Status => self.status_bar = !self.status_bar,
            Field::FontSize => self.font_size = step(self.font_size, d, 11, 17),
        }
    }

    /// The current value of a field, as shown in the panel.
    pub fn value(&self, f: Field) -> String {
        let onoff = |b: bool| if b { "On" } else { "Off" }.to_string();
        match f {
            Field::Radius => format!("{} px", self.radius),
            Field::TabPosition => self.tab_position.label().into(),
            Field::TabStyle => self.tab_style.label().into(),
            Field::Density => self.density.label().into(),
            Field::TabWidth => format!("{} px", self.tab_width),
            Field::TabClose => onoff(self.tab_close),
            Field::ToolbarPosition => self.toolbar_position.label().into(),
            Field::OmniShape => self.omni_shape.label().into(),
            Field::ShowHome => onoff(self.show_home),
            Field::Search => self.search.label().into(),
            Field::Bookmarks => onoff(self.bookmarks_bar),
            Field::Status => onoff(self.status_bar),
            Field::FontSize => format!("{} px", self.font_size),
        }
    }

    /// Restore every visual option to its default, keeping bookmarks and window size.
    pub fn reset_look(&mut self) {
        let keep = (std::mem::take(&mut self.bookmarks), self.window);
        *self = Settings::default();
        self.bookmarks = keep.0;
        self.window = keep.1;
    }

    /// Parse the text format. Unknown keys and bad values are ignored, so a
    /// hand-edited file can never stop the browser from starting.
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        let mut bookmarks: Option<Vec<(String, String)>> = None;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim();
            let num = v.parse::<u32>().ok();
            match k.as_str() {
                "preset" => {
                    if let Some(i) = theme::preset_index(v) {
                        s.preset = i;
                    }
                }
                "accent" => s.accent = parse_hex(v),
                "radius" => {
                    if let Some(n) = num {
                        s.radius = n.min(16);
                    }
                }
                "tab_position" => s.tab_position = TabPosition::parse(v).unwrap_or(s.tab_position),
                "tab_style" => s.tab_style = TabStyle::parse(v).unwrap_or(s.tab_style),
                "density" => s.density = Density::parse(v).unwrap_or(s.density),
                "tab_width" => {
                    if let Some(n) = num {
                        s.tab_width = n.clamp(120, 280);
                    }
                }
                "tab_close" => s.tab_close = parse_bool(v).unwrap_or(s.tab_close),
                "toolbar_position" => {
                    s.toolbar_position = ToolbarPosition::parse(v).unwrap_or(s.toolbar_position)
                }
                "address_bar" => s.omni_shape = OmniShape::parse(v).unwrap_or(s.omni_shape),
                "home_button" => s.show_home = parse_bool(v).unwrap_or(s.show_home),
                "search" => s.search = SearchEngine::parse(v).unwrap_or(s.search),
                "bookmarks_bar" => s.bookmarks_bar = parse_bool(v).unwrap_or(s.bookmarks_bar),
                "status_bar" => s.status_bar = parse_bool(v).unwrap_or(s.status_bar),
                "font_size" => {
                    if let Some(n) = num {
                        s.font_size = n.clamp(11, 17);
                    }
                }
                "bookmarks" => {
                    if v.eq_ignore_ascii_case("none") {
                        bookmarks = Some(Vec::new());
                    }
                }
                "bookmark" => {
                    if let Some((t, u)) = v.split_once('|') {
                        let (t, u) = (t.trim(), u.trim());
                        if !t.is_empty() && !u.is_empty() {
                            bookmarks
                                .get_or_insert_with(Vec::new)
                                .push((t.to_string(), u.to_string()));
                        }
                    }
                }
                "window" => {
                    if let Some((w, h)) = v.split_once('x') {
                        if let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>()) {
                            s.window = (w.clamp(480, 4000), h.clamp(320, 3000));
                        }
                    }
                }
                other => {
                    if let Some(role) = other.strip_prefix("color.") {
                        if let (true, Some(c)) = (theme::COLOR_KEYS.contains(&role), parse_hex(v)) {
                            s.overrides.retain(|(r, _)| r != role);
                            s.overrides.push((role.to_string(), c));
                        }
                    }
                }
            }
        }
        if let Some(b) = bookmarks {
            s.bookmarks = b;
        }
        s
    }

    /// Serialize to the text format (what [`Settings::parse`] reads back).
    pub fn to_text(&self) -> String {
        let mut o = String::new();
        let mut kv = |k: &str, v: String| o.push_str(&format!("{k} = {v}\n"));
        kv("preset", theme::PRESET_NAMES[self.preset.min(theme::PRESET_NAMES.len() - 1)].into());
        if let Some(a) = self.accent {
            kv("accent", to_hex(a));
        }
        kv("radius", self.radius.to_string());
        kv("tab_position", self.tab_position.label().into());
        kv("tab_style", self.tab_style.label().into());
        kv("density", self.density.label().into());
        kv("tab_width", self.tab_width.to_string());
        kv("tab_close", self.tab_close.to_string());
        kv("toolbar_position", self.toolbar_position.label().into());
        kv("address_bar", self.omni_shape.label().into());
        kv("home_button", self.show_home.to_string());
        kv("search", self.search.label().into());
        kv("bookmarks_bar", self.bookmarks_bar.to_string());
        kv("status_bar", self.status_bar.to_string());
        kv("font_size", self.font_size.to_string());
        kv("window", format!("{}x{}", self.window.0, self.window.1));
        for (role, c) in &self.overrides {
            kv(&format!("color.{role}"), to_hex(*c));
        }
        if self.bookmarks.is_empty() {
            kv("bookmarks", "none".into());
        }
        for (t, u) in &self.bookmarks {
            kv("bookmark", format!("{t} | {u}"));
        }
        o
    }
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "true" | "on" | "yes" | "1" => Some(true),
        "false" | "off" | "no" | "0" => Some(false),
        _ => None,
    }
}

pub fn config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("MANDARIN_CONFIG")
        .filter(|path| !path.is_empty())
    {
        return PathBuf::from(path);
    }

    if let Some(path) = std::env::var_os("APPDATA")
        .filter(|path| !path.is_empty())
    {
        return PathBuf::from(path)
            .join("Mandarin")
            .join("settings.conf");
    }

    if let Some(path) = std::env::var_os("USERPROFILE")
        .filter(|path| !path.is_empty())
    {
        return PathBuf::from(path)
            .join("AppData")
            .join("Roaming")
            .join("Mandarin")
            .join("settings.conf");
    }

    if let Some(path) = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
    {
        return PathBuf::from(path)
            .join("mandarin")
            .join("settings.conf");
    }

    if let Some(path) = std::env::var_os("HOME")
        .filter(|path| !path.is_empty())
    {
        return PathBuf::from(path)
            .join(".config")
            .join("mandarin")
            .join("settings.conf");
    }

    PathBuf::from("settings.conf")
}

pub fn load() -> Settings {
    match std::fs::read_to_string(config_path()) {
        Ok(text) => Settings::parse(text.trim_start_matches('\u{feff}')),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Settings::default()
        }
        Err(error) => {
            eprintln!("[Mandarin Settings] Load failed: {error}");
            Settings::default()
        }
    }
}

pub fn save(settings: &Settings) -> io::Result<()> {
    let path = config_path();

    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }

    std::fs::write(path, settings.to_text())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::rgb;

    #[test]
    fn defaults_roundtrip_through_text() {
        let s = Settings::default();
        assert_eq!(Settings::parse(&s.to_text()), s);
    }

    #[test]
    fn customized_roundtrip() {
        let mut s = Settings::default();
        s.preset = 3;
        s.accent = Some(rgb(0x123456));
        s.tab_position = TabPosition::Left;
        s.tab_style = TabStyle::Pill;
        s.density = Density::Compact;
        s.radius = 14;
        s.search = SearchEngine::Yandex;
        s.status_bar = true;
        s.overrides.push(("frame".into(), rgb(0x010203)));
        s.bookmarks = vec![("A".into(), "https://a.test".into())];
        assert_eq!(Settings::parse(&s.to_text()), s);
        s.bookmarks.clear();
        assert_eq!(Settings::parse(&s.to_text()), s, "an empty bookmark list survives");
    }

    #[test]
    fn garbage_is_ignored_and_numbers_are_clamped() {
        let s = Settings::parse(
            "nonsense\ntab_position = sideways\nradius = 999\ntab_width = 5\nfont_size = 99\n\
             accent = notacolor\ncolor.bogus = #fff\ncolor.frame = #fff\nwindow = 1x1\n",
        );
        assert_eq!(s.tab_position, TabPosition::Top, "bad enum value keeps the default");
        assert_eq!(s.radius, 16);
        assert_eq!(s.tab_width, 120);
        assert_eq!(s.font_size, 17);
        assert_eq!(s.accent, None);
        assert_eq!(s.overrides, vec![("frame".to_string(), rgb(0xffffff))]);
        assert_eq!(s.window, (480, 320));
    }

    #[test]
    fn adjust_cycles_toggles_and_clamps() {
        let mut s = Settings::default();
        s.adjust(Field::TabPosition, 1);
        assert_eq!(s.tab_position, TabPosition::Bottom);
        s.adjust(Field::TabPosition, -1);
        s.adjust(Field::TabPosition, -1);
        assert_eq!(s.tab_position, TabPosition::Right, "wraps backwards");
        let before = s.status_bar;
        s.adjust(Field::Status, 1);
        assert_eq!(s.status_bar, !before);
        for _ in 0..30 {
            s.adjust(Field::Radius, 1);
        }
        assert_eq!(s.radius, 16);
        for _ in 0..30 {
            s.adjust(Field::TabWidth, -1);
        }
        assert_eq!(s.tab_width, 120);
    }

    #[test]
    fn reset_keeps_bookmarks() {
        let mut s = Settings::default();
        s.bookmarks = vec![("X".into(), "https://x.test".into())];
        s.radius = 0;
        s.reset_look();
        assert_eq!(s.radius, Settings::default().radius);
        assert_eq!(s.bookmarks.len(), 1);
    }

    #[test]
    fn every_field_has_a_value() {
        let s = Settings::default();
        for f in Field::ALL {
            assert!(!s.value(f).is_empty());
            assert!(!f.label().is_empty());
        }
    }
}

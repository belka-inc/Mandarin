//! Color themes: built-in presets, accent swatches, and user overrides.

use crate::color::{contrast_text, mix, rgb};
use crate::settings::Settings;
use argus_geometry::Color;

/// Every color the chrome paints with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Window background / tab strip.
    pub frame: Color,
    pub toolbar: Color,
    /// Inactive tab background (styles that fill inactive tabs).
    pub tab: Color,
    pub tab_active: Color,
    pub tab_text: Color,
    pub tab_active_text: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub omnibox: Color,
    pub omnibox_text: Color,
    pub hint: Color,
    pub border: Color,
    pub icon: Color,
    pub panel: Color,
    pub panel_text: Color,
    pub status: Color,
    pub status_text: Color,
}

/// The role names accepted as `color.<role>` in the settings file.
pub const COLOR_KEYS: [&str; 17] = [
    "frame",
    "toolbar",
    "tab",
    "tab_active",
    "tab_text",
    "tab_active_text",
    "accent",
    "accent_text",
    "omnibox",
    "omnibox_text",
    "hint",
    "border",
    "icon",
    "panel",
    "panel_text",
    "status",
    "status_text",
];

impl Palette {
    /// The color slot for a role name from [`COLOR_KEYS`].
    pub fn slot(&mut self, role: &str) -> Option<&mut Color> {
        Some(match role {
            "frame" => &mut self.frame,
            "toolbar" => &mut self.toolbar,
            "tab" => &mut self.tab,
            "tab_active" => &mut self.tab_active,
            "tab_text" => &mut self.tab_text,
            "tab_active_text" => &mut self.tab_active_text,
            "accent" => &mut self.accent,
            "accent_text" => &mut self.accent_text,
            "omnibox" => &mut self.omnibox,
            "omnibox_text" => &mut self.omnibox_text,
            "hint" => &mut self.hint,
            "border" => &mut self.border,
            "icon" => &mut self.icon,
            "panel" => &mut self.panel,
            "panel_text" => &mut self.panel_text,
            "status" => &mut self.status,
            "status_text" => &mut self.status_text,
            _ => return None,
        })
    }
}

/// The names of the built-in presets, in panel order.
pub const PRESET_NAMES: [&str; 7] = [
    "Mandarin", "Midnight", "Daylight", "Graphite", "Forest", "Sakura", "Nord",
];

/// Accent swatches offered in the panel.
pub const ACCENTS: [Color; 8] = [
    rgb(0xff8a1f),
    rgb(0x4c8bf5),
    rgb(0x4cc38a),
    rgb(0xe0507a),
    rgb(0x9b6bff),
    rgb(0xe5484d),
    rgb(0xf5c518),
    rgb(0x20b2aa),
];

/// Index of a preset by (case-insensitive) name.
pub fn preset_index(name: &str) -> Option<usize> {
    PRESET_NAMES
        .iter()
        .position(|n| n.eq_ignore_ascii_case(name.trim()))
}

struct Base {
    frame: u32,
    toolbar: u32,
    tab: u32,
    text: u32,
    accent: u32,
    omnibox: u32,
    border: u32,
}

fn build(b: Base) -> Palette {
    let (frame, toolbar, text, accent) = (rgb(b.frame), rgb(b.toolbar), rgb(b.text), rgb(b.accent));
    let omnibox = rgb(b.omnibox);
    Palette {
        frame,
        toolbar,
        tab: rgb(b.tab),
        tab_active: toolbar,
        tab_text: mix(text, frame, 0.38),
        tab_active_text: text,
        accent,
        accent_text: contrast_text(accent),
        omnibox,
        omnibox_text: text,
        hint: mix(text, omnibox, 0.55),
        border: rgb(b.border),
        icon: mix(text, toolbar, 0.12),
        panel: mix(toolbar, frame, 0.25),
        panel_text: text,
        status: frame,
        status_text: mix(text, frame, 0.3),
    }
}

/// A built-in preset's palette (out-of-range indexes clamp to the last preset).
pub fn preset_palette(i: usize) -> Palette {
    let b = match i.min(PRESET_NAMES.len() - 1) {
        0 => Base { frame: 0x1f1a16, toolbar: 0x2b241e, tab: 0x2b241e, text: 0xf3e9df, accent: 0xff8a1f, omnibox: 0x17130f, border: 0x3a3029 },
        1 => Base { frame: 0x1b1f27, toolbar: 0x242a35, tab: 0x2a2f39, text: 0xe6e9ef, accent: 0x4c8bf5, omnibox: 0x151921, border: 0x323a48 },
        2 => Base { frame: 0xdfe3ea, toolbar: 0xffffff, tab: 0xeceff4, text: 0x1c2430, accent: 0x2e86de, omnibox: 0xeef1f6, border: 0xc9d0db },
        3 => Base { frame: 0x161616, toolbar: 0x202020, tab: 0x262626, text: 0xeaeaea, accent: 0xb0b8c4, omnibox: 0x111111, border: 0x333333 },
        4 => Base { frame: 0x141c17, toolbar: 0x1c2822, tab: 0x22302a, text: 0xe4efe8, accent: 0x4cc38a, omnibox: 0x101713, border: 0x2c3d34 },
        5 => Base { frame: 0xf3dfe6, toolbar: 0xfff6f9, tab: 0xf9e8ee, text: 0x3b2430, accent: 0xe0507a, omnibox: 0xf7e6ec, border: 0xe3c4d0 },
        _ => Base { frame: 0x2e3440, toolbar: 0x3b4252, tab: 0x434c5e, text: 0xeceff4, accent: 0x88c0d0, omnibox: 0x2b303b, border: 0x4c566a },
    };
    build(b)
}

/// The palette in effect: the chosen preset, then the accent, then per-role overrides.
pub fn palette(s: &Settings) -> Palette {
    let mut p = preset_palette(s.preset);
    if let Some(a) = s.accent {
        p.accent = a;
        p.accent_text = contrast_text(a);
    }
    for (role, c) in &s.overrides {
        if let Some(slot) = p.slot(role) {
            *slot = *c;
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_distinct_and_named() {
        let all: Vec<Palette> = (0..PRESET_NAMES.len()).map(preset_palette).collect();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(preset_index("nord"), Some(6));
        assert_eq!(preset_index("nope"), None);
    }

    #[test]
    fn accent_and_overrides_apply_in_order() {
        let mut s = Settings::default();
        s.accent = Some(rgb(0x00ff00));
        s.overrides.push(("frame".into(), rgb(0x123456)));
        let p = palette(&s);
        assert_eq!(p.accent, rgb(0x00ff00));
        assert_eq!(p.frame, rgb(0x123456));
        assert_eq!(p.toolbar, preset_palette(0).toolbar);
    }

    #[test]
    fn every_color_key_resolves() {
        let mut p = preset_palette(0);
        for k in COLOR_KEYS {
            assert!(p.slot(k).is_some(), "{k}");
        }
        assert!(p.slot("nope").is_none());
    }
}

//! Small color helpers: hex parsing/printing, mixing, contrast.

use argus_geometry::Color;

/// An opaque color from `0xRRGGBB`.
pub const fn rgb(hex: u32) -> Color {
    Color::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Parse `#rgb`, `#rrggbb` or `#rrggbbaa` (the `#` is optional).
pub fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim().trim_start_matches('#');
    if !s.is_ascii() {
        return None;
    }
    let v = |i: usize, n: usize| u8::from_str_radix(s.get(i..i + n)?, 16).ok();
    match s.len() {
        3 => Some(Color::rgb(v(0, 1)? * 17, v(1, 1)? * 17, v(2, 1)? * 17)),
        6 => Some(Color::rgb(v(0, 2)?, v(2, 2)?, v(4, 2)?)),
        8 => Some(Color::rgba(v(0, 2)?, v(2, 2)?, v(4, 2)?, v(6, 2)?)),
        _ => None,
    }
}

/// Print as `#rrggbb` (or `#rrggbbaa` when translucent).
pub fn to_hex(c: Color) -> String {
    if c.a == 255 {
        format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
    } else {
        format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
    }
}

/// Linear blend from `a` (t = 0) to `b` (t = 1).
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color::rgba(l(a.r, b.r), l(a.g, b.g), l(a.b, b.b), l(a.a, b.a))
}

/// `c` with its alpha replaced.
pub fn alpha(c: Color, a: u8) -> Color {
    Color { a, ..c }
}

/// Perceived brightness in `0.0..=1.0`.
pub fn luma(c: Color) -> f32 {
    (0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32) / 255.0
}

/// Black or white, whichever reads better on `bg`.
pub fn contrast_text(bg: Color) -> Color {
    if luma(bg) > 0.6 {
        rgb(0x111111)
    } else {
        rgb(0xffffff)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        assert_eq!(parse_hex("#ff8a1f"), Some(Color::rgb(0xff, 0x8a, 0x1f)));
        assert_eq!(parse_hex("f80"), Some(Color::rgb(0xff, 0x88, 0x00)));
        assert_eq!(parse_hex("#11223344"), Some(Color::rgba(0x11, 0x22, 0x33, 0x44)));
        assert_eq!(to_hex(Color::rgb(1, 2, 3)), "#010203");
        assert_eq!(parse_hex(&to_hex(Color::rgba(9, 8, 7, 6))), Some(Color::rgba(9, 8, 7, 6)));
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("#12"), None);
        assert_eq!(parse_hex("#gggggg"), None);
        assert_eq!(parse_hex("#ééé"), None);
    }

    #[test]
    fn mixing_and_contrast() {
        assert_eq!(mix(rgb(0), rgb(0xffffff), 0.0), rgb(0));
        assert_eq!(mix(rgb(0), rgb(0xffffff), 1.0), rgb(0xffffff));
        assert_eq!(contrast_text(rgb(0xffffff)), rgb(0x111111));
        assert_eq!(contrast_text(rgb(0x000000)), rgb(0xffffff));
    }
}

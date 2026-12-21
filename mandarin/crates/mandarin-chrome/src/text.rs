//! Text measurement behind a trait, so layout and hit-testing can be unit-tested
//! without any font files.

/// Measures the advance width of text in pixels.
pub trait TextMetrics {
    fn width(&self, text: &str, size: f32) -> f32;
}

/// A font-free estimate: fine for tests and as a fallback when no system font loads.
#[derive(Clone, Copy, Debug, Default)]
pub struct ApproxMetrics;

impl TextMetrics for ApproxMetrics {
    fn width(&self, text: &str, size: f32) -> f32 {
        text.chars()
            .map(|c| if c.is_ascii() { size * 0.55 } else { size })
            .sum()
    }
}

impl TextMetrics for argus_gfx::Font {
    fn width(&self, text: &str, size: f32) -> f32 {
        self.measure(text, size)
    }
}

/// `text`, shortened with `...` so it fits in `max_w` pixels at `size`.
pub fn fit(text: &str, size: f32, max_w: f32, m: &dyn TextMetrics) -> String {
    if m.width(text, size) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for c in text.chars() {
        let mut probe = out.clone();
        probe.push(c);
        probe.push_str("...");
        if m.width(&probe, size) > max_w {
            break;
        }
        out.push(c);
    }
    out.push_str("...");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_is_untouched() {
        assert_eq!(fit("hello", 10.0, 100.0, &ApproxMetrics), "hello");
    }

    #[test]
    fn long_text_is_truncated_to_fit() {
        let out = fit("a very long page title indeed", 10.0, 60.0, &ApproxMetrics);
        assert!(out.ends_with("..."), "{out}");
        assert!(ApproxMetrics.width(&out, 10.0) <= 60.0, "{out}");
    }
}

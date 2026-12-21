mod measurement_cache;

use std::sync::{Arc, Mutex};

use crate::graphics::fonts::{FontId, FontManager};

use measurement_cache::MeasurementCache;

pub struct TextEngine {
    fonts: Arc<FontManager>,
    cache: Mutex<MeasurementCache>,
}

impl TextEngine {
    pub fn new(fonts: Arc<FontManager>) -> Self {
        Self {
            fonts,
            cache: Mutex::new(MeasurementCache::default()),
        }
    }

    pub fn measure(&self, text: &str, size: f32, font_key: u32, bold: bool, italic: bool) -> f32 {
        if text.is_empty() || !size.is_finite() || size <= 0.0 {
            return 0.0;
        }

        let size = size.clamp(1.0, 512.0);

        let mut cache = self.cache.lock().unwrap();

        cache.measure(text, size, font_key, bold, italic, || {
            self.measure_uncached(text, size, font_key, bold, italic)
        })
    }

    fn measure_uncached(
        &self,
        text: &str,
        size: f32,
        font_key: u32,
        bold: bool,
        italic: bool,
    ) -> f32 {
        let mut width = 0.0;

        let mut previous: Option<(FontId, char)> = None;

        let raster_size = (size * 64.0).round() / 64.0;

        for character in text.chars() {
            if matches!(
                character,
                '\n' | '\r' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FE0E}' | '\u{FE0F}'
            ) {
                continue;
            }

            let resolved = self.fonts.resolve(character, font_key, bold, italic);

            if let Some((previous_id, previous_char)) = previous {
                if previous_id == resolved.id {
                    width += resolved
                        .font
                        .horizontal_kern(previous_char, character, size)
                        .unwrap_or(0.0);
                }
            }

            let metrics = resolved.font.metrics(character, raster_size);

            width += metrics.advance_width;

            previous = Some((resolved.id, character));
        }

        width
    }

    pub fn invalidate(&self) {
        self.cache.lock().unwrap().clear();
    }

    pub fn print_stats(&self) {
        let cache = self.cache.lock().unwrap();

        println!("========== TEXT ENGINE ==========");
        println!("Measurement entries: {}", cache.len());
        println!("Measurement hits: {}", cache.hits());
        println!("Measurement misses: {}", cache.misses());
        println!("Measurement hit rate: {:.2}%", cache.hit_rate());
        println!("=================================");
    }
}

impl mandarin_chrome::TextMetrics for TextEngine {
    fn width(&self, text: &str, size_px: f32) -> f32 {
        self.measure(text, size_px, 0, false, false)
    }
}

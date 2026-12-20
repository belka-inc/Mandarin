use super::fonts::FontId;
use fontdue::{Font, Metrics};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    font_id: FontId,
    character: char,
    size: u32,
}

pub struct CachedGlyph {
    pub metrics: Metrics,
    pub bitmap: Vec<u8>,
}

pub struct GlyphCache {
    glyphs: HashMap<GlyphKey, CachedGlyph>,
    memory: usize,
    limit: usize,
    hits: u64,
    misses: u64,
}

impl GlyphCache {
    pub fn new(limit: usize) -> Self {
        Self {
            glyphs: HashMap::new(),
            memory: 0,
            limit,
            hits: 0,
            misses: 0,
        }
    }

    pub fn get(
        &mut self,
        font_id: FontId,
        font: &Font,
        character: char,
        size: f32,
    ) -> &CachedGlyph {
        let size = size.clamp(1.0, 512.0);

        let key = GlyphKey {
            font_id,
            character,
            size: (size * 64.0).round() as u32,
        };

        if self.glyphs.contains_key(&key) {
            self.hits += 1;
        } else {
            self.misses += 1;

            let normalized_size = key.size as f32 / 64.0;

            let (metrics, bitmap) = font.rasterize(character, normalized_size);

            if self.memory.saturating_add(bitmap.len()) > self.limit {
                self.clear();
            }

            self.memory += bitmap.len();

            self.glyphs.insert(key, CachedGlyph { metrics, bitmap });
        }

        self.glyphs.get(&key).unwrap()
    }

    pub fn clear(&mut self) {
        self.glyphs.clear();
        self.memory = 0;
    }

    pub fn len(&self) -> usize {
        self.glyphs.len()
    }

    pub fn memory_usage(&self) -> usize {
        self.memory
    }

    pub fn hit_rate(&self) -> f64 {
        let total = self.hits + self.misses;

        if total == 0 {
            return 0.0;
        }

        self.hits as f64 / total as f64 * 100.0
    }
}

impl Default for GlyphCache {
    fn default() -> Self {
        Self::new(16 * 1024 * 1024)
    }
}

pub mod cache;
pub mod canvas;
pub mod fonts;
pub mod shapes;
pub mod text;

use std::sync::Arc;

use argus_gfx::DisplayList;

use cache::GlyphCache;
use canvas::Canvas;
use fonts::FontManager;

pub struct Renderer {
    fonts: Arc<FontManager>,
    cache: GlyphCache,
}

impl Renderer {
    pub fn new(fonts: Arc<FontManager>) -> Self {
        Self {
            fonts,
            cache: GlyphCache::default(),
        }
    }

    pub fn render(
        &mut self,
        list: &DisplayList,
        width: u32,
        height: u32,
        background: u32,
    ) -> Vec<u32> {
        let Some(mut canvas) = Canvas::new(width, height, background) else {
            return Vec::new();
        };

        for rect in &list.rects {
            shapes::draw_rect(&mut canvas, rect);
        }

        for run in &list.runs {
            text::draw_text(&mut canvas, self.fonts.as_ref(), &mut self.cache, run);
        }

        canvas.into_pixels()
    }

    /// Whether the primary face has a real glyph for `c` (not `.notdef`).
    pub fn has_glyph(&self, c: char) -> bool {
        let resolved = self.fonts.resolve(c, 0, false, false);

        resolved.font.lookup_glyph_index(c) != 0
    }

    pub fn cached_glyphs(&self) -> usize {
        self.cache.len()
    }

    pub fn cache_memory(&self) -> usize {
        self.cache.memory_usage()
    }

    pub fn glyph_hit_rate(&self) -> f64 {
        self.cache.hit_rate()
    }

    pub fn loaded_fonts(&self) -> usize {
        self.fonts.loaded_count()
    }

    pub fn registered_fonts(&self) -> usize {
        self.fonts.registered_count()
    }

    pub fn set_font_redraw_callback<F>(&self, callback: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.fonts.set_redraw_callback(callback);
    }

    pub fn take_font_changes(&self) -> bool {
        self.fonts.take_changed()
    }
}

use argus_dom::Document;
use argus_gfx::Font;
use argus_layout::{ImageSizes, Layout, layout_scrolled};

#[derive(Default)]
pub struct LayoutCache {
    layout: Option<Layout>,
    width: u32,
    height: u32,
    scroll_y: f32,
    scroll_sensitive: bool,
    hits: u64,
    misses: u64,
}

impl LayoutCache {
    pub fn invalidate(&mut self) {
        self.layout = None;
        self.scroll_sensitive = false;
    }

    pub fn hits(&self) -> u64 {
        self.hits
    }

    pub fn misses(&self) -> u64 {
        self.misses
    }

    pub fn get(&self) -> Option<&Layout> {
        self.layout.as_ref()
    }

    pub fn prepare(
        &mut self,
        document: &Document,
        font: &Font,
        width: u32,
        height: u32,
        scroll_y: f32,
    ) -> bool {
        let size_changed = self.width != width || self.height != height;

        let scroll_changed = (self.scroll_y - scroll_y).abs() > f32::EPSILON;

        let needs_layout =
            self.layout.is_none() || size_changed || (self.scroll_sensitive && scroll_changed);

        if !needs_layout {
            self.hits += 1;
            return false;
        }

        let images = ImageSizes::default();

        let layout = layout_scrolled(
            document,
            font,
            width as f32,
            height as f32,
            scroll_y,
            &images,
        );

        self.scroll_sensitive = layout.overlay_rects < layout.rects.len()
            || layout.overlay_runs < layout.runs.len()
            || layout.overlay_images < layout.images.len()
            || layout.overlay_bg_images < layout.bg_images.len();

        self.width = width;
        self.height = height;
        self.scroll_y = scroll_y;
        self.layout = Some(layout);
        self.misses += 1;

        true
    }
}

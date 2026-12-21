pub mod benchmark;
pub mod browser;
pub mod fonts;
pub mod input;
pub mod layout_cache;
pub mod navigation;
pub mod page;
pub mod renderer;
pub mod scroll;
pub mod tabs;
use crate::typography::TextEngine;
use std::collections::HashMap;
use std::sync::Arc;

use std::time::Instant;

use argus_gfx::{DisplayList, Font, render_display_list};

use crate::graphics::Renderer;
use crate::ui::chrome::Chrome;
use crate::ui::toolbar::Hit;

use winit::event_loop::EventLoopProxy;

pub use self::browser::Hover;

use self::browser::PendingNav;
use self::layout_cache::LayoutCache;
use self::page::Page;
use self::scroll::ScrollState;
use self::tabs::TabState;

pub const NEW_TAB: &str = include_str!("../../assets/pages/newtab.html");

pub const TESTS: &str = include_str!("../../assets/pages/tests.html");

/// Events posted to the event loop by the engine.
#[derive(Debug)]
pub enum AppEvent {
    /// A background page fetch finished; results with a stale generation are
    /// dropped.
    Navigation {
        generation: u64,
        result: Result<navigation::PageData, navigation::NavError>,
    },
}

/// The transient message shown at the right of the address bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Loading,
    Info(String),
    Error(String),
}

/// Keyboard focus inside a page text field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Focus {
    pub field: input::Field,
    /// Caret position in characters.
    pub caret: usize,
}

/// Address-bar editing state and its paint cache.
pub struct ToolbarState {
    pub editing: bool,
    pub text: String,
    pub caret: usize,
    /// The whole text is selected (typing replaces it).
    pub selected: bool,
    pub hover: Option<Hit>,
    pub width: f32,
    pub dirty: bool,
    cache: Option<(u32, u32, Vec<u32>)>,
}

impl Default for ToolbarState {
    fn default() -> Self {
        Self {
            editing: false,
            text: String::new(),
            caret: 0,
            selected: false,
            hover: None,
            width: 0.0,
            dirty: true,
            cache: None,
        }
    }
}

impl ToolbarState {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }
}

pub struct Engine {
    pub font: Font,
    pub page: Page,
    pub graphics: Renderer,
    pub text_engine: Arc<TextEngine>,
    pub chrome: Chrome,
    pub scroll: ScrollState,
    pub layout_cache: LayoutCache,
    /// Event-loop proxy used by background fetches (`None` in headless mode,
    /// where pages are fetched synchronously).
    pub proxy: Option<EventLoopProxy<AppEvent>>,
    /// Visited URLs and the index of the current one.
    pub history: Vec<String>,
    pub history_index: usize,
    pub pending: Option<PendingNav>,
    /// Parked tabs; the active tab's slot is `None` (its state is live above).
    pub tabs: Vec<Option<TabState>>,
    pub active_tab: usize,
    generation: u64,
    pub status: Option<Status>,
    pub focus: Option<Focus>,
    pub toolbar: ToolbarState,
    /// Canvas color declared by the page (`html`/`body` background).
    pub page_background: Option<u32>,
    /// Persistent page storage and deterministic JS event history.
    pub js_storage: HashMap<String, String>,
    pub js_events: Vec<argus_domscript::Interaction>,
    pixels: Vec<u32>,
    width: u32,
    height: u32,
    background: u32,
    dirty: bool,
    use_argus: bool,
    frame_count: u64,
    render_time_sum: f64,
    render_time_max: f64,
}

impl Engine {
    pub fn new(proxy: Option<EventLoopProxy<AppEvent>>) -> Result<Self, String> {
        let (mut font, font_manager) = fonts::load_font()?;

        let font_manager = Arc::new(font_manager);

        let graphics = Renderer::new(Arc::clone(&font_manager));

        let text_engine = Arc::new(TextEngine::new(Arc::clone(&font_manager)));

        let use_argus = std::env::args().any(|arg| arg == "--renderer=argus");

        if !use_argus {
            let measurer = Arc::clone(&text_engine);

            font.set_text_measurer(Arc::new(move |text, size, font_key, bold, italic| {
                measurer.measure(text, size, font_key, bold, italic)
            }));

            println!("[Typography] Mandarin Text Engine enabled");
            println!("[Typography] Shared Font Manager enabled");
            println!("[Typography] Measurement Cache enabled");
            println!("[Typography] Styled Metrics enabled");
        }

        let tests = std::env::args().any(|arg| arg == "--tests");

        let (mut page, html) = if tests {
            (Page::from_html(navigation::TESTS_URL, TESTS), TESTS)
        } else {
            (Page::new_tab(), NEW_TAB)
        };
        input::ensure_field_ids(&mut page.document);
        let page_background = navigation::page_background(html);

        println!("[Argus] Loaded {}", page.url);

        println!(
            "[Graphics] Backend: {}",
            if use_argus { "Argus" } else { "Mandarin" }
        );

        println!("[Graphics] Layout Cache enabled");
        println!("[Graphics] Viewport Culling enabled");
        println!("[Graphics] Glyph Cache enabled");
        println!("[Graphics] Background Font Loading enabled");

        let mut toolbar = ToolbarState::default();
        toolbar.text = navigation::pretty_url(&page.url);

        let chrome = Chrome::new();
        chrome.print_info();

        Ok(Self {
            font,
            history: vec![page.url.clone()],
            page,
            graphics,
            text_engine,
            chrome,
            scroll: ScrollState::default(),
            layout_cache: LayoutCache::default(),
            proxy,
            history_index: 0,
            pending: None,
            tabs: vec![None],
            active_tab: 0,
            generation: 0,
            status: None,
            focus: None,
            toolbar,
            page_background,
            js_storage: HashMap::new(),
            js_events: Vec::new(),
            pixels: Vec::new(),
            width: 0,
            height: 0,
            background: 0,
            dirty: true,
            use_argus,
            frame_count: 0,
            render_time_sum: 0.0,
            render_time_max: 0.0,
        })
    }

    pub fn invalidate_ui(&mut self) {
        self.toolbar.cache = None;
        self.toolbar.mark_dirty();
    }

    pub fn resize_ui(&mut self, width: u32, height: u32) -> bool {
        if !self.chrome.resize(width, height) {
            return false;
        }

        self.invalidate_ui();

        true
    }

    pub fn refresh_ui(&mut self) {
        self.chrome.rebuild();
        self.invalidate_ui();
        self.dirty = true;
    }

    pub fn toggle_settings(&mut self) {
        self.chrome.toggle_panel();
        self.invalidate_ui();
    }

    pub fn close_settings(&mut self) -> bool {
        if !self.chrome.close_panel() {
            return false;
        }

        self.invalidate_ui();

        true
    }

    pub fn settings_open(&self) -> bool {
        self.chrome.panel_open
    }

    pub fn content_size(&self) -> (u32, u32) {
        self.chrome.content_size()
    }

    pub fn page_position(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.chrome.page_position(x, y)
    }

    pub fn scroll_by(&mut self, delta: f32) -> bool {
        if self.scroll.scroll_by(delta) {
            self.dirty = true;
            return true;
        }

        false
    }

    pub fn scroll_to(&mut self, position: f32) -> bool {
        if self.scroll.scroll_to(position) {
            self.dirty = true;
            return true;
        }

        false
    }

    pub fn invalidate(&mut self) {
        self.layout_cache.invalidate();
        self.dirty = true;
        self.frame_count = 0;
        self.render_time_sum = 0.0;
        self.render_time_max = 0.0;
    }

    pub fn render(&mut self, width: u32, height: u32, background: u32) -> &[u32] {
        if width == 0 || height == 0 {
            return &[];
        }

        self.toolbar.width = width as f32;

        // Pages default to the usual white canvas; internal pages keep the
        // browser's dark background unless they declare their own.
        let background = self.page_background.unwrap_or_else(|| {
            if self.page.url.starts_with("mandarin://") {
                background
            } else {
                0x00FFFFFF
            }
        });

        if self.graphics.take_font_changes() {
            self.text_engine.invalidate();
            self.layout_cache.invalidate();
            self.invalidate_ui();
            self.dirty = true;

            println!("[Typography] Font set changed");
            println!("[Typography] Metrics invalidated");
            println!("[Chrome] UI cache invalidated");
        }

        let size_changed = self.width != width || self.height != height;

        if !self.dirty && !size_changed && self.background == background {
            return &self.pixels;
        }

        let total_start = Instant::now();
        let layout_start = Instant::now();

        let mut layout_changed = self.layout_cache.prepare(
            &self.page.document,
            &self.font,
            width,
            height,
            self.scroll.y,
        );

        let document_height = self
            .layout_cache
            .get()
            .expect("Layout cache is empty")
            .height;

        if self.scroll.update(document_height, height as f32) {
            layout_changed |= self.layout_cache.prepare(
                &self.page.document,
                &self.font,
                width,
                height,
                self.scroll.y,
            );
        }

        let layout_time = layout_start.elapsed().as_secs_f64() * 1000.0;

        let layout = self.layout_cache.get().expect("Layout cache is empty");

        let total_rects = layout.rects.len();
        let total_runs = layout.runs.len();
        let links = layout.links.len();

        let culling_start = Instant::now();

        let list = scroll::display_list(layout, self.scroll.y, height as f32);

        let culling_time = culling_start.elapsed().as_secs_f64() * 1000.0;

        let visible_rects = list.rects.len();
        let visible_runs = list.runs.len();

        let raster_start = Instant::now();

        self.pixels = if self.use_argus {
            render_argus(&list, &self.font, width, height, background)
        } else {
            self.graphics.render(&list, width, height, background)
        };

        let raster_time = raster_start.elapsed().as_secs_f64() * 1000.0;

        let total_time = total_start.elapsed().as_secs_f64() * 1000.0;

        self.width = width;
        self.height = height;
        self.background = background;
        self.dirty = false;

        if layout_changed {
            if !self.use_argus {
                self.text_engine.print_stats();
            }
            println!("========== MANDARIN RENDERER ==========");
            println!("URL: {}", self.page.url);
            println!("Viewport: {}x{}", width, height);
            println!("Document height: {:.1}", document_height);
            println!("Maximum scroll: {:.1}", self.scroll.max_scroll());
            println!("Layout Cache: MISS");
            println!("Rectangles: {}/{}", visible_rects, total_rects);
            println!("Text runs: {}/{}", visible_runs, total_runs);
            println!("Links: {}", links);
            println!("Layout: {:.3} ms", layout_time);
            println!("Culling: {:.3} ms", culling_time);
            println!("Rasterization: {:.3} ms", raster_time);
            println!("Total: {:.3} ms", total_time);
            println!("Cached glyphs: {}", self.graphics.cached_glyphs());
            println!(
                "Glyph cache hit rate: {:.2}%",
                self.graphics.glyph_hit_rate()
            );

            println!(
                "Loaded fonts: {}/{}",
                self.graphics.loaded_fonts(),
                self.graphics.registered_fonts()
            );
            println!(
                "Glyph memory: {:.2} KiB",
                self.graphics.cache_memory() as f64 / 1024.0
            );
            println!("=======================================");
        } else {
            self.frame_count += 1;
            self.render_time_sum += total_time;
            self.render_time_max = self.render_time_max.max(total_time);

            if self.frame_count == 1 || self.frame_count % 30 == 0 {
                let average = self.render_time_sum / self.frame_count as f64;

                println!("============ SCROLL STATS ============");
                println!("Layout Cache: HIT");
                println!("Cache hits: {}", self.layout_cache.hits());
                println!("Cache misses: {}", self.layout_cache.misses());
                println!("Scroll Y: {:.1}", self.scroll.y);
                println!("Rendered frames: {}", self.frame_count);
                println!("Layout lookup: {:.4} ms", layout_time);
                println!("Culling: {:.4} ms", culling_time);
                println!("Rasterization: {:.3} ms", raster_time);
                println!("Current: {:.3} ms", total_time);
                println!("Average: {:.3} ms", average);
                println!("Maximum: {:.3} ms", self.render_time_max);
                println!("Cached glyphs: {}", self.graphics.cached_glyphs());
                println!("======================================");
            }
        }

        self.draw_caret();

        &self.pixels
    }
}

fn render_argus(
    list: &DisplayList,
    font: &Font,
    width: u32,
    height: u32,
    background: u32,
) -> Vec<u32> {
    let canvas = render_display_list(list, font, width, height);

    let background_r = (background >> 16) & 255;
    let background_g = (background >> 8) & 255;
    let background_b = background & 255;

    canvas
        .pixels
        .chunks_exact(4)
        .map(|pixel| {
            let alpha = pixel[3] as u32;
            let inverse = 255 - alpha;

            let r = (pixel[0] as u32 * alpha + background_r * inverse) / 255;

            let g = (pixel[1] as u32 * alpha + background_g * inverse) / 255;

            let b = (pixel[2] as u32 * alpha + background_b * inverse) / 255;

            (r << 16) | (g << 8) | b
        })
        .collect()
}

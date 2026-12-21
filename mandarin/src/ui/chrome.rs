use mandarin_chrome::{Layout, Palette, Rc, Settings, TabRects, ToolbarRects, layout, theme};

pub struct Chrome {
    pub settings: Settings,
    pub palette: Palette,
    pub layout: Layout,

    pub panel_open: bool,
    pub panel_scroll: f32,
    pub tab_scroll: f32,

    width: u32,
    height: u32,
    revision: u64,
}

impl Chrome {
    pub fn new() -> Self {
        Self::with_settings(Settings::default())
    }

    pub fn with_settings(settings: Settings) -> Self {
        let width = 1280;
        let height = 800;

        let palette = theme::palette(&settings);
        let layout = layout::compute(width as i32, height as i32, &settings);

        Self {
            settings,
            palette,
            layout,
            panel_open: false,
            panel_scroll: 0.0,
            tab_scroll: 0.0,
            width,
            height,
            revision: 0,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) -> bool {
        if width == 0 || height == 0 {
            return false;
        }

        if self.width == width && self.height == height {
            return false;
        }

        self.width = width;
        self.height = height;

        self.rebuild();

        true
    }

    pub fn rebuild(&mut self) {
        self.palette = theme::palette(&self.settings);

        self.layout = layout::compute(
            self.width.min(i32::MAX as u32) as i32,
            self.height.min(i32::MAX as u32) as i32,
            &self.settings,
        );

        self.revision = self.revision.wrapping_add(1);
    }

    pub fn replace_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.panel_scroll = 0.0;
        self.tab_scroll = 0.0;
        self.rebuild();
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn content_rect(&self) -> Rc {
        self.layout.content
    }

    pub fn content_size(&self) -> (u32, u32) {
        let rect = self.content_rect();

        (rect.w.max(0) as u32, rect.h.max(0) as u32)
    }

    pub fn content_contains(&self, x: f32, y: f32) -> bool {
        let rect = self.content_rect();

        x >= rect.x as f32
            && y >= rect.y as f32
            && x < rect.x as f32 + rect.w as f32
            && y < rect.y as f32 + rect.h as f32
    }

    pub fn page_position(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        if !self.content_contains(x, y) {
            return None;
        }

        let rect = self.content_rect();

        Some((x - rect.x as f32, y - rect.y as f32))
    }

    pub fn toolbar_rects(&self) -> ToolbarRects {
        layout::toolbar_rects(self.layout.toolbar, &self.settings)
    }

    pub fn tab_rects(&self, count: usize) -> TabRects {
        layout::tab_rects(&self.layout, &self.settings, count)
    }

    pub fn panel_rect(&self) -> Rc {
        layout::panel_rect(
            self.width.min(i32::MAX as u32) as i32,
            self.height.min(i32::MAX as u32) as i32,
        )
    }

    pub fn toggle_panel(&mut self) {
        self.panel_open = !self.panel_open;
        self.panel_scroll = 0.0;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn close_panel(&mut self) -> bool {
        if !self.panel_open {
            return false;
        }

        self.panel_open = false;
        self.panel_scroll = 0.0;
        self.revision = self.revision.wrapping_add(1);

        true
    }

    pub fn font_size(&self) -> f32 {
        self.settings.font_size as f32
    }

    pub fn radius(&self) -> f32 {
        self.settings.radius as f32
    }

    pub fn print_info(&self) {
        let content = self.content_rect();

        println!("[Chrome] Mandarin Chrome initialized");
        println!("[Chrome] Window: {}x{}", self.width, self.height);

        println!(
            "[Chrome] Content: {}x{} at ({}, {})",
            content.w, content.h, content.x, content.y
        );

        println!("[Chrome] Vertical tabs: {}", self.layout.vertical);

        println!(
            "[Chrome] Bookmarks bar: {}",
            self.layout.bookmarks.is_some()
        );

        println!("[Chrome] Status bar: {}", self.layout.status.is_some());

        println!("[Chrome] Font size: {} px", self.settings.font_size);

        println!("[Chrome] Corner radius: {} px", self.settings.radius);
    }
}

impl Default for Chrome {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mandarin_chrome::{Density, TabPosition, ToolbarPosition};

    #[test]
    fn default_content_is_inside_window() {
        let chrome = Chrome::new();

        let content = chrome.content_rect();

        assert!(content.x >= 0);
        assert!(content.y >= 0);
        assert!(content.w > 0);
        assert!(content.h > 0);

        assert!(content.x + content.w <= chrome.width() as i32);
        assert!(content.y + content.h <= chrome.height() as i32);
    }

    #[test]
    fn resize_updates_layout() {
        let mut chrome = Chrome::new();

        let revision = chrome.revision();

        assert!(chrome.resize(1920, 1080));

        assert_eq!(chrome.width(), 1920);
        assert_eq!(chrome.height(), 1080);

        assert!(chrome.revision() > revision);
        assert!(!chrome.resize(1920, 1080));
    }

    #[test]
    fn zero_size_is_ignored() {
        let mut chrome = Chrome::new();

        assert!(!chrome.resize(0, 800));
        assert!(!chrome.resize(1280, 0));
        assert!(!chrome.resize(0, 0));

        assert_eq!(chrome.width(), 1280);
        assert_eq!(chrome.height(), 800);
    }

    #[test]
    fn page_coordinates_are_relative_to_content() {
        let chrome = Chrome::new();

        let content = chrome.content_rect();

        let position = chrome.page_position(content.x as f32 + 25.0, content.y as f32 + 40.0);

        assert_eq!(position, Some((25.0, 40.0)));
    }

    #[test]
    fn outside_content_is_rejected() {
        let chrome = Chrome::new();

        assert_eq!(chrome.page_position(-1.0, -1.0), None);

        assert_eq!(
            chrome.page_position(chrome.width() as f32, chrome.height() as f32,),
            None
        );
    }

    #[test]
    fn settings_panel_can_be_toggled() {
        let mut chrome = Chrome::new();

        assert!(!chrome.panel_open);

        chrome.toggle_panel();

        assert!(chrome.panel_open);

        chrome.panel_scroll = 120.0;

        assert!(chrome.close_panel());
        assert!(!chrome.panel_open);
        assert_eq!(chrome.panel_scroll, 0.0);
        assert!(!chrome.close_panel());
    }

    #[test]
    fn all_layout_combinations_fit_window() {
        let mut chrome = Chrome::new();

        for position in [
            TabPosition::Top,
            TabPosition::Bottom,
            TabPosition::Left,
            TabPosition::Right,
        ] {
            for toolbar in [ToolbarPosition::Top, ToolbarPosition::Bottom] {
                for density in [Density::Compact, Density::Normal, Density::Spacious] {
                    chrome.settings.tab_position = position;
                    chrome.settings.toolbar_position = toolbar;
                    chrome.settings.density = density;

                    chrome.rebuild();

                    let content = chrome.content_rect();

                    assert!(content.x >= 0);
                    assert!(content.y >= 0);
                    assert!(content.w > 0);
                    assert!(content.h > 0);

                    assert!(content.x + content.w <= chrome.width() as i32);

                    assert!(content.y + content.h <= chrome.height() as i32);
                }
            }
        }
    }

    #[test]
    fn vertical_tabs_move_the_content() {
        let mut chrome = Chrome::new();

        chrome.settings.tab_position = TabPosition::Left;
        chrome.rebuild();

        assert!(chrome.layout.vertical);
        assert!(chrome.content_rect().x > 0);

        chrome.settings.tab_position = TabPosition::Right;
        chrome.rebuild();

        assert!(chrome.layout.vertical);
        assert_eq!(chrome.content_rect().x, 0);

        assert!(chrome.content_rect().w < chrome.width() as i32);
    }
}

//! Interactive browser behaviour on top of the layout engine: navigation and
//! history, the address bar, mouse hit-testing, focus and keyboard input, and
//! painting of the toolbar.

use super::input;
use super::navigation::{self, NavError, PageData};
use super::page::Page;
use super::{AppEvent, Engine, Focus, NEW_TAB, Status, TESTS};
use crate::ui::tabs::{self, TabHit};
use crate::ui::theme::*;
use crate::ui::toolbar::{self, Hit};

use argus_dom::NodeId;
use argus_geometry::Color;
use argus_gfx::{DisplayList, RectFill, TextRun};

use winit::keyboard::{Key, NamedKey};

/// What the mouse cursor is over (drives the cursor icon).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hover {
    None,
    Link,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caret {
    Left,
    Right,
    Home,
    End,
}

/// A remote navigation in flight.
#[derive(Debug, Clone)]
pub struct PendingNav {
    pub url: String,
    pub record: bool,
}

fn color(hex: u32) -> Color {
    Color::rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

fn color_alpha(hex: u32, alpha: u8) -> Color {
    let color = color(hex);

    Color::rgba(color.r, color.g, color.b, alpha)
}

fn fill(x: f32, y: f32, w: f32, h: f32, color: Color, radius: f32) -> RectFill {
    RectFill {
        x,
        y,
        w,
        h,
        color,
        radius,
        clip: None,
        quad: None,
        rotation: None,
    }
}

fn text_run(x: f32, baseline: f32, text: String, size: f32, color: Color) -> TextRun {
    TextRun {
        x,
        baseline,
        text,
        size_px: size,
        color,
        bold: false,
        italic: false,
        shadow: None,
        letter_spacing: 0.0,
        font_key: 0,
        clip: None,
        rotation: None,
    }
}

/// Insert `insert` at the character position `caret` of `text`, dropping
/// control characters, and advance the caret past the inserted text.
fn insert_text(text: &mut String, caret: &mut usize, insert: &str) -> bool {
    let insert: String = insert.chars().filter(|c| !c.is_control()).collect();

    if insert.is_empty() {
        return false;
    }

    let at = input::byte_index(text, *caret);
    text.insert_str(at, &insert);
    *caret += insert.chars().count();
    true
}

/// Remove the character before the caret, returning the new caret position.
fn remove_before(text: &mut String, caret: usize) -> Option<usize> {
    if caret == 0 {
        return None;
    }

    let start = input::byte_index(text, caret - 1);
    let end = input::byte_index(text, caret);
    text.replace_range(start..end, "");
    Some(caret - 1)
}

/// Remove the character after the caret, returning the new caret position.
fn remove_after(text: &mut String, caret: usize) -> Option<usize> {
    if caret >= text.chars().count() {
        return None;
    }

    let start = input::byte_index(text, caret);
    let end = input::byte_index(text, caret + 1);
    text.replace_range(start..end, "");
    Some(caret)
}

fn fill_rect(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: u32,
) {
    if width == 0 || height == 0 {
        return;
    }

    let x0 = x.floor().max(0.0) as i64;
    let y0 = y.floor().max(0.0) as i64;
    let x1 = (x + w).ceil().min(width as f32).max(0.0) as i64;
    let y1 = (y + h).ceil().min(height as f32).max(0.0) as i64;

    for row in y0..y1 {
        let start = row as usize * width as usize;

        for column in x0..x1 {
            if let Some(pixel) = pixels.get_mut(start + column as usize) {
                *pixel = color;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Navigation & history
// ---------------------------------------------------------------------------

impl Engine {
    /// Navigate to what the user typed: an internal page, URL or search query.
    pub fn navigate(&mut self, raw: &str) -> bool {
        let Some(url) = navigation::normalize_input(raw) else {
            return false;
        };

        self.go(&url, true)
    }

    /// Navigate to an absolute URL. `record` adds the URL to history.
    pub fn go(&mut self, url: &str, record: bool) -> bool {
        // The home-page form action: address-or-search.
        if let Some(query) = navigation::search_query(url) {
            return match navigation::normalize_input(&query) {
                Some(target) => self.go(&target, record),
                None => false,
            };
        }

        match url {
            navigation::NEW_TAB_URL => self.load_page(url, NEW_TAB, record),
            navigation::TESTS_URL => self.load_page(url, TESTS, record),
            "mandarin://history" => {
                let html = self.history_page();
                self.load_page(url, &html, record)
            }
            "mandarin://settings" => {
                self.toggle_settings();
                true
            }
            _ => {
                if url.starts_with("mandarin://") {
                    return self.show_error(url, "Внутренняя страница не найдена.", record);
                }

                let scheme = url
                    .split_once("://")
                    .map(|(scheme, _)| scheme.to_ascii_lowercase());

                match scheme.as_deref() {
                    Some("http" | "https" | "file") => {
                        self.fetch_remote(url.to_string(), None, record)
                    }
                    Some(other) => {
                        self.status =
                            Some(Status::Info(format!("Протокол {other}: не поддерживается")));
                        self.toolbar.mark_dirty();
                        true
                    }
                    None => {
                        self.status = Some(Status::Info(format!("Неверный адрес: {url}")));
                        self.toolbar.mark_dirty();
                        true
                    }
                }
            }
        }
    }

    /// The current tab's visited addresses, newest first.
    fn history_page(&self) -> String {
        let escape = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        let rows: String = self
            .history
            .iter()
            .rev()
            .filter(|u| !u.starts_with("mandarin://"))
            .map(|u| format!("<p><a href=\"{0}\">{0}</a></p>", escape(u)))
            .collect();
        let body = if rows.is_empty() {
            String::from("<p>Здесь появятся сайты, открытые в этой вкладке.</p>")
        } else {
            rows
        };

        format!(
            "<!DOCTYPE html><html><head><meta charset=\"UTF-8\"><title>История</title>\
             <style>html,body{{background-color:#0d0603;color:#fff3e8;font-family:sans-serif}}\
             body{{padding:32px}}a{{color:#ffb347}}</style></head>\
             <body><p><a href=\"mandarin://newtab\">На главную</a></p><h1>История</h1>{body}</body></html>"
        )
    }

    /// Parse `html` as the new page. History is updated when `record` is set.
    pub fn load_page(&mut self, url: &str, html: &str, record: bool) -> bool {
        self.blur_field();
        self.page = Page::from_html(url, html);
        self.js_events.clear();
        input::ensure_field_ids(&mut self.page.document);
        self.run_page_scripts();
        self.page_background = navigation::page_background(html);
        self.scroll.reset();
        self.invalidate();

        if record {
            self.record_history(url);
        }

        self.toolbar.editing = false;
        self.toolbar.selected = false;
        self.toolbar.text = navigation::pretty_url(&self.page.url);
        self.toolbar.caret = self.toolbar.text.chars().count();
        self.toolbar.mark_dirty();
        self.status = None;

        println!("[Argus] Loaded {}", self.page.url);

        true
    }

    /// Execute inline JavaScript through Argus's DOM/JS bridge. Mutations are
    /// applied in place before layout and hit-testing run.
    fn run_page_scripts(&mut self) {
        let console = argus_domscript::apply_scripts_session(
            &mut self.page.document,
            &self.js_events,
            &mut self.js_storage,
        );

        if let Some(console) = console {
            for line in console.lines() {
                println!("[JavaScript] {line}");
            }
        }

        self.invalidate();
    }

    /// Replay a click through Argus's deterministic JS event bridge.
    fn dispatch_script_click(&mut self, id: &str) -> bool {
        if !self.page.html.contains("<script") {
            return false;
        }

        self.js_events.push(argus_domscript::Interaction {
            kind: "id".to_string(),
            val: id.to_string(),
            event: "click".to_string(),
        });
        self.page.document = argus_html::parse(&self.page.html);
        input::ensure_field_ids(&mut self.page.document);
        self.run_page_scripts();
        true
    }

    fn record_history(&mut self, url: &str) {
        if self.history.get(self.history_index).map(String::as_str) == Some(url) {
            return;
        }

        self.history.truncate(self.history_index + 1);
        self.history.push(url.to_string());
        self.history_index = self.history.len() - 1;
    }

    /// Show the built-in error page for `url`.
    fn show_error(&mut self, url: &str, message: &str, record: bool) -> bool {
        let html = navigation::error_page(url, message);

        self.load_page(url, &html, record);
        self.status = Some(Status::Error(message.to_string()));
        self.toolbar.mark_dirty();

        true
    }

    /// Start a background fetch (GET, or POST with an urlencoded body).
    fn fetch_remote(&mut self, url: String, post: Option<String>, record: bool) -> bool {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;

        self.pending = Some(PendingNav {
            url: url.clone(),
            record,
        });
        self.status = Some(Status::Loading);
        self.toolbar.mark_dirty();

        println!(
            "[Net] {} {url}",
            if post.is_some() { "POST" } else { "GET" }
        );

        match self.proxy.clone() {
            Some(proxy) => {
                let spawned = std::thread::Builder::new()
                    .name(String::from("mandarin-net"))
                    .spawn(move || {
                        let result = navigation::fetch(&url, post.as_deref());
                        let _ = proxy.send_event(AppEvent::Navigation { generation, result });
                    });

                if let Err(error) = spawned {
                    self.finish_navigation(
                        generation,
                        Err(NavError::Transport(format!(
                            "Не удалось запустить загрузку: {error}"
                        ))),
                    );
                }
            }
            None => {
                let result = navigation::fetch(&url, post.as_deref());
                self.finish_navigation(generation, result);
            }
        }

        true
    }

    /// Apply a fetch result delivered by the network thread. Stale results
    /// (from superseded navigations) are ignored.
    pub fn handle_event(&mut self, generation: u64, result: Result<PageData, NavError>) -> bool {
        self.finish_navigation(generation, result)
    }

    fn finish_navigation(&mut self, generation: u64, result: Result<PageData, NavError>) -> bool {
        if generation != self.generation {
            return false;
        }

        let Some(pending) = self.pending.take() else {
            return false;
        };

        match result {
            Ok(page) => {
                self.load_page(&page.url, &page.html, pending.record);
            }
            Err(error) => {
                let message = error.message();
                println!("[Net] Failed: {message}");
                self.show_error(&pending.url, &message, pending.record);
            }
        }

        true
    }

    pub fn can_back(&self) -> bool {
        self.history_index > 0
    }

    pub fn can_forward(&self) -> bool {
        self.history_index + 1 < self.history.len()
    }

    pub fn back(&mut self) -> bool {
        if !self.can_back() {
            return false;
        }

        self.history_index -= 1;
        let url = self.history[self.history_index].clone();

        self.go(&url, false)
    }

    pub fn forward(&mut self) -> bool {
        if !self.can_forward() {
            return false;
        }

        self.history_index += 1;
        let url = self.history[self.history_index].clone();

        self.go(&url, false)
    }

    pub fn home(&mut self) -> bool {
        self.go(navigation::HOME_URL, true)
    }

    pub fn reload(&mut self) -> bool {
        let url = self.page.url.clone();

        self.go(&url, false)
    }

    pub fn open_tests(&mut self) -> bool {
        self.go(navigation::TESTS_URL, true)
    }

    pub fn open_new_tab(&mut self) -> bool {
        self.new_tab()
    }

    /// The URL shown in the address bar (the destination while loading).
    fn display_url(&self) -> String {
        let url = match (&self.status, &self.pending) {
            (Some(Status::Loading), Some(pending)) => pending.url.clone(),
            _ => self.page.url.clone(),
        };

        navigation::pretty_url(&url)
    }
}

// ---------------------------------------------------------------------------
// Mouse
// ---------------------------------------------------------------------------

impl Engine {
    /// What the cursor at window coordinates `(x, y)` is over.
    pub fn cursor(&self, x: f32, y: f32) -> Hover {
        if y < 0.0 {
            return Hover::None;
        }

        if (y as usize) < TAB_BAR_HEIGHT {
            return match tabs::hit(x, y, self.tabs.len(), self.toolbar.width) {
                Some(_) => Hover::Link,
                None => Hover::None,
            };
        }

        if (y as usize) < TOOLBAR_HEIGHT {
            return match toolbar::hit(&toolbar::rects(self.toolbar.width), x, y) {
                Some(Hit::Address) => Hover::Text,
                Some(_) => Hover::Link,
                None => Hover::None,
            };
        }

        let Some(layout) = self.layout_cache.get() else {
            return Hover::None;
        };

        let page_y = y - TOOLBAR_HEIGHT as f32 + self.scroll.y;

        if layout
            .links
            .iter()
            .rev()
            .any(|link| link.contains(x, page_y))
        {
            return Hover::Link;
        }

        if let Some(id) = layout.element_at(x, page_y) {
            if self.editable_id(id) {
                return Hover::Text;
            }

            if self.linked_id(id) {
                return Hover::Link;
            }
        }

        Hover::None
    }

    fn editable_id(&self, id: &str) -> bool {
        input::find_by_id(&self.page.document, id)
            .is_some_and(|node| input::is_editable_node(&self.page.document, node))
    }

    fn linked_id(&self, id: &str) -> bool {
        input::find_by_id(&self.page.document, id)
            .is_some_and(|node| input::enclosing_href(&self.page.document, node).is_some())
    }

    /// Track toolbar hover state; returns whether it changed (needs a redraw).
    pub fn hover_moved(&mut self, x: f32, y: f32) -> bool {
        let hover = if (y as usize) < TOOLBAR_HEIGHT {
            toolbar::hit(&toolbar::rects(self.toolbar.width), x, y)
        } else {
            None
        };

        if hover != self.toolbar.hover {
            self.toolbar.hover = hover;
            self.toolbar.mark_dirty();
            return true;
        }

        false
    }

    /// A left click at window coordinates.
    pub fn mouse_click(&mut self, x: f32, y: f32) -> bool {
        if std::env::var_os("MANDARIN_DEBUG_INPUT").is_some() {
            eprintln!(
                "[Input] click ({x:.0}, {y:.0}) focus={:?}",
                self.focus.as_ref().map(|f| f.field.id.clone())
            );
        }

        if y < 0.0 {
            return false;
        }

        if (y as usize) < TOOLBAR_HEIGHT {
            return self.toolbar_click(x, y);
        }

        self.page_click(x, y - TOOLBAR_HEIGHT as f32)
    }

    /// A middle click: closes the tab under the cursor.
    pub fn middle_click(&mut self, x: f32, y: f32) -> bool {
        match tabs::hit(x, y, self.tabs.len(), self.toolbar.width) {
            Some(TabHit::Switch(index) | TabHit::Close(index)) => self.close_tab(index),
            _ => false,
        }
    }

    fn tab_strip_click(&mut self, x: f32, y: f32) -> bool {
        match tabs::hit(x, y, self.tabs.len(), self.toolbar.width) {
            Some(TabHit::Switch(index)) => self.switch_tab(index),
            Some(TabHit::Close(index)) => self.close_tab(index),
            Some(TabHit::New) => self.new_tab(),
            None if self.toolbar.editing => self.blur_toolbar(),
            None => false,
        }
    }

    pub fn toolbar_click(&mut self, x: f32, y: f32) -> bool {
        if (y as usize) < TAB_BAR_HEIGHT {
            return self.tab_strip_click(x, y);
        }

        match toolbar::hit(&toolbar::rects(self.toolbar.width), x, y) {
            Some(Hit::Back) if self.can_back() => self.back(),
            Some(Hit::Forward) if self.can_forward() => self.forward(),
            Some(Hit::Reload) if self.pending.is_some() => self.stop_loading(),
            Some(Hit::Reload) => self.reload(),
            Some(Hit::Home) => self.home(),
            Some(Hit::Address) => self.focus_toolbar(),
            Some(_) => false,
            None if self.toolbar.editing => self.blur_toolbar(),
            None => false,
        }
    }

    /// A click on the page at viewport coordinates (toolbar offset removed).
    pub fn page_click(&mut self, x: f32, y: f32) -> bool {
        enum Action {
            Post(String, String),
            Link(String, Option<String>),
            Element(String),
            Clear,
        }

        let mut changed = self.blur_toolbar();

        let action = {
            let Some(layout) = self.layout_cache.get() else {
                return changed;
            };

            let page_y = y + self.scroll.y;

            if let Some(submit) = layout.submits.iter().rev().find(|s| s.contains(x, page_y)) {
                Action::Post(submit.action.clone(), submit.body.clone())
            } else if let Some(link) = layout.links.iter().rev().find(|l| l.contains(x, page_y)) {
                Action::Link(
                    link.href.clone(),
                    layout.element_at(x, page_y).map(str::to_string),
                )
            } else if let Some(id) = layout.element_at(x, page_y) {
                Action::Element(id.to_string())
            } else {
                Action::Clear
            }
        };

        let acted = match action {
            Action::Post(action, body) => {
                let url = navigation::resolve_href(&self.page.url, &action);
                self.submit_post(&url, body, true)
            }
            Action::Link(href, id) => {
                if let Some(id) = id {
                    self.dispatch_script_click(&id);
                }
                self.click_href(&href)
            }
            Action::Element(id) => {
                let script_changed = self.dispatch_script_click(&id);
                script_changed | self.click_element(&id)
            }
            Action::Clear => self.blur_field(),
        };

        changed |= acted;
        changed
    }

    fn click_href(&mut self, href: &str) -> bool {
        // Same-page anchors scroll to the target instead of navigating.
        if let Some(fragment) = href.strip_prefix('#') {
            return self.scroll_to_fragment(fragment);
        }

        // `<label for>`: focus the text field (or toggle the control).
        if let Some(target) = href.strip_prefix(argus_layout::LABEL_PREFIX) {
            let target = target.to_string();
            return self.activate_target(&target);
        }

        // `<summary>` inside `<details>`: flip the open state.
        if let Some(rest) = href.strip_prefix(argus_layout::DETAILS_TOGGLE_PREFIX) {
            if let Ok(index) = rest.parse::<usize>() {
                if input::toggle_details(&mut self.page.document, index) {
                    self.invalidate();
                    return true;
                }
            }
            return false;
        }

        let url = navigation::resolve_href(&self.page.url, href);

        if let Some(fragment) = url.strip_prefix('#') {
            return self.scroll_to_fragment(fragment);
        }

        if let Some(scheme) = explicit_scheme(&url) {
            if !matches!(scheme.as_str(), "http" | "https" | "file" | "mandarin") {
                self.status = Some(Status::Info(format!("Ссылка {scheme}: не поддерживается")));
                self.toolbar.mark_dirty();
                return true;
            }
        }

        self.go(&url, true)
    }

    fn activate_target(&mut self, id: &str) -> bool {
        let Some(node) = input::find_by_id(&self.page.document, id) else {
            return false;
        };

        if input::is_editable_node(&self.page.document, node) {
            return self.focus_field(node);
        }

        if input::toggle_control(&mut self.page.document, node) {
            self.invalidate();
            return true;
        }

        false
    }

    fn click_element(&mut self, id: &str) -> bool {
        let Some(node) = input::find_by_id(&self.page.document, id) else {
            return self.blur_field();
        };

        // Block-level links (tiles, cards) carry ids; activate their `<a>`.
        if let Some(href) = input::enclosing_href(&self.page.document, node) {
            return self.click_href(&href);
        }

        let toggles = {
            let Some(e) = self.page.document.node(node).as_element() else {
                return self.blur_field();
            };

            e.name.is_html("select")
                || (e.name.is_html("input")
                    && matches!(e.attr("type").unwrap_or("text"), "checkbox" | "radio"))
        };

        if input::is_editable_node(&self.page.document, node) {
            self.focus_field(node)
        } else if toggles {
            if input::toggle_control(&mut self.page.document, node) {
                self.invalidate();
                true
            } else {
                false
            }
        } else {
            self.blur_field()
        }
    }

    fn scroll_to_fragment(&mut self, fragment: &str) -> bool {
        if fragment.is_empty() {
            return self.scroll_to(0.0);
        }

        let target = {
            let Some(layout) = self.layout_cache.get() else {
                return false;
            };

            layout
                .bounds
                .iter()
                .find(|bound| bound.id == fragment)
                .map(|bound| bound.y)
        };

        match target {
            Some(y) => self.scroll_to(y),
            None => false,
        }
    }
}

/// The explicit scheme of an absolute URL (`mailto:x`, `https://...`), if any.
fn explicit_scheme(url: &str) -> Option<String> {
    let colon = url.find(':')?;

    if url[..colon].contains('/') {
        return None;
    }

    let scheme = &url[..colon];

    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }

    Some(scheme.to_ascii_lowercase())
}

// ---------------------------------------------------------------------------
// Focus
// ---------------------------------------------------------------------------

impl Engine {
    /// Give keyboard focus to a page text field.
    pub fn focus_field(&mut self, node: NodeId) -> bool {
        if self
            .focus
            .as_ref()
            .is_some_and(|focus| focus.field.node == node)
        {
            return false;
        }

        let mut changed = self.blur_field();

        let Some(field) = input::focus(&mut self.page.document, node) else {
            return changed;
        };

        let value = input::current_value(&self.page.document, node);
        self.focus = Some(Focus {
            field,
            caret: value.chars().count(),
        });
        self.invalidate();
        changed = true;

        changed
    }

    /// Drop focus from the page field, if any.
    pub fn blur_field(&mut self) -> bool {
        let Some(focus) = self.focus.take() else {
            return false;
        };

        input::blur(&mut self.page.document, &focus.field);
        self.invalidate();

        true
    }

    pub(super) fn focus_toolbar(&mut self) -> bool {
        if self.toolbar.editing && self.toolbar.selected {
            return false;
        }

        self.blur_field();
        self.toolbar.editing = true;
        self.toolbar.text = self.display_url();
        self.toolbar.caret = self.toolbar.text.chars().count();
        self.toolbar.selected = true;
        self.toolbar.mark_dirty();

        true
    }

    fn blur_toolbar(&mut self) -> bool {
        if !self.toolbar.editing {
            return false;
        }

        self.toolbar.editing = false;
        self.toolbar.selected = false;
        self.toolbar.text = navigation::pretty_url(&self.page.url);
        self.toolbar.caret = self.toolbar.text.chars().count();
        self.toolbar.mark_dirty();

        true
    }

    fn select_address_all(&mut self) -> bool {
        if self.toolbar.selected || self.toolbar.text.is_empty() {
            return false;
        }

        self.toolbar.selected = true;
        self.toolbar.mark_dirty();

        true
    }
}

// ---------------------------------------------------------------------------
// Keyboard
// ---------------------------------------------------------------------------

impl Engine {
    /// Handle a pressed key. Returns whether the frame needs a redraw.
    pub fn key(&mut self, key: &Key, ctrl: bool, alt: bool, shift: bool, repeat: bool) -> bool {
        if ctrl && !alt && !shift && matches!(key, Key::Character(c) if c.as_str() == ",") {
            if !repeat {
                self.toggle_settings();

                println!(
                    "[Chrome] Settings: {}",
                    if self.settings_open() {
                        "Opened"
                    } else {
                        "Closed"
                    }
                );
            }

            return true;
        }

        if self.settings_open() {
            if matches!(key, Key::Named(winit::keyboard::NamedKey::Escape)) {
                self.close_settings();

                println!("[Chrome] Settings: Closed");

                return true;
            }
        }
        if ctrl {
            match key {
                Key::Named(NamedKey::Tab) if shift => return self.prev_tab(),
                Key::Named(NamedKey::Tab) => return self.next_tab(),
                Key::Named(NamedKey::PageDown) => return self.next_tab(),
                Key::Named(NamedKey::PageUp) => return self.prev_tab(),
                _ => {}
            }
        }

        if ctrl {
            if let Key::Character(chars) = key {
                return match chars.to_ascii_lowercase().as_str() {
                    "l" => self.focus_toolbar(),
                    "v" => {
                        let pasted = arboard::Clipboard::new()
                            .and_then(|mut clipboard| clipboard.get_text());

                        match pasted {
                            Ok(text) => {
                                let line: String =
                                    text.chars().filter(|c| !c.is_control()).collect();
                                !line.is_empty() && self.type_str(&line)
                            }
                            Err(_) => false,
                        }
                    }
                    "r" if !repeat => self.reload(),
                    "t" if !repeat => self.new_tab(),
                    "w" if !repeat => self.close_active_tab(),
                    "a" if self.toolbar.editing => self.select_address_all(),
                    _ => false,
                };
            }
        }

        if alt {
            return match key {
                Key::Named(NamedKey::ArrowLeft) => self.back(),
                Key::Named(NamedKey::ArrowRight) => self.forward(),
                _ => false,
            };
        }

        let editing = self.toolbar.editing;
        let in_field = self.focus.is_some();
        let page_step = (self.scroll.viewport_height * 0.9).max(1.0);

        match key {
            Key::Named(NamedKey::Enter) => self.enter(),

            Key::Named(NamedKey::Escape) => self.escape(),

            Key::Named(NamedKey::Backspace) => self.backspace(),

            Key::Named(NamedKey::Delete) => self.delete_forward(),

            Key::Named(NamedKey::Tab) => self.tab(),

            Key::Named(NamedKey::ArrowLeft) if editing || in_field => self.move_caret(Caret::Left),

            Key::Named(NamedKey::ArrowRight) if editing || in_field => {
                self.move_caret(Caret::Right)
            }

            Key::Named(NamedKey::Home) if editing || in_field => self.move_caret(Caret::Home),

            Key::Named(NamedKey::End) if editing || in_field => self.move_caret(Caret::End),

            Key::Character(chars) => self.type_str(chars.as_str()),

            Key::Named(NamedKey::ArrowDown) => self.scroll_by(48.0),

            Key::Named(NamedKey::ArrowUp) => self.scroll_by(-48.0),

            Key::Named(NamedKey::PageDown) => self.scroll_by(page_step),

            Key::Named(NamedKey::PageUp) => self.scroll_by(-page_step),

            Key::Named(NamedKey::Space) if editing || in_field => self.type_str(" "),

            Key::Named(NamedKey::Space) => self.scroll_by(page_step),

            Key::Named(NamedKey::Home) => self.scroll_to(0.0),

            Key::Named(NamedKey::End) => {
                let bottom = self.scroll.max_scroll();

                self.scroll_to(bottom)
            }

            Key::Named(NamedKey::F5) if !repeat => self.reload(),

            Key::Named(NamedKey::F6) if !repeat => self.open_tests(),

            Key::Named(NamedKey::F7) if !repeat => self.open_new_tab(),

            _ => false,
        }
    }

    /// Type committed text (keyboard input or IME composition).
    pub fn type_str(&mut self, text: &str) -> bool {
        if std::env::var_os("MANDARIN_DEBUG_INPUT").is_some() {
            eprintln!(
                "[Input] type {text:?} toolbar={} focus={:?}",
                self.toolbar.editing,
                self.focus.as_ref().map(|f| f.field.id.clone())
            );
        }

        if self.toolbar.editing {
            return self.toolbar_type(text);
        }

        if text.chars().any(char::is_control) {
            return false;
        }

        self.insert_into_field(text)
    }

    /// Insert text at the caret of the focused page field.
    fn insert_into_field(&mut self, insert: &str) -> bool {
        let Some(focus) = self.focus.as_ref() else {
            return false;
        };

        let node = focus.field.node;
        let mut caret = focus.caret;
        let mut value = input::current_value(&self.page.document, node);

        if !insert_text(&mut value, &mut caret, insert) {
            return false;
        }

        let maxlength = self
            .page
            .document
            .node(node)
            .as_element()
            .and_then(|e| e.attr("maxlength"))
            .and_then(|max| max.trim().parse::<usize>().ok());

        if let Some(max) = maxlength {
            if value.chars().count() > max {
                let cut = input::byte_index(&value, max);
                value.truncate(cut);
                caret = caret.min(max);
            }
        }

        input::set_value(&mut self.page.document, node, &value);

        if let Some(focus) = self.focus.as_mut() {
            focus.caret = caret;
        }

        self.invalidate();

        true
    }

    pub fn backspace(&mut self) -> bool {
        if self.toolbar.editing {
            return self.toolbar_backspace();
        }

        let Some(focus) = self.focus.as_ref() else {
            return false;
        };

        let node = focus.field.node;
        let mut value = input::current_value(&self.page.document, node);
        let Some(caret) = remove_before(&mut value, focus.caret) else {
            return false;
        };

        input::set_value(&mut self.page.document, node, &value);

        if let Some(focus) = self.focus.as_mut() {
            focus.caret = caret;
        }

        self.invalidate();

        true
    }

    pub fn delete_forward(&mut self) -> bool {
        if self.toolbar.editing {
            if self.toolbar.selected {
                return self.toolbar_backspace();
            }

            let caret = self.toolbar.caret;

            if remove_after(&mut self.toolbar.text, caret).is_some() {
                self.toolbar.mark_dirty();
                return true;
            }

            return false;
        }

        let Some(focus) = self.focus.as_ref() else {
            return false;
        };

        let node = focus.field.node;
        let mut value = input::current_value(&self.page.document, node);

        if remove_after(&mut value, focus.caret).is_none() {
            return false;
        }

        input::set_value(&mut self.page.document, node, &value);
        self.invalidate();

        true
    }

    fn move_caret(&mut self, movement: Caret) -> bool {
        if self.toolbar.editing {
            return self.toolbar_move_caret(movement);
        }

        let Some(focus) = self.focus.as_ref() else {
            return false;
        };

        let length = input::current_value(&self.page.document, focus.field.node)
            .chars()
            .count();

        let caret = match movement {
            Caret::Left => focus.caret.saturating_sub(1),
            Caret::Right => (focus.caret + 1).min(length),
            Caret::Home => 0,
            Caret::End => length,
        };

        if caret == focus.caret {
            return false;
        }

        if let Some(focus) = self.focus.as_mut() {
            focus.caret = caret;
        }

        self.invalidate();

        true
    }

    /// Enter: submit the address bar, submit the focused field's form, or
    /// insert a newline in a `<textarea>`.
    pub fn enter(&mut self) -> bool {
        if std::env::var_os("MANDARIN_DEBUG_INPUT").is_some() {
            eprintln!(
                "[Input] enter toolbar={} focus={:?}",
                self.toolbar.editing,
                self.focus.as_ref().map(|f| f.field.id.clone())
            );
        }

        if self.toolbar.editing {
            let input = self.toolbar.text.clone();
            self.blur_toolbar();

            return self.navigate(&input);
        }

        let Some(focus) = self.focus.as_ref() else {
            return false;
        };

        let node = focus.field.node;

        if self
            .page
            .document
            .node(node)
            .as_element()
            .is_some_and(input::is_textarea)
        {
            return self.insert_into_field("\n");
        }

        if let Some(url) = argus_layout::form_get_url_for_field(&self.page.document, node) {
            let url = navigation::resolve_href(&self.page.url, &url);

            return self.go(&url, true);
        }

        if let Some((action, body)) =
            argus_layout::form_post_data_for_field(&self.page.document, node)
        {
            let url = navigation::resolve_href(&self.page.url, &action);

            return self.submit_post(&url, body, true);
        }

        false
    }

    fn submit_post(&mut self, url: &str, body: String, record: bool) -> bool {
        if url.starts_with(navigation::SEARCH_ACTION) {
            let query = body
                .split('&')
                .find_map(|pair| pair.strip_prefix("q="))
                .map(navigation::form_decode)
                .unwrap_or_default();
            return self.navigate(&query);
        }
        match explicit_scheme(url).as_deref() {
            Some("http" | "https") => self.fetch_remote(url.to_string(), Some(body), record),
            Some(other) => {
                self.status = Some(Status::Info(format!("POST для {other}: не поддерживается")));
                self.toolbar.mark_dirty();
                true
            }
            None => self.show_error(url, "Некорректный адрес формы.", record),
        }
    }

    /// Escape: leave the address bar (discarding the edit) or unfocus a field.
    pub fn escape(&mut self) -> bool {
        if self.toolbar.editing {
            return self.blur_toolbar();
        }

        if self.pending.is_some() {
            return self.stop_loading();
        }

        self.blur_field()
    }

    /// Tab: move to the next editable field on the page (or into the address bar).
    pub fn tab(&mut self) -> bool {
        let fields: Vec<String> = {
            let Some(layout) = self.layout_cache.get() else {
                return false;
            };

            layout
                .bounds
                .iter()
                .filter(|bound| self.editable_id(&bound.id))
                .map(|bound| bound.id.clone())
                .collect()
        };

        if fields.is_empty() {
            return if self.toolbar.editing {
                self.blur_toolbar()
            } else {
                self.focus_toolbar()
            };
        }

        let next = match self
            .focus
            .as_ref()
            .and_then(|focus| fields.iter().position(|id| *id == focus.field.id))
        {
            Some(index) => fields[(index + 1) % fields.len()].clone(),
            None => fields[0].clone(),
        };

        self.focus_id(&next)
    }

    fn focus_id(&mut self, id: &str) -> bool {
        let Some(node) = input::find_by_id(&self.page.document, id) else {
            return false;
        };

        self.focus_field(node)
    }

    fn toolbar_type(&mut self, text: &str) -> bool {
        if self.toolbar.selected {
            self.toolbar.text.clear();
            self.toolbar.caret = 0;
            self.toolbar.selected = false;
        }

        if !insert_text(&mut self.toolbar.text, &mut self.toolbar.caret, text) {
            return false;
        }

        self.toolbar.mark_dirty();

        true
    }

    fn toolbar_backspace(&mut self) -> bool {
        if self.toolbar.selected {
            self.toolbar.text.clear();
            self.toolbar.caret = 0;
            self.toolbar.selected = false;
            self.toolbar.mark_dirty();
            return true;
        }

        let Some(caret) = remove_before(&mut self.toolbar.text, self.toolbar.caret) else {
            return false;
        };

        self.toolbar.caret = caret;
        self.toolbar.mark_dirty();

        true
    }

    fn toolbar_move_caret(&mut self, movement: Caret) -> bool {
        let length = self.toolbar.text.chars().count();
        let was_selected = self.toolbar.selected;
        self.toolbar.selected = false;

        let caret = match movement {
            Caret::Left => self.toolbar.caret.saturating_sub(1),
            Caret::Right => (self.toolbar.caret + 1).min(length),
            Caret::Home => 0,
            Caret::End => length,
        };

        if !was_selected && caret == self.toolbar.caret {
            return false;
        }

        self.toolbar.caret = caret;
        self.toolbar.mark_dirty();

        true
    }
}

// ---------------------------------------------------------------------------
// Painting
// ---------------------------------------------------------------------------

impl Engine {
    /// Copy the painted toolbar into the top rows of `buffer`.
    pub fn render_toolbar(&mut self, buffer: &mut [u32], width: usize, height: usize) {
        if width == 0 || height == 0 {
            return;
        }

        let rows = height.min(TOOLBAR_HEIGHT);
        let size = (width as u32, rows as u32);

        let cached = !self.toolbar.dirty
            && matches!(&self.toolbar.cache, Some((w, h, _)) if (*w, *h) == size);

        if !cached {
            let display = self.toolbar_display(width as f32, rows as f32);
            let pixels = self.graphics.render(&display, size.0, size.1, TOOLBAR);

            self.toolbar.cache = Some((size.0, size.1, pixels));
            self.toolbar.dirty = false;
        }

        let Some((_, _, pixels)) = &self.toolbar.cache else {
            return;
        };

        for y in 0..rows {
            let start = y * width;

            if let (Some(destination), Some(source)) = (
                buffer.get_mut(start..start + width),
                pixels.get(start..start + width),
            ) {
                destination.copy_from_slice(source);
            }
        }
    }

    fn toolbar_display(&self, width: f32, height: f32) -> DisplayList {
        let mut list = DisplayList {
            rects: Vec::with_capacity(16),
            runs: Vec::with_capacity(8),
        };

        let rects = toolbar::rects(width);

        list.rects
            .push(fill(0.0, 0.0, width, height, color(TOOLBAR), 0.0));
        list.rects
            .push(fill(0.0, height - 1.0, width, 1.0, color(BORDER), 0.0));

        self.paint_tab_strip(&mut list, width);

        // Navigation buttons.
        let back_enabled = self.can_back();
        let forward_enabled = self.can_forward();

        let buttons = [
            (rects.back, Hit::Back, back_enabled, self.icon(&['←', '<'])),
            (
                rects.forward,
                Hit::Forward,
                forward_enabled,
                self.icon(&['→', '>']),
            ),
            (
                rects.reload,
                Hit::Reload,
                true,
                if self.pending.is_some() {
                    self.icon(&['✕', '×', 'X'])
                } else {
                    self.icon(&['↻', '⟳', 'R'])
                },
            ),
            (rects.home, Hit::Home, true, self.icon(&['⌂', 'H'])),
        ];

        for (rect, kind, enabled, glyph) in buttons {
            let hovered = enabled && self.toolbar.hover == Some(kind);

            list.rects.push(fill(
                rect[0],
                rect[1],
                rect[2],
                rect[3],
                color(if hovered {
                    TOOLBAR_BUTTON_HOVER
                } else {
                    TOOLBAR_BUTTON
                }),
                8.0,
            ));

            let icon_color = if enabled {
                color(TEXT)
            } else {
                color(TEXT_DIM)
            };

            self.push_icon(&mut list, rect, glyph, icon_color);
        }

        // Address bar.
        let address = rects.address;
        let size = 14.0;
        let padding = 14.0;
        let baseline = address[1] + address[3] / 2.0 + size * 0.35;
        let start_x = address[0] + padding;
        let status = self.status_label();
        let status_width = status.as_ref().map_or(0.0, |(text, _)| {
            self.text_engine.measure(text, 12.5, 0, false, false) + 16.0
        });
        let text_max = (address[2] - padding * 2.0 - status_width).max(0.0);

        if self.toolbar.editing && address[2] > 4.0 {
            list.rects.push(fill(
                address[0] - 2.0,
                address[1] - 2.0,
                address[2] + 4.0,
                address[3] + 4.0,
                color(ACCENT),
                address[3] / 2.0 + 2.0,
            ));
        }

        list.rects.push(fill(
            address[0],
            address[1],
            address[2],
            address[3],
            color(ADDRESS_BAR),
            address[3] / 2.0,
        ));

        if self.toolbar.editing {
            let text = self.toolbar.text.clone();
            let (display, display_width) = self.fit_text(&text, size, text_max);
            let caret_chars = self.toolbar.caret.min(text.chars().count());
            let before = &text[..input::byte_index(&text, caret_chars)];
            let caret_x = self
                .text_engine
                .measure(before, size, 0, false, false)
                .min(display_width);

            if self.toolbar.selected && !text.is_empty() {
                list.rects.push(fill(
                    start_x,
                    baseline - size * 0.95,
                    display_width,
                    size * 1.25,
                    color_alpha(ACCENT, 70),
                    4.0,
                ));
            }

            list.runs
                .push(text_run(start_x, baseline, display, size, color(TEXT)));
            list.rects.push(fill(
                start_x + caret_x,
                address[1] + 8.0,
                2.0,
                address[3] - 16.0,
                color(ACCENT),
                1.0,
            ));
        } else {
            let url = self.display_url();

            if url.is_empty() {
                list.runs.push(text_run(
                    start_x,
                    baseline,
                    String::from("Введите адрес или поисковый запрос"),
                    size,
                    color(TEXT_MUTED),
                ));
            } else {
                let (display, _) = self.fit_text(&url, size, text_max);
                list.runs
                    .push(text_run(start_x, baseline, display, size, color(TEXT)));
            }
        }

        // Status (loading / messages) at the right edge.
        if let Some((text, status_color)) = status {
            let status_width = self.text_engine.measure(&text, 12.5, 0, false, false);
            let x = address[0] + address[2] - padding - status_width;

            list.runs.push(text_run(
                x,
                address[1] + address[3] / 2.0 + 12.5 * 0.35,
                text,
                12.5,
                status_color,
            ));
        }

        if self.status == Some(Status::Loading) && address[2] > 64.0 {
            list.rects.push(fill(
                address[0] + 16.0,
                address[1] + address[3] - 4.0,
                address[2] - 32.0,
                2.0,
                color_alpha(ACCENT, 170),
                1.0,
            ));
        }

        list
    }

    fn paint_tab_strip(&self, list: &mut DisplayList, width: f32) {
        let count = self.tabs.len();

        list.rects.push(fill(
            0.0,
            0.0,
            width,
            TAB_BAR_HEIGHT as f32,
            color(BACKGROUND),
            0.0,
        ));

        for index in 0..count {
            let rect = tabs::tab_rect(index, count, width);
            let active = index == self.active_tab;
            let fill_color = if active { TOOLBAR } else { TOOLBAR_BUTTON };

            list.rects.push(fill(
                rect[0],
                rect[1],
                rect[2],
                rect[3],
                color(fill_color),
                8.0,
            ));

            if active {
                // Square off the bottom so the tab joins the toolbar.
                list.rects.push(fill(
                    rect[0],
                    rect[1] + rect[3] / 2.0,
                    rect[2],
                    rect[3] / 2.0,
                    color(fill_color),
                    0.0,
                ));
            }

            let closable = tabs::has_close_button(rect, count);
            let reserved = if closable {
                tabs::CLOSE_SIZE + 10.0
            } else {
                0.0
            };
            let size = 12.5;
            let (label, _) = self.fit_text(&self.tab_label(index), size, rect[2] - 24.0 - reserved);

            list.runs.push(text_run(
                rect[0] + 12.0,
                rect[1] + rect[3] / 2.0 + size * 0.35,
                label,
                size,
                color(if active { TEXT } else { TEXT_MUTED }),
            ));

            if closable {
                let glyph = self.icon(&['×', 'x']);

                self.push_icon(list, tabs::close_rect(rect), glyph, color(TEXT_MUTED));
            }
        }

        let button = tabs::new_button_rect(count, width);

        list.rects.push(fill(
            button[0],
            button[1],
            button[2],
            button[3],
            color(TOOLBAR_BUTTON),
            6.0,
        ));

        let glyph = self.icon(&['+']);

        self.push_icon(list, button, glyph, color(TEXT));
    }

    fn status_label(&self) -> Option<(String, Color)> {
        match &self.status {
            Some(Status::Loading) => Some((String::from("Загрузка…"), color(ACCENT))),
            Some(Status::Info(message)) => Some((message.clone(), color(TEXT_MUTED))),
            Some(Status::Error(_)) => Some((String::from("Ошибка"), color(ERROR))),
            None => None,
        }
    }

    /// The first candidate glyph the primary face actually has.
    fn icon(&self, candidates: &[char]) -> char {
        candidates
            .iter()
            .copied()
            .find(|&c| self.graphics.has_glyph(c))
            .unwrap_or('?')
    }

    fn push_icon(&self, list: &mut DisplayList, rect: [f32; 4], glyph: char, color: Color) {
        let size = 17.0;
        let text = glyph.to_string();
        let width = self.text_engine.measure(&text, size, 0, false, false);

        list.runs.push(text_run(
            rect[0] + (rect[2] - width) / 2.0,
            rect[1] + rect[3] / 2.0 + size * 0.35,
            text,
            size,
            color,
        ));
    }

    /// Shorten `text` with a leading ellipsis until it fits into `max` pixels.
    fn fit_text(&self, text: &str, size: f32, max: f32) -> (String, f32) {
        let width = self.text_engine.measure(text, size, 0, false, false);

        if width <= max || text.is_empty() {
            return (text.to_string(), width);
        }

        let chars: Vec<char> = text.chars().collect();

        for skip in 1..=chars.len() {
            let candidate: String = std::iter::once('…')
                .chain(chars[skip..].iter().copied())
                .collect();
            let candidate_width = self.text_engine.measure(&candidate, size, 0, false, false);

            if candidate_width <= max {
                return (candidate, candidate_width);
            }
        }

        let ellipsis = String::from("…");
        let width = self.text_engine.measure(&ellipsis, size, 0, false, false);

        (ellipsis, width)
    }

    /// Position of the text caret in the focused page field, in page pixels.
    fn caret_geometry(&self) -> Option<(f32, f32, f32, f32)> {
        let focus = self.focus.as_ref()?;
        let layout = self.layout_cache.get()?;
        let bound = layout
            .bounds
            .iter()
            .find(|bound| bound.id == focus.field.id)?;

        let computed = |name: &str| {
            bound
                .computed
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
        };

        let size = computed("font-size")
            .and_then(|value| value.strip_suffix("px"))
            .and_then(|value| value.trim().parse::<f32>().ok())
            .unwrap_or(16.0)
            .clamp(8.0, 96.0);
        let bold = computed("font-weight").is_some_and(|weight| {
            weight == "bold" || weight.parse::<u32>().is_ok_and(|n| n >= 600)
        });
        let italic = computed("font-style") == Some("italic");
        let align = computed("text-align").unwrap_or("left");

        let document = &self.page.document;
        let element = document.node(focus.field.node).as_element()?;
        let mut text = input::current_value(document, focus.field.node);

        if element.attr("type") == Some("password") {
            text = "\u{2022}".repeat(text.chars().count());
        }

        let caret = focus.caret.min(text.chars().count());

        // Text before the caret on its line (the field may be a `<textarea>`).
        let before_caret = &text[..input::byte_index(&text, caret)];
        let line_start_byte = before_caret.rfind('\n').map_or(0, |index| index + 1);
        let line_index = before_caret.matches('\n').count();
        let before_on_line = &before_caret[line_start_byte..];
        let before_width = self
            .text_engine
            .measure(before_on_line, size, 0, bold, italic);

        // The layout already places the field's text runs exactly; use them for
        // the line origin and baseline (one baseline per line, top to bottom).
        let mut lines: Vec<(f32, f32)> = Vec::new();

        for run in &layout.runs {
            if run.x + 0.5 < bound.x
                || run.x >= bound.x + bound.w
                || run.baseline < bound.y - 1.0
                || run.baseline > bound.y + bound.h + 1.0
            {
                continue;
            }

            match lines
                .iter_mut()
                .find(|(baseline, _)| (baseline - run.baseline).abs() < 1.0)
            {
                Some(line) => line.1 = line.1.min(run.x),
                None => lines.push((run.baseline, run.x)),
            }
        }

        lines.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        let (start, baseline) = match lines.get(line_index.min(lines.len().saturating_sub(1))) {
            Some(&(baseline, x)) if !lines.is_empty() => (x, baseline),
            _ => {
                // Empty field: no runs to borrow from; fall back to the box.
                let start = match align {
                    "center" => bound.x + (bound.w - before_width) / 2.0,
                    "right" => bound.x + bound.w - before_width - 10.0,
                    _ => bound.x + 10.0,
                };
                (start, bound.y + (bound.h + size * 0.7) / 2.0)
            }
        };

        let height = size * 1.1;
        let y = baseline - size * 0.85 - self.scroll.y;

        Some((start + before_width, y, 2.0, height))
    }

    /// Paint the text caret into the cached page frame.
    pub(crate) fn draw_caret(&mut self) {
        let Some((x, y, w, h)) = self.caret_geometry() else {
            return;
        };

        fill_rect(
            &mut self.pixels,
            self.width,
            self.height,
            x,
            y,
            w,
            h,
            ACCENT,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_remove_text_by_caret() {
        let mut text = String::from("Привет");
        let mut caret = 3;
        assert!(insert_text(&mut text, &mut caret, "!!"));
        assert_eq!(text, "При!!вет");
        assert_eq!(caret, 5);
        assert_eq!(remove_before(&mut text, caret), Some(4));
        assert_eq!(remove_before(&mut text, 0), None);
        assert_eq!(remove_after(&mut text, 6), Some(6));
        let end = text.chars().count();
        assert_eq!(remove_after(&mut text, end), None);
    }

    #[test]
    fn control_characters_are_rejected() {
        let mut text = String::new();
        let mut caret = 0;
        assert!(!insert_text(&mut text, &mut caret, "\t"));
        assert!(text.is_empty());
    }

    #[test]
    fn explicit_schemes_are_detected() {
        assert_eq!(explicit_scheme("mailto:a@b.c"), Some("mailto".to_string()));
        assert_eq!(
            explicit_scheme("https://example.com:8080/x"),
            Some("https".to_string())
        );
        assert_eq!(explicit_scheme("#top"), None);
        assert_eq!(explicit_scheme("example.com/a:b"), None);
    }
}

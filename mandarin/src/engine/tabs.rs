//! Browser tabs. The active tab's state lives in the `Engine` fields as usual;
//! inactive tabs are parked in `Engine::tabs` and swapped in on activation.

use std::collections::HashMap;

use super::NEW_TAB;
use super::input;
use super::navigation;
use super::page::Page;
use super::scroll::ScrollState;
use super::{Engine, Status};

/// Per-tab browsing state.
pub struct TabState {
    pub page: Page,
    pub scroll: ScrollState,
    pub history: Vec<String>,
    pub history_index: usize,
    pub status: Option<Status>,
    pub page_background: Option<u32>,
    pub js_storage: HashMap<String, String>,
    pub js_events: Vec<argus_domscript::Interaction>,
}

impl TabState {
    pub fn fresh() -> Self {
        let mut page = Page::new_tab();

        input::ensure_field_ids(&mut page.document);

        let page_background = navigation::page_background(NEW_TAB);

        Self {
            history: vec![page.url.clone()],
            page,
            scroll: ScrollState::default(),
            history_index: 0,
            status: None,
            page_background,
            js_storage: HashMap::new(),
            js_events: Vec::new(),
        }
    }
}

impl Engine {
    /// The address of tab `index` (live page for the active one).
    pub fn tab_url(&self, index: usize) -> &str {
        if index == self.active_tab {
            return &self.page.url;
        }

        self.tabs
            .get(index)
            .and_then(Option::as_ref)
            .map_or("", |tab| tab.page.url.as_str())
    }

    /// Short label for tab `index`.
    pub fn tab_label(&self, index: usize) -> String {
        let url = self.tab_url(index);

        if url == navigation::NEW_TAB_URL {
            return String::from("Новая вкладка");
        }

        navigation::pretty_url(url)
    }

    /// Drop any in-flight navigation of the active tab; its late result is
    /// ignored.
    pub fn cancel_pending(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.pending = None;

        if matches!(self.status, Some(Status::Loading)) {
            self.status = None;
        }
    }

    /// Stop loading the current page.
    pub fn stop_loading(&mut self) -> bool {
        if self.pending.is_none() {
            return false;
        }

        self.cancel_pending();
        self.status = Some(Status::Info(String::from("Загрузка остановлена")));
        self.toolbar.mark_dirty();

        true
    }

    fn swap_live(&mut self, tab: &mut TabState) {
        std::mem::swap(&mut self.page, &mut tab.page);
        std::mem::swap(&mut self.scroll, &mut tab.scroll);
        std::mem::swap(&mut self.history, &mut tab.history);
        std::mem::swap(&mut self.history_index, &mut tab.history_index);
        std::mem::swap(&mut self.status, &mut tab.status);
        std::mem::swap(&mut self.page_background, &mut tab.page_background);
        std::mem::swap(&mut self.js_storage, &mut tab.js_storage);
        std::mem::swap(&mut self.js_events, &mut tab.js_events);
    }

    fn refresh_after_tab_change(&mut self) {
        self.toolbar.editing = false;
        self.toolbar.selected = false;
        self.toolbar.text = navigation::pretty_url(&self.page.url);
        self.toolbar.caret = self.toolbar.text.chars().count();
        self.toolbar.mark_dirty();
        self.invalidate();
    }

    /// Open a blank tab after the last one and activate it.
    pub fn new_tab(&mut self) -> bool {
        self.blur_field();
        self.cancel_pending();

        let mut fresh = TabState::fresh();

        self.swap_live(&mut fresh);
        self.tabs[self.active_tab] = Some(fresh);
        self.tabs.push(None);
        self.active_tab = self.tabs.len() - 1;
        self.refresh_after_tab_change();
        self.focus_toolbar();

        true
    }

    pub fn switch_tab(&mut self, index: usize) -> bool {
        if index == self.active_tab || index >= self.tabs.len() {
            return false;
        }

        let Some(mut incoming) = self.tabs[index].take() else {
            return false;
        };

        self.blur_field();
        self.cancel_pending();
        self.swap_live(&mut incoming);
        self.tabs[self.active_tab] = Some(incoming);
        self.active_tab = index;
        self.refresh_after_tab_change();

        true
    }

    pub fn next_tab(&mut self) -> bool {
        let count = self.tabs.len();

        self.switch_tab((self.active_tab + 1) % count)
    }

    pub fn prev_tab(&mut self) -> bool {
        let count = self.tabs.len();

        self.switch_tab((self.active_tab + count - 1) % count)
    }

    /// Close tab `index`. The last remaining tab is never closed.
    pub fn close_tab(&mut self, index: usize) -> bool {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return false;
        }

        if index != self.active_tab {
            self.tabs.remove(index);

            if index < self.active_tab {
                self.active_tab -= 1;
            }

            self.toolbar.mark_dirty();

            return true;
        }

        self.blur_field();
        self.cancel_pending();
        self.tabs.remove(index);

        let next = index.min(self.tabs.len() - 1);

        if let Some(mut incoming) = self.tabs[next].take() {
            self.swap_live(&mut incoming);
        }

        self.active_tab = next;
        self.refresh_after_tab_change();

        true
    }

    pub fn close_active_tab(&mut self) -> bool {
        self.close_tab(self.active_tab)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_open_switch_and_close() {
        // Needs a system font; skip where none is installed.
        let Ok(mut engine) = Engine::new(None) else {
            return;
        };

        assert_eq!(engine.tabs.len(), 1);

        assert!(engine.new_tab());
        assert_eq!((engine.tabs.len(), engine.active_tab), (2, 1));

        engine.page.url = String::from("https://example.org/");

        assert!(engine.switch_tab(0));
        assert_eq!(engine.active_tab, 0);
        assert_eq!(engine.page.url, navigation::NEW_TAB_URL);
        assert_eq!(engine.tab_url(1), "https://example.org/");

        assert!(engine.close_tab(0));
        assert_eq!((engine.tabs.len(), engine.active_tab), (1, 0));
        assert_eq!(engine.page.url, "https://example.org/");

        // The last tab stays open.
        assert!(!engine.close_active_tab());
    }

    #[test]
    fn stop_loading_drops_the_pending_navigation() {
        let Ok(mut engine) = Engine::new(None) else {
            return;
        };

        assert!(!engine.stop_loading());

        engine.pending = Some(super::super::browser::PendingNav {
            url: String::from("https://example.org/"),
            record: true,
        });
        engine.status = Some(Status::Loading);

        assert!(engine.stop_loading());
        assert!(engine.pending.is_none());
        assert!(matches!(engine.status, Some(Status::Info(_))));
    }
}

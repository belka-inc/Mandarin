//! Tab strip geometry and hit-testing. Painting lives in the engine (it needs
//! the text engine and glyph cache).

use super::theme::TAB_BAR_HEIGHT;

pub const NEW_BUTTON_SIZE: f32 = 24.0;
pub const MAX_TAB_WIDTH: f32 = 220.0;
pub const MIN_TAB_WIDTH: f32 = 48.0;
pub const CLOSE_SIZE: f32 = 18.0;
/// Tabs narrower than this have no close button (middle click still closes).
pub const CLOSE_MIN_TAB_WIDTH: f32 = 80.0;

const TOP: f32 = 6.0;
const LEFT: f32 = 8.0;
const GAP: f32 = 2.0;

/// What a click in the tab strip resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabHit {
    Switch(usize),
    Close(usize),
    New,
}

fn tab_height() -> f32 {
    TAB_BAR_HEIGHT as f32 - TOP
}

/// Pixel rectangle `[x, y, w, h]` of tab `index` among `count` tabs.
pub fn tab_rect(index: usize, count: usize, width: f32) -> [f32; 4] {
    let available = (width - LEFT - NEW_BUTTON_SIZE - GAP * 2.0 - 12.0).max(0.0);
    let each = if count == 0 {
        0.0
    } else {
        (available / count as f32 - GAP).clamp(MIN_TAB_WIDTH, MAX_TAB_WIDTH)
    };

    [LEFT + index as f32 * (each + GAP), TOP, each, tab_height()]
}

/// The close button inside a tab rectangle.
pub fn close_rect(tab: [f32; 4]) -> [f32; 4] {
    [
        tab[0] + tab[2] - CLOSE_SIZE - 6.0,
        tab[1] + (tab[3] - CLOSE_SIZE) / 2.0,
        CLOSE_SIZE,
        CLOSE_SIZE,
    ]
}

/// The "new tab" button, right after the last tab.
pub fn new_button_rect(count: usize, width: f32) -> [f32; 4] {
    let x = if count == 0 {
        LEFT
    } else {
        let last = tab_rect(count - 1, count, width);
        last[0] + last[2] + GAP + 4.0
    };
    let x = x.min((width - NEW_BUTTON_SIZE - 8.0).max(0.0));

    [
        x,
        TOP + (tab_height() - NEW_BUTTON_SIZE) / 2.0,
        NEW_BUTTON_SIZE,
        NEW_BUTTON_SIZE,
    ]
}

pub fn has_close_button(tab: [f32; 4], count: usize) -> bool {
    count > 1 && tab[2] >= CLOSE_MIN_TAB_WIDTH
}

fn contains(rect: [f32; 4], x: f32, y: f32) -> bool {
    x >= rect[0] && x < rect[0] + rect[2] && y >= rect[1] && y < rect[1] + rect[3]
}

/// The tab-strip target under `(x, y)`, if any.
pub fn hit(x: f32, y: f32, count: usize, width: f32) -> Option<TabHit> {
    if y < 0.0 || y >= TAB_BAR_HEIGHT as f32 {
        return None;
    }

    if contains(new_button_rect(count, width), x, y) {
        return Some(TabHit::New);
    }

    for index in 0..count {
        let rect = tab_rect(index, count, width);

        if !contains(rect, x, y) {
            continue;
        }

        if has_close_button(rect, count) && contains(close_rect(rect), x, y) {
            return Some(TabHit::Close(index));
        }

        return Some(TabHit::Switch(index));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_do_not_overlap_the_new_button() {
        for count in 1..8 {
            let last = tab_rect(count - 1, count, 1280.0);
            let button = new_button_rect(count, 1280.0);

            assert!(last[0] + last[2] <= button[0]);
        }
    }

    #[test]
    fn clicks_resolve_to_tabs_close_and_new() {
        let width = 1280.0;
        let first = tab_rect(0, 2, width);
        let close = close_rect(first);
        let button = new_button_rect(2, width);

        assert_eq!(
            hit(first[0] + 20.0, 16.0, 2, width),
            Some(TabHit::Switch(0))
        );
        assert_eq!(
            hit(close[0] + 2.0, close[1] + 2.0, 2, width),
            Some(TabHit::Close(0))
        );
        assert_eq!(
            hit(button[0] + 2.0, button[1] + 2.0, 2, width),
            Some(TabHit::New)
        );
        assert_eq!(hit(first[0] + 20.0, 40.0, 2, width), None);
    }

    #[test]
    fn a_single_tab_cannot_be_closed() {
        let tab = tab_rect(0, 1, 1280.0);
        let close = close_rect(tab);

        assert_eq!(
            hit(close[0] + 2.0, close[1] + 2.0, 1, 1280.0),
            Some(TabHit::Switch(0))
        );
    }
}

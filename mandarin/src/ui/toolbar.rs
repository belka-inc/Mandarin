//! Toolbar geometry: navigation buttons and the address bar. Painting lives in
//! the engine (it needs the text engine and glyph cache).

use super::theme::{TAB_BAR_HEIGHT, TOOLBAR_ROW_HEIGHT};

/// Toolbar controls that can be clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Back,
    Forward,
    Reload,
    Home,
    Address,
}

pub const BUTTON_SIZE: f32 = 32.0;
pub const MARGIN: f32 = 10.0;
pub const GAP: f32 = 6.0;

/// Pixel rectangles `[x, y, w, h]` of the toolbar controls at a given width, in
/// window coordinates (the toolbar sits below the tab strip).
#[derive(Debug, Clone, Copy)]
pub struct Rects {
    pub back: [f32; 4],
    pub forward: [f32; 4],
    pub reload: [f32; 4],
    pub home: [f32; 4],
    pub address: [f32; 4],
}

pub fn rects(width: f32) -> Rects {
    let height = TOOLBAR_ROW_HEIGHT as f32;
    let y = TAB_BAR_HEIGHT as f32 + ((height - BUTTON_SIZE) / 2.0).round();
    let step = BUTTON_SIZE + GAP;
    let button = |index: f32| [MARGIN + index * step, y, BUTTON_SIZE, BUTTON_SIZE];

    let address_x = MARGIN + 4.0 * step;
    let address_width = (width - address_x - MARGIN).max(0.0);

    Rects {
        back: button(0.0),
        forward: button(1.0),
        reload: button(2.0),
        home: button(3.0),
        address: [address_x, y, address_width, BUTTON_SIZE],
    }
}

fn contains(rect: [f32; 4], x: f32, y: f32) -> bool {
    x >= rect[0] && x < rect[0] + rect[2] && y >= rect[1] && y < rect[1] + rect[3]
}

/// The control under `(x, y)`, if any.
pub fn hit(rects: &Rects, x: f32, y: f32) -> Option<Hit> {
    if contains(rects.back, x, y) {
        Some(Hit::Back)
    } else if contains(rects.forward, x, y) {
        Some(Hit::Forward)
    } else if contains(rects.reload, x, y) {
        Some(Hit::Reload)
    } else if contains(rects.home, x, y) {
        Some(Hit::Home)
    } else if contains(rects.address, x, y) {
        Some(Hit::Address)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_do_not_overlap_and_cover_the_buttons() {
        let rects = rects(1280.0);
        assert_eq!(rects.back, [10.0, 42.0, 32.0, 32.0]);
        assert_eq!(rects.forward[0], 48.0);
        assert_eq!(hit(&rects, 20.0, 60.0), Some(Hit::Back));
        assert_eq!(hit(&rects, 60.0, 60.0), Some(Hit::Forward));
        assert_eq!(hit(&rects, 100.0, 60.0), Some(Hit::Reload));
        assert_eq!(hit(&rects, 140.0, 60.0), Some(Hit::Home));
        assert_eq!(hit(&rects, 600.0, 60.0), Some(Hit::Address));
        assert_eq!(hit(&rects, 600.0, 90.0), None);
        assert!(rects.address[2] > 1000.0);
    }
}

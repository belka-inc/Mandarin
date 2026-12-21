//! Where everything goes. Pure geometry: window size + settings in, rectangles out.

use crate::settings::{Density, Settings, TabPosition, TabStyle, ToolbarPosition};
use crate::text::{fit, TextMetrics};

/// An integer rectangle in window pixels (top-left origin).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rc {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rc {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rc {
        Rc { x, y, w, h }
    }
    pub const fn right(self) -> i32 {
        self.x + self.w
    }
    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub const fn inset(self, dx: i32, dy: i32) -> Rc {
        Rc::new(self.x + dx, self.y + dy, self.w - 2 * dx, self.h - 2 * dy)
    }
    pub fn center(self) -> (f32, f32) {
        (
            self.x as f32 + self.w as f32 / 2.0,
            self.y as f32 + self.h as f32 / 2.0,
        )
    }
    pub fn intersect(self, o: Rc) -> Rc {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        Rc::new(x, y, (r - x).max(0), (b - y).max(0))
    }
}

/// Bar heights for a density.
#[derive(Clone, Copy, Debug)]
pub struct Dims {
    pub tab: i32,
    pub toolbar: i32,
    pub bookmarks: i32,
    pub status: i32,
}

pub fn dims(d: Density) -> Dims {
    match d {
        Density::Compact => Dims { tab: 28, toolbar: 34, bookmarks: 24, status: 20 },
        Density::Normal => Dims { tab: 34, toolbar: 42, bookmarks: 28, status: 22 },
        Density::Spacious => Dims { tab: 40, toolbar: 50, bookmarks: 32, status: 26 },
    }
}

/// The regions of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub tabstrip: Rc,
    pub toolbar: Rc,
    pub bookmarks: Option<Rc>,
    pub status: Option<Rc>,
    /// Where the page is shown.
    pub content: Rc,
    /// Tabs are stacked in a column (tab position Left/Right).
    pub vertical: bool,
}

/// Width of the vertical tab column.
pub fn vertical_width(s: &Settings, win_w: i32) -> i32 {
    (s.tab_width as i32).clamp(140, 280).min(win_w / 3).max(60)
}

/// Compute the layout for a `win_w` x `win_h` window.
pub fn compute(win_w: i32, win_h: i32, s: &Settings) -> Layout {
    let d = dims(s.density);
    let vertical = matches!(s.tab_position, TabPosition::Left | TabPosition::Right);
    let (mut x0, mut x1) = (0, win_w);
    let mut tabstrip = Rc::default();
    if vertical {
        let tw = vertical_width(s, win_w);
        if s.tab_position == TabPosition::Left {
            tabstrip = Rc::new(0, 0, tw, win_h);
            x0 = tw;
        } else {
            tabstrip = Rc::new(win_w - tw, 0, tw, win_h);
            x1 = win_w - tw;
        }
    }
    let w = (x1 - x0).max(1);
    let (mut top, mut bot) = (0, win_h);
    if s.tab_position == TabPosition::Top {
        tabstrip = Rc::new(x0, top, w, d.tab);
        top += d.tab;
    }
    let mut toolbar = Rc::default();
    if s.toolbar_position == ToolbarPosition::Top {
        toolbar = Rc::new(x0, top, w, d.toolbar);
        top += d.toolbar;
    }
    let bookmarks = s.bookmarks_bar.then(|| {
        let r = Rc::new(x0, top, w, d.bookmarks);
        top += d.bookmarks;
        r
    });
    let status = s.status_bar.then(|| {
        bot -= d.status;
        Rc::new(x0, bot, w, d.status)
    });
    if s.tab_position == TabPosition::Bottom {
        bot -= d.tab;
        tabstrip = Rc::new(x0, bot, w, d.tab);
    }
    if s.toolbar_position == ToolbarPosition::Bottom {
        bot -= d.toolbar;
        toolbar = Rc::new(x0, bot, w, d.toolbar);
    }
    Layout {
        tabstrip,
        toolbar,
        bookmarks,
        status,
        content: Rc::new(x0, top, w, (bot - top).max(1)),
        vertical,
    }
}

/// Rectangles of the tabs, their close buttons and the new-tab button.
pub struct TabRects {
    pub tabs: Vec<Rc>,
    pub closes: Vec<Rc>,
    pub new_tab: Rc,
}

pub fn tab_rects(l: &Layout, s: &Settings, count: usize) -> TabRects {
    let d = dims(s.density);
    let strip = l.tabstrip;
    let mut tabs = Vec::with_capacity(count);
    let new_tab;
    if l.vertical {
        let rows = count as i32 + 1;
        let row_h = (((strip.h - 16).max(1) / rows) - 4).clamp(20, d.tab);
        let (x, w) = (strip.x + 6, (strip.w - 12).max(1));
        for i in 0..count as i32 {
            tabs.push(Rc::new(x, strip.y + 8 + i * (row_h + 4), w, row_h));
        }
        new_tab = Rc::new(x, strip.y + 8 + count as i32 * (row_h + 4), w, row_h);
    } else {
        let btn = (strip.h - 8).max(16);
        let avail = (strip.w - 8 - btn - 6).max(1);
        let tw = (avail / count.max(1) as i32).min(s.tab_width as i32);
        let (y, h) = if s.tab_style == TabStyle::Rounded {
            if s.tab_position == TabPosition::Bottom {
                (strip.y, strip.h - 4)
            } else {
                (strip.y + 4, strip.h - 4)
            }
        } else {
            (strip.y + 3, strip.h - 6)
        };
        for i in 0..count as i32 {
            tabs.push(Rc::new(strip.x + 4 + i * tw, y, tw, h));
        }
        let nx = (strip.x + 8 + count as i32 * tw).min(strip.right() - btn - 2);
        new_tab = Rc::new(nx, strip.y + (strip.h - btn) / 2, btn, btn);
    }
    let closes = tabs
        .iter()
        .map(|t| Rc::new(t.right() - 6 - 16, t.y + (t.h - 16) / 2, 16, 16))
        .collect();
    TabRects { tabs, closes, new_tab }
}

/// Rectangles of the toolbar's buttons and address field.
pub struct ToolbarRects {
    pub back: Rc,
    pub forward: Rc,
    pub reload: Rc,
    pub home: Option<Rc>,
    pub omnibox: Rc,
    pub gear: Rc,
}

pub fn toolbar_rects(tb: Rc, s: &Settings) -> ToolbarRects {
    let btn = (tb.h - 10).max(20);
    let y = tb.y + (tb.h - btn) / 2;
    let mut x = tb.x + 6;
    let mut place = || {
        let r = Rc::new(x, y, btn, btn);
        x += btn + 2;
        r
    };
    let back = place();
    let forward = place();
    let reload = place();
    let home = s.show_home.then(&mut place);
    let gear = Rc::new(tb.right() - 6 - btn, y, btn, btn);
    let ox = x + 4;
    let oh = (tb.h - 12).max(16);
    let omnibox = Rc::new(ox, tb.y + (tb.h - oh) / 2, (gear.x - 4 - ox).max(10), oh);
    ToolbarRects { back, forward, reload, home, omnibox, gear }
}

/// Bookmark button rectangles; those that do not fit are dropped.
pub fn bookmark_rects(bar: Rc, s: &Settings, m: &dyn TextMetrics) -> Vec<Rc> {
    let size = bookmark_text_size(s);
    let mut x = bar.x + 8;
    let mut out = Vec::new();
    for (title, _) in &s.bookmarks {
        let t = fit(title, size, 150.0, m);
        let w = (14.0 + 6.0 + m.width(&t, size) + 16.0).ceil() as i32;
        if x + w > bar.right() - 4 {
            break;
        }
        out.push(Rc::new(x, bar.y + 2, w, bar.h - 4));
        x += w + 2;
    }
    out
}

pub fn bookmark_text_size(s: &Settings) -> f32 {
    (s.font_size as f32 - 1.0).max(10.0)
}

/// The settings panel overlay: a right-hand sidebar over the page.
pub fn panel_rect(win_w: i32, win_h: i32) -> Rc {
    let w = 330.min(win_w * 9 / 10);
    Rc::new(win_w - w, 0, w, win_h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::ApproxMetrics;

    fn all_settings() -> Vec<Settings> {
        let mut v = Vec::new();
        for &tp in TabPosition::ALL {
            for &tb in ToolbarPosition::ALL {
                for &dn in Density::ALL {
                    for (bm, st) in [(false, false), (true, true)] {
                        let mut s = Settings::default();
                        s.tab_position = tp;
                        s.toolbar_position = tb;
                        s.density = dn;
                        s.bookmarks_bar = bm;
                        s.status_bar = st;
                        v.push(s);
                    }
                }
            }
        }
        v
    }

    fn overlaps(a: Rc, b: Rc) -> bool {
        a.w > 0 && a.h > 0 && b.w > 0 && b.h > 0 && a.intersect(b).w > 0 && a.intersect(b).h > 0
    }

    #[test]
    fn regions_never_overlap_and_stay_in_the_window() {
        let win = Rc::new(0, 0, 1200, 780);
        for s in all_settings() {
            let l = compute(1200, 780, &s);
            let mut regions = vec![l.tabstrip, l.toolbar, l.content];
            regions.extend(l.bookmarks);
            regions.extend(l.status);
            for r in &regions {
                assert_eq!(r.intersect(win), *r, "{r:?} outside window for {s:?}");
            }
            for (i, a) in regions.iter().enumerate() {
                for b in &regions[i + 1..] {
                    assert!(!overlaps(*a, *b), "{a:?} overlaps {b:?} for {s:?}");
                }
            }
            assert!(l.content.w > 400 && l.content.h > 300, "{:?}", l.content);
        }
    }

    #[test]
    fn tab_position_moves_the_page() {
        let mut s = Settings::default();
        s.bookmarks_bar = false;
        let top = compute(1000, 700, &s);
        assert_eq!(top.content.x, 0);
        assert!(top.content.y > 0);
        s.tab_position = TabPosition::Left;
        let left = compute(1000, 700, &s);
        assert!(left.content.x > 0 && left.vertical);
        assert!(left.content.w < top.content.w);
        s.tab_position = TabPosition::Right;
        let right = compute(1000, 700, &s);
        assert_eq!(right.content.x, 0);
        assert_eq!(right.tabstrip.right(), 1000);
    }

    #[test]
    fn toolbar_and_tabs_can_both_go_to_the_bottom() {
        let mut s = Settings::default();
        s.tab_position = TabPosition::Bottom;
        s.toolbar_position = ToolbarPosition::Bottom;
        s.bookmarks_bar = false;
        let l = compute(1000, 700, &s);
        assert_eq!(l.content.y, 0);
        assert_eq!(l.tabstrip.bottom(), 700);
        assert_eq!(l.toolbar.bottom(), l.tabstrip.y);
        assert_eq!(l.content.bottom(), l.toolbar.y);
    }

    #[test]
    fn tab_rects_fit_inside_the_strip() {
        for s in all_settings() {
            let l = compute(1200, 780, &s);
            for count in [1usize, 3, 12, 40] {
                let tr = tab_rects(&l, &s, count);
                assert_eq!(tr.tabs.len(), count);
                assert_eq!(tr.closes.len(), count);
                if !l.vertical {
                    for t in &tr.tabs {
                        assert!(t.right() <= l.tabstrip.right() + 40, "{t:?}");
                    }
                }
                for w in tr.tabs.windows(2) {
                    assert!(!overlaps(w[0], w[1]));
                }
            }
        }
    }

    #[test]
    fn toolbar_rects_are_ordered_and_in_the_bar() {
        let s = Settings::default();
        let l = compute(1200, 780, &s);
        let t = toolbar_rects(l.toolbar, &s);
        assert!(t.back.right() <= t.forward.x && t.forward.right() <= t.reload.x);
        assert!(t.home.is_some());
        assert!(t.reload.right() < t.home.unwrap().x + 1);
        assert!(t.home.unwrap().right() <= t.omnibox.x);
        assert!(t.omnibox.right() <= t.gear.x);
        for r in [t.back, t.omnibox, t.gear] {
            assert_eq!(r.intersect(l.toolbar), r);
        }
        let mut s2 = s.clone();
        s2.show_home = false;
        assert!(toolbar_rects(l.toolbar, &s2).home.is_none());
    }

    #[test]
    fn bookmarks_that_do_not_fit_are_dropped() {
        let s = Settings::default();
        let wide = bookmark_rects(Rc::new(0, 0, 2000, 28), &s, &ApproxMetrics);
        let narrow = bookmark_rects(Rc::new(0, 0, 200, 28), &s, &ApproxMetrics);
        assert_eq!(wide.len(), s.bookmarks.len());
        assert!(narrow.len() < wide.len());
    }

    #[test]
    fn panel_fits_small_windows() {
        assert_eq!(panel_rect(1200, 800).w, 330);
        assert!(panel_rect(300, 400).w <= 270);
    }
}

use argus_gfx::DisplayList;
use argus_layout::Layout;

#[derive(Default)]
pub struct ScrollState {
    pub y: f32,
    pub content_height: f32,
    pub viewport_height: f32,
}

impl ScrollState {
    pub fn max_scroll(&self) -> f32 {
        (self.content_height - self.viewport_height).max(0.0)
    }

    pub fn update(&mut self, content_height: f32, viewport_height: f32) -> bool {
        self.content_height = content_height.max(0.0);
        self.viewport_height = viewport_height.max(0.0);

        self.scroll_to(self.y)
    }

    pub fn scroll_by(&mut self, delta: f32) -> bool {
        self.scroll_to(self.y + delta)
    }

    pub fn scroll_to(&mut self, position: f32) -> bool {
        if !position.is_finite() {
            return false;
        }

        let position = position.clamp(0.0, self.max_scroll());

        if (self.y - position).abs() < f32::EPSILON {
            return false;
        }

        self.y = position;

        true
    }

    pub fn reset(&mut self) {
        self.y = 0.0;
        self.content_height = 0.0;
        self.viewport_height = 0.0;
    }
}

pub fn display_list(layout: &Layout, scroll_y: f32, viewport_height: f32) -> DisplayList {
    let viewport_top = scroll_y - 2.0;
    let viewport_bottom = scroll_y + viewport_height + 2.0;

    let mut rects = Vec::with_capacity(64);
    let mut runs = Vec::with_capacity(64);

    for source in &layout.rects {
        if source.rotation.is_none() && source.quad.is_none() {
            if source.y + source.h < viewport_top {
                continue;
            }

            if source.y > viewport_bottom {
                continue;
            }
        }

        let mut rect = *source;

        rect.y -= scroll_y;

        if let Some(clip) = &mut rect.clip {
            clip[1] -= scroll_y;
        }

        if let Some(quad) = &mut rect.quad {
            for point in quad {
                point[1] -= scroll_y;
            }
        }

        if let Some(rotation) = &mut rect.rotation {
            rotation.2 -= scroll_y;
        }

        rects.push(rect);
    }

    for source in &layout.runs {
        let padding = source.size_px * 2.0 + 4.0;

        if source.rotation.is_none() && source.shadow.is_none() {
            if source.baseline + padding < viewport_top {
                continue;
            }

            if source.baseline - padding > viewport_bottom {
                continue;
            }
        }

        let mut run = source.clone();

        run.baseline -= scroll_y;

        if let Some(clip) = &mut run.clip {
            clip[1] -= scroll_y;
        }

        if let Some(rotation) = &mut run.rotation {
            rotation.2 -= scroll_y;
        }

        runs.push(run);
    }

    DisplayList { rects, runs }
}

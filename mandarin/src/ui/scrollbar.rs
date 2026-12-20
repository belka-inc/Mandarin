use crate::engine::scroll::ScrollState;
use crate::ui::theme::TOOLBAR_HEIGHT;

const SCROLLBAR_WIDTH: usize = 6;
const SCROLLBAR_PADDING: usize = 4;
const MIN_THUMB_HEIGHT: usize = 36;
const SCROLLBAR_COLOR: u32 = 0x00525260;

pub fn render(buffer: &mut [u32], width: usize, height: usize, scroll: &ScrollState) {
    if scroll.max_scroll() <= 0.0 {
        return;
    }

    if width < SCROLLBAR_WIDTH + SCROLLBAR_PADDING {
        return;
    }

    let track_height = height
        .saturating_sub(TOOLBAR_HEIGHT)
        .saturating_sub(SCROLLBAR_PADDING * 2);

    if track_height == 0 {
        return;
    }

    let thumb_height = ((track_height as f32 * scroll.viewport_height / scroll.content_height)
        as usize)
        .max(MIN_THUMB_HEIGHT)
        .min(track_height);

    let progress = (scroll.y / scroll.max_scroll()).clamp(0.0, 1.0);

    let thumb_top = TOOLBAR_HEIGHT
        + SCROLLBAR_PADDING
        + ((track_height - thumb_height) as f32 * progress).round() as usize;

    let thumb_left = width - SCROLLBAR_WIDTH - SCROLLBAR_PADDING;

    for y in thumb_top..thumb_top + thumb_height {
        let start = y * width + thumb_left;
        let end = start + SCROLLBAR_WIDTH;

        if let Some(row) = buffer.get_mut(start..end) {
            row.fill(SCROLLBAR_COLOR);
        }
    }
}

use super::theme::*;

pub fn render(buffer: &mut [u32], width: usize, height: usize) {
    for y in 0..height.min(TOOLBAR_HEIGHT) {
        let row = y * width;

        buffer[row..row + width].fill(TOOLBAR);
    }

    if width > 260 {
        for y in 6..height.min(40) {
            let row = y * width;

            buffer[row + 8..row + 248].fill(ADDRESS_BAR);
        }

        for y in 6..height.min(9) {
            let row = y * width;

            buffer[row + 8..row + 248].fill(ACCENT);
        }
    }

    if width > 240 {
        for y in 48..height.min(80) {
            let row = y * width;

            buffer[row + 110..row + width - 50].fill(ADDRESS_BAR);
        }
    }

    if height >= TOOLBAR_HEIGHT {
        let row = (TOOLBAR_HEIGHT - 1) * width;

        buffer[row..row + width].fill(BORDER);
    }
}

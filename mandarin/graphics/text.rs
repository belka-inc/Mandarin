use super::cache::GlyphCache;
use super::canvas::Canvas;
use super::fonts::{FontId, FontManager};

use argus_geometry::Color;
use argus_gfx::TextRun;

pub fn draw_text(canvas: &mut Canvas, fonts: &FontManager, cache: &mut GlyphCache, run: &TextRun) {
    if run.text.is_empty() || !run.size_px.is_finite() || run.size_px <= 0.0 {
        return;
    }

    if let Some((dx, dy, color)) = run.shadow {
        draw_layer(
            canvas,
            fonts,
            cache,
            run,
            run.x + dx,
            run.baseline + dy,
            color,
        );
    }

    draw_layer(canvas, fonts, cache, run, run.x, run.baseline, run.color);
}

fn draw_layer(
    canvas: &mut Canvas,
    fonts: &FontManager,
    cache: &mut GlyphCache,
    run: &TextRun,
    origin_x: f32,
    baseline: f32,
    color: Color,
) {
    if color.a == 0 {
        return;
    }

    let mut pen_x = origin_x;
    let mut previous: Option<(FontId, char)> = None;

    let size = run.size_px.clamp(1.0, 512.0);

    for character in run.text.chars() {
        if matches!(
            character,
            '\n' | '\r' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FE0E}' | '\u{FE0F}'
        ) {
            continue;
        }

        let resolved = fonts.resolve(character, run.font_key, run.bold, run.italic);

        if let Some((previous_id, previous_char)) = previous {
            if previous_id == resolved.id {
                pen_x += resolved
                    .font
                    .horizontal_kern(previous_char, character, size)
                    .unwrap_or(0.0);
            }
        }

        let glyph = cache.get(resolved.id, resolved.font, character, size);

        let metrics = &glyph.metrics;

        let glyph_x = pen_x.round() as i32 + metrics.xmin;

        let glyph_y = baseline.round() as i32 - metrics.height as i32 - metrics.ymin;

        if metrics.width > 0 && metrics.height > 0 {
            let start_x = (-glyph_x).max(0) as usize;
            let start_y = (-glyph_y).max(0) as usize;

            let end_x = metrics
                .width
                .min((canvas.width as i32 - glyph_x).max(0) as usize);

            let end_y = metrics
                .height
                .min((canvas.height as i32 - glyph_y).max(0) as usize);

            for gy in start_y..end_y {
                let y = glyph_y + gy as i32;
                let row = gy * metrics.width;

                for gx in start_x..end_x {
                    let coverage = glyph.bitmap[row + gx];

                    if coverage == 0 {
                        continue;
                    }

                    let x = glyph_x + gx as i32;

                    if !visible(x, y, run.clip) {
                        continue;
                    }

                    canvas.blend_pixel(x, y, color, coverage);
                }
            }
        }

        pen_x += metrics.advance_width + run.letter_spacing;

        previous = Some((resolved.id, character));
    }
}

#[inline]
fn visible(x: i32, y: i32, clip: Option<[f32; 4]>) -> bool {
    match clip {
        Some([cx, cy, width, height]) => {
            let x = x as f32;
            let y = y as f32;

            x >= cx && x < cx + width && y >= cy && y < cy + height
        }
        None => true,
    }
}

use super::canvas::Canvas;

use argus_gfx::RectFill;

use tiny_skia::{FillRule, Mask, Paint, Path, PathBuilder, Rect, Transform};

pub fn draw_rect(canvas: &mut Canvas, rect: &RectFill) {
    if rect.color.a == 0 {
        return;
    }

    let mut paint = Paint::default();

    paint.set_color_rgba8(rect.color.r, rect.color.g, rect.color.b, rect.color.a);

    paint.anti_alias = true;

    let transform = match rect.rotation {
        Some((angle, cx, cy)) => Transform::from_rotate_at(angle.to_degrees(), cx, cy),

        None => Transform::identity(),
    };

    let mask = if let Some(clip) = rect.clip {
        let Some(mask) = create_mask(canvas, clip) else {
            return;
        };

        Some(mask)
    } else {
        None
    };

    if let Some(quad) = rect.quad {
        let mut path = PathBuilder::new();

        path.move_to(quad[0][0], quad[0][1]);
        path.line_to(quad[1][0], quad[1][1]);
        path.line_to(quad[2][0], quad[2][1]);
        path.line_to(quad[3][0], quad[3][1]);
        path.close();

        if let Some(path) = path.finish() {
            canvas
                .pixmap
                .fill_path(&path, &paint, FillRule::Winding, transform, mask.as_ref());
        }

        return;
    }

    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }

    if rect.radius <= 0.5 {
        if let Some(bounds) = Rect::from_xywh(rect.x, rect.y, rect.w, rect.h) {
            canvas
                .pixmap
                .fill_rect(bounds, &paint, transform, mask.as_ref());
        }

        return;
    }

    if let Some(path) = rounded_rect(rect.x, rect.y, rect.w, rect.h, rect.radius) {
        canvas
            .pixmap
            .fill_path(&path, &paint, FillRule::Winding, transform, mask.as_ref());
    }
}

fn rounded_rect(x: f32, y: f32, width: f32, height: f32, radius: f32) -> Option<Path> {
    let r = radius.min(width * 0.5).min(height * 0.5).max(0.0);

    let right = x + width;
    let bottom = y + height;
    let k = r * 0.5522848;

    let mut path = PathBuilder::new();

    path.move_to(x + r, y);

    path.line_to(right - r, y);

    path.cubic_to(right - r + k, y, right, y + r - k, right, y + r);

    path.line_to(right, bottom - r);

    path.cubic_to(
        right,
        bottom - r + k,
        right - r + k,
        bottom,
        right - r,
        bottom,
    );

    path.line_to(x + r, bottom);

    path.cubic_to(x + r - k, bottom, x, bottom - r + k, x, bottom - r);

    path.line_to(x, y + r);

    path.cubic_to(x, y + r - k, x + r - k, y, x + r, y);

    path.close();

    path.finish()
}

fn create_mask(canvas: &Canvas, clip: [f32; 4]) -> Option<Mask> {
    let [x, y, w, h] = clip;

    let bounds = Rect::from_xywh(x, y, w, h)?;

    let path = PathBuilder::from_rect(bounds);

    let mut mask = Mask::new(canvas.width, canvas.height)?;

    mask.fill_path(&path, FillRule::Winding, true, Transform::identity());

    Some(mask)
}

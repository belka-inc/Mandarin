use argus_geometry::Color;
use tiny_skia::Pixmap;

pub struct Canvas {
    pub pixmap: Pixmap,
    pub width: u32,
    pub height: u32,
}

impl Canvas {
    pub fn new(width: u32, height: u32, background: u32) -> Option<Self> {
        let mut pixmap = Pixmap::new(width, height)?;

        let r = ((background >> 16) & 255) as u8;
        let g = ((background >> 8) & 255) as u8;
        let b = (background & 255) as u8;

        pixmap.fill(tiny_skia::Color::from_rgba8(r, g, b, 255));

        Some(Self {
            pixmap,
            width,
            height,
        })
    }

    #[inline]
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: Color, coverage: u8) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }

        let alpha = color.a as u32 * coverage as u32 / 255;

        if alpha == 0 {
            return;
        }

        let index = (y as usize * self.width as usize + x as usize) * 4;

        let pixels = self.pixmap.data_mut();

        if alpha == 255 {
            pixels[index] = color.r;
            pixels[index + 1] = color.g;
            pixels[index + 2] = color.b;
            pixels[index + 3] = 255;
            return;
        }

        let inverse = 255 - alpha;

        pixels[index] =
            ((color.r as u32 * alpha + pixels[index] as u32 * inverse + 127) / 255) as u8;

        pixels[index + 1] =
            ((color.g as u32 * alpha + pixels[index + 1] as u32 * inverse + 127) / 255) as u8;

        pixels[index + 2] =
            ((color.b as u32 * alpha + pixels[index + 2] as u32 * inverse + 127) / 255) as u8;

        pixels[index + 3] = 255;
    }

    pub fn into_pixels(self) -> Vec<u32> {
        self.pixmap
            .data()
            .chunks_exact(4)
            .map(|pixel| ((pixel[0] as u32) << 16) | ((pixel[1] as u32) << 8) | pixel[2] as u32)
            .collect()
    }
}

use argus_dom::Document;
use argus_gfx::{DisplayList, Font, render_display_list};
use argus_layout::{ImageSizes, layout_scrolled};
use std::time::Instant;

pub fn render(
    document: &Document,
    font: &Font,
    width: u32,
    height: u32,
    background: u32,
) -> Vec<u32> {
    if width == 0 || height == 0 {
        return Vec::new();
    }

    let total = Instant::now();

    println!("[Renderer] Viewport: {}x{}", width, height);

    let images = ImageSizes::new();

    println!("[Renderer] Calculating layout...");

    let timer = Instant::now();

    let layout = layout_scrolled(document, font, width as f32, height as f32, 0.0, &images);

    println!("[Renderer] Layout: {:?}", timer.elapsed());
    println!("[Renderer] Rectangles: {}", layout.rects.len());
    println!("[Renderer] Text runs: {}", layout.runs.len());
    println!("[Renderer] Links: {}", layout.links.len());
    println!("[Renderer] Document height: {}", layout.height);

    let display_list = DisplayList {
        rects: layout.rects,
        runs: layout.runs,
    };

    println!("[Renderer] Rasterizing...");

    let timer = Instant::now();

    let canvas = render_display_list(&display_list, font, width, height);

    println!("[Renderer] Rasterization: {:?}", timer.elapsed());
    println!("[Renderer] Canvas: {}x{}", canvas.width, canvas.height);
    println!("[Renderer] Pixel bytes: {}", canvas.pixels.len());
    println!("[Renderer] Covered pixels: {}", canvas.covered_pixels());

    let timer = Instant::now();

    let red = ((background >> 16) & 255) as u8;
    let green = ((background >> 8) & 255) as u8;
    let blue = (background & 255) as u8;

    let mut rgba = vec![0u8; width as usize * height as usize * 4];

    for pixel in rgba.chunks_exact_mut(4) {
        pixel.copy_from_slice(&[red, green, blue, 255]);
    }

    println!("[Renderer] Compositing...");

    argus_gfx::composite_over(&mut rgba, &canvas.pixels);

    let pixels: Vec<u32> = rgba
        .chunks_exact(4)
        .map(|pixel| ((pixel[0] as u32) << 16) | ((pixel[1] as u32) << 8) | pixel[2] as u32)
        .collect();

    println!("[Renderer] Composition: {:?}", timer.elapsed());
    println!("[Renderer] Total: {:?}", total.elapsed());

    pixels
}

use argus_dom::Document;
use argus_gfx::{DisplayList, Font, render_display_list};
use argus_layout::{ImageSizes, layout_scrolled};
use std::hint::black_box;
use std::time::Instant;

pub fn run(document: &Document, font: &Font, width: u32, height: u32) {
    println!();
    println!("========== MANDARIN BENCHMARK ==========");

    let images = ImageSizes::new();

    let start = Instant::now();

    let layout = layout_scrolled(document, font, width as f32, height as f32, 0.0, &images);

    println!("Layout: {:?}", start.elapsed());

    let mut list = DisplayList {
        rects: Vec::new(),
        runs: Vec::new(),
    };

    measure("Empty canvas", &list, font, width, height);

    list.rects = layout.rects;

    measure("Rectangles", &list, font, width, height);

    let rects = std::mem::take(&mut list.rects);

    list.runs = layout.runs;

    measure("Text only", &list, font, width, height);

    list.rects = rects;

    measure("Full page", &list, font, width, height);
    measure("Full page repeat", &list, font, width, height);

    measure("640x356", &list, font, 640, 356);

    measure("320x178", &list, font, 320, 178);

    println!("========================================");
    println!();
}

fn measure(name: &str, list: &DisplayList, font: &Font, width: u32, height: u32) {
    let start = Instant::now();

    let canvas = render_display_list(list, font, width, height);

    let elapsed = start.elapsed();

    black_box(&canvas);

    println!("{:<20} {:>10.3} ms", name, elapsed.as_secs_f64() * 1000.0);
}

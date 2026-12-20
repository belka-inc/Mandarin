use argus_gfx::Font as ArgusFont;
use fontdue::{Font, FontSettings};

use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

fn font_directory() -> PathBuf {
    env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts")
}

fn load_font(name: &str) -> Option<Font> {
    let bytes = fs::read(font_directory().join(name)).ok()?;

    Font::from_bytes(
        bytes,
        FontSettings {
            collection_index: 0,
            ..FontSettings::default()
        },
    )
    .ok()
}

fn load_primary_font_bytes() -> Option<Vec<u8>> {
    fs::read(font_directory().join("segoeui.ttf")).ok()
}

fn measure(font: &Font, text: &str, size: f32) -> f32 {
    let mut width = 0.0;
    let mut previous = None;

    for character in text.chars() {
        if let Some(previous_char) = previous {
            width += font
                .horizontal_kern(previous_char, character, size)
                .unwrap_or(0.0);
        }

        let metrics = font.metrics(character, size);

        width += metrics.advance_width;

        previous = Some(character);
    }

    width
}

#[test]
fn compare_font_metrics() {
    let Some(primary_bytes) = load_primary_font_bytes() else {
        eprintln!("Skipping font metrics: segoeui.ttf is unavailable");
        return;
    };

    let argus = ArgusFont::from_bytes(primary_bytes).unwrap();

    let Some(regular) = load_font("segoeui.ttf") else {
        eprintln!("Skipping font metrics: segoeui.ttf could not be parsed");
        return;
    };
    let Some(bold) = load_font("segoeuib.ttf") else {
        eprintln!("Skipping font metrics: segoeuib.ttf is unavailable");
        return;
    };
    let Some(italic) = load_font("segoeuii.ttf") else {
        eprintln!("Skipping font metrics: segoeuii.ttf is unavailable");
        return;
    };
    let Some(bold_italic) = load_font("segoeuiz.ttf") else {
        eprintln!("Skipping font metrics: segoeuiz.ttf is unavailable");
        return;
    };

    let samples = [
        " ",
        "Mandarin",
        "Browser",
        "Bold",
        "Mandarin Browser Bold",
        "Mandarin Browser Bold Italic",
        "Жирный",
        "русский",
        "текст",
        "Жирный русский текст",
        "Жирный курсивный русский текст",
        "Hello, world!",
        "0123456789",
        "WWWWWWWWWW",
        "iiiiiiiiii",
    ];

    let sizes = [16.0, 18.0, 24.0, 32.0, 64.0];

    println!();
    println!("========== FONT METRICS ==========");

    for size in sizes {
        println!();
        println!("Font size: {:.0}px", size);

        for text in samples {
            let layout = argus.measure_key(text, size, 0);

            let normal = measure(&regular, text, size);
            let bold_width = measure(&bold, text, size);
            let italic_width = measure(&italic, text, size);
            let combined = measure(&bold_italic, text, size);

            println!(
                "{:?} | Argus {:.2} | Regular {:.2} | Bold {:.2} | Italic {:.2} | BoldItalic {:.2}",
                text, layout, normal, bold_width, italic_width, combined
            );
        }
    }

    println!("==================================");
}

#[test]
fn compare_word_spacing() {
    let Some(bytes) = load_primary_font_bytes() else {
        eprintln!("Skipping word spacing: segoeui.ttf is unavailable");
        return;
    };

    let argus = ArgusFont::from_bytes(bytes).unwrap();

    let Some(bold) = load_font("segoeuib.ttf") else {
        eprintln!("Skipping word spacing: segoeuib.ttf is unavailable");
        return;
    };

    let samples = [
        "Mandarin",
        "Browser",
        "Bold",
        "Жирный",
        "русский",
        "текст",
        "курсивный",
    ];

    let size = 16.0;

    let space = argus.measure_key(" ", size, 0);

    println!();
    println!("========== WORD SPACING ==========");
    println!("Argus space width: {:.3}px", space);

    for word in samples {
        let layout = argus.measure_key(word, size, 0);

        let rendered = measure(&bold, word, size);

        let difference = rendered - layout;

        let remaining = layout + space - rendered;

        println!(
            "{:?} | Layout {:.3} | Render {:.3} | Difference {:+.3} | Remaining space {:.3}",
            word, layout, rendered, difference, remaining
        );
    }

    println!("==================================");
}

#[test]
fn compare_international_metrics() {
    let Some(bytes) = load_primary_font_bytes() else {
        eprintln!("Skipping international metrics: segoeui.ttf is unavailable");
        return;
    };

    let argus = ArgusFont::from_bytes(bytes).unwrap();

    let samples = [
        ("msyh.ttc", "你好，世界！"),
        ("YuGothR.ttc", "こんにちは世界！"),
        ("malgun.ttf", "안녕하세요 세계!"),
        ("seguisym.ttf", "✓ ★ ⚙ ⚡"),
    ];

    println!();
    println!("======= INTERNATIONAL FONTS ======");

    for (name, text) in samples {
        let start = Instant::now();

        let Some(font) = load_font(name) else {
            println!("Unavailable: {}", name);
            continue;
        };

        let loading_time = start.elapsed().as_secs_f64() * 1000.0;

        let size = 16.0;

        let layout = argus.measure_key(text, size, 0);

        let rendered = measure(&font, text, size);

        let missing = text
            .chars()
            .filter(|&character| font.lookup_glyph_index(character) == 0)
            .count();

        println!(
            "{} | {:?} | Load {:.2} ms | Argus {:.2} | Fontdue {:.2} | Difference {:+.2} | Missing {}",
            name,
            text,
            loading_time,
            layout,
            rendered,
            rendered - layout,
            missing
        );
    }

    println!("==================================");
}

#[test]
fn benchmark_measurement() {
    use std::hint::black_box;

    let Some(bytes) = load_primary_font_bytes() else {
        eprintln!("Skipping font benchmark: segoeui.ttf is unavailable");
        return;
    };

    let argus = ArgusFont::from_bytes(bytes).unwrap();

    let Some(regular) = load_font("segoeui.ttf") else {
        eprintln!("Skipping font benchmark: segoeui.ttf could not be parsed");
        return;
    };

    let text = "Mandarin Browser experimental rendering engine";

    let size = 16.0;

    let iterations = 1000;

    println!();
    println!("========= MEASUREMENT BENCHMARK =========");

    let start = Instant::now();

    for _ in 0..iterations {
        black_box(argus.measure_key(black_box(text), black_box(size), 0));
    }

    let argus_time = start.elapsed();

    let start = Instant::now();

    for _ in 0..iterations {
        black_box(measure(&regular, black_box(text), black_box(size)));
    }

    let fontdue_time = start.elapsed();

    println!("Iterations: {}", iterations);

    println!("Argus: {:.3} ms", argus_time.as_secs_f64() * 1000.0);

    println!("Fontdue: {:.3} ms", fontdue_time.as_secs_f64() * 1000.0);

    if fontdue_time.as_secs_f64() > 0.0 {
        println!(
            "Ratio: {:.2}x",
            argus_time.as_secs_f64() / fontdue_time.as_secs_f64()
        );
    }

    println!("=========================================");
}

use crate::engine::Engine;
use argus_geometry::Color;
use argus_gfx::{DisplayList, RectFill, TextRun};
use std::path::PathBuf;

const THEMES: [&str; 7] = [
    "Mandarin", "Midnight", "Daylight", "Graphite", "Forest", "Sakura", "Nord",
];

const ACCENTS: [u32; 8] = [
    0xFF8A1F, 0x4C8BF5, 0x4CC38A, 0xE0507A, 0x9B6BFF, 0xE5484D, 0xF5C518, 0x20B2AA,
];

const PANEL_WIDTH: usize = 364;
const HEADER_HEIGHT: usize = 66;
const BODY_HEIGHT: f32 = 610.0;

#[derive(Clone, Copy)]
enum Action {
    Close,
    Theme(usize),
    Accent(usize),
    Font(i32),
    Radius(i32),
    Reset,
}

fn rgb(value: u32) -> Color {
    Color {
        r: ((value >> 16) & 255) as u8,
        g: ((value >> 8) & 255) as u8,
        b: (value & 255) as u8,
        a: 255,
    }
}

fn pixel(color: Color) -> u32 {
    ((color.r as u32) << 16) | ((color.g as u32) << 8) | color.b as u32
}

fn mix(a: Color, b: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);

    let channel = |x: u8, y: u8| {
        (x as f32 + (y as f32 - x as f32) * amount)
            .round()
            .clamp(0.0, 255.0) as u8
    };

    Color {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: 255,
    }
}

fn rect(list: &mut DisplayList, x: f32, y: f32, w: f32, h: f32, color: Color, radius: f32) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }

    list.rects.push(RectFill {
        x,
        y,
        w,
        h,
        color,
        radius: radius.min(w * 0.5).min(h * 0.5),
        ..RectFill::default()
    });
}

fn text(
    list: &mut DisplayList,
    value: &str,
    x: f32,
    baseline: f32,
    size: f32,
    color: Color,
    bold: bool,
) {
    list.runs.push(TextRun {
        x,
        baseline,
        text: value.to_string(),
        size_px: size,
        color,
        bold,
        italic: false,
        shadow: None,
        letter_spacing: 0.0,
        font_key: 0,
        clip: None,
        rotation: None,
    });
}

fn contains(x: f32, y: f32, left: f32, top: f32, width: f32, height: f32) -> bool {
    x >= left && x < left + width && y >= top && y < top + height
}

fn config_path() -> PathBuf {
    if let Some(path) = std::env::var_os("MANDARIN_CONFIG") {
        return PathBuf::from(path);
    }

    if let Some(path) = std::env::var_os("APPDATA") {
        return PathBuf::from(path).join("Mandarin").join("settings.conf");
    }

    if let Some(path) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(path)
            .join("AppData")
            .join("Roaming")
            .join("Mandarin")
            .join("settings.conf");
    }

    PathBuf::from("settings.conf")
}

pub fn load(engine: &mut Engine) {
    let path = config_path();

    match std::fs::read_to_string(&path) {
        Ok(source) => {
            for line in source.trim_start_matches('\u{feff}').lines() {
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };

                let value = value.trim();

                match key.trim() {
                    "ui.preset" => {
                        if let Ok(index) = value.parse::<usize>() {
                            if index < THEMES.len() {
                                engine.chrome.settings.preset = index;
                            }
                        }
                    }

                    "ui.accent" => {
                        if value == "default" {
                            engine.chrome.settings.accent = None;
                        } else if let Ok(color) =
                            u32::from_str_radix(value.trim_start_matches('#'), 16)
                        {
                            if color <= 0xFFFFFF {
                                engine.chrome.settings.accent = Some(rgb(color));
                            }
                        }
                    }

                    "ui.radius" => {
                        if let Ok(radius) = value.parse::<u32>() {
                            engine.chrome.settings.radius = radius.min(16) as _;
                        }
                    }

                    "ui.font_size" => {
                        if let Ok(size) = value.parse::<u32>() {
                            engine.chrome.settings.font_size = size.clamp(11, 17) as _;
                        }
                    }

                    _ => {}
                }
            }

            println!("[Settings] Loaded: {}", path.display());
        }

        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            println!("[Settings] Using defaults");
        }

        Err(error) => {
            eprintln!("[Settings] Load error: {error}");
        }
    }

    engine.refresh_ui();

    println!(
        "[Settings] Theme: {}",
        THEMES[engine.chrome.settings.preset.min(THEMES.len() - 1)]
    );
}

fn save(engine: &Engine) {
    let path = config_path();

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                eprintln!("[Settings] Directory error: {error}");
                return;
            }
        }
    }

    let mut source = match std::fs::read_to_string(&path) {
        Ok(existing) => existing
            .lines()
            .filter(|line| {
                let key = line
                    .split_once('=')
                    .map(|(key, _)| key.trim())
                    .unwrap_or("");

                !matches!(
                    key,
                    "ui.preset" | "ui.accent" | "ui.radius" | "ui.font_size"
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),

        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),

        Err(error) => {
            eprintln!("[Settings] Read error: {error}");
            return;
        }
    };

    if !source.is_empty() {
        source.push('\n');
    }

    let settings = &engine.chrome.settings;

    let accent = settings
        .accent
        .map(|color| format!("#{:06X}", pixel(color)))
        .unwrap_or_else(|| "default".to_string());

    source.push_str(&format!(
        "ui.preset={}\nui.accent={}\nui.radius={}\nui.font_size={}\n",
        settings.preset, accent, settings.radius, settings.font_size
    ));

    match std::fs::write(&path, source) {
        Ok(()) => println!("[Settings] Saved: {}", path.display()),
        Err(error) => eprintln!("[Settings] Save error: {error}"),
    }
}

pub fn max_scroll(height: usize) -> f32 {
    let visible = height.saturating_sub(HEADER_HEIGHT) as f32;

    (BODY_HEIGHT - visible).max(0.0)
}

pub fn scroll(engine: &mut Engine, delta: f32, height: usize) -> bool {
    let old = engine.chrome.panel_scroll;

    engine.chrome.panel_scroll = (old + delta).clamp(0.0, max_scroll(height));

    old != engine.chrome.panel_scroll
}

fn action_at(engine: &Engine, x: f32, y: f32, width: usize) -> Option<Action> {
    let panel_width = PANEL_WIDTH.min(width);
    let left = width.saturating_sub(panel_width) as f32;
    let x = x - left;
    let w = panel_width as f32;

    if x < 0.0 {
        return Some(Action::Close);
    }

    if contains(x, y, w - 50.0, 15.0, 34.0, 34.0) {
        return Some(Action::Close);
    }

    if y < HEADER_HEIGHT as f32 {
        return None;
    }

    let y = y - HEADER_HEIGHT as f32 + engine.chrome.panel_scroll;

    for index in 0..THEMES.len() {
        let top = 44.0 + index as f32 * 36.0;

        if contains(x, y, 18.0, top, w - 36.0, 32.0) {
            return Some(Action::Theme(index));
        }
    }

    for index in 0..ACCENTS.len() {
        let step = (w - 44.0) / 8.0;
        let left = 22.0 + index as f32 * step;

        if contains(x, y, left, 337.0, 28.0, 28.0) {
            return Some(Action::Accent(index));
        }
    }

    for (top, minus, plus) in [
        (405.0, Action::Font(-1), Action::Font(1)),
        (455.0, Action::Radius(-2), Action::Radius(2)),
    ] {
        if contains(x, y, w - 142.0, top, 32.0, 32.0) {
            return Some(minus);
        }

        if contains(x, y, w - 50.0, top, 32.0, 32.0) {
            return Some(plus);
        }
    }

    if contains(x, y, 18.0, 519.0, w - 36.0, 42.0) {
        return Some(Action::Reset);
    }

    None
}

pub fn pointer(engine: &Engine, x: f32, y: f32, width: usize) -> bool {
    action_at(engine, x, y, width).is_some()
}

pub fn click(engine: &mut Engine, x: f32, y: f32, width: usize) -> bool {
    let Some(action) = action_at(engine, x, y, width) else {
        return false;
    };

    match action {
        Action::Close => {
            engine.close_settings();
            return true;
        }

        Action::Theme(index) => {
            engine.chrome.settings.preset = index;

            println!("[Settings] Theme: {}", THEMES[index]);
        }

        Action::Accent(index) => {
            engine.chrome.settings.accent = Some(rgb(ACCENTS[index]));

            println!("[Settings] Accent: #{:06X}", ACCENTS[index]);
        }

        Action::Font(delta) => {
            let size = engine.chrome.settings.font_size as i32;

            engine.chrome.settings.font_size = (size + delta).clamp(11, 17) as _;
        }

        Action::Radius(delta) => {
            let radius = engine.chrome.settings.radius as i32;

            engine.chrome.settings.radius = (radius + delta).clamp(0, 16) as _;
        }

        Action::Reset => {
            let defaults = mandarin_chrome::Settings::default();

            engine.chrome.settings.preset = defaults.preset;
            engine.chrome.settings.accent = defaults.accent;
            engine.chrome.settings.radius = defaults.radius;
            engine.chrome.settings.font_size = defaults.font_size;
        }
    }

    engine.refresh_ui();
    save(engine);

    true
}

pub fn apply_toolbar_palette(engine: &Engine, buffer: &mut [u32], width: usize, height: usize) {
    use crate::ui::theme::*;

    let palette = &engine.chrome.palette;

    let colors = [
        (BACKGROUND, pixel(palette.frame)),
        (TOOLBAR, pixel(palette.toolbar)),
        (TOOLBAR_BUTTON, pixel(palette.tab)),
        (
            TOOLBAR_BUTTON_HOVER,
            pixel(mix(palette.toolbar, palette.accent, 0.20)),
        ),
        (ADDRESS_BAR, pixel(palette.omnibox)),
        (ACCENT, pixel(palette.accent)),
        (BORDER, pixel(palette.border)),
        (TEXT, pixel(palette.omnibox_text)),
        (TEXT_MUTED, pixel(palette.hint)),
    ];

    let length = width
        .saturating_mul(height.min(TOOLBAR_HEIGHT))
        .min(buffer.len());

    for value in &mut buffer[..length] {
        if let Some((_, replacement)) = colors.iter().find(|(original, _)| *original == *value) {
            *value = *replacement;
        }
    }
}

pub fn render(engine: &mut Engine, buffer: &mut [u32], width: usize, height: usize) {
    if !engine.settings_open() || width == 0 || height == 0 {
        return;
    }

    let panel_width = PANEL_WIDTH.min(width);
    let panel_left = width - panel_width;
    let header_height = HEADER_HEIGHT.min(height);
    let body_height = height - header_height;

    engine.chrome.panel_scroll = engine.chrome.panel_scroll.clamp(0.0, max_scroll(height));

    let scroll = engine.chrome.panel_scroll;

    let palette = &engine.chrome.palette;
    let background = palette.panel;
    let foreground = palette.panel_text;
    let accent = palette.accent;
    let border = palette.border;

    let muted = mix(foreground, background, 0.35);
    let control = mix(background, foreground, 0.08);
    let selected = mix(background, accent, 0.20);

    let radius = engine.chrome.settings.radius as f32;
    let font_size = engine.chrome.settings.font_size as f32;

    let w = panel_width as f32;

    for row in buffer.chunks_mut(width).take(height) {
        for value in row.iter_mut().take(panel_left) {
            let r = ((*value >> 16) & 255) * 145 / 255;
            let g = ((*value >> 8) & 255) * 145 / 255;
            let b = (*value & 255) * 145 / 255;

            *value = (r << 16) | (g << 8) | b;
        }
    }

    let mut header = DisplayList::default();

    text(&mut header, "Настройки", 20.0, 39.0, 21.0, foreground, true);

    rect(&mut header, w - 50.0, 15.0, 34.0, 34.0, control, radius);

    text(&mut header, "×", w - 41.0, 39.0, 23.0, foreground, false);

    rect(
        &mut header,
        0.0,
        header_height as f32 - 1.0,
        w,
        1.0,
        border,
        0.0,
    );

    let header_pixels = engine.graphics.render(
        &header,
        panel_width as u32,
        header_height as u32,
        pixel(background),
    );

    for y in 0..header_height {
        let source = y * panel_width;
        let destination = y * width + panel_left;

        if let (Some(src), Some(dst)) = (
            header_pixels.get(source..source + panel_width),
            buffer.get_mut(destination..destination + panel_width),
        ) {
            dst.copy_from_slice(src);
        }
    }

    if body_height == 0 {
        return;
    }

    let mut body = DisplayList::default();

    let sy = |y: f32| y - scroll;

    text(
        &mut body,
        "ЦВЕТОВАЯ ТЕМА",
        22.0,
        sy(27.0),
        12.0,
        muted,
        true,
    );

    for (index, name) in THEMES.iter().enumerate() {
        let top = sy(44.0 + index as f32 * 36.0);

        let active = engine.chrome.settings.preset == index;

        rect(
            &mut body,
            18.0,
            top,
            w - 36.0,
            32.0,
            if active { selected } else { control },
            radius,
        );

        text(
            &mut body,
            name,
            32.0,
            top + 21.0,
            font_size,
            if active { accent } else { foreground },
            active,
        );

        if active {
            rect(&mut body, w - 43.0, top + 11.0, 10.0, 10.0, accent, 5.0);
        }
    }

    text(
        &mut body,
        "АКЦЕНТНЫЙ ЦВЕТ",
        22.0,
        sy(319.0),
        12.0,
        muted,
        true,
    );

    for (index, value) in ACCENTS.iter().enumerate() {
        let step = (w - 44.0) / 8.0;
        let left = 22.0 + index as f32 * step;

        if pixel(accent) == *value {
            rect(
                &mut body,
                left - 3.0,
                sy(334.0),
                34.0,
                34.0,
                foreground,
                17.0,
            );

            rect(
                &mut body,
                left - 1.0,
                sy(336.0),
                30.0,
                30.0,
                background,
                15.0,
            );
        }

        rect(&mut body, left, sy(337.0), 28.0, 28.0, rgb(*value), 14.0);
    }

    rect(&mut body, 18.0, sy(385.0), w - 36.0, 1.0, border, 0.0);

    for (label, value, top) in [
        (
            "Размер текста",
            format!("{} px", engine.chrome.settings.font_size),
            405.0,
        ),
        (
            "Скругление",
            format!("{} px", engine.chrome.settings.radius),
            455.0,
        ),
    ] {
        let top = sy(top);

        text(
            &mut body,
            label,
            22.0,
            top + 21.0,
            font_size,
            foreground,
            false,
        );

        rect(&mut body, w - 142.0, top, 32.0, 32.0, control, radius);

        rect(&mut body, w - 50.0, top, 32.0, 32.0, control, radius);

        text(
            &mut body,
            "−",
            w - 133.0,
            top + 22.0,
            19.0,
            foreground,
            false,
        );

        text(
            &mut body,
            "+",
            w - 41.0,
            top + 22.0,
            19.0,
            foreground,
            false,
        );

        text(
            &mut body,
            &value,
            w - 101.0,
            top + 21.0,
            13.0,
            foreground,
            false,
        );
    }

    rect(&mut body, 18.0, sy(519.0), w - 36.0, 42.0, selected, radius);

    text(
        &mut body,
        "Сбросить оформление",
        34.0,
        sy(546.0),
        font_size,
        accent,
        true,
    );

    text(
        &mut body,
        "Mandarin Browser 0.0.1",
        22.0,
        sy(591.0),
        12.0,
        muted,
        false,
    );

    let max_scroll = max_scroll(height);

    if max_scroll > 0.0 {
        let track = body_height as f32;

        let thumb = (track * track / BODY_HEIGHT).max(24.0).min(track);

        let top = (track - thumb) * scroll / max_scroll;

        rect(&mut body, w - 6.0, top, 3.0, thumb, muted, 1.5);
    }

    let body_pixels = engine.graphics.render(
        &body,
        panel_width as u32,
        body_height as u32,
        pixel(background),
    );

    for y in 0..body_height {
        let source = y * panel_width;
        let destination = (header_height + y) * width + panel_left;

        if let (Some(src), Some(dst)) = (
            body_pixels.get(source..source + panel_width),
            buffer.get_mut(destination..destination + panel_width),
        ) {
            dst.copy_from_slice(src);
        }
    }

    for y in 0..height {
        if let Some(value) = buffer.get_mut(y * width + panel_left) {
            *value = pixel(border);
        }
    }
}

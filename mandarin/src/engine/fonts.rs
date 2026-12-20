use argus_gfx::Font;
use std::env;
use std::fs;
use std::path::PathBuf;

use crate::graphics::fonts::FontManager;

pub fn font_directory() -> PathBuf {
    env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts")
}

pub fn load_font() -> Result<(Font, FontManager), String> {
    let directory = font_directory();

    let candidates = [
        [
            "segoeui.ttf",
            "segoeuib.ttf",
            "segoeuii.ttf",
            "segoeuiz.ttf",
        ],
        ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"],
        [
            "calibri.ttf",
            "calibrib.ttf",
            "calibrii.ttf",
            "calibriz.ttf",
        ],
        ["tahoma.ttf", "tahomabd.ttf", "", ""],
    ];

    for family in candidates {
        let path = directory.join(family[0]);

        let Ok(bytes) = fs::read(&path) else {
            continue;
        };

        let Ok(mut font) = Font::from_bytes(bytes.clone()) else {
            continue;
        };

        let Ok(manager) = FontManager::new(directory.clone(), family, bytes) else {
            continue;
        };

        if let Ok(bytes) = fs::read(directory.join("consola.ttf")) {
            font = font.with_monospace(bytes);
        }

        println!("[Fonts] Primary: {}", family[0]);
        println!("[Fonts] Registered faces: {}", manager.registered_count());
        println!("[Fonts] Loaded faces: {}", manager.loaded_count());
        println!("[Fonts] Lazy loading enabled");

        return Ok((font, manager));
    }

    Err(String::from("No supported system font found"))
}

use fontdue::{Font, FontSettings};

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontId {
    Regular,
    Bold,
    Italic,
    BoldItalic,
    MonoRegular,
    MonoBold,
    MonoItalic,
    MonoBoldItalic,
    Symbol,
    Emoji,
    Chinese,
    Japanese,
    Korean,
}

impl FontId {
    fn index(self) -> usize {
        self as usize
    }
}

struct FontFace {
    name: &'static str,
    path: PathBuf,
    available: bool,
    requested: AtomicBool,
    font: OnceLock<Option<Font>>,
}

impl FontFace {
    fn new(directory: &Path, name: &'static str) -> Self {
        let path = directory.join(name);
        let available = !name.is_empty() && path.is_file();

        Self {
            name,
            path,
            available,
            requested: AtomicBool::new(false),
            font: OnceLock::new(),
        }
    }

    fn load(&self) {
        if !self.available {
            return;
        }

        self.font.get_or_init(|| {
            let start = Instant::now();

            let bytes = match fs::read(&self.path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    eprintln!(
                        "[FontWorker] Failed to read {}: {}",
                        self.name, error
                    );

                    return None;
                }
            };

            let read_time =
                start.elapsed().as_secs_f64() * 1000.0;

            let file_size = bytes.len();

            let parse_start = Instant::now();

            let settings = FontSettings {
                collection_index: 0,
                ..FontSettings::default()
            };

            match Font::from_bytes(bytes, settings) {
                Ok(font) => {
                    let parse_time =
                        parse_start.elapsed().as_secs_f64() * 1000.0;

                    let total_time =
                        start.elapsed().as_secs_f64() * 1000.0;

                    println!(
                        "[FontWorker] {} | {:.2} MiB | Read {:.2} ms | Parse {:.2} ms | Total {:.2} ms",
                        self.name,
                        file_size as f64 / 1048576.0,
                        read_time,
                        parse_time,
                        total_time
                    );

                    Some(font)
                }
                Err(error) => {
                    eprintln!(
                        "[FontWorker] Failed to parse {}: {}",
                        self.name, error
                    );

                    None
                }
            }
        });
    }

    fn get(&self) -> Option<&Font> {
        self.font.get()?.as_ref()
    }

    fn is_loaded(&self) -> bool {
        matches!(self.font.get(), Some(Some(_)))
    }

    fn is_pending(&self) -> bool {
        self.available && self.font.get().is_none()
    }
}

pub struct ResolvedFont<'a> {
    pub id: FontId,
    pub font: &'a Font,
}

type RedrawCallback = Arc<dyn Fn() + Send + Sync + 'static>;

pub struct FontManager {
    faces: Arc<Vec<FontFace>>,
    sender: Sender<FontId>,
    changed: Arc<AtomicBool>,
    redraw: Arc<OnceLock<RedrawCallback>>,
    active_faces: AtomicUsize,
}

impl FontManager {
    pub fn new(
        directory: PathBuf,
        primary: [&'static str; 4],
        bytes: Vec<u8>,
    ) -> Result<Self, String> {
        let regular =
            Font::from_bytes(bytes, FontSettings::default()).map_err(|error| error.to_string())?;

        let names = [
            primary[0],
            primary[1],
            primary[2],
            primary[3],
            "consola.ttf",
            "consolab.ttf",
            "consolai.ttf",
            "consolaz.ttf",
            "seguisym.ttf",
            "seguiemj.ttf",
            "msyh.ttc",
            "YuGothR.ttc",
            "malgun.ttf",
        ];

        let mut faces: Vec<FontFace> = names
            .into_iter()
            .map(|name| FontFace::new(&directory, name))
            .collect();

        let primary_face = &mut faces[FontId::Regular.index()];

        primary_face.available = true;

        primary_face.requested.store(true, Ordering::Release);

        let _ = primary_face.font.set(Some(regular));

        let faces = Arc::new(faces);

        let changed = Arc::new(AtomicBool::new(false));

        let redraw: Arc<OnceLock<RedrawCallback>> = Arc::new(OnceLock::new());

        let (sender, receiver) = mpsc::channel::<FontId>();

        let worker_faces = Arc::clone(&faces);
        let worker_changed = Arc::clone(&changed);
        let worker_redraw = Arc::clone(&redraw);

        thread::Builder::new()
            .name(String::from("Mandarin Font Worker"))
            .spawn(move || {
                println!("[FontWorker] Started");

                while let Ok(id) = receiver.recv() {
                    let Some(face) = worker_faces.get(id.index()) else {
                        continue;
                    };

                    face.load();

                    worker_changed.store(true, Ordering::Release);

                    if let Some(callback) = worker_redraw.get() {
                        callback();
                    }
                }
            })
            .map_err(|error| error.to_string())?;

        Ok(Self {
            faces,
            sender,
            changed,
            redraw,
            active_faces: AtomicUsize::new(1usize << FontId::Regular.index()),
        })
    }

    pub fn set_redraw_callback<F>(&self, callback: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        let _ = self.redraw.set(Arc::new(callback));

        if self.changed.load(Ordering::Acquire) {
            if let Some(callback) = self.redraw.get() {
                callback();
            }
        }
    }

    pub fn take_changed(&self) -> bool {
        if !self.changed.swap(false, Ordering::AcqRel) {
            return false;
        }

        let mut mask = 0usize;

        for (index, face) in self.faces.iter().enumerate() {
            if face.is_loaded() {
                mask |= 1usize << index;
            }
        }

        self.active_faces.store(mask, Ordering::Release);

        true
    }

    pub fn registered_count(&self) -> usize {
        self.faces.iter().filter(|face| face.available).count()
    }

    pub fn loaded_count(&self) -> usize {
        self.faces.iter().filter(|face| face.is_loaded()).count()
    }

    fn request(&self, id: FontId) {
        let Some(face) = self.faces.get(id.index()) else {
            return;
        };

        if !face.is_pending() {
            return;
        }

        if face
            .requested
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            if self.sender.send(id).is_err() {
                face.requested.store(false, Ordering::Release);
            }
        }
    }

    fn get(&self, id: FontId) -> Option<&Font> {
        let mask = self.active_faces.load(Ordering::Acquire);

        if mask & (1usize << id.index()) == 0 {
            return None;
        }

        self.faces.get(id.index())?.get()
    }

    fn primary(&self) -> ResolvedFont<'_> {
        ResolvedFont {
            id: FontId::Regular,
            font: self.get(FontId::Regular).expect("Primary font is missing"),
        }
    }

    fn supports(&self, id: FontId, character: char) -> Option<ResolvedFont<'_>> {
        let font = self.get(id)?;

        if font.lookup_glyph_index(character) == 0 {
            return None;
        }

        Some(ResolvedFont { id, font })
    }

    fn preferred(font_key: u32, bold: bool, italic: bool) -> FontId {
        match (font_key == 1, bold, italic) {
            (false, false, false) => FontId::Regular,
            (false, true, false) => FontId::Bold,
            (false, false, true) => FontId::Italic,
            (false, true, true) => FontId::BoldItalic,
            (true, false, false) => FontId::MonoRegular,
            (true, true, false) => FontId::MonoBold,
            (true, false, true) => FontId::MonoItalic,
            (true, true, true) => FontId::MonoBoldItalic,
        }
    }

    pub fn resolve(
        &self,
        character: char,
        font_key: u32,
        bold: bool,
        italic: bool,
    ) -> ResolvedFont<'_> {
        let preferred = Self::preferred(font_key, bold, italic);

        if let Some(font) = self.supports(preferred, character) {
            return font;
        }

        self.request(preferred);

        if font_key == 1 && preferred != FontId::MonoRegular {
            if let Some(font) = self.supports(FontId::MonoRegular, character) {
                return font;
            }

            self.request(FontId::MonoRegular);
        }

        if preferred != FontId::Regular {
            if let Some(font) = self.supports(FontId::Regular, character) {
                return font;
            }
        }

        let fallback: &[FontId] = match character as u32 {
            0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => {
                &[FontId::Japanese, FontId::Chinese, FontId::Korean]
            }

            0x1100..=0x11FF
            | 0x3130..=0x318F
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7AF
            | 0xD7B0..=0xD7FF => &[FontId::Korean, FontId::Japanese, FontId::Chinese],

            0x2E80..=0x2FFF
            | 0x3000..=0x303F
            | 0x3100..=0x312F
            | 0x31A0..=0x31BF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE1F
            | 0xFE30..=0xFE4F
            | 0xFF01..=0xFF65
            | 0xFFE0..=0xFFEE
            | 0x20000..=0x323AF => &[FontId::Chinese, FontId::Japanese, FontId::Korean],

            0x1F000..=0x1FAFF => &[FontId::Emoji, FontId::Symbol],

            _ => &[FontId::Symbol, FontId::Emoji],
        };

        for &id in fallback {
            if let Some(font) = self.supports(id, character) {
                return font;
            }

            if let Some(face) = self.faces.get(id.index()) {
                if face.is_pending() {
                    self.request(id);
                    break;
                }
            }
        }

        self.primary()
    }
}

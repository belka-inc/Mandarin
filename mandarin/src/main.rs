mod engine;
mod graphics;
mod typography;
mod ui;

use engine::{AppEvent, Engine, Hover};
use ui::scrollbar;
use ui::theme::*;

use std::num::NonZeroU32;
use std::sync::Arc;
use winit::keyboard::{KeyCode, PhysicalKey};

use softbuffer::{Context, Surface};

use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key, ModifiersState, NamedKey},
    window::{CursorIcon, Fullscreen, Window, WindowId},
};

#[derive(Default)]
struct Mandarin {
    window: Option<Arc<Window>>,
    surface: Option<Surface<Arc<Window>, Arc<Window>>>,
    engine: Option<Engine>,
    proxy: Option<EventLoopProxy<AppEvent>>,
    initial_url: Option<String>,
    cursor: (f64, f64),
    modifiers: ModifiersState,
}

impl Mandarin {
    fn render(&mut self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };

        let Some(surface) = self.surface.as_mut() else {
            return;
        };

        let Some(engine) = self.engine.as_mut() else {
            return;
        };

        let size = window.inner_size();

        let Some(width) = NonZeroU32::new(size.width) else {
            return;
        };

        let Some(height) = NonZeroU32::new(size.height) else {
            return;
        };

        let w = size.width as usize;
        let h = size.height as usize;

        engine.resize_ui(size.width, size.height);
        let viewport_height = h.saturating_sub(TOOLBAR_HEIGHT);

        let pixels = engine.render(size.width, viewport_height as u32, BACKGROUND);

        surface.resize(width, height).unwrap();

        let mut buffer = surface.buffer_mut().unwrap();

        buffer.fill(BACKGROUND);

        let offset = TOOLBAR_HEIGHT * w;

        if let Some(destination) = buffer.get_mut(offset..) {
            if destination.len() == pixels.len() {
                destination.copy_from_slice(pixels);
            }
        }

        engine.render_toolbar(&mut buffer, w, h);

        scrollbar::render(&mut buffer, w, h, &engine.scroll);

        ui::settings_panel::apply_toolbar_palette(engine, &mut buffer, w, h);
        ui::settings_panel::render(engine, &mut buffer, w, h);
        window.pre_present_notify();

        buffer.present().unwrap();
    }

    fn redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn update_cursor_icon(&self) {
        let (Some(window), Some(engine)) = (self.window.as_ref(), self.engine.as_ref()) else {
            return;
        };

        if engine.settings_open() {
            let pointer = ui::settings_panel::pointer(
                engine,
                self.cursor.0 as f32,
                self.cursor.1 as f32,
                window.inner_size().width as usize,
            );

            window.set_cursor(if pointer {
                CursorIcon::Pointer
            } else {
                CursorIcon::Default
            });

            return;
        }

        let icon = match engine.cursor(self.cursor.0 as f32, self.cursor.1 as f32) {
            Hover::Link => CursorIcon::Pointer,
            Hover::Text => CursorIcon::Text,
            Hover::None => CursorIcon::Default,
        };

        window.set_cursor(icon);
    }

    fn scroll(&mut self, delta: f32) {
        let Some(engine) = self.engine.as_mut() else {
            return;
        };

        if engine.scroll_by(delta) {
            self.redraw();
        }
    }

    fn keyboard(&mut self, key: Key, repeat: bool) {
        if key == Key::Named(NamedKey::F11) && !repeat {
            if let Some(window) = &self.window {
                if window.fullscreen().is_some() {
                    window.set_fullscreen(None);
                } else {
                    window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                }
            }

            return;
        }

        let ctrl = self.modifiers.control_key();
        let alt = self.modifiers.alt_key();

        let Some(engine) = self.engine.as_mut() else {
            return;
        };

        let changed = engine.key(&key, ctrl, alt, self.modifiers.shift_key(), repeat);

        if changed {
            self.redraw();
        }
    }

    fn click(&mut self, button: MouseButton) {
        let (x, y) = (self.cursor.0 as f32, self.cursor.1 as f32);

        let Some(engine) = self.engine.as_mut() else {
            return;
        };

        if engine.settings_open() {
            let width = self
                .window
                .as_ref()
                .map(|window| window.inner_size().width as usize)
                .unwrap_or(1280);

            if button == MouseButton::Left {
                ui::settings_panel::click(engine, x, y, width);
                self.redraw();
            }

            self.update_cursor_icon();
            return;
        }

        let changed = match button {
            MouseButton::Left => engine.mouse_click(x, y),
            MouseButton::Middle => engine.middle_click(x, y),
            MouseButton::Back => engine.back(),
            MouseButton::Forward => engine.forward(),
            _ => false,
        };

        if changed {
            self.redraw();
        }

        self.update_cursor_icon();
    }
}

impl ApplicationHandler<AppEvent> for Mandarin {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title("Mandarin Browser")
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(640.0, 400.0));

        let window = Arc::new(event_loop.create_window(attributes).unwrap());

        let context = Context::new(window.clone()).unwrap();

        let surface = Surface::new(&context, window.clone()).unwrap();

        let mut engine = match Engine::new(self.proxy.clone()) {
            Ok(engine) => engine,
            Err(error) => {
                eprintln!("[Mandarin] {error}");
                event_loop.exit();
                return;
            }
        };

        ui::settings_panel::load(&mut engine);

        let initial_size = window.inner_size();
        engine.resize_ui(initial_size.width, initial_size.height);

        if std::env::args().any(|arg| arg == "--settings") {
            engine.toggle_settings();
        }

        if let Some(url) = self.initial_url.take() {
            engine.navigate(&url);
        }

        if std::env::args().any(|arg| arg == "--benchmark") {
            engine::benchmark::run(&engine.page.document, &engine.font, 1280, 712);
        }

        let redraw_window = Arc::downgrade(&window);

        engine.graphics.set_font_redraw_callback(move || {
            if let Some(window) = redraw_window.upgrade() {
                window.request_redraw();
            }
        });

        self.window = Some(window);
        self.surface = Some(surface);
        self.engine = Some(engine);

        println!("[Mandarin] Window initialized");
        println!("[Mandarin] Renderer initialized");
        println!("[Mandarin] Ready");

        self.redraw();
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: AppEvent) {
        let AppEvent::Navigation { generation, result } = event;

        let changed = self
            .engine
            .as_mut()
            .is_some_and(|engine| engine.handle_event(generation, result));

        if changed {
            self.redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                println!("[Mandarin] Shutting down");

                event_loop.exit();
            }

            WindowEvent::RedrawRequested => {
                self.render();
            }

            WindowEvent::Resized(_) => {
                self.redraw();
            }

            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);

                if self.engine.as_ref().is_some_and(Engine::settings_open) {
                    self.update_cursor_icon();
                    return;
                }

                let changed = self
                    .engine
                    .as_mut()
                    .is_some_and(|engine| engine.hover_moved(position.x as f32, position.y as f32));

                self.update_cursor_icon();

                if changed {
                    self.redraw();
                }
            }

            WindowEvent::CursorLeft { .. } => {
                let changed = self
                    .engine
                    .as_mut()
                    .is_some_and(|engine| engine.hover_moved(-1.0, -1.0));

                if changed {
                    self.redraw();
                }
            }

            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                self.click(button);
            }

            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(engine) = self.engine.as_mut() {
                    if engine.settings_open() {
                        let distance = match delta {
                            MouseScrollDelta::LineDelta(_, y) => -y * 48.0,
                            MouseScrollDelta::PixelDelta(position) => -position.y as f32,
                        };

                        let height = self
                            .window
                            .as_ref()
                            .map(|window| window.inner_size().height as usize)
                            .unwrap_or(800);

                        if ui::settings_panel::scroll(engine, distance, height) {
                            self.redraw();
                        }

                        return;
                    }
                }

                if self.cursor.1 < TOOLBAR_HEIGHT as f64 {
                    return;
                }

                let distance = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 48.0,

                    MouseScrollDelta::PixelDelta(position) => -position.y as f32,
                };

                self.scroll(distance);
            }

            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }

                let settings_shortcut = self.modifiers.control_key()
                    && !self.modifiers.alt_key()
                    && !self.modifiers.shift_key()
                    && event.physical_key == PhysicalKey::Code(KeyCode::Comma);

                if settings_shortcut {
                    if !event.repeat {
                        if let Some(engine) = self.engine.as_mut() {
                            engine.toggle_settings();

                            println!(
                                "[Settings] {}",
                                if engine.settings_open() {
                                    "Opened"
                                } else {
                                    "Closed"
                                }
                            );
                        }

                        self.redraw();
                        self.update_cursor_icon();
                    }

                    return;
                }

                if event.logical_key == Key::Named(NamedKey::F11) {
                    self.keyboard(event.logical_key, event.repeat);
                    return;
                }

                if let Some(engine) = self.engine.as_mut() {
                    if engine.settings_open() {
                        let height = self
                            .window
                            .as_ref()
                            .map(|window| window.inner_size().height as usize)
                            .unwrap_or(800);

                        match event.logical_key {
                            Key::Named(NamedKey::Escape) => {
                                engine.close_settings();
                            }

                            Key::Named(NamedKey::ArrowDown) => {
                                ui::settings_panel::scroll(engine, 42.0, height);
                            }

                            Key::Named(NamedKey::ArrowUp) => {
                                ui::settings_panel::scroll(engine, -42.0, height);
                            }

                            Key::Named(NamedKey::PageDown) => {
                                ui::settings_panel::scroll(engine, 240.0, height);
                            }

                            Key::Named(NamedKey::PageUp) => {
                                ui::settings_panel::scroll(engine, -240.0, height);
                            }

                            Key::Named(NamedKey::Home) => {
                                engine.chrome.panel_scroll = 0.0;
                            }

                            Key::Named(NamedKey::End) => {
                                engine.chrome.panel_scroll = ui::settings_panel::max_scroll(height);
                            }

                            _ => {}
                        }

                        self.redraw();
                        self.update_cursor_icon();

                        return;
                    }
                }

                // Ctrl-сочетания берём по физической клавише, чтобы они
                // работали и в русской раскладке (Ctrl+V там даёт «м»).
                let latin = match event.physical_key {
                    PhysicalKey::Code(code) if self.modifiers.control_key() => match code {
                        KeyCode::KeyA => Some("a"),
                        KeyCode::KeyL => Some("l"),
                        KeyCode::KeyR => Some("r"),
                        KeyCode::KeyT => Some("t"),
                        KeyCode::KeyV => Some("v"),
                        KeyCode::KeyW => Some("w"),
                        _ => None,
                    },
                    _ => None,
                };
                let key = latin.map_or(event.logical_key, |c| Key::Character(c.into()));

                self.keyboard(key, event.repeat);
            }

            WindowEvent::Ime(Ime::Commit(text)) => {
                if self.engine.as_ref().is_some_and(Engine::settings_open) {
                    return;
                }
                if let Some(engine) = self.engine.as_mut() {
                    if engine.type_str(&text) {
                        self.redraw();
                    }
                }
            }

            _ => {}
        }
    }
}

/// The value of `--name=value` (or `None` for the flag `--name`).
fn arg_value(args: &[String], name: &str) -> Option<String> {
    let prefix = format!("{name}=");

    args.iter().rev().find_map(|arg| {
        if let Some(value) = arg.strip_prefix(&prefix) {
            return Some(value.to_string());
        }

        if arg == name {
            return Some(String::new());
        }

        None
    })
}

/// Headless rendering: `--dump-page=out.ppm [--url=...] [--width=...] [--height=...]`
/// writes one full frame (toolbar + page) without opening a window.
fn dump_page(args: &[String], path: &str) {
    let width = arg_value(args, "--width")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1280)
        .max(1);
    let height = arg_value(args, "--height")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(800)
        .max(1);

    let mut engine = Engine::new(None).expect("Failed to initialize Argus");

    ui::settings_panel::load(&mut engine);
    engine.resize_ui(width, height);

    if args.iter().any(|arg| arg == "--settings") {
        engine.toggle_settings();
    }

    if let Some(url) = arg_value(args, "--url") {
        engine.navigate(&url);
    }

    let viewport = height.saturating_sub(TOOLBAR_HEIGHT as u32).max(1);

    let page = engine.render(width, viewport, BACKGROUND).to_vec();

    let mut buffer = vec![BACKGROUND; width as usize * height as usize];
    let offset = TOOLBAR_HEIGHT * width as usize;

    if let Some(destination) = buffer.get_mut(offset..) {
        if destination.len() == page.len() {
            destination.copy_from_slice(&page);
        }
    }

    engine.render_toolbar(&mut buffer, width as usize, height as usize);

    scrollbar::render(&mut buffer, width as usize, height as usize, &engine.scroll);

    ui::settings_panel::apply_toolbar_palette(
        &engine,
        &mut buffer,
        width as usize,
        height as usize,
    );

    ui::settings_panel::render(&mut engine, &mut buffer, width as usize, height as usize);

    let mut out = format!("P6\n{width} {height}\n255\n").into_bytes();

    for pixel in &buffer {
        out.extend_from_slice(&[
            ((pixel >> 16) & 255) as u8,
            ((pixel >> 8) & 255) as u8,
            (pixel & 255) as u8,
        ]);
    }

    std::fs::write(path, out).expect("Failed to write page dump");

    println!("[Mandarin] Dumped {} -> {path}", engine.page.url);
}

fn main() {
    println!("================================");

    println!("    Mandarin Browser v{}", env!("CARGO_PKG_VERSION"));

    println!("    Powered by Argus");
    println!("================================");

    let args: Vec<String> = std::env::args().collect();

    if let Some(path) = arg_value(&args, "--dump-page").filter(|path| !path.is_empty()) {
        dump_page(&args, &path);
        return;
    }

    let initial_url = arg_value(&args, "--url").filter(|url| !url.is_empty());

    let event_loop = EventLoop::<AppEvent>::with_user_event().build().unwrap();

    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = Mandarin {
        proxy: Some(event_loop.create_proxy()),
        initial_url,
        ..Mandarin::default()
    };

    event_loop.run_app(&mut app).unwrap();
}

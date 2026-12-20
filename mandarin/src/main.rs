mod engine;
mod graphics;
mod typography;
mod ui;

use engine::Engine;
use ui::scrollbar;
use ui::theme::*;
use ui::toolbar;

use std::num::NonZeroU32;
use std::sync::Arc;

use softbuffer::{Context, Surface};

use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Fullscreen, Window, WindowId},
};

#[derive(Default)]
struct Mandarin {
    window: Option<Arc<Window>>,
    surface: Option<Surface<Arc<Window>, Arc<Window>>>,
    engine: Option<Engine>,
    cursor_y: Option<f64>,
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

        toolbar::render(&mut buffer, w, h);

        scrollbar::render(&mut buffer, w, h, &engine.scroll);

        window.pre_present_notify();

        buffer.present().unwrap();
    }

    fn redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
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
        let Some(engine) = self.engine.as_mut() else {
            return;
        };

        let page_step = (engine.scroll.viewport_height * 0.9).max(1.0);

        let changed = match key {
            Key::Named(NamedKey::ArrowDown) => engine.scroll_by(48.0),

            Key::Named(NamedKey::ArrowUp) => engine.scroll_by(-48.0),

            Key::Named(NamedKey::PageDown) => engine.scroll_by(page_step),

            Key::Named(NamedKey::PageUp) => engine.scroll_by(-page_step),

            Key::Named(NamedKey::Space) => engine.scroll_by(page_step),

            Key::Named(NamedKey::Home) => engine.scroll_to(0.0),

            Key::Named(NamedKey::End) => {
                let bottom = engine.scroll.max_scroll();

                engine.scroll_to(bottom)
            }

            Key::Named(NamedKey::F5) if !repeat => {
                engine.reload();
                true
            }

            Key::Named(NamedKey::F6) if !repeat => {
                engine.open_tests();
                true
            }

            Key::Named(NamedKey::F7) if !repeat => {
                engine.open_new_tab();
                true
            }

            Key::Named(NamedKey::F11) if !repeat => {
                if let Some(window) = &self.window {
                    if window.fullscreen().is_some() {
                        window.set_fullscreen(None);
                    } else {
                        window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                    }
                }

                true
            }

            _ => false,
        };

        if changed {
            self.redraw();
        }
    }
}

impl ApplicationHandler for Mandarin {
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

        let engine = Engine::new().expect("Failed to initialize Argus");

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
                self.cursor_y = Some(position.y);
            }

            WindowEvent::CursorLeft { .. } => {
                self.cursor_y = None;
            }

            WindowEvent::MouseWheel { delta, .. } => {
                if self.cursor_y.is_some_and(|y| y < TOOLBAR_HEIGHT as f64) {
                    return;
                }

                let distance = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 48.0,

                    MouseScrollDelta::PixelDelta(position) => -position.y as f32,
                };

                self.scroll(distance);
            }

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    self.keyboard(event.logical_key, event.repeat);
                }
            }

            _ => {}
        }
    }
}

fn main() {
    println!("================================");

    println!("    Mandarin Browser v{}", env!("CARGO_PKG_VERSION"));

    println!("    Powered by Argus");
    println!("================================");

    let event_loop = EventLoop::new().unwrap();

    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = Mandarin::default();

    event_loop.run_app(&mut app).unwrap();
}

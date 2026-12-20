//! Browser chrome: everything around the page.
//!
//! Tab strip, toolbar, address bar, bookmarks bar, status bar and the settings
//! panel — plus the themes and layout options that make all of it customizable
//! (tab position, tab style, density, colors, corner radius, ...).
//!
//! The crate is deliberately free of OS and process code: [`Chrome`] is a state
//! machine (`Input` in, `Action`s out) that paints into an [`argus_gfx::DisplayList`].
//! The windowed shell in `argus-browser` executes the actions and rasterizes the
//! display lists, so all of the UI logic is unit-testable on any platform.

pub mod chrome;
pub mod color;
pub mod draw;
pub mod layout;
pub mod omnibox;
pub mod panel;
pub mod settings;
pub mod text;
pub mod theme;

pub use chrome::{Action, Chrome, Frame, Input, TabInfo, View};
pub use layout::{Layout, Rc};
pub use settings::Settings;
pub use text::{ApproxMetrics, TextMetrics};

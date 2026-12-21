pub const BACKGROUND: u32 = 0x00141418;
pub const TOOLBAR: u32 = 0x001E1E24;
pub const TOOLBAR_BUTTON: u32 = 0x0026262E;
pub const TOOLBAR_BUTTON_HOVER: u32 = 0x0032323C;
pub const ADDRESS_BAR: u32 = 0x002C2C34;
pub const ACCENT: u32 = 0x00FF8800;
pub const BORDER: u32 = 0x00383840;
pub const TEXT: u32 = 0x00E6E6EC;
pub const TEXT_MUTED: u32 = 0x007C7C8A;
pub const TEXT_DIM: u32 = 0x004A4A54;
pub const ERROR: u32 = 0x00FF6B6B;

/// Height of the tab strip at the top of the window.
pub const TAB_BAR_HEIGHT: usize = 32;
/// Height of the navigation row (buttons + address bar) below the tab strip.
pub const TOOLBAR_ROW_HEIGHT: usize = 52;
/// Total height of the browser chrome above the page.
pub const TOOLBAR_HEIGHT: usize = TAB_BAR_HEIGHT + TOOLBAR_ROW_HEIGHT;

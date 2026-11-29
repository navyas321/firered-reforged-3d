//! The menu look's colours and sizes as plain numbers, read by both programs (SETUP-new-look.md SL-9):
//! the game's ui_tokens.rs has the same values as Bevy colours (a game test checks they agree), and
//! Setup includes this file, so a change to the look reaches both. RGBA, 0 to 255.

/// Text.
pub const INK: [u8; 4] = [0x1E, 0x2A, 0x3A, 255];
/// Secondary text.
pub const INK_SOFT: [u8; 4] = [0x5D, 0x6C, 0x82, 255];
/// Cards and panels.
pub const PAPER: [u8; 4] = [0xFF, 0xFD, 0xF8, 255];
/// Quiet fills (a secondary button, a track).
pub const PAPER_2: [u8; 4] = [0xF2, 0xEC, 0xE1, 255];
/// The screen behind the cards, top and bottom of its gradient.
pub const SCREEN_TOP: [u8; 4] = [0xFF, 0xF7, 0xEA, 255];
pub const SCREEN_BOTTOM: [u8; 4] = [0xF6, 0xEC, 0xD9, 255];
/// Accents: flame (the main action), its light and dark ends.
pub const FLAME: [u8; 4] = [0xF0, 0x52, 0x2B, 255];
pub const FLAME_2: [u8; 4] = [0xFF, 0x7A, 0x3D, 255];
pub const FLAME_DARK: [u8; 4] = [0xC4, 0x3A, 0x17, 255];
/// OPTION's blue-grey, the BAG's green (done), refusal red (the game's HP_LOW).
pub const SLATE: [u8; 4] = [0x6B, 0x7A, 0x90, 255];
pub const LEAF: [u8; 4] = [0x35, 0xB3, 0x6A, 255];
pub const REFUSE: [u8; 4] = [0xE8, 0x4C, 0x3D, 255];
/// A bar's empty track; the prompt bar.
pub const TRACK: [u8; 4] = [0xD9, 0xD2, 0xC3, 255];
pub const BAR: [u8; 4] = [0x10, 0x16, 0x22, 253];
/// The soft shadow under a card.
pub const SHADOW_WARM: [u8; 4] = [60, 40, 10, 90];
/// A panel's corner radius (px at 720p).
pub const PANEL_RADIUS: f32 = 28.;

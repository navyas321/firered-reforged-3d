//! The menus' look in one place (BL-2961 design section 3; BL-2976 step L1): every colour, size, radius,
//! shadow and type style the menu parts use. Sizes are for a 720-high window: the HUD scale (display.rs)
//! scales them with the window, so they keep the 1280x720 layout at every size. Nothing else writes an
//! interface colour or size; `ui_parts.rs` and the menu screens take them from here (a test checks).
use bevy::prelude::*;

// ---- Colours ----------------------------------------------------------------------------------------

/// Text on light.
pub const INK: Color = Color::srgb_u8(0x1E, 0x2A, 0x3A);
/// Secondary text.
pub const INK_SOFT: Color = Color::srgb_u8(0x5D, 0x6C, 0x82);
/// Cards, panels, buttons.
pub const PAPER: Color = Color::srgb_u8(0xFF, 0xFD, 0xF8);
/// Unselected buttons inside a panel, icon discs.
pub const PAPER_2: Color = Color::srgb_u8(0xF2, 0xEC, 0xE1);
/// A card or chip over the dimmed game (paper at 96%).
pub const PAPER_SOFT: Color = Color::srgba_u8(0xFF, 0xFD, 0xF8, 245);
/// The game's accent; selection.
pub const FLAME: Color = Color::srgb_u8(0xF0, 0x52, 0x2B);
pub const FLAME_2: Color = Color::srgb_u8(0xFF, 0x7A, 0x3D);
pub const FLAME_DARK: Color = Color::srgb_u8(0xC4, 0x3A, 0x17);

// A battle's start (BL-3233) is drawn in FireRed's fire colours, one set for the rings, the smear and the versus shot's
// speed lines (owner, 2026-12-01: "red and orange or firered colors").
/// The deepest of them: the band behind the trainers' heads in the versus shot.
pub const START_DEEP_RED: Color = Color::srgb(0.78, 0.13, 0.10);
pub const START_FIRE_RED: Color = Color::srgb(0.92, 0.25, 0.14);
/// FireRed's fire-type orange (F08030).
pub const START_ORANGE: Color = Color::srgb(0.94, 0.50, 0.19);
/// The versus shot's dark ground (#220710) and the cream (#FFF4D6) a battle's start fills the screen with in place of pure white.
pub const START_EMBER: Color = Color::srgb(0.133, 0.027, 0.063);
pub const START_CREAM: Color = Color::srgb(1.0, 0.957, 0.839);
/// The hottest part, toward the white.
pub const START_WARM_LIGHT: Color = Color::srgb(1.00, 0.86, 0.55);
/// Bag; the experience bar.
pub const SKY: Color = Color::srgb_u8(0x2F, 0x8F, 0xE0);
pub const SKY_2: Color = Color::srgb_u8(0x56, 0xB0, 0xF5);
pub const SKY_DARK: Color = Color::srgb_u8(0x1F, 0x6F, 0xC0);
/// Pokédex.
pub const LEAF: Color = Color::srgb_u8(0x35, 0xB3, 0x6A);
/// Trainer Card; money.
pub const GOLD: Color = Color::srgb_u8(0xF2, 0xB0, 0x1E);
/// Save.
pub const TEAL: Color = Color::srgb_u8(0x17, 0xA7, 0xA0);
/// Options; disabled.
pub const SLATE: Color = Color::srgb_u8(0x6B, 0x7A, 0x90);
/// HP above half, half to a fifth, below a fifth (FireRed's thresholds).
pub const HP_OK: Color = Color::srgb_u8(0x43, 0xC9, 0x6A);
pub const HP_MID: Color = Color::srgb_u8(0xF3, 0xC0, 0x2D);
pub const HP_LOW: Color = Color::srgb_u8(0xE8, 0x4C, 0x3D);
/// The lighter top of each HP fill (the bars are drawn with a soft top-to-bottom gradient).
pub const HP_OK_TOP: Color = Color::srgb_u8(0x63, 0xE0, 0x85);
pub const HP_MID_TOP: Color = Color::srgb_u8(0xFF, 0xD8, 0x66);
pub const HP_LOW_TOP: Color = Color::srgb_u8(0xFF, 0x7B, 0x6B);
pub const EXP_TOP: Color = Color::srgb_u8(0x7C, 0xC4, 0xFF);
/// An empty bar's track.
pub const TRACK: Color = Color::srgb_u8(0xD9, 0xD2, 0xC3);
// Transparency: Bevy blends in linear light, the design's CSS in sRGB, so a dark overlay at the design's
// alpha `a` looks much lighter here. For a dark colour the same look needs alpha 1 - (1 - a)^2.2 (exact
// for black under a 2.2 curve); the tokens below carry that value, with the design's alpha named beside
// it, and a test keeps the two tied (`overlay_alpha`). The design's alphas are sRGB values and these are
// their conversions: do not set them back to the design's percentages.

/// The prompt bar (#101622; design 88%).
pub const BAR: Color = Color::srgba_u8(0x10, 0x16, 0x22, 253);
/// Over the game behind the start menu, left to right (design 72%, 52%, 50%).
pub const DIM_LEFT: Color = Color::srgba_u8(0x0E, 0x16, 0x26, 240);
pub const DIM_MID: Color = Color::srgba_u8(0x14, 0x1C, 0x2E, 204);
pub const DIM_RIGHT: Color = Color::srgba_u8(0x3C, 0x1A, 0x0E, 199);
/// Full screens' backdrop, top left to bottom right.
pub const SCREEN_TOP: Color = Color::srgb_u8(0xFF, 0xF7, 0xEA);
pub const SCREEN_BOTTOM: Color = Color::srgb_u8(0xF6, 0xEC, 0xD9);
/// A fainted card, its disc, and its text.
pub const FAINTED: Color = Color::srgb_u8(0xE6, 0xE1, 0xD8);
pub const FAINTED_DISC: Color = Color::srgb_u8(0xCF, 0xC9, 0xBD);
pub const FAINTED_INK: Color = Color::srgb_u8(0x6B, 0x74, 0x84);
/// The portrait disc's radial light (centre, middle, edge).
pub const DISC_LIGHT: Color = Color::WHITE;
pub const DISC_MID: Color = Color::srgb_u8(0xFF, 0xE3, 0xC9);
pub const DISC_EDGE: Color = Color::srgb_u8(0xFF, 0xD0, 0xA8);
/// The big disc's ground shadow (design 22%).
pub const GROUND_SHADOW: Color = Color::srgba_u8(120, 60, 10, 107);
/// Text and glyphs on an accent or on the prompt bar.
pub const ON_ACCENT: Color = Color::WHITE;
/// The pipeline warm-up node (ui_parts::warm): one pixel, all but transparent.
pub const WARM_SIZE: f32 = 1.;
pub const WARM_COLOUR: Color = Color::srgba(0., 0., 0., 0.004);
/// A picture drawn as it is (no tint), and nothing at all.
pub const UNTINTED: Color = Color::WHITE;
pub const CLEAR: Color = Color::NONE;
/// The tabs' unselected pill (white at 22%).
pub const PILL: Color = Color::srgba_u8(255, 255, 255, 56);
/// Shadows: under a card or button on the dimmed game (design 28%), under a panel on a light screen
/// (design 18%).
pub const SHADOW_DARK: Color = Color::srgba_u8(0, 0, 0, 131);
pub const SHADOW_WARM: Color = Color::srgba_u8(60, 40, 10, 90);
/// The status badge (BL-3224): FireRed's own status icons, read from the pret decompilation's
/// graphics/interface/status_icons.png (the party menu's) and graphics/summary_screen/status_ailment_icons.png (the
/// summary's): the two sheets hold the same sixteen colours, and each icon is 32 by 8 pixels with its fill, its lighter
/// edge (the highlight row) and white letters. The battle box's own palette (src/battle_interface.c, sStatusIconColors)
/// holds the same five fills. Bad poison is the PSN icon in FireRed (STATUS1_PSN_ANY), and a fainted one is the FNT icon
/// (the summary sheet's seventh row).
/// PSN: fill palette index 4, edge index 5.
pub const STATUS_PSN: Color = Color::srgb_u8(0xC5, 0x62, 0xC5);
pub const STATUS_PSN_EDGE: Color = Color::srgb_u8(0xCD, 0x83, 0xCD);
/// PAR: fill index 6, edge index 7.
pub const STATUS_PAR: Color = Color::srgb_u8(0xBD, 0xBD, 0x18);
pub const STATUS_PAR_EDGE: Color = Color::srgb_u8(0xCD, 0xCD, 0x83);
/// SLP: fill index 8, edge index 9.
pub const STATUS_SLP: Color = Color::srgb_u8(0xA4, 0xA4, 0x8B);
pub const STATUS_SLP_EDGE: Color = Color::srgb_u8(0xB4, 0xB4, 0x94);
/// FRZ: fill index 10, edge index 11.
pub const STATUS_FRZ: Color = Color::srgb_u8(0x8B, 0xB4, 0xE6);
pub const STATUS_FRZ_EDGE: Color = Color::srgb_u8(0x9C, 0xC5, 0xF6);
/// BRN: fill index 12, edge index 13.
pub const STATUS_BRN: Color = Color::srgb_u8(0xE6, 0x73, 0x52);
pub const STATUS_BRN_EDGE: Color = Color::srgb_u8(0xFF, 0x8B, 0x6A);
/// FNT: fill index 14, edge index 15.
pub const STATUS_FNT: Color = Color::srgb_u8(0xB4, 0x20, 0x20);
pub const STATUS_FNT_EDGE: Color = Color::srgb_u8(0xC5, 0x4A, 0x31);
/// PKRS (JE-6): the party menu's and the Summary's POKeRUS tag, in a violet of its own beside FireRed's six.
pub const STATUS_PKRS: Color = Color::srgb_u8(0x7B, 0x4F, 0xB0);
pub const STATUS_PKRS_EDGE: Color = Color::srgb_u8(0x9A, 0x74, 0xC8);
/// The letters of every FireRed status icon (palette index 2).
pub const STATUS_LETTERS: Color = Color::srgb_u8(0xFF, 0xFF, 0xFF);
/// A soft dark shadow under the letters, as Let's Go's marks have, so white stays readable on the yellow and grey fills.
pub const STATUS_LETTERS_SHADOW: Color = Color::srgba_u8(0, 0, 0, 110);
/// The badge's shape is Let's Go's (read from bin/app/sick_icon: each mark is a 96 by 36 rounded tag, corners about 0.3
/// of the height, an edge about 0.08 of the height); its colours are FireRed's, above.
pub const BADGE_ASPECT: f32 = 96. / 36.;
pub const BADGE_RADIUS: f32 = 0.3;
pub const BADGE_EDGE: f32 = 0.08;
/// The letters' size in the badge, as a share of its height.
pub const BADGE_TEXT: f32 = 0.58;
/// The badge's height on a party card and in a battle box (its width is `BADGE_ASPECT` times that, whatever the word).
pub const CARD_BADGE_H: f32 = 22.;
pub const BATTLE_BADGE_H: f32 = 28.;
/// One line of the battle box's 22 px text: the badge is centred on it.
pub const BATTLE_BADGE_LINE: f32 = 26.4;
/// The team chooser's badge (a battle button's row).
pub const CHOOSER_BADGE_H: f32 = 22.;
/// Gender chips.
pub const MALE: Color = Color::srgb_u8(0x2F, 0x7F, 0xD6);
pub const FEMALE: Color = Color::srgb_u8(0xE0, 0x4F, 0x8A);

/// FireRed's types in its own order (NORMAL 0 to DARK 17; 9 is "???"), then Modern's FAIRY (18, MB-7), the chip colour
/// of each. Fire
/// (#F08030) is the design's; the build proposes the rest. A type whose colour is too light for white text
/// at chip size is written in ink instead (`type_text`).
pub const TYPE_COLOURS: [Color; 19] = [
    Color::srgb_u8(0xA8, 0xA8, 0x78), // NORMAL
    Color::srgb_u8(0xC0, 0x30, 0x28), // FIGHTING
    Color::srgb_u8(0xA8, 0x90, 0xF0), // FLYING
    Color::srgb_u8(0xA0, 0x40, 0xA0), // POISON
    Color::srgb_u8(0xE0, 0xC0, 0x68), // GROUND
    Color::srgb_u8(0xB8, 0xA0, 0x38), // ROCK
    Color::srgb_u8(0xA8, 0xB8, 0x20), // BUG
    Color::srgb_u8(0x70, 0x58, 0x98), // GHOST
    Color::srgb_u8(0xB8, 0xB8, 0xD0), // STEEL
    Color::srgb_u8(0x68, 0xA0, 0x90), // ???
    Color::srgb_u8(0xF0, 0x80, 0x30), // FIRE
    Color::srgb_u8(0x68, 0x90, 0xF0), // WATER
    Color::srgb_u8(0x78, 0xC8, 0x50), // GRASS
    Color::srgb_u8(0xF8, 0xD0, 0x30), // ELECTRIC
    Color::srgb_u8(0xF8, 0x58, 0x88), // PSYCHIC
    Color::srgb_u8(0x98, 0xD8, 0xD8), // ICE
    Color::srgb_u8(0x70, 0x38, 0xF8), // DRAGON
    Color::srgb_u8(0x70, 0x58, 0x48), // DARK
    Color::srgb_u8(0xEE, 0x99, 0xAC), // FAIRY (E-2b: Modern's types on the screens)
];
pub const TYPE_NAMES: [&str; 19] = [
    "NORMAL", "FIGHTING", "FLYING", "POISON", "GROUND", "ROCK", "BUG", "GHOST", "STEEL", "???", "FIRE", "WATER",
    "GRASS", "ELECTRIC", "PSYCHIC", "ICE", "DRAGON", "DARK", "FAIRY",
];

/// The screens' accents (U-7): the selection gradient's two ends and the header's dark start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Flame,
    Sky,
    Leaf,
    Gold,
    Teal,
    Slate,
    /// The boxes (design N-2).
    Violet,
}

impl Accent {
    pub const ALL: [Accent; 7] = [Accent::Flame, Accent::Sky, Accent::Leaf, Accent::Gold, Accent::Teal, Accent::Slate, Accent::Violet];
    /// A selection's or header's fill, left to right: the deep shade to the main colour (design section 3
    /// as corrected for contrast: fills never run from the main colour to a lighter one).
    pub fn fill(self) -> (Color, Color) {
        match self {
            Accent::Flame => (Color::srgb_u8(0xC4, 0x3A, 0x17), Color::srgb_u8(0xF0, 0x52, 0x2B)),
            Accent::Sky => (Color::srgb_u8(0x1F, 0x6F, 0xC0), Color::srgb_u8(0x2F, 0x8F, 0xE0)),
            Accent::Slate => (Color::srgb_u8(0x55, 0x63, 0x7A), Color::srgb_u8(0x6B, 0x7A, 0x90)),
            Accent::Leaf => (Color::srgb_u8(0x1F, 0x7F, 0x49), Color::srgb_u8(0x2A, 0x9A, 0x58)),
            Accent::Teal => (Color::srgb_u8(0x0E, 0x7C, 0x77), Color::srgb_u8(0x12, 0x8A, 0x84)),
            Accent::Gold => (Color::srgb_u8(0xF2, 0xB0, 0x1E), Color::srgb_u8(0xFF, 0xC9, 0x4D)),
            Accent::Violet => (Color::srgb_u8(0x5B, 0x3F, 0xA8), Color::srgb_u8(0x7A, 0x57, 0xD1)),
        }
    }
    /// Text on the fill: white, except ink on gold.
    pub fn text(self) -> Color {
        if self == Accent::Gold { INK } else { ON_ACCENT }
    }
    /// The accent's main colour (outlines, the name slot's line).
    pub fn main(self) -> Color {
        self.fill().1
    }
    /// The mock-up's own colours (header dark start, main, light end), drawn only for the comparison
    /// picture (`--style-sheet <dir> --mock-colours`); they fail the contrast test, which is why `fill`
    /// replaced them.
    pub fn ramp(self) -> (Color, Color, Color) {
        match self {
            Accent::Flame => (FLAME_DARK, FLAME, FLAME_2),
            Accent::Sky => (SKY_DARK, SKY, SKY_2),
            Accent::Leaf => (Color::srgb_u8(0x22, 0x8A, 0x4E), LEAF, Color::srgb_u8(0x5C, 0xCF, 0x8A)),
            Accent::Gold => (Color::srgb_u8(0xC6, 0x86, 0x08), GOLD, Color::srgb_u8(0xFF, 0xC9, 0x4D)),
            Accent::Teal => (Color::srgb_u8(0x0E, 0x7F, 0x7A), TEAL, Color::srgb_u8(0x3C, 0xC6, 0xBE)),
            Accent::Slate => (Color::srgb_u8(0x4E, 0x5B, 0x70), SLATE, Color::srgb_u8(0x8C, 0x99, 0xAD)),
            Accent::Violet => (Color::srgb_u8(0x5B, 0x3F, 0xA8), Color::srgb_u8(0x7A, 0x57, 0xD1), Color::srgb_u8(0x9C, 0x80, 0xE0)),
        }
    }
    /// The selected button's glow, the accent at about half strength.
    pub fn glow(self) -> Color {
        self.main().with_alpha(GLOW_ALPHA)
    }
}

// ---- Shape ------------------------------------------------------------------------------------------

/// Panels' corner radius; capsules use half their height.
pub const PANEL_RADIUS: f32 = 28.;
/// Distance from the screen edges.
pub const MARGIN: f32 = 40.;
/// Gaps between cards, between buttons.
pub const GAP_CARDS: f32 = 9.;
pub const GAP_BUTTONS: f32 = 10.;
pub const GAP_PANEL_BUTTONS: f32 = 12.;
/// A shadow: (y offset, blur, colour).
pub type Shadow = (f32, f32, Color);
/// Under a card or button on the dimmed game.
pub const SHADOW_ON_GAME: Shadow = (5., 16., SHADOW_DARK);
/// Under a panel on a light screen.
pub const SHADOW_ON_PAPER: Shadow = (6., 20., SHADOW_WARM);
/// The selected card's outline and its distance from the card.
pub const OUTLINE_WIDTH: f32 = 4.;
pub const OUTLINE_OFFSET: f32 = 2.;
/// The selected menu button: grown by this factor and moved this far towards the screen's centre.
pub const SELECTED_SCALE: f32 = 1.04;
pub const SELECTED_SHIFT: f32 = 18.;
/// A picked-up card is lifted this much, with a stronger shadow.
pub const PICKED_LIFT: f32 = 6.;
pub const SHADOW_PICKED: Shadow = (11., 24., SHADOW_DARK);
/// The card being moved (SWITCH) wears its own halo, not the selector's accent ring: a gold glow that breathes softly, on the card and on its
/// portrait disc. Its alpha swings between these two over `MOVE_HALO_SECS`.
pub const MOVE_HALO: (u8, u8, u8) = (255, 196, 40);
/// The move halo's gold at `alpha` (0 to 1): the one place its colour is made.
pub fn move_halo(alpha: f32) -> Color {
    Color::srgba_u8(MOVE_HALO.0, MOVE_HALO.1, MOVE_HALO.2, (alpha.clamp(0., 1.) * 255.) as u8)
}
pub const MOVE_HALO_ALPHA: (f32, f32) = (0.55, 1.0);
pub const MOVE_HALO_SECS: f32 = 1.6;
pub const MOVE_HALO_BLUR: f32 = 34.;
pub const MOVE_HALO_SPREAD: f32 = 9.;
/// ... and a solid ring as thick as the selector's (OUTLINE_WIDTH), in the same gold, that does not pulse: the picked card reads at a glance,
/// whichever card the selector ring is on.
pub const MOVE_RING: Color = Color::srgb_u8(255, 196, 40);

// Part sizes (design section 4).
pub const CARD_W: f32 = 420.;
pub const CARD_H: f32 = 78.;
pub const CARD_DISC: f32 = 62.;
/// The held item's icon on a card: a small disc at the picture's lower right, and how far in from the disc's edge it sits.
pub const HELD_ICON: f32 = 22.;
pub const HELD_ICON_INSET: f32 = -2.;
pub const MENU_W: f32 = 340.;
pub const MENU_H: f32 = 62.;
pub const MENU_ICON: f32 = 44.;
pub const PANEL_BUTTON_H: f32 = 50.;
pub const ROW_H: f32 = 58.;
pub const ROW_ICON: f32 = 42.;
pub const HEADER_H: f32 = 68.;
pub const HEADER_ICON: f32 = 42.;
pub const TAB_H: f32 = 36.;
pub const HP_BAR_H: f32 = 12.;
pub const EXP_BAR_H: f32 = 8.;
pub const CHIP_H: f32 = 40.;
pub const SMALL_CHIP_H: f32 = 18.;
pub const BIG_DISC: f32 = 250.;
pub const HELP_H: f32 = 46.;
pub const PROMPT_H: f32 = 44.;
pub const GLYPH: f32 = 26.;
pub const DIALOG_W: f32 = 520.;
/// FireRed's dialogue box (Y-16): two lines of `DIALOGUE` with their line gap, and the panel's padding, fill it. Its
/// height follows the type, to at most a quarter of the screen's height (checked by a test over every text).
pub const TEXT_BOX_H: f32 = DIALOGUE.size * DIALOGUE_LINE * 2. + PANEL_PAD * 2.;
/// Its width follows the type too (BL-3214): the widest line FireRed's texts show at `DIALOGUE` (486 by the font's
/// own advances), ten more for what the layout's shaping and rounding may add, and the panel's padding: a line
/// fills the box and none is cut (the test over every text holds the width between that line and the same line a
/// size up). It stands centred at the bottom, as Let's Go's own message window does (read from Let's Go's layout
/// bin/app/message_window, message_window_00: the window P_win_00 is 800 by 160 in the middle of a 1280 by 720
/// screen, with two text panes of 720 by 56).
pub const TEXT_BOX_W: f32 = 552.;
pub const KEY_W: f32 = 54.;
/// A question panel's least height (the shop's and the BAG's own text box).
pub const QUESTION_BOX_H: f32 = 132.;
/// The button cue of a line that waits for it (BL-3226), as Let's Go's message window shows its cursor: its
/// message_cursor_00 is 40 by 40 in the window's 160 high (read from bin/app/message_window), at the right end below the
/// middle; here that share of the dialogue box's height, in the corner, bobbing a few pixels up and down.
pub const CUE_SHARE: f32 = 40. / 160.;
pub const CUE_H: f32 = TEXT_BOX_H * CUE_SHARE;
pub const CUE_RIGHT: f32 = PANEL_PAD * 0.25;
pub const CUE_BOTTOM: f32 = TEXT_BOX_H * 0.1;
/// How far the cue travels and how long a cycle takes (seconds).
pub const CUE_BOB: f32 = 4.;
pub const CUE_BOB_SECS: f32 = 0.6;
/// The room a box that grows with its text keeps under it for the cue (BL-3292): the cue's top, with its bob.
pub const CUE_ROOM: f32 = CUE_BOTTOM + CUE_H + CUE_BOB;
/// Space inside capsules: left (beside the disc), right.
pub const PAD_DISC: f32 = 8.;
pub const PAD_END: f32 = 22.;
pub const POINTER: f32 = 22.;

// Inner spacing and positions taken from the mock-up (design/menu-mock/mock.html).
pub const PAD_MENU: f32 = 10.;
pub const CARD_GAP: f32 = 14.;
pub const CARD_ROW_GAP: f32 = 6.;
pub const MENU_GAP: f32 = 16.;
pub const CHIP_GAP: f32 = 8.;
pub const LEVEL_GAP: f32 = 3.;
pub const HP_NUMBERS_W: f32 = 62.;
pub const SMALL_CHIP_PAD: f32 = 8.;
pub const TYPE_CHIP_H: f32 = 24.;
pub const TYPE_CHIP_PAD: f32 = 14.;
pub const MENU_ICON_ART: f32 = 26.;
pub const ROW_ICON_ART: f32 = 24.;
/// A Pokemon's party icon in a list row's disc: FireRed's own 32 by 32 frame, drawn at its size (0.21.0, ICON-1-386).
pub const ROW_MON_ICON: f32 = 32.;
/// One frame of a party icon file (`<kind>_icon.png`: two 32 by 32 frames, the first on top).
pub const MON_ICON_FRAME: f32 = 32.;
/// The icon in a party card's disc (twice its size) and in the big disc (four times).
pub const CARD_MON_ICON: f32 = 64.;
pub const BIG_MON_ICON: f32 = 128.;
pub const HEADER_ICON_ART: f32 = 26.;
pub const HEADER_GAP: f32 = 16.;
pub const GLYPH_PAD: f32 = 9.;
pub const TAB_GAP: f32 = 12.;
pub const TAB_PAD: f32 = 16.;
pub const CHIP_PAD: (f32, f32) = (12., 18.);
pub const CHIP_INNER_GAP: f32 = 10.;
pub const CHIP_ICON: f32 = 22.;
pub const HELP_BOTTOM: f32 = 58.;
pub const HELP_PAD: f32 = 24.;
pub const PROMPT_GAP: f32 = 30.;
pub const PROMPT_INNER_GAP: f32 = 9.;
pub const PANEL_PAD: f32 = 28.;
pub const PANEL_ROW_GAP: f32 = 18.;
pub const STEPPER_GAP: f32 = 16.;
pub const STEPPER_W: f32 = 120.;
pub const SPEAKER_H: f32 = 30.;
pub const KEY_GAP: f32 = 8.;
/// The name entry's PAGE, BACK and OK keys.
pub const KEY_BUTTON_W: f32 = 120.;
/// A full screen's body under the header: space above, below (help line and prompt bar) and between columns.
pub const SCREEN_TOP_GAP: f32 = 18.;
pub const SCREEN_BOTTOM_GAP: f32 = 112.;
pub const SCREEN_COLUMN_GAP: f32 = 24.;
/// The Trainer Card's panel and its badge discs.
pub const CARD_PANEL_W: f32 = 760.;
pub const BADGE_DISC: f32 = 56.;
/// A badge of the Trainer Card with its name under it.
pub const BADGE_SLOT_W: f32 = 84.;
/// The Pokédex list's rows.
pub const GAP_DEX_ROWS: f32 = 6.;
/// OPTION's rows: wide enough for the longest name with its value.
pub const OPTION_ROW_W: f32 = 760.;
/// The dot before a value that differs from the shown preset's (OPTION's RULES page, BL-3218).
pub const ROW_MARK: f32 = 10.;
pub const KEY_H: f32 = 46.;
pub const NAME_SLOT_W: f32 = 34.;
pub const NAME_SLOT_H: f32 = 40.;
pub const NAME_SLOT_LINE: f32 = 3.;
/// The pointer sits this far left of the selected button's edge.
pub const POINTER_LEFT: f32 = 30.;
/// The card portrait: the picture is larger than its disc and centred a little high, so the model can
/// stand out of the disc on every side (the picture holds the whole model, framed from its bounds).
pub const PORTRAIT: f32 = 86.;
pub const PORTRAIT_OFFSET: (f32, f32) = (-12., -16.);
/// A fainted card's portrait: dimmed and faded (UI images can be tinted, not turned grey).
pub const FAINTED_PORTRAIT: Color = Color::srgba(0.62, 0.62, 0.62, 0.75);
/// The big disc's light, its model and its ground shadow.
pub const BIG_DISC_MID: Color = Color::srgb_u8(0xFF, 0xE1, 0xC2);
pub const BIG_DISC_EDGE: Color = Color::srgb_u8(0xFF, 0xC9, 0x99);
pub const BIG_PICTURE: f32 = 274.;
/// An item on the big disc.
pub const BIG_ITEM: f32 = 150.;
/// FireRed's battle pictures are 64 px: drawn at 1x in a card and 3x in the big disc (whole pixels).
pub const BATTLE_CARD: f32 = 64.;
pub const BATTLE_BIG: f32 = 192.;
/// A Pokemon with no model and no battle picture: a plain disc with its first letter.
pub const LETTER_DISC: Color = PAPER_2;
pub const LETTER_INK: Color = INK_SOFT;
pub const BIG_PICTURE_OFFSET: (f32, f32) = (-12., -30.);
pub const GROUND_INSET: f32 = 40.;
pub const GROUND_BOTTOM: f32 = 14.;
pub const GROUND_H: f32 = 22.;
pub const GROUND_BLUR: f32 = 5.;
/// The discs' radial light: its centre (percent across, down) and where the middle colour sits.
pub const DISC_LIGHT_AT: (f32, f32) = (35., 30.);
pub const DISC_MID_STOP: f32 = 70.;
/// Gradient angles in degrees, as the mock-up's CSS (0 = up, 90 = right).
pub const SELECT_ANGLE: f32 = 100.;
pub const DIM_ANGLE: f32 = 120.;
pub const SCREEN_ANGLE: f32 = 160.;
/// The selected button's coloured glow (y offset, blur) and a smaller one for panel buttons and rows.
pub const GLOW: (f32, f32) = (8., 22.);
pub const GLOW_SMALL: (f32, f32) = (6., 16.);
/// Under the top chips and the help line (design 25%).
pub const SHADOW_CHIP: Shadow = (4., 14., Color::srgba_u8(0, 0, 0, 120));

/// Where the start menu's top chips and its two columns start, from the top.
pub const CHIP_TOP: f32 = 28.;
pub const COLUMN_TOP: f32 = 84.;
/// The menus draw above the HUD and the battle screen.
pub const MENU_Z: i32 = 300;
/// The field's chip, prompt bar and hint (D-102): under the text box and the menus.
pub const FIELD_HUD_Z: i32 = 90;
/// A cover over the field while a line is said on it: over the scene and the HUD, under the text box (100).
pub const WORDS_COVER_Z: i32 = 99;
/// The field's place chip: as high as the start menu's chips.
pub const FIELD_CHIP_TOP: f32 = 24.;
/// The lists a script asks (choice_list.rs, choice_screen.rs): over the text box (100) and the field's bar, under the menus.
pub const CHOICE_Z: i32 = 110;
/// A list row's height, the panel's padding, the gap between rows and between a grid's columns.
pub const CHOICE_ROW_H: f32 = 44.;
pub const CHOICE_PAD: f32 = 12.;
pub const CHOICE_ROW_GAP: f32 = 4.;
pub const CHOICE_COLUMN_GAP: f32 = 8.;
/// A row's room at its left for the pointer and at its right, and the gap kept between its two texts.
pub const CHOICE_ROW_PAD_L: f32 = 40.;
pub const CHOICE_ROW_PAD_R: f32 = 20.;
pub const CHOICE_TEXT_GAP: f32 = 28.;
pub const CHOICE_POINTER: f32 = 18.;
pub const CHOICE_POINTER_LEFT: f32 = 14.;
/// A scroll arrow's disc and how far it stands out of the panel's edge.
pub const CHOICE_ARROW: f32 = 22.;
pub const CHOICE_ARROW_OUT: f32 = 11.;
pub const CHOICE_ARROW_ART: f32 = 14.;
/// The text box's height and a gap above it: a list stays clear of that much at the bottom of the screen.
pub const CHOICE_CLEAR_GAP: f32 = 12.;
/// The text box sits this far above the screen's bottom: over the prompt bar, which stays under it.
pub const TEXT_BOX_BOTTOM: f32 = PROMPT_H + 14.;
/// The speaker's chip straddles the text box's top edge, this far in from its left.
pub const SPEAKER_LEFT: f32 = 22.;
/// The boxes screen (BL-3011): a box slot's disc, the grid's gaps, the party column's card width.
pub const BOX_SLOT: f32 = 62.;
pub const BOX_SLOT_PICTURE: f32 = 54.;
pub const BOX_GAP: f32 = 10.;
pub const BOX_RING: f32 = 2.;
pub const BOX_ACTIONS_W: f32 = 300.;
/// REMEMBER MOVES' rows in the POKéMON screen's panel.
pub const REMEMBER_ROW_W: f32 = 600.;
/// The SKILLS page's two columns: the gap between them, and INFO's label column (a value stands right beside its label).
pub const SKILLS_COLUMN_GAP: f32 = 32.;
pub const INFO_LABEL_W: f32 = 110.;
/// The big disc on the pages that carry many rows under it (INFO, MOVES and what opens from MOVES): smaller, so every row stands
/// inside the card at 1280x720 (the owner's 0.17.0 photos: INFO's WEIGHT and MOVES' last row ran past the card's foot).
pub const COMPACT_DISC: f32 = 190.;
/// The MOVES page: a move row's padding (across, down) and MOVE MEMORY's small menu's row width.
pub const MOVE_ROW_PAD: (f32, f32) = (12., 5.);
pub const MOVES_MENU_LEFT: f32 = 55.;
/// The mark beside a stat the nature raises or lowers: its size.
pub const NATURE_MARK: f32 = 14.;
/// SKILLS: the stat a nature raises in red and the one it lowers in blue, as the main games and Let's Go show them (SU-6).
pub const NATURE_UP: Color = Color::srgb_u8(0xC8, 0x32, 0x1E);
pub const NATURE_DOWN: Color = Color::srgb_u8(0x2A, 0x60, 0xC8);
/// The EV chart of SKILLS (JE-3), beside the stats: its square box, the full length of a spoke, the thickness of a spoke and of the
/// ring, how far from the middle a label stands, a label's width and height, the sparkle of a stat at its limit, and the spoke's colour.
pub const EV_CHART_BOX: f32 = 300.;
pub const EV_CHART_RADIUS: f32 = 110.;
pub const EV_SPOKE_W: f32 = 14.;
pub const EV_RING_W: f32 = 3.;
pub const EV_LABEL_AT: f32 = 146.;
pub const EV_LABEL_W: f32 = 56.;
pub const SKILLS_DISC_GAP: f32 = 8.;
pub const SKILLS_STAT_GAP: f32 = 2.;
pub const EV_LABEL_H: f32 = 22.;
pub const EV_SPARKLE: f32 = 22.;
pub const EV_SPOKE: Color = Color::srgb_u8(0x3E, 0x86, 0xD8);
/// The ability card of SKILLS: its padding, the gap between its label row and its line, its corners and its chip's colour.
pub const ABILITY_PAD: f32 = 10.;
pub const ABILITY_GAP: f32 = 4.;
pub const ABILITY_RADIUS: f32 = 12.;
pub const ABILITY_CHIP: Color = Color::srgb_u8(0x5D, 0x6C, 0x82);
/// The chart's fill (the whole polygon) and the line round it.
pub const EV_FILL: Color = Color::srgb_u8(0x9C, 0xC6, 0xF2);
pub const EV_OUTLINE_W: f32 = 4.;
/// The fill is laid in rows this tall (the UI has no polygon).
pub const EV_FILL_ROW: f32 = 2.;
/// The category chips (BL-2989 G2): physical, special, status.
pub const CATEGORY_PHYSICAL: Color = Color::srgb_u8(0xC0, 0x3A, 0x1E);
pub const CATEGORY_SPECIAL: Color = Color::srgb_u8(0x2C, 0x5C, 0xB8);
pub const CATEGORY_STATUS: Color = Color::srgb_u8(0x5D, 0x6C, 0x82);
/// The welcome's controls page (one panel in the middle of the screen).
pub const CONTROLS_PAGE_W: f32 = 770.;
/// The style sheet's own layout (BL-2976): its width inside the margins, label and gaps, sample widths.
pub const SHEET_W: f32 = 1200.;
pub const SHEET_GAP: f32 = 14.;
pub const SHEET_LABEL_GAP: f32 = 8.;
pub const SHEET_SECTION_GAP: f32 = 22.;
pub const SHEET_POINTER_ROOM: f32 = 48.;
pub const SHEET_BUTTON_PAIR_W: f32 = 380.;
pub const SHEET_ROW_W: f32 = 380.;
pub const SHEET_BAR_W: f32 = 280.;
/// The sheet shows the dialogue box narrower than the game's (`TEXT_BOX_W`), to fit its column.
pub const SHEET_TEXT_BOX_W: f32 = 420.;
pub const SHEET_BAR_BLOCK_H: f32 = 110.;
pub const SHEET_DIM_H: f32 = 60.;
pub const SHEET_LABEL: Type = Type { bold: false, size: 15. };

/// An icon disc's light tint of an entry's accent (unselected menu buttons).
pub fn tint(a: Accent) -> Color {
    PAPER.mix(&a.ramp().1, TINT_SHARE)
}
pub const TINT_SHARE: f32 = 0.16;

// ---- Type (Poppins) ---------------------------------------------------------------------------------

/// A text style: bold or medium, size at 720p.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub bold: bool,
    pub size: f32,
}

pub const TITLE: Type = Type { bold: true, size: 26. };
pub const MENU_ENTRY: Type = Type { bold: true, size: 22. };
pub const CARD_NAME: Type = Type { bold: true, size: 20. };
/// The detail panel's name (the POKéMON screen, step L3).
#[allow(dead_code)]
pub const DETAIL_NAME: Type = Type { bold: true, size: 34. };
/// Text on an accent fill is Bold 19 or larger, so 3 to 1 contrast applies (design section 3, corrected).
pub const PANEL_BUTTON: Type = Type { bold: true, size: 19. };
pub const ROW_NAME: Type = Type { bold: true, size: 19. };
pub const BODY: Type = Type { bold: false, size: 18. };
/// The type of every box that speaks FireRed's lines (Y-16, Y-17): the welcome, the field's talk and signs, the
/// evolution, and the battle's line. ONE size, the battle's (the owner, playing 0.10.1, of the battle's text: "In
/// battle text size is perfect"; of the dialogue, which 0.10.1 had set at 45 so that a line spanned a box as wide as
/// the screen: "REGRESSION: Font size look way too big now", BL-3214). The box is cut to the type, never the type to
/// a box: `TEXT_BOX_W`, `TEXT_BOX_H`.
pub const DIALOGUE: Type = Type { bold: false, size: 21. };
/// The battle's line: the same type, by name, so the two cannot drift apart (battle_screen.rs sets its size from
/// this).
pub const BATTLE_LINE: Type = DIALOGUE;
/// Its line height as a share of the type's size (Bevy's own default).
pub const DIALOGUE_LINE: f32 = 1.2;
pub const BODY_SMALL: Type = Type { bold: false, size: 15. };
pub const PROMPT: Type = Type { bold: false, size: 16. };
pub const NUMBER: Type = Type { bold: true, size: 14. };
/// The big word a card carries in a teaching chooser (ABLE, NOT ABLE, LEARNED) where the HP row stood, as FireRed's party menu does.
pub const VERDICT: Type = Type { bold: true, size: 20. };
/// ABLE on a card: a green dark enough to read on the paper.
pub const VERDICT_ABLE: Color = Color::srgb_u8(0x1B, 0x7A, 0x3F);
/// LEARNED on a dimmed card.
pub const VERDICT_LEARNED: Color = SKY_DARK;
pub const LEVEL: Type = Type { bold: true, size: 18. };
pub const LEVEL_LABEL: Type = Type { bold: true, size: 14. };
pub const CHIP: Type = Type { bold: true, size: 17. };
pub const SMALL_CHIP: Type = Type { bold: true, size: 11. };
pub const TYPE_CHIP: Type = Type { bold: true, size: 13. };
pub const GLYPH_TEXT: Type = Type { bold: true, size: 14. };
pub const GLYPH_WIDE_TEXT: Type = Type { bold: true, size: 12. };
pub const ROW_COUNT: Type = Type { bold: true, size: 19. };
/// A count or total in a header (on its fill).
pub const HEADER_INFO: Type = Type { bold: true, size: 19. };
pub const TAB: Type = Type { bold: true, size: 16. };
pub const DETAIL_NUMBER: Type = Type { bold: true, size: 24. };
/// The first letter on a letter disc, in a card and in the big disc.
pub const LETTER_CARD: Type = Type { bold: true, size: 28. };
pub const LETTER_BIG: Type = Type { bold: true, size: 110. };
/// Nothing smaller than this at 720p.
#[cfg(test)]
pub const MIN_TEXT: f32 = 11.;

/// Every style above, for the size and contrast tests.
#[cfg(test)]
pub const ALL_TYPES: [Type; 23] = [
    TITLE, MENU_ENTRY, CARD_NAME, DETAIL_NAME, PANEL_BUTTON, ROW_NAME, BODY, DIALOGUE, BODY_SMALL, PROMPT, NUMBER, LEVEL,
    LEVEL_LABEL, CHIP, SMALL_CHIP, TYPE_CHIP, GLYPH_TEXT, GLYPH_WIDE_TEXT, ROW_COUNT, TAB, DETAIL_NUMBER, HEADER_INFO, VERDICT,
];

/// Poppins, embedded in the game (OFL: fonts/OFL.txt, shipped in the licences folder).
pub const POPPINS_BOLD: &[u8] = include_bytes!("../fonts/Poppins-Bold.ttf");
pub const POPPINS_MEDIUM: &[u8] = include_bytes!("../fonts/Poppins-Medium.ttf");

/// The two faces, loaded once at start.
#[derive(Resource, Clone)]
pub struct Fonts {
    pub bold: Handle<Font>,
    pub medium: Handle<Font>,
}

impl Fonts {
    pub fn load(fonts: &mut Assets<Font>) -> Self {
        Self {
            bold: fonts.add(Font::try_from_bytes(POPPINS_BOLD.to_vec()).expect("Poppins Bold")),
            medium: fonts.add(Font::try_from_bytes(POPPINS_MEDIUM.to_vec()).expect("Poppins Medium")),
        }
    }
    pub fn font(&self, t: Type) -> TextFont {
        TextFont { font: if t.bold { self.bold.clone() } else { self.medium.clone() }, font_size: t.size, ..default() }
    }
}

// ---- Contrast (design section 9, test 2) ------------------------------------------------------------

/// WCAG relative luminance of an sRGB colour (alpha ignored).
pub fn luminance(c: Color) -> f32 {
    let s = c.to_srgba();
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * lin(s.red) + 0.7152 * lin(s.green) + 0.0722 * lin(s.blue)
}

/// WCAG contrast ratio of two colours.
pub fn contrast(a: Color, b: Color) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// White on a chip colour, or ink when white would be too faint (the type chips' text).
pub fn on_colour(bg: Color) -> Color {
    if contrast(ON_ACCENT, bg) >= 4.5 { ON_ACCENT } else { INK }
}

// ---- Step L7: the field text box and the battle boxes in the parts' look (U-9; layout unchanged) ----

/// The field text box and the battle message box.
pub const TEXT_BOX_FILL: Color = PAPER_SOFT;
pub const TEXT_BOX_RADIUS: f32 = 18.;
/// Battle (0.6.1, owner: "Menus stay paperwhite but battles are old style", and "the entire health bar the
/// new style as it looks better"): the two Pokémon boxes keep the menu's paper look; the battle text and the
/// buttons are the old dark, see-through style.
pub const BATTLE_GROUND: Color = Color::srgb_u8(19, 31, 44);
/// The two Pokémon boxes: paper, as the menu's cards.
pub const BATTLE_CARD_FILL: Color = PAPER_SOFT;
pub const BATTLE_CARD_INK: Color = INK;
pub const BATTLE_CARD_TRACK: Color = TRACK;
pub const BATTLE_CARD_RADIUS: f32 = 18.;
/// The battle text box.
pub const BATTLE_INFO_FILL: Color = Color::srgb_u8(31, 48, 61);
/// How solid the battle text box is over the 3D stage: the scene shows through.
pub const BATTLE_GLASS: f32 = 0.78;
pub const BATTLE_BUTTON: Color = Color::srgb_u8(48, 76, 91);
pub const BATTLE_BUTTON_PICKED: Color = Color::srgb_u8(67, 104, 119);
pub const BATTLE_INK: Color = Color::WHITE;
/// The card of the move being learned ("Forget which move?"): a warm brown beside the blue-grey cards of the known four, and its
/// highlighted look.
pub const BATTLE_BUTTON_NEW: Color = Color::srgb_u8(110, 74, 38);
pub const BATTLE_BUTTON_NEW_PICKED: Color = Color::srgb_u8(148, 100, 48);
/// The edge round the card the choice is on, and the edge and tag of the NEW move's card ("Forget which move?").
pub const BATTLE_EDGE_PICKED: Color = Color::WHITE;
pub const BATTLE_EDGE_NEW: Color = Color::srgb_u8(242, 176, 30);
pub const BATTLE_INK_SOFT: Color = Color::srgb_u8(168, 191, 209);
/// The battle text: the old warm white.
pub const BATTLE_INK_LOG: Color = Color::srgb_u8(255, 244, 211);
/// A choice that cannot be made now: dimmer than white, still 4.5 to 1 on a battle button.
/// The PP text's colour by FireRed's state (battle_message.c GetCurrentPpToMaxPpState, gPPTextPalette): state 3 (more than half left) is
/// the ordinary ink; 0 (half or less) amber; 1 (a quarter or less) orange; 2 (none) red. On a battle button (dark) and on paper (light).
pub const PP_HALF_ON_DARK: Color = Color::srgb_u8(255, 210, 74);
pub const PP_QUARTER_ON_DARK: Color = Color::srgb_u8(255, 152, 66);
pub const PP_EMPTY_ON_DARK: Color = Color::srgb_u8(255, 110, 110);
pub const PP_HALF_ON_PAPER: Color = Color::srgb_u8(150, 100, 0);
pub const PP_QUARTER_ON_PAPER: Color = Color::srgb_u8(184, 72, 0);
pub const PP_EMPTY_ON_PAPER: Color = Color::srgb_u8(176, 28, 28);
/// The PP part of a move button is this share of the name's size, so a long name and "PP 35/35" share the button's one line.
pub const BATTLE_PP_SCALE: f32 = 0.8;
/// GetCurrentPpToMaxPpState: 3 plenty, 0 half or less, 1 a quarter or less, 2 none.
pub fn pp_state(current: u8, max: u8) -> u8 {
    if max == current {
        3
    } else if max <= 2 {
        if current > 1 { 3 } else { 2 - current }
    } else if max <= 7 {
        if current > 2 { 3 } else { 2 - current }
    } else if current == 0 {
        2
    } else if current <= max / 4 {
        1
    } else if current > max / 2 {
        3
    } else {
        0
    }
}
/// The PP text's colour for a state, on the battle button (`dark`) or on paper; `plenty` is the ink the text has otherwise.
pub fn pp_colour(state: u8, dark: bool, plenty: Color) -> Color {
    match (state, dark) {
        (0, true) => PP_HALF_ON_DARK,
        (1, true) => PP_QUARTER_ON_DARK,
        (2, true) => PP_EMPTY_ON_DARK,
        (0, false) => PP_HALF_ON_PAPER,
        (1, false) => PP_QUARTER_ON_PAPER,
        (2, false) => PP_EMPTY_ON_PAPER,
        _ => plenty,
    }
}
pub const BATTLE_INK_OFF: Color = Color::srgb_u8(178, 188, 198);
/// Corners: a little round, not a capsule (the old style was square).
pub const BATTLE_BOX_RADIUS: f32 = 12.;
pub const BATTLE_BUTTON_RADIUS: f32 = 12.;
/// The battle text box's padding: across, and above and below.
pub const BATTLE_TEXT_PAD: (f32, f32) = (20., 14.);
/// Over the 3D stage: the room between the text box and the buttons, and under the buttons.
pub const BATTLE_STAGE_GAP: f32 = 26.;
pub const BATTLE_STAGE_BOTTOM: f32 = 14.;
/// A battle button's height (the row of moves and actions).
pub const BATTLE_BUTTON_HEIGHT: f32 = 62.;
/// The command bar's two rows (D-467): the gap between them, its whole height, and a button's own padding and the gap inside it.
pub const BATTLE_BAR_GAP: f32 = 8.;
pub const BATTLE_BAR_H: f32 = 2. * BATTLE_BUTTON_HEIGHT + BATTLE_BAR_GAP;
pub const BATTLE_BUTTON_PAD: f32 = 14.;
pub const BATTLE_BUTTON_GAP: f32 = 10.;
pub const BATTLE_BAR_RADIUS: f32 = 6.;

/// Every text and background pair the parts draw: (what, text, background, style).
#[cfg(test)]
pub fn text_pairs() -> Vec<(String, Color, Color, Type)> {
    let mut v = vec![
        ("ink on paper".to_string(), INK, PAPER, BODY),
        ("soft ink on paper".into(), INK_SOFT, PAPER, LEVEL_LABEL),
        ("ink on paper-2".into(), INK, PAPER_2, PANEL_BUTTON),
        ("a physical chip".into(), ON_ACCENT, CATEGORY_PHYSICAL, CHIP),
        ("a special chip".into(), ON_ACCENT, CATEGORY_SPECIAL, CHIP),
        ("a status chip".into(), ON_ACCENT, CATEGORY_STATUS, CHIP),
        ("ink in the text box".into(), INK, TEXT_BOX_FILL.with_alpha(1.), DIALOGUE),
        ("white on a highlighted battle button".into(), ON_ACCENT, BATTLE_BUTTON_PICKED, PANEL_BUTTON),
        ("a greyed battle button".into(), BATTLE_INK_OFF, BATTLE_BUTTON, PANEL_BUTTON),
        ("a battle button".into(), BATTLE_INK, BATTLE_BUTTON, PANEL_BUTTON),
        ("PP of half or less on a battle button".into(), PP_HALF_ON_DARK, BATTLE_BUTTON, PANEL_BUTTON),
        ("PP of a quarter or less on a battle button".into(), PP_QUARTER_ON_DARK, BATTLE_BUTTON, PANEL_BUTTON),
        ("no PP on a battle button".into(), PP_EMPTY_ON_DARK, BATTLE_BUTTON, PANEL_BUTTON),
        ("PP of half or less on paper".into(), PP_HALF_ON_PAPER, PAPER, NUMBER),
        ("PP of a quarter or less on paper".into(), PP_QUARTER_ON_PAPER, PAPER, NUMBER),
        ("no PP on paper".into(), PP_EMPTY_ON_PAPER, PAPER, NUMBER),
        ("the NEW move's card".into(), BATTLE_INK, BATTLE_BUTTON_NEW, PANEL_BUTTON),
        ("the NEW move's card, highlighted".into(), BATTLE_INK, BATTLE_BUTTON_NEW_PICKED, PANEL_BUTTON),
        ("the NEW tag".into(), INK, BATTLE_EDGE_NEW, SMALL_CHIP),
        ("the compare panel's small text".into(), BATTLE_INK_SOFT, BATTLE_INFO_FILL, BODY_SMALL),
        ("the compare panel's numbers".into(), BATTLE_INK, BATTLE_INFO_FILL, BODY),
        ("a battle card".into(), BATTLE_CARD_INK, BATTLE_CARD_FILL.with_alpha(1.), BODY),
        ("the battle text".into(), BATTLE_INK_LOG, BATTLE_INFO_FILL, BODY),
        ("the flat battle screen's small text".into(), BATTLE_INK_SOFT, BATTLE_GROUND, BODY),
        ("the version in the prompt bar".into(), BATTLE_INK_SOFT, BAR, BODY_SMALL),
        ("soft ink on paper-2".into(), INK_SOFT, PAPER_2, BODY_SMALL),
        ("fainted ink on fainted card".into(), FAINTED_INK, FAINTED, CARD_NAME),
        ("ABLE on a card".into(), VERDICT_ABLE, PAPER, VERDICT),
        ("LEARNED on a dimmed card".into(), VERDICT_LEARNED, FAINTED, VERDICT),
        ("NOT ABLE on a dimmed card".into(), FAINTED_INK, FAINTED, VERDICT),
        ("a letter on its disc".into(), LETTER_INK, LETTER_DISC, LETTER_CARD),
        ("a fainted Pokemon's letter".into(), LETTER_INK, FAINTED_DISC, LETTER_CARD),
        ("white on the prompt bar".into(), ON_ACCENT, BAR.with_alpha(1.), PROMPT),
        ("ink on a white glyph".into(), INK, ON_ACCENT, GLYPH_TEXT),
        ("ink on a selected tab".into(), INK, PAPER, TAB),
        ("a stat the nature raises".into(), NATURE_UP, PAPER, ROW_NAME),
        ("a stat the nature lowers".into(), NATURE_DOWN, PAPER, ROW_NAME),
        ("a raised stat's label".into(), NATURE_UP, PAPER, BODY),
        ("a lowered stat's label".into(), NATURE_DOWN, PAPER, BODY),
    ];
    for a in Accent::ALL {
        let (deep, main) = a.fill();
        for (style, what) in [(MENU_ENTRY, "menu entry"), (PANEL_BUTTON, "panel button"), (ROW_NAME, "row"), (ROW_COUNT, "row count"), (TITLE, "header title"), (HEADER_INFO, "header count")] {
            v.push((format!("{what} on {a:?} (deep end)"), a.text(), deep, style));
            v.push((format!("{what} on {a:?} (main end)"), a.text(), main, style));
        }
        v.push((format!("unselected tab on {a:?}"), a.text(), deep, TAB));
    }
    // The gender chips carry a drawn sign, not text.
    for (c, name) in TYPE_COLOURS.iter().zip(TYPE_NAMES) {
        v.push((format!("type {name}"), on_colour(*c), *c, TYPE_CHIP));
    }
    v
}

/// Large text for contrast (WCAG): Bold from 18.66 px (14 pt), any weight from 24 px (18 pt).
#[cfg(test)]
pub fn large(t: Type) -> bool {
    (t.bold && t.size >= LARGE_BOLD) || t.size >= LARGE_ANY
}
#[cfg(test)]
pub const LARGE_BOLD: f32 = 18.66;
#[cfg(test)]
pub const LARGE_ANY: f32 = 24.;
/// The selected button's glow (design 50%).
pub const GLOW_ALPHA: f32 = 0.78;

/// The alpha that gives a dark overlay the design's look (`design` in sRGB blending) in Bevy's linear
/// blending.
#[cfg(test)]
pub fn overlay_alpha(design: f32) -> f32 {
    1. - (1. - design).powf(2.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_pair_is_readable() {
        // Design section 9 test 2: 4.5 to 1, or 3 to 1 for text of 20 and above.
        let bad: Vec<String> = text_pairs()
            .into_iter()
            .filter(|(_, fg, bg, style)| contrast(*fg, *bg) < if large(*style) { 3. } else { 4.5 })
            .map(|(what, fg, bg, style)| format!("{what}: {:.2} at {}", contrast(fg, bg), style.size))
            .collect();
        assert!(bad.is_empty(), "too little contrast: {bad:#?}");
    }

    /// FireRed's badge letters are white on each fill; a floor of 2.0 so a later colour change cannot quietly make a badge
    /// unreadable (the letters carry a soft shadow besides).
    #[test]
    fn white_letters_stay_readable_on_every_status_badge() {
        for (name, fill) in [("PSN", STATUS_PSN), ("PAR", STATUS_PAR), ("SLP", STATUS_SLP), ("FRZ", STATUS_FRZ), ("BRN", STATUS_BRN), ("FNT", STATUS_FNT), ("PKRS", STATUS_PKRS)] {
            assert!(contrast(STATUS_LETTERS, fill) >= 2.0, "{name}: {:.2}", contrast(STATUS_LETTERS, fill));
        }
    }

    #[test]
    fn no_interface_colour_or_size_is_written_outside_this_file() {
        // Design section 9 test 1: the menus' parts and screens take every colour and size from here.
        let colour = regex_lite_colour();
        let mut bad = Vec::new();
        for file in MENU_FILES {
            let text = std::fs::read_to_string(std::path::Path::new(firered_native_prototype::PROJECT_ROOT).join(file)).unwrap();
            for (n, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                if colour.iter().any(|c| code.contains(c)) || has_number_in(code, "px(") || has_number_in(code, "font_size:") {
                    bad.push(format!("{file}:{}: {}", n + 1, line.trim()));
                }
            }
        }
        assert!(bad.is_empty(), "literals outside ui_tokens.rs: {bad:#?}");
    }

    /// The menu files the literal test reads (new menu screens are added here).
    const MENU_FILES: [&str; 3] = ["src/ui_parts.rs", "src/style_sheet.rs", "src/choice_screen.rs"];

    fn regex_lite_colour() -> [&'static str; 6] {
        ["Color::srgb", "Color::rgb", "Color::hsl", "Color::WHITE", "Color::BLACK", "Color::NONE"]
    }

    /// `marker` followed by a number other than zero (px(12.), font_size: 18.).
    fn has_number_in(code: &str, marker: &str) -> bool {
        code.match_indices(marker).any(|(i, _)| {
            let rest = code[i + marker.len()..].trim_start().trim_start_matches('-');
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            !digits.is_empty() && digits.trim_end_matches('.').parse::<f32>().is_ok_and(|v| v != 0.)
        })
    }

    #[test]
    fn overlays_carry_the_design_alpha_converted_for_linear_blending() {
        let pairs = [
            ("bar", BAR.alpha(), 0.88),
            ("dim left", DIM_LEFT.alpha(), 0.72),
            ("dim middle", DIM_MID.alpha(), 0.52),
            ("dim right", DIM_RIGHT.alpha(), 0.50),
            ("ground shadow", GROUND_SHADOW.alpha(), 0.22),
            ("card shadow", SHADOW_DARK.alpha(), 0.28),
            ("panel shadow", SHADOW_WARM.alpha(), 0.18),
            ("chip shadow", SHADOW_CHIP.2.alpha(), 0.25),
            ("glow", GLOW_ALPHA, 0.5),
        ];
        for (what, got, design) in pairs {
            assert!((got - overlay_alpha(design)).abs() < 0.01, "{what}: {got} for design {design}");
        }
    }

    #[test]
    fn nothing_is_smaller_than_eleven_at_720p() {
        assert!(ALL_TYPES.iter().all(|t| t.size >= MIN_TEXT));
    }

    #[test]
    fn the_embedded_font_has_every_letter_the_game_writes() {
        // é, the ellipsis, "$", digits, capitals and the quote marks of the game's texts (design U-3).
        let face = ttf_parser::Face::parse(POPPINS_BOLD, 0).expect("Poppins Bold parses");
        let medium = ttf_parser::Face::parse(POPPINS_MEDIUM, 0).expect("Poppins Medium parses");
        let needed = "POKéMON Pokémon … 0123456789 ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz .,!?'-/:()“”‘’×";
        for c in needed.chars().filter(|c| *c != ' ') {
            assert!(face.glyph_index(c).is_some(), "Poppins Bold has no {c:?}");
            assert!(medium.glyph_index(c).is_some(), "Poppins Medium has no {c:?}");
        }
    }

    /// The advance of `text` in the face at `size`, the widest line of it.
    fn widest_line(face: &ttf_parser::Face, text: &str, size: f32) -> f32 {
        let em = f32::from(face.units_per_em());
        text.split('\n')
            // The sign is a glyph of the signs font, as wide as the P of Poppins it is drawn to sit beside.
            .map(|l| l.chars().map(|c| face.glyph_index(if [firered_native_prototype::POKE_DOLLAR, firered_native_prototype::MALE_SIGN, firered_native_prototype::FEMALE_SIGN].contains(&c) { 'P' } else { c }).and_then(|g| face.glyph_hor_advance(g)).map_or(0., f32::from)).sum::<f32>() / em * size)
            .fold(0., f32::max)
    }

    /// Y-16: every text FireRed's boxes show, as the game shows it (pages of at most two lines, the player's and the
    /// rival's name filled in at seven of the widest letter, a variable at six of the widest capital), has no line
    /// wider than the box's inner width and no more than two lines; the widest line spans the box (the type is the
    /// largest whole size that fits it); and two lines of the type with the padding make the box, within a quarter of
    /// the screen's height. Y-17: every box of the kind takes its type from `DIALOGUE` (a box is built by
    /// `ui_parts::text_box` or the field's panel, neither with a size of its own).
    #[test]
    fn firereds_lines_fill_the_dialogue_box_and_never_run_out_of_it() {
        let face = ttf_parser::Face::parse(POPPINS_MEDIUM, 0).unwrap();
        let inner = TEXT_BOX_W - 2. * PANEL_PAD;
        let names = ["W".repeat(7), "W".repeat(7)];
        let vars: Vec<String> = (0..9).map(|_| "M".repeat(6)).collect();
        let japanese = |c: char| matches!(c, '\u{3000}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}');
        let mut texts: Vec<(String, String)> = vec![];
        for file in ["field.json", "intro.json"] {
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(firered_native_prototype::game_data(file)).unwrap()).unwrap();
            for (k, raw) in v["texts"].as_object().unwrap() {
                if let Some(raw) = raw.as_str().filter(|r| !r.chars().any(japanese)) {
                    texts.push((format!("{file} {k}"), raw.to_string()));
                }
            }
        }
        assert!(texts.len() > 3000, "the texts were read: {}", texts.len());
        let (mut shown, mut widest, mut worst) = (0, 0f32, String::new());
        let mut check = |from: &str, page: &str| {
            let page = crate::font_safe(page);
            assert!(page.split('\n').count() <= 2, "{from}: more than two lines: {page:?}");
            let w = widest_line(&face, &page, 1.);
            if w > widest {
                (widest, worst) = (w, format!("{from}: {page:?}"));
            }
            shown += 1;
        };
        for (from, raw) in &texts {
            // A text with a control code the game does not port is not shown (decode_pages says Err).
            if let Ok(pages) = crate::field_screen::decode_pages(raw, &vars, &names) {
                for page in pages {
                    check(from, &page);
                }
            }
        }
        // The evolution's three lines, a nickname at ten of the widest letter.
        for phase in [crate::evolution_screen::Phase::Hold(0.), crate::evolution_screen::Phase::Done, crate::evolution_screen::Phase::Stopped] {
            let run = crate::evolution_screen::Run { slot: 0, name: "W".repeat(10), into: 1, phase, trade: None };
            check("the evolution", &crate::evolution_screen::line(&run, &"W".repeat(10)));
        }
        assert!(shown > 4000, "pages checked: {shown}");
        // No line is cut: the widest line at the type fits the inner width ...
        let at = |size: f32| widest * size;
        assert!(at(DIALOGUE.size) <= inner, "the widest line {worst} is {} wide in a box {inner} wide", at(DIALOGUE.size));
        // ... and it spans it: the box is no wider than the same line a size up (the box is cut to the type).
        assert!(at(DIALOGUE.size + 1.) > inner, "the box is too wide for its type: the widest line {worst} is {} at the type and {} a size up, the box's inner width is {inner}", at(DIALOGUE.size), at(DIALOGUE.size + 1.));
        // One size for every line FireRed speaks: the battle's line is the same type (battle_screen.rs reads BATTLE_LINE).
        assert_eq!(BATTLE_LINE, DIALOGUE);
        // Two lines of the type and the padding are the box, and the box is no taller than a quarter of the screen.
        assert!((TEXT_BOX_H - (2. * DIALOGUE.size * DIALOGUE_LINE + 2. * PANEL_PAD)).abs() < 1e-3);
        assert!(TEXT_BOX_H <= 720. / 4., "the box is {TEXT_BOX_H} high, a quarter of 720 is 180");
    }
    /// Every line the game's own scenes and own words say (own-scenes.json, own-words.json) fits the dialogue box as FireRed's
    /// lines do: no page of more than two lines, none wider than the box's inner width at the dialogue type, with the widest
    /// names a {PLAYER} or a {STR_VAR_n} can hold.
    #[test]
    fn the_games_own_lines_fit_the_dialogue_box() {
        let face = ttf_parser::Face::parse(POPPINS_MEDIUM, 0).unwrap();
        let inner = TEXT_BOX_W - 2. * PANEL_PAD;
        let names = ["W".repeat(7), "W".repeat(7)];
        let vars: Vec<String> = (0..9).map(|_| "M".repeat(10)).collect();
        let lines: Vec<(String, String)> = firered_native_prototype::own_scenes::file()
            .texts
            .iter()
            .map(|t| (t.label.clone(), t.line.clone()))
            .chain(firered_native_prototype::own_words::table().into_iter().map(|r| (r.label, r.line)))
            .collect();
        assert!(lines.len() > 15, "the lines were read: {}", lines.len());
        for (label, line) in lines {
            // A {BUTTON:X} mark is filled with the widest name a device gives a button.
            let line = firered_native_prototype::own_words::fill(&line, &|_| Some("Shift".to_string())).unwrap();
            let pages = crate::field_screen::decode_pages(&format!("{line}$"), &vars, &names).unwrap_or_else(|e| panic!("{label}: {e}"));
            assert!(!pages.is_empty(), "{label}");
            for page in pages {
                let page = crate::font_safe(&page);
                assert!(page.split('\n').count() <= 2, "{label}: more than two lines: {page:?}");
                let w = widest_line(&face, &page, 1.) * DIALOGUE.size;
                assert!(w <= inner, "{label}: {page:?} is {w} wide in a box {inner} wide");
            }
        }
    }
}

// ---- The closing card of the end credits (D-570(2), closing_card.rs) ------------------------------------

/// The card's night: deep blue at the top, ember red below.
pub const CLOSING_TOP: Color = Color::srgb_u8(0x07, 0x0B, 0x18);
pub const CLOSING_BOTTOM: Color = Color::srgb_u8(0x2C, 0x0E, 0x0C);
/// The glow behind the name, at its heart and at its edge.
pub const CLOSING_GLOW: Color = Color::srgba_u8(0xF0, 0x52, 0x2B, 120);
pub const CLOSING_GLOW_EDGE: Color = Color::srgba_u8(0xF0, 0x52, 0x2B, 0);
/// The name's sizes (720-high window): FIRERED, then REFORGED 3D.
pub const CLOSING_NAME: Type = Type { bold: true, size: 140. };
pub const CLOSING_SUB: Type = Type { bold: true, size: 44. };
/// The line under the name: its width and height.
pub const CLOSING_LINE_W: f32 = 520.;
pub const CLOSING_LINE_H: f32 = 6.;

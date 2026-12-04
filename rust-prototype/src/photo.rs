//! The photo printer's print (0.16.0, R-9): what the Game Corner's printer leaves on the back of the Trainer Card. Rules only: the card's
//! page is trainer_card.rs.
//!
//! Source (pokefirered at the pin): data/scripts/trainer_card.inc (CeladonCity_GameCorner_EventScript_PhotoPrinter: the tint the player
//! chose, MON_ICON_TINT_* 0 to 3, in VAR_0x8004), field_specials.c UpdateTrainerCardPhotoIcons (the kinds of the team's six places into
//! VAR_TRAINER_CARD_MON_ICON_1 to 6, 0x4043 to 0x4048, and the tint into VAR_TRAINER_CARD_MON_ICON_TINT_IDX, 0x4042), trainer_card.c
//! PrintPokemonIconsOnCard (an icon for each place whose kind is not 0, six across) and LoadMonIconGfx (the tint applied to the six icon
//! palettes), palette.c TintPalette_CustomTone and TintPalette_SepiaTone.

/// VAR_TRAINER_CARD_MON_ICON_TINT_IDX (constants/vars.h).
pub const TINT_VAR: u16 = 0x4042;
/// VAR_TRAINER_CARD_MON_ICON_1; the six places follow it.
pub const FIRST_ICON_VAR: u16 = 0x4043;

/// MON_ICON_TINT_NORMAL, _BLACK, _PINK, _SEPIA (constants/trainer_card.h).
pub const NORMAL: u16 = 0;
pub const BLACK: u16 = 1;
pub const PINK: u16 = 2;
pub const SEPIA: u16 = 3;

/// Q_8_8 of the grey weights (palette.c: 0.3, 0.59, 0.1133) and of sepia's (1.2, 1.0, 0.94), as the macro makes them: cut to whole numbers.
const GREY: [u32; 3] = [76, 151, 29];
const SEPIA_TONE: [u32; 3] = [307, 256, 240];
/// TintPalette_CustomTone's tones for PINK (trainer_card.c 1423-1425) and for BLACK.
const PINK_TONE: [u32; 3] = [500, 330, 310];

/// One colour of an icon's palette (a 15 bit GBA colour) as LoadMonIconGfx's tint leaves it: TintPalette_CustomTone for BLACK (all
/// tones 0) and PINK, TintPalette_SepiaTone for SEPIA, nothing for NORMAL.
pub fn tone(tint: u16, colour: u16) -> u16 {
    let tones = match tint {
        BLACK => [0, 0, 0],
        PINK => PINK_TONE,
        SEPIA => SEPIA_TONE,
        _ => return colour,
    };
    let (r, g, b) = (u32::from(colour & 31), u32::from((colour >> 5) & 31), u32::from((colour >> 10) & 31));
    let grey = (r * GREY[0] + g * GREY[1] + b * GREY[2]) >> 8;
    let channel = |tone: u32| ((tone * grey) & 0xFFFF) >> 8;
    let (r, g, b) = (channel(tones[0]).min(31), channel(tones[1]).min(31), channel(tones[2]).min(31));
    (r | (g << 5) | (b << 10)) as u16
}

/// What a picture is multiplied by to look tinted: the tint's tone of a middle grey, scaled so its strongest channel is 1. The game's
/// pictures are not 16 colour palettes, so the tone cannot be applied colour by colour; this is its colour cast.
pub fn cast(tint: u16) -> [f32; 3] {
    let grey = 16 | (16 << 5) | (16 << 10);
    let c = tone(tint, grey);
    let rgb = [f32::from(c & 31), f32::from((c >> 5) & 31), f32::from((c >> 10) & 31)];
    let top = rgb.iter().cloned().fold(0., f32::max);
    if tint == NORMAL || top == 0. {
        return if tint == BLACK { [0., 0., 0.] } else { [1., 1., 1.] };
    }
    [rgb[0] / top, rgb[1] / top, rgb[2] / top]
}

/// The kinds on the print, place by place (0: no icon there), from the card's variables: what PrintPokemonIconsOnCard draws.
pub fn icons(var: impl Fn(u16) -> u16) -> [u16; 6] {
    std::array::from_fn(|i| var(FIRST_ICON_VAR + i as u16))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// palette.c's tints, worked by hand from the source: white (31, 31, 31) has grey 31; sepia gives (37 capped 31, 31, 29), pink caps
    /// every channel, black is all 0; a red (31, 0, 0) has grey 9 (31 * 76 >> 8): sepia (10, 9, 8), pink (17, 11, 10).
    #[test]
    fn the_tints_are_palette_c_s() {
        let white = 31 | (31 << 5) | (31 << 10);
        let rgb = |c: u16| (c & 31, (c >> 5) & 31, (c >> 10) & 31);
        assert_eq!(rgb(tone(SEPIA, white)), (31, 31, 29));
        assert_eq!(rgb(tone(PINK, white)), (31, 31, 31));
        assert_eq!(tone(BLACK, white), 0);
        assert_eq!(tone(NORMAL, white), white);
        let red = 31;
        assert_eq!(rgb(tone(SEPIA, red)), (10, 9, 8));
        assert_eq!(rgb(tone(PINK, red)), (17, 11, 10));
    }

    /// The cast: none for a normal print, black for black, and the pink and sepia casts keep red strongest.
    #[test]
    fn a_tint_is_a_colour_cast() {
        assert_eq!(cast(NORMAL), [1., 1., 1.]);
        assert_eq!(cast(BLACK), [0., 0., 0.]);
        for tint in [PINK, SEPIA] {
            let c = cast(tint);
            assert!(c[0] == 1. && c[1] < 1. && c[2] < 1. && c[2] <= c[1], "{tint}: {c:?}");
        }
    }

    /// The six places read the variables the printer's special wrote: one each from 0x4043.
    #[test]
    fn the_icons_are_the_six_variables_after_the_tint() {
        let held = |v: u16| if (FIRST_ICON_VAR..FIRST_ICON_VAR + 6).contains(&v) { v - 0x4000 } else { 999 };
        assert_eq!(icons(held), [0x43, 0x44, 0x45, 0x46, 0x47, 0x48]);
        assert_eq!(TINT_VAR + 1, FIRST_ICON_VAR);
    }
}

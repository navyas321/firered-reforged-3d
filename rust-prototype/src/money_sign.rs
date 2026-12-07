//! The Poke Dollar sign (BL-3245, the owner: "make it the actual poke dollar symbol everywhere in all ui").
//!
//! The sign is a REAL GLYPH: one glyph in the project's own tiny fonts (fonts/fr3d-signs-medium.ttf and -bold.ttf, made by
//! tools/make_signs_font.py from the measures of the bundled Poppins), at the private-use code point U+E000. A text that
//! holds `POKE_DOLLAR` is laid out, coloured, faded, scaled, wrapped and clipped like any other text, on any screen and in
//! any frame; nothing else is drawn. The text layout reaches the glyph by itself: the two fonts are put into the text
//! layout's font database at the start, and a character the text's own font (Poppins) lacks is looked for in the other fonts
//! of the database, the one of the text's weight first (the test below lays text out through Bevy's own pipeline and
//! decides this).
//!
//! FireRed's own texts carry its money character; the data loaders write the sign for it as the data is read
//! (`firered_native_prototype::made`), and `money()` writes it, so no text of the game holds another money character.
use bevy::prelude::*;
use bevy::text::CosmicFontSystem;

/// The signs fonts, embedded.
pub const SIGNS_MEDIUM: &[u8] = include_bytes!("../fonts/fr3d-signs-medium.ttf");
pub const SIGNS_BOLD: &[u8] = include_bytes!("../fonts/fr3d-signs-bold.ttf");

/// Puts the two signs fonts into the text layout's font database (before any text is laid out).
pub fn register(font_system: &mut CosmicFontSystem) {
    for bytes in [SIGNS_MEDIUM, SIGNS_BOLD] {
        font_system.0.db_mut().load_font_data(bytes.to_vec());
    }
}

fn start(mut font_system: ResMut<CosmicFontSystem>) {
    register(&mut font_system);
}

pub struct MoneySignPlugin;

impl Plugin for MoneySignPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::text::{ComputedTextBlock, Justify, LineBreak, TextBounds, TextFont, TextPipeline};

    /// What each glyph of `text` laid out in `poppins` at `size` came out as: the font's family and weight, and its width.
    fn lay_out(poppins: &[u8], text: &str, size: f32) -> Vec<(String, u16, f32)> {
        let mut fonts = Assets::<Font>::default();
        let handle = fonts.add(Font::try_from_bytes(poppins.to_vec()).expect("Poppins"));
        let font = TextFont { font: handle, font_size: size, ..default() };
        let mut system = CosmicFontSystem::default();
        register(&mut system);
        let mut block = ComputedTextBlock::default();
        let mut pipeline = TextPipeline::default();
        pipeline
            .update_buffer(&fonts, std::iter::once((Entity::PLACEHOLDER, 0, text, &font, Color::WHITE)), LineBreak::NoWrap, Justify::Left, TextBounds::UNBOUNDED, 1.0, &mut block, &mut system)
            .expect("the text lays out");
        let mut out = Vec::new();
        for run in block.buffer().layout_runs() {
            for g in run.glyphs {
                let face = system.0.db().face(g.font_id).expect("a face");
                out.push((face.families[0].0.clone(), face.weight.0, g.w));
            }
        }
        out
    }

    /// Through Bevy's real text layout: "¥600" made with the sign (U+E000) lays out as the sign's glyph from the signs font of
    /// the text's weight, then the digits from Poppins, at 18 and 24 pixels, Medium and Bold, every glyph with a width.
    #[test]
    fn the_sign_lays_out_from_the_signs_font_of_the_texts_weight() {
        let text = format!("{}600", firered_native_prototype::POKE_DOLLAR);
        for (poppins, weight) in [(crate::ui_tokens::POPPINS_MEDIUM, 500), (crate::ui_tokens::POPPINS_BOLD, 700)] {
            for size in [18., 24.] {
                let glyphs = lay_out(poppins, &text, size);
                assert_eq!(glyphs.len(), 4, "{glyphs:?}");
                let (family, w, width) = &glyphs[0];
                assert!(family.starts_with("FR3D Signs"), "the sign comes from the signs font, not {family:?}: {glyphs:?}");
                assert_eq!(*w, weight, "the sign's weight follows the text's: {glyphs:?}");
                assert!(*width > size * 0.4, "the sign has a width at {size}: {width}");
                assert!(glyphs[1..].iter().all(|(family, w, width)| family.starts_with("Poppins") && *w == weight && *width > 0.), "{glyphs:?}");
            }
        }
    }

    /// SELECT is drawn by the device in use: the N key cap on the keyboard, View on an Xbox pad, Create on a PlayStation pad; each lays
    /// out from the signs font of the text's weight with a width, and a keyboard text never holds a pad's sign.
    #[test]
    fn select_is_drawn_by_the_device_in_use() {
        use firered_native_prototype::{for_device, SelectDevice as D, CREATE_SIGN, KEY_N_SIGN, VIEW_SIGN};
        let written = format!("use {VIEW_SIGN} now");
        for (device, sign) in [(D::Keyboard, KEY_N_SIGN), (D::Xbox, VIEW_SIGN), (D::PlayStation, CREATE_SIGN)] {
            let text = for_device(&written, device);
            assert_eq!(text, format!("use {sign} now"));
            for (poppins, weight) in [(crate::ui_tokens::POPPINS_MEDIUM, 500), (crate::ui_tokens::POPPINS_BOLD, 700)] {
                let glyphs = lay_out(poppins, &text, 20.);
                let (family, w, width) = &glyphs[4];
                assert!(family.starts_with("FR3D Signs") && *w == weight && *width > 8., "{device:?}: {glyphs:?}");
            }
        }
        let keyboard = for_device(&written, D::Keyboard);
        assert!(!keyboard.contains(VIEW_SIGN) && !keyboard.contains(CREATE_SIGN), "a keyboard player sees no pad glyph");
    }

    /// The two fonts checked in are what tools/make_signs_font.py makes (the script's own --check): a font drawn by hand
    /// that drifts from the script, or a script changed without its output, fails here.
    #[test]
    fn the_checked_in_signs_fonts_are_what_the_script_makes() {
        let python = ["python", "python3", "py"]
            .into_iter()
            .find(|p| std::process::Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success()))
            .expect("python, which the data steps need as well");
        let out = std::process::Command::new(python).args(["-I", "tools/make_signs_font.py", "--check"]).output().expect("the script runs");
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
}

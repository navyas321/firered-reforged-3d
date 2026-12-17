//! The diploma (0.10.x D-1133; diploma.c): the picture FireRed shows when the game designer of the Celadon Condominiums gives the
//! diploma for a complete POKeDEX (`special ShowDiploma`, then the script's `waitstate`). FireRed's picture is the certificate's own frame, the
//! Kanto one, or the National one when HasAllMons holds (the background is scrolled 0x100 pixels, DiplomaInitScreen); the words are FireRed's text
//! window over it: the player's name centred, the sentence centred as one block, GAME FREAK from the middle (DiplomaPrintText).
//! The two pictures are made from the player's file (import_battle_art.py diploma_art: assets/battle/diploma_kanto.png and
//! diploma_national.png, 240 by 160), drawn three times as large, each pixel sharp. Without them the words alone are said in the text box
//! (field_screen.rs, ShowDiploma). A (the button the script waits for) closes it and the script goes on.
use super::field_screen::Field;
use super::persistence;
use super::ui_tokens::{Fonts, Type};
use bevy::prelude::*;

/// FireRed's picture is 240 by 160 pixels; it is drawn three times as large.
const SCALE: f32 = 3.;
const KANTO: &str = "battle/diploma_kanto.png";
const NATIONAL: &str = "battle/diploma_national.png";

/// The text of the diploma, FireRed's strings.c 963-967 with the player's name and the dex it names.
pub(super) fn words(player: &str, national: bool) -> [String; 3] {
    let pages = firered_native_prototype::diploma::pages(player, national);
    [pages[0].clone(), pages[1].clone(), pages[2].clone()]
}

/// The file of the picture for the dex the diploma names.
pub(super) fn picture(national: bool) -> &'static str {
    if national { NATIONAL } else { KANTO }
}

/// Whether the player's file gave the diploma's pictures (the importer's diploma_art).
pub(super) fn has_pictures() -> bool {
    let root = super::models::asset_root();
    root.join(KANTO).is_file() && root.join(NATIONAL).is_file()
}

#[derive(Resource, Default)]
pub(super) struct DiplomaScreen {
    root: Option<Entity>,
    drawn: Option<(bool, String)>,
}

/// Draws the diploma while the field has it open (`Field::diploma`), takes it down when the script closes it.
pub(super) fn draw(mut c: Commands, mut screen: ResMut<DiplomaScreen>, field: Res<Field>, session: Res<persistence::Session>, fonts: Option<Res<Fonts>>, server: Res<AssetServer>) {
    let Some(national) = field.diploma() else {
        if let Some(root) = screen.root.take() {
            c.entity(root).despawn();
        }
        screen.drawn = None;
        return;
    };
    let Some(fonts) = fonts else { return };
    let player = session.state.player_name().to_string();
    if screen.drawn.as_ref() == Some(&(national, player.clone())) {
        return;
    }
    if let Some(root) = screen.root.take() {
        c.entity(root).despawn();
    }
    screen.drawn = Some((national, player.clone()));
    let [name, sentence, maker] = words(&player, national);
    // The window of the text is at tile (0, 2): its strings are at y = 4, 30 and 105 under it (DiplomaPrintText), black on the picture (the text
    // palette is never loaded on this screen).
    let top = |y: f32| px((16. + y) * SCALE);
    let size = Type { bold: false, size: 8. * SCALE };
    let font = || {
        let mut f = fonts.font(size);
        f.line_height = bevy::text::LineHeight::Px(16. * SCALE);
        f
    };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100.), height: percent(100.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(super::ui_tokens::MENU_Z),
        ))
        .with_children(|root| {
            root.spawn((ImageNode::new(server.load(picture(national))), Node { width: px(240. * SCALE), height: px(160. * SCALE), ..default() })).with_children(|card| {
                let line = |card: &mut ChildSpawnerCommands, y: f32, text: String| {
                    card.spawn(Node { position_type: PositionType::Absolute, left: px(0.), width: px(240. * SCALE), top: top(y), justify_content: JustifyContent::Center, ..default() })
                        .with_children(|row| {
                            row.spawn((Text::new(text), font(), TextColor(Color::BLACK)));
                        });
                };
                line(card, 4., name);
                line(card, 30., sentence);
                card.spawn(Node { position_type: PositionType::Absolute, left: px(120. * SCALE), top: top(105.), ..default() }).with_children(|row| {
                    row.spawn((Text::new(maker), font(), TextColor(Color::BLACK)));
                });
            });
        })
        .id();
    screen.root = Some(root);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words are FireRed's (strings.c 963-967): the player's name, the sentence naming the dex HasAllMons says, GAME FREAK; the Kanto diploma
    /// is the Kanto picture and the National one is the other.
    #[test]
    fn the_diploma_says_its_words_over_the_picture_of_its_dex() {
        let [name, sentence, maker] = words("RED", false);
        assert_eq!((name.as_str(), maker.as_str()), ("PLAYER: RED", "GAME FREAK"));
        assert!(sentence.ends_with("the KANTO POKéDEX.") && words("RED", true)[1].ends_with("the NATIONAL POKéDEX."));
        assert_eq!((picture(false), picture(true)), ("battle/diploma_kanto.png", "battle/diploma_national.png"));
    }
}

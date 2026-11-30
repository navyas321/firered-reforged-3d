//! The choosing scene (0.10.0 S-4, O-7): while a script shows a Pokémon's picture (FireRed's `showmonpic`: the
//! three starters on Oak's table, and every gift after them), the field shows that Pokémon on the big disc as its
//! live 3D model (the POKéDEX's renderer, dex_model; without its model FireRed's own picture, then a letter), with its
//! name, its type chips and FireRed's category line, beside the script's own question and its YES / NO. `hidemonpic`,
//! or the script's end, takes it away. One rule for every `showmonpic`, nothing named.
use super::dex_model::DexModel;
use super::field_screen::Field;
use super::persistence::Session;
use super::portraits::Portraits;
use super::ui_icons::Icons;
use super::ui_parts::{self as parts, Kit};
use super::ui_tokens::{self as t, Fonts};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub(super) struct MonPic {
    root: Option<Entity>,
    drawn: Option<String>,
}

/// The model key of the Pokémon a script shows now, for the live model (dex_model follows it while the POKéDEX is
/// closed).
pub(super) fn shown_key(field: &Field, session: &Session) -> Option<String> {
    field.mon_pic.map(|species| super::models::species_key(&session.data, species))
}

/// The lines beside the picture: the name, then FireRed's category ("SEED POKéMON").
pub(super) fn lines(session: &Session, species: u16) -> (String, String) {
    let data = &session.data;
    let name = super::team_screen::species_name(data, species);
    let category = firered_native_prototype::core::species_to_national_dex(species)
        .and_then(|n| data.text.dex_categories.get(&n.to_string()).cloned())
        .map(|c| format!("{c} POKéMON"))
        .unwrap_or_default();
    (name, category)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut c: Commands,
    mut pic: ResMut<MonPic>,
    field: Res<Field>,
    session: Res<Session>,
    fonts: Option<Res<Fonts>>,
    icons: Option<Res<Icons>>,
    server: Res<AssetServer>,
    (portraits, live): (Res<Portraits>, Res<DexModel>),
) {
    let Some(species) = field.mon_pic else {
        if let Some(root) = pic.root.take() {
            c.entity(root).despawn();
        }
        pic.drawn = None;
        return;
    };
    let (Some(fonts), Some(icons)) = (fonts, icons) else { return };
    let key = super::models::species_key(&session.data, species);
    let model = live.picture(&key);
    let state = format!("{species} {} {}", model.is_some(), portraits.done);
    if pic.drawn.as_ref() == Some(&state) {
        return;
    }
    if let Some(root) = pic.root.take() {
        c.entity(root).despawn();
    }
    pic.drawn = Some(state);
    let picture = model.unwrap_or_else(|| portraits.of_kind(&server, &key));
    let (name, category) = lines(&session, species);
    let types = super::pokemon_screen::types(&session.data, species);
    let kit = Kit { fonts: &fonts, icons: &icons, mock: false };
    let root = c
        .spawn((
            Node { position_type: PositionType::Absolute, right: px(t::MARGIN), top: px(t::COLUMN_TOP), ..default() },
            GlobalZIndex(t::FIELD_HUD_Z),
        ))
        .with_children(|root| {
            parts::panel(root, Node { padding: UiRect::all(px(t::PANEL_PAD)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(t::CARD_ROW_GAP), ..default() }, |p| {
                parts::big_disc(p, &kit, Some(picture));
                p.spawn(kit.text(t::DETAIL_NAME, name, t::INK));
                p.spawn(Node { column_gap: px(t::CHIP_GAP), ..default() }).with_children(|row| {
                    for ty in types {
                        parts::type_chip(row, &kit, ty);
                    }
                });
                if !category.is_empty() {
                    p.spawn(kit.text(t::ROW_NAME, category, t::INK_SOFT));
                }
            });
        })
        .id();
    pic.root = Some(root);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The starters' lines are FireRed's: their names and categories (pokedex_text: SEED, TINYTURTLE, LIZARD).
    #[test]
    fn the_starters_are_shown_with_firered_s_name_and_category() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let session = Session::open(Default::default(), false, &mut game, &world);
        let id = |n: &str| session.data.ids[n];
        assert_eq!(lines(&session, id("SPECIES_BULBASAUR")), ("BULBASAUR".into(), "SEED POKéMON".into()));
        assert_eq!(lines(&session, id("SPECIES_SQUIRTLE")).1, "TINY TURTLE POKéMON".to_string());
        assert_eq!(lines(&session, id("SPECIES_CHARMANDER")).1, "LIZARD POKéMON".to_string());
    }

    /// #144's read: the chips beside a shown Pokémon are the types the rules in force give it, by the Summary's own
    /// path (`pokemon_screen::types` over the session's data, which MODERN BATTLES rewrites): CLEFAIRY is NORMAL under
    /// FireRed's rules and FAIRY under MODERN BATTLES.
    #[test]
    fn a_shown_pokemon_s_types_follow_the_rules_in_force() {
        let world = firered_native_prototype::World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = Session::open(Default::default(), false, &mut game, &world);
        let clefairy = session.data.ids["SPECIES_CLEFAIRY"];
        session.data.use_modern_numbers(false);
        let firered = super::super::pokemon_screen::types(&session.data, clefairy);
        session.data.use_modern_numbers(true);
        let modern = super::super::pokemon_screen::types(&session.data, clefairy);
        assert_eq!(firered, [0], "NORMAL");
        assert_ne!(modern, firered, "MODERN BATTLES' types");
        assert!(!modern.contains(&0), "{modern:?}");
    }
}

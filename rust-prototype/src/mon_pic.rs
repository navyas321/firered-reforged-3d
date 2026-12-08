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
    /// O-7 points 3 and 4: the panel slides in from the right when a script shows a Pokémon, and out when it is
    /// hidden (NO, or the scene's end). The moment it came, and the moment it began to leave (seconds, the game's clock).
    shown_at: f64,
    leaving_at: Option<f64>,
}

/// How long the panel takes to slide in or out (seconds).
pub(super) const SLIDE_SECONDS: f64 = 0.25;

/// How far the panel stands off its place at `elapsed` seconds into a slide: 1 all the way out (beyond the screen's
/// right edge), 0 in its place; eased so it slows as it lands.
pub(super) fn slide_out(elapsed: f64, leaving: bool) -> f32 {
    let p = (elapsed / SLIDE_SECONDS).clamp(0., 1.) as f32;
    let eased = 1. - (1. - p) * (1. - p);
    if leaving { eased } else { 1. - eased }
}

/// The panel's width with its margin, the distance a full slide moves it.
const SLIDE_DISTANCE: f32 = 420.;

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
    (portraits, live, time): (Res<Portraits>, Res<DexModel>, Res<Time>),
) {
    let now = time.elapsed_secs_f64();
    let Some(species) = field.mon_pic else {
        // Hidden: the panel slides out, then goes.
        if pic.root.is_some() {
            let since = *pic.leaving_at.get_or_insert(now);
            if now - since >= SLIDE_SECONDS {
                if let Some(root) = pic.root.take() {
                    c.entity(root).despawn();
                }
                pic.leaving_at = None;
            }
        }
        pic.drawn = None;
        return;
    };
    if pic.leaving_at.take().is_some() || pic.root.is_none() {
        // A Pokémon shown (again): it slides in from the start.
        pic.shown_at = now;
    }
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
            Node { position_type: PositionType::Absolute, right: px(t::MARGIN - SLIDE_DISTANCE), top: px(t::COLUMN_TOP), ..default() },
            GlobalZIndex(t::FIELD_HUD_Z),
            MonPicPanel,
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

/// The panel's root (the slide moves it).
#[derive(Component)]
pub(super) struct MonPicPanel;

/// Each frame of a slide: the panel's offset from its place, in or out.
pub(super) fn slide(pic: Res<MonPic>, time: Res<Time>, mut panels: Query<&mut Node, With<MonPicPanel>>) {
    let now = time.elapsed_secs_f64();
    let off = match pic.leaving_at {
        Some(at) => slide_out(now - at, true),
        None => slide_out(now - pic.shown_at, false),
    };
    for mut node in &mut panels {
        node.right = px(t::MARGIN - SLIDE_DISTANCE * off);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O-7: the panel starts beyond the screen's edge, lands in its place in SLIDE_SECONDS, slowing as it lands, and
    /// leaves the same way.
    #[test]
    fn the_panel_slides_in_and_out() {
        assert_eq!(slide_out(0., false), 1.);
        assert_eq!(slide_out(SLIDE_SECONDS, false), 0.);
        assert!(slide_out(SLIDE_SECONDS / 2., false) < 0.5, "eased: more than half the way in at half the time");
        assert_eq!(slide_out(0., true), 0.);
        assert_eq!(slide_out(SLIDE_SECONDS * 2., true), 1.);
    }

    /// The starters' lines are FireRed's: their names and categories (pokedex_text: SEED, TINYTURTLE, LIZARD).
    #[test]
    fn the_starters_are_shown_with_firered_s_name_and_category() {
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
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
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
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

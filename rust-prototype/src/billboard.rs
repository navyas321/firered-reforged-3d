//! A kind with no 3D model is drawn as FireRed's own picture standing on the ground and turned to the camera (0.21.0, the fallback that
//! makes the kinds past 151 playable before the Brilliant Diamond models arrive).
//!
//! What a kind with no model got before, by place: the battle drew nothing for it (only the camera's framing used a 0.7 m stand-in
//! height; the GHOST alone had a picture board, `battle_stage::ghost_board`); a visible wild Pokemon was a shaking tuft of grass
//! (`roaming`); a party card, the POKEDEX and the evolution screen already showed the front picture flat (`portraits::fallback`).
//!
//! Here: the pure decisions (which file, which size, which way it faces), each one tested, and the system that turns every
//! `Billboard` to the scene camera. The battle's boards are made in `battle_stage::battle_boards`, the field's in `roaming::update`.
//!
//! The pictures are the ones tools/import_battle_art.py makes from the player's own file: front for the foe, back for the player's side
//! (FireRed's own rule: battler number's low bit), the shiny pair when the Pokemon is shiny.
use super::models;
use bevy::prelude::*;

/// A board that turns to face the scene camera each frame (about the upright axis only: a picture never leans).
#[derive(Component)]
pub(super) struct Billboard;

/// The picture's size on a field board, in metres (the frame, which is 64 by 64 pixels in FireRed); `roaming` scales it while the Pokemon
/// emerges or leaves.
#[derive(Component)]
pub(super) struct BoardSize(pub f32);

/// Which of a kind's two battle pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// The foe's (gMonFrontPicTable).
    Front,
    /// The player's (gMonBackPicTable).
    Back,
}

/// The side a battler number shows: FireRed's battler numbers have the player's on the even ones.
pub(super) fn side_of(battler: usize) -> Side {
    if battler & 1 == 1 { Side::Front } else { Side::Back }
}

/// The 64 px picture frame of a battle sprite, in metres. FireRed draws every kind in the same 64 by 64 frame and the kind's own art fills
/// as much of it as it does there, so a big kind is big and a small one small, as against the frame. A middle-sized kind's model stands
/// about this high (the GHOST's board, which this is the size of).
pub(super) const BATTLE_FRAME_M: f32 = 1.4;

/// The key whose picture a look is drawn as: FireRed has no picture of an Alolan form (only Let's Go's model has one), so with no model it
/// is its kind's picture (`models::Catalog::entry` falls back the same way for the model).
pub(super) fn picture_kind(key: &str) -> &str {
    key.strip_suffix("_alola").unwrap_or(key)
}

/// The picture file (under the assets) of `key` on `side`; the shiny pair when `shiny`.
pub(super) fn picture_file(key: &str, side: Side, shiny: bool) -> String {
    let key = picture_kind(key);
    let lower = key.to_lowercase();
    match (side, shiny) {
        (Side::Front, false) => super::battle_screen::sprite_path(&lower, true),
        (Side::Back, false) => super::battle_screen::sprite_path(&lower, false),
        (Side::Front, true) => format!("battle/{lower}_front_shiny.png"),
        (Side::Back, true) => format!("battle/{lower}_shiny.png"),
    }
}

/// The file to draw: the shiny picture when shiny and there, else the plain one when there, else nothing. `has` says whether a file exists.
pub(super) fn picture_if_there(mut has: impl FnMut(&str) -> bool, key: &str, side: Side, shiny: bool) -> Option<String> {
    if shiny {
        let file = picture_file(key, side, true);
        if has(&file) {
            return Some(file);
        }
    }
    Some(picture_file(key, side, false)).filter(|file| has(file))
}

/// The picture a battler is drawn as when its kind has no model (the caller asks only for a kind the catalog does not hold; None: no picture
/// file is there).
pub(super) fn battle_file(has: impl FnMut(&str) -> bool, key: &str, battler: usize, shiny: bool) -> Option<String> {
    picture_if_there(has, key, side_of(battler), shiny)
}

/// The picture a wild Pokemon on the field is drawn as when its kind has no model: the front one, facing the camera (a wild Pokemon's
/// personality is not made until the battle, so it is drawn plain).
pub(super) fn field_file(has_model: bool, has: impl FnMut(&str) -> bool, key: &str) -> Option<String> {
    if has_model {
        return None;
    }
    // A shiny wild with no model wears its kind's shiny key (`models::worn_key`): its board is the kind's front in the shiny colours.
    let (kind, shiny) = kind_and_shiny(key);
    picture_if_there(has, kind, Side::Front, shiny)
}
/// A worn key's kind and whether it is the shiny one (`models::worn_key` keeps `_shiny` for a kind with no model).
pub(super) fn kind_and_shiny(key: &str) -> (&str, bool) {
    match key.strip_suffix(super::models::SHINY) {
        Some(kind) => (kind, true),
        None => (key, false),
    }
}

/// The picture the player's following Pokemon is drawn as when its look has no model (design 2.4, "Following Pokemon"): the front one, in its
/// shiny colours when it is shiny (the player's own Pokemon, whose personality is known; a wild one on the field is drawn plain). The caller
/// asks only for a look the catalog holds no model of.
pub(super) fn follower_file(has: impl FnMut(&str) -> bool, key: &str, shiny: bool) -> Option<String> {
    picture_if_there(has, key, Side::Front, shiny)
}

/// Whether a field board is mirrored: FireRed draws a front picture looking to the left of the screen (toward the player's side), so a
/// Pokemon walking toward the camera's right shows the picture turned the other way (design 2.4: it mirrors to face the way it goes).
/// `face` is its heading on the ground (x, z), `right` the camera's right.
pub(super) fn mirrored(face: [f32; 2], right: Vec3) -> bool {
    face[0] * right.x + face[1] * right.z > 0.
}

/// The follower's board (`follower_board`).
#[derive(Component)]
pub(super) struct FollowerBoard(String);

/// The player's following Pokemon drawn as its picture when its look has no model (follow_field.rs `Follow::card`): where the trail has it,
/// on the ground, in its height class, as big as its ball's coming out has it, turned to the camera and mirrored to the way it walks; gone
/// while it is put away or when another Pokemon follows.
#[allow(clippy::too_many_arguments)]
pub(super) fn follower_board(
    mut c: Commands,
    follow: Res<super::follow_field::Follow>,
    s: Res<super::Simulation>,
    p: Res<super::Preferences>,
    scenery: Res<models::Scenery>,
    server: Res<AssetServer>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    camera: Single<&Transform, (With<super::SceneCamera>, Without<FollowerBoard>)>,
    mut boards: Query<(Entity, &FollowerBoard, &mut Transform, &mut Visibility)>,
) {
    let want = follow.card.as_ref().zip(follow.drawn);
    let right = camera.right().as_vec3();
    for (e, board, mut at, mut visible) in &mut boards {
        let Some(((file, size), d)) = want.filter(|((file, _), _)| *file == board.0) else {
            c.entity(e).despawn();
            continue;
        };
        let flip = if mirrored(d.face, right) { -1. } else { 1. };
        let size = size * d.pop;
        at.translation = Vec3::new(d.at[0], d.lift + size * 0.5 + scenery.ground(p.letsgo_scenery, &s.game.map, d.at[0], d.at[1]), d.at[1]);
        at.scale = Vec3::new(flip * size.max(0.001), size.max(0.001), 1.);
        let shown = if d.pop > 0.02 { Visibility::Inherited } else { Visibility::Hidden };
        if *visible != shown {
            *visible = shown;
        }
    }
    let Some(((file, _), _)) = want else { return };
    if boards.iter().any(|(_, board, _, _)| board.0 == *file) {
        return;
    }
    let (mesh, material) = parts(&server, &mut meshes, &mut materials, file);
    c.spawn((FollowerBoard(file.clone()), Billboard, Mesh3d(mesh), MeshMaterial3d(material), Transform::default(), Visibility::Hidden));
}

/// The height classes of the field: a board's frame height in metres by the kind's height (the POKEDEX's decimetres). The kind's art fills
/// most of its 64 px frame, so the frame is a little taller than the kind; a kind with no height known is a middle one.
pub(super) fn field_frame_m(height_dm: Option<u16>) -> f32 {
    match height_dm {
        None => 1.0,
        Some(h) if h <= 5 => 0.7,
        Some(h) if h <= 10 => 1.1,
        Some(h) if h <= 15 => 1.6,
        Some(h) if h <= 25 => 2.3,
        Some(_) => 3.2,
    }
}

/// A kind's height in decimetres from the data, by its model key (the one key rule, battle::kind_key_of).
pub(super) fn height_dm(data: &firered_native_prototype::core::Data, key: &str) -> Option<u16> {
    let key = picture_kind(kind_and_shiny(key).0);
    let id = data.ids.iter().find(|(k, _)| k.strip_prefix("SPECIES_").is_some_and(|n| firered_native_prototype::battle::kind_key_of(n) == key))?.1;
    data.species.get(id).map(|s| s.height_dm).filter(|h| *h > 0)
}

/// Whether the file is there under the assets (what the importer made from the player's own file).
pub(super) fn exists(file: &str) -> bool {
    models::asset_root().join(file).is_file()
}

/// The turn that makes a board (facing +Z) face a camera at `eye` from `at`, about the upright axis only.
pub(super) fn yaw_toward(at: Vec3, eye: Vec3) -> Quat {
    let d = eye - at;
    if d.x.abs() < 1e-4 && d.z.abs() < 1e-4 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_y(d.x.atan2(d.z))
}

/// The board's mesh and its picture's material (unlit, clear where the picture is clear, seen from both sides).
pub(super) fn parts(server: &AssetServer, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, file: &str) -> (Handle<Mesh>, Handle<StandardMaterial>) {
    let picture: Handle<Image> = server.load(file.to_owned());
    (
        meshes.add(Rectangle::new(1., 1.)),
        materials.add(StandardMaterial { base_color_texture: Some(picture), unlit: true, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() }),
    )
}

/// Turns every `Billboard` to the scene camera. Runs after the cameras are placed.
pub(super) fn face(camera: Single<&Transform, (With<super::SceneCamera>, Without<Billboard>)>, mut boards: Query<&mut Transform, With<Billboard>>) {
    let eye = camera.translation;
    for mut t in &mut boards {
        let turned = yaw_toward(t.translation, eye);
        if t.rotation != turned {
            t.rotation = turned;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there(files: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |f| files.contains(&f)
    }

    #[test]
    fn the_foe_gets_the_front_picture_and_the_player_the_back_one() {
        assert_eq!((side_of(0), side_of(1), side_of(2), side_of(3)), (Side::Back, Side::Front, Side::Back, Side::Front));
        assert_eq!(picture_file("chikorita", Side::Front, false), "battle/chikorita_front.png");
        assert_eq!(picture_file("chikorita", Side::Back, false), "battle/chikorita.png");
        assert_eq!(picture_file("Chikorita", Side::Front, true), "battle/chikorita_front_shiny.png");
        assert_eq!(picture_file("chikorita", Side::Back, true), "battle/chikorita_shiny.png");
        // The first ten kept their old names.
        assert_eq!(picture_file("squirtle", Side::Front, false), "battle/squirtle.png");
        assert_eq!(picture_file("squirtle", Side::Back, false), "battle/squirtle_back.png");
    }

    #[test]
    fn a_kind_with_no_model_gets_the_billboard_in_battle() {
        let files = there(&["battle/chikorita_front.png", "battle/chikorita.png", "battle/chikorita_front_shiny.png", "battle/chikorita_shiny.png"]);
        // A foe (battler 1) is the front picture, the player's (battler 0) the back one; a double's second ones the same way.
        assert_eq!(battle_file(&files, "chikorita", 1, false).as_deref(), Some("battle/chikorita_front.png"));
        assert_eq!(battle_file(&files, "chikorita", 0, false).as_deref(), Some("battle/chikorita.png"));
        assert_eq!(battle_file(&files, "chikorita", 3, false).as_deref(), Some("battle/chikorita_front.png"));
        assert_eq!(battle_file(&files, "chikorita", 2, false).as_deref(), Some("battle/chikorita.png"));
        // One with no picture file gets nothing (the stage frames it as before).
        assert_eq!(battle_file(&files, "lugia", 1, false), None);
    }

    #[test]
    fn a_shiny_pokemon_gets_the_shiny_pictures() {
        let both = there(&["battle/chikorita_front.png", "battle/chikorita.png", "battle/chikorita_front_shiny.png", "battle/chikorita_shiny.png"]);
        assert_eq!(battle_file(&both, "chikorita", 1, true).as_deref(), Some("battle/chikorita_front_shiny.png"));
        assert_eq!(battle_file(&both, "chikorita", 0, true).as_deref(), Some("battle/chikorita_shiny.png"));
        // Pictures made before the shiny ones came: the plain picture, never nothing.
        let plain = there(&["battle/chikorita_front.png"]);
        assert_eq!(battle_file(&plain, "chikorita", 1, true).as_deref(), Some("battle/chikorita_front.png"));
    }

    #[test]
    fn a_kind_with_no_model_gets_the_front_billboard_on_the_field() {
        let files = there(&["battle/chikorita_front.png", "battle/chikorita.png"]);
        assert_eq!(field_file(false, &files, "chikorita").as_deref(), Some("battle/chikorita_front.png"));
        assert_eq!(field_file(true, &files, "chikorita"), None, "a kind with its model is drawn as the model");
        assert_eq!(field_file(false, &files, "lugia"), None, "no picture: the grass tuft, as before");
    }

    /// A shiny wild with no model (its worn key keeps `_shiny`, models::worn_key) stands as its kind's shiny front, and as the plain
    /// front when an install has no shiny one; its height class is its kind's (the 0.19.x regression the read of #814 found: the
    /// shiny key named no file and no kind, so it stood as a grass tuft).
    #[test]
    fn a_shiny_wild_with_no_model_stands_as_its_shiny_front() {
        let both = there(&["battle/raikou_front.png", "battle/raikou_front_shiny.png"]);
        assert_eq!(field_file(false, &both, "raikou_shiny").as_deref(), Some("battle/raikou_front_shiny.png"));
        let plain = there(&["battle/raikou_front.png"]);
        assert_eq!(field_file(false, &plain, "raikou_shiny").as_deref(), Some("battle/raikou_front.png"));
        assert_eq!(kind_and_shiny("raikou_shiny"), ("raikou", true));
        assert_eq!(kind_and_shiny("raikou"), ("raikou", false));
    }

    #[test]
    fn the_field_frame_grows_with_the_height_class() {
        let sizes: Vec<f32> = [1, 5, 6, 10, 11, 15, 16, 25, 26, 90].iter().map(|h| field_frame_m(Some(*h))).collect();
        assert!(sizes.windows(2).all(|w| w[0] <= w[1]), "{sizes:?}");
        assert_eq!(field_frame_m(Some(5)), field_frame_m(Some(1)));
        assert!(field_frame_m(Some(6)) > field_frame_m(Some(5)) && field_frame_m(Some(90)) > field_frame_m(Some(25)));
        assert_eq!(field_frame_m(None), 1.0);
    }

    #[test]
    fn a_board_turns_to_the_camera_about_the_upright_axis() {
        let at = Vec3::new(2., 0.7, 3.);
        for eye in [Vec3::new(2., 5., 9.), Vec3::new(8., 3., 3.), Vec3::new(-4., 1., -1.), Vec3::new(2., 9., -7.)] {
            let facing = yaw_toward(at, eye) * Vec3::Z;
            let want = Vec3::new(eye.x - at.x, 0., eye.z - at.z).normalize();
            assert!((facing - want).length() < 1e-4, "{eye}: {facing} vs {want}");
            assert!(facing.y.abs() < 1e-6, "never leans");
        }
        assert_eq!(yaw_toward(at, Vec3::new(2., 20., 3.)), Quat::IDENTITY, "straight above: it keeps its turn");
    }

    #[test]
    fn the_follower_gets_its_front_picture_in_its_colours_and_turns_the_way_it_walks() {
        let files = there(&["battle/chikorita_front.png", "battle/chikorita_front_shiny.png"]);
        assert_eq!(follower_file(&files, "chikorita", false).as_deref(), Some("battle/chikorita_front.png"));
        assert_eq!(follower_file(&files, "chikorita", true).as_deref(), Some("battle/chikorita_front_shiny.png"));
        // The camera looks along -Z with +X to its right: walking right is mirrored, walking left, toward or away from it is not.
        assert!(mirrored([1., 0.], Vec3::X) && !mirrored([-1., 0.], Vec3::X) && !mirrored([0., 1.], Vec3::X) && !mirrored([0., -1.], Vec3::X));
    }

    /// The looks FireRed gives, as (key, species number, whether it is a kind): its 386 kinds (numbers 1 to 251 and 277 to 411), UNOWN's letters
    /// B to Z, ! and ?, CASTFORM's three other looks and DEOXYS's ATTACK Forme (FireRed has no other forms: no DEFENSE or SPEED Forme, and no
    /// picture that differs by gender, so none is counted).
    fn census_looks(data: &firered_native_prototype::core::Data) -> Vec<(String, u16, bool)> {
        use firered_native_prototype::fr_forms;
        let mut looks: Vec<(String, u16, bool)> = (1..=251).chain(277..=411).map(|n| (crate::models::species_key(data, n), n, true)).collect();
        assert_eq!(looks.iter().filter(|(k, ..)| !k.starts_with('#')).count(), 386, "every number is a kind");
        let id = |k: &str| *data.ids.get(k).unwrap_or_else(|| panic!("{k}"));
        let (unown, castform, deoxys) = (id(fr_forms::unown::SPECIES), id("SPECIES_CASTFORM"), id(fr_forms::deoxys::SPECIES));
        looks.extend((1..fr_forms::unown::FORMS).map(|letter| (fr_forms::unown::key(letter), unown, false)));
        looks.extend((1..4).map(|look| (fr_forms::castform::Look::from_number(look).key().to_string(), castform, false)));
        looks.push((fr_forms::deoxys::KEY.to_string(), deoxys, false));
        looks
    }

    fn census_files() -> std::collections::HashSet<String> {
        include_str!("../tools/battle-art-files.txt").lines().map(|f| format!("battle/{f}")).collect()
    }

    /// The chain on both installs: one that holds a look's model (and its shiny one) draws the model and no picture; one that holds none draws
    /// FireRed's picture (the key `worn_key_in` gives, `field_file`, the places' own rules), for every look, plain and shiny.
    #[test]
    fn a_look_is_its_model_when_the_catalog_holds_it_and_its_picture_when_it_does_not() {
        use std::collections::HashSet;
        let data = firered_native_prototype::core::Data::source();
        let files = census_files();
        let has = |f: &str| files.contains(f);
        let mut misses = Vec::new();
        for (key, ..) in census_looks(&data) {
            for shiny in [false, true] {
                let holds: HashSet<String> = [key.clone(), format!("{key}{}", crate::models::SHINY)].into();
                let worn = crate::models::worn_key_in(Some(&holds), key.clone(), shiny);
                if !holds.contains(&worn) || field_file(holds.contains(&worn), has, &worn).is_some() {
                    misses.push(format!("{key}: shiny {shiny}: with its model held it is not drawn as the model ({worn})"));
                }
                let none = HashSet::new();
                let worn = crate::models::worn_key_in(Some(&none), key.clone(), shiny);
                if field_file(none.contains(&worn), has, &worn).is_none() {
                    misses.push(format!("{key}: shiny {shiny}: with no model held it has no picture ({worn})"));
                }
            }
        }
        for miss in &misses {
            println!("chain miss: {miss}");
        }
        assert!(misses.is_empty(), "{} looks break the chain (printed above)", misses.len());
    }

    /// The 18 Alolan forms and the 15 Megas have no FireRed picture: with their own model held they are drawn by it (plain and shiny), and
    /// with it not held they are drawn as the kind they are a form of (`drawn_key_in`), whose picture is there, front and back, plain and shiny.
    #[test]
    fn the_alolan_forms_and_the_megas_fall_back_to_their_kinds_picture() {
        use std::collections::HashSet;
        let data = firered_native_prototype::core::Data::source();
        let files = census_files();
        let has = |f: &str| files.contains(f);
        let shiny_suffix = crate::models::SHINY;
        let mut forms: Vec<(String, String)> = data.forms.all().iter().map(|r| (r.key.clone(), crate::models::species_key(&data, r.kind))).collect();
        forms.extend(firered_native_prototype::mega::forms().iter().map(|f| (f.key.clone(), f.kind_key.clone())));
        assert_eq!(forms.len(), 18 + 15);
        let mut misses = Vec::new();
        for (key, kind) in &forms {
            let both: HashSet<String> = [key.clone(), format!("{key}{shiny_suffix}")].into();
            let kind_only: HashSet<String> = [kind.clone()].into();
            let nothing = HashSet::new();
            for wanted in [key.clone(), format!("{key}{shiny_suffix}")] {
                if crate::models::drawn_key_in(&both, &wanted, kind) != wanted {
                    misses.push(format!("{wanted}: its own model is held and is not drawn"));
                }
                for held in [&kind_only, &nothing] {
                    if crate::models::drawn_key_in(held, &wanted, kind) != *kind {
                        misses.push(format!("{wanted}: with no model of its own it is not drawn as {kind}"));
                    }
                }
            }
            let only_plain: HashSet<String> = [key.clone()].into();
            if crate::models::drawn_key_in(&only_plain, &format!("{key}{shiny_suffix}"), kind) != *key {
                misses.push(format!("{key}: a shiny with only the plain model held is not drawn as the plain model"));
            }
            for shiny in [false, true] {
                for battler in 0..2 {
                    if battle_file(has, kind, battler, shiny).is_none() {
                        misses.push(format!("{key}: its kind {kind} has no picture, battler {battler}, shiny {shiny}"));
                    }
                }
                if follower_file(has, kind, shiny).is_none() {
                    misses.push(format!("{key}: its kind {kind} has no follower picture, shiny {shiny}"));
                }
            }
        }
        // The places ask for an Alolan form by its own key (`models::species_form_key`) when it has no model: its picture is its kind's.
        for row in data.forms.all() {
            let kind = crate::models::species_key(&data, row.kind);
            for shiny in [false, true] {
                let want = picture_file(&kind, Side::Front, shiny);
                for (place, got) in [("follower", follower_file(has, &row.key, shiny)), ("battle", battle_file(has, &row.key, 1, shiny))] {
                    if got.as_deref() != Some(want.as_str()) {
                        misses.push(format!("{}: asked by its own key, the {place} picture is {got:?}, not {want}, shiny {shiny}", row.key));
                    }
                }
            }
            let menu = crate::portraits::pick(has, &row.key);
            if menu != crate::portraits::Pick::Front(picture_file(&kind, Side::Front, false)) {
                misses.push(format!("{}: menus: {menu:?}", row.key));
            }
            if !has(&crate::portraits::icon_path(&row.key)) {
                misses.push(format!("{}: icon {}", row.key, crate::portraits::icon_path(&row.key)));
            }
        }
        for miss in &misses {
            println!("form miss: {miss}");
        }
        assert!(misses.is_empty(), "{} forms miss a look (printed above)", misses.len());
    }

    /// battle-152-plus-pictures-census (the Brilliant Diamond fallback: a look with no model is FireRed's own picture): with no Brilliant Diamond file, every look
    /// FireRed gives (its 386 kinds, numbers 1 to 251 and 277 to 411, and its own forms by `fr_forms`: UNOWN's 28 letters, CASTFORM's four
    /// looks, DEOXYS's ATTACK Forme) finds its picture among the files Setup makes from the player's FireRed file (tools/battle-art-files.txt:
    /// exactly what tools/import_battle_art.py makes, test_species_art.py), in every place, plain and shiny, through the places' own functions:
    /// - the battle: the foe's front and the player's back picture of each battler number (`battle_file`);
    /// - the field: a wild one's front picture (`field_file`), and the follower's in its own colours (`follower_file`);
    /// - the menus (the summary, the team, the boxes, the POKEDEX, the HALL OF FAME: `portraits::fallback`): the front picture
    ///   (`portraits::pick`), never the icon or the letter; and each kind's icon, the POKEDEX list's (`portraits::icon_path`);
    /// - its cry: one of the 388 samples tools/import_sound.py unpacks (CRY_COUNT; `sound::cry_id`, SpeciesToCryId; a form sounds as its kind).
    /// The 18 Alolan forms and the 15 Mega Evolutions are Let's Go's models (FireRed has no picture of them): each is a form of a Kanto kind
    /// (1 to 151), whose Let's Go model is drawn until the form's own is there (`models::drawn_key`, `models::Catalog::entry`).
    /// Each miss is printed; the known list is empty.
    #[test]
    fn every_kind_and_form_has_a_look_in_every_place() {
        let data = firered_native_prototype::core::Data::source();
        let files = census_files();
        let has = |f: &str| files.contains(f);
        let looks = census_looks(&data);
        assert_eq!(looks.len(), 386 + 27 + 3 + 1);
        let mut misses = Vec::new();
        for (key, species, kind) in &looks {
            for shiny in [false, true] {
                for battler in 0..4 {
                    let want = picture_file(key, side_of(battler), shiny);
                    if battle_file(has, key, battler, shiny).as_ref() != Some(&want) {
                        misses.push(format!("{key}: battle, battler {battler}, shiny {shiny}: {want}"));
                    }
                }
                let want = picture_file(key, Side::Front, shiny);
                if follower_file(has, key, shiny).as_ref() != Some(&want) {
                    misses.push(format!("{key}: follower, shiny {shiny}: {want}"));
                }
            }
            let front = picture_file(key, Side::Front, false);
            if field_file(false, has, key).as_ref() != Some(&front) {
                misses.push(format!("{key}: field: {front}"));
            }
            if crate::portraits::pick(has, key) != crate::portraits::Pick::Front(front.clone()) {
                misses.push(format!("{key}: menus: {:?}", crate::portraits::pick(has, key)));
            }
            if *kind && !has(&crate::portraits::icon_path(key)) {
                misses.push(format!("{key}: POKEDEX icon {}", crate::portraits::icon_path(key)));
            }
            // tools/import_sound.py CRY_COUNT: the samples cry-0 to cry-387.
            if !firered_native_prototype::sound::cry_id(*species).is_some_and(|c| c < 388) {
                misses.push(format!("{key}: cry of species {species}: {:?}", firered_native_prototype::sound::cry_id(*species)));
            }
        }
        // Let's Go's forms: each a form of a Kanto kind.
        for row in data.forms.all() {
            if !(1..=151).contains(&row.kind) {
                misses.push(format!("{}: an Alolan form of species {}", row.key, row.kind));
            }
        }
        for form in firered_native_prototype::mega::forms() {
            if !(1..=151).any(|n| crate::models::species_key(&data, n) == form.kind_key) {
                misses.push(format!("{}: a Mega Evolution of {}", form.key, form.kind_key));
            }
        }
        assert_eq!((data.forms.all().len(), firered_native_prototype::mega::forms().len()), (18, 15));
        for miss in &misses {
            println!("look census miss: {miss}");
        }
        assert!(misses.is_empty(), "{} looks miss a place (printed above)", misses.len());
    }
}

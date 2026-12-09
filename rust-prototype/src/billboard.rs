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

/// The picture file (under the assets) of `key` on `side`; the shiny pair when `shiny`.
pub(super) fn picture_file(key: &str, side: Side, shiny: bool) -> String {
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

/// The picture a battler is drawn as when its kind has no model (None: it has one, or no picture file is there either).
pub(super) fn battle_file(has_model: bool, has: impl FnMut(&str) -> bool, key: &str, battler: usize, shiny: bool) -> Option<String> {
    if has_model {
        return None;
    }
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
    let key = kind_and_shiny(key).0;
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
        assert_eq!(battle_file(false, &files, "chikorita", 1, false).as_deref(), Some("battle/chikorita_front.png"));
        assert_eq!(battle_file(false, &files, "chikorita", 0, false).as_deref(), Some("battle/chikorita.png"));
        assert_eq!(battle_file(false, &files, "chikorita", 3, false).as_deref(), Some("battle/chikorita_front.png"));
        assert_eq!(battle_file(false, &files, "chikorita", 2, false).as_deref(), Some("battle/chikorita.png"));
        // A kind that has its model keeps it; one with no picture file either gets nothing (the stage frames it as before).
        assert_eq!(battle_file(true, &files, "chikorita", 1, false), None);
        assert_eq!(battle_file(false, &files, "lugia", 1, false), None);
    }

    #[test]
    fn a_shiny_pokemon_gets_the_shiny_pictures() {
        let both = there(&["battle/chikorita_front.png", "battle/chikorita.png", "battle/chikorita_front_shiny.png", "battle/chikorita_shiny.png"]);
        assert_eq!(battle_file(false, &both, "chikorita", 1, true).as_deref(), Some("battle/chikorita_front_shiny.png"));
        assert_eq!(battle_file(false, &both, "chikorita", 0, true).as_deref(), Some("battle/chikorita_shiny.png"));
        // Pictures made before the shiny ones came: the plain picture, never nothing.
        let plain = there(&["battle/chikorita_front.png"]);
        assert_eq!(battle_file(false, &plain, "chikorita", 1, true).as_deref(), Some("battle/chikorita_front.png"));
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
}

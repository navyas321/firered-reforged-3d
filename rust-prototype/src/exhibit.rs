//! A close look at a thing (0.10.5; the Pewter Museum's fossil pictures, and every later "look closely at" in FireRed: the S.S. ANNE's
//! and the Museum's exhibits, the Fossil lab). FireRed shows a picture in a window while a script says its line
//! (script_menu.c OpenMuseumFossilPic / CloseMuseumFossilPic: the sprite of the species in VAR_0x8004, a window at the tile
//! VAR_0x8005, VAR_0x8006, opened at the command and closed at the second). Here the game shows the thing itself: its model,
//! large and lit, in front of the player, the room dimmed behind it, the camera framing it, FireRed's text under it in the
//! usual box; at FireRed's closing command the view ends and the camera is the world's own again (nothing is kept: the camera
//! override is worked out every frame from what the field says is being shown).
//!
//! The field says what is shown (`Field::exhibit`, the species a script named); this file decides what that looks like.
use super::{field_screen::Field, models, persistence::Session, presentation, Simulation};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use firered_native_prototype::Game;

/// How far in front of the player the thing hangs, and how high (metres).
const AHEAD: f32 = 1.6;
const HEIGHT: f32 = 1.25;
/// The longest side of the thing as drawn (metres).
const SIZE: f32 = 1.5;
/// How far behind the thing the camera stands, and how far above its middle.
const BOOM: f32 = 2.6;
const RISE: f32 = 0.25;
/// What is left of the room's light while the thing is shown.
const DIM: f32 = 0.18;

/// Where the camera stands and what it looks at while a thing is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Closeup {
    pub eye: Vec3,
    pub target: Vec3,
}
/// Where the thing is shown: in front of the player, as he faces.
pub(super) fn stage(game: &Game) -> Vec3 {
    let ahead = Vec3::new(game.facing.0 as f32, 0., game.facing.1 as f32).normalize_or_zero();
    Vec3::new(game.position.0 as f32, 0., game.position.1 as f32) + ahead * AHEAD + Vec3::Y * HEIGHT
}
/// The camera's close view while a thing is shown (`shown`: a model is on the stage), None otherwise: the world's camera.
pub(super) fn closeup(shown: bool, game: &Game) -> Option<Closeup> {
    shown.then(|| {
        let target = stage(game);
        let ahead = Vec3::new(game.facing.0 as f32, 0., game.facing.1 as f32).normalize_or_zero();
        Closeup { eye: target - ahead * BOOM + Vec3::Y * RISE, target }
    })
}

#[derive(Component)]
pub(super) struct ExhibitPart;

/// What the close view is now: the camera's close view (read by presentation::animate) and what stands on the stage.
#[derive(Resource, Default)]
pub(super) struct View {
    pub closeup: Option<Closeup>,
    /// The species shown, and the room's light as it was (restored at the end).
    on: Option<(u16, Vec<Entity>, f32, f32)>,
}

/// The model key shown for a species the script named, if the table has one.
pub(super) fn key_of(session: &Session, species: u16) -> Option<&'static str> {
    let table = firered_native_prototype::people_models::table();
    table.exhibits.iter().find(|(name, _)| session.data.ids.get(name.as_str()) == Some(&species)).map(|(_, key)| key.as_str())
}

/// Puts the thing on the stage when the field starts to show one, takes it away when the field stops (PreUpdate order does not
/// matter: the field's command is read here a frame later at most).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    field: Res<Field>,
    s: Res<Simulation>,
    session: Res<Session>,
    catalog: Res<models::Catalog>,
    mut view: ResMut<View>,
    mut ambient: ResMut<AmbientLight>,
    mut suns: Query<&mut DirectionalLight, With<presentation::SceneSun>>,
    mut close: ResMut<presentation::CameraClose>,
) {
    let wanted = field.exhibit();
    let shown = view.on.as_ref().map(|o| o.0);
    if wanted == shown {
        if view.on.is_some() {
            view.closeup = closeup(true, &s.game);
        }
        return;
    }
    // The old one goes (the light is given back, the camera is the world's again).
    if let Some((_, parts, ambient_was, sun_was)) = view.on.take() {
        for e in parts {
            c.entity(e).despawn();
        }
        ambient.brightness = ambient_was;
        for mut sun in &mut suns {
            sun.illuminance = sun_was;
        }
        view.closeup = None;
        close.0 = false;
    }
    let Some(species) = wanted else { return };
    let Some(key) = key_of(&session, species).filter(|k| catalog.has(k)) else { return };
    let at = stage(&s.game);
    let extent = catalog.extent(key);
    let scale = if extent > 0. { SIZE / extent } else { 1. };
    // The model faces the camera: its front is toward the player.
    let yaw = (-(s.game.facing.0 as f32)).atan2(-(s.game.facing.1 as f32));
    let model = c
        .spawn((
            ExhibitPart,
            SceneRoot(catalog.scene(key)),
            Transform::from_translation(at - Vec3::Y * (SIZE * 0.5)).with_scale(Vec3::splat(scale)).with_rotation(Quat::from_rotation_y(yaw)),
            NotShadowCaster,
            NotShadowReceiver,
        ))
        .id();
    let toward = Vec3::new(-(s.game.facing.0 as f32), 0., -(s.game.facing.1 as f32));
    let light = c
        .spawn((
            ExhibitPart,
            PointLight { color: Color::srgb(1., 0.95, 0.85), intensity: 2_500_000., range: 9., shadows_enabled: false, ..default() },
            Transform::from_translation(at + toward * 1.6 + Vec3::Y * 1.0),
        ))
        .id();
    let ambient_was = ambient.brightness;
    ambient.brightness = ambient_was * DIM;
    let mut sun_was = 0.;
    for mut sun in &mut suns {
        sun_was = sun.illuminance;
        sun.illuminance = sun_was * DIM;
    }
    close.0 = true;
    view.closeup = closeup(true, &s.game);
    view.on = Some((species, vec![model, light], ambient_was, sun_was));
}

#[cfg(test)]
mod tests {
    use super::*;
    use firered_native_prototype::{Cell, World};

    fn game_facing(position: Cell, facing: Cell) -> Game {
        let world = World::load(std::path::Path::new("data/world.json")).unwrap();
        let mut game = Game::new(&world, "pewter_museum");
        game.position = position;
        game.facing = facing;
        game
    }

    /// The close view hangs the thing in front of the player and puts the camera behind it, looking at it; nothing shown is the
    /// world's camera.
    #[test]
    fn the_closeup_frames_what_is_in_front_of_the_player() {
        let game = game_facing(Cell(10, 8), Cell(0, -1));
        let view = closeup(true, &game).unwrap();
        assert_eq!(view.target, stage(&game));
        assert!(view.target.z < 8. && (view.target.x - 10.).abs() < 1e-5, "in front of him, north");
        assert!(view.eye.z > view.target.z && (view.eye.distance(view.target) - (BOOM * BOOM + RISE * RISE).sqrt()).abs() < 1e-4, "the eye behind it");
        assert_eq!(closeup(false, &game), None, "the world's camera when nothing is shown");
    }
}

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

/// How far in front of the player the thing hangs, and how high its middle is (metres).
const AHEAD: f32 = 1.6;
const HEIGHT: f32 = 1.5;
/// The longest side of the thing as drawn (metres).
const SIZE: f32 = 1.5;
/// What is left of the room's light while the thing is shown.
const DIM: f32 = 0.12;
/// The camera's vertical field of view (the game's perspective camera, presentation.rs animate).
pub(super) const FOV: f32 = 0.785_398_2;
/// The margin kept round the thing inside the free part of the picture, in half-screens (0 to 1).
const MARGIN: f32 = 0.08;
/// The height of the screen the interface is laid out for (ui_tokens: the text box's size and place are in these units).
const SCREEN_H: f32 = 720.;

/// Where the camera stands and what it looks at while a thing is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Closeup {
    pub eye: Vec3,
    pub target: Vec3,
}
/// Where the middle of the thing is shown: in front of the player, as he faces.
pub(super) fn stage(game: &Game) -> Vec3 {
    let ahead = Vec3::new(game.facing.0 as f32, 0., game.facing.1 as f32).normalize_or_zero();
    Vec3::new(game.position.0 as f32, 0., game.position.1 as f32) + ahead * AHEAD + Vec3::Y * HEIGHT
}
/// The thing's box as drawn (width, height, depth, metres): its own size scaled so its longest side is `SIZE`; a cube where the import
/// did not say.
pub(super) fn drawn_size(size: Vec3) -> Vec3 {
    let longest = size.max_element();
    if longest > 0. { size * (SIZE / longest) } else { Vec3::splat(SIZE) }
}
/// The top of the text box as a fraction of the screen's height, from the bottom, with a little room over it.
pub(super) fn text_top() -> f32 {
    (super::ui_tokens::TEXT_BOX_BOTTOM + super::ui_tokens::TEXT_BOX_H) / SCREEN_H + 0.02
}
/// Where a point lands on screen (x and y from -1 to 1) for a camera at `eye` looking at `aim`; None behind the camera.
pub(super) fn ndc(eye: Vec3, aim: Vec3, point: Vec3, aspect: f32) -> Option<Vec2> {
    let local = Transform::from_translation(eye).looking_at(aim, Vec3::Y).compute_affine().inverse().transform_point3(point);
    let depth = -local.z;
    (depth > 0.).then(|| {
        let t = (FOV / 2.).tan();
        Vec2::new(local.x / (depth * t * aspect), local.y / (depth * t))
    })
}
/// The eight corners of the thing's box, centred on `centre`, its width across the view and its depth along it.
fn corners(centre: Vec3, ahead: Vec3, dims: Vec3) -> [Vec3; 8] {
    let right = ahead.cross(Vec3::Y).normalize_or_zero();
    let mut out = [Vec3::ZERO; 8];
    for (i, c) in out.iter_mut().enumerate() {
        let sign = |bit: usize| if i >> bit & 1 == 1 { 0.5 } else { -0.5 };
        *c = centre + right * dims.x * sign(0) + Vec3::Y * dims.y * sign(1) + ahead * dims.z * sign(2);
    }
    out
}
/// The camera's close view while a thing is shown (`shown`: a model is on the stage), None otherwise: the world's camera. The whole box
/// of the thing is framed inside the part of the screen above the text box, with a margin, whatever its size: the distance comes from
/// the box (the nearest at which every corner is inside), and the camera is tilted so the box's middle is the middle of that part.
pub(super) fn closeup(shown: bool, game: &Game, dims: Vec3, aspect: f32) -> Option<Closeup> {
    shown.then(|| {
        let centre = stage(game);
        let ahead = Vec3::new(game.facing.0 as f32, 0., game.facing.1 as f32).normalize_or_zero();
        let (low, high) = (-1. + 2. * text_top() + MARGIN, 1. - MARGIN);
        let wanted = (low + high) / 2.;
        // The tilt that puts the middle at `wanted` on screen: that far above the axis.
        let tilt = (wanted * (FOV / 2.).tan()).atan();
        let right = ahead.cross(Vec3::Y).normalize_or_zero();
        let camera = |distance: f32| {
            let eye = centre - ahead * distance;
            let forward = Quat::from_axis_angle(right, -tilt) * ahead;
            (eye, eye + forward * distance)
        };
        let fits = |distance: f32| {
            let (eye, aim) = camera(distance);
            corners(centre, ahead, dims).iter().all(|c| ndc(eye, aim, *c, aspect).is_some_and(|p| p.x.abs() <= 1. - MARGIN && p.y >= low && p.y <= high))
        };
        let (mut near, mut far) = (dims.z * 0.5 + 0.2, 60.);
        for _ in 0..48 {
            let mid = (near + far) / 2.;
            if fits(mid) { far = mid } else { near = mid }
        }
        let (eye, target) = camera(far);
        Closeup { eye, target }
    })
}

#[derive(Component)]
pub(super) struct ExhibitPart;

/// What the close view is now: the camera's close view (read by presentation::animate) and what stands on the stage.
#[derive(Resource, Default)]
pub(super) struct View {
    pub closeup: Option<Closeup>,
    /// The species shown, and the room's light as it was (restored at the end).
    on: Option<(u16, Vec<Entity>, f32, f32, Vec3)>,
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
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
) {
    let aspect = windows.single().map_or(16. / 9., |w| w.width() / w.height().max(1.));
    let wanted = field.exhibit();
    let shown = view.on.as_ref().map(|o| o.0);
    if wanted == shown {
        if let Some(on) = &view.on {
            let dims = on.4;
            view.closeup = closeup(true, &s.game, dims, aspect);
        }
        return;
    }
    // The old one goes (the light is given back, the camera is the world's again).
    if let Some((_, parts, ambient_was, sun_was, _)) = view.on.take() {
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
    let size = catalog.size(key);
    let dims = drawn_size(size);
    let scale = if size.max_element() > 0. { SIZE / size.max_element() } else { 1. };
    // The model faces the camera: its front is toward the player.
    let yaw = (-(s.game.facing.0 as f32)).atan2(-(s.game.facing.1 as f32));
    let model = c
        .spawn((
            ExhibitPart,
            SceneRoot(catalog.scene(key)),
            Transform::from_translation(at - Vec3::Y * (dims.y * 0.5)).with_scale(Vec3::splat(scale)).with_rotation(Quat::from_rotation_y(yaw)),
            NotShadowCaster,
            NotShadowReceiver,
        ))
        .id();
    let toward = Vec3::new(-(s.game.facing.0 as f32), 0., -(s.game.facing.1 as f32));
    let light = c
        .spawn((
            ExhibitPart,
            PointLight { color: Color::srgb(1., 0.95, 0.85), intensity: 450_000., range: 9., shadows_enabled: false, ..default() },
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
    view.closeup = closeup(true, &s.game, dims, aspect);
    view.on = Some((species, vec![model, light], ambient_was, sun_was, dims));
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

    /// The close view frames the whole box of the thing in the part of the screen above the text box, with a margin, whatever the
    /// thing's size and the screen's shape: every corner lands inside it. Nothing shown is the world's camera.
    #[test]
    fn the_closeup_frames_the_whole_box_above_the_text_box() {
        let game = game_facing(Cell(10, 8), Cell(0, -1));
        let top = text_top();
        assert!(top > 0.1 && top < 0.5, "the text box takes the bottom part of the screen: {top}");
        for size in [Vec3::new(2.1, 3.32, 2.55), Vec3::new(1.06, 1.28, 1.19), Vec3::new(8., 1., 0.5), Vec3::new(0.3, 5., 0.3), Vec3::ZERO] {
            for aspect in [16. / 9., 4. / 3., 21. / 9.] {
                let dims = drawn_size(size);
                let view = closeup(true, &game, dims, aspect).unwrap();
                let (centre, ahead) = (stage(&game), Vec3::new(0., 0., -1.));
                for c in corners(centre, ahead, dims) {
                    let p = ndc(view.eye, view.target, c, aspect).expect("in front of the camera");
                    assert!(p.x.abs() <= 1. && p.y >= -1. + 2. * top && p.y <= 1., "{size:?} at {aspect}: a corner lands at {p:?}, text box top {top}");
                }
                // The distance comes from the box: a bigger box stands further off.
                let bigger = closeup(true, &game, dims * 1.5, aspect).unwrap();
                assert!(bigger.eye.distance(centre) > view.eye.distance(centre));
            }
        }
        assert_eq!(closeup(false, &game, Vec3::ONE, 1.7), None, "the world's camera when nothing is shown");
    }
}

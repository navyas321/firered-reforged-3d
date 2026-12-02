//! A close look at a thing (0.10.5; the Pewter Museum's fossil pictures, and every later "look closely at" in FireRed: the S.S. ANNE's
//! and the Museum's exhibits, the Fossil lab). FireRed shows a picture in a window while a script says its line
//! (script_menu.c OpenMuseumFossilPic / CloseMuseumFossilPic: the sprite of the species in VAR_0x8004, a window at the tile
//! VAR_0x8005, VAR_0x8006, opened at the command and closed at the second). Here the game shows the thing itself: its model at its
//! own size in front of the player, lit, the room dimmed behind it, the camera framing its whole box in the part of the screen above
//! FireRed's text, which stays in the usual box; at FireRed's closing command the view ends and the camera is the world's again.
//!
//! What is shown is a thing's model key, set by the special from its row of the people table's `exhibits` (a later exhibit is a row,
//! not code). The field owns it for as long as the script that opened it runs (`Field::stop`). Where the model stands and how the
//! camera frames it come from the thing's own box (`stage`, `closeup`): no size or distance is typed here.
use super::{field_screen::Field, models, presentation, Simulation};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use firered_native_prototype::Game;

/// The gap between the player and the near face of the thing (metres).
const GAP: f32 = 0.9;
/// What is left of the room's light while the thing is shown.
const DIM: f32 = 0.12;
/// The camera's vertical field of view (the game's perspective camera, presentation.rs animate).
pub(super) const FOV: f32 = 0.785_398_2;
/// The margin kept round the thing inside the free part of the picture, in half-screens (0 to 1).
const MARGIN: f32 = 0.08;
/// How far the camera looks down on the thing (radians): its base is seen on what it stands on.
const LOOK_DOWN: f32 = 0.2;
/// How wide a tube round the line from the camera to the thing's near face is cleared of whatever stands in it (metres).
const CLEAR: f32 = 0.15;
/// The height of the screen the interface is laid out for (ui_tokens: the text box's size and place are in these units).
const SCREEN_H: f32 = 720.;

/// Where the camera stands and what it looks at while a thing is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Closeup {
    pub eye: Vec3,
    pub target: Vec3,
}
/// The way the player faces, flat.
fn ahead(game: &Game) -> Vec3 {
    Vec3::new(game.facing.0 as f32, 0., game.facing.1 as f32).normalize_or_zero()
}
/// The thing's box as drawn: its own width, height and depth (metres); a one metre cube where the import did not say.
pub(super) fn drawn_size(size: Vec3) -> Vec3 {
    if size.min_element() > 0. { size } else { Vec3::ONE }
}
/// Where the middle of the thing's box is: in front of the player, its near face a gap from him, standing on the floor.
pub(super) fn stage(game: &Game, dims: Vec3) -> Vec3 {
    Vec3::new(game.position.0 as f32, 0., game.position.1 as f32) + ahead(game) * (dims.z * 0.5 + GAP) + Vec3::Y * (dims.y * 0.5)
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
/// The camera's close view of a thing whose box is `dims`: the whole box is framed inside the part of the screen above the text box,
/// with a margin, whatever its size and the screen's shape. The distance comes from the box (the nearest at which every corner is
/// inside), and the camera is tilted so the box's middle is the middle of that part.
pub(super) fn closeup(game: &Game, dims: Vec3, aspect: f32) -> Closeup {
    frame_box(stage(game, dims), ahead(game), dims, aspect)
}
/// The same framing for a box anywhere: `centre`, its width across the view and its depth along `ahead` (the way the camera looks,
/// flat); the healing machine's balls are framed by it (heal_screen.rs).
pub(super) fn frame_box(centre: Vec3, ahead: Vec3, dims: Vec3, aspect: f32) -> Closeup {
    let (low, high) = (-1. + 2. * text_top() + MARGIN, 1. - MARGIN);
    let wanted = (low + high) / 2.;
    // The tilt that puts the middle at `wanted` on screen: that far above the axis.
    let tilt = (wanted * (FOV / 2.).tan()).atan();
    let right = ahead.cross(Vec3::Y).normalize_or_zero();
    let camera = |distance: f32| {
        // Slightly above the thing, looking down on it.
        let eye = centre - ahead * (distance * LOOK_DOWN.cos()) + Vec3::Y * (distance * LOOK_DOWN.sin());
        let forward = Quat::from_axis_angle(right, -tilt) * (centre - eye).normalize();
        (eye, eye + forward * distance)
    };
    let fits = |distance: f32| {
        let (eye, aim) = camera(distance);
        corners(centre, ahead, dims).iter().all(|c| ndc(eye, aim, *c, aspect).is_some_and(|p| p.x.abs() <= 1. - MARGIN && p.y >= low && p.y <= high))
    };
    let (mut near, mut far) = (dims.z * 0.5 + 0.2, 200.);
    for _ in 0..56 {
        let mid = (near + far) / 2.;
        if fits(mid) { far = mid } else { near = mid }
    }
    let (eye, target) = camera(far);
    Closeup { eye, target }
}

#[derive(Component)]
pub(super) struct ExhibitPart;

/// What the close view is now: the camera's close view (read by presentation::animate), the thing shown and its box, and the change
/// `drive` has still to make on the stage.
#[derive(Resource, Default)]
pub(super) struct View {
    pub closeup: Option<Closeup>,
    /// A close view a system frames while it works (the healing machine's balls while the effect plays), set by it and given back by
    /// it; the camera takes it when no thing is shown.
    pub framed: Option<Closeup>,
    /// The model key shown and its box.
    pub shown: Option<(String, Vec3)>,
    change: Option<Change>,
    /// The entities on the stage, and the room's light as it was (restored at the end).
    pub(super) stage: Option<(Vec<Entity>, f32, f32)>,
}
#[derive(Clone, Debug, PartialEq)]
enum Change {
    Open(String, Vec3),
    Close,
}

/// Follows the field: the view is what the field says is shown (a model key) while its model is held, and its camera is worked out
/// from the model's box. `held` is the model's own size (zero when the import did not say) if the player has the model, None if not
/// (then nothing opens and FireRed's text runs as before).
pub(super) fn follow(view: &mut View, wanted: Option<&str>, game: &Game, held: Option<Vec3>, aspect: f32) {
    let want = wanted.zip(held).map(|(key, size)| (key.to_string(), drawn_size(size)));
    if want.as_ref().map(|w| &w.0) != view.shown.as_ref().map(|s| &s.0) {
        if view.shown.is_some() {
            view.change = Some(Change::Close);
        }
        if let Some((key, dims)) = &want {
            view.change = Some(Change::Open(key.clone(), *dims));
        }
        view.shown = want.clone();
    }
    view.closeup = view.shown.as_ref().map(|(_, dims)| closeup(game, *dims, aspect));
    if view.shown.is_none() {
        view.closeup = None;
    }
}
/// Whether a box (world `min`, `max`) meets the tube of radius `radius` round the segment `from` to `to` (the slab test on the box grown by
/// the radius).
pub(super) fn meets_tube(min: Vec3, max: Vec3, from: Vec3, to: Vec3, radius: f32) -> bool {
    let (min, max) = (min - Vec3::splat(radius), max + Vec3::splat(radius));
    let (mut t0, mut t1) = (0f32, 1f32);
    let d = to - from;
    for axis in 0..3 {
        if d[axis].abs() < 1e-6 {
            if from[axis] < min[axis] || from[axis] > max[axis] {
                return false;
            }
        } else {
            let (a, b) = ((min[axis] - from[axis]) / d[axis], (max[axis] - from[axis]) / d[axis]);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}
/// Nothing stands between the camera and the thing in the close view: whatever furniture or wall of the room lies in the tube from the
/// camera to the thing's near face is not drawn while the view is up (the floor stays), and is drawn again
/// with it. What this hid is kept in `hidden`.
#[allow(clippy::too_many_arguments)]
pub(super) fn see_through(
    view: Res<View>,
    s: Res<Simulation>,
    meshes: Query<(Entity, &GlobalTransform, &bevy::camera::primitives::Aabb), With<Mesh3d>>,
    mut visible: Query<&mut Visibility>,
    parents: Query<&ChildOf>,
    mut hidden: Local<Vec<Entity>>,
) {
    let mut now = Vec::new();
    if let (Some(look), Some((_, dims)), Some((stage_parts, _, _))) = (view.closeup, view.shown.as_ref(), view.stage.as_ref()) {
        let centre = stage(&s.game, *dims);
        let ahead = ahead(&s.game);
        let near_face = centre - ahead * (dims.z * 0.5);
        for (e, g, aabb) in &meshes {
            // The thing's own model is never cleared; the people's models are not the room's.
            let mut root = e;
            while let Ok(p) = parents.get(root) {
                root = p.parent();
            }
            if stage_parts.contains(&root) {
                continue;
            }
            // The box in the world.
            let (c, h) = (Vec3::from(aabb.center), Vec3::from(aabb.half_extents));
            let m = g.to_matrix();
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for i in 0..8 {
                let corner = c + h * Vec3::new(if i & 1 == 1 { 1. } else { -1. }, if i & 2 == 2 { 1. } else { -1. }, if i & 4 == 4 { 1. } else { -1. });
                let w = m.transform_point3(corner);
                lo = lo.min(w);
                hi = hi.max(w);
            }
            // The floor stays.
            if hi.y <= 0.2 {
                continue;
            }
            if meets_tube(lo, hi, look.eye, near_face, CLEAR) {
                now.push(e);
            }
        }
    }
    for e in hidden.iter().filter(|e| !now.contains(e)) {
        if let Ok(mut v) = visible.get_mut(*e) {
            *v = Visibility::Inherited;
        }
    }
    for e in now.iter().filter(|e| !hidden.contains(e)) {
        if let Ok(mut v) = visible.get_mut(*e) {
            *v = Visibility::Hidden;
        }
    }
    *hidden = now;
}
/// The system that keeps the view with the field (every frame, before the camera is placed).
pub(super) fn track(field: Res<Field>, s: Res<Simulation>, catalog: Option<Res<models::Catalog>>, mut view: ResMut<View>, windows: Query<&Window, With<bevy::window::PrimaryWindow>>) {
    let aspect = windows.single().map_or(16. / 9., |w| w.width() / w.height().max(1.));
    let wanted = field.exhibit();
    // No catalog (a test with no assets): the model is taken as held, of no known size.
    let held = wanted.and_then(|key| match &catalog {
        Some(c) => c.has(key).then(|| c.size(key)),
        None => Some(Vec3::ZERO),
    });
    follow(&mut view, wanted, &s.game, held, aspect);
}

/// Puts the thing on the stage and dims the room when the view opens; takes it away and gives the light back when it closes.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    s: Res<Simulation>,
    catalog: Option<Res<models::Catalog>>,
    mut view: ResMut<View>,
    mut ambient: ResMut<AmbientLight>,
    mut suns: Query<&mut DirectionalLight, With<presentation::SceneSun>>,
    mut close: ResMut<presentation::CameraClose>,
) {
    let Some(change) = view.change.take() else { return };
    // The old one goes (the light is given back, the camera is the world's again).
    if let Some((parts, ambient_was, sun_was)) = view.stage.take() {
        for e in parts {
            c.entity(e).despawn();
        }
        ambient.brightness = ambient_was;
        for mut sun in &mut suns {
            sun.illuminance = sun_was;
        }
        close.0 = false;
    }
    let Change::Open(key, dims) = change else { return };
    let Some(catalog) = catalog else { return };
    let at = stage(&s.game, dims);
    let ahead = ahead(&s.game);
    // The model faces the camera: its front is toward the player.
    let yaw = (-ahead.x).atan2(-ahead.z);
    let model = c
        .spawn((
            ExhibitPart,
            SceneRoot(catalog.scene(&key)),
            Transform::from_translation(at - Vec3::Y * (dims.y * 0.5)).with_rotation(Quat::from_rotation_y(yaw)),
            NotShadowCaster,
            NotShadowReceiver,
        ))
        .id();
    let light = c
        .spawn((
            ExhibitPart,
            // From where the camera stands, a little above: it lights what the camera sees and does not glare off the furniture between.
            PointLight { color: Color::srgb(1., 0.95, 0.85), intensity: 300_000., range: dims.max_element() * 8., shadows_enabled: false, ..default() },
            Transform::from_translation(view.closeup.map_or(at - ahead * 3., |c| c.eye) + Vec3::Y * 0.8),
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
    view.stage = Some((vec![model, light], ambient_was, sun_was));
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
    /// thing's size and the screen's shape: every corner lands inside it, and the distance comes from the box.
    #[test]
    fn the_closeup_frames_the_whole_box_above_the_text_box() {
        let game = game_facing(Cell(10, 8), Cell(0, -1));
        let top = text_top();
        assert!(top > 0.1 && top < 0.5, "the text box takes the bottom part of the screen: {top}");
        for size in [Vec3::new(2.1, 3.32, 2.55), Vec3::new(1.06, 1.28, 1.19), Vec3::new(8., 1., 0.5), Vec3::new(0.3, 5., 0.3), Vec3::ZERO] {
            for aspect in [16. / 9., 4. / 3., 21. / 9.] {
                let dims = drawn_size(size);
                let view = closeup(&game, dims, aspect);
                let centre = stage(&game, dims);
                for c in corners(centre, Vec3::new(0., 0., -1.), dims) {
                    let p = ndc(view.eye, view.target, c, aspect).expect("in front of the camera");
                    assert!(p.x.abs() <= 1. && p.y >= -1. + 2. * top && p.y <= 1., "{size:?} at {aspect}: a corner lands at {p:?}, text box top {top}");
                }
                let bigger = closeup(&game, dims * 1.5, aspect);
                assert!(bigger.eye.distance(stage(&game, dims * 1.5)) > view.eye.distance(centre), "a bigger box stands further off");
            }
        }
    }

    /// A box in the way of the line from the camera to the thing meets the tube; one beside it or behind the thing does not; the camera
    /// looks down on the thing.
    #[test]
    fn what_stands_between_the_camera_and_the_thing_is_found() {
        let (from, to) = (Vec3::new(0., 2., 5.), Vec3::new(0., 1., 0.));
        assert!(meets_tube(Vec3::new(-1., 0., 2.), Vec3::new(1., 0.7, 3.), from, to, CLEAR), "a case across the line");
        assert!(!meets_tube(Vec3::new(3., 0., 2.), Vec3::new(4., 0.7, 3.), from, to, CLEAR), "a case to the side");
        assert!(!meets_tube(Vec3::new(-1., 0., -3.), Vec3::new(1., 3., -2.), from, to, CLEAR), "a wall behind the thing");
        let game = game_facing(Cell(10, 8), Cell(0, -1));
        let dims = drawn_size(Vec3::new(1.06, 1.28, 1.19));
        let view = closeup(&game, dims, 1.7);
        assert!(view.eye.y > stage(&game, dims).y, "the camera is above the middle of the thing, looking down on it");
    }

    /// `follow` opens the view for a model held, keeps it while the field shows it, and closes it when the field stops; a model the player
    /// does not hold never opens it.
    #[test]
    fn the_view_follows_what_the_field_shows() {
        let game = game_facing(Cell(10, 8), Cell(0, -1));
        let mut view = View::default();
        follow(&mut view, None, &game, None, 1.7);
        assert!(view.closeup.is_none() && view.change.is_none());
        follow(&mut view, Some("thing_museum_kabutops"), &game, None, 1.7);
        assert!(view.closeup.is_none() && view.shown.is_none(), "no model held: nothing opens");
        follow(&mut view, Some("thing_museum_kabutops"), &game, Some(Vec3::new(1., 1.3, 1.2)), 1.7);
        assert!(view.closeup.is_some() && view.change == Some(Change::Open("thing_museum_kabutops".into(), Vec3::new(1., 1.3, 1.2))));
        view.change = None;
        follow(&mut view, Some("thing_museum_kabutops"), &game, Some(Vec3::new(1., 1.3, 1.2)), 1.7);
        assert!(view.closeup.is_some() && view.change.is_none(), "kept while shown");
        follow(&mut view, None, &game, None, 1.7);
        assert!(view.closeup.is_none() && view.change == Some(Change::Close));
    }
}

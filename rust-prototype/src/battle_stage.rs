//! 3D battle stage (Settings G / `battle_3d`, default on). The FireRed battle engine is
//! unchanged; this only presents it: the Let's Go battle backdrop for the current map
//! (bin/archive/background), both Pokemon and the trainer on the field, an intro camera
//! sweep and small hit shakes. The battle UI turns into a translucent overlay.
use super::*;
use std::collections::HashMap;

/// Far from every map so the field never shows through.
pub(super) const STAGE: Vec3 = Vec3::new(4000., 0., 4000.);
/// The stage GLBs already carry the 0.01 (cm to tile) root scale.
const LG_SCALE: f32 = 1.0;
/// Player side, foe side, the player's trainer, the foe's trainer (stage-local). A trainer stands behind its Pokemon and a
/// little to its side as Let's Go places it: RED 2.3 behind his and 0.3 to the side, the foe's trainer the same behind the
/// foe's, on the far side (to the right as the player sees it), facing the player's side.
pub(super) const SPOTS: [Vec3; 4] = [Vec3::new(0., 0., 1.6), Vec3::new(0., 0., -2.2), Vec3::new(-0.3, 0., 3.9), Vec3::new(0.3, 0., -4.5)];

pub(super) fn spot(i: usize) -> Vec3 {
    STAGE + SPOTS[i]
}
pub(super) fn facing(i: usize) -> Quat {
    // models face +Z; the player's side (and its trainer) looks towards the foe (-Z), the foe's towards the player
    if i == 1 || i == 3 { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::PI) }
}
/// The spot of the trainer that stands behind the Pokemon of `side`.
pub(super) fn trainer_spot(side: usize) -> usize {
    if side == 0 { 2 } else { 3 }
}

/// Where each side's trainer holds the ball, in the world: the model's own hand (the locator its ball sits at, read from
/// the model by `models::hands` every frame); None while the trainer is not on the stage.
#[derive(Resource, Default)]
pub(super) struct Hands(pub [Option<Vec3>; 2]);

/// The hand's place; with no trainer model to read it from, a point at shoulder height and an arm's reach in front of its
/// spot, towards its Pokemon.
fn hand_or_reach(hands: &Hands, side: usize) -> Vec3 {
    hands.0[side].unwrap_or_else(|| {
        let at = trainer_spot(side);
        spot(at) + facing(at) * Vec3::new(0., 1.2, 0.45)
    })
}

#[derive(Resource, Default)]
pub(super) struct Stages {
    scenes: HashMap<String, Handle<Scene>>,
    by_map: HashMap<String, String>,
    sky: Option<Handle<Scene>>,
}
#[derive(Component)]
pub(super) struct StagePart;
#[derive(Resource, Default)]
pub(super) struct StageState {
    spawned: bool,
    started: f32,
    shake: f32,
    /// The director's hit count last seen (the camera shakes when a hit is shown, WS-2).
    shake_seen: u32,
    /// The camera's blend towards the side view (0 the main view, 1 the attacker's side), and the side.
    side_k: f32,
    side: usize,
}

impl StageState {
    /// The stage camera is moving on purpose: the intro sweep (it ends 2.2 s in) or a hit shake.
    pub(super) fn animating(&self, now: f32) -> bool {
        self.spawned && (now - self.started < 2.3 || now - self.shake < 0.4 || (self.side_k > 0.01 && self.side_k < 0.99))
    }
}

pub(super) fn setup(mut c: Commands, server: Res<AssetServer>) {
    let mut stages = Stages::default();
    let base = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("assets")));
    let path = base.filter(|b| b.is_dir()).unwrap_or_else(|| "assets".into()).join("letsgo/battle/battle.json");
    if let Some(manifest) = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
        for (name, entry) in manifest.as_object().into_iter().flatten() {
            let Some(file) = entry["path"].as_str() else { continue };
            let scene: Handle<Scene> = server.load(GltfAssetLabel::Scene(0).from_asset(file.to_owned()));
            if name == "btl_sky" {
                stages.sky = Some(scene);
                continue;
            }
            for m in entry["maps"].as_array().into_iter().flatten().filter_map(|m| m.as_str()) {
                stages.by_map.insert(m.to_owned(), name.clone());
            }
            stages.scenes.insert(name.clone(), scene);
        }
    }
    c.insert_resource(stages);
    c.insert_resource(StageState::default());
    c.insert_resource(Hands::default());
}

pub(super) fn enabled(p: &Preferences, stages: &Stages) -> bool {
    p.battle_3d && !stages.scenes.is_empty()
}

/// The ball a catch throws (W3; design B-8: drawn by the game, no asset): a red top, a white band.
#[derive(Component)]
pub(super) struct BallPart;

/// The drawn ball's own parts (hidden while a model of the ball is on the stage).
#[derive(Component)]
pub(super) struct DrawnBall;

/// The model that draws a ball item (0.11.0 W-2): Let's Go's own model for the five balls that have a pack (MASTER,
/// ULTRA, GREAT, POKE, PREMIER), the POKE BALL's for every other ball. FireRed's item numbers
/// (include/constants/items.h).
pub(super) fn ball_key(ball: u16) -> &'static str {
    match ball {
        1 => "ball_master",
        2 => "ball_ultra",
        3 => "ball_great",
        12 => "ball_premier",
        _ => "ball_poke",
    }
}
/// The clips the importer gives every ball model, by name (tools/letsgo/import_letsgo_balls.py BALL_CLIPS).
pub(super) const BALL_CLIP_NAMES: [&str; 9] = ["Absorb", "Open", "Fall", "Rock1", "Rock2", "Rock3", "Close", "Click", "Wait"];
/// The ball model is 8.5 cm across at its own size; the stage draws it as large as the drawn ball was (radius 0.12).
const BALL_SCALE: f32 = 3.0;
/// Its radius at that scale: the model stands on its origin, so it hangs this far below the ball's centre.
const BALL_RADIUS: f32 = 0.0423 * BALL_SCALE;

/// A ball model standing in the stage's ball, for one ball key.
#[derive(Component)]
pub(super) struct BallModel {
    key: &'static str,
    /// Its animation player has the clips (they load after the scene).
    ready: bool,
}
/// On the model's animation player: the graph's node of each clip, and the clip posed now.
#[derive(Component)]
pub(super) struct BallClips {
    key: &'static str,
    nodes: [AnimationNodeIndex; 9],
    current: Option<usize>,
}

/// Brings the ball's model and its clips in for the ball item the director is showing, and poses the clip the director
/// asks for. A ball with no model (an older import, or none of Let's Go's) stays the drawn one.
#[allow(clippy::too_many_arguments)]
pub(super) fn ball_model(
    mut c: Commands,
    director: Res<super::battle_director::Director>,
    state: Res<StageState>,
    catalog: Res<models::Catalog>,
    gltfs: Res<Assets<bevy::gltf::Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut parent: Query<(Entity, &mut Transform), With<BallPart>>,
    mut models: Query<(Entity, &mut BallModel, &mut Visibility), Without<DrawnBall>>,
    mut drawn: Query<&mut Visibility, (With<DrawnBall>, Without<BallModel>)>,
    children: Query<&Children>,
    mut players: Query<(Entity, &mut AnimationPlayer, Option<&mut BallClips>)>,
) {
    let on = director.player.ball.is_some() && state.spawned;
    let key = ball_key(director.player.ball_item);
    let has = catalog.has(key);
    let Ok((parent, mut parent_at)) = parent.single_mut() else { return };
    // The model is brought in the first time its ball is shown.
    if on && has && !models.iter().any(|(_, m, _)| m.key == key) {
        let scene = catalog.scene(key);
        c.entity(parent).with_children(|p| {
            p.spawn((
                BallModel { key, ready: false },
                SceneRoot(scene),
                Transform::from_translation(Vec3::NEG_Y * BALL_RADIUS).with_scale(Vec3::splat(BALL_SCALE)),
                Visibility::Hidden,
            ));
        });
        return;
    }
    let mut shown = false;
    for (entity, mut model, mut visibility) in &mut models {
        if !model.ready {
            // Its clips: the glTF's named animations, once the file and its scene are both there.
            let Some(gltf) = gltfs.get(&catalog.gltf(model.key)) else { continue };
            let names: Vec<Handle<AnimationClip>> = BALL_CLIP_NAMES.iter().filter_map(|n| gltf.named_animations.get(*n).cloned()).collect();
            if names.len() != BALL_CLIP_NAMES.len() {
                continue;
            }
            let (graph, indices) = AnimationGraph::from_clips(names);
            let graph = graphs.add(graph);
            for e in children.iter_descendants(entity) {
                if players.get(e).is_ok() {
                    c.entity(e).insert((AnimationGraphHandle(graph.clone()), BallClips { key: model.key, nodes: std::array::from_fn(|i| indices[i]), current: None }));
                    model.ready = true;
                }
            }
            continue;
        }
        let this = on && model.key == key;
        *visibility = if this { Visibility::Inherited } else { Visibility::Hidden };
        shown |= this;
    }
    // A model's own clips rock and open it: the drawn ball's tilt and burst are not added to them.
    if on && shown {
        if matches!(director.player.ball, Some(super::battle_director::Ball::Resting(_) | super::battle_director::Ball::Opening(_))) {
            parent_at.rotation = Quat::IDENTITY;
        }
        if matches!(director.player.ball, Some(super::battle_director::Ball::Opening(_))) {
            parent_at.scale = Vec3::ONE;
        }
    }
    // The drawn ball shows only where no model is.
    for mut v in &mut drawn {
        *v = if on && !shown { Visibility::Inherited } else { Visibility::Hidden };
    }
    // The clip the director asks for, posed at its moment (paused, set each frame); none: the ball as it stands.
    for (_, mut player, clips) in &mut players {
        let Some(mut clips) = clips else { continue };
        if clips.key != key || !on {
            continue;
        }
        use super::battle_director::BallClip;
        let want = director.player.ball_clip.map(|(clip, t)| {
            let i = match clip {
                BallClip::Absorb => 0,
                BallClip::Open => 1,
                BallClip::Fall => 2,
                BallClip::Rock(n) => 3 + usize::from(n.min(2)),
                BallClip::Click => 7,
            };
            (i, t)
        });
        match want {
            Some((i, t)) => {
                if clips.current != Some(i) {
                    player.stop_all();
                    player.play(clips.nodes[i]);
                    clips.current = Some(i);
                }
                if let Some(active) = player.animation_mut(clips.nodes[i]) {
                    active.seek_to(t);
                    active.pause();
                }
            }
            None => {
                if clips.current.take().is_some() {
                    player.stop_all();
                }
            }
        }
    }
}

/// Places the ball the director describes: in an arc from the player's side to the Pokemon, then on the
/// ground in front of it, tilting as it rocks; gone when no catch plays.
pub(super) fn ball(
    director: Res<super::battle_director::Director>,
    state: Res<StageState>,
    hands: Res<Hands>,
    mut origin: Local<Option<Vec3>>,
    mut balls: Query<(&mut Transform, &mut Visibility), With<BallPart>>,
) {
    use super::battle_director::Ball;
    let Ok((mut t, mut v)) = balls.single_mut() else { return };
    let Some(b) = director.player.ball.filter(|_| state.spawned) else {
        *v = Visibility::Hidden;
        *origin = None;
        return;
    };
    if !matches!(b, Ball::Flying(_)) {
        *origin = None;
    }
    *v = Visibility::Inherited;
    // The ball is thrown from the side that owns it and lands in front of the Pokemon it holds (a catch: the player's
    // ball, the foe's Pokemon; a send-out: the trainer's ball, its own Pokemon).
    let from = match director.player.ball_from {
        0 => spot(0) + Vec3::new(0.3, 1.1, 0.),
        _ => spot(1) + Vec3::new(0.3, 1.4, -1.6),
    };
    let side = director.player.ball_side.min(1);
    let rest = spot(side) + Vec3::new(0., 0.13, if side == 1 { 0.35 } else { -0.35 });
    match b {
        // A trainer's ball: in its hand until the throw lets it go, from the hand's place at that moment to the Pokemon's
        // spot, and back to the hand when the Pokemon is recalled.
        Ball::Held => {
            t.translation = hand_or_reach(&hands, side);
            t.rotation = Quat::IDENTITY;
            t.scale = Vec3::ONE;
        }
        Ball::Returning(k) => {
            let arc = (k * std::f32::consts::PI).sin() * 0.4;
            t.translation = rest.lerp(hand_or_reach(&hands, side), k) + Vec3::Y * arc;
            t.rotation = Quat::from_rotation_x(k * 9.);
            t.scale = Vec3::ONE;
        }
        Ball::Flying(k) => {
            let from = match director.player.ball_hand {
                Some(thrower) => *origin.get_or_insert_with(|| hand_or_reach(&hands, thrower)),
                None => from,
            };
            let arc = (k * std::f32::consts::PI).sin() * 1.2;
            t.translation = from.lerp(rest, k) + Vec3::Y * arc;
            t.rotation = Quat::from_rotation_x(k * 9.);
            t.scale = Vec3::ONE;
        }
        Ball::Resting(tilt) => {
            t.translation = rest;
            t.rotation = Quat::from_rotation_z(tilt);
            t.scale = Vec3::ONE;
        }
        Ball::Opening(k) => {
            t.translation = rest;
            t.rotation = Quat::IDENTITY;
            t.scale = Vec3::splat(1. + k * 0.6);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    p: Res<Preferences>,
    s: Res<Simulation>,
    screen: Res<battle_screen::Screen>,
    stages: Res<Stages>,
    mut state: ResMut<StageState>,
    parts: Query<Entity, With<StagePart>>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    balls: Query<Entity, With<BallPart>>,
    director: Res<super::battle_director::Director>,
) {
    // The ball exists once, hidden until a catch plays.
    if balls.is_empty() {
        let red = materials.add(StandardMaterial { base_color: Color::srgb_u8(214, 40, 40), perceptual_roughness: 0.5, ..default() });
        let white = materials.add(StandardMaterial { base_color: Color::srgb_u8(240, 240, 236), perceptual_roughness: 0.5, ..default() });
        let dark = materials.add(StandardMaterial { base_color: Color::srgb_u8(30, 30, 30), ..default() });
        c.spawn((BallPart, Transform::default(), Visibility::Hidden)).with_children(|b| {
            b.spawn((DrawnBall, Mesh3d(meshes.add(Sphere::new(0.12))), MeshMaterial3d(red)));
            // The white lower half: a slightly larger flattened sphere below the middle.
            b.spawn((Mesh3d(meshes.add(Sphere::new(0.121))), MeshMaterial3d(white), Transform::from_xyz(0., -0.03, 0.).with_scale(Vec3::new(1., 0.75, 1.))));
            b.spawn((Mesh3d(meshes.add(Cylinder::new(0.123, 0.018))), MeshMaterial3d(dark.clone())));
            b.spawn((Mesh3d(meshes.add(Cylinder::new(0.035, 0.02))), MeshMaterial3d(dark), Transform::from_xyz(0., 0., 0.118).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
        });
    }
    let want = screen.active && enabled(&p, &stages);
    if want && !state.spawned {
        let name = stages.by_map.get(&s.game.map).cloned().unwrap_or_else(|| "btl_N_grass".into());
        let scene = stages.scenes.get(&name).or_else(|| stages.scenes.values().next()).cloned();
        if let Some(scene) = scene {
            c.spawn((StagePart, SceneRoot(scene), Transform::from_translation(STAGE).with_scale(Vec3::splat(LG_SCALE))));
        }
        if let Some(sky) = stages.sky.clone() {
            c.spawn((StagePart, SceneRoot(sky), Transform::from_translation(STAGE).with_scale(Vec3::splat(LG_SCALE))));
        }
        state.spawned = true;
        state.started = time.elapsed_secs();
        state.shake_seen = director.player.shake_serial;
    } else if !want && state.spawned {
        for e in &parts {
            c.entity(e).despawn();
        }
        state.spawned = false;
    }
    // A hit the director shows shakes the camera (nothing guesses it from the HP).
    if want && director.player.shake_serial != state.shake_seen {
        state.shake_seen = director.player.shake_serial;
        state.shake = time.elapsed_secs();
    }
}

/// The camera's vertical field of view.
const FOV_Y_DEGREES: f32 = 42.;
/// The part of the screen a battle view keeps its subject in, as fractions of the screen's height from the top: under the
/// name cards, above the text box (the box's top edge is about 0.74 of the way down).
pub(super) const SAFE_TOP: f32 = 0.17;
pub(super) const SAFE_BOTTOM: f32 = 0.72;

/// Where a standing Pokemon's top and bottom fall on the screen (0 the top edge, 1 the bottom) seen from `eye` towards
/// `look`; None when it is behind the camera.
pub(super) fn screen_span(eye: Vec3, look: Vec3, feet: Vec3, height: f32) -> Option<(f32, f32)> {
    let forward = (look - eye).normalize_or_zero();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(forward);
    let half = (FOV_Y_DEGREES.to_radians() / 2.).tan();
    let at = |p: Vec3| {
        let v = p - eye;
        let z = v.dot(forward);
        (z > 0.05).then(|| 0.5 - v.dot(up) / z / (2. * half))
    };
    Some((at(feet + Vec3::Y * height)?, at(feet)?))
}

/// Does every subject (feet, height) stay whole inside the part of the screen above the text box?
fn fits(eye: Vec3, look: Vec3, subjects: &[(Vec3, f32)]) -> bool {
    subjects.iter().all(|(feet, h)| screen_span(eye, look, *feet, *h).is_some_and(|(top, bottom)| top >= SAFE_TOP && bottom <= SAFE_BOTTOM))
}

/// Tilts the view so the subjects, together, sit in the middle of the safe part of the screen.
fn centre(eye: Vec3, mut look: Vec3, subjects: &[(Vec3, f32)]) -> Vec3 {
    let half = (FOV_Y_DEGREES.to_radians() / 2.).tan();
    let target = (SAFE_TOP + SAFE_BOTTOM) / 2.;
    for _ in 0..10 {
        let spans: Vec<(f32, f32)> = subjects.iter().filter_map(|(f, h)| screen_span(eye, look, *f, *h)).collect();
        if spans.len() != subjects.len() {
            break;
        }
        let (top, bottom) = spans.iter().fold((f32::MAX, f32::MIN), |a, s| (a.0.min(s.0), a.1.max(s.1)));
        let seen = (eye - look).length() * 2. * half;
        // Too low on the screen: look lower, and it rises.
        look.y -= ((top + bottom) / 2. - target) * seen;
    }
    look
}

/// A close view of one Pokemon from behind it, towards `toward` (the attacker's side, the foe's side, the first sight of
/// a wild one): as far back as its own height needs, so the whole of it stays inside the part of the screen above the
/// text box, whatever its size. Returns the eye and the point looked at.
pub(super) fn close_view(feet: Vec3, toward: Vec3, height: f32) -> (Vec3, Vec3) {
    let height = height.max(0.2);
    let dir = (toward - feet).with_y(0.).normalize_or_zero();
    let mut d = (2.7 * height).max(0.9);
    let mut best = (feet, feet);
    for _ in 0..16 {
        let eye = feet - dir * d + Vec3::X * 0.25 * d + Vec3::Y * 0.5 * height;
        let aim = feet.lerp(toward, 0.25) + Vec3::Y * 0.5 * height;
        let look = centre(eye, aim, &[(feet, height)]);
        best = (eye, look);
        if fits(eye, look, &[(feet, height)]) {
            break;
        }
        d *= 1.1;
    }
    best
}

/// The main view with every Pokemon on the stage whole above the text box: the given view backed away along its own
/// line (and tilted) until all of them fit.
pub(super) fn main_view(eye: Vec3, look: Vec3, subjects: &[(Vec3, f32)]) -> (Vec3, Vec3) {
    let mut k = 1.;
    let mut best = (eye, look);
    for _ in 0..24 {
        let e = look + (eye - look) * k;
        let l = centre(e, look, subjects);
        best = (e, l);
        if fits(e, l, subjects) {
            break;
        }
        k *= 1.07;
    }
    best
}

/// Runs after presentation::animate and overrides the scene camera while a battle is on.
pub(super) fn camera(
    p: Res<Preferences>,
    screen: Res<battle_screen::Screen>,
    stages: Res<Stages>,
    mut state: ResMut<StageState>,
    director: Res<super::battle_director::Director>,
    catalog: Res<models::Catalog>,
    time: Res<Time>,
    mut camera: Single<(&mut Transform, &mut Projection, Option<&mut DistanceFog>), With<SceneCamera>>,
) {
    let on = screen.active && enabled(&p, &stages) && state.spawned;
    // The backdrop reaches ~90 units and the sky ~100: push the field fog out while on stage.
    if let Some(fog) = camera.2.as_mut() {
        let falloff = if on { FogFalloff::Linear { start: 60., end: 260. } } else { FogFalloff::Linear { start: 28., end: 120. } };
        if format!("{:?}", fog.falloff) != format!("{falloff:?}") { fog.falloff = falloff; }
    }
    if !on || p.menu {
        return;
    }
    let mut t = time.elapsed_secs() - state.started;
    if std::env::args().any(|a| a == "--capture") {
        t += 3.; // QA stills show the settled view, not the intro sweep
    }
    // Each Pokemon's own height (the drawn size the import gave it), so every view keeps the subject whole.
    let height = |i: usize| {
        let key = director.player.kind_on(i, director.directing(), &screen.battle);
        if catalog.has(&key) { catalog.height(&key) } else { 0.7 }
    };
    let (h0, h1) = (height(0), height(1));
    // Main view: over the trainer's shoulder towards the foe, like Let's Go, backed away as far as the biggest of the
    // two needs.
    let (eye, look) = main_view(STAGE + Vec3::new(0.9, 1.5, 5.6), STAGE + Vec3::new(-0.1, 0.45, -1.0), &[(spot(0), h0), (spot(1), h1)]);
    // Intro: start close on the wild Pokemon, then pull back over the player's side.
    let (intro_eye, intro_look) = close_view(spot(1), spot(0), h1);
    let k = ((t - 0.6) / 1.6).clamp(0., 1.);
    let k = k * k * (3. - 2. * k);
    let mut eye = intro_eye.lerp(eye, k);
    let mut look = intro_look.lerp(look, k);
    // The three views (WS-4): the main one, the attacker's side while its clip plays, and back for the hit. The camera
    // moves only as the director's events change the view, and eases there.
    let (want_side, side) = match director.player.view {
        Some(super::battle_director::View::Side(s)) => (1., s),
        _ => (0., state.side),
    };
    state.side = side;
    let rate = 1. - (-time.delta_secs() * 7.).exp();
    state.side_k += (want_side - state.side_k) * rate;
    if state.side_k > 0.001 {
        let (side_eye, side_look) = close_view(spot(side), spot(1 - side), if side == 0 { h0 } else { h1 });
        eye = eye.lerp(side_eye, state.side_k);
        look = look.lerp(side_look, state.side_k);
    }
    // Idle drift and a short shake when a hit is shown.
    eye += Vec3::new((t * 0.35).sin() * 0.25, (t * 0.5).sin() * 0.05, 0.);
    let since = time.elapsed_secs() - state.shake;
    if since < 0.35 {
        let a = (0.35 - since) * 0.18;
        eye += Vec3::new((since * 90.).sin() * a, (since * 70.).cos() * a, 0.);
    }
    *camera.0 = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    *camera.1 = Projection::Perspective(PerspectiveProjection { fov: FOV_Y_DEGREES.to_radians(), near: 0.05, far: 600., ..default() });
}

/// Battle HUD over the 3D stage: compact translucent cards at the top, the latest log
/// lines and the buttons at the bottom; restores the flat panel layout when off.
pub(super) fn hud_style(
    p: Res<Preferences>,
    stages: Res<Stages>,
    screen: Res<battle_screen::Screen>,
    mut panel: Query<(&mut Node, &mut BackgroundColor), (With<battle_screen::Panel>, Without<battle_screen::MonImage>)>,
    mut images: Query<(&mut Node, &ChildOf), (With<battle_screen::MonImage>, Without<battle_screen::Panel>)>,
    mut boxes: Query<(&mut Node, &mut BackgroundColor, Option<&ChildOf>, Has<battle_screen::Header>, Has<battle_screen::Subtitle>, Has<battle_screen::Status>), (Without<battle_screen::Panel>, Without<battle_screen::MonImage>, Without<battle_screen::Log>, Without<battle_screen::LogBox>)>,
    mut log: Query<&mut Text, With<battle_screen::Log>>,
    mut log_box: Query<(&mut Node, &mut BackgroundColor), (With<battle_screen::LogBox>, Without<battle_screen::Panel>, Without<battle_screen::MonImage>)>,
    (field_hud, shown): (Query<&ChildOf, With<Hud>>, Res<TextBoxShown>),
    mut c: Commands,
    mut hud_hidden: Local<bool>,
    mut last: Local<Option<bool>>,
) {
    let on = enabled(&p, &stages);
    // The field HUD box (parent of the Hud text) would sit over the stage; the player can also
    // hide it while exploring (F1 / View, decided in hud()).
    let hide = (on && screen.active && !p.menu) || !shown.0;
    if hide != *hud_hidden {
        *hud_hidden = hide;
        for parent in &field_hud {
            c.entity(parent.parent()).insert(if hide { Visibility::Hidden } else { Visibility::Inherited });
        }
    }
    if on && screen.active {
        // Only the latest lines; the full log stays in the battle state.
        for mut text in &mut log {
            let lines: Vec<&str> = text.0.lines().collect();
            if lines.len() > 2 {
                text.0 = lines[lines.len() - 2..].join("\n");
            }
        }
    }
    if *last == Some(on) || !screen.active {
        return;
    }
    *last = Some(on);
    let panel_color = super::ui_tokens::BATTLE_GROUND;
    let card_color = super::ui_tokens::BATTLE_CARD_FILL;
    let text_color = super::ui_tokens::BATTLE_INFO_FILL;
    let mut cards = Vec::new();
    for (mut node, parent) in &mut images {
        node.display = if on { Display::None } else { Display::Flex };
        cards.push(parent.parent());
    }
    let rows: Vec<Entity> = cards.iter().filter_map(|e| boxes.get(*e).ok().and_then(|b| b.2.map(|p| p.parent()))).collect();
    for card in &cards {
        if let Ok((mut node, mut bg, ..)) = boxes.get_mut(*card) {
            node.width = if on { px(360) } else { percent(50) };
            node.padding = UiRect::all(px(if on { 12 } else { 16 }));
            bg.0 = card_color;
        }
    }
    for row in &rows {
        if let Ok((mut node, ..)) = boxes.get_mut(*row) {
            node.height = if on { Val::Auto } else { px(255) };
            node.justify_content = if on { JustifyContent::SpaceBetween } else { JustifyContent::Default };
        }
    }
    for (mut node, mut bg) in &mut panel {
        bg.0 = if on { panel_color.with_alpha(0.) } else { panel_color };
        node.padding = if on { UiRect { bottom: px(super::ui_tokens::BATTLE_STAGE_BOTTOM), ..UiRect::all(px(20)) } } else { UiRect::all(px(28)) };
        // Over the stage the text box is pushed down by an auto margin, and the layout then leaves out the
        // column's gaps (the buttons sat against the text box and too high): the room is the text box's
        // own bottom margin instead.
        node.row_gap = px(if on { 0. } else { 12. });
    }
    for (mut node, _, _, header, subtitle, status) in &mut boxes {
        if header || subtitle || status {
            node.display = if on { Display::None } else { Display::Flex };
        }
    }
    // The battle text's box: the fill and the padding are the box's, so the text never touches its edge.
    let (across, down) = super::ui_tokens::BATTLE_TEXT_PAD;
    for (mut node, mut bg) in &mut log_box {
        node.flex_grow = if on { 0. } else { 1. };
        node.margin = if on { UiRect { top: Val::Auto, bottom: px(super::ui_tokens::BATTLE_STAGE_GAP), ..default() } } else { UiRect::ZERO };
        node.padding = if on { UiRect::axes(px(across), px(down)) } else { UiRect::ZERO };
        bg.0 = if on { text_color.with_alpha(super::ui_tokens::BATTLE_GLASS) } else { Color::NONE };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In every battle view the Pokemon the view is of stays whole inside the part of the screen above the text box, by
    /// its own height: a small kind and a large one, from each side, and the main view with both on the stage.
    #[test]
    fn every_view_keeps_its_subject_whole_above_the_text_box() {
        let mine = spot(0);
        let foe = spot(1);
        for h in [0.25_f32, 0.5, 1.0, 2.0, 4.5] {
            for (feet, toward) in [(mine, foe), (foe, mine)] {
                let (eye, look) = close_view(feet, toward, h);
                let (top, bottom) = screen_span(eye, look, feet, h).expect("in front of the camera");
                assert!(top >= SAFE_TOP - 0.001 && bottom <= SAFE_BOTTOM + 0.001, "close view of a {h} m Pokemon: {top:.2} to {bottom:.2}");
            }
        }
        for (a, b) in [(0.25_f32, 0.25_f32), (0.25, 4.5), (4.5, 0.25), (1.0, 1.0), (4.5, 4.5)] {
            let (eye, look) = main_view(STAGE + Vec3::new(0.9, 1.5, 5.6), STAGE + Vec3::new(-0.1, 0.45, -1.0), &[(mine, a), (foe, b)]);
            for (feet, h) in [(mine, a), (foe, b)] {
                let (top, bottom) = screen_span(eye, look, feet, h).expect("in front of the camera");
                assert!(top >= SAFE_TOP - 0.001 && bottom <= SAFE_BOTTOM + 0.001, "main view of {a} m and {b} m: a {h} m one at {top:.2} to {bottom:.2}");
            }
        }
    }
}

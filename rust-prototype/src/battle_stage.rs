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

/// How high each side's trainer stands on the stage (its Head bone's height above its feet), read from the model by
/// `models::hands` every frame; None while the trainer is not on the stage. The trainer shots frame by it.
#[derive(Resource, Default)]
pub(super) struct Heads(pub [Option<f32>; 2]);

/// The head's top is a little above its bone (the bone is where the neck meets it).
const HEAD_TOP: f32 = 0.14;
/// A trainer whose model has not shown its head yet stands this tall for the shots (a grown person's).
const FALLBACK_HEIGHT: f32 = 1.6;

/// The trainer's height for its shots: its own head bone, else a grown person's.
fn trainer_height(head: Option<f32>) -> f32 {
    head.map_or(FALLBACK_HEIGHT, |y| (y + HEAD_TOP).clamp(0.5, 4.))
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
    c.insert_resource(Heads::default());
}

pub(super) fn enabled(p: &Preferences, stages: &Stages) -> bool {
    p.battle_3d && !stages.scenes.is_empty()
}

/// The versus shot's backdrop: speed lines in FireRed's fire colours where the place's scenery would be (BL-3233).
#[derive(Component)]
pub(super) struct SpeedLines;

/// The speed lines' picture, drawn here (no picture file): rows across the picture's height, a deep red band at its middle
/// (behind the trainers' heads, so a trainer in red does not vanish into it), fire red and orange streaks with warm-light
/// highlights running above and below. It repeats sideways.
fn speed_lines_image() -> Image {
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const W: usize = 256;
    const H: usize = 128;
    let rgb = |c: Color| {
        let s = Srgba::from(c);
        [s.red, s.green, s.blue]
    };
    let (deep, fire, orange, warm) = (rgb(ui_tokens::START_DEEP_RED), rgb(ui_tokens::START_FIRE_RED), rgb(ui_tokens::START_ORANGE), rgb(ui_tokens::START_WARM_LIGHT));
    let mix = |a: [f32; 3], b: [f32; 3], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
    let mut px = vec![[0f32; 3]; W * H];
    for y in 0..H {
        // 0 at the middle band, 1 at the top and the bottom.
        let d = ((y as f32 + 0.5) / H as f32 - 0.5).abs() * 2.;
        let ground = mix([deep[0] * 0.4, deep[1] * 0.4, deep[2] * 0.4], mix(deep, fire, 0.5), ((d - 0.25) / 0.75).clamp(0., 1.));
        for x in 0..W {
            px[y * W + x] = ground;
        }
    }
    let mut seed = 0x9E37_79B9_u32;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % 10_000) as f32 / 10_000.
    };
    for _ in 0..150 {
        let y0 = (rnd() * H as f32) as usize;
        let rows = 1 + (rnd() * 3.) as usize;
        let d = ((y0 as f32 + 0.5) / H as f32 - 0.5).abs() * 2.;
        let x0 = (rnd() * W as f32) as usize;
        let len = 24 + (rnd() * 150.) as usize;
        // Near the middle band only the deep and fire reds run, thin and dim; farther out orange and the warm light.
        let heat = rnd();
        let colour = if d < 0.3 {
            mix(deep, fire, heat * 0.8)
        } else if heat < 0.45 {
            fire
        } else if heat < 0.85 {
            orange
        } else {
            warm
        };
        let strength = if d < 0.3 { 0.55 } else { 0.95 };
        for r in 0..rows {
            let y = (y0 + r).min(H - 1);
            for i in 0..len {
                // The ends fade, so a streak is a streak and not a bar.
                let k = (i as f32 / len as f32 * std::f32::consts::PI).sin().max(0.);
                let at = &mut px[y * W + (x0 + i) % W];
                *at = mix(*at, colour, k * strength);
            }
        }
    }
    let data: Vec<u8> = px.iter().flat_map(|c| [(c[0] * 255.) as u8, (c[1] * 255.) as u8, (c[2] * 255.) as u8, 255]).collect();
    let mut image = Image::new(Extent3d { width: W as u32, height: H as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::ClampToEdge, ..ImageSamplerDescriptor::linear() });
    image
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
/// The ball model is 8.5 cm across at its own size (its bounding box is 2 x 0.0423 m), the size Let's Go draws it at. The stage
/// draws every ball at that size, in the metres the people and the Pokemon stand in (1): the catch is read from the close shot
/// below (`CATCH_EYE`). The one place a ball's size is set: its height at rest and the drawn ball's parts follow it.
pub(super) const BALL_SCALE: f32 = 1.0;
/// Where the catch's close camera stands from the ball, by a rule (metres): this far towards the side the player's camera is on,
/// this far to the side of that line, this far above the ball's centre; and its lens.
const CATCH_BACK: f32 = 0.40;
const CATCH_SIDE: f32 = 0.16;
const CATCH_UP: f32 = 0.11;
const CATCH_FOV_DEGREES: f32 = 30.;
/// The player's camera, relative to the stage (the main view's eye).
const MAIN_EYE: Vec3 = Vec3::new(0.9, 1.5, 5.6);

/// How far the ball's shadow reaches from its foot, in ball radii (the lowest point on the screen the shot must keep above the text box).
const CATCH_SHADOW: f32 = 1.5;
/// The room kept between the ball's lowest point and the text box's top edge, and between its top and the cards, as a fraction of the
/// screen's height.
const CATCH_MARGIN: f32 = 0.03;

/// Where points fall on the screen (0 the top edge, 1 the bottom) seen from `eye` towards `look` with the vertical lens `fov`;
/// the highest and the lowest of them. None when one is behind the camera.
fn span_of(eye: Vec3, look: Vec3, fov: f32, points: &[Vec3]) -> Option<(f32, f32)> {
    let forward = (look - eye).normalize_or_zero();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(forward);
    let half = (fov / 2.).tan();
    let mut span = (f32::MAX, f32::MIN);
    for p in points {
        let v = *p - eye;
        let z = v.dot(forward);
        if z <= 0.05 {
            return None;
        }
        let y = 0.5 - v.dot(up) / z / (2. * half);
        span = (span.0.min(y), span.1.max(y));
    }
    Some(span)
}

/// The ball's top, and the lowest point of it and its shadow (the shadow's edge nearest the camera), for the rest pose at `ball`.
fn catch_points(ball: Vec3, toward: Vec3) -> [Vec3; 2] {
    [ball + Vec3::Y * BALL_RADIUS, ball - Vec3::Y * BALL_RADIUS + toward * (BALL_RADIUS * CATCH_SHADOW)]
}

/// The catch's close view, by one rule: from the ball's own place, on the side of the stage the player's camera is on (`camera_at`),
/// a little to the side and above; aimed so the whole ball and its shadow sit in the middle of the free part of the screen, above
/// the text box (whose top edge is `safe_bottom`, from the layout's own numbers) and under the cards, with a margin, and drawn back
/// only as far as that needs. The eye and the point it looks at.
pub(super) fn catch_view(ball: Vec3, camera_at: Vec3, safe_bottom: f32) -> (Vec3, Vec3) {
    let toward = Vec3::new(camera_at.x - ball.x, 0., camera_at.z - ball.z).try_normalize().unwrap_or(Vec3::Z);
    let side = toward.cross(Vec3::Y);
    let fov = CATCH_FOV_DEGREES.to_radians();
    let points = catch_points(ball, toward);
    let (top_line, bottom_line) = (SAFE_TOP + CATCH_MARGIN, safe_bottom - CATCH_MARGIN);
    let mut k = 1.;
    let mut best = (ball, ball);
    for _ in 0..24 {
        let eye = ball + (toward * CATCH_BACK + side * CATCH_SIDE + Vec3::Y * CATCH_UP) * k;
        let mut look = ball + Vec3::Y * BALL_RADIUS * 0.3;
        let seen = (eye - look).length() * 2. * (fov / 2.).tan();
        for _ in 0..8 {
            let Some((top, bottom)) = span_of(eye, look, fov, &points) else { break };
            // Too low on the screen: look lower, and it rises.
            look.y -= ((top + bottom) / 2. - (top_line + bottom_line) / 2.) * seen;
        }
        best = (eye, look);
        if span_of(eye, look, fov, &points).is_some_and(|(top, bottom)| top >= top_line && bottom <= bottom_line) {
            break;
        }
        k *= 1.1;
    }
    best
}
/// Its radius at that scale: the model stands on its origin, so it hangs this far below the ball's centre.
pub(super) const BALL_RADIUS: f32 = 0.0423 * BALL_SCALE;

/// A line of a hidden close-up run's ball log (`--battle-flow-ball-close`): the file `ball-clip.log` in the run's folder.
fn ball_log(line: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("ball-clip.log") {
        let _ = writeln!(f, "{line}");
    }
}

/// A ball model standing in the stage's ball, for one ball key.
#[derive(Component)]
pub(super) struct BallModel {
    key: &'static str,
    /// Its animation player has the clips (they load after the scene).
    ready: bool,
    /// The model file's own handle, held for as long as the model stands: a `Gltf` asset nobody holds is unloaded as soon
    /// as it is loaded (a scene's handle keeps only the scene), so asking for it afresh each frame never found it, the
    /// clips never came in and the drawn stand-in ball (a sphere with no lid) was shown for every opening (BL-3242).
    gltf: Handle<bevy::gltf::Gltf>,
    /// The lid's turn when the model came in (its bind pose, closed), and whether it was ever off it while the ball fell or
    /// rocked: those clips turn the ball's waist and nothing else, so a lid left open by an earlier clip stayed open (BL-3242).
    lid_closed: Option<Quat>,
    lid_open_at_rest: bool,
    /// Some part of the drawn stand-in was seen while the model was shown (the hidden run fails on it).
    stand_in_drawn: bool,
}
impl BallModel {
    /// The lid stood open while the ball fell or rocked (the hidden run fails on it).
    pub(super) fn lid_open_at_rest(&self) -> bool {
        self.lid_open_at_rest
    }
    pub(super) fn stand_in_drawn(&self) -> bool {
        self.stand_in_drawn
    }
    /// The model is drawn: its clips are in and it is not hidden (the hidden run checks that an opening shows it, BL-3242).
    pub(super) fn is_shown(&self, visibility: &Visibility) -> bool {
        self.ready && *visibility != Visibility::Hidden
    }
}
/// On the model's animation player: the graph's node of each clip, and the clip posed now.
#[derive(Component)]
pub(super) struct BallClips {
    key: &'static str,
    nodes: [AnimationNodeIndex; 9],
    current: Option<usize>,
    /// Every part of the model as it came in (the bind pose): a clip that does not turn a part leaves it as the clip before
    /// it left it, so each clip starts from this.
    bind: Vec<(Entity, Transform)>,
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
    drawn_seen: Query<&InheritedVisibility, With<DrawnBall>>,
    children: Query<&Children>,
    mut players: Query<(Entity, &mut AnimationPlayer, Option<&mut BallClips>)>,
    mut bones: Query<(&Name, &mut Transform, Option<&bevy::animation::AnimationTarget>, Option<&ChildOf>), Without<BallPart>>,
) {
    if std::env::args().any(|a| a == "--battle-flow-ball-close") && matches!(director.player.ball, Some(super::battle_director::Ball::Opening(_))) {
        for (name, t, target, parent) in &bones {
            if matches!(name.as_str(), "UpperParts" | "LowerParts") {
                let players_now: Vec<String> = players.iter().map(|(e, p, _)| format!("{e:?} playing {}", p.playing_animations().count())).collect();
                ball_log(&format!("bone {name} rot {:?} target {:?} parent {:?} players {players_now:?}", t.rotation.to_array().map(|v| (v * 100.).round() / 100.), target.map(|t| t.player), parent.map(|p| p.parent())));
            }
        }
    }
    let on = director.player.ball.is_some() && state.spawned;
    let key = ball_key(director.player.ball_item);
    let has = catalog.has(key);
    if on && std::env::args().any(|a| a == "--battle-flow-ball-close") {
        use std::sync::atomic::{AtomicU32, Ordering};
        static LOGGED: AtomicU32 = AtomicU32::new(0);
        if LOGGED.fetch_add(1, Ordering::Relaxed) < 4 {
            ball_log(&format!("ball_model: key {key} has {has} models {} spawned {}", models.iter().count(), models.iter().map(|(_, m, _)| format!("{}:{}", m.key, m.ready)).collect::<Vec<_>>().join(",")));
        }
    }
    let Ok((parent, mut parent_at)) = parent.single_mut() else { return };
    // The model is brought in as the battle's stage is up, hidden, so its scene is loaded and its clips are in by the time the
    // first ball is shown (a ball first asked for at its opening showed the drawn stand-in, which has no lid to open).
    if state.spawned && has && !models.iter().any(|(_, m, _)| m.key == key) {
        let scene = catalog.scene(key);
        c.entity(parent).with_children(|p| {
            p.spawn((
                BallModel { key, ready: false, gltf: catalog.gltf(key), lid_closed: None, lid_open_at_rest: false, stand_in_drawn: false },
                SceneRoot(scene),
                // The model's own clips (the closed pose, the fall, the rocks, the opening) all stand the ball one radius above its
                // bind pose (the file's lowest point is 0.0423 m above the model's origin in every clip, 0 in the bind pose), so the
                // model hangs two radii below the ball's centre: one for the ball's own half height, one for the clips' lift
                // (at one radius only, the ball floated a radius above its shadow, BL-3242).
                Transform::from_translation(Vec3::NEG_Y * (BALL_RADIUS * 2.)).with_scale(Vec3::splat(BALL_SCALE)),
                Visibility::Hidden,
            ));
        });
        return;
    }
    let mut shown = false;
    for (entity, mut model, mut visibility) in &mut models {
        if !model.ready {
            // Its clips: the glTF's named animations, once the file and its scene are both there.
            let Some(gltf) = gltfs.get(&model.gltf) else {
                if std::env::args().any(|a| a == "--battle-flow-ball-close") {
                    ball_log("gltf not loaded");
                }
                continue;
            };
            let names: Vec<Handle<AnimationClip>> = BALL_CLIP_NAMES.iter().filter_map(|n| gltf.named_animations.get(*n).cloned()).collect();
            if names.len() != BALL_CLIP_NAMES.len() {
                ball_log(&format!("clips found {} of {}: {:?}", names.len(), BALL_CLIP_NAMES.len(), gltf.named_animations.keys().collect::<Vec<_>>()));
                continue;
            }
            let (graph, indices) = AnimationGraph::from_clips(names);
            let graph = graphs.add(graph);
            let bind: Vec<(Entity, Transform)> = children.iter_descendants(entity).filter_map(|e| bones.get(e).ok().map(|(_, t, _, _)| (e, *t))).collect();
            model.lid_closed = children.iter_descendants(entity).find_map(|e| bones.get(e).ok().filter(|(n, ..)| n.as_str() == "UpperParts").map(|(_, t, _, _)| t.rotation));
            for e in children.iter_descendants(entity) {
                if players.get(e).is_ok() {
                    c.entity(e).insert((AnimationGraphHandle(graph.clone()), BallClips { key: model.key, nodes: std::array::from_fn(|i| indices[i]), current: None, bind: bind.clone() }));
                    model.ready = true;
                    ball_log(&format!("ready: model {} player {e:?}", model.key));
                }
            }
            continue;
        }
        let this = on && model.key == key;
        *visibility = if this { Visibility::Inherited } else { Visibility::Hidden };
        shown |= this;
        // While the ball falls or rocks its lid is shut: the proof of the reset below.
        if this && matches!(director.player.ball_clip, Some((super::battle_director::BallClip::Fall | super::battle_director::BallClip::Rock(_), t)) if t > 0.05) {
            let lid = children.iter_descendants(entity).find_map(|e| bones.get(e).ok().filter(|(n, ..)| n.as_str() == "UpperParts").map(|(_, t, _, _)| t.rotation));
            if let (Some(lid), Some(closed)) = (lid, model.lid_closed) {
                model.lid_open_at_rest |= lid.angle_between(closed) > 0.1;
            }
            model.stand_in_drawn |= drawn_seen.iter().any(|v| v.get());
        }
    }
    if std::env::args().any(|a| a == "--battle-flow-ball-close") && matches!(director.player.ball, Some(super::battle_director::Ball::Opening(_))) {
        ball_log(&format!("opening: on {on} has {has} shown {shown}"));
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
        // With no clip asked (in the hand, in flight) the ball is CLOSED: the Open clip at its first frame. Bevy leaves
        // a stopped clip's last pose on the bones, so a ball used before came back open (BL-3236 point 6).
        let want = want.or(Some((1, 0.)));
        if std::env::args().any(|a| a == "--battle-flow-ball-close") {
            ball_log(&format!("clip want {want:?} current {:?} key {} seek {:?}", clips.current, clips.key, clips.current.and_then(|i| player.animation(clips.nodes[i]).map(|a| (a.seek_time(), a.is_paused())))));
        }
        match want {
            Some((i, t)) => {
                if clips.current != Some(i) {
                    for (e, bind) in &clips.bind {
                        if let Ok((_, mut t, _, _)) = bones.get_mut(*e) {
                            *t = *bind;
                        }
                    }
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
    // The ball lies on the ground: its centre is one radius above it.
    let rest = spot(side) + Vec3::new(0., BALL_RADIUS, if side == 1 { 0.35 } else { -0.35 });
    match b {
        // A trainer's ball: in its hand until the throw lets it go, from the hand's place at that moment to the Pokemon's
        // spot, and back to the hand when the Pokemon is recalled.
        Ball::Held => {
            // The hand that holds it: the thrower's (a catch's ball leaves the player's hand while the Pokemon it is thrown
            // at is on the other side).
            t.translation = hand_or_reach(&hands, director.player.ball_hand.unwrap_or(side));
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
        Ball::Opening(_) => {
            t.translation = rest;
            t.rotation = Quat::IDENTITY;
            // Nothing scales a ball up "to be seen": the lid's own clip opens it.
            t.scale = Vec3::ONE;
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
    mut images: ResMut<Assets<Image>>,
    mut lines: Query<(&MeshMaterial3d<StandardMaterial>, &mut Visibility), With<SpeedLines>>,
) {
    // The speed lines stand behind the foe's trainer, once; the versus shot shows them (and only it).
    if lines.is_empty() {
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(images.add(speed_lines_image())),
            unlit: true,
            fog_enabled: false,
            ..default()
        });
        c.spawn((SpeedLines, Mesh3d(meshes.add(Rectangle::new(60., 8.))), MeshMaterial3d(material), Transform::from_translation(STAGE + Vec3::new(0., 1.6, -7.5)), Visibility::Hidden));
    }
    let versus = screen.active && director.player.view == Some(super::battle_director::View::Versus);
    for (material, mut visibility) in &mut lines {
        let want = if versus { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != want {
            *visibility = want;
        }
        if versus {
            if let Some(m) = materials.get_mut(&material.0) {
                // Three pictures across the backdrop, moving sideways.
                m.uv_transform = bevy::math::Affine2::from_scale_angle_translation(Vec2::new(3., 1.), 0., Vec2::new(time.elapsed_secs() * 0.6, 0.));
            }
        }
    }
    // The ball exists once, hidden until a catch plays.
    if balls.is_empty() {
        let red = materials.add(StandardMaterial { base_color: Color::srgb_u8(214, 40, 40), perceptual_roughness: 0.5, ..default() });
        let white = materials.add(StandardMaterial { base_color: Color::srgb_u8(240, 240, 236), perceptual_roughness: 0.5, ..default() });
        let dark = materials.add(StandardMaterial { base_color: Color::srgb_u8(30, 30, 30), ..default() });
        // The drawn fallback ball, every part in the ball's own size: one scale (BALL_RADIUS) for all of them.
        let k = BALL_RADIUS / 0.12;
        c.spawn((BallPart, Transform::default(), Visibility::Hidden)).with_children(|b| {
            b.spawn((DrawnBall, Mesh3d(meshes.add(Sphere::new(BALL_RADIUS))), MeshMaterial3d(red)));
            // The white lower half: a slightly larger flattened sphere below the middle.
            // Every part of the stand-in is marked: a model of the ball hides them all (the white half, the band and the button stayed
            // drawn under the model's own ball, which looked like a second ball stacked below it, BL-3242).
            b.spawn((DrawnBall, Mesh3d(meshes.add(Sphere::new(0.121 * k))), MeshMaterial3d(white), Transform::from_xyz(0., -0.03 * k, 0.).with_scale(Vec3::new(1., 0.75, 1.))));
            b.spawn((DrawnBall, Mesh3d(meshes.add(Cylinder::new(0.123 * k, 0.018 * k))), MeshMaterial3d(dark.clone())));
            b.spawn((DrawnBall, Mesh3d(meshes.add(Cylinder::new(0.035 * k, 0.02 * k))), MeshMaterial3d(dark), Transform::from_xyz(0., 0., 0.118 * k).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))));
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

/// FireRed's own picture of the unidentified GHOST (gGhostFrontPic: `battle/ghost_front.png`, made by Setup from the player's file) on
/// the foe's spot of the stage: a flat picture facing the player's side, as FireRed draws every Pokemon. Let's Go has no model of
/// this GHOST (Setup makes none), so the picture is what stands there.
#[derive(Component)]
pub(super) struct GhostBoard;
/// How tall the GHOST's picture stands, in metres (about a middle-sized Pokemon's model).
const GHOST_BOARD_HEIGHT: f32 = 1.4;

pub(super) fn ghost_board(
    mut c: Commands,
    p: Res<Preferences>,
    stages: Res<Stages>,
    screen: Res<battle_screen::Screen>,
    director: Res<super::battle_director::Director>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut boards: Query<(Entity, &mut Transform), With<GhostBoard>>,
) {
    let directed = screen.active && director.directing();
    let key = firered_native_prototype::battle::kind_key_of(firered_native_prototype::battle::GHOST_KIND);
    let want = screen.active && p.pokemon_models && enabled(&p, &stages) && director.player.kind_on(1, directed, &screen.battle) == key && !(directed && director.player.gone[1]);
    if !want {
        for (e, _) in &boards {
            c.entity(e).despawn();
        }
        return;
    }
    // Where it stands: the foe's spot, its step toward the player when it dodges, narrower while the unveiling pinches it away.
    let (lunge, width) = if directed { (director.player.lunge[1], (1. - director.player.squeezed[1]).max(0.02)) } else { (0., 1.) };
    let at = spot(1) + Vec3::Y * (GHOST_BOARD_HEIGHT * 0.5) + Vec3::Z * lunge;
    if boards.is_empty() {
        let super::ui_parts::Portrait::Battle(picture) = super::portraits::fallback(&server, &key) else { return };
        let material = materials.add(StandardMaterial { base_color_texture: Some(picture), unlit: true, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() });
        c.spawn((
            GhostBoard,
            Mesh3d(meshes.add(Rectangle::new(1., 1.))),
            MeshMaterial3d(material),
            Transform::from_translation(at).with_rotation(facing(1)).with_scale(Vec3::new(GHOST_BOARD_HEIGHT * width, GHOST_BOARD_HEIGHT, 1.)),
            Visibility::Inherited,
        ));
    }
    for (_, mut t) in &mut boards {
        t.translation = at;
        t.scale = Vec3::new(GHOST_BOARD_HEIGHT * width, GHOST_BOARD_HEIGHT, 1.);
    }
}

/// The camera's vertical field of view.
const FOV_Y_DEGREES: f32 = 42.;
/// The part of the screen a battle view keeps its subject in, as fractions of the screen's height from the top: under the
/// name cards, above the text box (the box's top edge is about 0.74 of the way down).
pub(super) const SAFE_TOP: f32 = 0.17;

/// The bottom of the safe part, from the layout's own numbers (never a typed fraction): the top of the battle's text box over the
/// stage. From the bottom of the screen: the panel's bottom padding, the command bar (two rows of buttons and their gap), the
/// gap, and the text box (two lines of the battle's type and its padding). Its top is where a Pokemon's feet must stay above.
pub(super) fn safe_bottom_for(screen_height: f32) -> f32 {
    use super::ui_tokens as t;
    let box_h = 2. * t::BATTLE_TEXT_PAD.1 + 2. * t::BATTLE_LINE.size * t::DIALOGUE_LINE;
    ((screen_height - t::BATTLE_STAGE_BOTTOM - t::BATTLE_BAR_H - t::BATTLE_STAGE_GAP - box_h) / screen_height).clamp(0.3, 0.9)
}
/// The safe bottom of the window now (bits of an f32; 0 until the first frame, which is a 720-high window's).
static SAFE_BOTTOM_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub(super) fn safe_bottom() -> f32 {
    match SAFE_BOTTOM_BITS.load(std::sync::atomic::Ordering::Relaxed) {
        0 => safe_bottom_for(720.),
        bits => f32::from_bits(bits),
    }
}
/// Follows the window's height each frame.
pub(super) fn track_safe_bottom(window: Query<&Window, With<bevy::window::PrimaryWindow>>) {
    if let Ok(w) = window.single() {
        SAFE_BOTTOM_BITS.store(safe_bottom_for(w.height()).to_bits(), std::sync::atomic::Ordering::Relaxed);
    }
}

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
    subjects.iter().all(|(feet, h)| screen_span(eye, look, *feet, *h).is_some_and(|(top, bottom)| top >= SAFE_TOP && bottom <= safe_bottom()))
}

/// Tilts the view so the subjects, together, sit in the middle of the safe part of the screen.
fn centre(eye: Vec3, mut look: Vec3, subjects: &[(Vec3, f32)]) -> Vec3 {
    let half = (FOV_Y_DEGREES.to_radians() / 2.).tan();
    let target = (SAFE_TOP + safe_bottom()) / 2.;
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

/// One shot of a trainer's opening: where the camera stands, what it looks at, and its lens.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shot {
    pub eye: Vec3,
    pub look: Vec3,
    pub fov: f32,
}

/// The versus shot's lens: narrow, so the foe's trainer across the stage is not a speck behind the player's back.
const VERSUS_FOV_DEGREES: f32 = 22.;
/// Where the picture's width puts what the versus shot shows: the player's back near the left edge, the foe's trainer right of
/// the middle (fractions of the width).
const VERSUS_PLAYER_AT: f32 = 0.2;
const VERSUS_FOE_AT: f32 = 0.74;
/// How far behind the player's trainer the versus camera stands, in metres.
const VERSUS_BEHIND: f32 = 1.6;

/// The shots of a trainer's opening (BL-3233), placed from the stage's own spots and the trainers' heights, never from
/// numbers for one trainer: `player_h` and `foe_h` are the two trainers' heights. A cut view only; others return the main view.
pub(super) fn trainer_shot(view: super::battle_director::View, player_h: f32, foe_h: f32) -> Shot {
    use super::battle_director::View;
    let default_fov = FOV_Y_DEGREES.to_radians();
    let aspect = 16. / 9.;
    let foe = spot(3);
    match view {
        // The foe's trainer alone, whole, at the left of the picture, seen from in front of him.
        View::Pose => {
            let h = foe_h;
            let aim = foe + Vec3::Y * 0.5 * h;
            let (mut eye, mut look) = (foe + Vec3::new(0., 0.5 * h, 2.4 * h), aim);
            let mut d = 2.4 * h;
            for _ in 0..16 {
                eye = foe + Vec3::new(0., 0.5 * h, d);
                look = centre(eye, aim, &[(foe, h)]);
                if fits(eye, look, &[(foe, h)]) {
                    break;
                }
                d *= 1.1;
            }
            // Looking to his right puts him at the left: a fifth of the picture's width.
            let width = 2. * d * (default_fov / 2.).tan() * aspect;
            look.x += 0.22 * width;
            Shot { eye, look, fov: default_fov }
        }
        // Behind the player's trainer, his back and cap near at the left, the foe's trainer across from him at the right.
        View::Versus => {
            let fov = VERSUS_FOV_DEGREES.to_radians();
            let (th, tw) = ((fov / 2.).tan(), (fov / 2.).tan() * aspect);
            let me = spot(2);
            let (ez, ey) = (me.z + VERSUS_BEHIND, me.y + 0.93 * player_h);
            let (dz1, dz2) = (ez - me.z, ez - foe.z);
            // The eye's sideways place and the view's sideways slope that put the two at their places across the picture:
            // a point `dz` ahead and `x` across lands at 0.5 + ((x - eye) / dz - slope) / (2 tw).
            let (a, b) = ((VERSUS_PLAYER_AT - 0.5) * 2. * tw, (VERSUS_FOE_AT - 0.5) * 2. * tw);
            let ex = (me.x / dz1 - foe.x / dz2 - (a - b)) / (1. / dz1 - 1. / dz2);
            let slope = (foe.x - ex) / dz2 - b;
            // Its upward slope puts the foe's head a little above the middle of the picture.
            let up = (0.9 * foe_h - ey) / dz2 - (0.5 - 0.40) * 2. * th;
            let l = 10.;
            Shot { eye: Vec3::new(ex, ey, ez), look: Vec3::new(ex + slope * l, ey + up * l, ez - l), fov }
        }
        // His head and the hand with the ball, from in front of him and a little to his left.
        View::Close => {
            let h = foe_h;
            let (part_feet, part_h) = (foe + Vec3::Y * 0.42 * h, 0.62 * h);
            let aim = foe + Vec3::new(-0.10 * h, 0.74 * h, 0.);
            let mut d = 1.2 * h;
            let (mut eye, mut look) = (aim, aim);
            for _ in 0..16 {
                eye = foe + Vec3::new(0.12 * h, 0.75 * h, d);
                look = centre(eye, aim, &[(part_feet, part_h)]);
                if fits(eye, look, &[(part_feet, part_h)]) {
                    break;
                }
                d *= 1.1;
            }
            Shot { eye, look, fov: default_fov }
        }
        // Him whole and the way the ball goes, from the player's side at an angle.
        View::Mid => {
            let h = foe_h;
            let aim = foe + Vec3::new(0., 0.55 * h, 1.1);
            let away = Vec3::new(0.5, 0.12, 1.).normalize();
            let mut d = 2.6 * h;
            let (mut eye, mut look) = (aim, aim);
            for _ in 0..16 {
                eye = aim + away * d;
                look = centre(eye, aim, &[(foe, h)]);
                if fits(eye, look, &[(foe, h)]) {
                    break;
                }
                d *= 1.1;
            }
            Shot { eye, look, fov: default_fov }
        }
        View::Main | View::Side(_) | View::Ball => {
            let (eye, look) = main_view(STAGE + Vec3::new(0.9, 1.5, 5.6), STAGE + Vec3::new(-0.1, 0.45, -1.0), &[(spot(0), 0.7), (spot(1), 0.7)]);
            Shot { eye, look, fov: default_fov }
        }
    }
}

/// Runs after presentation::animate and overrides the scene camera while a battle is on.
pub(super) fn camera(
    p: Res<Preferences>,
    screen: Res<battle_screen::Screen>,
    stages: Res<Stages>,
    mut state: ResMut<StageState>,
    director: Res<super::battle_director::Director>,
    catalog: Res<models::Catalog>,
    heads: Res<Heads>,
    mut latched: Local<(Option<super::battle_director::View>, [Option<f32>; 2])>,
    time: Res<Time>,
    mut camera: Single<(&mut Transform, &mut Projection, Option<&mut DistanceFog>), With<SceneCamera>>,
    ball: Query<&Transform, (With<BallPart>, Without<SceneCamera>)>,
) {
    // `--battle-flow-ball-close` (hidden runs only): the camera stands near the ball while one is shown, to take its pictures.
    if std::env::args().any(|a| a == "--battle-flow-ball-close") && screen.active && director.player.ball.is_some() {
        if let Ok(b) = ball.single() {
            // From above and a little in front: the Pokemon beside the ball does not stand between it and the camera.
            let eye = b.translation + Vec3::new(0.15, 0.85, 0.45) * (BALL_RADIUS / 0.127);
            *camera.0 = Transform::from_translation(eye).looking_at(b.translation, Vec3::Y);
            *camera.1 = Projection::Perspective(PerspectiveProjection { fov: 30_f32.to_radians(), near: 0.02, far: 600., ..default() });
            return;
        }
    }
    // The stage's camera waits while the field's picture is still under the opening's rings, smear and white.
    let on = screen.active && enabled(&p, &stages) && state.spawned && !director.player.over_field;
    // The backdrop reaches ~90 units and the sky ~100: push the field fog out while on stage.
    if let Some(fog) = camera.2.as_mut() {
        let falloff = if on { FogFalloff::Linear { start: 60., end: 260. } } else { FogFalloff::Linear { start: 28., end: 120. } };
        if format!("{:?}", fog.falloff) != format!("{falloff:?}") { fog.falloff = falloff; }
    }
    // A new battle starts with no height kept from the last one's views.
    if !on {
        *latched = Default::default();
    }
    if !on || p.menu {
        return;
    }
    // A catch cuts to a close shot of the ball on the ground, from its landing through the rocks and the click or the break-out
    // (the director's `View::Ball`); the flight, a send-out and a return keep the wide view.
    if director.player.view == Some(super::battle_director::View::Ball) && director.player.ball.is_some() {
        if let Ok(b) = ball.single() {
            let (eye, aim) = catch_view(b.translation, STAGE + MAIN_EYE, safe_bottom());
            *camera.0 = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
            *camera.1 = Projection::Perspective(PerspectiveProjection { fov: CATCH_FOV_DEGREES.to_radians(), near: 0.01, far: 600., ..default() });
            return;
        }
    }
    // A trainer's opening cuts to its shots (BL-3233): placed from the trainers' spots and heights, no easing, no drift.
    if let Some(view) = director.player.view.filter(|v| v.is_cut()) {
        // The heads are read once when a view begins (as soon as the model shows its head) and kept for that view: the camera
        // does not drift with the pose's own motion.
        if latched.0 != Some(view) {
            *latched = (Some(view), [None; 2]);
        }
        for side in 0..2 {
            if latched.1[side].is_none() {
                latched.1[side] = heads.0[side];
            }
        }
        let shot = trainer_shot(view, trainer_height(latched.1[0]), trainer_height(latched.1[1]));
        *camera.0 = Transform::from_translation(shot.eye).looking_at(shot.look, Vec3::Y);
        *camera.1 = Projection::Perspective(PerspectiveProjection { fov: shot.fov, near: 0.05, far: 600., ..default() });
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
    let (mut eye, mut look) = (eye, look);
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
    director: Res<super::battle_director::Director>,
    mut cards_hidden: Local<(bool, bool)>,
    mut log_vis: Query<&mut Visibility, With<battle_screen::LogBox>>,
    cards: Query<(&battle_screen::MonImage, &ChildOf)>,
) {
    // No line up in the opening: no box (an empty one showed as a grey bar in the wipe).
    let empty = screen.active && ((director.opening() && !director.player.showing_line()) || director.player.line_cleared);
    for mut v in &mut log_vis {
        let want = if empty { Visibility::Hidden } else { Visibility::Inherited };
        if *v != want {
            *v = want;
        }
    }
    // The battle's name cards are not drawn over a trainer's opening shots (the pose, the versus, the close and the mid shot).
    let cut = screen.active && director.player.view.is_some_and(|v| v.is_cut());
    // A scripted battle (scripted_battle.rs) has no Pokemon of the player's: its card is not drawn at all.
    let lesson = screen.active && screen.demo.is_some();
    if (cut, lesson) != *cards_hidden {
        *cards_hidden = (cut, lesson);
        for (image, parent) in &cards {
            let hide = cut || (lesson && image.0 == 0);
            c.entity(parent.parent()).insert(if hide { Visibility::Hidden } else { Visibility::Inherited });
        }
    }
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

    /// The safe zone's bottom is the text box's top from the layout's numbers: at 720 high it lies above the box's top edge (the
    /// bar's 132 px, the gaps and the two-line box under it), and a taller window gives a larger fraction.
    #[test]
    fn the_safe_zone_ends_where_the_text_box_begins() {
        use super::super::ui_tokens as t;
        let box_top = |h: f32| h - t::BATTLE_STAGE_BOTTOM - t::BATTLE_BAR_H - t::BATTLE_STAGE_GAP - (2. * t::BATTLE_TEXT_PAD.1 + 2. * t::BATTLE_LINE.size * t::DIALOGUE_LINE);
        assert!((safe_bottom_for(720.) * 720. - box_top(720.)).abs() < 0.01);
        assert!(safe_bottom_for(720.) < 0.7, "under the old typed 0.72: the box top was 0.686 of the height before the bar had two rows");
        assert!(safe_bottom_for(1080.) > safe_bottom_for(720.) && safe_bottom_for(540.) < safe_bottom_for(720.));
    }

    /// The catch's close camera looks at the ball, stands above the ground, at the shot's distance and on the side of the player's camera.
    #[test]
    fn the_catch_camera_is_placed_from_the_ball_by_a_rule() {
        for ball in [STAGE + Vec3::new(-0.1, BALL_RADIUS, -1.0), STAGE + Vec3::new(1.5, BALL_RADIUS, 2.0), STAGE + Vec3::new(-3., BALL_RADIUS, 0.)] {
            let camera_at = STAGE + MAIN_EYE;
            let (eye, aim) = catch_view(ball, camera_at, safe_bottom_for(720.));
            let to_ball = (ball - eye).normalize();
            assert!(to_ball.dot((aim - eye).normalize()) > 0.98, "looks at the ball");
            assert!(eye.y > ball.y - BALL_RADIUS, "above the ground");
            let away = Vec3::new(eye.x - ball.x, 0., eye.z - ball.z);
            assert!(away.length() >= (CATCH_BACK * CATCH_BACK + CATCH_SIDE * CATCH_SIDE).sqrt() - 2e-3, "no nearer than the shot's distance (f32 at the stage steps by 0.00024)");
            assert!(away.dot(Vec3::new(camera_at.x - ball.x, 0., camera_at.z - ball.z)) > 0., "on the player's camera's side");
        }
    }

    /// In the catch's close view the whole ball and its shadow stay inside the free part of the screen, above the text box (whose top
    /// is the layout's own number for the window's height) and under the cards, with a margin: at 16:9 and 4:3, small and large
    /// windows, for balls resting in different places (BL-3242). The lens is vertical, so the screen's width does not move a point
    /// up or down; the heights decide, and both shapes are run through the real projection.
    #[test]
    fn the_catch_view_keeps_the_resting_ball_and_its_shadow_above_the_text_box() {
        for (w, h) in [(1280., 720.), (960., 720.), (1920., 1080.), (1440., 1080.), (854., 480.), (640., 480.)] {
            let safe = safe_bottom_for(h);
            for rest in [STAGE + Vec3::new(-0.1, BALL_RADIUS, -1.0), STAGE + Vec3::new(1.5, BALL_RADIUS, 2.0), STAGE + Vec3::new(-3., BALL_RADIUS, 0.)] {
                let camera_at = STAGE + MAIN_EYE;
                let (eye, aim) = catch_view(rest, camera_at, safe);
                let toward = Vec3::new(camera_at.x - rest.x, 0., camera_at.z - rest.z).normalize();
                let view = Mat4::look_at_rh(eye, aim, Vec3::Y);
                let proj = Mat4::perspective_rh(CATCH_FOV_DEGREES.to_radians(), w / h, 0.01, 600.);
                for p in catch_points(rest, toward) {
                    let clip = proj * view * p.extend(1.);
                    let (x, y) = (clip.x / clip.w, 0.5 - clip.y / clip.w / 2.);
                    assert!(clip.w > 0. && x.abs() < 1., "in front and inside the width at {w}x{h}");
                    assert!(y <= safe - CATCH_MARGIN + 1e-3, "{w}x{h}: a point of the ball or its shadow at {y:.3}, the box's top at {safe:.3}");
                    assert!(y >= SAFE_TOP + CATCH_MARGIN - 1e-3, "{w}x{h}: a point at {y:.3} under the cards ({SAFE_TOP})");
                }
            }
        }
    }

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
                assert!(top >= SAFE_TOP - 0.001 && bottom <= safe_bottom() + 0.001, "close view of a {h} m Pokemon: {top:.2} to {bottom:.2}");
            }
        }
        for (a, b) in [(0.25_f32, 0.25_f32), (0.25, 4.5), (4.5, 0.25), (1.0, 1.0), (4.5, 4.5)] {
            let (eye, look) = main_view(STAGE + Vec3::new(0.9, 1.5, 5.6), STAGE + Vec3::new(-0.1, 0.45, -1.0), &[(mine, a), (foe, b)]);
            for (feet, h) in [(mine, a), (foe, b)] {
                let (top, bottom) = screen_span(eye, look, feet, h).expect("in front of the camera");
                assert!(top >= SAFE_TOP - 0.001 && bottom <= safe_bottom() + 0.001, "main view of {a} m and {b} m: a {h} m one at {top:.2} to {bottom:.2}");
            }
        }
    }
}

//! Let's Go's own trade scene for an in-game trade (D-567, the owner's order: FireRed's cable trade "looks way too old so redo it with
//! modern design"). Setup (tools/letsgo/import_letsgo_trade.py, the player's own files, on the player's PC) writes
//! `assets/letsgo_effects/trade/trade.json` and the scene's models; this plays them: the backdrops, the light pipes and the cameras of
//! sd9130_trade, the Pokemon sent standing on its stage until it is taken into its ball, the ball through the pipes, the other
//! trainer's ball arriving, opening and the Pokemon that came standing out of it. FireRed's lines, cries, trade flags and the change itself
//! are unchanged (`evolution_screen`); without the files the trade is FireRed's cable part drawn from plain shapes (`trade_cable_screen`).
//!
//! The scene draws into the evolution stage's own picture (a second camera after the stage's, far from it), so the text box, the white
//! flash and the fades of the trade work as they do for it. The trade's clock (`trade_cable::Mode::Lets`) maps to Let's Go's frames
//! (60 a second) through `trade_cable::scene_frame`; the cameras and the models' own animation are set to that frame every frame, so the
//! scene plays the same whatever the frame rate.
use super::evolution_screen::{self, Actor, Evolution, Phase};
use super::letsgo_material::FieldMaterial;
use super::models::{self, Catalog};
use super::persistence::Session;
use super::trade_cable::{self, Mode};
use bevy::camera::{visibility::RenderLayers, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::asset::RenderAssetUsages;
use bevy::gltf::{Gltf, GltfAssetLabel, GltfMaterialExtras, GltfMaterialName};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Where the scene stands: far from the evolution stage (6000, 0, 6000), the map and the portraits, which share its render layer.
const AT: Vec3 = Vec3::new(6000., 0., -6000.);
/// Where a model that is not there yet waits.
const HIDE: Vec3 = Vec3::new(0., -2000., 0.);
/// A Pokemon on the stage stands at most this tall (metres): the last camera is two metres from it and a raised hand must stay in the picture.
const MAX_HEIGHT: f32 = 0.72;
/// The scene's models are in centimetres (the glTF's top node scales them by this).
const CM: f32 = 0.01;
/// The height of the ball (its centre, centimetres) as the Pokemon is taken into it and as it opens.
const TAKEN: (f32, f32) = (126., 166.);
const OPENS: (f32, f32) = (806., 846.);

#[derive(Deserialize, Debug)]
struct Manifest {
    frames: u32,
    models: Vec<Part>,
    cameras: HashMap<String, Cam>,
}

/// One effect model of the sequence: from the frame `start` its own clip runs, and it stands to the end of its part of the sequence
/// (`part_end`). The file's `end` for it is not read.
#[derive(Deserialize, Debug)]
struct Part {
    name: String,
    file: String,
    start: u32,
}

#[derive(Deserialize, Debug)]
struct Cam {
    start: u32,
    /// Radians, one number or one a frame.
    fov: Fov,
    near: f32,
    far: f32,
    position: Vec<[f32; 3]>,
    rotation: Vec<[f32; 4]>,
}

#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum Fov {
    One(f32),
    Each(Vec<f32>),
}

/// The scene's files, read once; None when this PC has no Let's Go scene or the file is not the sequence this code plays.
fn manifest() -> Option<&'static (Manifest, std::path::PathBuf)> {
    static M: OnceLock<Option<(Manifest, std::path::PathBuf)>> = OnceLock::new();
    M.get_or_init(|| {
        let dir = models::asset_root().join("letsgo_effects/trade");
        let m: Manifest = serde_json::from_str(&std::fs::read_to_string(dir.join("trade.json")).ok()?).ok()?;
        valid(&m, &dir).then_some((m, dir))
    })
    .as_ref()
}

/// The file is the sequence this code plays: Let's Go's frames, its three cameras with a place and a turn for every frame, every model there.
fn valid(m: &Manifest, dir: &std::path::Path) -> bool {
    let starts = [("p1_s01", trade_cable::SCENE_FIRST), ("p1_s02", trade_cable::TRAVEL_AT), ("p1_s03", trade_cable::ARRIVE_AT)];
    m.frames == trade_cable::SCENE_LAST
        && starts.iter().all(|(k, at)| m.cameras.get(*k).is_some_and(|c| c.start == *at && !c.position.is_empty() && c.position.len() == c.rotation.len()))
        && ["sd9130_s01_BG", "sd9130_p1_s01_ball", "sd9130_p1_s02_BG", "sd9130_s03_BG", "sd9130_s03_ball"].iter().all(|n| m.models.iter().any(|p| p.name == *n))
        && m.models.iter().filter(|p| shown(p)).all(|p| dir.join(&p.file).is_file())
}

/// Whether this model is in the player's view: the scene is cut for two players and shows the other's pipes and backdrop from the other side.
fn shown(p: &Part) -> bool {
    !p.name.contains("_p2_")
}

/// How a trade starting now is shown: Let's Go's scene when this PC has it, else FireRed's cable part (and always, under `--no-models`).
pub(super) fn mode() -> Mode {
    if std::env::args().any(|a| a == "--no-models") || manifest().is_none() {
        Mode::Fire
    } else {
        Mode::Lets
    }
}

/// The frame a model stops being drawn: the end of the part of the sequence it starts in (the scene's last frame, which it holds under
/// FireRed's last lines, is in the third part). The record's own `end` in trade.json is not where it stops (BUG-28856212): the importer
/// reads it from the nearest record head, and the travel's backdrop (`sd9130_p1_s02_BG`: the sky, the pipes and the balls' locators)
/// has 351 there, 16 frames into its 270-frame clip, while the part's camera and the balls follow it to frame 625. Read as the end, the
/// travel from frame 351 was the sky dome's flat navy alone ("trade-6"), and the arrival's backdrop (`end` 1095) was gone from the held
/// last frame under "Take good care".
fn part_end(m: &Part) -> u32 {
    [trade_cable::TRAVEL_AT, trade_cable::ARRIVE_AT, trade_cable::SCENE_LAST + 1].into_iter().find(|b| *b > m.start).unwrap_or(trade_cable::SCENE_LAST + 1)
}

/// The size (0 to 1, of its own) and white (0 to 1) of the Pokemon sent at Let's Go's frame `f`: it stands until the ball's change takes it in.
fn sent(f: f32) -> (f32, f32) {
    let k = ((f - TAKEN.0) / (TAKEN.1 - TAKEN.0)).clamp(0., 1.);
    (1. - k, k)
}

/// The size and white of the Pokemon that came: it comes out of the ball white as the ball opens and fills with its colours.
fn came(f: f32) -> (f32, f32) {
    let k = ((f - OPENS.0) / (OPENS.1 - OPENS.0)).clamp(0., 1.);
    (k, 1. - k)
}

/// The camera at frame `f`: its place (metres), turn and lens (vertical field of view in radians), the frames between two kept between.
fn camera_at(m: &Manifest, f: f32) -> (Vec3, Quat, f32, f32, f32) {
    let key = if f < trade_cable::TRAVEL_AT as f32 {
        "p1_s01"
    } else if f < trade_cable::ARRIVE_AT as f32 {
        "p1_s02"
    } else {
        "p1_s03"
    };
    let c = &m.cameras[key];
    let at = (f - c.start as f32).clamp(0., (c.position.len() - 1) as f32);
    let (i, k) = (at.floor() as usize, at.fract());
    let j = (i + 1).min(c.position.len() - 1);
    let pos = Vec3::from(c.position[i]).lerp(Vec3::from(c.position[j]), k);
    let rot = Quat::from_array(c.rotation[i]).normalize().slerp(Quat::from_array(c.rotation[j]).normalize(), k);
    let fov = match &c.fov {
        Fov::One(v) => *v,
        Fov::Each(v) => {
            let v = |n: usize| v[n.min(v.len() - 1)];
            v(i) + (v(j) - v(i)) * k
        }
    };
    (pos, rot, fov, c.near, c.far)
}

struct Piece {
    entity: Entity,
    gltf: Handle<Gltf>,
    start: u32,
    until: u32,
    /// The clip's node once its player is found and the scene's layers are set.
    node: Option<(Entity, AnimationNodeIndex)>,
    locators: Vec<(String, Entity)>,
    name: String,
}

/// The look of each material of the scene's models. The files' own materials are Let's Go's effect shaders (FxMulti01) over effect pictures
/// the importer does not read, so each is drawn here by what it is for: the backdrop's sky, the light streaks and haze across it, the glow at
/// the pipes' mouth and the pipes (the ground disc is not drawn: its edge showed as a band against the sky) (their names are Let's Go's own).
struct Looks {
    dome: Handle<StandardMaterial>,
    sky: Handle<StandardMaterial>,
    streaks: Handle<StandardMaterial>,
    haze: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    pipe: Handle<StandardMaterial>,
    pipe_back: Handle<StandardMaterial>,
}

fn picture(w: usize, h: usize, pixel: impl Fn(f32, f32) -> [u8; 4]) -> Image {
    let mut data = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            data.extend(pixel((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32));
        }
    }
    Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

/// A small steady hash for the streaks' brightness.
fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.
}

fn looks(images: &mut Assets<Image>, mats: &mut Assets<StandardMaterial>) -> Looks {
    let lerp = |a: f32, b: f32, k: f32| a + (b - a) * k;
    // Deep indigo above and below, a brighter violet-blue band in the middle.
    let sky = images.add(picture(4, 128, |_u, v| {
        let k = 1. - (v * 2. - 1.).abs();
        [(lerp(6., 40., k)) as u8, lerp(8., 38., k) as u8, lerp(40., 120., k) as u8, 255]
    }));
    // Streaks of light: columns of uneven brightness, fading along their length.
    let streaks = images.add(picture(256, 32, |u, v| {
        let col = hash((u * 256.) as u32);
        let a = if col > 0.78 { (col - 0.78) / 0.22 } else { 0. } * (1. - (v * 2. - 1.).abs()).powf(1.5);
        [255, 255, 255, (a * 255.) as u8]
    }));
    let radial = |core: f32| {
        picture(128, 128, move |u, v| {
            let (dx, dy) = (u * 2. - 1., v * 2. - 1.);
            let r = (dx * dx + dy * dy).sqrt().min(1.);
            [255, 255, 255, ((1. - r).powf(core) * 255.) as u8]
        })
    };
    let glow_tex = images.add(radial(2.2));
    // A tube's light: soft to every edge of its picture whichever way the shape's picture runs, so it glows instead of showing a flat band.
    let soft = images.add(picture(32, 32, |u, v| {
        let a = ((u * std::f32::consts::PI).sin() * (v * std::f32::consts::PI).sin()).max(0.).powf(0.7);
        [255, 255, 255, (a * 255.) as u8]
    }));
    // The sky beyond the backdrop models' edges: the colour the backdrop has at its middle, so no edge shows against it.
    let dome = images.add(picture(4, 4, |_u, _v| [24, 30, 100, 255]));
    let unlit = |color: Color, texture: Option<Handle<Image>>, mode: AlphaMode| StandardMaterial { base_color: color, base_color_texture: texture, unlit: true, alpha_mode: mode, double_sided: true, cull_mode: None, ..default() };
    Looks {
        dome: mats.add(unlit(Color::WHITE, Some(dome), AlphaMode::Opaque)),
        sky: mats.add(unlit(Color::WHITE, Some(sky), AlphaMode::Opaque)),
        streaks: mats.add(unlit(Color::srgba(0.55, 0.78, 1., 0.9), Some(streaks), AlphaMode::Add)),
        haze: mats.add(unlit(Color::srgba(0.3, 0.4, 0.9, 0.35), Some(glow_tex.clone()), AlphaMode::Add)),
        glow: mats.add(unlit(Color::srgba(0.5, 0.78, 1., 0.6), Some(glow_tex), AlphaMode::Add)),
        pipe: mats.add(unlit(Color::srgba(0.55, 0.85, 1., 0.9), Some(soft.clone()), AlphaMode::Add)),
        pipe_back: mats.add(unlit(Color::srgba(0.3, 0.5, 0.95, 0.5), Some(soft), AlphaMode::Add)),
    }
}

impl Looks {
    /// The look of the material named `name` (Let's Go's names), None for one this scene does not draw.
    fn of(&self, name: &str) -> Option<Handle<StandardMaterial>> {
        Some(match name {
            "Bg_backMT" | "trade_BG_back2MT" => self.sky.clone(),
            "Bg_fxMT" | "trade_BG_lineMT" => self.streaks.clone(),
            "Bg_grdMT" | "trade_BG_smoke" => self.haze.clone(),
            "CenterMT" => self.glow.clone(),
            n if n.ends_with("_backMT") => self.pipe_back.clone(),
            n if n.starts_with("tube") || n.starts_with("tubu") => self.pipe.clone(),
            _ => return None,
        })
    }
}

struct Parts {
    looks: Looks,
    camera: Entity,
    /// The sky all round the cameras' whole path (the backdrop models end at an edge the cameras of the pipes' part can see over).
    dome: Entity,
    pieces: Vec<Piece>,
    old: Actor,
    new: Actor,
    /// The ball of the Pokemon sent, then the other one's.
    balls: [Actor; 2],
}

#[derive(Resource, Default)]
pub(super) struct TradeScene {
    parts: Option<Parts>,
}

/// The ball's place for a ball at frame `f`: (the piece and the locator it follows), `None` while there is none: the sent ball from its
/// change to the end of the pipes, the other's from the second part to its opening.
fn follow(f: f32, ours: bool) -> Option<(&'static str, &'static str)> {
    let (s02, s03) = (trade_cable::TRAVEL_AT as f32, trade_cable::ARRIVE_AT as f32);
    match (ours, f) {
        (true, f) if f >= TAKEN.0 + 10. && f < s02 => Some(("sd9130_p1_s01_ball", "locator")),
        (true, f) if f >= s02 && f < s03 => Some(("sd9130_p1_s02_BG", "locator_p1")),
        (false, f) if f >= s02 && f < s03 => Some(("sd9130_p1_s02_BG", "locator_p2")),
        (false, f) if f >= s03 && f < OPENS.0 + 10. => Some(("sd9130_s03_ball", "locator")),
        _ => None,
    }
}

/// Builds the scene with the trade, removes it with the trade, and sets every part to the frame the trade's clock is at.
#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut c: Commands,
    mut scene: ResMut<TradeScene>,
    evo: Res<Evolution>,
    stage: Res<evolution_screen::Stage>,
    session: Res<Session>,
    catalog: Option<Res<Catalog>>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    (mut meshes, mut mats, mut field_mats, mut graphs, mut images): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<FieldMaterial>>, ResMut<Assets<AnimationGraph>>, ResMut<Assets<Image>>),
    (children, names, globals, mesh_mats, material_names): (Query<&Children>, Query<&Name>, Query<&GlobalTransform>, Query<&MeshMaterial3d<FieldMaterial>>, Query<&GltfMaterialName>),
    (mut transforms, mut players, mut cameras, mut visibility, mut flash, mut projections): (
        Query<&mut Transform>,
        Query<&mut AnimationPlayer>,
        Query<&mut Camera>,
        Query<&mut Visibility>,
        Query<&mut BackgroundColor, With<evolution_screen::Flash>>,
        Query<&mut Projection>,
    ),
) {
    let layers = RenderLayers::layer(super::portraits::LAYER_BASE + evolution_screen::SLOT);
    let run = evo.run.as_ref().filter(|r| r.trade.as_ref().is_some_and(|t| t.mode == Mode::Lets));
    let (Some(run), Some((manifest, _)), Some(image)) = (run, manifest(), stage.image()) else {
        if let Some(p) = scene.parts.take() {
            for e in [p.camera, p.dome, p.old.entity, p.new.entity, p.balls[0].entity, p.balls[1].entity].into_iter().chain(p.pieces.iter().map(|x| x.entity)) {
                c.entity(e).despawn();
            }
        }
        return;
    };
    let Some(trade) = run.trade.as_ref() else { return };
    if scene.parts.is_none() {
        let (from_key, into_key) = evolution_screen::trade_keys(run, &session);
        let card = meshes.add(Rectangle::new(1., 1.));
        let sphere = meshes.add(Sphere::new(0.5));
        let cat = catalog.as_deref();
        let old = evolution_screen::spawn_actor(&mut c, cat, &server, &mut mats, &card, &layers, &from_key, AT + HIDE);
        let new = evolution_screen::spawn_actor(&mut c, cat, &server, &mut mats, &card, &layers, &into_key, AT + HIDE);
        let balls = [0, 1].map(|i| evolution_screen::spawn_ball(&mut c, cat, &mut mats, &mut images, &sphere, &layers, trade.balls[i], AT + HIDE));
        let camera = c
            .spawn((
                Camera3d::default(),
                // After the stage's own camera (order -4), into the same picture, cleared black: the stage is behind it until it is on.
                Camera { target: RenderTarget::Image(image.clone().into()), order: -3, is_active: false, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
                Transform::from_translation(AT),
                Projection::Perspective(PerspectiveProjection { fov: 0.7, near: 0.05, far: 200., ..default() }),
                Tonemapping::None,
                Msaa::Sample4,
                layers.clone(),
            ))
            .id();
        let pieces = manifest
            .models
            .iter()
            .filter(|p| shown(p))
            .map(|p| {
                let scene = server.load(GltfAssetLabel::Scene(0).from_asset(format!("letsgo_effects/trade/{}", p.file)));
                let entity = c.spawn((SceneRoot(scene), Transform::from_translation(AT), Visibility::Hidden)).id();
                Piece { entity, gltf: server.load(format!("letsgo_effects/trade/{}", p.file)), start: p.start, until: part_end(p), node: None, locators: Vec::new(), name: p.name.clone() }
            })
            .collect();
        let looks = looks(&mut images, &mut mats);
        let dome = c.spawn((Mesh3d(meshes.add(Sphere::new(120.))), MeshMaterial3d(looks.dome.clone()), Transform::from_translation(AT), Visibility::Hidden, layers.clone())).id();
        scene.parts = Some(Parts { looks, camera, dome, pieces, old, new, balls });
        return;
    }
    let Some(p) = scene.parts.as_mut() else { return };
    let t = match run.phase {
        Phase::Hold(t) => t,
        _ => trade_cable::end_at(Mode::Lets),
    };
    let f = trade_cable::scene_frame(t);
    let on = t >= trade_cable::start(Mode::Lets, trade_cable::Beat::Send);

    // The black the scene fades in and out of (the stage's own flash, set black: the stage's system set it white and clear first).
    for mut bg in &mut flash {
        bg.0 = Color::srgba(0., 0., 0., trade_cable::fade(t));
    }
    // The scene is the only camera into the picture while it is on (a second camera into a picture does not clear it).
    if let Ok(mut cam) = cameras.get_mut(p.camera) {
        cam.is_active = on;
    }
    if let Some(stage_camera) = stage.camera() {
        if let Ok(mut cam) = cameras.get_mut(stage_camera) {
            cam.is_active = !on;
        }
    }
    let (pos, rot, fov, near, far) = camera_at(manifest, f);
    let far = far.max(300.);
    if let Ok(mut tf) = transforms.get_mut(p.dome) {
        tf.translation = AT + pos;
    }
    if let Ok(mut v) = visibility.get_mut(p.dome) {
        *v = if on { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok(mut tf) = transforms.get_mut(p.camera) {
        *tf = Transform { translation: AT + pos, rotation: rot, scale: Vec3::ONE };
    }
    if let Ok(mut projection) = projections.get_mut(p.camera) {
        *projection = Projection::Perspective(PerspectiveProjection { fov, near, far, ..default() });
    }

    // The models: layers, clip and locators once their file is in; then the frame's pose of each.
    for piece in &mut p.pieces {
        if piece.node.is_none() {
            let Some(gltf) = gltfs.get(&piece.gltf) else { continue };
            let all: Vec<Entity> = children.iter_descendants(piece.entity).collect();
            if all.is_empty() {
                continue;
            }
            for e in &all {
                c.entity(*e).try_insert(layers.clone());
                // Each mesh is drawn by what its material is for (`Looks`); one the scene does not draw is hidden.
                if let Ok(name) = material_names.get(*e) {
                    let mut mesh = c.entity(*e);
                    mesh.remove::<(GltfMaterialExtras, MeshMaterial3d<FieldMaterial>, MeshMaterial3d<StandardMaterial>)>();
                    match p.looks.of(&name.0) {
                        Some(look) => mesh.insert(MeshMaterial3d(look)),
                        None => mesh.insert(Visibility::Hidden),
                    };
                }
            }
            let clip = gltf.named_animations.get("Play").cloned();
            let player = all.iter().copied().find(|e| players.get(*e).is_ok());
            piece.locators = all.iter().filter_map(|e| names.get(*e).ok().filter(|n| n.as_str().starts_with("locator")).map(|n| (n.as_str().to_owned(), *e))).collect();
            piece.node = Some(match (player, clip) {
                (Some(e), Some(clip)) => {
                    let (graph, node) = AnimationGraph::from_clip(clip);
                    c.entity(e).try_insert(AnimationGraphHandle(graphs.add(graph)));
                    if let Ok(mut pl) = players.get_mut(e) {
                        pl.play(node).pause();
                    }
                    (e, node)
                }
                // A model with no clip stands as it is made.
                _ => (Entity::PLACEHOLDER, AnimationNodeIndex::default()),
            });
        }
        let here = f >= piece.start as f32 && f < piece.until as f32;
        if let Ok(mut v) = visibility.get_mut(piece.entity) {
            *v = if here && on { Visibility::Inherited } else { Visibility::Hidden };
        }
        if let (Some((e, node)), true) = (piece.node, here) {
            if let Ok(mut pl) = players.get_mut(e) {
                if let Some(a) = pl.animation_mut(node) {
                    a.seek_to((f - piece.start as f32) / trade_cable::FPS);
                }
            }
        }
    }

    // The Pokemon: the one sent stands in the middle of the stage until the ball takes it in; the one that comes stands out of the other ball.
    let (old_size, old_white) = sent(f);
    let (new_size, new_white) = came(f);
    for (actor, size, white) in [(&mut p.old, old_size, old_white), (&mut p.new, new_size, new_white)] {
        if actor.base.is_none() {
            actor.base = transforms.get(actor.entity).ok().map(|t| t.scale);
        }
        let fit = (MAX_HEIGHT / actor.height.max(0.01)).min(1.);
        if let (Some(base), Ok(mut tf)) = (actor.base, transforms.get_mut(actor.entity)) {
            tf.translation = if size > 0.002 { AT + Vec3::new(0., actor.middle * fit * (1. - size), 0.) } else { AT + HIDE };
            tf.scale = base * (size * fit).max(0.001);
        }
        evolution_screen::dress(actor, white, &mut c, &children, &mesh_mats, &mut field_mats, &mut mats);
    }

    // The balls ride the models' own locators (the ball models' clips, the pipes' joints): their place, turn and squash, at a ball's real size.
    for (i, ball) in p.balls.iter_mut().enumerate() {
        if ball.base.is_none() {
            ball.base = transforms.get(ball.entity).ok().map(|t| t.scale);
        }
        let at = follow(f, i == 0).and_then(|(model, loc)| {
            let piece = p.pieces.iter().find(|x| x.name == model)?;
            let (_, e) = piece.locators.iter().find(|(n, _)| n == loc)?;
            globals.get(*e).ok().map(GlobalTransform::compute_transform)
        });
        if let (Some(base), Ok(mut tf)) = (ball.base, transforms.get_mut(ball.entity)) {
            match at {
                Some(g) if g.scale.x > CM * 0.05 => {
                    tf.translation = g.translation;
                    tf.rotation = g.rotation;
                    tf.scale = base * (g.scale / CM);
                }
                _ => tf.translation = AT + HIDE,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest_of(frames: u32) -> Manifest {
        let cam = |start: u32| Cam { start, fov: Fov::One(0.7), near: 0.3, far: 100., position: vec![[0., 0., 1.], [0., 0., 3.]], rotation: vec![[0., 0., 0., 1.]; 2] };
        Manifest { frames, models: Vec::new(), cameras: [("p1_s01".to_owned(), cam(5)), ("p1_s02".to_owned(), cam(335)), ("p1_s03".to_owned(), cam(625))].into() }
    }

    /// The Pokemon sent stands whole until the ball's change and is gone into it; the one that comes is out when the ball has opened.
    #[test]
    fn the_pokemon_sent_is_taken_in_and_the_one_that_comes_comes_out() {
        assert_eq!(sent(trade_cable::SCENE_FIRST as f32), (1., 0.));
        assert_eq!(sent(TAKEN.1), (0., 1.));
        assert_eq!(came(OPENS.0), (0., 1.));
        assert_eq!(came(trade_cable::SCENE_LAST as f32), (1., 0.));
        // Never both on the stage at once.
        assert!((trade_cable::SCENE_FIRST..=trade_cable::SCENE_LAST).all(|f| sent(f as f32).0 == 0. || came(f as f32).0 == 0.));
    }

    /// A camera frame between two is between them, and a sequence of another length is refused (its three parts would not line up).
    #[test]
    fn the_camera_is_read_between_its_frames_and_the_sequence_is_checked() {
        let m = manifest_of(trade_cable::SCENE_LAST);
        let (pos, _, fov, ..) = camera_at(&m, 5.5);
        assert!((pos.z - 2.).abs() < 1e-5 && (fov - 0.7).abs() < 1e-6);
        assert!(camera_at(&m, 625.).0.z == 1. && camera_at(&m, 1095.).0.z == 3.);
        assert!(!valid(&manifest_of(1000), std::path::Path::new(".")));
    }

    /// A model stands to the end of its part of the sequence; the balls have a place all the way from the change to the opening.
    #[test]
    fn parts_stand_to_the_end_of_their_part_and_a_ball_is_followed_all_the_way() {
        let part = |start: u32| Part { name: "x".into(), file: "x".into(), start };
        assert_eq!((part_end(&part(5)), part_end(&part(335)), part_end(&part(625))), (335, 625, 1096));
        for f in (TAKEN.0 as u32 + 10)..(trade_cable::TRAVEL_AT) {
            assert!(follow(f as f32, true).is_some());
        }
        for f in trade_cable::TRAVEL_AT..(OPENS.0 as u32 + 10) {
            assert!(follow(f as f32, false).is_some(), "{f}");
        }
    }

    /// The models trade.json lists as Setup makes it from Let's Go's sd9130_trade (name, start, the record's `end`; the made file of a
    /// 0.20.4 install).
    const MADE: [(&str, u32, u32); 10] = [
        ("sd9130_s01_BG", 5, 335),
        ("sd9130_p1_s01_pipe", 5, 5),
        ("sd9130_p2_s01_pipe", 5, 5),
        ("sd9130_p1_s01_ball", 5, 335),
        ("sd9130_p1_s02_BG", 335, 351),
        ("sd9130_p2_s02_BG", 335, 351),
        ("sd9130_s03_BG", 625, 1095),
        ("sd9130_p1_s03_pipe", 625, 625),
        ("sd9130_p2_s03_pipe", 625, 625),
        ("sd9130_s03_ball", 625, 1095),
    ];

    /// BUG-28856212 ("trade-6", a flat navy frame mid-trade): every frame of the scene, the held last one too, has a backdrop standing, and
    /// a ball follows only a model that stands (its clip is set to the frame only then). On the old rule (the record's `end`) the travel's
    /// backdrop stopped at 351 and the arrival's at 1095, and the camera saw the sky dome alone.
    #[test]
    fn every_frame_of_the_scene_has_its_backdrop_and_the_model_its_ball_follows() {
        let parts: Vec<Part> = MADE.iter().map(|(name, start, _)| Part { name: (*name).into(), file: format!("models/{name}.glb"), start: *start }).collect();
        let standing = |f: u32, name: &str| parts.iter().any(|p| p.name == name && shown(p) && p.start <= f && f < part_end(p));
        for f in trade_cable::SCENE_FIRST..=trade_cable::SCENE_LAST {
            assert!(parts.iter().any(|p| p.name.ends_with("_BG") && standing(f, &p.name)), "frame {f}: no backdrop");
            for ours in [true, false] {
                if let Some((model, _)) = follow(f as f32, ours) {
                    assert!(standing(f, model), "frame {f}: the ball follows {model}, which is not standing");
                }
            }
        }
        // The old rule, for the record: the travel's backdrop stood 16 frames.
        let old_end = |start: u32, end: u32| if end > start { end } else { part_end(&Part { name: String::new(), file: String::new(), start }) };
        assert!(!MADE.iter().any(|(name, start, end)| name.ends_with("_BG") && !name.contains("_p2_") && *start <= 481 && 481 < old_end(*start, *end)), "trade-6 (frame 481): no backdrop");
    }
}

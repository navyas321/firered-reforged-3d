//! `--model-sheet <dir>` (BL-2866 R5, roaming design section 15), hidden and silent: draws every imported
//! Pokémon alone on a plain floor with a one-metre grid and saves pictures for the look report:
//! - `<key>_scale_0.png` .. `_scale_8.png`: the fixed camera that also framed Red in `_red_scale.png`,
//!   with the Idle pose held at nine moments an eighth of the clip apart, the moments the importer
//!   measured (D-34): the report compares each picture with the importer's height at that moment. It is
//!   orthographic and level, so a paw or a spread of slime reaching toward the camera is not drawn lower
//!   or taller than it is: picture rows are metres;
//! - `<key>_front_a/_b/_c.png`: framed to the Pokémon's size and float height, front, playing, at 0,
//!   0.13 and 0.41 of the Idle clip (uneven, so a loop that repeats within the clip still shows motion
//!   between some pair: the idle check);
//! - `<key>_side.png`, `<key>_three.png`: side and three-quarter views;
//! - `<key>_field.png`: for a kind that roams with Let's Go's field idle (not the battle one), front,
//!   idling with it (D-37);
//! - `<key>_look.png`, `<key>_look_albedo.png`, `<key>_look_light.png` (BL-2946, D-46): front, the Idle
//!   pose held at its start, drawn as the game draws it, then its colour textures alone (unlit), then how
//!   much each pixel faces the light (0.5 + 0.5 N.L as grey): the report compares the lit and shaded
//!   sides with the colour texture under them.
//! - `--face` (BL-3222) draws only the named kinds (`--only a,b`; people too), each as `<key>_face.png` (as drawn) and
//!   `<key>_face_albedo.png` (colour texture alone), face on, the camera aimed at the kind's head centre
//!   and a window `--face-window W` (default 0.7) times the kind's height tall, so an eye can be judged; `--face-size N` sets the
//!   picture's side (default 640).
//! - `--motion walk|run` (BL-3241) plays that field clip in the pictures that play (front_a/b/c, side, three), not the Idle.
//! - `--ride` (R5, design 0.13.0 RD-6) draws, for each rideable kind (`--only a,b`), RED on the Pokemon in its riding motions:
//!   `<key>_<pose>_<view>.png` for the poses ride_idle and ride_walk_0/1/2 (RideWalk at 0, a third and two thirds of its clip)
//!   and the views side and three: RED at his own size, the Pokemon at the native size its motions were made for
//!   (Catalog::rider_place); no scale pictures.
//! The floor, grid and background are unlit flat colours, so tools/model_sheet.py can separate the
//! Pokémon from them by colour. Pictures go to the given folder: never committed, never in CI.
use super::*;
use bevy::camera::{RenderTarget, ScalingMode};
use bevy::camera::visibility::RenderLayers;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::path::PathBuf;

/// The render layer only the sheet camera sees.
pub(super) const LAYER: usize = 7;
const SIZE: u32 = 640;
/// Far from every map, so no scenery is in view.
const ORIGIN: Vec3 = Vec3::new(-400., 0., -400.);
/// Unlit key colours (tools/model_sheet.py uses the same values).
const SKY: [u8; 3] = [31, 48, 61];
const FLOOR: [u8; 3] = [40, 140, 160];
const LINE: [u8; 3] = [20, 90, 110];
/// How long a model may take to load; how long a picture is given to render before the next step.
const LOAD_TIMEOUT: f32 = 20.;
const AFTER: f32 = 0.12;
/// The pictures of each kind, in order.
const PLAN: [&str; 17] = [
    "scale_0", "scale_1", "scale_2", "scale_3", "scale_4", "scale_5", "scale_6", "scale_7", "scale_8",
    "front_a", "front_b", "front_c", "side", "three", "look", "look_albedo", "look_light",
];

/// The pictures of `--face`.
const FACE_PLAN: [&str; 2] = ["face", "face_albedo"];

/// A number given after a flag, if any.
fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Plate,
    Red,
    Load,
    /// The camera is on picture n: wait, then take it.
    Shots(u8),
    /// Picture n was requested: let it render before the camera moves or the model goes.
    After(u8),
    /// `--ride`: the next kind and its rider are loading; picture n of the ride plan is on; picture n was requested.
    RideLoad,
    RideShots(u8),
    RideAfter(u8),
    /// The field picture's model is loading (D-37).
    Field,
}

#[derive(Resource)]
pub(super) struct Sheet {
    /// The output folder; None when this run is not a model sheet.
    dir: Option<PathBuf>,
    keys: Vec<String>,
    index: usize,
    step: Step,
    since: f32,
    image: Handle<Image>,
    camera: Option<Entity>,
    model: Option<Entity>,
    /// The field picture's model is showing (it replaced the battle-idle one).
    field: bool,
    red: Option<Entity>,
    log: Vec<String>,
    /// `--face`: only face pictures; where the camera looks (the eye materials' centre) once the model is loaded.
    face: bool,
    aim: Option<Vec3>,
    /// `--face-window`: how tall the face picture's window is, in the kind's heights.
    window: f32,
    /// `--motion walk|run`: the field clip the pictures play (1 Walk, 2 Run) instead of the Idle (BL-3241).
    motion: Option<usize>,
    /// `--ride`: RED on each rideable kind (R5); `rider` is the RED standing on the kind that `model` holds.
    ride: bool,
    rider: Option<Entity>,
}

impl Sheet {
    /// The pictures of each kind, in order.
    fn plan(&self) -> &'static [&'static str] {
        if self.face { &FACE_PLAN } else { &PLAN }
    }

    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            keys: Vec::new(),
            index: 0,
            step: if std::env::args().any(|a| a == "--ride") { Step::RideLoad } else { Step::Plate },
            since: 0.,
            image: Handle::default(),
            camera: None,
            model: None,
            field: false,
            red: None,
            log: Vec::new(),
            face: std::env::args().any(|a| a == "--face"),
            motion: flag_value(&std::env::args().collect::<Vec<_>>(), "--motion").and_then(|v| match v.as_str() { "walk" => Some(1), "run" => Some(2), _ => None }),
            window: flag_value(&std::env::args().collect::<Vec<_>>(), "--face-window").and_then(|v| v.parse::<f32>().ok()).filter(|w| (0.1..=8.0).contains(w)).unwrap_or(0.7),
            aim: None,
            ride: std::env::args().any(|a| a == "--ride"),
            rider: None,
        }
    }
}

/// The pictures of `--ride` for each kind: the pose (the file's name), its clip, the moment of the clip it holds (a share of
/// its length) and the view.
const RIDE_PLAN: [(&str, bool, f32, &str); 8] = [
    ("ride_idle_side", false, 0., "side"), ("ride_idle_three", false, 0., "three"),
    ("ride_walk_0_side", true, 0., "side"), ("ride_walk_0_three", true, 0., "three"),
    ("ride_walk_1_side", true, 1. / 3., "side"), ("ride_walk_1_three", true, 1. / 3., "three"),
    ("ride_walk_2_side", true, 2. / 3., "side"), ("ride_walk_2_three", true, 2. / 3., "three"),
];

fn unlit(materials: &mut Assets<StandardMaterial>, rgb: [u8; 3]) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: Color::srgb_u8(rgb[0], rgb[1], rgb[2]), unlit: true, ..default() })
}

/// Height in metres the orthographic scale view shows (from 0.3 m below the floor).
const SCALE_VIEW_M: f32 = 6.0;

/// Camera transform and projection for a view: the plate (perspective, floor and sky, for the colour
/// key), the fixed scale view (orthographic and level: Red and every Pokémon in true metres), or one
/// framed to a Pokémon of height `h` from the front, the side or three-quarters.
fn view(name: &str, h: f32, float: f32) -> (Transform, Projection) {
    if name == "plate" {
        let t = Transform::from_translation(ORIGIN + Vec3::new(-0.6, 1.2, 6.5)).looking_at(ORIGIN + Vec3::new(-0.6, 1.0, 0.), Vec3::Y);
        return (t, Projection::Perspective(PerspectiveProjection::default()));
    }
    if name.starts_with("scale") || name == "red_scale" {
        let y = SCALE_VIEW_M / 2. - 0.3;
        let t = Transform::from_translation(ORIGIN + Vec3::new(-0.6, y, 8.)).looking_at(ORIGIN + Vec3::new(-0.6, y, 0.), Vec3::Y);
        let ortho = OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: SCALE_VIEW_M },
            ..OrthographicProjection::default_3d()
        };
        return (t, Projection::Orthographic(ortho));
    }
    if name.starts_with("face") {
        // `h` is the window's height (the kind's height times `--face-window`) and `float` the head centre's height above the floor
        // tall: the 45 degree view's height at distance d is 0.828 d.
        let d = h / 0.828;
        let at = ORIGIN + Vec3::Y * float;
        return (Transform::from_translation(at + Vec3::Z * d).looking_at(at, Vec3::Y), Projection::Perspective(PerspectiveProjection::default()));
    }
    // Distance in proportion to the size, so a Caterpie fills the picture as a Snorlax does (D-34).
    let h = h.max(0.3);
    let d = h * 3.2;
    let dir = match name {
        "side" => Vec3::X,
        "three" => Vec3::new(1., 0., 1.).normalize(),
        _ => Vec3::Z,
    };
    let at = ORIGIN + Vec3::Y * (float + h * 0.5);
    (Transform::from_translation(at + dir * d + Vec3::Y * h * 0.35).looking_at(at, Vec3::Y), Projection::Perspective(PerspectiveProjection::default()))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut c: Commands,
    mut sheet: ResMut<Sheet>,
    time: Res<Time>,
    catalog: Res<models::Catalog>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<&mut models::Character>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<SheetCamera>>,
    mut exit: MessageWriter<AppExit>,
    mut look: ResMut<letsgo_material::LookPass>,
    (joints, parents): (Query<(Entity, &Name, &GlobalTransform)>, Query<&ChildOf>),
) {
    let sheet = &mut *sheet;
    let Some(dir) = sheet.dir.clone() else { return };
    if sheet.camera.is_none() {
        let _ = std::fs::create_dir_all(&dir);
        sheet.keys = catalog.pokemon_keys();
        // `--only key,key` limits the sheet to a few kinds (quick checks).
        let args: Vec<String> = std::env::args().collect();
        if let Some(only) = args.iter().position(|a| a == "--only").and_then(|i| args.get(i + 1)) {
            let only: Vec<&str> = only.split(',').collect();
            if sheet.face {
                // Face pictures also take people, in the order named.
                sheet.keys = only.iter().filter(|k| catalog.has(k)).map(|k| k.to_string()).collect();
            } else {
                sheet.keys.retain(|k| only.contains(&k.as_str()));
            }
        }
        let side = flag_value(&args, "--face-size").and_then(|v| v.parse::<u32>().ok()).filter(|s| (64..=4096).contains(s)).unwrap_or(SIZE);
        sheet.image = images.add(Image::new_target_texture(side, side, bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb));
        let layers = RenderLayers::layer(LAYER);
        sheet.camera = Some(
            c.spawn((
                SheetCamera,
                Camera3d::default(),
                Camera {
                    target: RenderTarget::Image(sheet.image.clone().into()),
                    order: -5,
                    clear_color: ClearColorConfig::Custom(Color::srgb_u8(SKY[0], SKY[1], SKY[2])),
                    ..default()
                },
                view("plate", 1., 0.).0,
                // As the battle previews: no tone mapping (the default needs lookup tables this build
                // leaves out, and draws everything magenta without them) and no multisampling.
                bevy::core_pipeline::tonemapping::Tonemapping::None,
                Msaa::Off,
                layers.clone(),
            ))
            .id(),
        );
        // Lights only reach their own render layer.
        c.spawn((
            DirectionalLight { illuminance: 3000., shadows_enabled: false, ..default() },
            Transform::from_xyz(-3., 6., 4.).looking_at(Vec3::ZERO, Vec3::Y),
            layers.clone(),
        ));
        let floor = unlit(&mut materials, FLOOR);
        let line = unlit(&mut materials, LINE);
        c.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(12., 12.))), MeshMaterial3d(floor), Transform::from_translation(ORIGIN), layers.clone()));
        let bar_x = meshes.add(Cuboid::new(12., 0.004, 0.025));
        let bar_z = meshes.add(Cuboid::new(0.025, 0.004, 12.));
        for i in -6..=6 {
            let o = i as f32;
            c.spawn((Mesh3d(bar_x.clone()), MeshMaterial3d(line.clone()), Transform::from_translation(ORIGIN + Vec3::new(0., 0.003, o)), layers.clone()));
            c.spawn((Mesh3d(bar_z.clone()), MeshMaterial3d(line.clone()), Transform::from_translation(ORIGIN + Vec3::new(o, 0.003, 0.)), layers.clone()));
        }
        sheet.since = 0.;
        return;
    }
    sheet.since += time.delta_secs();
    if sheet.ride {
        ride_step(&mut c, sheet, &catalog, &mut roots, &mut cameras, &mut exit);
        return;
    }
    let shot = |c: &mut Commands, sheet: &Sheet, name: &str| {
        let path = sheet.dir.as_ref().map(|d| d.join(format!("{name}.png"))).unwrap_or_default();
        c.spawn(Screenshot::image(sheet.image.clone())).observe(save_to_disk(path));
    };
    // Ready, and for a Pokémon playing its clips (the pictures measure its posed shape).
    let ready = |roots: &Query<&mut models::Character>, e: Option<Entity>| e.and_then(|e| roots.get(e).ok()).is_some_and(|r| r.animated());
    match sheet.step {
        Step::Plate => {
            // The empty floor first, then Red for the scale view.
            if sheet.since > 1.0 {
                shot(&mut c, sheet, "_plate");
                sheet.red = catalog.has("red").then(|| models::spawn(&mut c, &catalog, "red", models::Role::Sheet, ORIGIN + Vec3::new(-1.6, 0., 0.)));
                sheet.step = Step::Red;
                sheet.since = 0.;
            }
        }
        Step::Red => {
            // The plate picture is taken: switch to the scale view for Red.
            if sheet.since > 0.2 {
                if let Ok((mut t, mut p)) = cameras.single_mut() {
                    (*t, *p) = view("red_scale", 1., 0.);
                }
            }
            if (ready(&roots, sheet.red) && sheet.since > 1.0) || sheet.since > LOAD_TIMEOUT {
                shot(&mut c, sheet, "_red_scale");
                sheet.step = Step::Load;
                sheet.since = -0.5;
            }
        }
        Step::Load => {
            if sheet.since < 0. {
                return;
            }
            if let Some(red) = sheet.red.take() {
                c.entity(red).despawn();
            }
            if sheet.model.is_none() {
                let Some(key) = sheet.keys.get(sheet.index).cloned() else {
                    let summary = dir.join("_sheet-log.txt");
                    let _ = std::fs::write(summary, sheet.log.join("\n"));
                    println!("model sheet: {} kinds", sheet.keys.len());
                    exit.write(AppExit::Success);
                    return;
                };
                sheet.model = Some(models::spawn(&mut c, &catalog, &key, models::Role::Sheet, ORIGIN));
                sheet.since = 0.;
                return;
            }
            let key = sheet.keys[sheet.index].clone();
            if ready(&roots, sheet.model) && sheet.since > 0.6 {
                let mut first = "scale_0";
                if sheet.face {
                    // Where the face is, in the pose the pictures hold (a skinned mesh's own box is its bind pose, far
                    // from the pose): Let's Go's own marker of the head's centre (EffHeadCenter01, in every Pokemon pack),
                    // else the head joint 0.18 of the height up, else 0.6 of the height.
                    let mine = |mut e: Entity| {
                        for _ in 0..64 {
                            if Some(e) == sheet.model { return true; }
                            match parents.get(e) { Ok(p) => e = p.parent(), Err(_) => return false }
                        }
                        false
                    };
                    let h = catalog.height(&key);
                    let find = |end: &str| joints.iter().find(|(e, n, _)| n.as_str().to_ascii_lowercase().ends_with(end) && mine(*e)).map(|(_, _, g)| g.translation());
                    let (at, how) = if let Some(c) = find("effheadcenter01") {
                        (c, "head-centre marker")
                    } else if let Some(j) = joints.iter().find(|(e, n, _)| { super::models::is_head_joint(n.as_str()) && mine(*e) }).map(|(_, _, g)| g.translation()) {
                        (j + Vec3::Y * h * 0.18, "head joint")
                    } else {
                        (ORIGIN + Vec3::Y * (catalog.float_height(&key) + h * 0.6), "no head")
                    };
                    sheet.log.push(format!("{key}: face aimed at {:.3} m above its floor ({how})", at.y - ORIGIN.y));
                    sheet.aim = Some(at);
                    first = "face";
                }
                if let Ok((mut t, mut p)) = cameras.single_mut() {
                    (*t, *p) = view(first, catalog.height(&key) * sheet.window, sheet.aim.map_or(0., |a| a.y - ORIGIN.y));
                }
                if let (Some(motion), Some(model)) = (sheet.motion, sheet.model) {
                    if let Ok(mut ch) = roots.get_mut(model) { ch.play_motion(motion); }
                }
                sheet.log.push(format!("{key}: loaded in {:.2} s", sheet.since - 0.6));
                sheet.step = Step::Shots(0);
                sheet.since = 0.;
            } else if sheet.since > LOAD_TIMEOUT {
                sheet.log.push(format!("{key}: FAILED to load within {LOAD_TIMEOUT} s"));
                if let Some(m) = sheet.model.take() {
                    c.entity(m).despawn();
                }
                sheet.index += 1;
                sheet.since = 0.;
            }
        }
        Step::Shots(n) => {
            // Each picture waits a few frames after the camera moves (and front_b/c for their moment of the
            // Idle clip, counting the render wait after each).
            let key = sheet.keys[sheet.index].clone();
            let idle = catalog.idle_seconds(&key);
            let name = sheet.plan()[n as usize];
            // The scale pictures hold the Idle pose at n/8 of the clip; the front ones play it; the look
            // pictures hold its start, so the three are the same pose.
            let hold = name.strip_prefix("scale_").and_then(|n| n.parse::<f32>().ok()).map(|n| n * idle / 8.)
                .or_else(|| (name.starts_with("look") || name.starts_with("face")).then_some(0.));
            look.mode = match name {
                "look_albedo" | "face_albedo" => letsgo_material::F_LOOK_ALBEDO,
                "look_light" => letsgo_material::F_LOOK_LIGHT,
                _ => 0,
            };
            if let Some(m) = sheet.model {
                if let Ok(mut ch) = roots.get_mut(m) {
                    ch.hold(hold);
                }
            }
            let wait = match name {
                "front_b" => (0.13 * idle - AFTER).max(0.15),
                "front_c" => (0.28 * idle - AFTER).max(0.15),
                _ => 0.15,
            };
            if sheet.since < wait {
                return;
            }
            shot(&mut c, sheet, &format!("{key}_{name}"));
            sheet.since = 0.;
            sheet.step = Step::After(n);
        }
        Step::After(n) => {
            if sheet.since < AFTER {
                return;
            }
            look.mode = 0;
            let key = sheet.keys[sheet.index].clone();
            let h = catalog.height(&key);
            let float = catalog.float_height(&key);
            sheet.since = 0.;
            if let (None, Some(field_float), false, false) = (sheet.plan().get(n as usize + 1), catalog.field_idle(&key), sheet.field, sheet.face) {
                // One more picture idling as it roams (D-37): the same kind with the field idle.
                if let Some(m) = sheet.model.take() {
                    c.entity(m).despawn();
                }
                sheet.model = Some(models::spawn(&mut c, &catalog, &key, models::Role::SheetField, ORIGIN));
                sheet.field = true;
                if let Ok((mut t, mut p)) = cameras.single_mut() {
                    (*t, *p) = view("front_a", h, field_float);
                }
                sheet.step = Step::Field;
                sheet.since = 0.;
                return;
            }
            if let Some(next) = sheet.plan().get(n as usize + 1) {
                if let Ok((mut t, mut p)) = cameras.single_mut() {
                    (*t, *p) = view(next, if sheet.face { h * sheet.window } else { h }, sheet.aim.filter(|_| sheet.face).map_or(float, |a| a.y - ORIGIN.y));
                }
                sheet.step = Step::Shots(n + 1);
            } else {
                if let Some(m) = sheet.model.take() {
                    c.entity(m).despawn();
                }
                sheet.field = false;
                sheet.aim = None;
                sheet.index += 1;
                sheet.step = Step::Load;
                sheet.since = -0.3;
            }
        }
        Step::RideLoad | Step::RideShots(_) | Step::RideAfter(_) => {}
        Step::Field => {
            // Ready and playing, then a moment of the idle, then the picture; then the next kind.
            if !(ready(&roots, sheet.model) && sheet.since > 0.6) && sheet.since < LOAD_TIMEOUT {
                return;
            }
            let key = sheet.keys[sheet.index].clone();
            shot(&mut c, sheet, &format!("{key}_field"));
            sheet.step = Step::After(PLAN.len() as u8 - 1);
            sheet.since = 0.;
        }
    }
}

#[derive(Component)]
pub(super) struct SheetCamera;

/// `--ride` (R5): for each kind, the Pokemon and RED stand together at the origin, RED at the Pokemon's own scale and raise,
/// and the eight pictures of RIDE_PLAN are taken with both holding the same moment of the same motion.
fn ride_step(
    c: &mut Commands,
    sheet: &mut Sheet,
    catalog: &models::Catalog,
    roots: &mut Query<&mut models::Character>,
    cameras: &mut Query<(&mut Transform, &mut Projection), With<SheetCamera>>,
    exit: &mut MessageWriter<AppExit>,
) {
    let Some(dir) = sheet.dir.clone() else { return };
    let ready = |roots: &Query<&mut models::Character>, e: Option<Entity>| e.and_then(|e| roots.get(e).ok()).is_some_and(|r| r.animated());
    let drop_both = |c: &mut Commands, sheet: &mut Sheet| {
        for e in [sheet.model.take(), sheet.rider.take()].into_iter().flatten() {
            c.entity(e).despawn();
        }
    };
    match sheet.step {
        Step::RideLoad => {
            if sheet.since < 0.5 {
                return;
            }
            let Some(key) = sheet.keys.get(sheet.index).cloned() else {
                let _ = std::fs::write(dir.join("_sheet-log.txt"), sheet.log.join("\n"));
                println!("ride sheet: {} kinds", sheet.keys.len());
                exit.write(AppExit::Success);
                return;
            };
            if sheet.model.is_none() {
                let place = catalog.rider_place(&key, "red").filter(|_| catalog.rideable(&key));
                let Some((mount, lift)) = place else {
                    sheet.log.push(format!("{key}: not rideable in this import"));
                    sheet.index += 1;
                    return;
                };
                let model = models::spawn(c, catalog, &key, models::Role::Sheet, ORIGIN);
                c.entity(model).insert(Transform::from_translation(ORIGIN).with_scale(Vec3::splat(mount)));
                sheet.model = Some(model);
                let red = models::spawn(c, catalog, "red", models::Role::Sheet, ORIGIN);
                c.entity(red).insert(Transform::from_translation(ORIGIN + Vec3::Y * lift));
                sheet.rider = Some(red);
                sheet.log.push(format!("{key}: mount at {mount:.3} of its drawn size, rider at 1, raised {lift:.3} m"));
                sheet.since = 0.;
                return;
            }
            if ready(roots, sheet.model) && ready(roots, sheet.rider) && sheet.since > 0.6 {
                sheet.step = Step::RideShots(0);
                sheet.since = 0.;
            } else if sheet.since > LOAD_TIMEOUT {
                sheet.log.push(format!("{key}: FAILED to load within {LOAD_TIMEOUT} s"));
                drop_both(c, sheet);
                sheet.index += 1;
                sheet.since = 0.;
            }
        }
        Step::RideShots(n) => {
            let key = sheet.keys[sheet.index].clone();
            let (name, walking, share, view_name) = RIDE_PLAN[n as usize];
            let [idle_s, walk_s] = catalog.ride_seconds(&key);
            let (clip, long, word) = if walking { ("RideWalk", walk_s, "Walk") } else { ("RideIdle", idle_s, "Idle") };
            let rider_clip = format!("Ride{:04}{word}", catalog.dex(&key));
            // The Pokemon's own height and the rider on top of it frame the picture.
            let mount = catalog.rider_place(&key, "red").map_or(1., |(m, _)| m);
            let h = catalog.height(&key) * mount + 0.9;
            if let Ok((mut t, mut p)) = cameras.single_mut() {
                (*t, *p) = view(view_name, h, catalog.float_height(&key) * mount);
            }
            for (e, which) in [(sheet.model, clip), (sheet.rider, rider_clip.as_str())] {
                if let Some(ch) = e.and_then(|e| roots.get_mut(e).ok()) {
                    ch.into_inner().ride(which, Some(share * long));
                }
            }
            if sheet.since < 0.3 {
                return;
            }
            let path = dir.join(format!("{key}_{name}.png"));
            c.spawn(Screenshot::image(sheet.image.clone())).observe(save_to_disk(path));
            sheet.step = Step::RideAfter(n);
            sheet.since = 0.;
        }
        Step::RideAfter(n) => {
            if sheet.since < AFTER {
                return;
            }
            sheet.since = 0.;
            if (n as usize) + 1 < RIDE_PLAN.len() {
                sheet.step = Step::RideShots(n + 1);
            } else {
                drop_both(c, sheet);
                sheet.index += 1;
                sheet.step = Step::RideLoad;
                sheet.since = -0.3;
            }
        }
        _ => {}
    }
}

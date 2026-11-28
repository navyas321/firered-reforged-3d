//! `--model-sheet <dir>` (BL-2866 R5, roaming design section 15), hidden and silent: draws every imported
//! Pokémon alone on a plain floor with a one-metre grid and saves pictures for the look report:
//! - `<key>_scale.png`: the fixed camera that also framed Red in `_red_scale.png` (drawn height check);
//! - `<key>_front_a/_b/_c.png`: framed to the Pokémon, front, at three idle moments 0.35 s apart;
//! - `<key>_side.png`, `<key>_three.png`: side and three-quarter views.
//! The floor, grid and background are unlit flat colours, so tools/model_sheet.py can separate the
//! Pokémon from them by colour. Pictures go to the given folder: never committed, never in CI.
use super::*;
use bevy::camera::RenderTarget;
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
/// Seconds between the three idle moments; how long a model may take to load.
const IDLE_STEP: f32 = 0.35;
const LOAD_TIMEOUT: f32 = 20.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Plate,
    Red,
    Load,
    /// The camera is on picture n: wait, then take it.
    Shots(u8),
    /// Picture n was requested: let it render before the camera moves or the model goes.
    After(u8),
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
    red: Option<Entity>,
    log: Vec<String>,
}

impl Sheet {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            keys: Vec::new(),
            index: 0,
            step: Step::Plate,
            since: 0.,
            image: Handle::default(),
            camera: None,
            model: None,
            red: None,
            log: Vec::new(),
        }
    }
}

fn unlit(materials: &mut Assets<StandardMaterial>, rgb: [u8; 3]) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: Color::srgb_u8(rgb[0], rgb[1], rgb[2]), unlit: true, ..default() })
}

/// Camera transform for a view: the fixed scale view (Red and every Pokémon at one distance), or one
/// framed to a Pokémon of height `h` from the front, the side or three-quarters.
fn view(name: &str, h: f32) -> Transform {
    if name == "scale" || name == "red_scale" || name == "plate" {
        return Transform::from_translation(ORIGIN + Vec3::new(-0.6, 1.2, 6.5)).looking_at(ORIGIN + Vec3::new(-0.6, 1.0, 0.), Vec3::Y);
    }
    let h = h.max(0.35);
    let d = h * 2.6 + 0.9;
    let dir = match name {
        "side" => Vec3::X,
        "three" => Vec3::new(1., 0., 1.).normalize(),
        _ => Vec3::Z,
    };
    let at = ORIGIN + Vec3::Y * h * 0.5;
    Transform::from_translation(at + dir * d + Vec3::Y * h * 0.35).looking_at(at, Vec3::Y)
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
    roots: Query<&models::Character>,
    mut cameras: Query<&mut Transform, With<SheetCamera>>,
    mut exit: MessageWriter<AppExit>,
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
            sheet.keys.retain(|k| only.contains(&k.as_str()));
        }
        sheet.image = images.add(Image::new_target_texture(SIZE, SIZE, bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb));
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
                view("plate", 1.),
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
    let shot = |c: &mut Commands, sheet: &Sheet, name: &str| {
        let path = sheet.dir.as_ref().map(|d| d.join(format!("{name}.png"))).unwrap_or_default();
        c.spawn(Screenshot::image(sheet.image.clone())).observe(save_to_disk(path));
    };
    let ready = |e: Option<Entity>| e.and_then(|e| roots.get(e).ok()).is_some_and(|r| r.ready);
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
            if (ready(sheet.red) && sheet.since > 1.0) || sheet.since > LOAD_TIMEOUT {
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
            if ready(sheet.model) && sheet.since > 0.6 {
                if let Ok(mut t) = cameras.single_mut() {
                    *t = view("scale", 1.);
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
            // Each picture waits a few frames after the camera moves; front_a/b/c are IDLE_STEP apart.
            let key = sheet.keys[sheet.index].clone();
            let plan: [(&str, f32); 6] = [("scale", 0.15), ("front_a", 0.15), ("front_b", IDLE_STEP), ("front_c", IDLE_STEP), ("side", 0.15), ("three", 0.15)];
            let (name, wait) = plan[n as usize];
            if sheet.since < wait {
                return;
            }
            shot(&mut c, sheet, &format!("{key}_{name}"));
            sheet.since = 0.;
            sheet.step = Step::After(n);
        }
        Step::After(n) => {
            if sheet.since < 0.12 {
                return;
            }
            let key = sheet.keys[sheet.index].clone();
            let h = catalog.height(&key);
            const NEXT: [&str; 6] = ["scale", "front_a", "front_b", "front_c", "side", "three"];
            sheet.since = 0.;
            if let Some(next) = NEXT.get(n as usize + 1) {
                if let Ok(mut t) = cameras.single_mut() {
                    *t = view(next, h);
                }
                sheet.step = Step::Shots(n + 1);
            } else {
                if let Some(m) = sheet.model.take() {
                    c.entity(m).despawn();
                }
                sheet.index += 1;
                sheet.step = Step::Load;
                sheet.since = -0.3;
            }
        }
    }
}

#[derive(Component)]
pub(super) struct SheetCamera;

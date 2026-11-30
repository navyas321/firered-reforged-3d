//! `--look-sheet <dir>` (BL-2946, decision D-46), hidden and silent: pictures of people and Pokémon for
//! the before/after sheet of the character shading. Each kind twice with the game's own camera and light:
//! - `<key>-field.png`: on Route 1 in front of the player (the player's usual camera behind him);
//! - `<key>-battle.png`: on the battle stage, in a wild battle against it (people stand beside the foe
//!   of a wild battle against Pidgey, as they never fight there themselves).
//! Pictures are of the 3D scene alone (no text or buttons). They show the default (classic-colour)
//! shading; `--char-shading classic` or `--char-shading letsgo` takes the other looks to compare; `--only
//! a,b` picks kinds (default: the D-46 list). Each view is taken three times with the kind held still at
//! the start of its idle (BL-2954): as drawn (`<key>-<view>.png`), its colour texture alone
//! (`-albedo`), and how much each pixel faces the sun (`-light`); only the kind changes in the last two,
//! so tools/look_sheet.py can find it and measure its lit and shaded sides.
//! look-sheet.json lists each picture with a square around the kind for tools/look_sheet.py. Pictures stay
//! local: never committed, never in CI.
//! `--crowd` instead measures frame time on Route 1 with eight Pokémon (the first eight kinds) standing in
//! front of the player: 900 frames once all are drawn, mean, median, 95th and 99th percentile, into
//! look-sheet.json (run it with and without `--char-shading classic` to compare); then the same in a wild battle
//! against Pidgey once its menu is up, and in each the meshes drawn (visible to a view) at the end (BL-3081's
//! cost check: run with and without `--gpu-preprocessing` or `--no-gpu-preprocessing`).
//! D-318 (no one sinking): `--look-spot <map>,<x>,<y>,<fx>,<fy>` puts the player on another cell, facing the cell
//! fx, fy (default Route 1's 11,6 facing 11,5; Pallet Town's sand is bare ground); `--look-motion walk|run`
//! plays the kind's walking or running clip in the field view; `--look-hold <s>` holds that clip (or the idle)
//! at s seconds instead of its start, so a few runs show a stride's moments.
use super::{SceneCamera, Simulation, battle_director, battle_screen, battle_stage, display, field_screen, letsgo_material, models, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use std::path::PathBuf;

/// Decision D-46's kinds: the two pale ones, ten others across the colours, and people.
const KINDS: &str = "muk,grimer,pikachu,charizard,bulbasaur,squirtle,gengar,snorlax,jigglypuff,onix,magnemite,gastly,red,clerk,woman";
/// Time a model may take to load; settle time before a picture; time a picture is given to render.
const LOAD_TIMEOUT: f32 = 20.;
const SETTLE: f32 = 1.2;
const AFTER: f32 = 0.3;
/// Seconds the whole run may take.
const RUN_LIMIT: f32 = 900.;
/// Where the player stands on Route 1: open behind him for the camera, open ahead for the kind.
const FIELD_SPOT: Cell = Cell(11, 6);

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Starter,
    Field,
    Battle,
    Crowd,
    Done,
}

/// A view being taken three ways (BL-2954): which view, the kind's model and where it stands, and the step.
#[derive(Clone, Copy, Debug)]
struct Trio {
    view: &'static str,
    subject: Entity,
    at: Vec3,
    phase: u8,
}

#[derive(Resource, Default)]
pub(super) struct LookSheet {
    trio: Option<Trio>,
    dir: Option<PathBuf>,
    keys: Vec<String>,
    stage: Stage,
    index: usize,
    sub: u8,
    since: f32,
    frames: u32,
    shown: Option<Entity>,
    pictures: Vec<serde_json::Value>,
    notes: Vec<String>,
    crowd: bool,
    crowd_shown: Vec<Entity>,
    frame_ms: Vec<f32>,
    battle_ms: Vec<f32>,
    /// Meshes visible to a view at the end of the field's and the battle's frames.
    meshes: [usize; 2],
    /// Where the player stands (map, cell, the cell faced): `--look-spot`.
    spot: (String, [i32; 4]),
    /// The field view's clip (0 idle, 1 walk, 2 run: `--look-motion`) and the moment held (`--look-hold`).
    motion: usize,
    hold_at: f32,
    motion_started: bool,
}

/// `--look-spot map,x,y,fx,fy`, else Route 1's FIELD_SPOT facing north.
fn spot_from(args: &[String]) -> (String, [i32; 4]) {
    let given = args.iter().position(|a| a == "--look-spot").and_then(|i| args.get(i + 1)).and_then(|v| {
        let p: Vec<&str> = v.split(',').collect();
        let n = |i: usize| p.get(i).and_then(|t| t.trim().parse::<i32>().ok());
        Some((p.first()?.trim().to_owned(), [n(1)?, n(2)?, n(3)?, n(4)?]))
    });
    given.unwrap_or_else(|| ("route1".to_owned(), [FIELD_SPOT.0, FIELD_SPOT.1, FIELD_SPOT.0, FIELD_SPOT.1 - 1]))
}

impl LookSheet {
    pub fn new(dir: Option<PathBuf>) -> Self {
        let args: Vec<String> = std::env::args().collect();
        let only = args.iter().position(|a| a == "--only").and_then(|i| args.get(i + 1)).cloned();
        let keys = only.as_deref().unwrap_or(KINDS).split(',').map(str::to_owned).collect();
        let crowd = args.iter().any(|a| a == "--crowd");
        let motion = match args.iter().position(|a| a == "--look-motion").and_then(|i| args.get(i + 1)).map(String::as_str) {
            Some("walk") => 1,
            Some("run") => 2,
            _ => 0,
        };
        let hold_at = args.iter().position(|a| a == "--look-hold").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(0.);
        Self { dir, keys, crowd, spot: spot_from(&args), motion, hold_at, ..default() }
    }
    fn next(&mut self, stage: Stage) {
        self.stage = stage;
        self.index = 0;
        self.sub = 0;
        self.since = 0.;
    }
}

/// The square around a model of height `h` whose feet are at `at`, in the scene picture's pixels, with
/// room for a wide kind (Muk's slime) and its shadow.
fn frame(camera: &Camera, eye: &GlobalTransform, at: Vec3, h: f32) -> Option<(f32, f32, f32)> {
    let low = camera.world_to_viewport(eye, at).ok()?;
    let high = camera.world_to_viewport(eye, at + Vec3::Y * h.max(0.3)).ok()?;
    let centre = (low + high) / 2.;
    Some((centre.x, centre.y, ((low - high).length() * 0.95).max(80.)))
}

/// A model put down on the field stands on the ground of the place it is put, as the game stands a person on
/// its own tile (models::update, Role::Npc: the ground there plus 0.025), not at the player's height: Route 1
/// rises 0.5 m from the player's cell to the cell 2.4 m ahead, and every field picture before this drew the
/// kind half a metre into the ground.
fn on_ground(scenery: &models::Scenery, letsgo: bool, map: &str, at: Vec3) -> Vec3 {
    Vec3::new(at.x, 0.025 + scenery.ground(letsgo, map, at.x, at.z), at.z)
}

/// Plays the keys and takes the pictures (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sheet: ResMut<LookSheet>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    (director, catalog, target, time): (Res<battle_director::Director>, Res<models::Catalog>, Res<display::SceneTarget>, Res<Time>),
    mut roots: Query<(&mut models::Character, &GlobalTransform)>,
    foes: Query<Entity, With<models::Character>>,
    cameras: Query<(&Camera, &GlobalTransform), With<SceneCamera>>,
    (mut exit, meshes): (MessageWriter<AppExit>, Query<&ViewVisibility, With<Mesh3d>>),
    (mut look, mut only): (ResMut<letsgo_material::LookPass>, ResMut<letsgo_material::LookOnly>),
    (scenery, prefs): (Res<models::Scenery>, Res<super::Preferences>),
) {
    let sheet = &mut *sheet;
    let Some(dir) = sheet.dir.clone() else { return };
    if sheet.stage == Stage::Done {
        return;
    }
    sheet.frames += 1;
    sheet.since += time.delta_secs();
    for k in [KeyCode::Digit1, KeyCode::Digit5] {
        keys.release(k);
    }
    let finished = sheet.stage == Stage::Crowd && sheet.battle_ms.len() >= 900;
    let Some(key) = sheet.keys.get(sheet.index).cloned().filter(|_| !finished) else {
        match sheet.stage {
            Stage::Field => sheet.next(Stage::Battle),
            _ => {
                let args: Vec<String> = std::env::args().collect();
                let shading = letsgo_material::CharShading::from_args(&args).name();
                let stats = |frames: &[f32], meshes: usize| {
                    let mut ms = frames.to_vec();
                    ms.sort_by(f32::total_cmp);
                    let at = |q: f32| ms.get(((ms.len() as f32 - 1.) * q).round() as usize).copied().unwrap_or(0.);
                    (!ms.is_empty()).then(|| serde_json::json!({
                        "frames": ms.len(),
                        "mean_ms": ms.iter().sum::<f32>() / ms.len() as f32,
                        "p50_ms": at(0.5),
                        "p95_ms": at(0.95),
                        "p99_ms": at(0.99),
                        "visible_meshes": meshes,
                    }))
                };
                let crowd = stats(&sheet.frame_ms, sheet.meshes[0]).map(|mut field| {
                    field["kinds"] = serde_json::json!(sheet.keys.iter().take(8).collect::<Vec<_>>());
                    field["battle"] = stats(&sheet.battle_ms, sheet.meshes[1]).unwrap_or_default();
                    field["switches"] = serde_json::json!(args.iter().filter(|a| a.contains("gpu-preprocessing") || a.contains("indirect")).collect::<Vec<_>>());
                    field
                });
                let json = serde_json::json!({
                    "shading": shading,
                    "pictures": sheet.pictures,
                    "crowd": crowd,
                    "notes": sheet.notes,
                    "error": (!session.error.is_empty()).then(|| session.error.clone()),
                });
                let _ = std::fs::write(dir.join("look-sheet.json"), serde_json::to_string_pretty(&json).unwrap_or_default());
                println!("look sheet: {} pictures", sheet.pictures.len());
                sheet.stage = Stage::Done;
                exit.write(AppExit::Success);
            }
        }
        return;
    };
    if time.elapsed_secs() > RUN_LIMIT {
        sheet.notes.push(format!("ran out of time at {key} ({:?} {})", sheet.stage, sheet.sub));
        sheet.keys.truncate(sheet.index);
        return;
    }
    let person = catalog.dex(&key) == 0;
    let shot = |c: &mut Commands, sheet: &mut LookSheet, view: &str, at: Vec3| {
        let Ok((camera, eye)) = cameras.single() else { return };
        let file = format!("{key}-{view}.png");
        // A floating kind is framed where it floats; people by their own height.
        let h = if person { catalog.height(&key).max(1.6) } else { catalog.height(&key) };
        let (x, y, half) = frame(camera, eye, at + Vec3::Y * catalog.float_height(&key), h).unwrap_or((0., 0., 0.));
        sheet.pictures.push(serde_json::json!({"key": key, "view": view, "file": file, "x": x, "y": y, "half": half}));
        c.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(dir.join(file)));
    };
    // A view three ways, the kind held still (BL-2954): as drawn, its colour texture alone, its light.
    if let Some(mut trio) = sheet.trio {
        const SHOW: f32 = 0.25;
        let wait = if trio.phase % 2 == 1 { SHOW } else if trio.phase == 0 { 0. } else { AFTER };
        if sheet.since < wait {
            return;
        }
        sheet.since = 0.;
        match trio.phase {
            0 => {
                if let Ok((mut ch, _)) = roots.get_mut(trio.subject) {
                    ch.hold(Some(sheet.hold_at));
                }
            }
            1 => shot(&mut c, sheet, trio.view, trio.at),
            2 => {
                only.0 = Some(catalog.path(&key));
                look.mode = letsgo_material::F_LOOK_ALBEDO;
            }
            3 => shot(&mut c, sheet, &format!("{}-albedo", trio.view), trio.at),
            4 => look.mode = letsgo_material::F_LOOK_LIGHT,
            5 => shot(&mut c, sheet, &format!("{}-light", trio.view), trio.at),
            _ => {
                look.mode = 0;
                only.0 = None;
                if let Ok((mut ch, _)) = roots.get_mut(trio.subject) {
                    ch.hold(None);
                }
                sheet.trio = None;
                return;
            }
        }
        trio.phase += 1;
        sheet.trio = Some(trio);
        return;
    }
    let ready = |e: Option<Entity>| e.and_then(|e| roots.get(e).ok()).is_some_and(|(r, _)| r.animated());
    match sheet.stage {
        Stage::Starter => {
            if session.state.party.is_empty() {
                if sheet.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            std::fs::create_dir_all(&dir).ok();
            // Route 1's tall grass by the path, facing north up the route (the sun from the left).
            // (or --look-spot's cell)
            let (map, [x, y, fx, fy]) = sheet.spot.clone();
            s.place(&map, Cell(x, y), Some(Cell(fx, fy)));
            sheet.next(if sheet.crowd { Stage::Crowd } else { Stage::Field });
            sheet.since = -1.5;
        }
        Stage::Crowd => match sheet.sub {
            0 if sheet.since > 0. => {
                // Eight in an arc ahead of the player, turned to the camera.
                let Ok((_, eye)) = cameras.single() else { return };
                let Some(player) = roots.iter().find(|(r, _)| r.is_player()).map(|(_, t)| t.translation()) else { return };
                let mut ahead = eye.forward().as_vec3();
                ahead.y = 0.;
                let ahead = ahead.normalize_or(Vec3::NEG_Z);
                let side = Vec3::new(-ahead.z, 0., ahead.x);
                let kinds: Vec<String> = sheet.keys.iter().filter(|k| catalog.dex(k) > 0).take(8).cloned().collect();
                for (i, k) in kinds.iter().enumerate() {
                    let at = player + ahead * (3.0 + (i % 2) as f32 * 1.6) + side * ((i / 2) as f32 * 1.7 - 2.55);
                    let at = on_ground(&scenery, prefs.letsgo_scenery, &s.game.map, at);
                    let to_eye = eye.translation() - at;
                    let e = models::spawn(&mut c, &catalog, k, models::Role::Shown, at);
                    c.entity(e).insert(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(to_eye.x.atan2(to_eye.z))));
                    sheet.crowd_shown.push(e);
                }
                sheet.sub = 1;
                sheet.since = 0.;
            }
            1 => {
                let all = sheet.crowd_shown.iter().all(|e| roots.get(*e).is_ok_and(|(r, _)| r.animated()));
                if (all && sheet.since > 3.0) || sheet.since > LOAD_TIMEOUT {
                    if !all {
                        sheet.notes.push("crowd: not every model loaded".into());
                    }
                    shot(&mut c, sheet, "crowd", roots.iter().find(|(r, _)| r.is_player()).map_or(Vec3::ZERO, |(_, t)| t.translation()));
                    sheet.sub = 2;
                    sheet.since = 0.;
                }
            }
            // A second for the picture to be saved, then the frames.
            2 => {
                if sheet.since > 1.0 {
                    sheet.sub = 3;
                }
            }
            3 => {
                sheet.frame_ms.push(time.delta_secs() * 1000.);
                if sheet.frame_ms.len() >= 900 {
                    sheet.meshes[0] = meshes.iter().filter(|v| v.get()).count();
                    sheet.sub = 4;
                    sheet.since = 0.;
                }
            }
            // The battle: a wild Pidgey, the same each run; its frames once the menu is up.
            4 if !battle.active && director.player.idle_or_done() => {
                if let Err(e) = field_screen::begin_wild_battle("PIDGEY", 5, 0, &mut field, &mut s, &mut session, &mut battle) {
                    sheet.notes.push(format!("crowd: the battle did not start: {e}"));
                    sheet.battle_ms = vec![0.; 900];
                }
                sheet.sub = 5;
                sheet.since = 0.;
            }
            5 if (director.choosing() && sheet.since > 3.0) || sheet.since > LOAD_TIMEOUT => {
                if !director.choosing() {
                    sheet.notes.push("crowd: the battle's menu never came up".into());
                }
                sheet.sub = 6;
            }
            6 => {
                sheet.battle_ms.push(time.delta_secs() * 1000.);
                if sheet.battle_ms.len() >= 900 {
                    sheet.meshes[1] = meshes.iter().filter(|v| v.get()).count();
                }
            }
            _ => {}
        },
        Stage::Field => match sheet.sub {
            0 if sheet.since > 0. => {
                // In front of the player, a little to the side, turned to the camera.
                let Ok((_, eye)) = cameras.single() else { return };
                let player = roots.iter().find(|(r, _)| r.is_player()).map(|(_, t)| t.translation());
                let Some(player) = player else { return };
                let mut ahead = eye.forward().as_vec3();
                ahead.y = 0.;
                let ahead = ahead.normalize_or(Vec3::NEG_Z);
                let side = Vec3::new(-ahead.z, 0., ahead.x);
                let at = on_ground(&scenery, prefs.letsgo_scenery, &s.game.map, player + ahead * 2.4 + side * 0.9);
                let to_eye = eye.translation() - at;
                let e = models::spawn(&mut c, &catalog, &key, models::Role::Shown, at);
                c.entity(e).insert(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(to_eye.x.atan2(to_eye.z))));
                sheet.shown = Some(e);
                sheet.sub = 1;
                sheet.since = 0.;
            }
            1 if (ready(sheet.shown) && sheet.since > SETTLE) || sheet.since > LOAD_TIMEOUT => {
                // --look-motion: the walking or running clip starts once the model is ready, and settles first.
                if sheet.motion > 0 && !sheet.motion_started {
                    if let Some(mut ch) = sheet.shown.and_then(|e| roots.get_mut(e).ok()).map(|(ch, _)| ch) {
                        ch.play_clip(sheet.motion);
                    }
                    sheet.motion_started = true;
                    sheet.since = 0.;
                    return;
                }
                sheet.motion_started = false;
                if let Some((e, t)) = sheet.shown.and_then(|e| roots.get(e).ok().map(|(_, t)| (e, t.translation()))) {
                    sheet.trio = Some(Trio { view: "field", subject: e, at: t, phase: 0 });
                } else {
                    sheet.notes.push(format!("{key}: not loaded on the field"));
                }
                sheet.sub = 2;
                sheet.since = 0.;
            }
            2 if sheet.since > AFTER => {
                if let Some(e) = sheet.shown.take() {
                    c.entity(e).despawn();
                }
                sheet.index += 1;
                sheet.sub = 0;
                sheet.since = 0.;
            }
            _ => {}
        },
        Stage::Battle => match sheet.sub {
            0 if sheet.since > 0.5 && !battle.active && director.player.idle_or_done() => {
                let species = if person { "PIDGEY".to_owned() } else { key.to_uppercase() };
                {
                    let persistence::Session { data, state, .. } = &mut *session;
                    let _ = state.heal_party(data);
                }
                let (map, [x, y, fx, fy]) = sheet.spot.clone();
                s.place(&map, Cell(x, y), Some(Cell(fx, fy)));
                if field_screen::begin_wild_battle(&species, 5, 0, &mut field, &mut s, &mut session, &mut battle).is_err() {
                    // A kind the battles have no data for yet: a battle against Pidgey with the kind's
                    // model in the foe's place (the stage draws the foe by its name).
                    if let Err(e) = field_screen::begin_wild_battle("PIDGEY", 5, 0, &mut field, &mut s, &mut session, &mut battle) {
                        sheet.notes.push(format!("{key}: the battle did not start: {e}"));
                        sheet.index += 1;
                        return;
                    }
                    battle.battle.mons[1].name = species.clone();
                    sheet.notes.push(format!("{key}: no battle data yet; drawn in the foe's place of a battle against Pidgey"));
                }
                sheet.sub = 1;
                sheet.since = 0.;
            }
            1 if director.choosing() && sheet.since > 1.0 => {
                if person {
                    // Beside the foe, facing the player's side as the foe does.
                    let at = battle_stage::spot(1) + Vec3::new(1.3, 0., 0.);
                    let e = models::spawn(&mut c, &catalog, &key, models::Role::Shown, at);
                    c.entity(e).insert(Transform::from_translation(at).with_rotation(battle_stage::facing(1)));
                    sheet.shown = Some(e);
                }
                sheet.sub = 2;
                sheet.since = 0.;
            }
            2 if ((!person || ready(sheet.shown)) && sheet.since > SETTLE) || sheet.since > LOAD_TIMEOUT => {
                let foe = foes.iter().find(|e| roots.get(*e).is_ok_and(|(r, _)| r.is_battle(1))).and_then(|e| roots.get(e).ok().map(|(_, t)| (Some(e), t.translation())));
                let subject = if person { sheet.shown.and_then(|e| roots.get(e).ok().map(|(_, t)| (Some(e), t.translation()))) } else { foe };
                match subject {
                    Some((Some(e), at)) => sheet.trio = Some(Trio { view: "battle", subject: e, at, phase: 0 }),
                    _ => sheet.notes.push(format!("{key}: not on the battle stage")),
                }
                sheet.sub = 3;
                sheet.since = 0.;
            }
            3 if sheet.since > AFTER => {
                // Leave by running (always succeeds at this speed).
                if !battle.active {
                    if let Some(e) = sheet.shown.take() {
                        c.entity(e).despawn();
                    }
                    sheet.index += 1;
                    sheet.sub = 0;
                    sheet.since = 0.;
                    return;
                }
                battle.battle.mons[0].stats[3] = 999;
                if director.choosing() && sheet.frames % 10 == 0 {
                    keys.press(KeyCode::Digit5);
                }
            }
            _ => {}
        },
        Stage::Done => {}
    }
}

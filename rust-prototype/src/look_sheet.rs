//! `--look-sheet <dir>` (BL-2946, decision D-46), hidden and silent: pictures of people and Pokémon for
//! the before/after sheet of the character shading. Each kind twice with the game's own camera and light:
//! - `<key>-field.png`: on Route 1 in front of the player (the player's usual camera behind him);
//! - `<key>-battle.png`: on the battle stage, in a wild battle against it (people stand beside the foe
//!   of a wild battle against Pidgey, as they never fight there themselves).
//! Pictures are of the 3D scene alone (no text or buttons). They show the default (classic) shading;
//! `--char-shading letsgo` takes the Let's Go-style ones to compare; `--only a,b` picks kinds (default:
//! the D-46 list).
//! look-sheet.json lists each picture with a square around the kind for tools/look_sheet.py. Pictures stay
//! local: never committed, never in CI.
//! `--crowd` instead measures frame time on Route 1 with eight Pokémon (the first eight kinds) standing in
//! front of the player: 900 frames once all are drawn, mean, median, 95th and 99th percentile, into
//! look-sheet.json (run it with and without `--char-shading letsgo` to compare).
use super::{SceneCamera, Simulation, battle_director, battle_screen, battle_stage, display, field_screen, models, persistence};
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

#[derive(Resource, Default)]
pub(super) struct LookSheet {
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
}

impl LookSheet {
    pub fn new(dir: Option<PathBuf>) -> Self {
        let args: Vec<String> = std::env::args().collect();
        let only = args.iter().position(|a| a == "--only").and_then(|i| args.get(i + 1)).cloned();
        let keys = only.as_deref().unwrap_or(KINDS).split(',').map(str::to_owned).collect();
        let crowd = args.iter().any(|a| a == "--crowd");
        Self { dir, keys, crowd, ..default() }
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
    roots: Query<(&models::Character, &GlobalTransform)>,
    cameras: Query<(&Camera, &GlobalTransform), With<SceneCamera>>,
    mut exit: MessageWriter<AppExit>,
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
    let finished = sheet.stage == Stage::Crowd && sheet.frame_ms.len() >= 900;
    let Some(key) = sheet.keys.get(sheet.index).cloned().filter(|_| !finished) else {
        match sheet.stage {
            Stage::Field => sheet.next(Stage::Battle),
            _ => {
                let letsgo = std::env::args().any(|a| a == "letsgo");
                let mut ms = sheet.frame_ms.clone();
                ms.sort_by(f32::total_cmp);
                let at = |q: f32| ms.get(((ms.len() as f32 - 1.) * q).round() as usize).copied().unwrap_or(0.);
                let crowd = (!ms.is_empty()).then(|| serde_json::json!({
                    "kinds": sheet.keys.iter().take(8).collect::<Vec<_>>(),
                    "frames": ms.len(),
                    "mean_ms": ms.iter().sum::<f32>() / ms.len() as f32,
                    "p50_ms": at(0.5),
                    "p95_ms": at(0.95),
                    "p99_ms": at(0.99),
                }));
                let json = serde_json::json!({
                    "shading": if letsgo { "letsgo" } else { "classic" },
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
            s.place("route1", FIELD_SPOT, Some(Cell(FIELD_SPOT.0, FIELD_SPOT.1 - 1)));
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
            _ => sheet.frame_ms.push(time.delta_secs() * 1000.),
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
                let at = player + ahead * 2.4 + side * 0.9;
                let to_eye = eye.translation() - at;
                let e = models::spawn(&mut c, &catalog, &key, models::Role::Shown, at);
                c.entity(e).insert(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(to_eye.x.atan2(to_eye.z))));
                sheet.shown = Some(e);
                sheet.sub = 1;
                sheet.since = 0.;
            }
            1 if (ready(sheet.shown) && sheet.since > SETTLE) || sheet.since > LOAD_TIMEOUT => {
                if let Some((_, t)) = sheet.shown.and_then(|e| roots.get(e).ok()) {
                    shot(&mut c, sheet, "field", t.translation());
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
                s.place("route1", FIELD_SPOT, Some(Cell(FIELD_SPOT.0, FIELD_SPOT.1 - 1)));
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
                let foe = roots.iter().find(|(r, _)| r.is_battle(1)).map(|(_, t)| t.translation());
                let at = if person { sheet.shown.and_then(|e| roots.get(e).ok()).map(|(_, t)| t.translation()) } else { foe };
                match at {
                    Some(at) => shot(&mut c, sheet, "battle", at),
                    None => sheet.notes.push(format!("{key}: not on the battle stage")),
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

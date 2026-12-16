//! `--roam-smoke script-walk <dir> <map> <x> <y> <dx> <dy>` (0.10.4), hidden and silent: pictures of a scene in which a
//! script walks the player (Pewter City's Gym guide, Oak at Pallet's grass), through the game's own path.
//!
//! The player is put on the cell before a scene's trigger and holds the direction key until a script has the field; then
//! a picture is taken every `EVERY_S` seconds while it runs (the beginning, the middle, the end of the walk) and two after
//! it, with where the camera is and what it looks at, and whether the text box is up with nothing in it. Lines the scene
//! says are turned with the confirm key. It passes when, in every picture, the player stands on the ground the map draws
//! at his place (a script's walk once kept him at 0 on a raised map, and the camera on the ground with him), the camera
//! is above him, and the text box is never up empty. (A camera pushed in by a tree or a wall is the same as when he
//! walks himself and is not checked.) Writes `<dir>/script-walk.json` and `<dir>/script-NN.png`.
use super::*;
use firered_native_prototype::Cell;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::path::PathBuf;

const EVERY_S: f32 = 0.9;
const PLAYED_STILLS: usize = 16;
const PLAYED_EVERY_S: f32 = 0.7;
const MAX_DURING: usize = 14;
const AFTER_S: [f32; 2] = [0.6, 3.0];
/// The camera's eye is at least this far above the player's feet (its lowest is a pushed-in boom, about 1.8).
const MIN_EYE_ABOVE: f32 = 1.2;
const CAMERA_ARRIVES_S: f32 = 2.5;
const GIVE_UP_S: f32 = 120.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Start,
    Settle,
    Walk,
    During,
    After,
}

/// What battle a battle run starts: a trainer's (by number) or a wild one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum BattleKind {
    Trainer(u16),
    Wild,
    /// A wild battle begun by a roaming Pokemon that touches the player, ended with a ball (C23, C26: the others stay, the caught one never returns).
    WildRoam,
}

/// The battle run's stages: the field's picture and frame times, the battle's start, its pictures and frame times.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum BStage {
    #[default]
    Field,
    FieldShot,
    /// WildRoam: the Pokemon put beside him walks into him and its battle starts.
    Touch,
    Opening,
    Choosing,
    BattleShot,
    /// WildRoam: balls are thrown until the battle is over.
    Throw,
    /// WildRoam: the field is back: every frame counts whether the foe is drawn again, and its pictures are taken.
    Back,
}

/// Seconds the field's and the battle's frame times are collected for.
const MEASURE_S: f32 = 3.;

#[derive(Resource, Default)]
pub(super) struct ScriptStills {
    dir: Option<PathBuf>,
    result: PathBuf,
    place: Option<(String, Cell, Cell)>,
    /// A walk played by hand (the key held), not a scene's script: the same pictures, taken while he walks on.
    played: bool,
    /// One picture of him standing where he is put (the camera's place at that spot), nothing walked or run.
    stand: bool,
    frame: u32,
    waited: f32,
    stage: Stage,
    placed_at: f32,
    began: f32,
    ended: f32,
    last_shot: f32,
    last_flip: f32,
    want: Option<&'static str>,
    taken: usize,
    after_taken: usize,
    /// A battle at the place (`battle-trainer <id>` or `battle-wild` after the direction): pictures of the field and of the battle,
    /// and the frame times of both (the battle scene's own run, 0.16.0).
    battle: Option<BattleKind>,
    bstage: BStage,
    bt: f32,
    field_ms: Vec<f32>,
    battle_ms: Vec<f32>,
    pictures: Vec<serde_json::Value>,
    notes: Vec<String>,
    done: bool,
    /// WildRoam: the roaming Pokemon that fights, and the frames after its battle in which it was drawn again or its roaming state was still there.
    roam_foe: Option<u32>,
    back_frames: u32,
    back_drawn: u32,
    back_since: f32,
}

impl ScriptStills {
    pub fn new(dir: Option<PathBuf>, place: Option<(String, Cell, Cell)>, played: bool, stand: bool, battle: Option<BattleKind>, result: PathBuf) -> Self {
        Self { dir, place, played, stand, battle, result, ..default() }
    }
    pub fn enabled(&self) -> bool {
        self.dir.is_some() && self.place.is_some()
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut st: ResMut<ScriptStills>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut battle: ResMut<battle_screen::Screen>,
    mut field: ResMut<field_screen::Field>,
    mut roamers: ResMut<roaming::Roamers>,
    director: Res<battle_director::Director>,
    real: Res<Time<Real>>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    if !st.enabled() || st.done {
        return;
    }
    st.frame += 1;
    for k in [KeyCode::Digit1, KeyCode::Digit5, KeyCode::Escape, KeyCode::Space, KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight] {
        keys.release(k);
    }
    if let Some(kind) = st.battle {
        drive_battle(&mut st, kind, &mut keys, &mut s, &mut session, &mut battle, &mut field, &mut roamers, &director, real.delta_secs(), time.elapsed_secs(), &mut exit);
        return;
    }
    if battle.active {
        if battle.battle.fled || battle.battle.winner.is_some() {
            if st.frame % 6 == 0 {
                keys.press(KeyCode::Escape);
            }
        } else if st.frame % 10 == 0 {
            keys.press(KeyCode::Digit5);
        }
        return;
    }
    if session.state.party.is_empty() {
        if st.frame > 10 {
            keys.press(KeyCode::Digit1);
        }
        return;
    }
    let now = time.elapsed_secs();
    st.waited += time.delta_secs();
    if st.waited > GIVE_UP_S {
        let note = format!("gave up in stage {:?} after {} pictures", st.stage, st.pictures.len());
        st.notes.push(note);
        finish(&mut st, &mut exit);
        return;
    }
    let Some((map, cell, dir)) = st.place.clone() else { return };
    match st.stage {
        Stage::Start => {
            // Oak's trigger on Pallet's grass only fires before the first Pokemon is chosen (VAR_MAP_SCENE_PALLET_TOWN_OAK 0):
            // the run's own starter choice has moved it on, so the scene is made ready again.
            if map == "pallet" {
                let _ = session.state.events.var_set(0x4050, 0);
            }
            s.place(&map, cell, Some(dir));
            st.placed_at = now;
            st.stage = Stage::Settle;
        }
        Stage::Settle => {
            if now - st.placed_at > CAMERA_ARRIVES_S && field.actors.map == map && s.game.map == map && !field.entering() && !s.game.busy() {
                st.stage = Stage::Walk;
            }
        }
        Stage::Walk if st.stand => {
            // Where he stands the camera has come to rest by now: one picture, with its numbers.
            if st.want.is_none() && st.taken == 0 && now - st.placed_at > CAMERA_ARRIVES_S + 2. {
                st.want = Some("stand");
            }
            // (The picture is written by the render thread: the run ends a moment after it was asked for.)
            if st.taken >= 1 && st.want.is_none() && now - st.last_shot > 1.5 {
                st.stage = Stage::After;
                st.after_taken = AFTER_S.len();
                finish(&mut st, &mut exit);
            }
        }
        Stage::Walk => {
            if field.active() || st.played {
                st.began = now;
                st.last_shot = now - EVERY_S;
                st.stage = Stage::During;
                return;
            }
            // Hold the way of the trigger; from the cell before it, one step is enough.
            let key = match (dir.0, dir.1) {
                (1, 0) => KeyCode::ArrowRight,
                (-1, 0) => KeyCode::ArrowLeft,
                (0, 1) => KeyCode::ArrowDown,
                _ => KeyCode::ArrowUp,
            };
            keys.press(key);
        }
        Stage::During => {
            if st.played {
                // He walks on by hand, the key held, for PLAYED_STILLS pictures.
                keys.press(match (dir.0, dir.1) {
                    (1, 0) => KeyCode::ArrowRight,
                    (-1, 0) => KeyCode::ArrowLeft,
                    (0, 1) => KeyCode::ArrowDown,
                    _ => KeyCode::ArrowUp,
                });
                if st.want.is_none() && st.taken < PLAYED_STILLS && now - st.last_shot >= PLAYED_EVERY_S {
                    st.want = Some("played");
                    st.last_shot = now;
                }
                if st.taken >= PLAYED_STILLS && st.want.is_none() {
                    st.stage = Stage::After;
                    st.after_taken = AFTER_S.len();
                    finish(&mut st, &mut exit);
                }
                return;
            }
            // Lines the scene says are turned.
            if s.game.dialogue.is_some() && now - st.last_flip > 0.8 {
                st.last_flip = now;
                keys.press(KeyCode::Space);
            }
            if st.want.is_none() && st.taken < MAX_DURING && now - st.last_shot >= EVERY_S {
                st.want = Some("during");
                st.last_shot = now;
            }
            if !field.active() && !s.game.script_locked {
                st.ended = now;
                st.stage = Stage::After;
            }
        }
        Stage::After => {
            let since = now - st.ended;
            if st.want.is_none() && st.after_taken < AFTER_S.len() && since >= AFTER_S[st.after_taken] {
                st.want = Some("after");
            }
            if st.after_taken >= AFTER_S.len() && since > AFTER_S[1] + 1.6 {
                finish(&mut st, &mut exit);
            }
        }
    }
}

/// The battle run: the player stands where he is put; the field is pictured and timed; a battle begins as the game's own helpers
/// begin one; its opening is turned with the confirm key; the versus shot and the choosing view are pictured, and the choosing view
/// timed. The pictures are named by what they show (`field`, `versus`, `main`).
#[allow(clippy::too_many_arguments)]
fn drive_battle(
    st: &mut ScriptStills,
    kind: BattleKind,
    keys: &mut ButtonInput<KeyCode>,
    s: &mut Simulation,
    session: &mut persistence::Session,
    battle: &mut battle_screen::Screen,
    field: &mut field_screen::Field,
    roamers: &mut roaming::Roamers,
    director: &battle_director::Director,
    dt: f32,
    now: f32,
    exit: &mut MessageWriter<AppExit>,
) {
    let Some((map, cell, dir)) = st.place.clone() else { return };
    if session.state.party.is_empty() {
        if st.frame > 10 {
            keys.press(KeyCode::Digit1);
        }
        return;
    }
    st.waited += dt;
    if st.waited > GIVE_UP_S {
        let note = format!("gave up in stage {:?} {:?}", st.stage, st.bstage);
        st.notes.push(note);
        finish_battle(st, exit);
        return;
    }
    let shot_taken = |st: &ScriptStills, label: &str| st.pictures.iter().any(|p| p["label"] == label);
    match st.stage {
        Stage::Start => {
            s.place(&map, cell, Some(dir));
            st.placed_at = now;
            st.stage = Stage::Settle;
        }
        Stage::Settle => {
            if now - st.placed_at > CAMERA_ARRIVES_S && field.actors.map == map && s.game.map == map && !field.entering() && !s.game.busy() {
                st.stage = Stage::Walk;
                st.began = now;
            }
        }
        _ => match st.bstage {
            BStage::Field => {
                // Where he stands the camera has come to rest: the frame times of the field, then its picture.
                let t = now - st.began;
                if t > 1. && t <= 1. + MEASURE_S {
                    st.field_ms.push(dt * 1000.);
                }
                if t > 1. + MEASURE_S + 0.3 && st.want.is_none() {
                    st.want = Some("field");
                    st.bstage = BStage::FieldShot;
                }
            }
            BStage::FieldShot => {
                if shot_taken(st, "field") && st.want.is_none() && now - st.last_shot > 1.0 {
                    {
                        let persistence::Session { data, state, .. } = &mut *session;
                        let _ = state.heal_party(data);
                        state.party.truncate(1);
                    }
                    if kind == BattleKind::WildRoam {
                        // A roaming Pokemon is put on the cell he faces; it walks into him and the roaming rules start the battle.
                        let ahead = Cell(cell.0 + dir.0, cell.1 + dir.1);
                        let id = roamers.state.place("Pidgey", 5, ahead, firered_native_prototype::roam::Movement::Walk(1.5));
                        st.roam_foe = Some(id);
                        roamers.touch(id);
                        st.bstage = BStage::Touch;
                        st.began = now;
                        return;
                    }
                    let started = match kind {
                        BattleKind::WildRoam => unreachable!("handled above"),
                        BattleKind::Trainer(id) => {
                            // The person who stands four cells ahead (JANICE at the owner's spot) starts it, as their script would.
                            let ahead = [cell.0 as f32 + dir.0 as f32 * 4., cell.1 as f32 + dir.1 as f32 * 4.];
                            let person = field.person_nearest(ahead).unwrap_or(0);
                            field_screen::begin_trainer_battle_from_person_for_smoke(id, person, false, field, s, session, battle)
                        }
                        BattleKind::Wild => field_screen::begin_wild_battle("PIDGEY", 5, 0, field, s, session, battle),
                    };
                    match started {
                        Ok(()) => {
                            st.bstage = BStage::Opening;
                            st.began = now;
                        }
                        Err(e) => {
                            st.notes.push(format!("the battle did not start: {e}"));
                            finish_battle(st, exit);
                        }
                    }
                }
            }
            BStage::Touch => {
                if battle.active {
                    st.bstage = BStage::Opening;
                    st.began = now;
                } else if now - st.began > 20. {
                    st.notes.push("the roaming Pokemon never touched him".into());
                    finish_battle(st, exit);
                }
            }
            BStage::Throw => {
                // A ball a turn (C), every page turned, the nickname question answered NO (B): until the battle is over.
                if battle.active {
                    if director.choosing() && st.frame % 20 == 0 {
                        keys.press(KeyCode::KeyC);
                    } else if st.frame % 12 == 0 {
                        keys.press(KeyCode::Space);
                    } else if st.frame % 36 == 5 {
                        keys.press(KeyCode::Escape);
                    }
                } else {
                    st.bstage = BStage::Back;
                    st.back_since = now;
                    st.want = Some("after-0");
                }
            }
            BStage::Back => {
                // The field is back: a frame counts when the foe is drawn (shown above nothing) or is still among the roaming ones with its battle over.
                st.back_frames += 1;
                if let Some(id) = st.roam_foe {
                    if roamers.state.get(id).is_some() && (roamers.shown(id) > 0. || roamers.in_battle.is_none()) {
                        st.back_drawn += 1;
                    }
                }
                let t = now - st.back_since;
                if t > 2.6 && st.want.is_none() && !shot_taken(st, "back") {
                    st.want = Some("back");
                }
                if shot_taken(st, "back") && st.want.is_none() {
                    if st.back_drawn > 0 {
                        let note = format!("the foe was drawn or still roaming in {} of {} frames after its battle", st.back_drawn, st.back_frames);
                        st.notes.push(note);
                    }
                    finish_battle(st, exit);
                }
            }
            BStage::Opening => {
                // Every page that waits for a button is turned; the versus shot is pictured once it has stood a moment.
                // (The versus shot is let stand until it has been pictured.)
                let versus_unshot = director.player.view == Some(battle_director::View::Versus) && !shot_taken(st, "versus");
                if director.waiting_for_button() && st.frame % 12 == 0 && !versus_unshot {
                    keys.press(KeyCode::Space);
                }
                if director.player.view == Some(battle_director::View::Versus) {
                    if st.ended == 0. {
                        st.ended = now;
                    }
                    if now - st.ended > 0.5 && st.want.is_none() && !shot_taken(st, "versus") {
                        st.want = Some("versus");
                    }
                }
                if director.choosing() {
                    st.bstage = BStage::Choosing;
                    st.began = now;
                }
                if now - st.began > 90. {
                    st.notes.push("the battle never reached its buttons".into());
                    finish_battle(st, exit);
                }
            }
            BStage::Choosing => {
                let t = now - st.began;
                if t > 1.5 && t <= 1.5 + MEASURE_S {
                    st.battle_ms.push(dt * 1000.);
                }
                if t > 1.5 + MEASURE_S + 0.3 && st.want.is_none() {
                    st.want = Some("main");
                    st.bstage = BStage::BattleShot;
                }
            }
            BStage::BattleShot => {
                if shot_taken(st, "main") && st.want.is_none() && now - st.last_shot > 1.0 {
                    if kind == BattleKind::WildRoam {
                        st.bstage = BStage::Throw;
                    } else {
                        finish_battle(st, exit);
                    }
                }
            }
        },
    }
}

/// The mean and the 95th percentile of frame times, in milliseconds.
fn frame_stats(v: &[f32]) -> serde_json::Value {
    if v.is_empty() {
        return serde_json::json!({"n": 0});
    }
    let mut sorted = v.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let p95 = sorted[((sorted.len() as f32 * 0.95) as usize).min(sorted.len() - 1)];
    serde_json::json!({"n": v.len(), "mean_ms": mean, "p95_ms": p95})
}

fn finish_battle(st: &mut ScriptStills, exit: &mut MessageWriter<AppExit>) {
    st.done = true;
    let ok = ["field", "main"].iter().all(|l| st.pictures.iter().any(|p| p["label"] == *l)) && st.notes.is_empty();
    let (f, b) = (frame_stats(&st.field_ms), frame_stats(&st.battle_ms));
    let diff = f["mean_ms"].as_f64().zip(b["mean_ms"].as_f64()).map(|(f, b)| b - f);
    let json = serde_json::json!({"passed": ok, "notes": st.notes, "field": f, "battle": b, "battle_minus_field_ms": diff, "pictures": st.pictures});
    if let Some(dir) = &st.dir {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("battle-scene.json"), serde_json::to_string_pretty(&json).unwrap_or_default());
        let _ = crate::smoke_report::write(&st.result, serde_json::to_string_pretty(&json).unwrap_or_default());
    }
    exit.write(if ok { AppExit::Success } else { AppExit::error() });
}

fn finish(st: &mut ScriptStills, exit: &mut MessageWriter<AppExit>) {
    st.done = true;
    let mut ok = st.stage == Stage::After && st.after_taken == AFTER_S.len() && st.taken > 0;
    if !ok {
        st.notes.push("the scene did not run to its end".into());
    }
    // A standing picture only records the camera's numbers (the checks below are for a walk).
    let pictures = if st.stand { Vec::new() } else { st.pictures.clone() };
    for p in &pictures {
        if p["on_ground"].as_bool() != Some(true) {
            ok = false;
            st.notes.push(format!("{} {}: the player is at height {} where the ground is {}", p["label"], p["n"], p["player"][1], p["ground"]));
        }
        if p["empty_box"].as_bool() == Some(true) {
            ok = false;
            st.notes.push(format!("{} {}: the text box is up with nothing in it", p["label"], p["n"]));
        }
        if p["controls_bar"].as_bool() == Some(true) {
            ok = false;
            st.notes.push(format!("{} {}: the controls bar is drawn while the script runs", p["label"], p["n"]));
        }
        // No still is skipped: what is drawn is right in every frame. The boom is the rig's (0.25 to 4.6; measured from the drawn eye, which rises over higher ground, so up to 5.0; eased out of a
        // push-in, so a little over) and the eye is above his head's height.
        let boom = p["boom"].as_f64().unwrap_or(0.);
        if !(0.2..=5.0).contains(&boom) {
            ok = false;
            st.notes.push(format!("{} {}: the camera is {boom:.2} from what it follows", p["label"], p["n"]));
        }
        let above = p["eye_above_player"].as_f64().unwrap_or(0.);
        if above < f64::from(MIN_EYE_ABOVE) {
            ok = false;
            st.notes.push(format!("{} {}: the camera is {above:.2} above the player", p["label"], p["n"]));
        }
    }
    let json = serde_json::json!({"passed": ok, "during": st.taken, "after": st.after_taken, "notes": st.notes, "pictures": st.pictures});
    if let Some(dir) = &st.dir {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("script-walk.json"), serde_json::to_string_pretty(&json).unwrap_or_default());
        let _ = crate::smoke_report::write(&st.result, serde_json::to_string_pretty(&json).unwrap_or_default());
    }
    exit.write(if ok { AppExit::Success } else { AppExit::error() });
}

/// Takes the picture `drive` asked for, after the frame is drawn, with where the camera stands.
#[allow(clippy::too_many_arguments)]
pub(super) fn capture(
    mut st: ResMut<ScriptStills>,
    mut c: Commands,
    cameras: Query<(&Camera, &GlobalTransform, Option<&super::SceneCamera>), With<Camera3d>>,
    s: Res<Simulation>,
    p: Res<Preferences>,
    session: Res<persistence::Session>,
    field: Res<field_screen::Field>,
    time: Res<Time>,
    scenery: Option<Res<super::models::Scenery>>,
    hud: Res<super::field_hud::FieldHud>,
) {
    if !st.enabled() || st.done {
        return;
    }
    let Some(label) = st.want else { return };
    // The camera the player sees: the game's own (SceneCamera). The portraits' cameras (order -3, drawn into pictures far away)
    // are active too and were picked by the first version of this check, which read their distance as the camera's boom.
    let all: Vec<_> = cameras.iter().filter(|(cam, _, _)| cam.is_active).map(|(cam, at, main)| serde_json::json!({"order": cam.order, "main": main.is_some(), "at": [at.translation().x, at.translation().y, at.translation().z]})).collect();
    let Some((_, cam_at, _)) = cameras.iter().filter(|(cam, _, main)| cam.is_active && main.is_some()).min_by_key(|(cam, _, _)| cam.order) else { return };
    let eye = cam_at.translation();
    let red = s.displayed + Vec3::Y * 1.15;
    let boom = eye.distance(red);
    // What he stands on: the ground, or on water the water's surface (BUG-6d255100, Scenery::stand).
    let ground = scenery.as_ref().map_or(0., |g| g.stand(p.letsgo_scenery, s.world.map(&s.game.map), s.displayed.x, s.displayed.z));
    let box_up = super::text_box_needed(&p, &s, &session, &field);
    let Some(dir) = st.dir.clone() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let n = st.pictures.len();
    let file = if st.battle.is_some() { format!("{label}.png") } else { format!("script-{n:02}.png") };
    crate::flat_check::shoot(&mut c, dir.join(&file));
    st.pictures.push(serde_json::json!({
        "label": label, "n": n, "file": file, "t": time.elapsed_secs(),
        "eye": [eye.x, eye.y, eye.z], "player": [s.displayed.x, s.displayed.y, s.displayed.z], "boom": boom,
        "eye_above_player": eye.y - s.displayed.y, "ground": ground, "on_ground": (s.displayed.y - ground).abs() < 0.05,
        "cameras": all, "dialogue": s.game.dialogue.is_some(), "script": field.active(),
        "controls_bar": field.active() && s.game.dialogue.is_none() && !hud.shown.prompts.is_empty(),
        "empty_box": box_up && field.active() && s.game.dialogue.is_none() && session.notice.is_none() && session.error.is_empty() && p.speed_hint.left <= 0.,
    }));
    st.last_shot = time.elapsed_secs();
    if label != "after" {
        st.taken += 1;
    } else {
        st.after_taken += 1;
    }
    st.want = None;
}

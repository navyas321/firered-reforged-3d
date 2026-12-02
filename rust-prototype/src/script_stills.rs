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

#[derive(Resource, Default)]
pub(super) struct ScriptStills {
    dir: Option<PathBuf>,
    result: PathBuf,
    place: Option<(String, Cell, Cell)>,
    /// A walk played by hand (the key held), not a scene's script: the same pictures, taken while he walks on.
    played: bool,
    /// The TOWN MAP through the real path (the Center's wall map): four pictures with the cursor moved by keys.
    town: bool,
    town_step: usize,
    town_at: f32,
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
    pictures: Vec<serde_json::Value>,
    notes: Vec<String>,
    done: bool,
}

impl ScriptStills {
    pub fn new(dir: Option<PathBuf>, place: Option<(String, Cell, Cell)>, played: bool, town: bool, result: PathBuf) -> Self {
        Self { dir, place, played, town, result, ..default() }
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
    battle: Res<battle_screen::Screen>,
    field: Res<field_screen::Field>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
    town: Res<super::town_map_screen::TownMapScreen>,
) {
    if !st.enabled() || st.done {
        return;
    }
    st.frame += 1;
    for k in [KeyCode::Digit1, KeyCode::Digit5, KeyCode::Escape, KeyCode::Space, KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight] {
        keys.release(k);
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
        Stage::Walk if st.town => {
            // The wall map: A in front of it (Space once), its line turned, the map open; then a picture, the cursor moved by the
            // keys to Pallet Town, to Route 2 and to Viridian Forest (a cave: the second name box), a picture at each.
            const ACTS: [(KeyCode, u8); 12] = [
                (KeyCode::Space, 0),
                (KeyCode::ArrowDown, 1), (KeyCode::ArrowDown, 1), (KeyCode::ArrowDown, 1),
                (KeyCode::Space, 2),
                (KeyCode::ArrowUp, 1), (KeyCode::ArrowUp, 1), (KeyCode::ArrowUp, 1), (KeyCode::ArrowUp, 1),
                (KeyCode::Space, 2),
                (KeyCode::ArrowUp, 1),
                (KeyCode::Space, 2),
            ];
            if st.frame % 120 == 0 {
                eprintln!("[town-stills] step {} want {:?} locked {} active {} busy {} dialogue {} open {} waiting {}", st.town_step, st.want, s.game.script_locked, field.active(), s.game.busy(), s.game.dialogue.is_some(), town.open, field.waiting_on());
            }
            if st.want.is_some() {
                return;
            }
            if st.town_step == 0 {
                if !s.game.script_locked && !field.active() && !s.game.busy() && now - st.last_flip > 0.5 {
                    keys.press(KeyCode::Space);
                    st.last_flip = now;
                    st.town_step = 1;
                }
                return;
            }
            if !town.open {
                // The script's line ("A TOWN MAP.") is turned until the map opens.
                if s.game.dialogue.is_some() && now - st.last_flip > 0.6 {
                    st.last_flip = now;
                    keys.press(KeyCode::Space);
                }
                st.town_at = now;
                return;
            }
            if now - st.town_at < 0.7 {
                return;
            }
            // The opening picture first, then the table's own: a key (kind 1) or a picture (kind 2).
            let i = st.town_step - 1;
            if i == 0 {
                st.want = Some("town");
                st.town_step += 1;
                st.town_at = now;
                return;
            }
            match ACTS.get(i) {
                Some((key, 1)) => keys.press(*key),
                Some((_, 2)) => st.want = Some("town"),
                _ => {
                    if now - st.last_shot > 1.6 {
                        st.stage = Stage::After;
                        st.after_taken = AFTER_S.len();
                        finish(&mut st, &mut exit);
                    }
                    return;
                }
            }
            st.town_step += 1;
            st.town_at = now - 0.4;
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

fn finish(st: &mut ScriptStills, exit: &mut MessageWriter<AppExit>) {
    st.done = true;
    let mut ok = st.stage == Stage::After && st.after_taken == AFTER_S.len() && st.taken > 0;
    if !ok {
        st.notes.push("the scene did not run to its end".into());
    }
    // The map's pictures only record what it shows.
    let pictures = if st.town { Vec::new() } else { st.pictures.clone() };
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
    town: Res<super::town_map_screen::TownMapScreen>,
) {
    if !st.enabled() || st.done {
        return;
    }
    let Some(label) = st.want else { return };
    // The camera the player sees: the game's own (SceneCamera). The portraits' cameras (order -3, drawn into pictures far away)
    // are active too and were picked by the first version of this check, which read their distance as the camera's boom.
    let all: Vec<_> = cameras.iter().filter(|(cam, _, _)| cam.is_active).map(|(cam, at, main)| serde_json::json!({"order": cam.order, "main": main.is_some(), "at": [at.translation().x, at.translation().y, at.translation().z]})).collect();
    // A full screen (the map) switches the world's camera off: its picture is the screen's, and has no eye to measure.
    let found = cameras.iter().filter(|(cam, _, main)| cam.is_active && main.is_some()).min_by_key(|(cam, _, _)| cam.order);
    if found.is_none() && !st.town {
        return;
    }
    let eye = found.map_or(Vec3::ZERO, |(_, cam_at, _)| cam_at.translation());
    let red = s.displayed + Vec3::Y * 1.15;
    let boom = eye.distance(red);
    let ground = scenery.as_ref().map_or(0., |g| g.ground(p.letsgo_scenery, &s.game.map, s.displayed.x, s.displayed.z));
    let box_up = super::text_box_needed(&p, &s, &session, &field);
    let Some(dir) = st.dir.clone() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let n = st.pictures.len();
    let file = format!("script-{n:02}.png");
    c.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(&file)));
    st.pictures.push(serde_json::json!({
        "label": label, "n": n, "file": file, "t": time.elapsed_secs(),
        "eye": [eye.x, eye.y, eye.z], "player": [s.displayed.x, s.displayed.y, s.displayed.z], "boom": boom,
        "eye_above_player": eye.y - s.displayed.y, "ground": ground, "on_ground": (s.displayed.y - ground).abs() < 0.05,
        "town": {"open": town.open, "name": town.shown.name, "dungeon": town.shown.dungeon, "cursor": [town.shown.cursor.0, town.shown.cursor.1], "here": [town.shown.here.0, town.shown.here.1]},
        "cameras": all, "dialogue": s.game.dialogue.is_some(), "script": field.active(),
        "controls_bar": field.active() && s.game.dialogue.is_none() && !hud.shown.prompts.is_empty(),
        "empty_box": box_up && field.active() && s.game.dialogue.is_none() && session.notice.is_none() && session.error.is_empty() && p.speed_hint.left <= 0.,
    }));
    if label != "after" {
        st.taken += 1;
    } else {
        st.after_taken += 1;
    }
    st.want = None;
    st.last_shot = time.elapsed_secs();
}

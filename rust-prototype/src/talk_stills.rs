//! `--roam-smoke talk <dir>` (0.10.4), hidden and silent: pictures of a person who is talked to, through the game's own
//! path (the A key, the person's own script with its lock, faceplayer and release).
//!
//! The fat man of Pallet Town walks by his own movement. He is put two tiles from RED, who faces his way, until he takes
//! the step onto the tile in front of RED; then RED presses the interact key (the step is half over, so lock waits for it).
//! Eight pictures follow: before the talk, the turn, the line printing (twice), the line waiting for the button (twice)
//! and after the release (twice), each with the clip the person was asked for, how far his front is from RED, and
//! whether his feet moved. It checks what the stills show: the person stands (no step) from the line's opening to the
//! release and faces RED while it waits. Writes `<dir>/talk-stills.json` and the pictures `<dir>/talk-NN.png`.
use super::*;
use firered_native_prototype::Cell;
use super::models::Character;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::path::PathBuf;

/// After the player is put somewhere the camera needs this long (seconds) to be there.
const CAMERA_ARRIVES_S: f32 = 2.5;
/// Longest wait (seconds) for the whole run.
const GIVE_UP_S: f32 = 120.;
/// Seconds of the person's walk after which an attempt that has not led to a talk is made again.
const ATTEMPT_S: f32 = 2.;
const MAP: &str = "pallet";
/// The pictures, in order: the label and when each is taken, as seconds after the line opened, as a share of the page's letters on the
/// box while FireRed's printer prints it (talk.rs, the field's box), as seconds after the printer is done, or after it closed.
const LABELS: [&str; 8] = ["before", "turn", "print-1", "print-2", "wait-1", "wait-2", "release-1", "release-2"];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Start,
    Settle,
    Hunt,
    Pressed,
    Open,
    Closed,
}

#[derive(Resource, Default)]
pub(super) struct TalkStills {
    dir: Option<PathBuf>,
    result: PathBuf,
    frame: u32,
    waited: f32,
    stage: Stage,
    who: u16,
    /// Where RED stands, which way he faces, and where the person is put for his step.
    spot: Option<(Cell, Cell, Cell)>,
    placed_at: f32,
    teleported_at: f32,
    t_press: f32,
    t_open: f32,
    t_close: f32,
    /// The field's box was seen printing this page, and when its printer was done.
    seen_printing: bool,
    t_printed: Option<f32>,
    last_flip: f32,
    /// The picture asked for, and how many are taken.
    want: Option<&'static str>,
    taken: usize,
    pictures: Vec<serde_json::Value>,
    notes: Vec<String>,
    done: bool,
}

impl TalkStills {
    pub fn new(dir: Option<PathBuf>, result: PathBuf) -> Self {
        Self { dir, result, ..default() }
    }
    pub fn enabled(&self) -> bool {
        self.dir.is_some()
    }
}

/// RED's cell, his facing and the cell two tiles beyond (where the person starts his step): the nearest to the person's
/// home with the cell in front of RED and the one beyond it inside the person's range and walkable. The person comes from
/// the north of RED's cell, so his front shows to the camera that looks north.
fn find_spot(map: &firered_native_prototype::Map, home: Cell, range: [u8; 2]) -> Option<(Cell, Cell, Cell)> {
    let d = Cell(0, -1);
    let inside = |c: Cell| (range[0] == 0 || (c.0 - home.0).abs() <= i32::from(range[0])) && (range[1] == 0 || (c.1 - home.1).abs() <= i32::from(range[1]));
    let mut best: Option<(i32, (Cell, Cell, Cell))> = None;
    for y in 0..map.height() as i32 {
        for x in 0..map.width() as i32 {
            let p = Cell(x, y);
            let (a, b) = (p.offset(d), p.offset(d).offset(d));
            if map.walkable(p) && map.walkable(a) && map.walkable(b) && inside(a) && inside(b) {
                let dist = (x - home.0).abs() + (y - home.1).abs();
                if best.as_ref().is_none_or(|(l, _)| dist < *l) {
                    best = Some((dist, (p, d, b)));
                }
            }
        }
    }
    best.map(|(_, s)| s)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut ts: ResMut<TalkStills>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    session: Res<persistence::Session>,
    battle: Res<battle_screen::Screen>,
    mut field: ResMut<field_screen::Field>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    if !ts.enabled() || ts.done {
        return;
    }
    ts.frame += 1;
    for k in [KeyCode::Digit1, KeyCode::Digit5, KeyCode::Escape, KeyCode::Space] {
        keys.release(k);
    }
    if battle.active {
        if battle.battle.fled || battle.battle.winner.is_some() {
            if ts.frame % 6 == 0 {
                keys.press(KeyCode::Escape);
            }
        } else if ts.frame % 10 == 0 {
            keys.press(KeyCode::Digit5);
        }
        return;
    }
    if session.state.party.is_empty() {
        if ts.frame > 10 {
            keys.press(KeyCode::Digit1);
        }
        return;
    }
    let now = time.elapsed_secs();
    ts.waited += time.delta_secs();
    if ts.waited > GIVE_UP_S || ts.frame > 120_000 {
        let note = format!("gave up in stage {:?} after {} pictures", ts.stage, ts.taken);
        ts.notes.push(note);
        finish(&mut ts, &mut exit);
        return;
    }
    match ts.stage {
        Stage::Start => {
            // Anywhere on the map: the map's people are made when the player arrives.
            let m = s.world.map(MAP);
            let first = (0..m.height() as i32).flat_map(|y| (0..m.width() as i32).map(move |x| Cell(x, y))).find(|c| m.walkable(*c));
            if let Some(c) = first {
                s.place(MAP, c, None);
                ts.stage = Stage::Settle;
            }
        }
        Stage::Settle => {
            if field.actors.map != MAP || s.game.map != MAP {
                return;
            }
            let Some(fat) = field.actors.actors.iter().find(|a| a.object.script.contains("FatMan")) else { return };
            let (who, home, range) = (fat.object.local_id, fat.home, fat.object.range);
            match find_spot(s.world.map(MAP), home, range) {
                Some(spot) => {
                    s.place(MAP, spot.0, Some(spot.1));
                    ts.who = who;
                    ts.spot = Some(spot);
                    ts.placed_at = now;
                    ts.teleported_at = f32::NEG_INFINITY;
                    ts.stage = Stage::Hunt;
                }
                None => {
                    ts.notes.push("no cell for the fat man's step".into());
                    finish(&mut ts, &mut exit);
                }
            }
        }
        Stage::Hunt => {
            let Some((red, d, from)) = ts.spot else { return };
            if now - ts.placed_at < CAMERA_ARRIVES_S || field.actors.map != MAP || s.game.busy() || s.game.dialogue.is_some() {
                return;
            }
            let who = ts.who;
            let in_front = red.offset(d);
            let stepping = field.actors.stepping(who);
            let at = field.actors.object(who).map(|a| a.at);
            if stepping && at == Some(in_front) {
                // The step onto the tile in front of RED is under way: talk now, RED faces him.
                s.game.facing = d;
                let npc_at: Vec<Cell> = s.world.map(MAP).npcs.iter().filter(|n| n.local_id == who).map(|n| n.at).collect();
                eprintln!("[talk-stills] press at {now:.2}: player {:?} facing {:?} busy {} locked {}, he is at {:?}, world has him at {:?}", s.game.position, s.game.facing, s.game.busy(), s.game.script_locked, at, npc_at);
                keys.press(KeyCode::Space);
                ts.want = Some(LABELS[0]);
                ts.t_press = now;
                ts.stage = Stage::Pressed;
            } else if !stepping && now - ts.teleported_at > ATTEMPT_S {
                // Put him at the far end of his short walk, still, for his own movement to step from.
                if let Some(a) = field.actors.object(who) {
                    a.at = from;
                    a.walk = Default::default();
                    a.facing = Cell(0, 1);
                }
                ts.teleported_at = now;
            }
        }
        Stage::Pressed => {
            if ts.frame % 30 == 0 {
                eprintln!("[talk-stills] pressed {:.2} s ago: pending {} locked {} vm {} dialogue {}", now - ts.t_press, s.game.pending_script.is_some(), s.game.script_locked, field.active(), s.game.dialogue.is_some());
            }
            if s.game.dialogue.is_some() {
                ts.seen_printing = false;
                ts.t_printed = None;
                ts.t_open = now;
                ts.stage = Stage::Open;
            } else if now - ts.t_press > 1.5 && !s.game.script_locked && field.actors.map == MAP {
                // The press did not start his script (he was not there yet): try again.
                eprintln!("[talk-stills] no script after the press: pending {:?} locked {} dialogue {}", s.game.pending_script.is_some(), s.game.script_locked, s.game.dialogue.is_some());
                ts.want = None;
                ts.taken = 0;
                ts.pictures.clear();
                ts.stage = Stage::Hunt;
            }
        }
        Stage::Open => {
            // The box as the hud's printer last drew it (this runs before the hud in the frame).
            let printing = firered_native_prototype::talk::field_printing();
            let (on_box, letters) = firered_native_prototype::talk::field_progress();
            ts.seen_printing |= printing;
            // Printed: seen printing and no longer, or the whole page on the box at once (INSTANT).
            let whole = letters > 0 && on_box == letters;
            if (ts.seen_printing || whole) && !printing && ts.t_printed.is_none() {
                ts.t_printed = Some(now);
            }
            // The turn a moment after the line opens; the line printing at three tenths and eight tenths of its letters; the line waiting
            // half a second and 1.3 s after the printer is done.
            let due = match ts.taken {
                1 => now - ts.t_open >= 0.05,
                2 => printing && on_box * 10 >= letters * 3,
                3 => printing && on_box * 10 >= letters * 8,
                4 => ts.t_printed.is_some_and(|t| now - t >= 0.5),
                5 => ts.t_printed.is_some_and(|t| now - t >= 1.3),
                _ => false,
            };
            if ts.want.is_none() && due {
                ts.want = Some(LABELS[ts.taken]);
            }
            // A printing picture the printer finished before: the page was never seen printing there (TEXT SPEED INSTANT prints it at once).
            if ts.want.is_none() && (2..=3).contains(&ts.taken) && ts.t_printed.is_some() {
                let note = format!("{}: the page was printed before its picture (TEXT SPEED {})", LABELS[ts.taken], firered_native_prototype::talk::speed_label(firered_native_prototype::talk::speed()));
                ts.notes.push(note);
                finish(&mut ts, &mut exit);
                return;
            }
            // After the last waiting picture the page is turned until the box closes.
            if ts.taken > 5 && now - ts.last_flip > 0.6 {
                ts.last_flip = now;
                keys.press(KeyCode::Space);
            }
            if ts.taken >= 6 && s.game.dialogue.is_none() {
                ts.t_close = now;
                ts.stage = Stage::Closed;
            }
        }
        Stage::Closed => {
            let since = now - ts.t_close;
            let due = [0.15, 1.0];
            if ts.want.is_none() && (6..=7).contains(&ts.taken) && since >= due[ts.taken - 6] {
                ts.want = Some(LABELS[ts.taken]);
            }
            // The last picture is written by the render thread: the run ends a moment after it was asked for.
            if ts.taken >= 8 && since > 1.6 {
                finish(&mut ts, &mut exit);
            }
        }
    }
}

fn finish(ts: &mut TalkStills, exit: &mut MessageWriter<AppExit>) {
    ts.done = true;
    let get = |label: &str| ts.pictures.iter().find(|p| p["label"] == label);
    let clip = |label: &str| get(label).and_then(|p| p["clip"].as_str().map(str::to_string)).unwrap_or_default();
    let feet = |label: &str| get(label).and_then(|p| p["stepping"].as_bool());
    let off = |label: &str| get(label).and_then(|p| p["facing_off_deg"].as_f64());
    let mut notes = ts.notes.clone();
    let mut ok = ts.taken == LABELS.len();
    // What the stills must show: standing, facing RED, while the line waits and after it is read (his talking move may
    // play while it prints); no step from the line's opening to the release.
    for label in ["wait-1", "wait-2"] {
        if feet(label) != Some(false) {
            ok = false;
            notes.push(format!("{label}: his feet were stepping"));
        }
        if off(label).is_none_or(|a| a > 20.) {
            ok = false;
            notes.push(format!("{label}: his front is {:?} degrees from the player", off(label)));
        }
        if clip(label) != "Idle" {
            ok = false;
            notes.push(format!("{label}: the clip is {}, not Idle", clip(label)));
        }
    }
    let json = serde_json::json!({"passed": ok, "taken": ts.taken, "notes": notes, "pictures": ts.pictures});
    if let Some(dir) = &ts.dir {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("talk-stills.json"), serde_json::to_string_pretty(&json).unwrap_or_default());
        let _ = crate::smoke_report::write(&ts.result, serde_json::to_string_pretty(&json).unwrap_or_default());
    }
    exit.write(if ok { AppExit::Success } else { AppExit::error() });
}

/// Takes the picture `drive` asked for this frame, after the models were drawn, and writes what it shows.
pub(super) fn capture(
    mut ts: ResMut<TalkStills>,
    mut c: Commands,
    chars: Query<(&Character, &GlobalTransform)>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    s: Res<Simulation>,
    field: Res<field_screen::Field>,
    time: Res<Time>,
) {
    if !ts.enabled() || ts.done {
        return;
    }
    let Some(label) = ts.want else { return };
    let Some((cam, cam_at)) = cameras.iter().filter(|(cam, _)| cam.is_active).min_by_key(|(cam, _)| cam.order) else { return };
    let who = ts.who;
    let Some((ch, gt)) = chars.iter().find(|(ch, _)| ch.person_clip().is_some_and(|(id, _)| id == who)) else { return };
    let Some((_, clip)) = ch.person_clip() else { return };
    let size = cam.logical_viewport_size().or_else(|| cam.logical_target_size()).unwrap_or(Vec2::ONE);
    let Ok(p) = cam.world_to_viewport(cam_at, gt.translation() + Vec3::Y * 0.6) else { return };
    // Where his front points against where RED is, on the ground.
    let front = gt.rotation() * Vec3::Z;
    let red = s.game.position;
    let to_red = Vec2::new(red.0 as f32 - gt.translation().x, red.1 as f32 - gt.translation().z);
    let off = if to_red.length() > 0.01 { Vec2::new(front.x, front.z).angle_to(to_red).abs().to_degrees() } else { 0. };
    let Some(dir) = ts.dir.clone() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let file = format!("talk-{:02}.png", ts.taken);
    crate::flat_check::shoot(&mut c, dir.join(&file));
    let now = time.elapsed_secs();
    let n = ts.taken;
    ts.pictures.push(serde_json::json!({
        "label": label, "file": file, "n": n, "t": now, "clip": clip,
        "x": p.x, "y": p.y, "window": [size.x, size.y],
        "stepping": field.actors.stepping(who), "facing_off_deg": off,
        "dialogue": s.game.dialogue.is_some(),
        "printing": firered_native_prototype::talk::field_printing(), "box_letters": firered_native_prototype::talk::field_progress(),
        "text_speed": firered_native_prototype::talk::speed_label(firered_native_prototype::talk::speed()),
    }));
    ts.taken += 1;
    ts.want = None;
}

//! `--roam-smoke stills <dir>` (BL-3183), hidden and silent: moving pictures of a model walking in the field.
//!
//! Four short runs of consecutive frames of Route 1, each `STILLS` pictures `STILL_EVERY_S` seconds apart:
//! a wild Pokemon walking in the grass, a person walking three tiles (the game's own walk, as a trainer's walk up),
//! RED walking and RED running. Each starts when the model in question has been moving for a moment, so the
//! pictures show the walk itself. It checks nothing about the game: it passes when the four runs were taken.
//! Writes `<dir>/walk-stills.json` (each picture's file, time, the clip the model was playing and where the model was
//! on the screen, for the cropping) and the pictures `<dir>/<kind>-NN.png`.
use super::*;
use firered_native_prototype::{Cell, roam};
use super::models::{Character, FieldKind};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::path::PathBuf;

pub(super) const STILLS: u32 = 20;
pub(super) const STILL_EVERY_S: f32 = 0.075;
/// After the player is put somewhere the camera needs this long (seconds) to be there.
const CAMERA_ARRIVES_S: f32 = 2.5;
/// Longest wait (seconds) for each run before it is given up.
const GIVE_UP_S: f32 = 45.;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Wild,
    Person,
    RedWalk,
    RedRun,
}
const ORDER: [Kind; 4] = [Kind::Person, Kind::RedWalk, Kind::RedRun, Kind::Wild];
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Wild => "wild",
            Self::Person => "person",
            Self::RedWalk => "red-walk",
            Self::RedRun => "red-run",
        }
    }
    fn field(self) -> FieldKind {
        match self {
            Self::Wild => FieldKind::Wild,
            Self::Person => FieldKind::Npc,
            Self::RedWalk | Self::RedRun => FieldKind::Player,
        }
    }
}

#[derive(Resource, Default)]
pub(super) struct WalkStills {
    dir: Option<PathBuf>,
    /// The run's result file (next to the exe, where tools/run-smoke.ps1 reads it).
    result: PathBuf,
    frame: u32,
    /// Index into ORDER of the run being waited for or taken.
    at: usize,
    /// Seconds the run has been waited for, and the model the pictures follow.
    waited: f32,
    following: Option<Entity>,
    taken: u32,
    last_shot: f32,
    set_up: bool,
    /// Person: the boy is there and has been told to walk.
    prepared: bool,
    /// The boy's steps still to give, and who he is: each is the game's own walk step (Actors::approach with one step),
    /// given again when the one before is over (a script's end clears a walk in progress).
    steps_left: u8,
    walker: u16,
    /// When the player was put beside him: the camera takes a moment to arrive.
    placed_at: f32,
    /// When RED was last seen taking a running step (seconds).
    last_run: f32,
    pictures: Vec<serde_json::Value>,
    got: Vec<&'static str>,
    line: Option<(Cell, Cell)>,
    done: bool,
}

impl WalkStills {
    pub fn new(dir: Option<PathBuf>, result: PathBuf) -> Self {
        Self { dir, result, ..default() }
    }
    pub fn enabled(&self) -> bool {
        self.dir.is_some()
    }
}

/// The longest straight run of free cells on the map (a column or a row), from its first cell to its last.
fn longest_line(map: &firered_native_prototype::Map, grass_free: bool) -> Option<(Cell, Cell)> {
    let (w, h) = (map.width() as i32, map.height() as i32);
    let mut best: Option<(i32, Cell, Cell)> = None;
    let mut consider = |a: Cell, b: Cell, len: i32| {
        if best.as_ref().is_none_or(|(l, _, _)| len > *l) {
            best = Some((len, a, b));
        }
    };
    let free = |c: Cell| map.walkable(c) && (!grass_free || !firered_native_prototype::roam::eligible(map, c));
    for x in 0..w {
        let mut start = None;
        for y in 0..=h {
            if y < h && free(Cell(x, y)) {
                start.get_or_insert(y);
            } else if let Some(s) = start.take() {
                consider(Cell(x, s), Cell(x, y - 1), y - s);
            }
        }
    }
    best.map(|(_, a, b)| (a, b))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut ws: ResMut<WalkStills>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    session: Res<persistence::Session>,
    battle: Res<battle_screen::Screen>,
    mut field: ResMut<field_screen::Field>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    if !ws.enabled() || ws.done {
        return;
    }
    ws.frame += 1;
    for k in [KeyCode::Digit1, KeyCode::Digit5, KeyCode::Escape, KeyCode::ShiftLeft, KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight] {
        keys.release(k);
    }
    if battle.active {
        if battle.battle.fled || battle.battle.winner.is_some() {
            if ws.frame % 6 == 0 {
                keys.press(KeyCode::Escape);
            }
        } else if ws.frame % 10 == 0 {
            keys.press(KeyCode::Digit5);
        }
        return;
    }
    if session.state.party.is_empty() {
        if ws.frame > 10 {
            keys.press(KeyCode::Digit1);
        }
        return;
    }
    if ws.at >= ORDER.len() || ws.frame > 60_000 {
        finish(&mut ws, &mut exit);
        return;
    }
    let kind = ORDER[ws.at];
    ws.waited += time.delta_secs();
    if ws.waited > GIVE_UP_S {
        // This run could not be taken: say so and go on to the next.
        ws.pictures.push(serde_json::json!({"kind": kind.name(), "gave_up": true}));
        next(&mut ws);
        return;
    }
    let map_id = "route1";
    if !ws.set_up {
        ws.set_up = true;
        ws.prepared = false;
        let line = longest_line(s.world.map(map_id), true).or_else(|| longest_line(s.world.map(map_id), false));
        ws.line = line;
        match kind {
            // Standing on the road first: the map's people are made when the player arrives (below).
            Kind::Person => {
                if let Some((a, _)) = line {
                    s.place(map_id, a, None);
                }
            }
            Kind::Wild => {
                // Stand in a patch of grass and wait for something to walk in it.
                let m = s.world.map(map_id);
                let mut found = None;
                for y in 2..m.height() as i32 - 3 {
                    for x in 2..m.width() as i32 - 2 {
                        if found.is_none() && roam::eligible(m, Cell(x, y)) && roam::eligible(m, Cell(x, y + 1)) {
                            found = Some(Cell(x, y));
                        }
                    }
                }
                if let Some(c) = found {
                    s.place(map_id, c, None);
                }
            }
            Kind::RedWalk | Kind::RedRun => {
                if let Some((a, _)) = line {
                    s.place(map_id, a, Some(Cell(0, 1)));
                }
            }
        }
        return;
    }
    if kind == Kind::Person && !ws.prepared {
        // The boy of Route 1 walks three tiles the way the game walks a trainer up (Actors::approach); the player stands
        // beside his line.
        if field.actors.map != map_id || s.game.map != map_id {
            return;
        }
        let map = s.world.map(map_id);
        let mut plan = None;
        for a in &field.actors.actors {
            if a.object.local_id != 2 {
                continue;
            }
            for d in [Cell(0, 1), Cell(0, -1), Cell(1, 0), Cell(-1, 0)] {
                let cells: Vec<Cell> = (1..=3).map(|n| Cell(a.at.0 + d.0 * n, a.at.1 + d.1 * n)).collect();
                let beside = Cell(a.at.0 - d.1 * 2, a.at.1 + d.0 * 2);
                if plan.is_none() && cells.iter().all(|c| map.walkable(*c)) && map.walkable(beside) {
                    plan = Some((a.object.local_id, d, beside));
                }
            }
        }
        match plan {
            Some((id, d, beside)) => {
                s.place(map_id, beside, Some(Cell(-d.1, d.0)));
                if let Some(a) = field.actors.object(id) {
                    a.facing = d;
                }
                ws.prepared = true;
                ws.steps_left = 3;
                ws.walker = id;
                ws.placed_at = time.elapsed_secs();
            }
            None if !field.actors.actors.is_empty() => {
                ws.pictures.push(serde_json::json!({"kind": kind.name(), "gave_up": true, "why": "no free line for the boy"}));
                next(&mut ws);
            }
            None => {}
        }
        return;
    }
    if kind == Kind::Person && ws.steps_left > 0 && time.elapsed_secs() - ws.placed_at > CAMERA_ARRIVES_S && !field.actors.moving(ws.walker) {
        field.actors.approach(ws.walker, 1);
        ws.steps_left -= 1;
        eprintln!("[walk-stills] step given at {:.3} s, {} left", time.elapsed_secs(), ws.steps_left);
    }
    // RED walks (or runs, with the run key held) down the line, and back at its end.
    if matches!(kind, Kind::RedWalk | Kind::RedRun) && !s.game.busy() {
        if let Some((a, b)) = ws.line {
            let here = s.game.position;
            let down = if here == b { false } else if here == a { true } else { s.game.facing == Cell(0, 1) };
            keys.press(if down { KeyCode::ArrowDown } else { KeyCode::ArrowUp });
            if kind == Kind::RedRun {
                keys.press(KeyCode::ShiftLeft);
            }
        }
    }
}

fn next(ws: &mut WalkStills) {
    ws.at += 1;
    ws.waited = 0.;
    ws.following = None;
    ws.taken = 0;
    ws.set_up = false;
}

fn finish(ws: &mut WalkStills, exit: &mut MessageWriter<AppExit>) {
    ws.done = true;
    let ok = ws.got.len() == ORDER.len();
    if let Some(dir) = &ws.dir {
        let json = serde_json::json!({"passed": ok, "got": ws.got, "pictures": ws.pictures});
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("walk-stills.json"), serde_json::to_string_pretty(&json).unwrap_or_default());
        let _ = crate::smoke_report::write(&ws.result, serde_json::to_string_pretty(&json).unwrap_or_default());
    }
    exit.write(if ok { AppExit::Success } else { AppExit::error() });
}

/// Takes the run of pictures: it starts at the first frame the model asked for is seen moving in view, and follows that
/// one model for its `STILLS` pictures whatever clip it plays meanwhile (a model that flickers between Idle and Walk
/// shows it).
pub(super) fn capture(
    mut ws: ResMut<WalkStills>,
    mut c: Commands,
    chars: Query<(Entity, &Character, &GlobalTransform)>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    s: Res<Simulation>,
    time: Res<Time>,
) {
    if !ws.enabled() || ws.done || !ws.set_up || ws.at >= ORDER.len() || (ORDER[ws.at] == Kind::Person && (!ws.prepared || time.elapsed_secs() - ws.placed_at < CAMERA_ARRIVES_S)) {
        return;
    }
    let kind = ORDER[ws.at];
    let now = time.elapsed_secs();
    if s.game.motion.as_ref().is_some_and(|m| m.duration <= 11) {
        ws.last_run = now;
    }
    // A run is taken for one for a moment after its last running step (the run key is only held between two steps).
    let run = now - ws.last_run < 0.35;
    let Some((cam, cam_at)) = cameras.iter().filter(|(cam, _)| cam.is_active).min_by_key(|(cam, _)| cam.order) else {
        if ws.frame % 120 == 0 {
            eprintln!("[walk-stills] {}: no active camera", kind.name());
        }
        return;
    };
    let size = cam.logical_viewport_size().or_else(|| cam.logical_target_size()).unwrap_or(Vec2::ONE);
    let place = |gt: &GlobalTransform| cam.world_to_viewport(cam_at, gt.translation() + Vec3::Y * 0.6).ok();
    let mut found = None;
    if let Some(e) = ws.following {
        // Going on with the model the run started with.
        if let Ok((_, ch, gt)) = chars.get(e) {
            found = place(gt).map(|p| (e, p, ch.field_clip().map_or(0, |(_, m)| m), ch.key.clone()));
        } else {
            // The model is gone (a wild Pokemon went back into the grass): this run starts again with another.
            ws.following = None;
            ws.taken = 0;
            ws.pictures.retain(|p| p["kind"] != kind.name());
            return;
        }
    } else {
        let mut moving_seen = 0;
        for (e, ch, gt) in &chars {
            let Some((fk, motion)) = ch.field_clip() else { continue };
            if fk != kind.field() || motion == 0 {
                continue;
            }
            moving_seen += 1;
            if matches!(kind, Kind::RedWalk) && run || matches!(kind, Kind::RedRun) && !run {
                continue;
            }
            if let Some(p) = place(gt).filter(|p| p.x > 0. && p.y > 0. && p.x < size.x && p.y < size.y) {
                found = Some((e, p, motion, ch.key.clone()));
                break;
            }
        }
        if found.is_none() && moving_seen > 0 && (now * 2.) as u32 != ((now - time.delta_secs()) * 2.) as u32 {
            eprintln!("[walk-stills] {}: {} moving, none to take", kind.name(), moving_seen);
        }
    }
    let Some((entity, p, motion, key)) = found else { return };
    if ws.taken > 0 && now - ws.last_shot < STILL_EVERY_S {
        return;
    }
    ws.following = Some(entity);
    let Some(dir) = ws.dir.clone() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let file = format!("{}-{:02}.png", kind.name(), ws.taken);
    c.spawn(Screenshot::primary_window()).observe(save_to_disk(dir.join(&file)));
    let n = ws.taken;
    ws.pictures.push(serde_json::json!({
        "kind": kind.name(), "file": file, "n": n, "t": now, "model": key, "clip": motion,
        "x": p.x, "y": p.y, "window": [size.x, size.y],
    }));
    ws.taken += 1;
    ws.last_shot = now;
    if ws.taken >= STILLS {
        ws.got.push(kind.name());
        next(&mut ws);
    }
}

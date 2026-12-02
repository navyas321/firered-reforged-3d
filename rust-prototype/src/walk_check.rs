//! `--capture <dir> --walk <walk.json>` (S-10, hidden and silent): the real player walks each leg of a list by the
//! game's own movement rules (the same `route` the story smoke walks, one arrow press at a time, cell by cell, ledges
//! jumped, edges crossed), and the run logs how the player's drawn height moves: the biggest change between two frames
//! off a jump, the frames where it changed by more than 0.3 (the player popping up or down), the steps taken, and where
//! the leg ended. A leg ends at its goal, or fails after a long time without reaching it. The result is
//! `<dir>/walk.json`; the run exits when the last leg is done.
//!
//! walk.json: `[{"name": "route3", "map": "route3", "x": 0, "z": 11, "goal_map": "route4", "goal_x": 12, "goal_z": 19}]`
//! (the goal's cell may be left out: any cell of the goal map).
use super::{Preferences, Simulation};
use bevy::prelude::*;
use firered_native_prototype::Cell;
use firered_native_prototype::route::{At, route};
use std::path::PathBuf;

/// Seconds before the first leg (the models and pictures load), and before each leg on a new map.
const FIRST: f32 = 14.;
const NEW_MAP: f32 = 4.;
/// A leg that has not arrived after this many seconds has failed.
const LIMIT: f32 = 240.;
/// A change of the drawn height between two frames above this is a pop.
const POP: f32 = 0.3;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Leg {
    pub name: String,
    pub map: String,
    pub start: Cell,
    pub goal_map: String,
    pub goal: Option<Cell>,
}

#[derive(Resource, Default)]
pub(super) struct Walk {
    dir: Option<PathBuf>,
    legs: Vec<Leg>,
    index: usize,
    placed: bool,
    since: f32,
    wait: f32,
    first: bool,
    last_y: Option<f32>,
    last_map: String,
    pop_at: Vec<String>,
    worst: f32,
    pops: u32,
    steps: u32,
    frames: u32,
    seconds: f32,
    slowest: f32,
    lines: Vec<serde_json::Value>,
}

pub(super) fn parse(text: &str) -> Result<Vec<Leg>, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let list = v.as_array().ok_or("walk.json is not a list")?;
    list.iter()
        .map(|s| {
            let int = |k: &str| s[k].as_i64().map(|v| v as i32);
            let text = |k: &str| s[k].as_str().map(str::to_string).ok_or(format!("leg without {k}: {s}"));
            Ok(Leg {
                name: text("name")?,
                map: text("map")?,
                start: Cell(int("x").ok_or(format!("leg without x: {s}"))?, int("z").ok_or(format!("leg without z: {s}"))?),
                goal_map: text("goal_map")?,
                goal: int("goal_x").zip(int("goal_z")).map(|(x, z)| Cell(x, z)),
            })
        })
        .collect()
}

impl Walk {
    pub fn from_args(args: &[String]) -> Self {
        let dir = args.iter().position(|a| a == "--capture").and_then(|i| args.get(i + 1)).map(PathBuf::from);
        let file = args.iter().position(|a| a == "--walk").and_then(|i| args.get(i + 1));
        let (Some(dir), Some(file)) = (dir, file) else { return Self::default() };
        let legs = std::fs::read_to_string(file).map_err(|e| e.to_string()).and_then(|t| parse(&t)).unwrap_or_else(|e| {
            eprintln!("walk: {e}");
            Vec::new()
        });
        let _ = std::fs::create_dir_all(&dir);
        Self { dir: Some(dir), legs, first: true, ..default() }
    }
    pub fn active(&self) -> bool {
        self.dir.is_some()
    }
}

/// Walks the legs in turn (PreUpdate, after the controller translation, as the story smoke does).
pub(super) fn drive(
    mut w: ResMut<Walk>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut p: ResMut<Preferences>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    let w = &mut *w;
    let Some(dir) = w.dir.clone() else { return };
    for k in [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight] {
        keys.release(k);
    }
    let Some(leg) = w.legs.get(w.index).cloned() else {
        if w.index == w.legs.len() && w.index != usize::MAX {
            let _ = std::fs::write(dir.join("walk.json"), serde_json::to_string_pretty(&w.lines).unwrap_or_default());
            println!("walk: {} legs in {}", w.legs.len(), dir.display());
            w.index = usize::MAX;
            exit.write(AppExit::Success);
        }
        return;
    };
    w.since += time.delta_secs();
    if !w.placed {
        // Walking cell by cell: the grid movement, the keys of the story smoke.
        p.free_move = false;
        let new_map = s.game.map != leg.map;
        s.place(&leg.map, leg.start, Some(Cell(0, -1)));
        w.wait = if w.first { FIRST } else if new_map { NEW_MAP } else { 1. };
        w.first = false;
        w.placed = true;
        w.since = 0.;
        (w.last_y, w.worst, w.pops, w.steps, w.frames) = (None, 0., 0, 0, 0);
        (w.seconds, w.slowest) = (0., 0.);
        w.pop_at.clear();
        w.last_map = leg.map.clone();
        return;
    }
    if w.since < w.wait {
        return;
    }
    w.frames += 1;
    w.seconds += time.delta_secs();
    w.slowest = w.slowest.max(time.delta_secs());
    let y = s.displayed.y;
    if let Some(last) = w.last_y {
        let jump = s.game.motion.as_ref().is_some_and(|m| m.jump);
        let d = (y - last).abs();
        // Through a door or a cave mouth (a warp: the map changed to one the last is not joined to) the height is another
        // map's own: not a step of the ground. Across an edge that joins two maps it is measured like any other step.
        let warped = s.game.map != w.last_map && !s.world.map(&w.last_map).connections.iter().any(|c| c.map == s.game.map);
        if !jump && !warped {
            w.worst = w.worst.max(d);
            if d > POP {
                w.pops += 1;
                if w.pop_at.len() < 4 {
                    w.pop_at.push(format!("{} {:?} {:.2} -> {:.2}", s.game.map, s.game.position, last, y));
                }
            }
        }
    }
    w.last_y = Some(y);
    w.last_map = s.game.map.clone();
    let at = At { map: s.game.map.clone(), cell: s.game.position, elevation: s.game.elevation };
    let way = route(&s.world, &at, &leg.goal_map, leg.goal);
    let arrived = way.as_ref().is_some_and(|v| v.is_empty());
    let failed = way.is_none() || w.since >= w.wait + LIMIT;
    if arrived || failed {
        w.lines.push(serde_json::json!({
            "name": leg.name, "passed": arrived && w.pops == 0, "arrived": arrived, "ended_on": at.map, "ended_at": [at.cell.0, at.cell.1],
            "steps": w.steps, "frames": w.frames, "average_frame_ms": w.seconds * 1000. / w.frames.max(1) as f32, "slowest_frame_ms": w.slowest * 1000., "biggest_change_between_frames": w.worst, "pops_over_0.3": w.pops, "pops": w.pop_at,
        }));
        w.index += 1;
        w.placed = false;
        return;
    }
    if !s.game.busy() {
        if let Some(d) = way.and_then(|v| v.first().copied()) {
            w.steps += 1;
            keys.press(super::story_smoke::arrow(d, &p));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legs_parse_and_a_goal_cell_is_optional() {
        let legs = parse(r#"[{"name": "a", "map": "route3", "x": 0, "z": 11, "goal_map": "route4", "goal_x": 12, "goal_z": 19},
            {"name": "b", "map": "route4", "x": 1, "z": 2, "goal_map": "cerulean"}]"#).unwrap();
        assert_eq!(legs[0].goal, Some(Cell(12, 19)));
        assert_eq!(legs[1].goal, None);
        assert_eq!(legs[1].start, Cell(1, 2));
        assert!(parse(r#"[{"name": "a"}]"#).is_err());
    }
}

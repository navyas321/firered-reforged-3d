//! `--grass-smoke` (BL-2864): with the window hidden and no sound, pick a starter, stand on a
//! two-tile strip of Route 1 tall grass and walk it back and forth (grid movement, as the original)
//! until the game starts a real wild battle. Writes grass-smoke-result.json next to the exe and exits
//! 1 if no battle starts within the step budget or the encounter reports an error.
//!
//! The negative cases walk 80 steps and pass only if NO battle starts: `--grass-smoke off` (grass,
//! with "Wild Pokemon in tall grass" switched off), `path` (Route 1 cells that are not grass) and
//! `indoor` (inside a house).

use super::{Simulation, battle_screen, music, persistence};
use bevy::prelude::*;
use firered_native_prototype::Cell;
use std::path::PathBuf;

/// Route 1's land rate is 21 (encounter if rand % 2880 < 21 * 16, about 1 in 8.6 per step), and the
/// 60% re-roll on entering grass and the step cooldown thin that out. 120 steps without a battle has
/// a chance of well under 1 in 10,000: a real failure, not bad luck.
const STEP_BUDGET: u32 = 120;
const FRAME_BUDGET: u32 = 20_000;
/// Steps a negative case walks without a battle before it passes.
const QUIET_STEPS: u32 = 80;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Mode {
    #[default]
    Battle,
    Off,
    Path,
    Indoor,
}

impl Mode {
    pub fn parse(arg: Option<&str>) -> Self {
        match arg {
            Some("off") => Self::Off,
            Some("path") => Self::Path,
            Some("indoor") => Self::Indoor,
            _ => Self::Battle,
        }
    }
    fn expects_battle(self) -> bool {
        self == Self::Battle
    }
}

#[derive(Resource, Default)]
pub(super) struct GrassSmoke {
    result: Option<PathBuf>,
    pub mode: Mode,
    frame: u32,
    strip: Option<(Cell, Cell)>,
    last: Option<Cell>,
    steps: u32,
    /// Frames since the wild battle started (the music system may run a frame later).
    since_battle: u32,
}

impl GrassSmoke {
    pub fn new(enabled: bool, mode: Mode, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), mode, ..default() }
    }
    pub fn enabled(&self) -> bool {
        self.result.is_some()
    }
}

/// A vertical pair of walkable cells to walk (map, top, bottom): Route 1 tall grass, Route 1 cells
/// that are not grass, or the first indoor map that has such a pair.
fn strip(s: &Simulation, mode: Mode) -> Option<(String, Cell, Cell)> {
    let maps: Vec<&firered_native_prototype::Map> = match mode {
        Mode::Indoor => s.world.maps.iter().filter(|m| m.indoor).collect(),
        _ => vec![s.world.map("route1")],
    };
    for map in maps {
        let wanted = |c: Cell| map.walkable(c) && (map.encounter_type(c) == 1) == matches!(mode, Mode::Battle | Mode::Off);
        for y in 0..map.height() as i32 - 1 {
            for x in 0..map.width() as i32 {
                let (a, b) = (Cell(x, y), Cell(x, y + 1));
                if wanted(a) && wanted(b) {
                    return Some((map.id.clone(), a, b));
                }
            }
        }
    }
    None
}

/// Plays the keyboard: 1 picks Bulbasaur, then up/down along the strip.
pub(super) fn drive(
    mut smoke: ResMut<GrassSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    session: Res<persistence::Session>,
    battle: Res<battle_screen::Screen>,
) {
    if !smoke.enabled() || battle.active {
        return;
    }
    smoke.frame += 1;
    for k in [KeyCode::Digit1, KeyCode::ArrowUp, KeyCode::ArrowDown] {
        keys.release(k);
    }
    if session.state.party.is_empty() {
        if smoke.frame > 10 {
            keys.press(KeyCode::Digit1);
        }
        return;
    }
    let Some((top, bottom)) = smoke.strip else {
        let Some((map, a, b)) = strip(&s, smoke.mode) else { return };
        smoke.strip = Some((a, b));
        s.game.map = map;
        s.game.position = a;
        s.game.motion = None;
        s.dirty = true;
        return;
    };
    let here = s.game.position;
    if smoke.last.is_some_and(|l| l != here) {
        smoke.steps += 1;
    }
    smoke.last = Some(here);
    if s.game.busy() {
        return;
    }
    keys.press(if here == top { KeyCode::ArrowDown } else { KeyCode::ArrowUp });
    let _ = bottom;
}

/// Passes as soon as a wild battle starts; fails on an encounter error or the budget.
pub(super) fn check(
    mut smoke: ResMut<GrassSmoke>,
    music: Res<music::Music>,
    battle: Res<battle_screen::Screen>,
    session: Res<persistence::Session>,
    s: Res<Simulation>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = smoke.result.clone() else { return };
    let started = battle.active && battle.integrated;
    if started {
        smoke.since_battle += 1;
    }
    let battle_music = music.wanted == Some("battle_wild");
    let error = (!session.error.is_empty()).then(|| session.error.clone());
    let out_of_budget = smoke.steps > STEP_BUDGET || smoke.frame > FRAME_BUDGET || smoke.since_battle > 10;
    let walked_quietly = !smoke.mode.expects_battle() && smoke.steps >= QUIET_STEPS;
    if !((started && battle_music) || started || error.is_some() || out_of_budget || walked_quietly) {
        return;
    }
    if started && smoke.mode.expects_battle() && !battle_music && smoke.since_battle <= 10 {
        return; // the music system may switch a frame later
    }
    let passed = error.is_none()
        && if smoke.mode.expects_battle() { started && battle_music } else { !started && walked_quietly };
    let json = serde_json::json!({
        "passed": passed,
        "mode": format!("{:?}", smoke.mode),
        "wild_battle_started": started,
        "music": music.wanted,
        "steps_in_grass": smoke.steps,
        "frames": smoke.frame,
        "map": s.game.map,
        "strip": smoke.strip.map(|(a, b)| [[a.0, a.1], [b.0, b.1]]),
        "error": error,
    });
    let _ = std::fs::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("grass smoke: {}", if passed { "PASS" } else { "FAIL" });
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}

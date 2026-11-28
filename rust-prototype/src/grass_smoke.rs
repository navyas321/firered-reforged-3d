//! `--grass-smoke` (BL-2864): with the window hidden and no sound, pick a starter, stand on a
//! two-tile strip of Route 1 tall grass and walk it back and forth (grid movement, as the original)
//! until the game starts a real wild battle. Writes grass-smoke-result.json next to the exe and exits
//! 1 if no battle starts within the step budget or the encounter reports an error.

use super::{Simulation, battle_screen, music, persistence};
use bevy::prelude::*;
use firered_native_prototype::Cell;
use std::path::PathBuf;

/// Route 1's land rate is 21 (encounter if rand % 2880 < 21 * 16, about 1 in 8.6 per step), and the
/// 60% re-roll on entering grass and the step cooldown thin that out. 120 steps without a battle has
/// a chance of well under 1 in 10,000: a real failure, not bad luck.
const STEP_BUDGET: u32 = 120;
const FRAME_BUDGET: u32 = 20_000;

#[derive(Resource, Default)]
pub(super) struct GrassSmoke {
    result: Option<PathBuf>,
    frame: u32,
    strip: Option<(Cell, Cell)>,
    last: Option<Cell>,
    steps: u32,
    /// Frames since the wild battle started (the music system may run a frame later).
    since_battle: u32,
}

impl GrassSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    pub fn enabled(&self) -> bool {
        self.result.is_some()
    }
}

/// A vertical pair of walkable tall-grass cells on Route 1 (top, bottom).
fn grass_strip(s: &Simulation) -> Option<(Cell, Cell)> {
    let map = s.world.map("route1");
    for y in 0..map.height() as i32 - 1 {
        for x in 0..map.width() as i32 {
            let (a, b) = (Cell(x, y), Cell(x, y + 1));
            if [a, b].iter().all(|&c| map.encounter_type(c) == 1 && map.walkable(c)) {
                return Some((a, b));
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
        let Some(strip) = grass_strip(&s) else { return };
        smoke.strip = Some(strip);
        s.game.map = "route1".into();
        s.game.position = strip.0;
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
    if !((started && battle_music) || error.is_some() || out_of_budget) {
        return;
    }
    let passed = started && battle_music && error.is_none();
    let json = serde_json::json!({
        "passed": passed,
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

//! `--battle-flow-smoke` (BL-2927 W4; design BATTLE-start-end-and-whiteout.md A5 tests 3, 5, 6), hidden
//! and silent: plays a world battle to each ending in turn (win, catch, a failed catch, run, a failed run,
//! a faint with another healthy Pokemon in the team that is sent in and wins (BL-2861 T4), lose with the
//! whole team fainted) and checks after each that the battle returned to the field by itself, with the lines the
//! director should have shown, and that the player can take a step within a second. The outcome is set
//! up, not left to chance: the foe at 1 HP to win, catch rate 255 to catch, 1 to fail, speeds for the
//! runs, the player at 1 HP to lose. Pictures of the beats go next to the exe
//! (battle-flow-<case>-<moment>.png); the result to battle-flow-smoke-result.json; exit 1 on failure.
use super::{Simulation, battle_director, battle_screen, field_screen, music, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::Cell;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    Win,
    /// A win over two move turns: the second turn's whole log must be played (BL-2944).
    TwoTurns,
    Catch,
    FailCatch,
    Run,
    FailRun,
    /// The lead faints; the caught Pidgey goes in and wins (T4).
    SendIn,
    Lose,
}
const CASES: [Case; 8] = [Case::Win, Case::TwoTurns, Case::Catch, Case::FailCatch, Case::Run, Case::FailRun, Case::SendIn, Case::Lose];

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Stage {
    #[default]
    Starter,
    Begin,
    Fight,
    Back,
    Step,
}

#[derive(Resource, Default)]
pub(super) struct BattleFlowSmoke {
    result: Option<PathBuf>,
    stage: Stage,
    case: usize,
    frames: u32,
    stage_frames: u32,
    /// The failed catch or run has shown its line; now leave by running.
    then_run: bool,
    shots: Vec<String>,
    results: Vec<serde_json::Value>,
    lines: Vec<String>,
    /// The rules' log of the last turn, when the battle ended.
    last_log: Vec<String>,
    music_in_battle: Option<&'static str>,
    start_pos: Option<(String, Cell, [f32; 2])>,
    /// Game seconds since the step was asked for.
    step_secs: f32,
    failures: Vec<String>,
    done: bool,
}

impl BattleFlowSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    fn case(&self) -> Option<Case> {
        CASES.get(self.case).copied()
    }
    fn set(&mut self, stage: Stage) {
        self.stage = stage;
        self.stage_frames = 0;
    }
}

/// Plays the keys and sets each battle up (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<BattleFlowSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    director: Res<battle_director::Director>,
    music: Res<music::Music>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    sm.frames += 1;
    sm.stage_frames += 1;
    for k in [KeyCode::Digit1, KeyCode::Digit5, KeyCode::KeyC, KeyCode::Space] {
        keys.release(k);
    }
    // The step is a held key (a tap only turns the player), released once the step is judged.
    if sm.stage != Stage::Step {
        keys.release(KeyCode::ArrowDown);
    }
    let shot = |c: &mut Commands, sm: &mut BattleFlowSmoke, name: String| {
        if !sm.shots.contains(&name) {
            let file = path.with_file_name(format!("battle-flow-{name}.png"));
            c.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
            sm.shots.push(name);
        }
    };
    let Some(case) = sm.case() else {
        // All cases played: write the result.
        let passed = sm.failures.is_empty() && sm.results.len() == CASES.len();
        let json = serde_json::json!({
            "passed": passed,
            "cases": sm.results,
            "failures": sm.failures,
            "pictures": sm.shots,
            "frames": sm.frames,
            "error": (!session.error.is_empty()).then(|| session.error.clone()),
        });
        let _ = std::fs::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
        println!("battle flow smoke: {}", if passed { "PASS" } else { "FAIL" });
        sm.done = true;
        exit.write(if passed { AppExit::Success } else { AppExit::error() });
        return;
    };
    let tag = format!("{case:?}").to_lowercase();
    if sm.frames > 60_000 {
        let state = format!(
            "{tag}: ran out of time in {:?}; battle active {} winner {:?} hp {}/{} choosing {} lines {:?}",
            sm.stage, battle.active, battle.battle.winner, battle.battle.mons[0].hp, battle.battle.mons[1].hp,
            director.choosing(), director.player.shown
        );
        sm.failures.push(state);
        sm.case = CASES.len();
        return;
    }
    match sm.stage {
        Stage::Starter => {
            if session.state.party.is_empty() {
                if sm.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            // Route 1, a Poke Ball supply for the catches.
            s.place("route1", Cell(10, 6), None);
            let ball = session.data.ids["ITEM_POKE_BALL"];
            let persistence::Session { data, state, .. } = &mut *session;
            let firered_native_prototype::core::State { bag, events, .. } = state;
            let _ = bag.add(data, events, ball, 20);
            sm.set(Stage::Begin);
        }
        Stage::Begin => {
            // Wait for the field to settle (and a previous return to finish).
            if battle.active || !director.player.idle_or_done() || sm.stage_frames < 20 {
                return;
            }
            {
                let persistence::Session { data, state, .. } = &mut *session;
                let _ = state.heal_party(data);
                state.party.truncate(5);
                // Lose: the whole team has fainted but the lead (on 1 HP), so nobody can be sent in.
                if case == Case::Lose {
                    for m in state.party.iter_mut().skip(1) {
                        m.hp = 0;
                    }
                }
            }
            sm.start_pos = Some((s.game.map.clone(), s.game.position, s.free.position));
            sm.then_run = false;
            sm.music_in_battle = None;
            let slot = 0;
            if let Err(e) = field_screen::begin_wild_battle("PIDGEY", 3, slot, &mut field, &mut s, &mut session, &mut battle) {
                sm.failures.push(format!("{tag}: the battle did not start: {e}"));
                sm.case += 1;
                return;
            }
            let b = &mut battle.battle;
            match case {
                Case::Win => b.mons[1].hp = 1,
                // Survives the first turn; the second wins.
                Case::TwoTurns => {
                    b.mons[1].hp = 500;
                    b.mons[1].stats[0] = 500;
                }
                Case::Catch => {
                    b.catch_rate = 255;
                    b.mons[1].hp = 1;
                }
                Case::FailCatch => b.catch_rate = 1,
                Case::Run => b.mons[0].stats[3] = 999,
                Case::FailRun => {
                    b.mons[0].stats[3] = 1;
                    b.mons[1].stats[3] = 255;
                }
                Case::SendIn => {
                    b.mons[0].hp = 1;
                    b.mons[1].stats[1] = 200;
                }
                Case::Lose => {
                    b.mons[0].hp = 1;
                    b.mons[1].hp = 500;
                    b.mons[1].stats[0] = 500;
                }
            }
            sm.set(Stage::Fight);
        }
        Stage::Fight => {
            if music.wanted.is_some() && sm.music_in_battle.is_none() {
                sm.music_in_battle = music.wanted;
            }
            if director.player.white > 0.5 {
                shot(&mut c, sm, format!("{tag}-flash"));
            }
            if director.player.showing_line() && director.player.shown.len() == 1 {
                shot(&mut c, sm, format!("{tag}-opening"));
            }
            if matches!(director.player.ball, Some(battle_director::Ball::Resting(_))) {
                shot(&mut c, sm, format!("{tag}-ball"));
            }
            if !battle.active {
                sm.lines = director.player.shown.clone();
                sm.last_log = battle.battle.log.clone();
                sm.set(Stage::Back);
                return;
            }
            if !director.choosing() {
                return;
            }
            shot(&mut c, sm, format!("{tag}-buttons"));
            // The failed catch or run: once its line is shown, leave by running.
            let seen = |l: &str| director.player.shown.iter().any(|x| x == l);
            if case == Case::TwoTurns && !sm.then_run && director.player.shown.len() > 2 {
                sm.then_run = true;
                battle.battle.mons[1].hp = 1;
            }
            if (case == Case::FailCatch && director.player.shown.iter().any(|l| battle_director::catch_shakes(l).is_some_and(|n| n < 4)))
                || (case == Case::FailRun && seen("Can't escape!"))
            {
                sm.then_run = true;
                battle.battle.mons[0].stats[3] = 999;
            }
            // Sent in: the newcomer wins at once (the foe on 1 HP, its attack back to normal).
            if case == Case::SendIn && !sm.then_run && director.player.shown.iter().skip(2).any(|l| l.starts_with("Go! ")) {
                sm.then_run = true;
                battle.battle.mons[1].hp = 1;
                battle.battle.mons[1].stats[1] = 5;
            }
            if sm.stage_frames % 10 != 0 {
                return;
            }
            keys.press(match (case, sm.then_run) {
                (Case::TwoTurns | Case::SendIn, _) => KeyCode::Digit1,
                (_, true) | (Case::Run | Case::FailRun, _) => KeyCode::Digit5,
                (Case::Catch | Case::FailCatch, _) => KeyCode::KeyC,
                (Case::Win | Case::Lose, _) => KeyCode::Digit1,
            });
        }
        Stage::Back => {
            if director.returning() {
                shot(&mut c, sm, format!("{tag}-return"));
                return;
            }
            // A whiteout's lines are read first (the lose case).
            if s.game.dialogue.is_some() {
                if sm.stage_frames % 8 == 0 {
                    keys.press(KeyCode::Space);
                }
                return;
            }
            sm.start_pos = Some((s.game.map.clone(), s.game.position, s.free.position));
            sm.step_secs = 0.;
            sm.set(Stage::Step);
        }
        Stage::Step => {
            let (map, cell, free) = sm.start_pos.clone().unwrap_or_else(|| (String::new(), Cell(-1, -1), [0., 0.]));
            let moved = s.game.map == map && (s.game.position != cell || (s.free.position[0] - free[0]).hypot(s.free.position[1] - free[1]) > 0.3);
            sm.step_secs += time.delta_secs();
            // Design A5 test 3: a step within a second of being back (a turn to face down first).
            if moved || sm.step_secs > 1.0 {
                // Expected lines per ending (design A3).
                let has = |p: &str| sm.lines.iter().any(|l| l.contains(p));
                let lines_ok = match case {
                    Case::Win => has("fainted. You won!") && has("experience points"),
                    // Every line of the winning turn was played, after the first turn's.
                    Case::TwoTurns => has("fainted. You won!") && !sm.last_log.is_empty() && sm.lines.ends_with(&sm.last_log) && sm.lines.len() > sm.last_log.len() + 2,
                    Case::Catch => has("Gotcha!") && has("was added to your team."),
                    Case::FailCatch => sm.lines.iter().any(|l| battle_director::catch_shakes(l).is_some_and(|n| n < 4)) && has("Got away safely!"),
                    Case::Run => has("Got away safely!"),
                    Case::FailRun => has("Can't escape!") && has("Got away safely!"),
                    // The lead faints, the next goes in, and the battle is won.
                    Case::SendIn => has("BULBASAUR fainted!") && has("Go! PIDGEY!") && has("fainted. You won!"),
                    Case::Lose => has("fainted. Wild Pokémon won!"),
                };
                let opening = sm.lines.first().is_some_and(|l| l == "A wild PIDGEY appeared!");
                let ok = moved && lines_ok && opening;
                if !ok {
                    sm.failures.push(format!("{tag}: moved {moved}, lines ok {lines_ok}, opening {opening}: {:?}", sm.lines));
                }
                sm.results.push(serde_json::json!({
                    "case": tag, "passed": ok, "stepped_within_a_second": moved, "seconds_to_step": sm.step_secs,
                    "lines": sm.lines, "battle_music": sm.music_in_battle, "back_on": [s.game.map, s.game.position.0, s.game.position.1],
                }));
                sm.case += 1;
                sm.set(Stage::Begin);
            } else {
                keys.press(KeyCode::ArrowDown);
            }
        }
    }
}

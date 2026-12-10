//! `--slot-smoke --field-scripts` (the Game Corner), hidden and silent, a Story game with FireRed's scripts on: the player stands in the
//! Celadon Game Corner with a COIN CASE and a few coins and plays a slot machine as a player does, through the game's own script
//! (CeladonCity_GameCorner_EventScript_SlotMachine0: the question, then `playslotmachine`) and the machine's own screen:
//! - the machine opens (the coins are the case's, no bet yet) and a picture is taken;
//! - one coin is bet with the down arrow (S) and the case pays it, R bets up to three, a picture of the bet;
//! - the reels spin and are stopped one by one with A (Space), a picture while they spin;
//! - rounds are played until one wins: the winning lines flash, a picture, and the case holds what it held after the bet plus the payout;
//! - the case is cut to one coin and one coin is bet until the case is empty: the machine says the player is out of COINS, a picture,
//!   and A leaves: the machine is gone and the script has ended.
//!
//! Pictures slots-*.png next to the exe; the result to slot-smoke-result.json; exit 1 on failure.
use super::{Simulation, field_screen, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::core::Play;
use firered_native_prototype::slots::Task;
use std::path::PathBuf;

const FLAG_GOT_COIN_CASE: u16 = 0x243;
const MAP: &str = "celadon_game_corner";
/// The first of the Game Corner's machines, as its bg event (x 0, y 7) runs it.
const SCRIPT: &str = "CeladonCity_GameCorner_EventScript_SlotMachine0";
/// Frames between two presses: the machine reads a press on a frame of its own, and the part is redrawn.
const GAP: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Mode {
    /// Bet three and play on until a round wins.
    #[default]
    Win,
    /// One coin at a time until the case is empty.
    Broke,
}

#[derive(Resource, Default)]
pub(super) struct SlotSmoke {
    result: Option<PathBuf>,
    t: u32,
    /// The frames in which nothing was loading: `frames` counts these only (smoke_clock.rs, D-946).
    clock: super::smoke_clock::Frames,
    frames: u32,
    started: bool,
    opened_at: Option<u32>,
    last_press: u32,
    mode: Mode,
    /// Which of the first rounds' steps has been checked.
    step: u32,
    rounds: u32,
    /// The case after the bet and the machine's payout when a win began.
    win: Option<(u16, u16)>,
    won_checked: bool,
    spin_shot: bool,
    out_shot: bool,
    left: bool,
    lines: Vec<String>,
    checks: Vec<serde_json::Value>,
    shots: Vec<String>,
    done: bool,
}

impl SlotSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        Self { result: enabled.then_some(result), ..default() }
    }
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if !ok {
            eprintln!("[slot-smoke] FAIL {name}: {detail}");
        }
        self.checks.push(serde_json::json!({ "check": name, "passed": ok, "detail": detail }));
    }
}

/// Plays the keys and checks (PreUpdate, after the controller translation).
#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<SlotSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    field: Res<field_screen::Field>,
    mut exit: MessageWriter<AppExit>,
    loading: super::smoke_clock::Loading,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    // The frame bounds count the game's own frames: a frame with files or people still loading is not one (smoke_clock.rs, D-946).
    if !sm.clock.counts(loading.pending(), "scene files and people") {
        return;
    }
    sm.frames = sm.clock.counted;
    sm.t += 1;
    for k in [KeyCode::Space, KeyCode::KeyS, KeyCode::KeyR] {
        keys.release(k);
    }
    if let Some((_, pages, i)) = &s.game.dialogue {
        let line = pages.get(*i).map(|l| l.replace('\n', " ").to_lowercase()).unwrap_or_default();
        if sm.lines.last() != Some(&line) {
            sm.lines.push(line);
        }
    }
    let shot = |sm: &mut SlotSmoke, c: &mut Commands, name: &str| {
        crate::flat_check::shoot_screen(c, path.with_file_name(format!("{name}.png")));
        sm.shots.push(format!("{name}.png"));
    };
    if sm.frames > 20_000 {
        sm.check("finishes in time", false, format!("mode {:?} round {} lines {:?}", sm.mode, sm.rounds, sm.lines));
        finish(sm, &path, &session, &mut exit);
        return;
    }
    if !sm.started {
        if sm.t == 30 {
            session.state.play = Some(Play::Story);
            session.state.events.flag_set(FLAG_GOT_COIN_CASE);
            session.state.coins = 20;
            let at = s.world.map(MAP).spawn;
            s.place(MAP, at, None);
        }
        if sm.t == 90 {
            s.game.pending_script = Some((SCRIPT.into(), "SLOT MACHINE".into()));
            sm.started = true;
            sm.t = 0;
        }
        return;
    }
    let Some(game) = field.slots.as_ref() else {
        // The question is answered with A (YES is first); the machine opens a moment after.
        if sm.opened_at.is_none() {
            if field.active() && sm.t % 20 == 0 {
                keys.press(KeyCode::Space);
            }
            if sm.t > 1500 {
                sm.check("the machine opens", false, format!("{:?}", sm.lines));
                finish(sm, &path, &session, &mut exit);
            }
            return;
        }
        // The machine is gone: the script ends.
        if !sm.left {
            sm.left = true;
            sm.check("A leaves the machine, which is gone", true, String::new());
            sm.t = 0;
        }
        if !field.active() || sm.t > 600 {
            sm.check("the script ends with the machine", !field.active(), format!("{:?}", sm.lines));
            sm.check("the whole play saw a win and an empty case", sm.won_checked && sm.out_shot, format!("win {} empty {}", sm.won_checked, sm.out_shot));
            finish(sm, &path, &session, &mut exit);
        }
        return;
    };
    let opened = *sm.opened_at.get_or_insert_with(|| sm.t);
    let spinning = game.machine.reel_spinning.iter().any(|r| *r);
    let idle = game.task == Task::Loop && game.machine.bet == 0 && !spinning;
    let settled = sm.frames >= sm.last_press + GAP && sm.t >= opened + 30;
    let press = |sm: &mut SlotSmoke, keys: &mut ButtonInput<KeyCode>, key: KeyCode| {
        keys.press(key);
        sm.last_press = sm.frames;
    };
    // The opening: the case's coins and no bet; one coin with S, up to three with R.
    if sm.step == 0 && settled {
        let coins = session.state.coins;
        sm.check("the machine opens with the case's coins and no bet", coins == 20 && game.machine.bet == 0 && game.task == Task::Loop, format!("coins {coins} bet {}", game.machine.bet));
        shot(sm, &mut c, "slots-1-start");
        press(sm, &mut keys, KeyCode::KeyS);
        sm.step = 1;
        return;
    }
    if sm.step == 1 && settled {
        let coins = session.state.coins;
        sm.check("S bets one coin and the case pays it", game.machine.bet == 1 && coins == 19, format!("bet {} coins {coins}", game.machine.bet));
        press(sm, &mut keys, KeyCode::KeyR);
        sm.step = 2;
        return;
    }
    if sm.step == 2 && settled {
        let coins = session.state.coins;
        sm.check("R bets up to three and the case pays the two more", game.machine.bet == 3 && coins == 17, format!("bet {} coins {coins}", game.machine.bet));
        shot(sm, &mut c, "slots-2-bet");
        sm.step = 3;
        sm.last_press = sm.frames + 30;
        return;
    }
    if sm.step < 3 {
        return;
    }
    if sm.step == 3 {
        // Three coins start the reels by themselves; a picture while they turn.
        if spinning && !sm.spin_shot && game.pressed == [false; 3] {
            sm.check("the reels spin once the bet is three", true, String::new());
            shot(sm, &mut c, "slots-3-spin");
            sm.spin_shot = true;
            sm.last_press = sm.frames + 30;
        }
        if sm.spin_shot {
            sm.step = 4;
        }
    }
    // A win: the lines flash, the case is the case after the bet plus the payout.
    if game.task == Task::WinPayout && sm.win.is_none() {
        sm.win = Some((session.state.coins, game.machine.payout));
    }
    if let (Some((before, payout)), Task::WinPayout, true) = (sm.win, game.task, game.flashing) {
        if !sm.won_checked && sm.t % 5 == 0 {
            sm.won_checked = true;
            sm.check("a win flashes its lines and has a payout", payout > 0, format!("payout {payout} case {before}"));
            shot(sm, &mut c, "slots-4-win");
        }
    }
    if let Some((before, payout)) = sm.win {
        if game.task == Task::Loop && sm.won_checked {
            let coins = session.state.coins;
            sm.check("the payout is paid to the case in full", coins == before + payout, format!("case {coins}, was {before}, payout {payout}"));
            sm.win = None;
            sm.mode = Mode::Broke;
        }
    }
    // Out of coins: the machine says so, and A leaves.
    if game.out_of_coins {
        if !sm.out_shot && sm.t % 5 == 0 {
            sm.out_shot = true;
            sm.check("with the case empty the machine says the player is out of COINS", session.state.coins == 0 && sm.mode == Mode::Broke, format!("coins {}", session.state.coins));
            shot(sm, &mut c, "slots-5-out-of-coins");
            sm.last_press = sm.frames + 30;
        }
        if sm.out_shot && sm.frames >= sm.last_press + GAP && sm.t % GAP == 0 {
            press(sm, &mut keys, KeyCode::Space);
        }
        return;
    }
    if sm.frames < sm.last_press + GAP {
        return;
    }
    // One press at a time: start a round when the machine is idle, otherwise A (starts a bet of one or two, stops the next reel).
    if idle {
        match sm.mode {
            Mode::Win => {
                if session.state.coins < 3 {
                    session.state.coins = 40;
                }
                sm.rounds += 1;
                press(sm, &mut keys, KeyCode::KeyR);
            }
            Mode::Broke => {
                // Cut to one coin only while more are held: at none the machine's own betting phase says the player is out of COINS
                // (refilling it here would hide that ending, as FireRed's MainTask_SlotsGameLoop checks GetCoins() == 0 first).
                if session.state.coins > 1 {
                    session.state.coins = 1;
                }
                sm.rounds += 1;
                press(sm, &mut keys, KeyCode::KeyS);
            }
        }
    } else if game.task == Task::Loop {
        press(sm, &mut keys, KeyCode::Space);
    }
}

fn finish(sm: &mut SlotSmoke, path: &std::path::Path, session: &persistence::Session, exit: &mut MessageWriter<AppExit>) {
    let passed = sm.checks.iter().all(|c| c["passed"] == true) && sm.checks.len() >= 9;
    let json = serde_json::json!({
        "passed": passed,
        "checks": sm.checks,
        "pictures": sm.shots,
        "rounds": sm.rounds,
        "frames": sm.frames,
        "error": (!session.error.is_empty()).then(|| session.error.clone()),
    });
    let _ = crate::smoke_report::write(path, serde_json::to_string_pretty(&json).unwrap_or_default());
    println!("slot smoke: {}", if passed { "PASS" } else { "FAIL" });
    sm.done = true;
    exit.write(if passed { AppExit::Success } else { AppExit::error() });
}

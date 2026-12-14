//! every-trainer-battle-ends (0.18.2), a slow headless census: every trainer team of the made data (gym leaders, the Elite Four and the
//! Champion with both teams, the rival for each starter, GIOVANNI's three, every rematch team, the double teams) and every battle of the
//! Trainer Tower's four modes is fought once under the ORIGINAL preset and once under MODERN (the SMART AI on), by a fixed strong party
//! that uses the first move it may use each turn. A battle must end, a win or a loss, in under `TURN_CAP` turns, with no engine error and no
//! panic. A failure is printed as the trainer, the preset, the turn and the error. No window, no frames: the field's own `start_*_battle`
//! and `bring_next_foe` and the battle engine, as the game calls them. The list of known failures is empty.
//!
//! A one-off run on the 1.0.0 candidate (D-1087), handed in as a PC job at the cut (pcjobs/stable-bar-census.ps1): never a CI step, never a release check.
//!
//! Run: `cargo test --release --locked --bin firered-native-prototype -- --ignored slow_every_trainer_battle_ends`
use super::*;
use firered_native_prototype::battle::{Battle, DoubleAction, Mon};
use firered_native_prototype::core::{Pokemon, Rules};
use firered_native_prototype::Game;

/// A battle that has not ended by this turn is a failure (a stall).
const TURN_CAP: u32 = 300;
/// The known failures (trainer, preset): empty at merge; a team that fails is a bug to fix, or a board row.
const KNOWN: &[(&str, &str)] = &[];

fn rules_word(r: Rules) -> &'static str {
    if r.smart_trainers() { "MODERN" } else { "ORIGINAL" }
}

/// Six level-100 Pokemon of the team's kinds, each knowing BODY SLAM first, then EARTHQUAKE, ICE BEAM and SHADOW BALL.
fn strong_party(session: &mut Session) -> Vec<Pokemon> {
    let ids = session.data.ids.clone();
    let moves: Vec<u16> = ["MOVE_BODY_SLAM", "MOVE_EARTHQUAKE", "MOVE_ICE_BEAM", "MOVE_SHADOW_BALL"].iter().map(|m| ids[*m]).collect();
    ["SNORLAX", "MEWTWO", "DRAGONITE", "GYARADOS", "ALAKAZAM", "MACHAMP"]
        .iter()
        .map(|kind| {
            let id = ids[&format!("SPECIES_{kind}")];
            let mut p = Pokemon::create(&session.data, &mut session.state.rng, id, 100, 31, Some(0), firered_native_prototype::core::OtId::Player, session.state.trainer_id).unwrap();
            p.moves = [moves[0], moves[1], moves[2], moves[3]];
            p.pp = [24, 10, 10, 15];
            p
        })
        .collect()
}

/// Whether `play` answered a refusal of the chosen move (disabled, taunted, sealed, no PP...), which the player answers by choosing another.
fn refusal(e: &str) -> bool {
    e.contains("disabled!") || e.contains("can't use") || e.contains("allows only") || e.contains("no PP")
}

/// One single battle's turns, from `start_*_battle` having made it, to its end. Err(turn, error) for a stall or an engine error.
fn play_single(field: &mut Field, screen: &mut super::super::battle_screen::Screen, session: &mut Session) -> Result<u32, (u32, String)> {
    let mine: Vec<Mon> = session.state.party.iter().filter_map(|p| Mon::from_pokemon(&screen.data, &session.data, p).ok()).collect();
    let mut next_mine = 1;
    for turn in 1..=TURN_CAP {
        let data = screen.data.clone();
        let slots = screen.battle.mons[0].moves.len();
        let mut played = false;
        let mut last = String::new();
        for slot in 0..slots {
            match screen.battle.play(&data, slot) {
                Ok(()) => {
                    played = true;
                    break;
                }
                Err(e) if refusal(&e) => last = e,
                Err(e) => return Err((turn, e)),
            }
        }
        if !played {
            return Err((turn, format!("no move could be chosen: {last}")));
        }
        sync_trainer_bench(field, &mut screen.battle, session);
        // The foe's Pokemon fell: the next one comes in, or the battle is won.
        if screen.battle.mons[1].hp == 0 {
            if field.trainer_bench.is_empty() {
                return Ok(turn);
            }
            bring_next_foe(field, screen, session);
            if !screen.error.is_empty() {
                return Err((turn, std::mem::take(&mut screen.error)));
            }
        }
        // The player's fell: the next of the party, or the battle is lost.
        if screen.battle.mons[0].hp == 0 {
            let Some(mon) = mine.get(next_mine).cloned() else { return Ok(turn) };
            next_mine += 1;
            screen.battle.winner = None;
            screen.battle.send_in_saying(&data, 0, mon, "Go!".into(), "STRINGID_SWITCHINMON").map_err(|e| (turn, e))?;
            screen.battle.after_replacement(&data).map_err(|e| (turn, e))?;
        }
    }
    Err((TURN_CAP, "the battle did not end".into()))
}

/// A double battle's turns: the player's two use their first usable move on the first foe standing; the replacements come from each side's
/// reserve as the field's do.
fn play_double(field: &mut Field, screen: &mut super::super::battle_screen::Screen, session: &mut Session) -> Result<u32, (u32, String)> {
    screen.battle.exp_stops = false;
    let data = screen.data.clone();
    for turn in 1..=TURN_CAP {
        if screen.battle.winner.is_some() {
            return Ok(turn);
        }
        let foes = screen.battle.foe_double_choices(&data).map_err(|e| (turn, e))?;
        let target = [1usize, 3].into_iter().find(|&b| screen.battle.mons[b].hp != 0 && !screen.battle.absent[b]).unwrap_or(1);
        let mut mine = [DoubleAction::Nothing, DoubleAction::Nothing];
        for (k, b) in [0usize, 2].into_iter().enumerate() {
            if screen.battle.absent[b] || screen.battle.mons[b].hp == 0 {
                continue;
            }
            let slot = (0..screen.battle.mons[b].moves.len()).find(|&s| screen.battle.mons[b].pp.get(s).copied().unwrap_or(0) > 0 && screen.battle.move_refusal(b, s).is_none()).unwrap_or(0);
            mine[k] = DoubleAction::Move { slot, target: Some(target) };
        }
        let [left, right] = foes;
        let mut out = screen.battle.play_double(&data, [mine[0].clone(), left, mine[1].clone(), right]);
        for _ in 0..16 {
            let Err(e) = &out else { break };
            if !screen.battle.double_turn_waiting() {
                return Err((turn, e.clone()));
            }
            let owed: Vec<usize> = screen.battle.battlers().filter(|&b| screen.battle.replacement_owed[b]).collect();
            if owed.is_empty() {
                return Err((turn, e.clone()));
            }
            for b in owed {
                if b % 2 == 1 {
                    bring_double_foe(field, screen, session, b);
                    if !screen.error.is_empty() {
                        return Err((turn, std::mem::take(&mut screen.error)));
                    }
                } else {
                    let Some(&slot) = screen.battle.reserve(0).first() else { return Err((turn, "a player place is owed with nobody in reserve".into())) };
                    screen.battle.replace_double(&data, b, slot, "Go!".into()).map_err(|e| (turn, e))?;
                }
            }
            out = screen.battle.resume_double(&data);
        }
        if let Err(e) = out {
            return Err((turn, e));
        }
    }
    Err((TURN_CAP, "the battle did not end".into()))
}

fn session_with(rules: Rules, world: &firered_native_prototype::World) -> Session {
    let mut game = Game::new(world, "pewter");
    let mut session = Session::open(Default::default(), false, &mut game, world);
    session.state.rules = Some(rules);
    session
}

/// One trainer's battle (single or double, as the data says), the party made afresh. Err((turn, error)).
fn fight(session: &mut Session, trainer: u16) -> Result<u32, (u32, String)> {
    session.state.duel_team = None;
    session.state.party = strong_party(session);
    // A Master Trainer's duel is fought with the player's own Pokemon of the master's kind: the last place holds one.
    if let Some(kind) = firered_native_prototype::master_trainers::kind_of_trainer(trainer) {
        let mut mon = session.state.party[0].clone();
        mon.species = kind;
        session.state.party[5] = mon;
    }
    let (mut field, mut screen) = (Field::new(0), super::super::battle_screen::Screen::new(false));
    let double = session.data.trainer(trainer).is_some_and(|t| t.double);
    if double {
        start_double_battle(&mut field, &mut screen, session, trainer).map_err(|e| (0, e))?;
        play_double(&mut field, &mut screen, session)
    } else {
        start_trainer_battle(&mut field, &mut screen, session, trainer).map_err(|e| (0, e))?;
        play_single(&mut field, &mut screen, session)
    }
}

fn caught(f: impl FnOnce() -> Result<u32, (u32, String)>) -> Result<u32, (u32, String)> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(p) => Err((0, format!("panic: {}", p.downcast_ref::<String>().map(String::as_str).or_else(|| p.downcast_ref::<&str>().copied()).unwrap_or("?")))),
    }
}

#[test]
#[ignore = "slow: stable-bar one-off (D-1087)"]
fn slow_every_trainer_battle_ends() {
    let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
    let mut failures: Vec<String> = Vec::new();
    let (mut fought, mut turns) = (0u32, 0u64);
    for rules in [Rules::firered(), Rules::modern()] {
        let word = rules_word(rules);
        let mut session = session_with(rules, &world);
        let mut ids: Vec<u16> = session.data.trainers.keys().filter_map(|k| k.parse().ok()).filter(|&n| n != TOWER_TRAINER).collect();
        ids.sort_unstable();
        for id in ids {
            let Some(t) = session.data.trainer(id) else { continue };
            if t.party.is_empty() {
                continue;
            }
            let key = t.key.clone();
            fought += 1;
            match caught(|| fight(&mut session, id)) {
                Ok(n) => turns += u64::from(n),
                Err((turn, e)) => failures.push(format!("{key} ({id}) {word}: turn {turn}: {e}")),
            }
        }
        // The Trainer Tower: each mode's eight floors, every trainer of a floor that fights alone, the double floors once.
        let data = firered_native_prototype::core::Data::source();
        for mode in 0..4u16 {
            session.state.party = strong_party(&mut session);
            let env = firered_native_prototype::trainer_tower::Env { data: &data, sets: firered_native_prototype::trainer_tower::sets(), ec: firered_native_prototype::trainer_tower::easy_chat() };
            use firered_native_prototype::trainer_tower::{Call, call, func};
            if let Err(e) = call(&env, &mut session.state, Call { func: func::START_CHALLENGE, arg5: mode, ..Call::default() }) {
                failures.push(format!("Trainer Tower mode {mode} {word}: {e}"));
                continue;
            }
            for floor in 1..=8u16 {
                let kind = call(&env, &mut session.state, Call { func: func::GET_CHALLENGE_TYPE, layout_offset: floor, ..Call::default() }).ok().and_then(|o| o.result).unwrap_or(0);
                let _ = call(&env, &mut session.state, Call { func: func::INIT_FLOOR, layout_offset: floor, ..Call::default() });
                let trainers = if kind == 2 { 3 } else { 1 };
                for t in 0..trainers {
                    let name = format!("Trainer Tower mode {mode} floor {floor} trainer {t} {word}");
                    let encounter = match call(&env, &mut session.state, Call { func: func::DO_BATTLE, layout_offset: floor, temp1: t, ..Call::default() }) {
                        Ok(out) => match out.battle {
                            Some(b) => b,
                            None => {
                                failures.push(format!("{name}: no battle"));
                                continue;
                            }
                        },
                        Err(e) => {
                            failures.push(format!("{name}: {e}"));
                            continue;
                        }
                    };
                    fought += 1;
                    let result = caught(|| {
                        session.state.duel_team = None;
                        session.state.party = strong_party(&mut session);
                        let (mut field, mut screen) = (Field::new(0), super::super::battle_screen::Screen::new(false));
                        start_tower_battle(&mut field, &mut screen, &mut session, &encounter).map_err(|e| (0, e))?;
                        if encounter.double { play_double(&mut field, &mut screen, &mut session) } else { play_single(&mut field, &mut screen, &mut session) }
                    });
                    match result {
                        Ok(n) => turns += u64::from(n),
                        Err((turn, e)) => failures.push(format!("{name}: turn {turn}: {e}")),
                    }
                }
                let _ = call(&env, &mut session.state, Call { func: func::CLEARED_FLOOR, layout_offset: floor, ..Call::default() });
            }
        }
    }
    failures.retain(|f| !KNOWN.iter().any(|(who, preset)| f.contains(who) && f.contains(preset)));
    println!("{fought} battles, {turns} turns, {} failures", failures.len());
    assert!(failures.is_empty(), "{} of {fought} battles did not end cleanly:\n{}", failures.len(), failures.join("\n"));
}

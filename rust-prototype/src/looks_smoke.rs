//! `--battle-looks-smoke` (0.11.0 "a look for every move", ML-1, step L1), hidden and silent: plays EVERY move the game ships
//! in a hidden battle and fails if a move has no row, a look runs longer than six seconds, a look draws nothing, a look leaves
//! a part on the stage, a Pokemon is not exactly on its spot after it, or anything panics. It prints how many moves each recipe
//! got. First one real turn goes through the engine (a key press, the engine's own events, the director, the stage) and must
//! show a look; then each move's event (the engine's `AttackAnimation`, with the move's id, its side and class) goes through
//! the director's own `turn_beats` to the stage, alternating the side that uses it. The game's time runs fast (nothing in a look
//! reads the clock but the director's).
//!
//! `--battle-looks-pictures MOVE_A,MOVE_B` instead takes six stills of each move's look (400 px a tile once strung) at set
//! moments of it, with the game's time slowed: `--battle-looks-foe ONIX` (the foe's kind, default CATERPIE) and
//! `--battle-looks-user 0|1` (which side uses the move). Pictures: looks-<move>-<n>.png next to the exe.
use super::{Simulation, battle_director, battle_screen, battle_stage, field_screen, models, move_look, persistence};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use firered_native_prototype::move_looks;
use firered_native_prototype::show::{AttackClass, ShowEvent};
use firered_native_prototype::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The moments of a look (parts of its length) the six stills are taken at: the start, the way out, the hit, just after it,
/// the way back and the end.
const STILLS: [f32; 6] = [0.08, 0.26, 0.0, 0.64, 0.82, 0.97];
/// A look not over after this many frames of the game stands stuck.
const STUCK_FRAMES: u32 = 4000;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Phase {
    #[default]
    Starter,
    Begin,
    Opening,
    Real,
    Moves,
}

#[derive(Resource, Default)]
pub(super) struct LooksSmoke {
    result: Option<PathBuf>,
    phase: Phase,
    frames: u32,
    phase_frames: u32,
    /// The moves to play: (id, class, on itself), and the one being played.
    moves: Vec<(String, AttackClass, bool)>,
    at: usize,
    injected: bool,
    move_frames: u32,
    seen_look: bool,
    parts_max: usize,
    max_t: f32,
    settle: u32,
    stills: usize,
    pictures: bool,
    foe: String,
    user: Option<usize>,
    real_look: Option<String>,
    failures: Vec<String>,
    /// How many moves each recipe got, and how many of them had a look drawn (all of them, or a failure is written).
    recipes: BTreeMap<String, u32>,
    drawn: u32,
    /// The sounds the move being played asked for, and the total over the moves (ML-6: a look that asks for none fails).
    cues: usize,
    cues_total: u32,
    models_checked: u32,
    shots: Vec<String>,
    done: bool,
}

impl LooksSmoke {
    pub fn new(enabled: bool, result: PathBuf) -> Self {
        let args: Vec<String> = std::env::args().collect();
        let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
        let named = after("--battle-looks-pictures");
        let table = firered_native_prototype::battle::modern_table();
        let class_of = |id: &str| match table["moves"].get(id).or_else(|| table["added_moves"].get(id)).and_then(|m| m["category"].as_str()) {
            Some("Physical") => AttackClass::Physical,
            Some("Special") => AttackClass::Special,
            _ => AttackClass::Status,
        };
        let looks = move_looks::looks();
        let ids: Vec<String> = match &named {
            Some(list) => list.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect(),
            None => {
                let mut v: Vec<String> = looks_ids();
                v.sort();
                v
            }
        };
        let moves = ids
            .into_iter()
            .map(|id| {
                // On itself: the row's end is the user's own (an aura, the user's own stat arrows).
                let at_self = looks.row(&id).and_then(|r| move_looks::anchor(&r.end)).is_some_and(|a| a.user);
                let class = class_of(&id);
                (id, class, at_self)
            })
            .collect();
        Self {
            result: enabled.then_some(result),
            moves,
            pictures: named.is_some(),
            foe: after("--battle-looks-foe").unwrap_or_else(|| "CATERPIE".into()).to_uppercase(),
            user: after("--battle-looks-user").and_then(|s| s.parse().ok()),
            ..default()
        }
    }
}

/// Every move the game ships (FireRed's and the added ones): the ids the rows must cover.
fn looks_ids() -> Vec<String> {
    let table = firered_native_prototype::battle::modern_table();
    let mut v: Vec<String> = table["moves"].as_object().into_iter().flatten().map(|(k, _)| k.clone()).collect();
    v.extend(table["added_moves"].as_object().into_iter().flatten().map(|(k, _)| k.clone()));
    v
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut c: Commands,
    mut sm: ResMut<LooksSmoke>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut s: ResMut<Simulation>,
    mut session: ResMut<persistence::Session>,
    mut field: ResMut<field_screen::Field>,
    mut battle: ResMut<battle_screen::Screen>,
    mut director: ResMut<battle_director::Director>,
    mut time: ResMut<Time<Virtual>>,
    parts: Query<(), With<move_look::LookPart>>,
    characters: Query<(&models::Character, &Transform)>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = sm.result.clone() else { return };
    let sm = &mut *sm;
    if sm.done {
        return;
    }
    sm.frames += 1;
    sm.phase_frames += 1;
    keys.release(KeyCode::Digit1);
    keys.release(KeyCode::Space);
    let finish = |sm: &mut LooksSmoke, session: &persistence::Session, exit: &mut MessageWriter<AppExit>| {
        let mut failures = sm.failures.clone();
        if !session.error.is_empty() {
            failures.push(format!("the game said: {}", session.error));
        }
        if !sm.pictures && sm.real_look.is_none() {
            failures.push("the real turn (the key, the engine, the director) showed no look".into());
        }
        if !sm.pictures && sm.at < sm.moves.len() {
            failures.push(format!("stopped after {} of {} moves", sm.at, sm.moves.len()));
        }
        let passed = failures.is_empty();
        let json = serde_json::json!({
            "passed": passed,
            "moves_played": sm.at,
            "moves": sm.moves.len(),
            "recipes": sm.recipes,
            "looks_drawn": sm.drawn,
            "sound_cues_asked": sm.cues_total,
            "real_turn_look": sm.real_look,
            "models_checked_on_their_spots": sm.models_checked,
            "pictures": sm.shots,
            "failures": failures,
            "frames": sm.frames,
        });
        let _ = crate::smoke_report::write(&path, serde_json::to_string_pretty(&json).unwrap_or_default());
        println!("battle looks smoke: {} ({} moves, recipes {:?})", if passed { "PASS" } else { "FAIL" }, sm.at, sm.recipes);
        sm.done = true;
        exit.write(if passed { AppExit::Success } else { AppExit::error() });
    };
    if sm.frames > 400_000 || (sm.phase != Phase::Moves && sm.phase_frames > 6000) {
        sm.failures.push(format!(
            "ran out of time in {:?} at move {}: battle active {} choosing {} waiting for a button {} lines {:?}",
            sm.phase, sm.at, battle.active, director.player.choosing(), director.waiting_for_button(), director.player.shown
        ));
        finish(sm, &session, &mut exit);
        return;
    }
    // A page FireRed's text waits on is passed by a press, one every eight frames.
    if director.waiting_for_button() && sm.frames % 8 == 0 {
        keys.press(KeyCode::Space);
    }
    if sm.frames % 600 == 0 {
        println!("battle looks smoke: frame {} phase {:?} move {}/{}", sm.frames, sm.phase, sm.at, sm.moves.len());
    }
    match sm.phase {
        Phase::Starter => {
            if session.state.party.is_empty() {
                if sm.frames > 10 {
                    keys.press(KeyCode::Digit1);
                }
                return;
            }
            {
                session.state.rules = Some(firered_native_prototype::core::Rules::firered());
                session.follow_rules();
                let persistence::Session { data, state, .. } = &mut *session;
                if let Some(m) = state.party.first_mut() {
                    m.set_moves(data, data.initial_moves(m.species, m.level));
                }
            }
            s.place("route1", Cell(10, 6), None);
            sm.phase = Phase::Begin;
            sm.phase_frames = 0;
        }
        Phase::Begin => {
            if battle.active || !director.player.idle_or_done() || sm.phase_frames < 20 {
                return;
            }
            let foe = sm.foe.clone();
            if let Err(e) = field_screen::begin_wild_battle(&foe, 3, 0, &mut field, &mut s, &mut session, &mut battle) {
                sm.failures.push(format!("the battle did not start: {e}"));
                finish(sm, &session, &mut exit);
                return;
            }
            // A foe that lasts and does not hurt: the run is about the looks.
            let b = &mut battle.battle;
            b.mons[1].hp = 500;
            b.mons[1].stats[0] = 500;
            b.mons[1].stats[1] = 1;
            b.mons[1].stats[3] = 1;
            sm.phase = Phase::Opening;
            sm.phase_frames = 0;
        }
        Phase::Opening => {
            // The opening plays at the game's own time; then the buttons.
            if director.player.choosing() && battle.active {
                keys.press(KeyCode::Digit1);
                sm.phase = Phase::Real;
                sm.phase_frames = 0;
            }
        }
        Phase::Real => {
            // The real turn: the key's move through the engine and the director; the look it shows is recorded.
            if let Some(l) = &director.player.look {
                sm.real_look.get_or_insert_with(|| l.move_id.clone());
            }
            if sm.phase_frames > 6000 {
                sm.failures.push("the real turn never came back to the buttons".into());
                finish(sm, &session, &mut exit);
            } else if sm.phase_frames > 5 && director.player.choosing() {
                // The moves run fast (a look is read from the director's own clock, not the real one); the pictures, slow.
                time.set_relative_speed(if sm.pictures { 0.15 } else { 6. });
                sm.phase = Phase::Moves;
                sm.phase_frames = 0;
            }
        }
        Phase::Moves => {
            if sm.at >= sm.moves.len() {
                finish(sm, &session, &mut exit);
                return;
            }
            let (id, class, at_self) = sm.moves[sm.at].clone();
            let side = sm.user.unwrap_or(sm.at % 2);
            if !sm.injected {
                if !director.player.choosing() {
                    return;
                }
                let Some(row) = move_looks::looks().row(&id) else {
                    sm.failures.push(format!("{id}: no row"));
                    sm.at += 1;
                    return;
                };
                if row.length_secs() > move_looks::MAX_LOOK_SECS {
                    sm.failures.push(format!("{id}: its look runs {:.2} s", row.length_secs()));
                }
                *sm.recipes.entry(row.recipe.clone()).or_default() += 1;
                let events = [
                    ShowEvent::AttackAnimation { side: side as u8, target: (1 - side) as u8, move_id: id.clone(), class, at_self, plays: true },
                ];
                let mut beats = battle_director::turn_beats(&events, false, "", true);
                beats.retain(|b| !matches!(b, battle_director::Beat::Choose));
                beats.push(battle_director::Beat::Choose);
                director.player.chosen(beats);
                sm.injected = true;
                (sm.move_frames, sm.seen_look, sm.parts_max, sm.max_t, sm.settle, sm.stills) = (0, false, 0, 0., 0, 0);
                sm.cues = 0;
                return;
            }
            sm.move_frames += 1;
            if let Some(l) = &director.player.look {
                sm.seen_look = true;
                sm.cues = sm.cues.max(director.player.look_cues);
                if l.move_id != id {
                    sm.failures.push(format!("{id}: the director played {}", l.move_id));
                }
                sm.max_t = sm.max_t.max(l.t);
                sm.parts_max = sm.parts_max.max(parts.iter().count());
                if sm.pictures {
                    let u = (l.t / l.length).clamp(0., 1.);
                    let hit = move_looks::looks().row(&id).map_or(0.5, |r| r.hit as f32 / r.length as f32);
                    while sm.stills < STILLS.len() && u >= if STILLS[sm.stills] == 0. { hit } else { STILLS[sm.stills] } {
                        let name = format!("looks-{}-{}-{}-{}.png", id.trim_start_matches("MOVE_").to_lowercase(), sm.foe.to_lowercase(), side, sm.stills + 1);
                        c.spawn(Screenshot::primary_window()).observe(save_to_disk(path.with_file_name(&name)));
                        sm.shots.push(name);
                        sm.stills += 1;
                    }
                }
            }
            if sm.seen_look && director.player.look.is_none() && director.player.choosing() {
                sm.settle += 1;
                if sm.settle < 4 {
                    return;
                }
                if sm.max_t > move_looks::MAX_LOOK_SECS {
                    sm.failures.push(format!("{id}: its look ran {:.2} s", sm.max_t));
                }
                if sm.cues == 0 {
                    sm.failures.push(format!("{id}: its look asked for no sound cue"));
                }
                sm.cues_total += sm.cues as u32;
                if sm.parts_max == 0 {
                    sm.failures.push(format!("{id}: its look drew nothing"));
                } else {
                    sm.drawn += 1;
                }
                let left = parts.iter().count();
                if left > 0 {
                    sm.failures.push(format!("{id}: {left} parts left on the stage after its look"));
                }
                if director.player.body != [Vec3::ZERO; 2] {
                    sm.failures.push(format!("{id}: a body offset is left ({:?})", director.player.body));
                }
                for (ch, tr) in &characters {
                    if let Some(i) = ch.battle_side().filter(|_| ch.ready) {
                        sm.models_checked += 1;
                        let off = (tr.translation - battle_stage::spot(i)).length();
                        if off > 1e-3 {
                            sm.failures.push(format!("{id}: side {i} stands {off:.3} m off its spot after the look"));
                        }
                    }
                }
                sm.at += 1;
                sm.injected = false;
            } else if sm.move_frames > STUCK_FRAMES {
                sm.failures.push(format!("{id}: its look did not end (seen {}, parts {})", sm.seen_look, sm.parts_max));
                sm.at += 1;
                sm.injected = false;
                director.player.begin(vec![battle_director::Beat::Choose]);
            }
        }
    }
}

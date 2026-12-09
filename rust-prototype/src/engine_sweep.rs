//! The engine's soaks (BL-3039 proof 6, M5): many battles of random teams from the kinds' own moves, played to their
//! end on the engine, under FireRed's rules or MODERN BATTLES; a turn that errs or a battle that never ends is a
//! fault. Since E-1d (D-370) every battle is the engine's, so the side-by-side comparison with today's rules (the
//! gate before M4) is gone with them. Run in the slow job (or by hand): `cargo test --release --lib engine_sweep -- --ignored --nocapture`.


use crate::battle::{self, Battle, Mon};
use crate::battle_data::BattleData;

/// One kind at a level with four of its own released moves (the `set`-th four of its list, wrapping round, as
/// a Pokemon in a battle never has more), perfect IVs, no EVs, its first ability.
fn fighter(data: &battle::Data, index: usize, level: u16, set: usize) -> Mon {
    let mut m = Mon::create_at_level(data, index, level, [31; 6], [0; 6], 0).unwrap();
    let n = m.moves.len();
    if n > 4 {
        let picked: Vec<usize> = (0..4).map(|k| (set * 4 + k) % n).collect();
        m.moves = picked.iter().map(|i| m.moves[*i].clone()).collect();
        m.pp = picked.iter().map(|i| m.pp[*i]).collect();
    }
    m
}

/// Proof 6, the soak (design section 4; gate line 5 at a small size, FireRed original only): random legal
/// battles of released kinds with their own moves at random levels, wild or a trainer's, the player choosing at
/// random among its moves with PP, fixed seeds, the new engine on, no window. None may panic or stop with an
/// error, none may go on past 300 turns, and HP and PP stay in range. A side out of PP STRUGGLES (BL-3091), so
/// that is no ending; the turns it happens in are counted. SOAK_BATTLES sets how many (default 2000).
#[test]
#[ignore = "slow: the soak, SOAK_BATTLES battles (the gate before M4, proof 6)"]
fn soak_firered_original() {
    soak(false, false);
}

/// The soak over every move the engine claims: each fighter gets four of them at random (REFLECT, MIST, CHARGE,
/// MINIMIZE, DISABLE... that no released kind knows yet).
#[test]
#[ignore = "slow: the soak, SOAK_BATTLES battles (the gate before M4, proof 6)"]
fn soak_every_engine_move() {
    soak(true, false);
}

/// M5 (design section 5e's closing rule, D-303): the same soak under Modern, every Modern switch on (the split,
/// the formula, critical hits, fractions, status, types, the details) and both tables with Modern's numbers, as the
/// comparison runner sets them. Run it in a process of its own (`--exact`): the engine's data is set once per
/// process, and the test refuses to run on FireRed's numbers.
#[test]
#[ignore = "slow: M5, the soak under Modern (run alone: the engine's data is set once per process)"]
fn soak_modern() {
    soak(false, true);
}

/// M5: every move the engine claims, under Modern (run alone, as soak_modern).
#[test]
#[ignore = "slow: M5, the soak under Modern (run alone: the engine's data is set once per process)"]
fn soak_every_engine_move_modern() {
    soak(true, true);
}

fn soak(every_move: bool, modern: bool) {
    let mut data = battle::Data::source();
    let mut all = BattleData::load(&crate::game_data("battle_all.json")).unwrap();
    // Under Modern both tables take Modern's numbers before the engine is given its data (as ma0's run_one_case).
    if modern {
        data = data.with_modern_numbers().unwrap();
        all = all.with_modern_numbers().unwrap();
    }
    // The engine is given this preset's data first, as the game gives it at start (otherwise it reads FireRed's numbers on first use, and
    // the Modern soaks refuse to run).
    crate::engine::enable(all.clone());
    let known: std::collections::HashSet<String> = data.moves.keys().cloned().collect();
    for s in &mut data.species {
        s.moves.retain(|m| known.contains(m));
    }
    let data = data;
    // The engine's data is the process's first: under the wrong preset's numbers this soak would prove nothing.
    // THUNDER WAVE is 100 accurate in FireRed and 90 in the newest games (MB-2's group).
    let tw = crate::engine::active().and_then(|d| d.moves.get("MOVE_THUNDER_WAVE")).map(|m| m.accuracy);
    assert_eq!(tw, Some(if modern { 90 } else { 100 }), "the engine holds the other preset's numbers: run this soak alone (--exact)");
    let n: u32 = std::env::var("SOAK_BATTLES").ok().and_then(|s| s.parse().ok()).unwrap_or(2000);
    // SOAK_TURNS: the turns a battle may take before it counts as stuck (default 300).
    let max_turns: u32 = std::env::var("SOAK_TURNS").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
    let mut longest = (0u32, 0u32);
    // Legal teams: a kind with no move of today's data left (BEEDRILL's are all outside it) cannot battle.
    let legal: Vec<usize> = (0..data.species.len()).filter(|k| !data.species[*k].moves.is_empty()).collect();
    let mut claimed: Vec<String> = all.moves.keys().filter(|m| *m != "MOVE_NONE" && *m != battle::STRUGGLE && crate::engine::claims(&all, m, modern)).cloned().collect();
    claimed.sort();
    let mut pick = battle::Rng { state: 0x50AC, calls: 0 };
    let (mut won, mut no_pp, mut turns_played, mut on_engine) = (0u32, 0u32, 0u64, 0u32);
    let mut faults: Vec<String> = Vec::new();
    for i in 0..n {
        let (k0, k1) = (legal[pick.next() as usize % legal.len()], legal[pick.next() as usize % legal.len()]);
        let (l0, l1) = (5 + pick.next() % 46, 5 + pick.next() % 46);
        let mut b = Battle::new(&data, 1000 + i);
        b.flags = 3;
        b.split = modern;
        b.modern_formula = modern;
        b.modern_crit = modern;
        b.modern_fractions = modern;
        b.modern_status = modern;
        b.modern_types = modern;
        b.modern_details = modern;
        b.modern_abilities = modern;
        b.is_wild = pick.next() & 1 == 0;
        b.mons = vec![fighter(&data, k0, l0, pick.next() as usize), fighter(&data, k1, l1, pick.next() as usize)];
        if every_move {
            for m in &mut b.mons {
                // Four different moves, as a Pokemon never knows one twice (GiveMoveToMon, pokemon.c 2225-2226).
                m.moves.clear();
                while m.moves.len() < 4 {
                    let id = &claimed[pick.next() as usize % claimed.len()];
                    if !m.moves.contains(id) {
                        m.moves.push(id.clone());
                    }
                }
                m.pp = m.moves.iter().map(|id| all.moves[id].pp as u8).collect();
            }
        }
        // The engine really plays it: every move claimed and both abilities built whole (D-222).
        if b.mons.iter().all(|m| m.moves.iter().all(|id| crate::engine::claims(&all, id, b.split))) && crate::engine::abilities_whole(&b) {
            on_engine += 1;
        }
        let max_pp: [Vec<u8>; 2] = [b.mons[0].pp.clone(), b.mons[1].pp.clone()];
        let first_moves: [Vec<String>; 2] = [b.mons[0].moves.clone(), b.mons[1].moves.clone()];
        let setup = format!("#{i}: {} Lv{l0} {:?} against {} Lv{l1} {:?} ({})", data.species[k0].name, b.mons[0].moves, data.species[k1].name, b.mons[1].moves, if b.is_wild { "wild" } else { "trainer" });
        let mut ended = false;
        let mut turn = 0;
        while turn < max_turns {
            turn += 1;
            if let Some(w) = b.winner {
                won += 1;
                ended = true;
                if turn > longest.1 {
                    longest = (i, turn);
                }
                // The loser is the one with no HP left; 2 is an escape (TELEPORT, running), both still standing.
                let consistent = match w {
                    0 => b.mons[1].hp == 0 && b.mons[0].hp > 0,
                    1 => b.mons[0].hp == 0,
                    2 => b.fled && b.mons.iter().all(|m| m.hp > 0),
                    _ => false,
                };
                if !consistent {
                    faults.push(format!("{setup}: winner {w} but HP {} / {}", b.mons[0].hp, b.mons[1].hp));
                }
                break;
            }
            // The player's menu offers what the game lets him choose: a move with PP that nothing rules out (is_limited: DISABLE, TORMENT, TAUNT, ENCORE,
            // GRAVITY, IMPRISON, a CHOICE item, a move the rules do not claim). With none, slot 0 and the engine's STRUGGLE.
            let usable: Vec<usize> = (0..b.mons[0].moves.len()).filter(|s| b.mons[0].pp[*s] > 0 && !b.is_limited(0, *s)).collect();
            if usable.is_empty() || b.mons[1].pp.iter().all(|p| *p == 0) {
                no_pp += 1;
            }
            let slot = if usable.is_empty() { 0 } else { usable[pick.next() as usize % usable.len()] };
            turns_played += 1;
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| b.play(&data, slot))) {
                Err(_) => {
                    faults.push(format!("{setup}: panicked"));
                    ended = true;
                    break;
                }
                // DISABLE, TORMENT or TAUNT can shut off the slot drawn: the player chooses again, as in the game.
                Ok(Err(e)) if e.ends_with("is disabled!") || e.ends_with("the TORMENT!") || e.ends_with("after the TAUNT!") => {}
                Ok(Err(e)) => {
                    faults.push(format!("{setup}: {e}"));
                    ended = true;
                    break;
                }
                Ok(Ok(())) => {}
            }
            for side in 0..2 {
                let m = &b.mons[side];
                // SKETCH and MIMIC put another move in the slot (and TRANSFORM all four): its PP is that move's own, so the slot's limit is the new
                // move's, not the one it began with.
                let pp_out = m.pp.iter().enumerate().any(|(k, p)| {
                    let limit = if m.moves.get(k) == first_moves[side].get(k) { max_pp[side][k] } else { m.moves.get(k).and_then(|id| all.moves.get(id)).map_or(u8::MAX, |mv| mv.pp as u8) };
                    *p > limit
                });
                if m.hp > m.stats[0] || pp_out {
                    faults.push(format!("{setup}: side {side} out of range: HP {}/{} PP {:?} of {:?}", m.hp, m.stats[0], m.pp, max_pp[side]));
                }
            }
            if b.winner.is_none() && b.mons.iter().any(|m| m.hp == 0) {
                faults.push(format!("{setup}: a side at 0 HP and no winner"));
                ended = true;
                break;
            }
        }
        if !ended {
            faults.push(format!("{setup}: still going after {max_turns} turns"));
        }
    }
    println!(
        "
=== soak ({}), {}, new engine: {n} battles, {on_engine} played by the engine, {turns_played} turns; {won} won, {no_pp} turns with a side out of PP; {} faults ===",
        if every_move { "every move the engine claims" } else { "the released moves" },
        if modern { "Modern, every switch on" } else { "FireRed original" },
        faults.len()
    );
    println!("  the longest battle: #{} with {} turns", longest.0, longest.1);
    for f in faults.iter().take(30) {
        println!("  {f}");
    }
    assert_eq!(on_engine, n, "every battle must be the engine's");
    assert!(faults.is_empty(), "{} faults, the first: {:?}", faults.len(), faults.first());
}


//! Both battle engines side by side, turn by turn (BL-3039, the gate before M4: design section 5a, line 3;
//! D-214, D-225). Today's rules know the 52 released moves and nothing else, so this is the whole ground a
//! comparison can ever cover: every pair of the released kinds with their own moves, each turn played once on
//! today's rules and once on the new engine from the same state, and the first thing that differs written down.
//!
//! It starts no game and uses no graphics. Run it by hand (it is slow in a debug build):
//! `cargo test --lib engine_sweep -- --ignored --nocapture`. It fails nothing by itself: it is a list for the
//! build session to work through, and the gate reads it. A difference is either a fault of the new engine or
//! a place where the original and today's rules differ (the build session's "M4 notes", BL-3084).


use crate::battle::{self, Battle, Mon};
use crate::battle_data::BattleData;
use std::collections::BTreeMap;

/// One kind at a level with four of its own released moves (the `set`-th four of its list, wrapping round, as
/// a Pokemon in a battle never has more), perfect IVs, no EVs, its first ability.
fn fighter(data: &battle::Data, index: usize, level: u16, set: usize) -> Mon {
    let mut m = Mon::create_at_level(data, index, level, [31; 6], [0; 6], 0);
    let n = m.moves.len();
    if n > 4 {
        let picked: Vec<usize> = (0..4).map(|k| (set * 4 + k) % n).collect();
        m.moves = picked.iter().map(|i| m.moves[*i].clone()).collect();
        m.pp = picked.iter().map(|i| m.pp[*i]).collect();
    }
    m
}

/// How many fours it takes to show every move of a kind.
fn sets(data: &battle::Data, index: usize) -> usize {
    data.species[index].moves.len().div_ceil(4).max(1)
}

/// What a turn left, as the numbers a battle is made of (the lines are compared apart).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Numbers {
    winner: Option<usize>,
    hp: [u16; 2],
    status: [u32; 2],
    status2: [u32; 2],
    status3: [u32; 2],
    stages: [[u8; 7]; 2],
    pp: [Vec<u8>; 2],
    draws: u32,
}

fn numbers(b: &Battle) -> Numbers {
    let m = &b.mons;
    Numbers {
        winner: b.winner,
        hp: [m[0].hp, m[1].hp],
        status: [m[0].status, m[1].status],
        status2: [m[0].status2, m[1].status2],
        status3: [m[0].status3, m[1].status3],
        stages: [m[0].stages, m[1].stages],
        pp: [m[0].pp.clone(), m[1].pp.clone()],
        draws: b.rng.calls,
    }
}

/// The first number that differs, most telling first, with both values.
fn first_difference(old: &Numbers, new: &Numbers) -> Option<(&'static str, String)> {
    macro_rules! field {
        ($name:literal, $f:ident) => {
            if old.$f != new.$f {
                return Some(($name, format!("today {:?}, engine {:?}", old.$f, new.$f)));
            }
        };
    }
    field!("winner", winner);
    field!("hp", hp);
    field!("status", status);
    field!("status2", status2);
    field!("status3", status3);
    field!("stages", stages);
    field!("pp", pp);
    field!("draws", draws);
    None
}

/// One place the two engines part.
#[derive(Clone, Debug)]
struct Parting {
    what: String,
    detail: String,
    setup: String,
    today: Vec<String>,
    engine: Vec<String>,
}

/// The moves both sides used this turn, read from the turn's lines ("X used MOVE!").
fn used_moves(log: &[String]) -> Vec<String> {
    log.iter()
        .filter_map(|l| l.split(" used ").nth(1))
        .map(|m| m.trim_end_matches('!').replace('\n', " "))
        .collect()
}

/// Plays `turns` turns of one pairing on both engines in step, each turn from today's rules' state, and returns
/// the first parting, if any.
#[allow(clippy::too_many_arguments)]
fn play_both(
    data: &battle::Data,
    all: &BattleData,
    player: (usize, usize),
    foe: (usize, usize),
    level: u16,
    slot: usize,
    seed: u32,
    turns: usize,
    tally: &mut Tally,
) -> Option<Parting> {
    let mut base = Battle::new(data, seed);
    base.flags = 3;
    base.mons = [fighter(data, player.0, level, player.1), fighter(data, foe.0, level, foe.1)];
    let _ = all;
    for turn in 0..turns {
        if base.winner.is_some() {
            return None;
        }
        // The chosen slot first, then the next move that still has PP.
        let n = base.mons[0].moves.len();
        let pick = (0..n).map(|k| (slot + turn + k) % n).find(|s| base.mons[0].pp[*s] > 0)?;
        let setup = format!(
            "{} (Lv{level}, {}) against {} ({}), seed {seed}, turn {}, pick {}",
            base.mons[0].species,
            base.mons[0].moves[pick],
            base.mons[1].species,
            base.mons[1].moves.join(" "),
            turn + 1,
            pick
        );
        let (mut old, mut new) = (base.clone(), base.clone());
        old.log.clear();
        new.log.clear();
        crate::engine::set_on(false);
        let old_result = old.play(data, pick);
        crate::engine::set_on(true);
        let new_result = new.play(data, pick);
        crate::engine::set_on(false);
        tally.turns += 1;
        let parting = |what: String, detail: String| Parting { what, detail, setup: setup.clone(), today: old.log.clone(), engine: new.log.clone() };
        match (&old_result, &new_result) {
            // Both refuse the same way: today's rules cannot play this turn at all, which a player would meet.
            (Err(a), Err(b)) if a == b => return Some(parting(format!("both stop: {a}"), format!("foe {} knows {}", base.mons[1].species, base.mons[1].moves.join(" ")))),
            (Err(a), _) => return Some(parting(format!("today's rules stop: {a} ({})", used_moves(&old.log).last().cloned().unwrap_or_default()), a.clone())),
            (_, Err(b)) => {
                // The engine names what it has not built: group by that name, not by the move.
                let name = b.split(':').next_back().unwrap_or(b).trim().to_string();
                return Some(parting(format!("the engine stops: {name}"), b.clone()));
            }
            _ => {}
        }
        if let Some((field, detail)) = first_difference(&numbers(&old), &numbers(&new)) {
            let moves = used_moves(&old.log).join(" + ");
            return Some(parting(format!("{field} differs after {moves}"), detail));
        }
        if old.log != new.log {
            tally.lines_only += 1;
            let at = old.log.iter().zip(&new.log).position(|(a, b)| a != b).unwrap_or(old.log.len().min(new.log.len()));
            let key = format!(
                "today {:?} / engine {:?}",
                old.log.get(at).map(String::as_str).unwrap_or("(no line)"),
                new.log.get(at).map(String::as_str).unwrap_or("(no line)")
            );
            // Names change with every pairing: keep the line's shape.
            *tally.lines.entry(shape(&key, &old.mons)).or_insert(0) += 1;
        }
        base = old;
    }
    None
}

/// A line with the two fighters' names taken out, so the same kind of line from every pairing counts as one.
fn shape(line: &str, mons: &[Mon; 2]) -> String {
    let mut s = line.to_string();
    for m in mons {
        s = s.replace(&m.name, "NAME");
    }
    s.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect()
}

#[derive(Default)]
struct Tally {
    turns: u64,
    battles: u64,
    lines_only: u64,
    lines: BTreeMap<String, u64>,
}

/// The sweep: every ordered pair of released kinds, each of the player's moves first, a few seeds and levels.
/// Prints the partings grouped by what differs, the commonest first, with one whole example each.
#[test]
#[ignore = "by hand: the gate before M4 (slow in a debug build)"]
fn sweep_prints_where_the_engines_part() {
    let mut data = battle::Data::source();
    let all = BattleData::load(std::path::Path::new("data/battle_all.json")).unwrap();
    crate::engine::enable(all.clone());
    // Eleven released kinds list a move today's rules do not have (the game cannot battle them yet): they fight
    // here with the moves today's rules know, and the ones left out are named in the report.
    let mut left_out = Vec::new();
    let known: std::collections::HashSet<String> = data.moves.keys().cloned().collect();
    for s in &mut data.species {
        let before = s.moves.len();
        let gone: Vec<String> = s.moves.iter().filter(|m| !known.contains(*m)).cloned().collect();
        s.moves.retain(|m| known.contains(m));
        if s.moves.len() != before {
            left_out.push(format!("{} without {}", s.name, gone.join(", ")));
        }
    }
    let data = data;
    let seeds: Vec<u32> = std::env::var("SWEEP_SEEDS").ok().and_then(|s| s.parse().ok()).map_or_else(|| vec![1, 2, 3], |n: u32| (1..=n).collect());
    let turns: usize = std::env::var("SWEEP_TURNS").ok().and_then(|s| s.parse().ok()).unwrap_or(5);
    let levels: [u16; 2] = [12, 30];
    let mut tally = Tally::default();
    let mut groups: BTreeMap<String, (u64, Parting)> = BTreeMap::new();
    let kinds = data.species.len();
    for player in 0..kinds {
        for foe in 0..kinds {
            for &level in &levels {
                for set in 0..sets(&data, player) {
                    for slot in 0..data.species[player].moves.len().min(4) {
                        for &seed in &seeds {
                            tally.battles += 1;
                            // The foe's fours take turns by the seed, so all its moves come up too.
                            let foe_set = seed as usize % sets(&data, foe);
                            if let Some(p) = play_both(&data, &all, (player, set), (foe, foe_set), level, slot, seed, turns, &mut tally) {
                                let entry = groups.entry(p.what.clone()).or_insert((0, p));
                                entry.0 += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    let mut ordered: Vec<_> = groups.into_iter().collect();
    ordered.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.0.cmp(&b.0)));
    let parted: u64 = ordered.iter().map(|g| g.1 .0).sum();
    println!("\n=== both engines, {kinds} kinds, {} battles, {} turns compared ===", tally.battles, tally.turns);
    println!("moves left out (today's rules do not have them): {}", left_out.join("; "));
    println!("battles that part in their numbers or stop: {parted} in {} kinds of parting", ordered.len());
    println!("turns with the same numbers but different lines: {} in {} shapes\n", tally.lines_only, tally.lines.len());
    for (what, (count, p)) in &ordered {
        println!("{count:>7}  {what}");
        println!("         {}", p.detail);
        println!("         e.g. {}", p.setup);
        println!("         today : {}", p.today.join(" | ").replace('\n', " "));
        println!("         engine: {}\n", p.engine.join(" | ").replace('\n', " "));
    }
    let mut lines: Vec<_> = tally.lines.iter().collect();
    lines.sort_by(|a, b| b.1.cmp(a.1));
    println!("--- lines only (the first line that differs, names and numbers taken out) ---");
    for (shape, count) in lines.iter().take(40) {
        println!("{count:>7}  {}", shape.replace('\n', " "));
    }
}

/// A line as both rule sets can be compared: in capitals, without line breaks, the "Foe" / "Wild" / "Ally"
/// prefixes, the fighters' names or numbers, spaces, hyphens, and without the damage today's rules add after a hit.
fn plain(line: &str, mons: &[Mon; 2]) -> String {
    let mut s = line.replace('\n', " ").to_uppercase();
    for m in mons {
        s = s.replace(&m.name.to_uppercase(), "NAME");
    }
    for prefix in ["FOE NAME", "WILD NAME", "ALLY NAME"] {
        s = s.replace(prefix, "NAME");
    }
    // Every run of digits becomes one '#', so today's "12 damage" is cut as "5 damage" is.
    let mut t = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !t.ends_with('#') {
                t.push('#');
            }
        } else {
            t.push(c);
        }
    }
    let s = t;
    // Move names and dots are spelt two ways ("SAND-ATTACK", "THUNDERSHOCK", "…"): spaces and hyphens go.
    s.split(" # DAMAGE").next().unwrap_or("").replace('…', "...").replace([' ', '-'], "")
}

/// The first line of the engine's that today's rules do not say, and the ability that line names (the one that
/// read it: the engine names an ability in the line it acts with), or "none named".
fn first_new_line(today: &[String], engine: &[String], mons: &[Mon; 2], abilities: &[String]) -> (String, String) {
    let said: std::collections::HashSet<String> = today.iter().map(|l| plain(l, mons)).collect();
    let Some(line) = engine.iter().find(|l| !said.contains(&plain(l, mons))) else {
        return ("(no new line)".into(), "none named".into());
    };
    let upper = line.replace('\n', " ").to_uppercase();
    let ability = abilities
        .iter()
        .map(|a| a.trim_start_matches("ABILITY_").replace('_', " "))
        .filter(|a| a != "NONE" && upper.contains(a.as_str()))
        .max_by_key(|a| a.len())
        .unwrap_or_else(|| "none named".into());
    (line.replace('\n', " "), ability)
}

/// The first number that differs when the draws are left out (see `sweep_one_move_at_a_time`).
fn first_difference_but_draws(old: &Numbers, new: &Numbers) -> Option<(&'static str, String)> {
    let mut new = new.clone();
    new.draws = old.draws;
    first_difference(old, &new)
}

/// One move at a time, where the two engines can be held to the same numbers. A whole turn of two ordinary
/// moves cannot: the engine draws its random numbers in the original's order (the added-effect chance on every
/// hit, the end of the turn), today's rules in theirs, so after the first move the two are on different draws
/// and everything after differs by chance alone (the whole-turn sweep above shows exactly that). Here the one
/// who attacks has only the move under test and moves first (its SPEED set to 999), and the other has only
/// HARDEN, which draws nothing and hits nobody. Up to the attacker's own move both engines have made the same
/// draws, so its hit, miss, critical hit, damage roll and status are from the same numbers; what differs after
/// the turn is a rule. Both ways round: the player attacking, and the foe.
#[test]
#[ignore = "by hand: the gate before M4 (design section 5a, line 3)"]
fn sweep_one_move_at_a_time() {
    let mut data = battle::Data::source();
    // As in the whole-turn sweep: a kind's moves that today's rules do not have are left out.
    let known: std::collections::HashSet<String> = data.moves.keys().cloned().collect();
    for s in &mut data.species {
        s.moves.retain(|m| known.contains(m));
    }
    let data = data;
    let all = BattleData::load(std::path::Path::new("data/battle_all.json")).unwrap();
    crate::engine::enable(all.clone());
    let seeds: u32 = std::env::var("SWEEP_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    let turns: usize = std::env::var("SWEEP_TURNS").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    let only: Option<String> = std::env::var("SWEEP_MOVE").ok();
    // SWEEP_ABILITIES=none: both Pokémon without an ability, so the abilities gate (D-222) lets every battle
    // through and the moves themselves are compared. Without it the kinds keep their abilities, and a battle the
    // gate leaves to today's rules is today's rules against themselves: counted apart below, never as agreement.
    let no_abilities = std::env::var("SWEEP_ABILITIES").is_ok_and(|v| v == "none");
    // move -> battles the engine really played (it claims the move and the gate lets the battle through).
    let mut engine_played: BTreeMap<String, u64> = BTreeMap::new();
    let harden = "MOVE_HARDEN".to_string();
    let harden_pp = data.moves[&harden].pp;
    // move -> (scenarios, partings by what -> (count, example))
    let mut by_move: BTreeMap<String, (u64, BTreeMap<String, (u64, Parting)>)> = BTreeMap::new();
    // move -> the ability named by the first engine line today's rules do not say -> (count, that line)
    let mut by_ability: BTreeMap<String, BTreeMap<String, (u64, String)>> = BTreeMap::new();
    let kinds = data.species.len();
    let mut turns_compared = 0u64;
    for attacker in 0..kinds {
        let moves: Vec<String> = data.species[attacker].moves.iter().filter(|m| data.moves.contains_key(*m)).cloned().collect();
        for mv in &moves {
            if only.as_ref().is_some_and(|o| o != mv) {
                continue;
            }
            for defender in 0..kinds {
                for level in [12u16, 30] {
                    for side in 0..2usize {
                        for seed in 1..=seeds {
                            let entry = by_move.entry(mv.clone()).or_default();
                            entry.0 += 1;
                            let mut base = Battle::new(&data, seed);
                            base.flags = 3;
                            // A wild foe: its one move drawn the same on both engines. A trainer's decisions differ
                            // between the two by design (D-241), which would part every battle after it.
                            base.is_wild = true;
                            let mut a = fighter(&data, attacker, level, 0);
                            a.moves = vec![mv.clone()];
                            a.pp = vec![data.moves[mv].pp];
                            a.stats[3] = 999;
                            let mut d = fighter(&data, defender, level, 0);
                            d.moves = vec![harden.clone()];
                            d.pp = vec![harden_pp];
                            d.stats[3] = 1;
                            if no_abilities {
                                a.ability = 0;
                                d.ability = 0;
                            }
                            base.mons = if side == 0 { [a, d] } else { [d, a] };
                            if crate::engine::claims(&all, mv, base.split) && crate::engine::abilities_whole(&base) {
                                *engine_played.entry(mv.clone()).or_default() += 1;
                            }
                            for turn in 0..turns {
                                if base.winner.is_some() || base.mons.iter().any(|m| m.pp[0] == 0) {
                                    break;
                                }
                                let (mut old, mut new) = (base.clone(), base.clone());
                                old.log.clear();
                                new.log.clear();
                                crate::engine::set_on(false);
                                let old_result = old.play(&data, 0);
                                crate::engine::set_on(true);
                                let new_result = new.play(&data, 0);
                                crate::engine::set_on(false);
                                turns_compared += 1;
                                let setup = format!(
                                    "{} (Lv{level}) uses it on {} as the {}, seed {seed}, turn {}",
                                    data.species[attacker].name,
                                    data.species[defender].name,
                                    if side == 0 { "player" } else { "foe" },
                                    turn + 1
                                );
                                let what = match (&old_result, &new_result) {
                                    (Err(x), Err(y)) if x == y => Some((format!("both stop: {x}"), x.clone())),
                                    (Err(x), _) => Some((format!("today's rules stop: {x}"), x.clone())),
                                    (_, Err(y)) => Some((format!("the engine stops: {}", y.split(':').next_back().unwrap_or(y).trim()), y.clone())),
                                    _ => first_difference_but_draws(&numbers(&old), &numbers(&new)).map(|(f, detail)| (format!("{f} differs"), detail)),
                                };
                                if let Some((what, detail)) = what {
                                    let (line, mut ability) = first_new_line(&old.log, &new.log, &base.mons, &all.abilities);
                                    // No ability named: say which are in play, as one may have drawn a number
                                    // without a line on an earlier turn (a contact ability's miss, SHED SKIN's).
                                    if ability == "none named" {
                                        let names: Vec<String> = base.mons.iter().map(|m| all.abilities.get(usize::from(m.ability)).map_or(String::new(), |a| a.trim_start_matches("ABILITY_").replace('_', " "))).collect();
                                        ability = format!("none named (in play: {})", names.join(", "));
                                    }
                                    by_ability.entry(mv.clone()).or_default().entry(ability).or_insert((0, line)).0 += 1;
                                    let p = Parting { what: what.clone(), detail, setup, today: old.log.clone(), engine: new.log.clone() };
                                    entry.1.entry(what).or_insert((0, p)).0 += 1;
                                    break;
                                }
                                base = old;
                            }
                        }
                    }
                }
            }
        }
    }
    let total: u64 = by_move.values().map(|m| m.0).sum();
    let parted: u64 = by_move.values().map(|m| m.1.values().map(|p| p.0).sum::<u64>()).sum();
    println!("\n=== one move at a time: {} moves, {total} battles of up to {turns} turns, {turns_compared} turns compared ===", by_move.len());
    let played: u64 = engine_played.values().sum();
    println!("battles in which the two engines part: {parted}");
    println!(
        "battles the engine really played: {played} of {total} ({}); the rest were left to today's rules by the abilities gate or the move\n",
        if no_abilities { "abilities taken away" } else { "the kinds' own abilities" }
    );
    let mut rows: Vec<_> = by_move.iter().collect();
    rows.sort_by_key(|(_, m)| std::cmp::Reverse(m.1.values().map(|p| p.0).sum::<u64>()));
    for (mv, (n, partings)) in &rows {
        let bad: u64 = partings.values().map(|p| p.0).sum();
        // A move the engine does not run yet goes to today's rules on both sides: equal by construction, and said so.
        let mine = if crate::engine::runs_today(&all, mv) { "" } else { "   (NOT ON THE ENGINE: today's rules against themselves)" };
        let on = engine_played.get(*mv).copied().unwrap_or(0);
        println!("{:<22} {n:>6} battles, {on:>6} on the engine, {bad:>6} part{mine}", mv.trim_start_matches("MOVE_"));
        if let Some(named) = by_ability.get(*mv) {
            let mut named: Vec<_> = named.iter().collect();
            named.sort_by_key(|(_, (c, _))| std::cmp::Reverse(*c));
            for (ability, (count, line)) in named {
                println!("      {count:>6}  by the ability its first new engine line names: {ability}  (\"{line}\")");
            }
        }
        let mut kinds: Vec<_> = partings.iter().collect();
        kinds.sort_by_key(|(_, p)| std::cmp::Reverse(p.0));
        for (what, (count, p)) in kinds.iter().take(4) {
            println!("      {count:>6}  {what}: {}", p.detail);
            println!("              e.g. {}", p.setup);
            println!("              today : {}", p.today.join(" | ").replace('\n', " "));
            println!("              engine: {}", p.engine.join(" | ").replace('\n', " "));
        }
    }
}

/// Proof 6, the soak (design section 4; gate line 5 at a small size, FireRed original only): random legal
/// battles of released kinds with their own moves at random levels, wild or a trainer's, the player choosing at
/// random among its moves with PP, fixed seeds, the new engine on, no window. None may panic or stop with an
/// error, none may go on past 300 turns, and HP and PP stay in range. A side out of PP STRUGGLES (BL-3091), so
/// that is no ending; the turns it happens in are counted. SOAK_BATTLES sets how many (default 2000).
#[test]
#[ignore = "by hand: the gate before M4 (proof 6)"]
fn soak_firered_original() {
    soak(false, false);
}

/// The soak over every move the engine claims: each fighter gets four of them at random (REFLECT, MIST, CHARGE,
/// MINIMIZE, DISABLE... that no released kind knows yet).
#[test]
#[ignore = "by hand: the gate before M4 (proof 6)"]
fn soak_every_engine_move() {
    soak(true, false);
}

/// M5 (design section 5e's closing rule, D-303): the same soak under Modern, every Modern switch on (the split,
/// the formula, critical hits, fractions, status, types, the details) and both tables with Modern's numbers, as the
/// comparison runner sets them. Run it in a process of its own (`--exact`): the engine's data is set once per
/// process, and the test refuses to run on FireRed's numbers.
#[test]
#[ignore = "by hand: M5, the soak under Modern (run alone)"]
fn soak_modern() {
    soak(false, true);
}

/// M5: every move the engine claims, under Modern (run alone, as soak_modern).
#[test]
#[ignore = "by hand: M5, the soak under Modern (run alone)"]
fn soak_every_engine_move_modern() {
    soak(true, true);
}

fn soak(every_move: bool, modern: bool) {
    let mut data = battle::Data::source();
    let mut all = BattleData::load(std::path::Path::new("data/battle_all.json")).unwrap();
    // Under Modern both tables take Modern's numbers before the engine is given its data (as ma0's run_one_case).
    if modern {
        data = data.with_modern_numbers().unwrap();
        all = all.with_modern_numbers().unwrap();
    }
    let known: std::collections::HashSet<String> = data.moves.keys().cloned().collect();
    for s in &mut data.species {
        s.moves.retain(|m| known.contains(m));
    }
    let data = data;
    crate::engine::load_for_tests(all.clone());
    crate::engine::set_on(true);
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
        b.is_wild = pick.next() & 1 == 0;
        b.mons = [fighter(&data, k0, l0, pick.next() as usize), fighter(&data, k1, l1, pick.next() as usize)];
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
            let usable: Vec<usize> = (0..b.mons[0].moves.len()).filter(|s| b.mons[0].pp[*s] > 0).collect();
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
                if m.hp > m.stats[0] || m.pp.iter().zip(&max_pp[side]).any(|(p, max)| p > max) {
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
    crate::engine::set_on(false);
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

/// The attribution reads the engine's first line that today's rules do not say, prefixes, names, numbers and
/// today's damage aside, and names the longest ability in it.
#[test]
fn a_parting_names_the_ability_of_its_first_new_line() {
    let data = battle::Data::source();
    let index = |n: &str| data.species.iter().position(|s| s.name == n).unwrap();
    let mons = [fighter(&data, index("Rattata"), 12, 0), fighter(&data, index("Pidgey"), 12, 0)];
    let abilities: Vec<String> = ["ABILITY_NONE", "ABILITY_STATIC", "ABILITY_POISON_POINT", "ABILITY_POISON"].iter().map(|s| s.to_string()).collect();
    let today = vec!["Rattata used TACKLE! 123 damage".to_string()];
    assert_eq!(plain("Rattata used TACKLE! 12 damage - critical hit!", &mons), plain("RATTATA used TACKLE!", &mons));
    let engine = vec!["RATTATA used TACKLE!".to_string(), "Wild PIDGEY's POISON POINT\npoisoned RATTATA!".to_string()];
    let (line, ability) = first_new_line(&today, &engine, &mons, &abilities);
    assert_eq!((line.as_str(), ability.as_str()), ("Wild PIDGEY's POISON POINT poisoned RATTATA!", "POISON POINT"));
    let (_, none) = first_new_line(&today, &engine[..1], &mons, &abilities);
    assert_eq!(none, "none named");
}

/// The comparison itself is trustworthy: a turn played twice on the same engine never parts, and a change made
/// by hand to one side is seen as the field it is in.
#[test]
fn the_comparison_sees_a_difference_and_only_a_difference() {
    let data = battle::Data::source();
    let mut base = Battle::new(&data, 7);
    base.flags = 3;
    base.mons = [fighter(&data, 0, 20, 0), fighter(&data, 1, 20, 0)];
    let (mut a, mut b) = (base.clone(), base.clone());
    crate::engine::set_on(false);
    a.play(&data, 0).unwrap();
    b.play(&data, 0).unwrap();
    assert_eq!(first_difference(&numbers(&a), &numbers(&b)), None);
    b.mons[1].hp = b.mons[1].hp.saturating_sub(1).max(1) + 2;
    assert_eq!(first_difference(&numbers(&a), &numbers(&b)).map(|d| d.0), Some("hp"));
    let mut c = a.clone();
    c.mons[0].stages[2] += 1;
    assert_eq!(first_difference(&numbers(&a), &numbers(&c)).map(|d| d.0), Some("stages"));
    let mut d = a.clone();
    d.rng.next();
    assert_eq!(first_difference(&numbers(&a), &numbers(&d)).map(|d| d.0), Some("draws"));
    assert_eq!(shape("PIDGEY took 12 damage", &a.mons).contains('#'), true);
}

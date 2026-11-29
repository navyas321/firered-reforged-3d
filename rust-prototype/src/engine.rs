//! The new battle engine (BL-3039 M2, design BATTLE-every-move-in-one-go.md EM-1, EM-2): a move runs FireRed's
//! own battle script, command by command, from `battle_all.json`. The commands call the rules already checked
//! against values produced from the original C (accuracy and critical hit, damage, the type chart), in the order
//! the script asks for them, so the random numbers are drawn as FireRed draws them.
//!
//! M2 builds the plain damaging move's path (BattleScript_EffectHit and the miss path). A command not built yet
//! stops the move with an error naming it, so how far the engine has got is never guessed. Behind a hidden
//! switch until M4: today's battles still run `Battle::play`. The battle's names stay as they are (`mons`, `log`,
//! `used`, `winner`, design note M0 part 2), so the screens read the new engine unchanged.
use crate::battle::{self, Battle};
use crate::battle_data::BattleData;

/// The whole battle data the engine runs on, once loaded, and the hidden switch (`--new-engine`) that turns it
/// on for battles (M2 to M4; M4 makes it the only way).
static DATA: std::sync::OnceLock<BattleData> = std::sync::OnceLock::new();
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Loads the data and turns the engine on for battles.
pub fn enable(data: BattleData) {
    let _ = DATA.set(data);
    ON.store(true, std::sync::atomic::Ordering::Relaxed);
}
/// The engine's data while it is on.
pub fn active() -> Option<&'static BattleData> {
    let on = TEST_ON.with(|t| t.get()).unwrap_or_else(|| ON.load(std::sync::atomic::Ordering::Relaxed));
    if on { DATA.get() } else { None }
}
thread_local! {
    /// A test's own switch, so tests that run side by side never see each other's (unit tests only).
    static TEST_ON: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}
#[cfg(test)]
fn set_on(on: bool) {
    TEST_ON.with(|t| t.set(Some(on)));
}

/// What a move's script left to show: its lines are in the battle's `log`, the "used" line marked in `used`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub hit: bool,
    pub critical: bool,
    pub damage: u16,
    /// FireRed's gMoveResultFlags.
    pub result: u8,
    pub fainted: bool,
}

/// FireRed's move result flags (include/constants/battle.h).
pub const MISSED: u8 = 1 << 0;
pub const SUPER_EFFECTIVE: u8 = 1 << 1;
pub const NOT_VERY_EFFECTIVE: u8 = 1 << 2;
pub const DOESNT_AFFECT_FOE: u8 = 1 << 3;

/// The script state of one move.
struct Run {
    pc: usize,
    stack: Vec<usize>,
    actor: usize,
    foe: usize,
    move_id: String,
    mv: battle::Move,
    out: Outcome,
    damage: u32,
    multiplier: u32,
}

/// A move from the whole data, in the shape the checked rules take.
pub fn move_of(data: &BattleData, id: &str) -> Result<battle::Move, String> {
    let m = data.moves.get(id).ok_or_else(|| format!("no move {id}"))?;
    Ok(battle::Move {
        power: m.power as u16,
        accuracy: m.accuracy as u16,
        pp: m.pp as u8,
        effect: m.effect.clone(),
        move_type: battle::type_value(&m.kind)?,
        secondary_chance: m.secondary_chance as u8,
        category: battle::category(id),
    })
}

/// A battle line with FireRed's placeholders filled and its control codes read as spaces.
fn line(b: &Battle, data: &BattleData, text: &str, actor: usize, foe: usize, move_id: &str) -> String {
    let name = |side: usize| {
        let n = b.mons[side].name.to_uppercase();
        if side == 0 { n } else if b.is_wild { format!("Wild {n}") } else { format!("Foe {n}") }
    };
    let move_name = data.move_names.get(move_id).cloned().unwrap_or_else(|| move_id.trim_start_matches("MOVE_").replace('_', " "));
    text.replace("{B_ATK_NAME_WITH_PREFIX}", &name(actor))
        .replace("{B_DEF_NAME_WITH_PREFIX}", &name(foe))
        .replace("{B_CURRENT_MOVE}", &move_name)
        .replace("{B_BUFF2}", &format!("{move_name}!"))
        .replace("\\n", " ")
        .replace("\\l", " ")
        .replace("\\p", " ")
}

fn say(b: &mut Battle, data: &BattleData, id: &str, r: &Run) {
    if let Some(text) = data.strings.get(id) {
        let l = line(b, data, text, r.actor, r.foe, &r.move_id);
        b.log.push(l);
    }
}

/// Runs the move in `slot` of `actor`'s Pokémon against the other side: its effect's script from start to end.
pub fn run_move(b: &mut Battle, data: &BattleData, actor: usize, slot: usize) -> Result<Outcome, String> {
    let move_id = b.mons[actor].moves.get(slot).cloned().ok_or("no move in that slot")?;
    let script = data.script_of(&move_id).ok_or_else(|| format!("{move_id} has no script"))?;
    let pc = *data.labels.get(script).ok_or_else(|| format!("no label {script}"))?;
    let mv = move_of(data, &move_id)?;
    let mut r = Run { pc, stack: vec![], actor, foe: 1 - actor, move_id, mv, out: Outcome::default(), damage: 0, multiplier: 1 };
    let mut crit_roll = false;
    eprintln!("[engine] {} by side {actor} runs {script}", r.move_id);
    for _ in 0..10_000 {
        let Some((op, args)) = data.instructions.get(r.pc).cloned() else { return Err(format!("ran off the scripts at {}", r.pc)) };
        r.pc += 1;
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let jump = |r: &mut Run, label: &str| -> Result<(), String> {
            r.pc = *data.labels.get(label).ok_or_else(|| format!("no label {label}"))?;
            Ok(())
        };
        match op.as_str() {
            // Flow.
            "goto" => jump(&mut r, arg(0))?,
            "call" => {
                r.stack.push(r.pc);
                jump(&mut r, arg(0))?;
            }
            "return" => match r.stack.pop() {
                Some(pc) => r.pc = pc,
                None => break,
            },
            "end" | "end2" | "end3" | "moveendall" => break,
            "jumpifnotmove" => {
                if r.move_id != arg(0) {
                    jump(&mut r, arg(1))?;
                }
            }
            // No Pokémon is underground or underwater before M3 (Dig, Dive).
            "jumpifnostatus3" => jump(&mut r, arg(2))?,
            "orword" | "orbyte" => {
                if arg(0) == "gMoveResultFlags" && arg(1) == "MOVE_RESULT_MISSED" {
                    r.out.result |= MISSED;
                }
            }
            "setbyte" => {
                if arg(0) == "sDMG_MULTIPLIER" {
                    r.multiplier = arg(1).parse().unwrap_or(1);
                }
            }
            // The move's turn.
            "attackcanceler" => {}
            "accuracycheck" => {
                let (hit, critical) = battle::accuracy_and_critical(&r.mv, actor, b.flags, &b.mons[actor], &b.mons[r.foe], &mut b.rng);
                crit_roll = critical;
                if !hit {
                    r.out.result |= MISSED;
                    jump(&mut r, arg(0))?;
                }
            }
            "attackstring" => {
                // STRINGID_USEDMOVE is built in code (sText_AttackerUsedX with the move's name and "!").
                b.used.push((b.log.len(), actor));
                let l = line(b, data, "{B_ATK_NAME_WITH_PREFIX} used\\n{B_BUFF2}", r.actor, r.foe, &r.move_id);
                b.log.push(l);
                b.mons[actor].last_move = Some(r.move_id.clone());
            }
            "ppreduce" => {
                if let Some(pp) = b.mons[actor].pp.get_mut(slot) {
                    *pp = pp.saturating_sub(1);
                }
            }
            "critcalc" => r.out.critical = crit_roll,
            "damagecalc" | "typecalc" | "adjustnormaldamage" => {
                if op == "damagecalc" {
                    let physical = battle::is_physical(b.split, &r.mv);
                    let (base, effectiveness) = battle::typed_damage_as(&b.mons[actor], &b.mons[r.foe], r.mv.power, r.mv.move_type, r.out.critical, physical);
                    // ApplyRandomDmgMultiplier: 85 to 100 percent, drawn here as today's rules draw it.
                    let random = 100 - u32::from(b.rng.next() % 16);
                    r.damage = if base == 0 { 0 } else { (base * random / 100).max(1) * r.multiplier };
                    r.out.result |= match effectiveness {
                        0 => DOESNT_AFFECT_FOE,
                        e if e > 10 => SUPER_EFFECTIVE,
                        e if e < 10 => NOT_VERY_EFFECTIVE,
                        _ => 0,
                    };
                }
            }
            // What is shown: the director plays these as beats (M4); the lines come from FireRed's strings.
            "attackanimation" | "waitanimation" | "effectivenesssound" | "hitanimation" | "waitstate" | "healthbarupdate" | "waitmessage" | "pause" | "playanimation" => {}
            "datahpupdate" => {
                if r.out.result & (MISSED | DOESNT_AFFECT_FOE) == 0 {
                    let damage = r.damage.min(u32::from(u16::MAX)) as u16;
                    let before = b.mons[r.foe].hp;
                    b.mons[r.foe].hp = before.saturating_sub(damage);
                    r.out.damage = before - b.mons[r.foe].hp;
                    r.out.hit = true;
                }
            }
            "critmessage" => {
                if r.out.critical && r.out.result & (MISSED | DOESNT_AFFECT_FOE) == 0 {
                    say(b, data, "STRINGID_CRITICALHIT", &r);
                }
            }
            "resultmessage" => {
                let id = if r.out.result & MISSED != 0 {
                    "STRINGID_ATTACKMISSED"
                } else if r.out.result & DOESNT_AFFECT_FOE != 0 {
                    "STRINGID_ITDOESNTAFFECT"
                } else if r.out.result & SUPER_EFFECTIVE != 0 {
                    "STRINGID_SUPEREFFECTIVE"
                } else if r.out.result & NOT_VERY_EFFECTIVE != 0 {
                    "STRINGID_NOTVERYEFFECTIVE"
                } else {
                    ""
                };
                say(b, data, id, &r);
            }
            // A plain hit has no added effect; the effects come with M3.
            "seteffectwithchance" => {
                if r.mv.secondary_chance != 0 {
                    return Err(format!("{}: seteffectwithchance with an effect is not built yet (M3)", r.move_id));
                }
            }
            "tryfaintmon" => {
                if b.mons[r.foe].hp == 0 {
                    r.out.fainted = true;
                }
            }
            other => return Err(format!("{}: the command {other} is not built yet", r.move_id)),
        }
    }
    Ok(r.out)
}

/// Whether a move's whole script uses only the commands built so far (for M2's coverage count).
pub fn runs_today(data: &BattleData, move_id: &str) -> bool {
    const BUILT: &[&str] = &[
        "goto", "call", "return", "end", "end2", "end3", "moveendall", "jumpifnotmove", "jumpifnostatus3", "orword", "orbyte", "setbyte",
        "attackcanceler", "accuracycheck", "attackstring", "ppreduce", "critcalc", "damagecalc", "typecalc", "adjustnormaldamage",
        "attackanimation", "waitanimation", "effectivenesssound", "hitanimation", "waitstate", "healthbarupdate", "waitmessage", "pause",
        "playanimation", "datahpupdate", "critmessage", "resultmessage", "seteffectwithchance", "tryfaintmon",
    ];
    let Some(start) = data.script_of(move_id).and_then(|s| data.labels.get(s)) else { return false };
    // Follow the script and every label it can reach.
    let mut seen = std::collections::HashSet::new();
    let mut todo = vec![*start];
    while let Some(mut pc) = todo.pop() {
        while seen.insert(pc) {
            let Some((op, args)) = data.instructions.get(pc) else { break };
            if !BUILT.contains(&op.as_str()) {
                return false;
            }
            for a in args {
                if let Some(t) = data.labels.get(a) {
                    todo.push(*t);
                }
            }
            if matches!(op.as_str(), "goto" | "return" | "end" | "end2" | "end3" | "moveendall") {
                break;
            }
            pc += 1;
        }
    }
    true
}

/// A test battle's Pokémon: today's data for the kind, a move list of the whole data's moves.
#[cfg(test)]
fn mon(data: &battle::Data, species: &str, level: u16, moves: &[&str], all: &BattleData) -> battle::Mon {
    let index = data.species.iter().position(|s| s.name == species).unwrap();
    let mut m = battle::Mon::create_at_level(data, index, level, [31; 6], [0; 6], 0);
    m.moves = moves.iter().map(|s| s.to_string()).collect();
    m.pp = moves.iter().map(|s| all.moves[*s].pp as u8).collect();
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> (battle::Data, BattleData) {
        (battle::Data::source(), BattleData::load(std::path::Path::new("data/battle_all.json")).unwrap())
    }

    /// M2: TACKLE runs BattleScript_EffectHit: FireRed's lines, one PP spent, and the damage the checked rules
    /// give for the same random numbers in the same order.
    #[test]
    fn a_plain_hit_runs_its_script_with_the_checked_rules_in_firered_s_order() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 7);
        b.flags = 3; // past the first battle's tutorial
        b.mons[0] = mon(&d, "Bulbasaur", 10, &["MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 8, &["MOVE_TACKLE"], &all);
        b.log.clear();
        b.used.clear();
        // The same rolls, by hand, from a copy of the random numbers.
        let mut rng = b.rng.clone();
        let mv = move_of(&all, "MOVE_TACKLE").unwrap();
        let (hit, crit) = battle::accuracy_and_critical(&mv, 0, b.flags, &b.mons[0], &b.mons[1], &mut rng);
        let (base, _) = battle::typed_damage_as(&b.mons[0], &b.mons[1], mv.power, mv.move_type, crit, true);
        let random = 100 - u32::from(rng.next() % 16);
        let expected = if hit { (base * random / 100).max(1) as u16 } else { 0 };
        let hp = b.mons[1].hp;
        let out = run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(out.hit, hit);
        assert_eq!(hp - b.mons[1].hp, expected.min(hp), "damage");
        assert_eq!(b.mons[0].pp[0], all.moves["MOVE_TACKLE"].pp as u8 - 1, "one PP");
        assert_eq!(b.rng.clone().next(), rng.clone().next(), "the random numbers were drawn as many times");
        assert_eq!(b.log[0], "BULBASAUR used TACKLE!", "{:?}", b.log);
        assert_eq!(b.used, vec![(0, 0)]);
        // The foe's line carries FireRed's prefix.
        let out = run_move(&mut b, &all, 1, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "Wild PIDGEY used TACKLE!" || l == "Foe PIDGEY used TACKLE!"), "{:?} {out:?}", b.log);
    }

    /// A move that cannot touch the foe: "It doesn't affect" and no damage (TACKLE on a Ghost).
    #[test]
    fn no_effect_shows_firered_s_line_and_deals_nothing() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 3);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 10, &["MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 8, &["MOVE_TACKLE"], &all);
        b.mons[1].types = [7, 7]; // Ghost
        b.log.clear();
        let hp = b.mons[1].hp;
        let out = run_move(&mut b, &all, 0, 0).unwrap();
        if out.result & MISSED == 0 {
            assert_eq!(b.mons[1].hp, hp);
            assert!(b.log.iter().any(|l| l.starts_with("It doesn't affect")), "{:?}", b.log);
        }
    }

    /// M2: a whole battle of plain hits gives the same HP, winner and random draws on both engines (only the
    /// lines differ: the new engine prints FireRed's own).
    #[test]
    fn a_battle_of_plain_hits_ends_the_same_on_both_engines() {
        let (d, all) = data();
        let _ = DATA.set(all.clone());
        let fight = |on: bool, seed: u32| {
            set_on(on);
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 12, &["MOVE_TACKLE", "MOVE_POUND"], &all);
            b.mons[1] = mon(&d, "Rattata", 11, &["MOVE_TACKLE"], &all);
            let mut turns = 0;
            while b.winner.is_none() && turns < 40 {
                b.play(&d, turns % 2).unwrap();
                turns += 1;
            }
            set_on(false);
            (b.mons[0].hp, b.mons[1].hp, b.winner, b.rng.calls, b.mons[0].pp.clone(), turns)
        };
        for seed in [1, 7, 42, 1234] {
            assert_eq!(fight(true, seed), fight(false, seed), "seed {seed}");
        }
    }

    /// The engine says which moves it can run today; one with an effect still to build stops with its name.
    #[test]
    fn a_command_not_built_yet_is_named_not_guessed() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_TACKLE") && runs_today(&all, "MOVE_POUND"));
        assert!(!runs_today(&all, "MOVE_SWORDS_DANCE"));
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 10, &["MOVE_SWORDS_DANCE"], &all);
        let err = run_move(&mut b, &all, 0, 0).unwrap_err();
        assert!(err.contains("MOVE_SWORDS_DANCE") && err.contains("not built yet"), "{err}");
        let count = all.moves.keys().filter(|m| runs_today(&all, m)).count();
        println!("M2: {count} of 354 moves run on the new engine");
        assert!(count >= 20, "{count} moves run on the new engine");
    }
}

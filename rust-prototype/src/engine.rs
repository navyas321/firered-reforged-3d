//! The new battle engine (BL-3039 M2, design BATTLE-every-move-in-one-go.md EM-1, EM-2): a move runs FireRed's
//! own battle script, command by command, from `battle_all.json`. The commands call the rules already checked
//! against values produced from the original C (accuracy and critical hit, damage, the type chart), in the order
//! the script asks for them, so the random numbers are drawn as FireRed draws them.
//!
//! M2 builds the plain damaging move's path (BattleScript_EffectHit and the miss path). M3 adds the added
//! effects a hit can have (setmoveeffect, seteffectwithchance and SetMoveEffect): poison, burn, freeze,
//! paralysis, bad poison, confusion, flinching and TRI ATTACK's pick, with their lines. A command not built yet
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
pub const FAILED: u8 = 1 << 5;
/// MOVE_RESULT_NO_EFFECT.
pub const NO_EFFECT: u8 = MISSED | DOESNT_AFFECT_FOE | FAILED;

/// FireRed's move effects a hit can carry (include/constants/battle.h), as far as M3 has built them.
const BUILT_EFFECTS: &[(&str, u8)] = &[
    ("MOVE_EFFECT_POISON", 2),
    ("MOVE_EFFECT_BURN", 3),
    ("MOVE_EFFECT_FREEZE", 4),
    ("MOVE_EFFECT_PARALYSIS", 5),
    ("MOVE_EFFECT_TOXIC", 6),
    ("MOVE_EFFECT_CONFUSION", 7),
    ("MOVE_EFFECT_FLINCH", 8),
    ("MOVE_EFFECT_TRI_ATTACK", 9),
];
const AFFECTS_USER: u8 = 1 << 6;
const CERTAIN: u8 = 1 << 7;

/// A setmoveeffect argument ("MOVE_EFFECT_BURN", or with "| MOVE_EFFECT_AFFECTS_USER | MOVE_EFFECT_CERTAIN") as
/// FireRed's byte, if its effect is built.
fn effect_byte(arg: &str) -> Option<u8> {
    let mut byte = 0;
    for part in arg.split('|').map(str::trim) {
        byte |= match part {
            "MOVE_EFFECT_AFFECTS_USER" => AFFECTS_USER,
            "MOVE_EFFECT_CERTAIN" => CERTAIN,
            name => BUILT_EFFECTS.iter().find(|(n, _)| *n == name)?.1,
        };
    }
    Some(byte)
}

/// Where SetMoveEffect leaves the script.
enum Then {
    /// gBattlescriptCurrInstr++: on with the next command.
    Next,
    /// BattleScriptPush(next) and on to a script that returns.
    Call(&'static str),
    /// On to a script that does not return.
    Goto(&'static str),
}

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
    /// gBattleCommunication[MOVE_EFFECT_BYTE].
    effect: u8,
    /// gEffectBattler.
    eff: usize,
    /// gBattleCommunication[MULTISTRING_CHOOSER].
    chooser: usize,
    /// Whether the foe still moves this turn (GetBattlerTurnOrderNum > gCurrentTurnActionNumber), for flinching.
    foe_moves_later: bool,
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
fn line(b: &Battle, data: &BattleData, text: &str, actor: usize, foe: usize, eff: usize, move_id: &str) -> String {
    let name = |side: usize| {
        let n = b.mons[side].name.to_uppercase();
        if side == 0 { n } else if b.is_wild { format!("Wild {n}") } else { format!("Foe {n}") }
    };
    let move_name = data.move_names.get(move_id).cloned().unwrap_or_else(|| move_id.trim_start_matches("MOVE_").replace('_', " "));
    // gAbilityNames are the constant's words in capitals ("SHIELD DUST").
    let ability = |side: usize| data.abilities.get(usize::from(b.mons[side].ability)).map_or(String::new(), |a| a.trim_start_matches("ABILITY_").replace('_', " "));
    text.replace("{B_ATK_NAME_WITH_PREFIX}", &name(actor))
        .replace("{B_DEF_NAME_WITH_PREFIX}", &name(foe))
        .replace("{B_EFF_NAME_WITH_PREFIX}", &name(eff))
        .replace("{B_ATK_ABILITY}", &ability(actor))
        .replace("{B_DEF_ABILITY}", &ability(foe))
        .replace("{B_EFF_ABILITY}", &ability(eff))
        .replace("{B_CURRENT_MOVE}", &move_name)
        .replace("{B_BUFF2}", &format!("{move_name}!"))
        .replace("\\n", " ")
        .replace("\\l", " ")
        .replace("\\p", " ")
}

/// Shows a FireRed line. One with a placeholder the engine does not fill yet stops the move, named.
fn say(b: &mut Battle, data: &BattleData, id: &str, r: &Run) -> Result<(), String> {
    if let Some(text) = data.strings.get(id) {
        let l = line(b, data, text, r.actor, r.foe, r.eff, &r.move_id);
        if l.contains('{') {
            return Err(format!("{}: the line {id} has a placeholder not built yet: {l}", r.move_id));
        }
        b.log.push(l);
    }
    Ok(())
}

/// SetMoveEffect for the effects M3 has built, in FireRed's order of checks.
fn set_move_effect(b: &mut Battle, r: &mut Run, primary: bool, certain: bool) -> Result<Then, String> {
    let affects_user = r.effect & AFFECTS_USER != 0;
    r.effect &= !AFFECTS_USER;
    r.eff = if affects_user { r.actor } else { r.foe };
    let (e, effect) = (r.eff, r.effect);
    let sure = primary || certain;
    let mon = &b.mons[e];
    let of_type = |t: u8| mon.types.contains(&t);
    if mon.ability == 19 && !primary && effect <= 9 {
        return Ok(Then::Next); // SHIELD DUST
    }
    if b.safeguard_turns[e] != 0 && !primary && effect <= 7 {
        return Ok(Then::Next);
    }
    if mon.hp == 0 || (mon.status2 & (1 << 24) != 0 && !affects_user) {
        return Ok(Then::Next); // fainted, or behind a substitute
    }
    let (status, ability) = (mon.status, mon.ability);
    let changed = match effect {
        2 | 6 if ability == 17 && sure => {
            r.chooser = 0; // B_MSG_ABILITY_PREVENTS_MOVE_STATUS: IMMUNITY
            return Ok(Then::Call("BattleScript_PSNPrevention"));
        }
        2 => !of_type(3) && !of_type(8) && status == 0 && ability != 17,
        3 if ability == 41 && sure => {
            r.chooser = 0; // WATER VEIL
            return Ok(Then::Call("BattleScript_BRNPrevention"));
        }
        3 => !of_type(10) && ability != 41 && status == 0,
        // No weather yet, so never "harsh sunlight".
        4 => !of_type(15) && status == 0 && ability != 40,
        5 if ability == 7 => {
            if sure {
                r.chooser = 0; // LIMBER
                return Ok(Then::Call("BattleScript_PRLZPrevention"));
            }
            false
        }
        5 => status == 0,
        6 if status != 0 => false,
        6 if of_type(3) || of_type(8) => {
            r.out.result |= DOESNT_AFFECT_FOE;
            false
        }
        6 => ability != 17,
        7 => {
            if ability == 20 || mon.status2 & 7 != 0 {
                return Ok(Then::Next); // OWN TEMPO, or confused already
            }
            b.mons[e].status2 |= u32::from(b.rng.next() % 4 + 2);
            return Ok(Then::Call("BattleScript_MoveEffectConfusion"));
        }
        8 => {
            if mon.status2 & (1 << 3) != 0 {
                return Ok(Then::Next);
            }
            if ability == 39 {
                // INNER FOCUS: said only when the flinch was sure.
                return Ok(if sure { Then::Goto("BattleScript_FlinchPrevention") } else { Then::Next });
            }
            if r.foe_moves_later {
                b.mons[e].status2 |= 1 << 3;
            }
            return Ok(Then::Next);
        }
        9 => {
            if status != 0 {
                return Ok(Then::Next);
            }
            // TRI ATTACK: burn, freeze or paralysis, one in three each.
            r.effect = (b.rng.next() % 3 + 3) as u8;
            return set_move_effect(b, r, false, false);
        }
        other => return Err(format!("{}: the move effect {other} is not built yet", r.move_id)),
    };
    if !changed {
        return Ok(Then::Next);
    }
    // Synchronize (MOVEEND_SYNCHRONIZE_TARGET) is not built yet: today's rules have no Synchronize either.
    b.mons[e].status |= 1 << (effect + 1);
    r.chooser = 0; // B_MSG_STATUSED
    Ok(Then::Call(match effect {
        2 => "BattleScript_MoveEffectPoison",
        3 => "BattleScript_MoveEffectBurn",
        4 => "BattleScript_MoveEffectFreeze",
        5 => "BattleScript_MoveEffectParalysis",
        _ => "BattleScript_MoveEffectToxic",
    }))
}

/// Runs the move in `slot` of `actor`'s Pokémon against the other side: its effect's script from start to end.
pub fn run_move(b: &mut Battle, data: &BattleData, actor: usize, slot: usize) -> Result<Outcome, String> {
    run_move_in_turn(b, data, actor, slot, false)
}

/// `run_move`, told whether the foe still moves after it this turn (a flinch only counts then).
pub fn run_move_in_turn(b: &mut Battle, data: &BattleData, actor: usize, slot: usize, foe_moves_later: bool) -> Result<Outcome, String> {
    let move_id = b.mons[actor].moves.get(slot).cloned().ok_or("no move in that slot")?;
    let script = data.script_of(&move_id).ok_or_else(|| format!("{move_id} has no script"))?;
    let pc = *data.labels.get(script).ok_or_else(|| format!("no label {script}"))?;
    let mv = move_of(data, &move_id)?;
    let mut r = Run {
        pc,
        stack: vec![],
        actor,
        foe: 1 - actor,
        move_id,
        mv,
        out: Outcome::default(),
        damage: 0,
        multiplier: 1,
        effect: 0,
        eff: 1 - actor,
        chooser: 0,
        foe_moves_later,
    };
    let mut crit_roll = false;
    // MOVEEND_DEFROST runs once: after its script returns, moveendall goes on past it.
    let mut defrost_checked = false;
    eprintln!("[engine] {} by side {actor} runs {script}", r.move_id);
    for _ in 0..10_000 {
        let Some((op, args)) = data.instructions.get(r.pc).cloned() else { return Err(format!("ran off the scripts at {}", r.pc)) };
        r.pc += 1;
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let jump = |r: &mut Run, label: &str| -> Result<(), String> {
            r.pc = *data.labels.get(label).ok_or_else(|| format!("no label {label}"))?;
            Ok(())
        };
        let then = |r: &mut Run, t: Then| -> Result<(), String> {
            match t {
                Then::Next => Ok(()),
                Then::Call(label) => {
                    r.stack.push(r.pc);
                    jump(r, label)
                }
                Then::Goto(label) => jump(r, label),
            }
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
            "end" | "end2" | "end3" => break,
            "moveendall" => {
                // MOVEEND_DEFROST: a damaging FIRE move thaws a frozen target. The rest of the move's end
                // (Synchronize, items, Rage) is not built yet.
                let t = r.foe;
                if !defrost_checked
                    && b.mons[t].status & (1 << 5) != 0
                    && b.mons[t].hp != 0
                    && r.out.damage != 0
                    && r.out.result & NO_EFFECT == 0
                    && r.mv.move_type == 10
                {
                    defrost_checked = true;
                    b.mons[t].status &= !(1 << 5);
                    r.stack.push(r.pc - 1);
                    jump(&mut r, "BattleScript_DefrostedViaFireMove")?;
                    continue;
                }
                break;
            }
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
                let l = line(b, data, "{B_ATK_NAME_WITH_PREFIX} used\\n{B_BUFF2}", r.actor, r.foe, r.eff, &r.move_id);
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
                    say(b, data, "STRINGID_CRITICALHIT", &r)?;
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
                say(b, data, id, &r)?;
            }
            // M3: the added effects.
            "setmoveeffect" => r.effect = effect_byte(arg(0)).ok_or_else(|| format!("{}: the move effect {} is not built yet", r.move_id, arg(0)))?,
            "seteffectwithchance" => {
                // Cmd_seteffectwithchance: the chance is drawn for every hit that gets here, even one with no
                // effect to give (a plain hit), as FireRed draws it; SERENE GRACE doubles it.
                let mut chance = u16::from(r.mv.secondary_chance);
                if b.mons[actor].ability == 32 {
                    chance *= 2;
                }
                let t = if r.effect & CERTAIN != 0 && r.out.result & NO_EFFECT == 0 {
                    r.effect &= !CERTAIN;
                    set_move_effect(b, &mut r, false, true)?
                } else if b.rng.next() % 100 <= chance && r.effect != 0 && r.out.result & NO_EFFECT == 0 {
                    r.effect &= !CERTAIN;
                    set_move_effect(b, &mut r, false, chance >= 100)?
                } else {
                    Then::Next
                };
                r.effect = 0;
                then(&mut r, t)?;
            }
            "statusanimation" | "chosenstatus2animation" | "updatestatusicon" => {}
            "printstring" => say(b, data, arg(0), &r)?,
            "printfromtable" => {
                let id = data.string_tables.get(arg(0)).and_then(|t| t.get(r.chooser)).ok_or_else(|| format!("no line {} in {}", r.chooser, arg(0)))?.clone();
                say(b, data, &id, &r)?;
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
        // M3: the added effects.
        "setmoveeffect", "statusanimation", "chosenstatus2animation", "updatestatusicon", "printstring", "printfromtable",
    ];
    let Some(start) = data.script_of(move_id).and_then(|s| data.labels.get(s)) else { return false };
    // Follow the script and every label it can reach.
    let mut seen = std::collections::HashSet::new();
    let mut todo = vec![*start];
    while let Some(mut pc) = todo.pop() {
        while seen.insert(pc) {
            let Some((op, args)) = data.instructions.get(pc) else { break };
            if !BUILT.contains(&op.as_str()) || (op == "setmoveeffect" && effect_byte(&args[0]).is_none()) {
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
        if hit {
            // Cmd_seteffectwithchance draws its chance even for a hit with no added effect (M3).
            rng.next();
        }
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

    /// M3: a whole battle of hits with added effects (burn, poison, paralysis, confusion) gives the same HP,
    /// statuses, winner and random draws on both engines (only the lines differ: the new engine prints FireRed's
    /// own). Today's rules draw the chance for these effects as FireRed does; for a plain hit they skip it, which
    /// the new engine does not (see the plain-hit test), so this battle is the one both engines must agree on.
    #[test]
    fn a_battle_of_added_effects_ends_the_same_on_both_engines() {
        let (d, all) = data();
        let _ = DATA.set(all.clone());
        let fight = |on: bool, seed: u32| {
            set_on(on);
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Charmander", 14, &["MOVE_EMBER", "MOVE_CONFUSION"], &all);
            b.mons[1] = mon(&d, "Rattata", 13, &["MOVE_POISON_STING", "MOVE_THUNDER_SHOCK"], &all);
            let (mut turns, mut statused) = (0, false);
            while b.winner.is_none() && turns < 40 {
                b.play(&d, turns % 2).unwrap();
                statused |= b.mons.iter().any(|m| m.status != 0 || m.status2 & 7 != 0);
                turns += 1;
            }
            set_on(false);
            let state = (b.mons[0].hp, b.mons[1].hp, b.mons[0].status, b.mons[1].status, b.mons[0].status2 & 7, b.mons[1].status2 & 7);
            (state, b.winner, b.rng.calls, b.mons[0].pp.clone(), b.mons[1].pp.clone(), turns, statused)
        };
        let mut any = 0;
        for seed in 1..=24 {
            let new = fight(true, seed);
            assert_eq!(new, fight(false, seed), "seed {seed}");
            any += usize::from(new.6);
        }
        assert!(any >= 3, "only {any} of 24 battles gave a status: the test would prove little");
    }

    /// A seed whose first move by side 0 lands with its added effect.
    fn first_seed(d: &battle::Data, all: &BattleData, setup: impl Fn(&mut Battle), done: impl Fn(&Battle, &Outcome) -> bool, foe_moves_later: bool) -> Battle {
        for seed in 1..2000 {
            let mut b = Battle::new(d, seed);
            b.flags = 3;
            setup(&mut b);
            b.log.clear();
            if let Ok(out) = run_move_in_turn(&mut b, all, 0, 0, foe_moves_later) {
                if done(&b, &out) {
                    return b;
                }
            }
        }
        panic!("no seed gave it");
    }

    /// M3: BITE's flinch is set only when the foe has still to move this turn (FireRed's turn-order check), and
    /// a flinch stops that move with its line.
    #[test]
    fn a_flinch_counts_only_against_a_foe_still_to_move() {
        let (d, all) = data();
        let setup = |b: &mut Battle| {
            b.mons[0] = mon(&d, "Charmander", 30, &["MOVE_BITE"], &all);
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
        };
        let b = first_seed(&d, &all, setup, |b, _| b.mons[1].status2 & (1 << 3) != 0, true);
        assert!(b.log.iter().all(|l| !l.contains('{')), "{:?}", b.log);
        // The same seeds with the foe already moved: never a flinch.
        for seed in 1..300 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            setup(&mut b);
            run_move_in_turn(&mut b, &all, 0, 0, false).unwrap();
            assert_eq!(b.mons[1].status2 & (1 << 3), 0, "seed {seed}");
        }
        // In a played turn: a faster BITE that flinches leaves the foe without its move. Today's battles know
        // 52 moves and no flinching one, so BITE is added to this test's copy (M4 plays from the whole data).
        let mut d = d;
        d.moves.insert("MOVE_BITE".into(), move_of(&all, "MOVE_BITE").unwrap());
        let _ = DATA.set(all.clone());
        set_on(true);
        let mut seen = false;
        for seed in 1..400 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            // A foe that survives the BITE (a fainted foe gets no flinch), and BITE first.
            b.mons[0] = mon(&d, "Charmander", 20, &["MOVE_BITE"], &all);
            b.mons[1] = mon(&d, "Rattata", 40, &["MOVE_TACKLE"], &all);
            b.mons[0].stats[3] = 999; // Speed
            b.play(&d, 0).unwrap();
            if b.log.iter().any(|l| l.ends_with("flinched!")) {
                assert!(!b.log.iter().any(|l| l.contains("used TACKLE")), "{:?}", b.log);
                assert_eq!(b.mons[1].status2 & (1 << 3), 0, "a flinch is used up");
                seen = true;
                break;
            }
        }
        set_on(false);
        assert!(seen, "no flinch in 400 seeds");
    }

    /// M3: a sure effect stopped by an ability says so with FireRed's line (ZAP CANNON's paralysis on LIMBER),
    /// and the ability's name is FireRed's.
    #[test]
    fn a_sure_effect_stopped_by_an_ability_says_which() {
        let (d, all) = data();
        let b = first_seed(
            &d,
            &all,
            |b| {
                // A foe strong enough to stay standing (a fainted foe gets no effect at all).
                b.mons[0] = mon(&d, "Pikachu", 8, &["MOVE_ZAP_CANNON"], &all);
                b.mons[1] = mon(&d, "Rattata", 50, &["MOVE_TACKLE"], &all);
                b.mons[1].ability = 7; // LIMBER
            },
            |_, out| out.hit,
            true,
        );
        assert_eq!(b.mons[1].status, 0);
        assert!(b.log.iter().any(|l| l.ends_with("'s LIMBER prevents paralysis!")), "{:?}", b.log);
    }

    /// M3: a burn from EMBER shows FireRed's line; a FIRE hit thaws a frozen foe (MOVEEND_DEFROST).
    #[test]
    fn ember_burns_and_thaws_with_firered_s_lines() {
        let (d, all) = data();
        let setup = |b: &mut Battle| {
            b.mons[0] = mon(&d, "Charmander", 20, &["MOVE_EMBER"], &all);
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
        };
        let b = first_seed(&d, &all, setup, |b, _| b.mons[1].status == 1 << 4, true);
        assert!(b.log.iter().any(|l| l.ends_with(" RATTATA was burned!")), "{:?}", b.log);
        let b = first_seed(
            &d,
            &all,
            |b| {
                setup(b);
                b.mons[1].status = 1 << 5;
            },
            |_, out| out.hit,
            true,
        );
        assert_eq!(b.mons[1].status, 0, "thawed");
        assert!(b.log.iter().any(|l| l.ends_with(" RATTATA was defrosted!")), "{:?}", b.log);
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
        println!("M3: {count} of 354 moves run on the new engine");
        assert!(count >= 90, "{count} moves run on the new engine");
    }
}

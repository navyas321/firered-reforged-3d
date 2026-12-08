//! The new battle engine (BL-3039 M2, design BATTLE-every-move-in-one-go.md EM-1, EM-2): a move runs FireRed's
//! own battle script, command by command, from `battle_all.json`. The commands call the rules already checked
//! against values produced from the original C (accuracy and critical hit, damage, the type chart), in the order
//! the script asks for them, so the random numbers are drawn as FireRed draws them.
//!
//! M2 builds the plain damaging move's path (BattleScript_EffectHit and the miss path). M3 adds the added
//! effects a hit can have (setmoveeffect, seteffectwithchance and SetMoveEffect): poison, burn, freeze,
//! paralysis, bad poison, confusion, flinching and TRI ATTACK's pick, with their lines; and stat changes
//! (setstatchanger, statbuffchange, ChangeStatBuffs), from a move (GROWL) or as a hit's added effect; and
//! status moves (seteffectprimary: SING, THUNDER WAVE, POISON POWDER, SUPERSONIC, TOXIC) with their checks in
//! the scripts' order; recoil (TAKE DOWN, DOUBLE-EDGE) and healing half the HP (RECOVER); moves that hit two
//! to five times (setmultihitcounter, decrementmultihit), with a critical roll each hit. Of
//! the move's end (Cmd_moveend's cases) only MOVEEND_DEFROST is built; the others change nothing yet (no Rage,
//! Synchronize, contact abilities or held items in a battle so far). A command not built yet
//! stops the move with an error naming it, so how far the engine has got is never guessed. Behind a hidden
//! switch until M4: today's battles still run `Battle::play`. The battle's names stay as they are (`mons`, `log`,
//! `used`, `winner`, design note M0 part 2), so the screens read the new engine unchanged.
use crate::battle::{self, Battle};
use crate::battle_data::BattleData;
use crate::show::{self, AttackClass, Effect, ShowEvent};

/// The whole battle data the engine runs on, once loaded (E-1d, D-370: every battle is the engine's; there is no
/// switch). The game gives it at start (`enable`, from battle_all.json beside world.json); without that, as in the
/// tests, it is read once from data/battle_all.json.
static DATA: std::sync::OnceLock<Option<BattleData>> = std::sync::OnceLock::new();

/// Gives the engine its data (the game, at start; the comparison runner, a case's). The first data given stays.
pub fn enable(data: BattleData) {
    let _ = DATA.set(Some(data));
}
fn loaded() -> Option<&'static BattleData> {
    // The tests read the imported data from the one data set the build was made with (T3); the game reads its own data folder.
    #[cfg(test)]
    let path = crate::game_data("battle_all.json");
    #[cfg(not(test))]
    let path = crate::data_file(&std::env::current_exe().ok().and_then(|e| e.parent().map(std::path::Path::to_path_buf)).unwrap_or_default(), "battle_all.json");
    DATA.get_or_init(|| BattleData::load(&path).ok()).as_ref()
}
/// The same data with Modern's numbers (BattleData::with_modern_numbers), made the first time a battle under the
/// Modern rules asks for it; Err when Modern's table lacks something (the battle screen shows it: modern_error).
static MODERN: std::sync::OnceLock<Result<BattleData, String>> = std::sync::OnceLock::new();
/// E-2 (D-308 point 2): the battle being played is under the Modern rules (its save's MODERN BATTLES row); set where
/// each battle starts (`set_modern`). One battle is played at a time, so one switch is the battle's.
static MODERN_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The engine's data: Modern's numbers in a battle under the Modern rules, else FireRed's. None only when it could
/// not be loaded (the game stops at start then; a battle says so).
pub fn active() -> Option<&'static BattleData> {
    // A test's own data for its own thread (a script broken on purpose), over the loaded one.
    #[cfg(test)]
    if let Some(own) = TEST_DATA.with(std::cell::Cell::get) {
        return Some(own);
    }
    let data = loaded()?;
    let modern = TEST_MODERN.with(|t| t.get()).unwrap_or_else(|| MODERN_ON.load(std::sync::atomic::Ordering::Relaxed));
    if !modern {
        return Some(data);
    }
    Some(MODERN.get_or_init(|| data.with_modern_numbers()).as_ref().unwrap_or(data))
}
/// E-2b (D-360): why the engine cannot play Modern's numbers, when it cannot (its data loaded and Modern's table
/// lacking something); the battle screen shows it and plays the battle as FireRed's whole. None when it can, or when
/// the engine has no data.
pub fn modern_error() -> Option<String> {
    let data = loaded()?;
    MODERN.get_or_init(|| data.with_modern_numbers()).as_ref().err().cloned()
}
/// Where a battle starts: whether it is played under the Modern rules (its numbers among them). In tests, for the
/// test's own thread only, so tests running side by side never see each other's.
pub fn set_modern(modern: bool) {
    #[cfg(test)]
    TEST_MODERN.with(|t| t.set(Some(modern)));
    #[cfg(not(test))]
    MODERN_ON.store(modern, std::sync::atomic::Ordering::Relaxed);
}
#[cfg(test)]
thread_local! {
    /// This thread's own battle data, over the loaded one (tests).
    static TEST_DATA: std::cell::Cell<Option<&'static BattleData>> = const { std::cell::Cell::new(None) };
}
thread_local! {
    /// This thread's own Modern switch, over the global one (tests).
    static TEST_MODERN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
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
/// MOVE_UNAVAILABLE (0xFFFF): a gLastMoves / gLastLandedMoves entry for a turn that did not count as a move.
pub const MOVE_UNAVAILABLE: &str = "MOVE_UNAVAILABLE";
pub const MISSED: u8 = 1 << 0;
pub const SUPER_EFFECTIVE: u8 = 1 << 1;
pub const NOT_VERY_EFFECTIVE: u8 = 1 << 2;
pub const DOESNT_AFFECT_FOE: u8 = 1 << 3;
pub const ONE_HIT_KO: u8 = 1 << 4;
pub const FAILED: u8 = 1 << 5;
pub const FOE_ENDURED: u8 = 1 << 6;
/// MOVE_RESULT_FOE_HUNG_ON: FOCUS BAND held the target at 1 HP.
pub const FOE_HUNG_ON: u8 = 1 << 7;
/// resultmessage's mark for FOCUS BAND's script (not a string id).
const FOCUS_BAND: &str = "FOCUS_BAND";
/// MOVE_RESULT_NO_EFFECT.
pub const NO_EFFECT: u8 = MISSED | DOESNT_AFFECT_FOE | FAILED;

/// FireRed's move effects a hit can carry (include/constants/battle.h), as far as M3 has built them.
const BUILT_EFFECTS: &[(&str, u8)] = &[
    ("MOVE_EFFECT_STEAL_ITEM", 31),
    ("MOVE_EFFECT_PAYDAY", 11),
    ("MOVE_EFFECT_KNOCK_OFF", 54),
    ("MOVE_EFFECT_REMOVE_PARALYSIS", 36),
    ("MOVE_EFFECT_PREVENT_ESCAPE", 32),
    ("MOVE_EFFECT_NIGHTMARE", 33),
    ("MOVE_EFFECT_SLEEP", 1),
    ("MOVE_EFFECT_POISON", 2),
    ("MOVE_EFFECT_BURN", 3),
    ("MOVE_EFFECT_FREEZE", 4),
    ("MOVE_EFFECT_PARALYSIS", 5),
    ("MOVE_EFFECT_TOXIC", 6),
    ("MOVE_EFFECT_CONFUSION", 7),
    ("MOVE_EFFECT_FLINCH", 8),
    ("MOVE_EFFECT_TRI_ATTACK", 9),
    ("MOVE_EFFECT_RECOIL_25", 14),
    ("MOVE_EFFECT_RECOIL_33", 38),
    ("MOVE_EFFECT_CHARGING", 12),
    ("MOVE_EFFECT_UPROAR", 10),
    ("MOVE_EFFECT_WRAP", 13),
    ("MOVE_EFFECT_THRASH", 53),
    ("MOVE_EFFECT_RECHARGE", 29),
    ("MOVE_EFFECT_ALL_STATS_UP", 34),
    ("MOVE_EFFECT_SP_ATK_TWO_DOWN", 59),
    ("MOVE_EFFECT_ATK_DEF_DOWN", 37),
    ("MOVE_EFFECT_RAPIDSPIN", 35),
    // E-1b: RAGE (SetMoveEffect 2606-2608: the user rages).
    ("MOVE_EFFECT_RAGE", 30),
];

/// gBattleWeather's groups (include/constants/battle.h).
pub const WEATHER_RAIN: u16 = 0b111;
pub const WEATHER_SANDSTORM: u16 = 0b11 << 3;
pub const WEATHER_SUN: u16 = 0b11 << 5;
pub const WEATHER_HAIL: u16 = 1 << 7;

/// DEFENDER_IS_PROTECTED: the target used PROTECT or DETECT this turn and the move has FLAG_PROTECT_AFFECTED.
fn protected_from(b: &Battle, data: &BattleData, r: &Run) -> bool {
    b.protected[r.foe] && data.moves.get(&r.move_id).is_some_and(|m| m.flags.iter().any(|f| f == "FLAG_PROTECT_AFFECTED"))
}

/// The end of Cmd_adjustnormaldamage, adjustnormaldamage2 (no FALSE SWIPE check) and adjustsetdamage: a hit that
/// would faint the target leaves it 1 HP for FALSE SWIPE or ENDURE (MOVE_RESULT_FOE_ENDURED), not behind a
/// substitute. A target's built FOCUS BAND draws Random() % 100 first, only for a holder and even behind a substitute
/// (battle_script_commands.c 1596-1613), and holds it at 1 HP below its param (MOVE_RESULT_FOE_HUNG_ON, ENDURE first).
fn hang_on(b: &mut Battle, data: &BattleData, r: &mut Run, false_swipe: bool) {
    // AB-1, STURDY's today's form (data/abilities.ts 4674-4690, onDamage at priority -30): a hit that would faint a holder
    // at its full HP leaves it 1 HP. It runs after ENDURE (-10) and before FOCUS BAND (-40, items.ts 2271): the band's
    // draw is still made (it is drawn before its damage test) and the STURDY line is the one said. It changes only the hit taken at full HP: the line is said (`sturdy_line`) and a multi-hit
    // move goes on, its next hit taken at 1 HP (FireRed's FOE_ENDURED stops the whole loop, battle_scripts_1.s 639).
    // FireRed's STURDY only stops a one-hit KO move (Cmd_tryKO).
    let false_swiped = false_swipe && r.mv.effect == "EFFECT_FALSE_SWIPE";
    let sturdy = b.modern_abilities && b.mons[r.foe].ability == 5 && b.mons[r.foe].hp == b.mons[r.foe].stats[0] && !b.endured[r.foe] && !false_swiped;
    let band = built_held(b, data, r.foe).filter(|h| crate::engine_items::holds_focus_band(Some(h)));
    let banded = band.is_some_and(|h| crate::engine_items::focus_band(&h, b.rng.next() % 100));
    let t = &b.mons[r.foe];
    if (t.status2 & (1 << 24) == 0 || r.bypass_sub)
        && (false_swiped || b.endured[r.foe] || banded || sturdy)
        && i64::from(t.hp) <= r.damage
    {
        r.damage = i64::from(t.hp) - 1;
        if b.endured[r.foe] {
            r.out.result |= FOE_ENDURED;
        } else if sturdy {
            r.sturdy_line = true;
            record_ability(b, r.foe, 5);
        } else if banded {
            r.out.result |= FOE_HUNG_ON;
        }
    }
}

/// STATUS3_ALWAYS_HITS on the target and gDisableStructs[target].battlerWithSureHit == gBattlerAttacker, as every
/// reader tests it (battle_script_commands.c 960, 1022, 7137-7150).
fn sure_hit(b: &Battle, r: &Run) -> bool {
    b.mons[r.foe].status3 & (0b11 << 3) != 0 && b.sure_hit_by[r.foe] == Some(r.actor)
}

/// STATUS3_ROOTED (include/constants/battle.h).
const STATUS3_ROOTED: u32 = 1 << 10;
/// STATUS3_GRUDGE (include/constants/battle.h): GRUDGE's user, until it moves again.
const STATUS3_GRUDGE: u32 = 1 << 14;
/// STATUS3_YAWN (bits 11-12: the turns left before the drowsy one falls asleep) and STATUS3_YAWN_TURN(1).
const STATUS3_YAWN: u32 = 0b11 << 11;
const STATUS3_YAWN_TURN: u32 = 1 << 11;
/// STATUS3_MUDSPORT and STATUS3_WATERSPORT (include/constants/battle.h).
const STATUS3_MUDSPORT: u32 = 1 << 16;
const STATUS3_WATERSPORT: u32 = 1 << 17;
/// STATUS2_FORESIGHT (include/constants/battle.h).
const STATUS2_FORESIGHT: u32 = 1 << 29;
const STATUS2_DESTINY_BOND: u32 = 1 << 25;
const STATUS2_TORMENT: u32 = 1 << 31;
/// TYPE_FORESIGHT in gTypeEffectiveness: the entries after it are skipped for a target under FORESIGHT.
const FORESIGHT: u8 = 0xFE;
/// gTypeEffectiveness in its order from FireRed's data (tools/import_battle_all.py reads it from battle_main.c):
/// attacking type, defending type, multiplier (0, 5, 10, 20), the TYPE_FORESIGHT marker as FORESIGHT.
fn type_table(data: &BattleData) -> Result<Vec<(u8, u8, u8)>, String> {
    if data.type_effectiveness.is_empty() {
        return Err("no gTypeEffectiveness in the battle data".into());
    }
    data.type_effectiveness
        .iter()
        .map(|[a, d, m]| {
            let ty = |t: &str| if t == "TYPE_FORESIGHT" { Ok(FORESIGHT) } else { battle::type_value(t) };
            let mul = match m.as_str() {
                "TYPE_MUL_NO_EFFECT" => 0,
                "TYPE_MUL_NOT_EFFECTIVE" => 5,
                "TYPE_MUL_NORMAL" => 10,
                "TYPE_MUL_SUPER_EFFECTIVE" => 20,
                other => return Err(format!("type multiplier {other}")),
            };
            Ok((ty(a)?, ty(d)?, mul))
        })
        .collect()
}

/// ModulateDmgByType (battle_script_commands.c 1240-1272): the damage times the multiplier / 10 (at least 1 unless
/// x0), and the result flags (super and not very effective cancel each other; only for a move with power and
/// no "no effect" yet).
fn modulate(damage: &mut i64, result: &mut u8, mul: u8, power: u32) {
    *damage = *damage * i64::from(mul) / 10;
    if *damage == 0 && mul != 0 {
        *damage = 1;
    }
    match mul {
        0 => {
            *result |= DOESNT_AFFECT_FOE;
            *result &= !(NOT_VERY_EFFECTIVE | SUPER_EFFECTIVE);
        }
        5 if power != 0 && *result & NO_EFFECT == 0 => {
            if *result & SUPER_EFFECTIVE != 0 {
                *result &= !SUPER_EFFECTIVE;
            } else {
                *result |= NOT_VERY_EFFECTIVE;
            }
        }
        20 if power != 0 && *result & NO_EFFECT == 0 => {
            if *result & NOT_VERY_EFFECTIVE != 0 {
                *result &= !NOT_VERY_EFFECTIVE;
            } else {
                *result |= SUPER_EFFECTIVE;
            }
        }
        _ => {}
    }
}

/// AttacksThisTurn (battle_script_commands.c 7846-7863) == 2: not a charging turn of a two-turn move (SOLAR BEAM in sun attacks at once).
fn attacks_this_turn(b: &Battle, data: &BattleData, r: &Run) -> bool {
    let effect = data.moves.get(&r.move_id).map_or("", |m| m.effect.as_str());
    if effect == "EFFECT_SOLAR_BEAM" && b.weather & WEATHER_SUN != 0 {
        return true;
    }
    let two_turn = matches!(effect, "EFFECT_SKULL_BASH" | "EFFECT_RAZOR_WIND" | "EFFECT_SKY_ATTACK" | "EFFECT_SOLAR_BEAM" | "EFFECT_SEMI_INVULNERABLE" | "EFFECT_BIDE");
    !(two_turn && r.hit_marker & hit_marker_bit("HITMARKER_CHARGING").unwrap_or(0) != 0)
}

/// Cmd_typecalc's walk over gTypeEffectiveness for a move of `move_type` against `types` (the second only when it
/// differs), stopping at TYPE_FORESIGHT for a target under FORESIGHT.
fn type_walk(table: &[(u8, u8, u8)], mut damage: i64, mut result: u8, move_type: u8, types: [u8; 2], foresight: bool, power: u32) -> (i64, u8) {
    for &(atk, def, mul) in table {
        if atk == FORESIGHT {
            if foresight {
                break;
            }
            continue;
        }
        if atk == move_type {
            if def == types[0] {
                modulate(&mut damage, &mut result, mul, power);
            }
            if def == types[1] && types[0] != types[1] {
                modulate(&mut damage, &mut result, mul, power);
            }
        }
    }
    (damage, result)
}

/// A B_WEATHER_* name a script tests.
fn weather_bits(name: &str) -> Option<u16> {
    Some(match name {
        "B_WEATHER_RAIN" => WEATHER_RAIN,
        "B_WEATHER_SANDSTORM" => WEATHER_SANDSTORM,
        "B_WEATHER_SUN" => WEATHER_SUN,
        "B_WEATHER_HAIL" => WEATHER_HAIL,
        _ => return None,
    })
}

/// WEATHER_HAS_EFFECT: no CLOUD NINE (13) or AIR LOCK (77) on the field (ABILITYEFFECT_CHECK_ON_FIELD: a battler
/// with HP).
pub fn weather_has_effect(b: &Battle) -> bool {
    !b.mons.iter().any(|m| m.hp != 0 && matches!(m.ability, 13 | 77))
}

/// WEATHER_HAS_EFFECT2, the damage's check: ABILITYEFFECT_FIELD_SPORT finds CLOUD NINE or AIR LOCK on any
/// battler, fainted or not (battle_util.c 2342-2350), where WEATHER_HAS_EFFECT asks for HP.
pub fn weather_has_effect2(b: &Battle) -> bool {
    !b.mons.iter().any(|m| matches!(m.ability, 13 | 77))
}

/// sStatusFlagsForMoveEffects for the effects built so far: (status1, status2) bits.
fn status_flags(effect: u8) -> Option<(u32, u32)> {
    Some(match effect {
        1 => (7, 0),
        2..=6 => (1 << (effect + 1), 0),
        7 => (0, 7),
        8 => (0, 1 << 3),
        12 => (0, 1 << 12),
        10 => (0, 0x70),
        29 => (0, 1 << 22),
        30 => (0, 1 << 23), // STATUS2_RAGE (RAGE's miss clears it, BattleScript_RageMiss)
        53 => (0, 0b11 << 10),
        _ => return None,
    })
}
/// CancelMultiTurnMoves (battle_util.c 203 to 214): the locked move, rampage, uproar and bide; the ROLLOUT timer
/// and the FURY CUTTER counter (M4 note 16). Nobody can be semi-invulnerable yet (FLY, DIG, DIVE, BOUNCE).
fn cancel_multi(b: &mut Battle, side: usize) {
    b.mons[side].status2 &= !((1 << 12) | (0b11 << 10) | 0x70 | (0b11 << 8));
    b.mons[side].status3 &= !battle::SEMI_INVULNERABLE;
    b.rollout_timer[side] = 0;
    b.fury_cutter[side] = 0;
}

/// Cmd_rolloutdamagecalculation's power: doubled for each hit already made in the five (timer counts down from
/// 5), doubled again after DEFENSE CURL.
pub fn rollout_power(base: u16, timer: u8, curl: bool) -> u16 {
    let mut power = u32::from(base);
    for _ in 1..(5 - u32::from(timer)) {
        power *= 2;
    }
    if curl {
        power *= 2;
    }
    power.min(u32::from(u16::MAX)) as u16
}

/// Cmd_furycuttercalc's power: doubled for each hit after the first, the counter stopping at 5.
pub fn fury_cutter_power(base: u16, counter: u8) -> u16 {
    let mut power = u32::from(base);
    for _ in 1..u32::from(counter) {
        power *= 2;
    }
    power.min(u32::from(u16::MAX)) as u16
}
const AFFECTS_USER: u8 = 1 << 6;
const CERTAIN: u8 = 1 << 7;
/// statbuffchange's flags (include/constants/battle_script_commands.h).
const ALLOW_PTR: u8 = 1 << 0;
const NOT_PROTECT_AFFECTED: u8 = 1 << 5;
/// The stat-changing move effects: +1, -1, +2 and -2 for ATTACK to evasion, from these numbers.
const STAT_EFFECTS: [(&str, u8); 4] = [("PLUS_1", 15), ("MINUS_1", 22), ("PLUS_2", 39), ("MINUS_2", 46)];
const STAT_WORDS: [&str; 7] = ["ATK", "DEF", "SPD", "SP_ATK", "SP_DEF", "ACC", "EVS"];
/// gStatNamesTable.
const STAT_NAMES: [&str; 8] = ["HP", "ATTACK", "DEFENSE", "SPEED", "SP. ATK", "SP. DEF", "accuracy", "evasiveness"];
/// A stat-changing move effect as (stat id, change).
fn stat_effect(effect: u8) -> Option<(u8, i8)> {
    STAT_EFFECTS.iter().find_map(|&(_, first)| {
        let i = effect.checked_sub(first).filter(|i| *i < 7)?;
        let change = match first {
            15 => 1,
            22 => -1,
            39 => 2,
            _ => -2,
        };
        Some((i + 1, change))
    })
}

/// A setmoveeffect argument ("MOVE_EFFECT_BURN", or with "| MOVE_EFFECT_AFFECTS_USER | MOVE_EFFECT_CERTAIN") as
/// FireRed's byte, if its effect is built.
fn effect_byte(arg: &str) -> Option<u8> {
    if arg == "0" {
        return Some(0); // setmoveeffect 0: no effect (RAGE's script, after seteffectprimary)
    }
    let mut byte = 0;
    for part in arg.split('|').map(str::trim) {
        byte |= match part {
            "MOVE_EFFECT_AFFECTS_USER" => AFFECTS_USER,
            "MOVE_EFFECT_CERTAIN" => CERTAIN,
            name => match BUILT_EFFECTS.iter().find(|(n, _)| *n == name) {
                Some(&(_, byte)) => byte,
                None => {
                    let rest = name.strip_prefix("MOVE_EFFECT_")?;
                    let (stat, change) = STAT_WORDS.iter().enumerate().find_map(|(i, w)| Some((i as u8, rest.strip_prefix(w)?.strip_prefix('_')?)))?;
                    STAT_EFFECTS.iter().find(|(c, _)| *c == change)?.1 + stat
                }
            },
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
    /// BattleScriptPush(a label) and on to a script that returns there (ChangeStatBuffs's ability lines).
    PushGoto(String, &'static str),
    /// On to a label named in the script.
    Jump(String),
    /// BattleScriptPushCursor: the command now running (attackcanceler) again after the script returns.
    CursorCall(&'static str),
}

/// A statbuffchange flags argument ("MOVE_EFFECT_AFFECTS_USER | STAT_CHANGE_ALLOW_PTR") as its byte.
fn stat_flags(arg: &str) -> Option<u8> {
    arg.split('|').map(str::trim).try_fold(0, |byte, part| {
        Some(
            byte | match part {
                "MOVE_EFFECT_AFFECTS_USER" => AFFECTS_USER,
                "MOVE_EFFECT_CERTAIN" => CERTAIN,
                "STAT_CHANGE_ALLOW_PTR" => ALLOW_PTR,
                "STAT_CHANGE_NOT_PROTECT_AFFECTED" => NOT_PROTECT_AFFECTED,
                _ => return None,
            },
        )
    })
}

/// A setstatchanger stat ("STAT_ATK") as FireRed's id.
fn stat_id(arg: &str) -> Option<u8> {
    ["STAT_HP", "STAT_ATK", "STAT_DEF", "STAT_SPEED", "STAT_SPATK", "STAT_SPDEF", "STAT_ACC", "STAT_EVASION"].iter().position(|s| *s == arg).map(|i| i as u8)
}

/// A stat stage value in a script: MIN_STAT_STAGE, DEFAULT_STAT_STAGE, MAX_STAT_STAGE or a number.
fn stage_value(arg: &str) -> Option<usize> {
    match arg {
        "MIN_STAT_STAGE" => Some(0),
        "DEFAULT_STAT_STAGE" => Some(6),
        "MAX_STAT_STAGE" => Some(12),
        n => n.parse().ok(),
    }
}

/// A jumpifbyte value on the multistring chooser: a number or the stat lines' B_MSG names.
fn chooser_value(arg: &str) -> Option<usize> {
    match arg {
        "FALSE" => Some(0),
        "TRUE" => Some(1),
        "B_MSG_STAT_WONT_INCREASE" | "B_MSG_STAT_WONT_DECREASE" => Some(2),
        "B_MSG_STAT_ROSE_EMPTY" | "B_MSG_STAT_FELL_EMPTY" => Some(3),
        "B_MSG_RAIN_STOPPED" => Some(2),
        "B_MSG_ABSORB" | "B_MSG_ABILITY_PREVENTS_MOVE_STATUS" => Some(0),
        "B_MSG_ABSORB_OOZE" => Some(1),
        "B_MSG_STAT_ROSE_ITEM" => Some(4),
        // E-1b: gStatDownStringIds' (MEMENTO) and gPartyStatusHealStringIds' (HEAL BELL, AROMATHERAPY) indexes.
        "B_MSG_ATTACKER_STAT_FELL" | "B_MSG_BELL" => Some(0),
        "B_MSG_DEFENDER_STAT_FELL" | "B_MSG_BELL_SOUNDPROOF_ATTACKER" => Some(1),
        "B_MSG_BELL_SOUNDPROOF_PARTNER" => Some(2),
        "B_MSG_BELL_BOTH_SOUNDPROOF" => Some(3),
        "B_MSG_SOOTHING_AROMA" => Some(4),
        // E-1b SUBSTITUTE (battle_string_ids.h 514-515).
        "B_MSG_SET_SUBSTITUTE" => Some(0),
        "B_MSG_SUBSTITUTE_FAILED" => Some(1),
        // battle_string_ids.h 525-526: the future attack's own line and hit (BattleScript_MonTookFutureAttack).
        "B_MSG_FUTURE_SIGHT" => Some(0),
        "B_MSG_DOOM_DESIRE" => Some(1),
        n => n.parse().ok(),
    }
}

/// sFlailHpScaleToPowerTable (battle_script_commands.c 731) at GetScaledHPFraction(hp, most, 48).
pub fn flail_power(hp: u16, most: u16) -> u16 {
    let mut fraction = (u32::from(hp) * 48 / u32::from(most.max(1))) as u8;
    if fraction == 0 && hp > 0 {
        fraction = 1;
    }
    const TABLE: [(u8, u16); 6] = [(1, 200), (4, 150), (9, 100), (16, 80), (32, 40), (48, 20)];
    TABLE.iter().find(|(at, _)| fraction <= *at).map_or(20, |(_, power)| *power)
}

/// Cmd_hiddenpowercalc (battle_script_commands.c 8503-8529): the power and the type from the IVs, read in the
/// source's order HP, ATTACK, DEFENSE, SPEED, SP. ATK, SP. DEF (Mon.ivs's order, the stats' order).
pub fn hidden_power(iv: [u16; 6]) -> (u16, u8) {
    let bits = |n: u16| iv.iter().enumerate().fold(0u32, |all, (i, v)| all | (u32::from((v >> n) & 1) << i));
    let power = (40 * bits(1) / 63 + 30) as u16;
    let mut ty = (15 * bits(0) / 63 + 1) as u8;
    if ty >= 9 {
        ty += 1; // past TYPE_MYSTERY
    }
    (power, ty)
}

/// D-222: the abilities built whole, each with every place FireRed's battle code reads it (the decision
/// scripts' reads come with "M3 AI"). A battle in which a Pokémon in battle has an ability not on this list still runs on
/// the engine, with that ability doing nothing (abilities_whole says it; only the sweeps and roam::battle_ready read it).
pub const ABILITIES_WHOLE: &[(u8, &str)] = &[
    (0, "ABILITY_NONE"),
    (3, "SPEED BOOST: battle_util.c 1857 (end of the turn)"),
    (5, "STURDY: battle_script_commands.c 7127 (tryKO); today's form (AB-1): also a hit that would faint it from its full HP leaves 1 HP (hang_on; data/abilities.ts 4674-4690)"),
    (8, "SAND VEIL: battle_script_commands.c 1071 (accuracy), 7235 (weatherdamage)"),
    (19, "SHIELD DUST: battle_script_commands.c 2132 (SetMoveEffect), 6753 (ChangeStatBuffs)"),
    (33, "SWIFT SWIM: battle_main.c 3411, 3416 (GetWhoStrikesFirst)"),
    (34, "CHLOROPHYLL: battle_main.c 3412, 3417 (GetWhoStrikesFirst)"),
    (35, "ILLUMINATE: no battle read (wild_encounter.c only); today's form (AB-1): its holder's accuracy is not lowered by a foe (change_stat_buffs) and its moves ignore the target's evasion (accuracycheck), data/abilities.ts 2038-2052"),
    (39, "INNER FOCUS: battle_script_commands.c 2420 (SetMoveEffect's flinch)"),
    (44, "RAIN DISH: battle_util.c 1822 (end of the turn)"),
    (51, "KEEN EYE: battle_script_commands.c 3990 (the stat animation's count), 6727 (ChangeStatBuffs); today's form (AB-1): its holder's moves also ignore the target's evasion (accuracycheck), data/abilities.ts 2261-2278"),
    (65, "OVERGROW: pokemon.c 2496 (CalculateBaseDamage)"),
    (66, "BLAZE: pokemon.c 2498 (CalculateBaseDamage)"),
    (67, "TORRENT: pokemon.c 2500 (CalculateBaseDamage)"),
    (68, "SWARM: pokemon.c 2502 (CalculateBaseDamage)"),
    (69, "ROCK HEAD: battle_scripts_1.s 3901 (the recoil script's jumpifability)"),
    (75, "SHELL ARMOR: battle_script_commands.c 1196 (critcalc)"),
    (61, "SHED SKIN: battle_util.c 1835 (end of the turn)"),
    (14, "COMPOUND EYES: battle_script_commands.c 1069 (accuracycheck)"),
    (62, "GUTS: pokemon.c 2488 (the ATTACK), 2540 (no burn halving)"),
    (72, "VITAL SPIRIT: battle_script_commands.c 2168 (SetMoveEffect), 6555 (jumpifcantmakeasleep), battle_util.c 2114 (moveend's cure); 1037 is YAWN's end of the turn and battle_scripts_1.s 2450 its script's jumpifability (both built with YAWN, engine tail), 3219 is IsMonDisobedient (only a traded Pokemon disobeys, 3156: built, disobedience() in the attackcanceler)"),
    (22, "INTIMIDATE: battle_util.c 1775 (ON_SWITCHIN), 2220 (INTIMIDATE1, the battle's start), 2291 (INTIMIDATE2, a switch-in); 1699 is the Pokemon Tower GHOST battle's stop (not built)"),
    (56, "CUTE CHARM: battle_util.c 2065 (ABILITYEFFECT_ON_DAMAGE), with the love it gives at CANCELLER_IN_LOVE (1463); today's form (AB-1): 3 in 10, on_damage_ability_today, data/abilities.ts 798-808"),
    (28, "SYNCHRONIZE: battle_util.c 2186 (MOVEEND_SYNCHRONIZE_TARGET), 2202 (MOVEEND_SYNCHRONIZE_ATTACKER); SetMoveEffect's marker 2376-2386; today's form (AB-1): a bad poison is passed on as a bad poison, data/abilities.ts 4859-4866"),
    (30, "NATURAL CURE: battle_script_commands.c 9203 (switchoutabilities), done by Battle::switch_out_abilities for the switch action (BattleScript_DoSwitchOut) and SHIFT (BattleScript_FaintedMonTryChoose); the command is not in the engine, so BATON PASS (BattleScript_EffectBatonPass) and ROAR / WHIRLWIND (BattleScript_SuccessForceOut) each bring it when built; battle_ai_switch_items.c 149 is the trainers' switching, not built (no trainer switches yet)"),
    (50, "RUN AWAY: battle_main.c 3015 (IsRunningFromBattleImpossible), 4246 (TryRunFromBattle)"),
    (9, "STATIC: battle_util.c 2035 (ABILITYEFFECT_ON_DAMAGE); today's form (AB-1): 3 in 10, on_damage_ability_today, data/abilities.ts 4537-4545"),
    (27, "EFFECT SPORE: battle_util.c 1997 (ABILITYEFFECT_ON_DAMAGE); today's form (AB-1): random(100), 11 sleep, 10 paralysis, 9 poison, none to a GRASS user, on_damage_ability_today, data/abilities.ts 1161-1175"),
    (38, "POISON POINT: battle_util.c 2020 (ABILITYEFFECT_ON_DAMAGE); today's form (AB-1): 3 in 10, on_damage_ability_today, data/abilities.ts 3345-3353"),
    (49, "FLAME BODY: battle_util.c 2050 (ABILITYEFFECT_ON_DAMAGE); today's form (AB-1): 3 in 10, on_damage_ability_today, data/abilities.ts 1317-1325"),
    // D-376, batch 1 (the kinds of Route 3 to Route 4's story: KOFFING, VOLTORB, GRIMER, MAGNEMITE).
    (26, "LEVITATE: battle_script_commands.c 1294, 4352 (typecalc, typecalc2), 1102 and 1356 (an accuracy miss's ground line), 4974 (switchineffects: no SPIKES); battle_main.c 3029, 3205 (ARENA TRAP does not hold it)"),
    (43, "SOUNDPROOF: battle_util.c 1874-1890 (ABILITYEFFECT_MOVES_BLOCK after the canceller, battle_script_commands.c 836), 910 and battle_script_commands.c 2154, 6525 (no UPROAR wakes it or keeps it up), 8012-8060 (HEAL BELL), 8141 (PERISH SONG); the POKe FLUTE's checks (6162-6198) come with items in battle"),
    (1, "STENCH: no battle read in Generation 3 (wild_encounter.c 340: the encounter rate, encounter.rs); today's form (AB-1, AB-6 a): a flinch at 10% on its holder's damaging moves, ability_added_effects at MOVEEND_KINGSROCK_SHELLBELL, data/abilities.ts 4603-4619"),
    (60, "STICKY HOLD: battle_script_commands.c 2638 (THIEF, COVET), 2732-2742 (KNOCK OFF), 8836 (TRICK)"),
    (42, "MAGNET PULL: battle_main.c 3039 (IsRunningFromBattleImpossible), 3206 (switching, Battle::switch_blocked); no field read in FireRed"),
    // D-376, batch 2: the most kinds of Kanto's still missing (FLASH FIRE 7; DAMP, WATER ABSORB, PRESSURE 5; OBLIVIOUS
    // 4) and VOLT ABSORB, the absorbing step's third.
    (18, "FLASH FIRE: battle_util.c 1918-1943 (ABILITYEFFECT_ABSORBING, not while frozen), pokemon.c 2643-2645 (x1.5 FIRE after the weather); the flag cleared at battle_main.c 2237, 2429, 2514 (Battle::enter)"),
    (11, "WATER ABSORB: battle_util.c 1907-1916, 1945-1958 (ABILITYEFFECT_ABSORBING: a quarter back, or useless at full HP)"),
    (10, "VOLT ABSORB: battle_util.c 1895-1906, 1945-1958 (ABILITYEFFECT_ABSORBING)"),
    (46, "PRESSURE: battle_script_commands.c 1122-1145 (ppreduce), 6394, 7588, 7612, 8116, 9147, 9162 (moves not affected); battle_util.c 78-103 (MAGIC COAT, SNATCH: 868, 879), 105-134 (IMPRISON, 9030), 137-165 (PERISH SONG, 8153); no switch-in line in Generation 3"),
    (6, "DAMP: battle_script_commands.c 6255-6292 (tryexplosion, any battler on the field)"),
    (12, "OBLIVIOUS: battle_script_commands.c 7297 (tryinfatuating), battle_util.c 2073 (not given love by CUTE CHARM), 2136-2141 (ABILITYEFFECT_IMMUNITY: love cured at moveend)"),
    // D-376, batch 3.
    (47, "THICK FAT: pokemon.c 2480-2481 (a FIRE or ICE move's SP. ATK halved), battle.rs base_damage_core"),
    (7, "LIMBER: battle_script_commands.c 2272-2295 (SetMoveEffect's paralysis), battle_scripts_1.s 1009 (EffectParalyze's jumpifability), battle_util.c 2106-2111 (ABILITYEFFECT_IMMUNITY: cured at moveend)"),
    (20, "OWN TEMPO: battle_script_commands.c 2405-2410 (SetMoveEffect's confusion), battle_scripts_1.s 906, 1621, 2164, 2575 (jumpifability: confusing moves, SWAGGER, FLATTER, TEETER DANCE), battle_util.c 2099-2104 (ABILITYEFFECT_IMMUNITY)"),
    (48, "EARLY BIRD: battle_util.c 1280-1288 (CANCELLER_ASLEEP: the sleep counter less by 2)"),
    (31, "LIGHTNING ROD: battle_main.c 4034-4046, 4087-4090 and battle_util.c 3078-3084 (an ELECTRIC move drawn to it), battle_script_commands.c 888-895: in a double battle only; no effect in a single battle"),
    // D-376, batch 4 (all sites were built).
    (71, "ARENA TRAP: battle_main.c 3028-3037 (IsRunningFromBattleImpossible), 3203-3205 (switching, Battle::switch_blocked), not a FLYING or LEVITATE one; battle_ai_script_commands.c 1161 (get_ability); the AI's switching (battle_ai_switch_items.c 310) and roaming (battle_ai_scripts.s 3234) come with those"),
    (29, "CLEAR BODY: battle_script_commands.c 6705-6723 (ChangeStatBuffs: no lowering but its own or CURSE's), battle_scripts_1.s 3991 (INTIMIDATE's jumpifability)"),
    (52, "HYPER CUTTER: battle_script_commands.c 6740-6751 (ChangeStatBuffs: no ATTACK lowering but its own), battle_scripts_1.s 3992 (INTIMIDATE's jumpifability)"),
    (15, "INSOMNIA: battle_script_commands.c 2170 (SetMoveEffect's sleep), 6554-6560 (jumpifcantmakeasleep: sleep moves, REST, YAWN), battle_scripts_1.s 2451 (YAWN), battle_util.c 1038 (ENDTURN_YAWN), 2113-2120 (cured at moveend); 3219 (a disobedient nap): built in disobedience(), a Pokemon with INSOMNIA does not nap"),
    (17, "IMMUNITY: battle_script_commands.c 2177-2194, 2213, 2303-2319, 2336 (SetMoveEffect's poison and toxic), battle_scripts_1.s 691, 988 (TOXIC's and the poisoning moves' jumpifability), battle_util.c 2092-2097 (cured at moveend)"),
    (4, "BATTLE ARMOR: battle_script_commands.c 1196 (critcalc, with SHELL ARMOR)"),
    // D-376, batch 5: the last of Kanto's 27.
    (13, "CLOUD NINE: WEATHER_HAS_EFFECT (battle_util.h 49: battle_main.c 3409; battle_script_commands.c 993, 1063, 1071, 2258, 7225, 8484, 9347; battle_util.c 1823) and WEATHER_HAS_EFFECT2 (50: pokemon.c 2608), battle_scripts_1.s 1900 (SOLAR BEAM); its switch-in step and battle_util.c 1616, 1621 are CASTFORM's, which comes with that kind; battle_controllers.c 757 is the move animation's weather"),
    (64, "LIQUID OOZE: battle_scripts_1.s 347 (the draining moves), 3229 (LEECH SEED)"),
    (32, "SERENE GRACE: battle_script_commands.c 2778-2794 (seteffectwithchance: the chance doubled, 100 or more sure)"),
    (36, "TRACE: battle_util.c 1791-1797 (marked as it comes in), 2231-2287 (ABILITYEFFECT_TRACE), battle_main.c 2890 (the battle's start), battle_util.c 1210 (after each action); 1698-1700 (no switch-in abilities in a GHOST battle without the SILPH SCOPE) comes with that battle"),
    // D-376 step 3, the added abilities (none is FireRed's; under MODERN BATTLES, the simulator's numbers), batch 1.
    (91, "ADAPTABILITY: the same-type bonus 2 (adjustnormaldamage; the simulator's data/abilities.ts 43-56)"),
    (99, "NO GUARD: a move by or at it hits, out of reach too (accuracycheck; data/abilities.ts 2971-2986)"),
    (181, "TOUGH CLAWS: a contact move's power 5325/4096 (calculate_base_damage; data/abilities.ts 5068-5079)"),
    (178, "MEGA LAUNCHER: a pulse move's power 1.5 (calculate_base_damage; data/abilities.ts 2547-2558; HEAL PULSE's 3/4 comes with that move)"),
    (80, "STEADFAST: its SPEED one up as it flinches (CANCELLER_FLINCH; data/abilities.ts 4550-4558)"),
    // Batch 2.
    (184, "AERILATE: a NORMAL move is FLYING, power 4915/4096 (attackcanceler, calculate_base_damage; data/abilities.ts aerilate)"),
    (101, "TECHNICIAN: a power of 60 or less 1.5 (calculate_base_damage; data/abilities.ts technician)"),
    (169, "FUR COAT: its DEFENSE doubled against a hit (calculate_base_damage; data/abilities.ts furcoat)"),
    (81, "SNOW CLOAK: accuracy 3277/4096 at it in hail, no hail damage (accuracy_roll_with, weatherdamage; data/abilities.ts snowcloak)"),
    (207, "SURGE SURFER: speed doubled in ELECTRIC TERRAIN, which no move of this game makes: no effect (data/abilities.ts surgesurfer)"),
    // FV-6d, the abilities of the Alolan forms (D-336, FV-6a to FV-6f): the same in both forms and under both rule sets, as they are
    // FireRed's own or absent from it (no gate on `modern_abilities` but where the line says so).
    (55, "HUSTLE: pokemon.c 2482-2483 (CalculateBaseDamage: the ATTACK x1.5), battle_script_commands.c 1073-1074 (accuracycheck: a physical move's accuracy x0.8); data/abilities.ts hustle"),
    (82, "GLUTTONY: the stat-up and LANSAT berries eaten at half HP in place of a quarter (engine_items::normal; data/abilities.ts gluttony, berries' pinch threshold); FireRed has no GLUTTONY"),
    (119, "FRISK: on coming in, each foe's held item is named (frisk; data/abilities.ts frisk onStart); FireRed has no FRISK"),
    (130, "CURSED BODY: a damaging hit at it disables the move that hit, 3 in 10, none while the attacker has one disabled (cursed_body; data/abilities.ts cursedbody onDamagingHit); FireRed has no CURSED BODY"),
    (143, "POISON TOUCH: a contact move of its holder poisons the target, 3 in 10 (ability_added_effects at MOVEEND_KINGSROCK_SHELLBELL; SHIELD DUST stops it as a secondary; data/abilities.ts poisontouch onSourceDamagingHit); FireRed has no POISON TOUCH"),
    (221, "TANGLING HAIR: a contact hit at it lowers the attacker's SPEED by 1 (on_damage_ability_today; data/abilities.ts tanglinghair onDamagingHit)"),
    (53, "PICKUP: no battle read; battle_script_commands.c 9261-9287 (pickup, after a won battle: core State::pickup)"),
    (41, "WATER VEIL: battle_script_commands.c 2219, 2250 (SetMoveEffect), battle_util.c 2122 (moveend's cure), battle_scripts_1.s 2177 (WILL-O-WISP)"),
    // The Mega Evolutions' abilities (G2): the two FireRed abilities their forms use, in both forms, and the two added ones left.
    (70, "DROUGHT: battle_util.c 1766-1773 (ABILITYEFFECT_ON_SWITCHIN: gBattleWeather = B_WEATHER_SUN, permanent), battle_scripts_1.s 4013 (BattleScript_DroughtActivates); today's form (AB-1, AB-6 b): five turns, none when the sun is already up, data/abilities.ts 1088-1096, data/conditions.ts sunnyday duration 5"),
    (23, "SHADOW TAG: battle_main.c 3018-3030 (IsRunningFromBattleImpossible), 3202 (switching, Battle::switch_blocked); today's form (AB-1): a GHOST or another SHADOW TAG holder is not held, data/abilities.ts 4157-4170, sim/pokemon.ts runTrappingImmunity 2291-2296"),
    (104, "MOLD BREAKER: its holder's move ignores the abilities of the table MOLD_BREAKABLE (data/abilities.ts 2690-2700, the `breakable` flag; sim/pokemon.ts ignoringAbility), \"breaks the mold\" as it comes in (onStart)"),
    // 0.17.2, the abilities of the kinds past 151: the sixteen. Each has a test through the real battle path (engine::tests, `ab386_*`).
    (2, "DRIZZLE: battle_util.c 1744-1752 (ON_SWITCHIN: rain, permanent), battle_scripts_1.s BattleScript_DrizzleActivates; today's form: 5 turns, nothing when rain is up (data/abilities.ts drizzle)"),
    (45, "SAND STREAM: battle_util.c 1754-1763 (ON_SWITCHIN: sandstorm, permanent), BattleScript_SandstreamActivates; today's form: 5 turns (data/abilities.ts sandstream)"),
    (37, "HUGE POWER: pokemon.c 2437 (CalculateBaseDamage: the ATTACK doubled for a physical move); data/abilities.ts hugepower"),
    (74, "PURE POWER: pokemon.c 2438 (the same as HUGE POWER); data/abilities.ts purepower"),
    (63, "MARVEL SCALE: pokemon.c 2490-2491 (a physical move's DEFENSE x1.5 at a Pokemon with a status); data/abilities.ts marvelscale"),
    (57, "PLUS: pokemon.c 2484-2487 (SP. ATK x1.5 with a MINUS holder on the field, a foe too); today's form: an ally with PLUS or MINUS only, a 6144/4096 chain (data/abilities.ts plus)"),
    (58, "MINUS: pokemon.c 2484-2487 (the same with PLUS); data/abilities.ts minus"),
    (24, "ROUGH SKIN: battle_util.c 1981-1996 (ON_DAMAGE: a contact attacker loses max HP / 16), BattleScript_RoughSkinActivates; today's form: / 8 (data/abilities.ts roughskin)"),
    (16, "COLOR CHANGE: battle_util.c 1966-1980 (ON_DAMAGE: the holder takes the type of the move that damaged it), BattleScript_ColorChangeActivates; data/abilities.ts colorchange"),
    (25, "WONDER GUARD: battle_script_commands.c 1328-1337 (typecalc), 1409-1418 (typecalc2): a damaging move that is not super effective misses; data/abilities.ts wonderguard"),
    (40, "MAGMA ARMOR: battle_script_commands.c 2266 (SetMoveEffect: no freeze), battle_util.c 2129 (moveend's cure of a freeze); data/abilities.ts magmaarmor"),
    (21, "SUCTION CUPS: BattleScript_AbilityPreventsPhasingOut (battle_scripts_1.s 599: WHIRLWIND, ROAR and the forced switch do not move its holder); data/abilities.ts suctioncups"),
    (73, "WHITE SMOKE: battle_script_commands.c 3989, 6706 (no stat drop from a foe), battle_scripts_1.s 3993 (INTIMIDATE); data/abilities.ts whitesmoke"),
    (54, "TRUANT: battle_script_commands.c 5003, battle_util.c 1868 (every other turn the holder loafs); data/abilities.ts truant"),
    (59, "FORECAST: battle_util.c 1739-1742, 2290 (CASTFORM's form follows the weather); data/abilities.ts forecast"),
    (77, "AIR LOCK: weather_has_effect (battle_util.c: no weather effect while it is on the field); data/abilities.ts airlock"),
    (86, "SIMPLE: its stat changes doubled (change_stat_buffs; data/abilities.ts simple onChangeBoost); FireRed has no SIMPLE"),
    (89, "IRON FIST: a punching move's power 4915/4096 (calculate_base_damage; data/abilities.ts ironfist); FireRed has no IRON FIST"),
    (76, "CACOPHONY: no battle read in FireRed's code (decomp: its name and description only), so no effect, built as that; ability_forms Same"),
    (185, "PARENTAL BOND: a damaging single-target move hits twice, the second at a quarter of the damage (data/abilities.ts 3171-3188; sim/battle-actions.ts 1796-1800 modifyDamage: the bond modifier 0.25 after the +2), on the scripts that end in BattleScript_EffectHit and its entries (BattleScript_ModernParentalBond)"),
];

/// D-222, E-1d (D-370): an ability the engine has built whole (ABILITIES_WHOLE), or none (0). A kind roams only
/// with its abilities whole (roam::battle_ready); a battle with another runs, the ability doing nothing.
pub fn ability_whole(ability: u8) -> bool {
    ability == 0 || ABILITIES_WHOLE.iter().any(|(a, _)| *a == ability)
}

/// Every Pokémon in battle has an ability on ABILITIES_WHOLE.
pub fn abilities_whole(b: &Battle) -> bool {
    b.mons.iter().all(|m| ability_whole(m.ability))
}

/// How each of FireRed's 77 abilities stands in the two forms (AB-1, AB-3; tracker BL-3151, "Build each ability
/// twice"): FireRed's own code (the decompilation, line for line) under FireRed's rules, today's form (Showdown's pinned
/// data/abilities.ts with what conditions.ts and sim/ add) under MODERN BATTLES (the ABILITIES row, `Battle::modern_abilities`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forms {
    /// The two forms do the same (Showdown's Generation 3 entry and today's agree, or the ability has none): one place
    /// stands for both.
    Same,
    /// Different, and built in both: FireRed's lines stay as they are and today's lines stand beside them at the
    /// ability's own place (AB-2), each with Showdown's line numbers in its comment.
    Both,
    /// Different and not built at all (the ability's kinds are not in the battle data yet): allowed for no built
    /// ability. It comes in both forms with its kind (AB-4).
    Waiting,
}

/// AB-3: the table, one row for each of FireRed's 77: its number, its name and how it stands. The facts are
/// `research\0.10.1-abilities-two-forms-facts.md` section 3, read against Showdown's mods (gen3 to gen8, none with a
/// behaviour change for a `Same` row: `data/mods/<gen>/abilities.ts`) and against the pinned data/abilities.ts.
pub const ABILITY_FORMS: [(u8, &str, Forms); 77] = [
    (1, "STENCH", Forms::Both),
    (2, "DRIZZLE", Forms::Both),
    (3, "SPEED BOOST", Forms::Same),
    (4, "BATTLE ARMOR", Forms::Same),
    (5, "STURDY", Forms::Both),
    (6, "DAMP", Forms::Same),
    (7, "LIMBER", Forms::Same),
    (8, "SAND VEIL", Forms::Both),
    (9, "STATIC", Forms::Both),
    (10, "VOLT ABSORB", Forms::Both),
    (11, "WATER ABSORB", Forms::Same),
    (12, "OBLIVIOUS", Forms::Both),
    (13, "CLOUD NINE", Forms::Same),
    (14, "COMPOUND EYES", Forms::Both),
    (15, "INSOMNIA", Forms::Same),
    (16, "COLOR CHANGE", Forms::Same),
    (17, "IMMUNITY", Forms::Same),
    (18, "FLASH FIRE", Forms::Both),
    (19, "SHIELD DUST", Forms::Same),
    (20, "OWN TEMPO", Forms::Both),
    (21, "SUCTION CUPS", Forms::Same),
    (22, "INTIMIDATE", Forms::Both),
    (23, "SHADOW TAG", Forms::Both),
    (24, "ROUGH SKIN", Forms::Both),
    (25, "WONDER GUARD", Forms::Same),
    (26, "LEVITATE", Forms::Same),
    (27, "EFFECT SPORE", Forms::Both),
    (28, "SYNCHRONIZE", Forms::Both),
    (29, "CLEAR BODY", Forms::Same),
    (30, "NATURAL CURE", Forms::Same),
    (31, "LIGHTNING ROD", Forms::Both),
    (32, "SERENE GRACE", Forms::Both),
    (33, "SWIFT SWIM", Forms::Same),
    (34, "CHLOROPHYLL", Forms::Same),
    (35, "ILLUMINATE", Forms::Both),
    (36, "TRACE", Forms::Both),
    (37, "HUGE POWER", Forms::Same),
    (38, "POISON POINT", Forms::Both),
    (39, "INNER FOCUS", Forms::Both),
    (40, "MAGMA ARMOR", Forms::Same),
    (41, "WATER VEIL", Forms::Same),
    (42, "MAGNET PULL", Forms::Same),
    (43, "SOUNDPROOF", Forms::Both),
    (44, "RAIN DISH", Forms::Same),
    (45, "SAND STREAM", Forms::Both),
    (46, "PRESSURE", Forms::Same),
    (47, "THICK FAT", Forms::Both),
    (48, "EARLY BIRD", Forms::Same),
    (49, "FLAME BODY", Forms::Both),
    (50, "RUN AWAY", Forms::Same),
    (51, "KEEN EYE", Forms::Both),
    (52, "HYPER CUTTER", Forms::Same),
    (53, "PICKUP", Forms::Both),
    (54, "TRUANT", Forms::Same),
    (55, "HUSTLE", Forms::Same),
    (56, "CUTE CHARM", Forms::Both),
    (57, "PLUS", Forms::Both),
    (58, "MINUS", Forms::Both),
    (59, "FORECAST", Forms::Same),
    (60, "STICKY HOLD", Forms::Same),
    (61, "SHED SKIN", Forms::Both),
    (62, "GUTS", Forms::Same),
    (63, "MARVEL SCALE", Forms::Same),
    (64, "LIQUID OOZE", Forms::Both),
    (65, "OVERGROW", Forms::Both),
    (66, "BLAZE", Forms::Both),
    (67, "TORRENT", Forms::Both),
    (68, "SWARM", Forms::Both),
    (69, "ROCK HEAD", Forms::Same),
    (70, "DROUGHT", Forms::Both),
    (71, "ARENA TRAP", Forms::Same),
    (72, "VITAL SPIRIT", Forms::Same),
    (73, "WHITE SMOKE", Forms::Same),
    (74, "PURE POWER", Forms::Same),
    (75, "SHELL ARMOR", Forms::Same),
    (76, "CACOPHONY", Forms::Same),
    (77, "AIR LOCK", Forms::Same),
];


/// D-223: whether the engine plays `move_id` in a battle: its whole script built (runs_today) and, under the
/// split, a category in Modern's table (battle::category, data/modern.json since MB-1). Every FireRed move but
/// MOVE_NONE has one there, the status moves (SPLASH among them, BL-3115) as Status, so under the split every
/// move the engine has built is the engine's; a move the table lacks is not, and is never played as special.
pub fn claims(data: &BattleData, move_id: &str, split: bool) -> bool {
    runs_today(data, move_id) && (!split || battle::category(move_id).is_some())
}

/// The physical-or-special question on the engine's path: under the split a move with no category in Modern's
/// table stops the battle by its name (D-223, D-303 MB-1), never a silent "special"; without the split, the type
/// (IS_TYPE_PHYSICAL).
/// The show commands the scripts run, by the name their event carries (the test's trace reads them as they run).
fn show_command(op: &str) -> Option<&'static str> {
    Some(match op {
        "attackanimation" => "attackanimation",
        "waitanimation" => "waitanimation",
        "effectivenesssound" => "effectivenesssound",
        "hitanimation" => "hitanimation",
        "waitstate" => "waitstate",
        "healthbarupdate" => "healthbarupdate",
        "datahpupdate" => "datahpupdate",
        "waitmessage" => "waitmessage",
        "pause" => "pause",
        "playanimation" | "playanimation_var" => "playanimation",
        "playstatchangeanimation" => "playstatchangeanimation",
        "statusanimation" => "statusanimation",
        "status2animation" | "chosenstatus2animation" => "status2animation",
        "updatestatusicon" => "updatestatusicon",
        "makevisible" => "makevisible",
        "returntoball" => "returntoball",
        "switchinanim" => "switchinanim",
        _ => return None,
    })
}

/// Which clip the attacker plays (WS-3): a damaging move by the rules' own physical or special choice (the split's
/// category under MODERN BATTLES, FireRed's type rule otherwise); a move with no power is a status move.
fn attack_class(b: &Battle, r: &Run) -> AttackClass {
    match (b.split, r.mv.category) {
        (true, Some(battle::Category::Status)) => AttackClass::Status,
        (true, Some(battle::Category::Special)) => AttackClass::Special,
        (true, Some(battle::Category::Physical)) => AttackClass::Physical,
        _ if r.mv.power == 0 => AttackClass::Status,
        _ if battle::is_physical(b.split, &r.mv) => AttackClass::Physical,
        _ => AttackClass::Special,
    }
}

/// Cmd_effectivenesssound's reading of gMoveResultFlags (1883-1925).
fn effect_of(result: u8) -> Effect {
    if result & MISSED != 0 {
        Effect::Missed
    } else if result & (DOESNT_AFFECT_FOE | FAILED) != 0 {
        Effect::NoEffect
    } else if result & SUPER_EFFECTIVE != 0 {
        Effect::SuperEffective
    } else if result & NOT_VERY_EFFECTIVE != 0 {
        Effect::NotVeryEffective
    } else {
        Effect::Normal
    }
}

/// An ability that keeps the holder's accuracy from being lowered by a foe: KEEN EYE (battle_script_commands.c 6727), and
/// today's ILLUMINATE (AB-1; data/abilities.ts 2038-2052: the same `onTryBoost`; FireRed's reads nothing in battle).
fn keeps_accuracy(b: &Battle, ability: u8) -> bool {
    ability == 51 || (b.modern_abilities && ability == 35)
}

/// Cmd_playstatchangeanimation (3957-4049): the stats of the mask that can still change (down: not stopped by MIST,
/// CLEAR BODY, WHITE SMOKE, KEEN EYE or HYPER CUTTER, and above the bottom; up: below the top), the arrows they make,
/// and whether the animation plays at all.
fn stat_change_animation(b: &Battle, r: &mut Run, side: usize, mask: &str, flags: &str) -> ShowEvent {
    const BITS: [(&str, u8); 7] = [("BIT_ATK", 1), ("BIT_DEF", 2), ("BIT_SPEED", 3), ("BIT_SPATK", 4), ("BIT_SPDEF", 5), ("BIT_ACC", 6), ("BIT_EVASION", 7)];
    let has = |f: &str| flags.split('|').any(|p| p.trim() == f);
    let (down, by_two, cant_prevent, multiple) = (has("STAT_CHANGE_NEGATIVE"), has("STAT_CHANGE_BY_TWO"), has("STAT_CHANGE_CANT_PREVENT"), has("STAT_CHANGE_MULTIPLE_STATS"));
    let m = &b.mons[side];
    let mist = b.mist_turns[battle::side_of(side)] != 0;
    let mut stats = Vec::new();
    for (name, stat) in BITS {
        if !mask.split('|').any(|p| p.trim() == name) {
            continue;
        }
        let stage = m.stages[usize::from(stat) - 1];
        let can = if down {
            let stopped = !cant_prevent
                && (mist || matches!(m.ability, 29 | 73) || (keeps_accuracy(b, m.ability) && stat == 6) || (m.ability == 52 && stat == 1));
            !stopped && stage > 0
        } else {
            stage < 12
        };
        if can {
            stats.push(stat);
        }
    }
    let plays = if multiple && stats.len() < 2 {
        false
    } else if !stats.is_empty() && !r.stat_anim_played {
        if multiple && stats.len() > 1 {
            r.stat_anim_played = true;
        }
        true
    } else {
        false
    };
    ShowEvent::PlayStatChangeAnimation { side: side as u8, stats, down, by_two, multiple, plays }
}

fn physical(b: &Battle, r: &Run) -> Result<bool, String> {
    if b.split && r.mv.category.is_none() {
        return Err(format!("{}: no category in Modern's table under the split (D-223)", r.move_id));
    }
    Ok(battle::is_physical(b.split, &r.mv))
}

/// sWeightToDamageTable (battle_script_commands.c 756-764): the first limit above the weight gives the power;
/// 200 kg and over, 120.
pub fn low_kick_power(weight: u64) -> u16 {
    const TABLE: [(u64, u16); 5] = [(100, 20), (250, 40), (500, 60), (1000, 80), (2000, 100)];
    TABLE.iter().find(|(limit, _)| *limit > weight).map_or(120, |(_, power)| *power)
}

/// FireRed's species data for a battler's kind (SPECIES_ + the name, as the source names it).
fn species_of<'a>(data: &'a BattleData, m: &battle::Mon) -> Option<&'a std::collections::HashMap<String, serde_json::Value>> {
    let key = format!("SPECIES_{}", m.kind_key().to_uppercase());
    data.species.get(&key)
}

/// IsRunningFromBattleImpossible (battle_main.c 3002-3059) for `side`: 0 it can run (RUN AWAY or SMOKE BALL first);
/// 2 a foe's SHADOW TAG, ARENA TRAP (not on a FLYING or LEVITATE one) or MAGNET PULL (on a STEEL one) stops it
/// (sBATTLER that foe, for the ability's line); 1 it is wrapped, kept from escaping or rooted, or it is the first
/// battle.
fn running_impossible(b: &Battle, r: &mut Run, side: usize) -> usize {
    let (kind, by) = run_impossible(b, side);
    if let Some(foe) = by {
        r.scr = foe;
    }
    kind
}
/// Whether `holder`'s SHADOW TAG holds `me` (IsRunningFromBattleImpossible, battle_main.c 3018-3030; switching, 3202): FireRed's
/// form holds everyone; today's form (`modern`, the ABILITIES row) holds neither a GHOST (sim/pokemon.ts runTrappingImmunity
/// 2291-2296, generation 6 on) nor another SHADOW TAG holder (data/abilities.ts onFoeTrapPokemon 4158-4162).
pub fn shadow_tag_holds(modern: bool, holder: &battle::Mon, me: &battle::Mon) -> bool {
    holder.ability == 23 && !(modern && (me.ability == 23 || me.types.contains(&7)))
}
/// `running_impossible` without a script run: the answer and the foe whose ability stops it (the RUN choice
/// asks it too, battle_main.c 3246).
pub fn run_impossible(b: &Battle, side: usize) -> (usize, Option<usize>) {
    let (me, foe) = (&b.mons[side], &b.mons[battle::opposite(side)]);
    if me.always_run {
        return (0, None);
    }
    // SHADOW TAG (battle_main.c 3018-3030); today's form (AB-1) does not hold a GHOST or another SHADOW TAG holder.
    if shadow_tag_holds(b.modern_abilities, foe, me)
        || (foe.ability == 71 && me.ability != 26 && !me.types.contains(&2))
        || (foe.ability == 42 && me.types.contains(&8))
    {
        return (2, Some(battle::opposite(side)));
    }
    // IsRunningFromBattleImpossible (battle_main.c 3048-3057): the first battle forbids it with OAK's line (chooser 1).
    if me.status2 & ((1 << 26) | (0b111 << 13)) != 0 || me.status3 & STATUS3_ROOTED != 0 || b.first_battle {
        return (1, None);
    }
    (0, None)
}

/// A battler's friendship: the party Pokémon's own, or its kind's base friendship (gBaseStats[].friendship) for
/// one made for the battle.
fn friendship(data: &BattleData, m: &battle::Mon) -> Option<u8> {
    m.friendship.or_else(|| {
        let key = format!("SPECIES_{}", m.kind_key().to_uppercase());
        data.species.get(&key)?.get("friendship")?.as_u64().map(|f| f as u8)
    })
}

/// The status3 bits jumpifnostatus3 can test.
fn status3_bits(arg: &str) -> Option<u32> {
    match arg {
        "STATUS3_ON_AIR" => Some(1 << 6),
        "STATUS3_UNDERGROUND" => Some(1 << 7),
        "STATUS3_MINIMIZED" => Some(1 << 8),
        "STATUS3_UNDERWATER" => Some(1 << 18),
        "STATUS3_ROOTED" => Some(STATUS3_ROOTED),
        _ => None,
    }
}

/// The status2 bits jumpifstatus2 can test so far.
fn status2_bits(arg: &str) -> Option<u32> {
    match arg {
        "STATUS2_SUBSTITUTE" => Some(1 << 24),
        "STATUS2_CONFUSION" => Some(7),
        "STATUS2_MULTIPLETURNS" => Some(1 << 12),
        "STATUS2_FOCUS_ENERGY" => Some(1 << 20),
        "STATUS2_ESCAPE_PREVENTION" => Some(1 << 26),
        "STATUS2_NIGHTMARE" => Some(1 << 27),
        _ => None,
    }
}

/// Whether a command's arguments are ones the engine has built (for the commands built only in part).
fn args_built(op: &str, args: &[String]) -> bool {
    let a = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match op {
        "setmoveeffect" => effect_byte(a(0)).is_some(),
        "orword" | "orbyte" | "bicword" | "bicbyte" => flag_target(op, a(0), a(1)).is_some(),
        "setbyte" if a(0) == "cMULTISTRING_CHOOSER" => chooser_value(a(1)).is_some(),
        "setbyte" if a(0) == "gBattleOutcome" => a(1) == "B_OUTCOME_PLAYER_TELEPORTED",
        "setbyte" if a(0) == "gMoveResultFlags" => a(1).parse::<u8>().is_ok(),
        "setbyte" => matches!(a(0), "gBattlerTarget" | "sDMG_MULTIPLIER" | "sB_ANIM_TURN" | "sB_ANIM_TARGETS_HIT" | "sSTAT_ANIM_PLAYED" | "gBattleCommunication" | "sBATTLER")
            || (a(0) == "sTWOTURN_STRINGID" && twoturn_value(a(1)).is_some()) || (a(0) == "sMULTIHIT_EFFECT" && (a(1) == "0" || a(1) == "cEFFECT_CHOOSER" || effect_byte(a(1)).is_some())),
        "jumpifbyte" => {
            compare(a(0), 0, 0).is_some()
                && ((a(1) == "cMULTISTRING_CHOOSER" && chooser_value(a(2)).is_some())
                    || (a(1) == "gMoveResultFlags" && result_flag(a(2)).is_some())
                    || (a(1) == "gBattleOutcome" && a(2).parse::<usize>().is_ok())
                    || (a(1) == "gBattleCommunication" && a(2).parse::<usize>().is_ok())
                    || (a(1) == "cMISS_TYPE" && a(2) == "B_MSG_PROTECTED")
                    || (a(1) == "gCritMultiplier" && a(2).parse::<usize>().is_ok())
                    // E-1b: BRICK BREAK's animation turn, TRIPLE KICK's count of hits.
                    || (matches!(a(1), "sB_ANIM_TURN" | "sMULTIHIT_STRING + 4") && a(2).parse::<usize>().is_ok()))
        }
        "jumpifstatus" => matches!(a(0), "BS_TARGET" | "BS_ATTACKER") && status1_bits(a(1)).is_some(),
        "jumpifstat" => matches!(a(0), "BS_TARGET" | "BS_ATTACKER") && compare(a(1), 0, 0).is_some() && stat_id(a(2)).is_some_and(|s| s > 0) && stage_value(a(3)).is_some(),
        "jumpifability" => matches!(a(0), "BS_TARGET" | "BS_ATTACKER" | "BS_SCRIPTING") && a(1).starts_with("ABILITY_"),
        "jumpifhasnohp" => matches!(a(0), "BS_TARGET" | "BS_ATTACKER"),
        "jumpiftype" => matches!(a(0), "BS_TARGET" | "BS_ATTACKER") && battle::type_value(a(1)).is_ok(),
        "jumpifsideaffecting" => matches!(a(0), "BS_TARGET" | "BS_ATTACKER") && a(1) == "SIDE_STATUS_SAFEGUARD",
        "jumpifhalfword" => (a(0) == "CMP_EQUAL" && a(1) == "gChosenMove") || (a(0) == "CMP_COMMON_BITS" && a(1) == "gBattleWeather" && weather_bits(a(2)).is_some()),
        "jumpifword" => {
            compare(a(0), 0, 0).is_some()
                && ((a(1) == "gHitMarker" && bits_of(a(2), hit_marker_bit).is_some()) || (a(1) == "gBattleMoveDamage" && (a(2) == "NULL" || a(2).parse::<i64>().is_ok())))
        }
        "addbyte" => matches!(a(0), "sMULTIHIT_STRING + 4" | "gBattleCommunication" | "sBATTLER" | "gBattlerTarget" | "sTRIPLE_KICK_POWER"),
        "jumpifbytenotequal" => {
            (matches!(a(0), "gBattleCommunication" | "sBATTLER" | "gBattlerTarget") && a(1) == "gBattlersCount")
                || (a(0) == "gBattlerAttacker" && a(1) == "gBattlerTarget")
        }
        "jumpifbyteequal" => a(0) == "gBattlerAttacker" && a(1) == "gBattlerTarget",
        "sethword" => a(0) == "sTRIPLE_KICK_POWER" && a(1).parse::<u16>().is_ok(),
        "copyhword" => a(0) == "gDynamicBasePower" && a(1) == "sTRIPLE_KICK_POWER",
        "jumpiftype2" => matches!(a(0), "BS_TARGET" | "BS_ATTACKER") && battle::type_value(a(1)).is_ok(),
        "getmovetarget" => a(0) == "BS_ATTACKER",
        "setword" => a(0) == "gBattleMoveDamage" && a(1).parse::<i64>().is_ok(),
        "jumpifnostatus3" | "jumpifstatus3" => matches!(a(0), "BS_TARGET" | "BS_ATTACKER") && status3_bits(a(1)).is_some(),
        // NO_ACC_CALC, NO_ACC_CALC_CHECK_LOCK_ON and FUTURE SIGHT's own moves take other paths (not built).
        // FUTURE SIGHT and DOOM DESIRE name their own move here (not built).
        // FUTURE SIGHT and DOOM DESIRE name their own move at their hit: the run then carries that move, so it is
        // the current one.
        "accuracycheck" => matches!(a(1), "ACC_CURR_MOVE" | "NO_ACC_CALC" | "NO_ACC_CALC_CHECK_LOCK_ON" | "MOVE_FUTURE_SIGHT" | "MOVE_DOOM_DESIRE"),
        "copyarraywithindex" => a(0) == "gBattlerAttacker" && a(1) == "gBattlerByTurnOrder" && a(2) == "gBattleCommunication",
        "jumpifabilitypresent" => a(0).starts_with("ABILITY_"),
        "trywish" => matches!(a(0), "0" | "1"),
        "copyword" => (a(0) == "gBattleMoveDamage" && matches!(a(1), "gHpDealt" | "sBIDE_DMG" | "sPAINSPLIT_HP"))
            || (a(0) == "gHpDealt" && a(1) == "gBattleMoveDamage"),
        "manipulatedamage" => matches!(a(0), "0" | "1" | "2" | "DMG_CHANGE_SIGN" | "DMG_RECOIL_FROM_MISS" | "DMG_DOUBLED"),
        "copybyte" => {
            (a(0) == "gBattlerTarget" && a(1) == "sBATTLER")
                || (a(0) == "cEFFECT_CHOOSER" && a(1) == "sMULTIHIT_EFFECT")
                || (a(0) == "gEffectBattler" && a(1) == "gBattlerTarget")
                || (a(0) == "cMULTISTRING_CHOOSER" && a(1) == "sTWOTURN_STRINGID")
                || (a(0) == "sBATTLER" && a(1) == "sBATTLER_WITH_ABILITY")
                || (a(0) == "gBattlerTarget" && a(1) == "gBattlerAttacker")
        }

        "copyarray" => a(0) == "gBattleTextBuff1" && a(1) == "sMULTIHIT_STRING",
        "moveendto" | "moveendcase" | "moveendfrom" => moveend_case(a(0)).is_some(),
        "moveendfromto" => moveend_case(a(0)).is_some() && moveend_case(a(1)).is_some(),
        "jumpifstatus2" => matches!(a(0), "BS_TARGET" | "BS_ATTACKER") && status2_bits(a(1)).is_some(),
        "setstatchanger" => stat_id(a(0)).is_some(),
        "statbuffchange" => stat_flags(a(0)).is_some(),
        _ => true,
    }
}

/// jumpifbyte's comparisons.
fn compare(op: &str, x: usize, y: usize) -> Option<bool> {
    Some(match op {
        "CMP_EQUAL" => x == y,
        "CMP_NOT_EQUAL" => x != y,
        "CMP_GREATER_THAN" => x > y,
        "CMP_LESS_THAN" => x < y,
        "CMP_COMMON_BITS" => x & y != 0,
        "CMP_NO_COMMON_BITS" => x & y == 0,
        _ => return None,
    })
}

/// The script state of one move.
struct Run {
    /// MA-3 part 1: an added trapping move's place in gTrappingMoves (Modern's table), so its own line is chosen.
    trap_chooser: Option<usize>,
    /// MA-3 part 2b: an added move's drain and recoil shares where they are not FireRed's (its row).
    drain_share: Option<[i64; 2]>,
    recoil_share: Option<[i64; 2]>,
    pc: usize,
    stack: Vec<usize>,
    actor: usize,
    foe: usize,
    move_id: String,
    mv: battle::Move,
    out: Outcome,
    /// gBattleMoveDamage: below zero, HP goes up.
    damage: i64,
    /// gHpDealt: what the last datahpupdate took.
    hp_dealt: u16,
    multiplier: u32,
    /// gBattleCommunication[MOVE_EFFECT_BYTE].
    effect: u8,
    /// gEffectBattler.
    eff: usize,
    /// gBattleCommunication[MULTISTRING_CHOOSER].
    chooser: usize,
    /// Whether the foe still moves this turn (GetBattlerTurnOrderNum > gCurrentTurnActionNumber), for flinching.
    foe_moves_later: bool,
    /// gBattleScripting.statChanger: the stat id and its change.
    stat: (u8, i8),
    /// gBattleScripting.animArg1 (Cmd_setgraphicalstatchangevalues): the argument of the next animation that asks for it.
    anim_arg1: u8,
    /// gBattleTextBuff1 and 2 (the stat's name; "fell!", "harshly fell!", "rose!" or "sharply rose!").
    buff1: String,
    buff2: String,
    /// gBattleScripting.battler.
    scr: usize,
    /// gLastUsedItem's name (B_LAST_ITEM): the held item whose script runs (D-275).
    last_item: String,
    /// gSpecialStatuses[].statLowered: an ability's "prevents stat loss" said once a move.
    stat_lowered: [bool; 4],
    /// gMultiHitCounter, the hits shown in "Hit N time(s)!" and sMULTIHIT_EFFECT.
    hits_left: u8,
    hits: u8,
    multihit_effect: u8,
    /// gBattleScripting.moveendState, and whether a moveend command is being run again after a case's script.
    moveend_state: u8,
    moveend_again: bool,
    /// gHitMarker, as far as the built scripts set it (HIT_MARKERS).
    hit_marker: u32,
    /// gProtectStructs[attacker].confusionSelfDmg: the user hit itself in its confusion (the move's end then runs
    /// with the user as the target, and no contact ability answers).
    self_hit: bool,
    /// gSpecialStatuses[battler].physicalDmg / specialDmg (battle_script_commands.c 1828, 1843): recorded damage
    /// taken in this action only (SpecialStatusesClear after each action, battle_main.c 4457), which
    /// TARGET_TURN_DAMAGED reads; b.physical_dmg / special_dmg are gProtectStructs', kept the whole turn.
    damaged: [bool; 4],
    /// gBattleStruct->synchronizeMoveEffect: the effect SetMoveEffect last gave with HITMARKER_SYNCHRONISE_EFFECT.
    sync_effect: u8,
    /// sTWOTURN_STRINGID: which "first turn" line a two-turn move says.
    twoturn: usize,
    /// gDynamicBasePower: the move's power for this use when a command set it (ROLLOUT, FURY CUTTER), else 0.
    dynamic_power: u16,
    /// gBattleScripting.animTurn: set by setbyte and removelightscreenreflect, one more at each attackanimation that
    /// plays (Cmd_attackanimation 1662-1700); BRICK BREAK's script reads it.
    anim_turn: u8,
    /// gBattleScripting.statAnimPlayed (Cmd_playstatchangeanimation 4042-4048).
    stat_anim_played: bool,
    /// D-374: the move goes through a SUBSTITUTE (its row's bypass_substitute): each place FireRed asks about the
    /// target's SUBSTITUTE lets it by.
    bypass_sub: bool,
    /// sTRIPLE_KICK_POWER: TRIPLE KICK's power, 10 more each kick.
    triple_kick: u16,
    /// gBattleScripting.bideDmg: what BIDE gives back.
    bide_damage: i64,
    /// gBattleScripting.painSplitHp: what PAIN SPLIT takes from (or gives to) the target (Cmd_painsplitdmgcalc).
    painsplit_hp: i64,
    /// gBattleScripting.battlerWithAbility: the battler whose ability the last jumpifability jumped on.
    with_ability: usize,
    /// gSpecialStatuses[].ppNotAffectedByPressure (battle_script_commands.c 6394, 7588, 7612, 8116, 9147, 9162): this
    /// move's ppreduce takes no extra PP for PRESSURE.
    no_pressure: bool,
    /// AB-1, LIGHTNING ROD today: the stat the holder's ability just raised by taking an ELECTRIC move in
    /// (`absorbing`), which the "made the move useless" line says instead.
    ability_raised: Option<&'static str>,
    /// AERILATE turned this NORMAL move FLYING (its power gets 4915/4096).
    aerilate: bool,
    /// HITMARKER_OBEYS: set where Cmd_attackcanceler has passed its stops (battle_script_commands.c 864); the
    /// move counts as the one used (MOVEEND_UPDATE_LAST_MOVES) only then.
    obeys: bool,
    /// gChosenMove == MOVE_UNAVAILABLE: Cmd_mimicattackcopy sets it on entry (battle_script_commands.c 7480), so
    /// the move end records MOVE_UNAVAILABLE as the user's gLastMoves and the target's gLastLandedMoves.
    chosen_unavailable: bool,
    /// gChosenMove: the move the user chose. It stays when a move calls another (NATURE POWER's callterrainattack
    /// makes gCurrentMove, here move_id, the called move): gLastMoves and CHOICE BAND's hold take the chosen one.
    chosen: String,
    /// gCalledMove: the move ASSIST picked, for jumptocalledmove.
    called: String,
    /// gBattleCommunication[MISS_TYPE]: which line a miss gets (gMissStringIds: B_MSG_MISSED 0, PROTECTED 1,
    /// AVOIDED_ATK 2, AVOIDED_DMG 3, GROUND_MISS 4).
    miss_type: usize,
    /// gBattleCommunication[0] and sBATTLER as loop counters (the damaging weather's battler loop, the weather
    /// form changes' loop).
    comm0: usize,
    scr_counter: usize,
    /// gBattlerByTurnOrder at the end of the turn (ENDTURN_ORDER), for scripts that loop over it.
    turn_order: Vec<usize>,
    /// gBattleStruct->atkCancellerTracker: the next AtkCanceller step (it goes on from there when a step's
    /// script returns to attackcanceler).
    canceller: u8,
    /// MB-3 (b.modern_formula): what typecalc found, for adjustnormaldamage to apply after the random factor in the
    /// newest games' order: the same-type bonus, the type's doublings (or halvings, below 0), the screen.
    modern_stab: bool,
    modern_steps: i32,
    modern_screen: bool,
    /// MB-6: a burned user's physical hit, its ATTACK cut applied after the type (modern_final).
    modern_burn: bool,
    /// AB-6 (a): the move's own script set MOVE_EFFECT_FLINCH (BITE, SNORE, FAKE OUT, TWISTER, SKY ATTACK's second turn):
    /// an ability that adds a flinch (STENCH, today's) adds none to it.
    flinches: bool,
    /// AB-1: today's STURDY held the hit that would have fainted its holder: "endured the hit!" is said at the next
    /// resultmessage, and the move goes on (a multi-hit move's next hit).
    sturdy_line: bool,
    /// AB-6 (a): an ability added a flinch to THIS hit (rolled, whether or not it came); cleared for each hit. A held
    /// KING'S ROCK sees it and adds none. The move's own flinch (`flinches`) is the move's for every hit.
    added_flinch: bool,
    /// HITMARKER_UNABLE_TO_USE_MOVE (battle_util.c 1253-1531: the cancellers that stop the move set it): MOVEEND_NEXT_TARGET
    /// does not go on to the second foe of a move that could not be used.
    unable: bool,
    /// gProtectStructs[attacker].chargingTurn (battle_script_commands.c 2480, MOVE_EFFECT_CHARGING): this use of a two-turn
    /// move was its charging turn, which MOVEEND_NEXT_TARGET also leaves to the second turn.
    charging_turn: bool,
    /// MODERN BATTLES' formula (`modern_formula`): the move hits more than one target, counted as the move starts (Showdown's
    /// `targets.length > 1`, sim/battle-actions.ts 617), so each hit gets the 0.75 spread modifier.
    spread_modern: bool,
    /// PARENTAL BOND (data/abilities.ts 3171-3188): the move runs the bond's script (`parental_entry`), whose second hit
    /// (`hits` is 1) takes a quarter of the damage (battle::base_damage_modern_spread).
    parental: bool,
}

/// B_MSG_TURN1_* (include/constants/battle_string_ids.h).
fn twoturn_value(arg: &str) -> Option<usize> {
    ["B_MSG_TURN1_RAZOR_WIND", "B_MSG_TURN1_SOLAR_BEAM", "B_MSG_TURN1_SKULL_BASH", "B_MSG_TURN1_SKY_ATTACK", "B_MSG_TURN1_FLY", "B_MSG_TURN1_DIG", "B_MSG_TURN1_DIVE", "B_MSG_TURN1_BOUNCE"]
        .iter()
        .position(|n| *n == arg)
        .or_else(|| arg.parse().ok())
}

/// The gHitMarker flags scripts set or clear, by name; each is a bit of `Run::hit_marker`. Read so far:
/// ATTACKSTRING_PRINTED (attackstring) and NO_PPDEDUCT (ppreduce). The rest are kept and read by nothing built yet,
/// for a plain reason each: nobody can be in the air, underground or underwater, behind a substitute or charging
/// until those moves are built, and passive damage, damage tracking, a grudge and the wake-up clear belong to
/// end-of-turn and status scripts still to come.
const HIT_MARKERS: [&str; 16] = [
    "HITMARKER_ATTACKSTRING_PRINTED",
    "HITMARKER_NO_PPDEDUCT",
    "HITMARKER_ALLOW_NO_PP",
    "HITMARKER_IGNORE_SUBSTITUTE",
    "HITMARKER_PASSIVE_DAMAGE",
    "HITMARKER_SKIP_DMG_TRACK",
    "HITMARKER_GRUDGE",
    "HITMARKER_IGNORE_ON_AIR",
    "HITMARKER_IGNORE_UNDERGROUND",
    "HITMARKER_IGNORE_UNDERWATER",
    "HITMARKER_CHARGING",
    "HITMARKER_WAKE_UP_CLEAR",
    "HITMARKER_NO_ATTACKSTRING",
    // A status given by an ability (a contact ability through BattleScript_ApplySecondaryEffect): SHIELD DUST and
    // SAFEGUARD do not stop it, and its line names the ability (B_MSG_STATUSED_BY_ABILITY).
    "HITMARKER_STATUS_ABILITY_EFFECT",
    // A poison, toxic, burn or paralysis was just given (SetMoveEffect 2376-2386): SYNCHRONIZE may pass it back.
    "HITMARKER_SYNCHRONISE_EFFECT",
    // The target's DESTINY BOND is armed by this move (TrySetDestinyBondToHappen): its faint takes the user too.
    "HITMARKER_DESTINYBOND",
];
fn hit_marker_bit(name: &str) -> Option<u32> {
    HIT_MARKERS.iter().position(|n| *n == name).map(|i| 1 << i)
}
/// A "A | B" list of names as one set of bits, each name known to `one`.
fn bits_of(arg: &str, one: impl Fn(&str) -> Option<u32>) -> Option<u32> {
    arg.split('|').map(str::trim).try_fold(0, |all, name| Some(all | one(name)?))
}
/// The targets orbyte, orword, bicbyte and bicword may change, with their flags as bits.
fn flag_target(op: &str, target: &str, value: &str) -> Option<u32> {
    match (op, target) {
        ("orbyte" | "bicbyte", "gMoveResultFlags") => bits_of(value, |n| result_flag(n).map(u32::from)),
        ("orword" | "bicword", "gHitMarker") => bits_of(value, hit_marker_bit),
        _ => None,
    }
}

/// ABILITYEFFECT_IMMUNITY (battle_util.c 2087-2165): the first battler, in order, whose ability cures what it has
/// (IMMUNITY poison, OWN TEMPO confusion, LIMBER paralysis, INSOMNIA and VITAL SPIRIT sleep with a nightmare,
/// WATER VEIL a burn, MAGMA ARMOR a freeze, OBLIVIOUS love): cured, with the status word for the line.
fn immunity_cure(b: &mut Battle) -> Option<(usize, &'static str)> {
    for side in 0..b.mons.len() {
        let m = &mut b.mons[side];
        let (status, status2) = (m.status, m.status2);
        let cure = match m.ability {
            17 if status & ((1 << 3) | (1 << 7) | 0xf00) != 0 => Some(("gStatusConditionString_PoisonJpn", 1)),
            20 if status2 & 7 != 0 => Some(("gStatusConditionString_ConfusionJpn", 2)),
            7 if status & (1 << 6) != 0 => Some(("gStatusConditionString_ParalysisJpn", 1)),
            15 | 72 if status & 7 != 0 => {
                m.status2 &= !(1 << 27); // STATUS2_NIGHTMARE
                Some(("gStatusConditionString_SleepJpn", 1))
            }
            41 if status & (1 << 4) != 0 => Some(("gStatusConditionString_BurnJpn", 1)),
            40 if status & (1 << 5) != 0 => Some(("gStatusConditionString_IceJpn", 1)),
            12 if status2 & 0xf_0000 != 0 => Some(("gStatusConditionString_LoveJpn", 3)),
            _ => None,
        };
        if let Some((word, kind)) = cure {
            let ability = m.ability;
            match kind {
                1 => m.status = 0,
                2 => m.status2 &= !7,
                _ => m.status2 &= !0xf_0000,
            }
            // Called with battler 0 (battle_script_commands.c 4132): the record goes to battler 0 (2421-2422).
            record_ability(b, 0, ability);
            return Some((side, word));
        }
    }
    None
}

/// ABILITYEFFECT_SYNCHRONIZE and _ATK_SYNCHRONIZE (battle_util.c 2185-2216), at MOVEEND_SYNCHRONIZE_TARGET (the
/// target, `attacker` false) and MOVEEND_SYNCHRONIZE_ATTACKER: a SYNCHRONIZE holder that was just given a poison,
/// burn or paralysis gives it back (a toxic as a poison) through BattleScript_SynchronizeActivates, a primary
/// effect with the ability's marker; the marker of what was given is spent.
fn synchronize(b: &mut Battle, r: &mut Run, attacker: bool) -> bool {
    let holder = if attacker { r.actor } else { r.foe };
    let bit = hit_marker_bit("HITMARKER_SYNCHRONISE_EFFECT").unwrap_or(0);
    if b.mons[holder].ability != 28 || r.hit_marker & bit == 0 {
        return false;
    }
    r.hit_marker &= !bit;
    let mut effect = r.sync_effect & !(AFFECTS_USER | CERTAIN);
    // AB-1: FireRed's SYNCHRONIZE gives a toxic back as a plain poison (battle_util.c 2185-2216); today's form passes the
    // status on as it was (data/abilities.ts 4859-4866: `source.trySetStatus(status, target, ...)`, the bad poison kept;
    // generation 4's mod turns it into `psn`, mods/gen4/abilities.ts 510-520).
    if effect == 6 && !b.modern_abilities {
        effect = 2;
    }
    r.effect = if attacker { effect } else { effect | AFFECTS_USER };
    r.scr = holder;
    r.hit_marker |= hit_marker_bit("HITMARKER_STATUS_ABILITY_EFFECT").unwrap_or(0);
    record_ability(b, holder, 28);
    true
}

/// Cmd_moveend's cases (include/constants/battle_script_commands.h).
fn moveend_case(arg: &str) -> Option<u8> {
    const CASES: [&str; 18] = [
        "MOVEEND_RAGE", "MOVEEND_DEFROST", "MOVEEND_SYNCHRONIZE_TARGET", "MOVEEND_ON_DAMAGE_ABILITIES", "MOVEEND_IMMUNITY_ABILITIES",
        "MOVEEND_SYNCHRONIZE_ATTACKER", "MOVEEND_CHOICE_MOVE", "MOVEEND_CHANGED_ITEMS", "MOVEEND_ATTACKER_INVISIBLE",
        "MOVEEND_ATTACKER_VISIBLE", "MOVEEND_TARGET_VISIBLE", "MOVEEND_ITEM_EFFECTS_ALL", "MOVEEND_KINGSROCK_SHELLBELL",
        "MOVEEND_SUBSTITUTE", "MOVEEND_UPDATE_LAST_MOVES", "MOVEEND_MIRROR_MOVE", "MOVEEND_NEXT_TARGET", "MOVEEND_COUNT",
    ];
    CASES.iter().position(|c| *c == arg).map(|i| i as u8).or_else(|| arg.parse().ok().filter(|n: &u8| *n <= 17))
}
const MOVEEND_COUNT: u8 = 17;

/// The status1 bits jumpifstatus can test.
fn status1_bits(arg: &str) -> Option<u32> {
    // A mask of several, "A | B" (FACADE's).
    if arg.contains('|') {
        return arg.split('|').map(str::trim).try_fold(0, |all, one| Some(all | status1_bits(one)?));
    }
    Some(match arg {
        "STATUS1_SLEEP" => 7,
        "STATUS1_POISON" => 1 << 3,
        "STATUS1_BURN" => 1 << 4,
        "STATUS1_FREEZE" => 1 << 5,
        "STATUS1_PARALYSIS" => 1 << 6,
        "STATUS1_TOXIC_POISON" => 1 << 7,
        "STATUS1_PSN_ANY" => (1 << 3) | (1 << 7),
        "STATUS1_ANY" => 0xff,
        _ => return None,
    })
}

/// gMoveResultFlags by name.
fn result_flag(arg: &str) -> Option<u8> {
    Some(match arg {
        "MOVE_RESULT_MISSED" => MISSED,
        "MOVE_RESULT_SUPER_EFFECTIVE" => SUPER_EFFECTIVE,
        "MOVE_RESULT_NOT_VERY_EFFECTIVE" => NOT_VERY_EFFECTIVE,
        "MOVE_RESULT_DOESNT_AFFECT_FOE" => DOESNT_AFFECT_FOE,
        "MOVE_RESULT_FAILED" => FAILED,
        "MOVE_RESULT_FOE_ENDURED" => 1 << 6,
        "MOVE_RESULT_FOE_HUNG_ON" => 1 << 7,
        "MOVE_RESULT_NO_EFFECT" => NO_EFFECT,
        _ => return None,
    })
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

/// TryGetStatusString (battle_message.c 1784, used for {B_BUFF1} at 1854): a buffer holding one of
/// gStatusConditionStringsTable's Japanese status strings (battle_main.c 601) shows its English word. The buffer
/// holds the string's name here: the game's font has no Japanese, and the source never shows it either.
fn status_word(buffer: &str) -> Option<&'static str> {
    const TABLE: [(&str, &str); 7] = [
        ("gStatusConditionString_PoisonJpn", "poison"),
        ("gStatusConditionString_SleepJpn", "sleep"),
        ("gStatusConditionString_ParalysisJpn", "paralysis"),
        ("gStatusConditionString_BurnJpn", "burn"),
        ("gStatusConditionString_IceJpn", "ice"),
        ("gStatusConditionString_ConfusionJpn", "confusion"),
        ("gStatusConditionString_LoveJpn", "love"),
    ];
    TABLE.iter().find(|(jp, _)| *jp == buffer).map(|(_, en)| *en)
}

/// A battle line with FireRed's placeholders filled and its control codes read as spaces.
fn line(b: &Battle, data: &BattleData, text: &str, r: &Run) -> String {
    let (actor, foe, eff, move_id) = (r.actor, r.foe, r.eff, r.move_id.as_str());
    let name = |side: usize| {
        let n = b.mons[side].name.to_uppercase();
        // HANDLE_NICKNAME_STRING_CASE (battle_message.c 1807-1832): a prefix by the battler's side, the player's side none.
        if battle::side_of(side) == 0 { n } else if b.is_wild { format!("Wild {n}") } else { format!("Foe {n}") }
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
        // B_TXT_ATK_PREFIX1 to 3 and DEF_PREFIX1 to 3 (battle_message.c 2144-2180): the sText_AllyPkmnPrefix and
        // sText_FoePkmnPrefix strings they pick are all "Ally" and "Foe", by the battler's side.
        .replace("{B_ATK_PREFIX1}", if battle::side_of(actor) == 0 { "Ally" } else { "Foe" })
        .replace("{B_ATK_PREFIX2}", if battle::side_of(actor) == 0 { "Ally" } else { "Foe" })
        .replace("{B_ATK_PREFIX3}", if battle::side_of(actor) == 0 { "Ally" } else { "Foe" })
        .replace("{B_DEF_PREFIX1}", if battle::side_of(foe) == 0 { "Ally" } else { "Foe" })
        .replace("{B_DEF_PREFIX2}", if battle::side_of(foe) == 0 { "Ally" } else { "Foe" })
        .replace("{B_DEF_PREFIX3}", if battle::side_of(foe) == 0 { "Ally" } else { "Foe" })
        .replace("{B_SCR_ACTIVE_NAME_WITH_PREFIX}", &name(r.scr))
        .replace("{B_SCR_ACTIVE_ABILITY}", &ability(r.scr))
        .replace("{B_LAST_ITEM}", &r.last_item)
        .replace("{B_CURRENT_MOVE}", &move_name)
        .replace("{B_ACTIVE_NAME_WITH_PREFIX}", &name(actor))
        .replace("{B_BUFF1}", status_word(&r.buff1).unwrap_or(&r.buff1))
        .replace("{B_BUFF2}", &r.buff2)
        .replace("\\n", " ")
        .replace("\\l", " ")
        .replace("\\p", " ")
        // A line ending in a page break ("is disabled!\p") ends there.
        .trim_end()
        .to_string()
}

/// A FireRed battle line by its STRINGID, read as `line` reads one (its breaks and page ends as spaces), with each
/// placeholder of `fills` filled: the lines the ball's throw says (CH-3). None for an id the table lacks, or a line with
/// a placeholder left over.
pub fn text_of(data: &BattleData, id: &str, fills: &[(&str, &str)]) -> Option<String> {
    let mut text = data.strings.get(id).filter(|t| !t.is_empty())?.clone();
    for (from, to) in fills {
        text = text.replace(from, to);
    }
    let text = text.replace("\\n", " ").replace("\\l", " ").replace("\\p", " ").trim_end().to_string();
    (!text.contains('{')).then_some(text)
}

/// Shows a FireRed line. One with a placeholder the engine does not fill yet stops the move, named.
fn say(b: &mut Battle, data: &BattleData, id: &str, r: &Run) -> Result<(), String> {
    if let (Some(stat), "STRINGID_PKMNSXMADEYUSELESS") = (r.ability_raised, id) {
        // The ability's own line (the shape of STRINGID_PKMNRAISEDSPEED), in place of "made the move useless".
        let l = line(b, data, &format!("{{B_DEF_NAME_WITH_PREFIX}}'s {{B_DEF_ABILITY}}
raised its {stat}!"), r);
        b.log.push(l);
        b.note_line(Some(id));
        return Ok(());
    }
    if let Some(text) = data.strings.get(id).filter(|t| !t.is_empty()) {
        // Page by page, as FireRed's printer shows a string: a page followed by "\\p" waits for the button (its line carries
        // the page marker id), the last one carries the string's own id.
        let pages = page_waits(text);
        for (i, (page, _)) in pages.iter().enumerate() {
            let l = line(b, data, page, r);
            if l.contains('{') {
                return Err(format!("{}: the line {id} has a placeholder not built yet: {l}", r.move_id));
            }
            b.log.push(l);
            if i + 1 == pages.len() {
                b.note_line(Some(id));
            } else {
                b.note_line(Some(&page_id(id)));
            }
        }
        // The first battle: a stat fallen teaches OAK's second lesson (battle_controller_oak_old_man.c 1767-1773).
        if id == "STRINGID_DEFENDERSSTATFELL" && b.first_battle && b.flags & 2 == 0 {
            b.flags |= 2;
            say_oak(b, "gText_LoweringStats", "");
        }
    }
    Ok(())
}

/// FireRed writes "Player" where the save's own name goes in the two lines that end a trainer battle (sText_PlayerDefeatedLinkTrainerTrainer1,
/// sText_PlayerWhiteoutAgainstTrainer: they are the link battle's words, with no name to fill). Every expansion of a battle string takes the
/// save's name in that place (the owner's 0.17.4 find: "it says Player defeated").
pub fn name_the_player(text: &str, player: &str) -> String {
    text.replace("{B_PLAYER_NAME}", player)
}

/// The line that ends a trainer battle by `id` (STRINGID_PLAYERDEFEATEDTRAINER1 or STRINGID_PLAYERLOSTAGAINSTENEMYTRAINER's second page): the
/// save's name and the trainer's "{class} {name}" in their places, its first page's line break kept.
pub fn trainer_end_line(win: bool, player: &str, trainer: &str) -> String {
    let head = if win { "{B_PLAYER_NAME} defeated" } else { "{B_PLAYER_NAME} lost against" };
    format!("{}\n{trainer}!", name_the_player(head, player))
}

/// A FireRed battle string's pages, as the text says them (battle_message.c; the table of the engine's data): "\\p" ends a page,
/// "\\n" and "\\l" are line breaks, "{B_PLAYER_NAME}" is `player`. OAK's lessons in the first battle (battle_message.c
/// 507-515: gText_ForPetesSake, gText_InflictingDamageIsKey, gText_WinEarnsPrizeMoney and the rest) are such strings.
pub fn string_pages(id: &str, player: &str) -> Vec<String> {
    let Some(raw) = active().and_then(|all| all.strings.get(id)) else { return Vec::new() };
    page_waits(&name_the_player(raw, player)).into_iter().map(|(page, _)| page.replace("\\n", "\n").replace("\\l", "\n")).collect()
}

/// A string's pages as FireRed's text printer shows them, each with whether it waits for the button: the string is split at
/// every "\\p", and a page waits exactly when its text is followed by "\\p" (every page but the last, and the last only
/// when the string ends in it). A piece with no text is no page.
pub fn page_waits(raw: &str) -> Vec<(String, bool)> {
    let pieces: Vec<&str> = raw.split("\\p").collect();
    let last = pieces.len() - 1;
    pieces
        .iter()
        .enumerate()
        .filter(|(_, piece)| !piece.replace("\\n", "").replace("\\l", "").trim().is_empty())
        .map(|(i, piece)| ((*piece).to_string(), i < last))
        .collect()
}

/// The id a page that is followed by "\\p" carries when a string is said page by page (the last page carries the string's own).
pub fn page_id(id: &str) -> String {
    format!("{id}{PAGE_MARK}")
}
const PAGE_MARK: char = '#';
/// The id of a PERSON's own words said in a battle from the field's script (a trainer's defeat text, the rival's victory
/// text): not a string of the battle table, and every page of it waits for the button, as a person's line always does.
pub const SPEECH_ID: &str = "FIELD_SPEECH#";

/// Whether the line with this id waits for a button, from FireRed's text: a page marked as followed by "\\p" does; a string's
/// last page does when the string ends in "\\p" (text.c TextPrinterWaitWithDownArrow: A or B newly pressed). Everything
/// else passes by itself (printstring, then waitmessage's frames). For narration as for a person's words, for every string
/// of the table (BL-3226).
pub fn waits_for_button(id: &str) -> bool {
    if id.ends_with(PAGE_MARK) {
        return true;
    }
    active().and_then(|all| all.strings.get(id)).and_then(|raw| page_waits(raw).last().map(|(_, waits)| *waits)).unwrap_or(false)
}

/// Says a string of FireRed's by its pages, one line each, each carrying the string's id (so each waits as the string does).
pub fn say_oak(b: &mut Battle, id: &str, player: &str) {
    let pages = string_pages(id, player);
    let last = pages.len().saturating_sub(1);
    for (i, page) in pages.into_iter().enumerate() {
        // A page followed by "\\p" carries the marker id, the last one the string's own (it waits when the string ends in it).
        b.say(page, Some(&if i < last { page_id(id) } else { id.to_string() }));
    }
}

/// TrySetDestinyBondToHappen (battle_script_commands.c 7910-7919): a target under DESTINY BOND on the other side
/// arms HITMARKER_DESTINYBOND. From JumpIfMoveFailed (913-929) only when the move had effect.
fn arm_destiny_bond(b: &Battle, r: &mut Run, only_with_effect: bool) {
    if only_with_effect && r.out.result & NO_EFFECT != 0 {
        return;
    }
    if b.mons[r.foe].status2 & STATUS2_DESTINY_BOND != 0 && r.foe != r.actor {
        r.hit_marker |= hit_marker_bit("HITMARKER_DESTINYBOND").unwrap_or(0);
    }
}

/// GetImprisonedMovesCount (battle_util.c 425-445) for `side`'s `move_id`: the other side's IMPRISON user knows it.
fn imprisoned(b: &Battle, side: usize, move_id: &str) -> bool {
    // GetImprisonedMovesCount: any battler of the other side with IMPRISON up that knows the move.
    b.battlers().any(|o| {
        battle::side_of(o) != battle::side_of(side) && b.mons[o].status3 & battle::STATUS3_IMPRISONED_OTHERS != 0 && b.mons[o].moves.iter().any(|m| m == move_id)
    })
}

/// IsMonDisobedient (battle_util.c 3143-3252), called from Cmd_attackcanceler: a traded Pokemon of the player's (its original trainer is not
/// the player), never once the EARTHBADGE is held, disobeys above the level its badges allow: 10, 30 with the CASCADEBADGE, 50 with the
/// RAINBOWBADGE, 70 with the MARSHBADGE. The draws are FireRed's own, in its order (Random() & 255 for the first and the second roll, then
/// the third and the choices); there is no simulator draw to cross-check them with (no Gen 3 obedience in Showdown). Returns the script to go to
/// and whether the move goes on with it (result 2) or is stopped as missed (result 1); None when the Pokemon obeys. Link and Pokedude
/// battles are not in this game, and the fateful-encounter test is always true (no illegal MEW or DEOXYS).
fn disobedience(b: &mut Battle, data: &BattleData, r: &mut Run, actor: usize) -> Result<Option<(Then, bool)>, String> {
    if battle::side_of(actor) != 0 {
        return Ok(None);
    }
    let Some((owner_id, owner_name)) = b.owner.clone() else { return Ok(None) };
    let m = &b.mons[actor];
    if !crate::core::is_other_trainer(m.ot_id, m.ot_name.as_deref(), owner_id, &owner_name) || b.obedience_badges & (1 << 7) != 0 {
        return Ok(None);
    }
    let mut cap = 10u32;
    for (bit, level) in [(1, 30), (3, 50), (5, 70)] {
        if b.obedience_badges & (1 << bit) != 0 {
            cap = level;
        }
    }
    let level = u32::from(m.level);
    if level <= cap {
        return Ok(None);
    }
    let roll = |b: &mut Battle| u32::from(b.rng.next() & 255);
    if (level + cap) * roll(b) >> 8 < cap {
        return Ok(None);
    }
    // Not obedient.
    if r.move_id == "MOVE_RAGE" {
        b.mons[actor].status2 &= !(1 << 23); // STATUS2_RAGE
    }
    if b.mons[actor].status & 7 != 0 && matches!(r.move_id.as_str(), "MOVE_SNORE" | "MOVE_SLEEP_TALK") {
        return Ok(Some((Then::Goto("BattleScript_IgnoresWhileAsleep"), false)));
    }
    let calc = (level + cap) * roll(b) >> 8;
    if calc < cap && r.move_id != "MOVE_FOCUS_PUNCH" {
        // CheckMoveLimitations(MOVE_LIMITATIONS_ALL) with the slot chosen already ruled out.
        let moves = b.mons[actor].moves.clone();
        let chosen = moves.iter().position(|m| *m == r.chosen).unwrap_or(0);
        let mut unusable = 1u8 << chosen;
        for i in 0..4 {
            if moves.get(i).is_none_or(|m| m.is_empty() || m == "MOVE_NONE") || b.mons[actor].pp[i] == 0 || b.is_limited(actor, i) {
                unusable |= 1 << i;
            }
        }
        if unusable == 0xF {
            r.chooser = usize::from(b.rng.next() & 3);
            return Ok(Some((Then::Goto("BattleScript_MoveUsedLoafingAround"), false)));
        }
        let slot = loop {
            let s = usize::from(b.rng.next() & 3);
            if unusable & (1 << s) == 0 {
                break s;
            }
        };
        r.called = moves[slot].clone();
        r.foe = called_move_target(b, data, actor, &r.called.clone())?;
        return Ok(Some((Then::Goto("BattleScript_IgnoresAndUsesRandomMove"), true)));
    }
    let over = level - cap;
    let calc = roll(b) as i32;
    let m = &b.mons[actor];
    if (calc as u32) < over && m.status & 0xFF == 0 && m.ability != 72 && m.ability != 15 && !b.mons.iter().any(|x| x.status2 & 0x70 != 0) {
        return Ok(Some((Then::Goto("BattleScript_IgnoresAndFallsAsleep"), false)));
    }
    if calc - (over as i32) < over as i32 {
        r.foe = actor;
        r.self_hit = true;
        r.unable = true;
        b.unable[actor] = true;
        r.damage = i64::from(if b.modern_abilities { battle::base_damage(&b.mons[actor], &b.mons[actor], 40, 0, false) } else { battle::base_damage_self_hit(&b.mons[actor]) });
        return Ok(Some((Then::Goto("BattleScript_IgnoresAndHitsItself"), true)));
    }
    r.chooser = usize::from(b.rng.next() & 3);
    Ok(Some((Then::Goto("BattleScript_MoveUsedLoafingAround"), false)))
}

/// AtkCanceller_UnableToUseMove (battle_util.c), its steps in order, from where the last one left off. A step that
/// stops the move sends the script to its own; asleep-but-waking, a thaw and confusion without a hit come back to
/// attackcanceler (BattleScriptPushCursor) and the next step.
fn atk_canceller(b: &mut Battle, data: &BattleData, r: &mut Run) -> Option<Then> {
    const END: u8 = 15;
    let a = r.actor;
    while r.canceller < END {
        let step = r.canceller;
        r.canceller += 1;
        // CANCELLER_IMPRISONED's test, read before the user's own fields are borrowed.
        let sealed = step == 8 && imprisoned(b, a, &r.move_id);
        let mon = &mut b.mons[a];
        match step {
            // CANCELLER_FLAGS (battle_util.c 1260-1264): the user's DESTINY BOND and GRUDGE end as it moves again.
            0 => {
                mon.status2 &= !STATUS2_DESTINY_BOND;
                mon.status3 &= !STATUS3_GRUDGE;
            }
            // CANCELLER_ASLEEP: an UPROAR wakes it (not SOUNDPROOF), else one turn less (EARLY BIRD two).
            1 if mon.status & 7 != 0 => {
                let uproar = mon.ability != 43 && b.mons.iter().any(|m| m.status2 & 0x70 != 0);
                let mon = &mut b.mons[a];
                if uproar {
                    mon.status &= !7;
                    mon.status2 &= !(1 << 27);
                    r.chooser = 1; // B_MSG_WOKE_UP_UPROAR
                    return Some(Then::CursorCall("BattleScript_MoveUsedWokeUp"));
                }
                let sub = if mon.ability == 48 { 2 } else { 1 };
                if mon.status & 7 < sub {
                    mon.status &= !7;
                } else {
                    mon.status -= sub;
                }
                if mon.status & 7 != 0 {
                    if r.move_id != "MOVE_SNORE" && r.move_id != "MOVE_SLEEP_TALK" {
                        return Some(Then::Goto("BattleScript_MoveUsedIsAsleep"));
                    }
                } else {
                    mon.status2 &= !(1 << 27);
                    r.chooser = 0; // B_MSG_WOKE_UP
                    return Some(Then::CursorCall("BattleScript_MoveUsedWokeUp"));
                }
            }
            // CANCELLER_FROZEN: four in five stays frozen (a thawing move waits for the THAW step); else thaws.
            2 if mon.status & (1 << 5) != 0 => {
                if b.rng.told("onBeforeMove:1/5", |v| if v.as_bool().unwrap_or(false) { 0 } else { 1 }) % 5 != 0 {
                    if r.mv.effect != "EFFECT_THAW_HIT" {
                        r.hit_marker |= hit_marker_bit("HITMARKER_NO_ATTACKSTRING").unwrap_or(0);
                        return Some(Then::Goto("BattleScript_MoveUsedIsFrozen"));
                    }
                } else {
                    b.mons[a].status &= !(1 << 5);
                    r.chooser = 0; // B_MSG_DEFROSTED
                    return Some(Then::CursorCall("BattleScript_MoveUsedUnfroze"));
                }
            }
            // CANCELLER_TRUANT: loafing every other turn (the counter flips at the end of each turn).
            3 if mon.ability == 54 && b.truant[a] => {
                cancel_multi(b, a);
                r.out.result |= MISSED;
                r.chooser = 0; // B_MSG_LOAFING
                return Some(Then::Goto("BattleScript_MoveUsedLoafingAround"));
            }
            // CANCELLER_RECHARGE.
            4 if mon.status2 & (1 << 22) != 0 => {
                mon.status2 &= !(1 << 22);
                b.recharge_timer[a] = 0;
                cancel_multi(b, a);
                return Some(Then::Goto("BattleScript_MoveUsedMustRecharge"));
            }
            // CANCELLER_FLINCH.
            5 if mon.status2 & (1 << 3) != 0 => {
                mon.status2 &= !(1 << 3);
                b.unable[a] = true;
                cancel_multi(b, a);
                // STEADFAST (an added ability, D-376 step 3; the simulator's onFlinch, data/abilities.ts 4550-4558): its
                // SPEED one up as it flinches, with SPEED BOOST's own line (STRINGID_PKMNRAISEDSPEED).
                if b.mons[a].ability == 80 && b.mons[a].stages[2] < 12 {
                    b.mons[a].stages[2] += 1;
                    r.scr = a;
                    let _ = say(b, data, "STRINGID_PKMNRAISEDSPEED", r);
                }
                return Some(Then::Goto("BattleScript_MoveUsedFlinched"));
            }
            // CANCELLER_DISABLED (battle_util.c 1373-1384): the disabled move stops with "is disabled!".
            6 if b.disabled_move[a].as_deref() == Some(r.move_id.as_str()) => {
                r.scr = a;
                b.unable[a] = true;
                cancel_multi(b, a);
                return Some(Then::Goto("BattleScript_MoveUsedIsDisabled"));
            }
            // CANCELLER_TAUNTED (battle_util.c 1385-1394): a move without power stops ("can't use X after the TAUNT!").
            7 if b.taunt_timer[a] != 0 && r.mv.power == 0 => {
                b.unable[a] = true;
                cancel_multi(b, a);
                return Some(Then::Goto("BattleScript_MoveUsedIsTaunted"));
            }
            // CANCELLER_IMPRISONED (battle_util.c 1396-1404): a move the other side's IMPRISON user knows stops ("can't
            // use the sealed X!").
            8 if sealed => {
                b.unable[a] = true;
                cancel_multi(b, a);
                return Some(Then::Goto("BattleScript_MoveUsedIsImprisoned"));
            }
            // CANCELLER_CONFUSED: one turn less; still confused, half the time it hits itself (POUND's power 40 at
            // itself, the random multiplier in the script).
            9 if mon.status2 & 7 != 0 => {
                mon.status2 -= 1;
                if mon.status2 & 7 == 0 {
                    return Some(Then::CursorCall("BattleScript_MoveUsedIsConfusedNoMore"));
                }
                // MA-0: a told value is what the simulator's chance call returns. Its generation 3 confusion (gen4
                // conditions.ts 74, inherited) is `if (this.randomChance(1, 2)) return;`: true moves, false hits itself,
                // as FireRed's odd roll moves (CANCELLER_CONFUSED, Random() & 1). So true -> 1 here (review F1).
                // MB-6 with Modern's status rules: it hurts itself one time in three (Showdown conditions.ts confusion,
                // randomChance(33, 100): true hurts), so it moves on a draw of 33 to 99 out of 100.
                let moves = if b.modern_status {
                    b.rng.told("onBeforeMove:33/100", |v| if v.as_bool().unwrap_or(false) { 0 } else { 99 }) % 100 >= 33
                } else {
                    b.rng.told("onBeforeMove:1/2", |v| u16::from(v.as_bool().unwrap_or(true))) & 1 != 0
                };
                if moves {
                    r.chooser = 0;
                    return Some(Then::CursorCall("BattleScript_MoveUsedIsConfused"));
                }
                r.chooser = 1;
                r.foe = a;
                r.self_hit = true;
                r.damage = i64::from(if b.modern_abilities { battle::base_damage(&b.mons[a], &b.mons[a], 40, 0, false) } else { battle::base_damage_self_hit(&b.mons[a]) });
                b.unable[a] = true;
                return Some(Then::Goto("BattleScript_MoveUsedIsConfused"));
            }
            // CANCELLER_PARALYSED: one in four (its script ends a locked move).
            10 if mon.status & (1 << 6) != 0 && b.rng.told("onBeforeMove:1/4", |v| if v.as_bool().unwrap_or(false) { 0 } else { 1 }) % 4 == 0 => {
                b.unable[a] = true;
                return Some(Then::Goto("BattleScript_MoveUsedIsParalyzed"));
            }
            // CANCELLER_GHOST (battle_util.c 1451-1462): against an unidentified Tower GHOST the player's move stops ("is too
            // scared to move!") and so does the GHOST's own ("GHOST: Get out...").
            11 if b.ghost == battle::Ghost::Unknown => {
                r.chooser = 0;
                return Some(Then::Goto(if a == 0 { "BattleScript_TooScaredToMove" } else { "BattleScript_GhostGetOutGetOut" }));
            }
            // CANCELLER_IN_LOVE (battle_util.c 1463-1482): "is in love with X!", then half the time "immobilized by
            // love!" and the move ends (a locked move with it); else the move goes on.
            12 if mon.status2 & 0xf_0000 != 0 => {
                r.scr = ((mon.status2 & 0xf_0000) >> 16).trailing_zeros() as usize;
                if b.rng.next() & 1 != 0 {
                    return Some(Then::CursorCall("BattleScript_MoveUsedIsInLove"));
                }
                b.unable[a] = true;
                cancel_multi(b, a);
                return Some(Then::PushGoto("BattleScript_MoveUsedIsInLoveCantAttack".into(), "BattleScript_MoveUsedIsInLove"));
            }
            // CANCELLER_BIDE: a turn less; still storing ("is storing energy!"); at the end, twice the damage
            // taken back at whoever gave it, or "But it failed!" when there was none.
            13 if mon.status2 & (0b11 << 8) != 0 => {
                mon.status2 -= 1 << 8;
                if mon.status2 & (0b11 << 8) != 0 {
                    return Some(Then::Goto("BattleScript_BideStoringEnergy"));
                }
                if b.taken_damage[a] != 0 {
                    r.bide_damage = i64::from(b.taken_damage[a]) * 2;
                    r.foe = b.taken_by[a];
                    return Some(Then::Goto("BattleScript_BideAttack"));
                }
                return Some(Then::Goto("BattleScript_BideNoEnergyToAttack"));
            }
            // CANCELLER_THAW: a thawing move thaws its user.
            14 if mon.status & (1 << 5) != 0 && r.mv.effect == "EFFECT_THAW_HIT" => {
                mon.status &= !(1 << 5);
                r.chooser = 1; // B_MSG_DEFROSTED_BY_MOVE
                return Some(Then::CursorCall("BattleScript_MoveUsedUnfroze"));
            }
            _ => {}
        }
    }
    let _ = data;
    None
}

/// Cmd_critcalc: FOCUS ENERGY counts two, a high-critical move effect one, into sCriticalHitChance (16, 8, 4, 3,
/// 2); BATTLE ARMOR and SHELL ARMOR are tested before the draw, the first battle's gate after it. No Pokémon holds
/// an item in a battle yet, so SCOPE LENS, LUCKY PUNCH and STICK add nothing. MB-4 (b.modern_crit): the same stages
/// into the newest games' chances, 1/24, 1/8, 1/2 and always from stage 3 (Showdown battle-actions.ts critMult
/// [0, 24, 8, 2, 1], the ratio one above the stage, clamped at 4); the draw is made either way.
fn critcalc(b: &mut Battle, r: &Run, item: u8) -> bool {
    const FIRERED: [u16; 5] = [16, 8, 4, 3, 2];
    const MODERN: [u16; 4] = [24, 8, 2, 1];
    let table: &[u16] = if b.modern_crit { &MODERN } else { &FIRERED };
    let focus = b.mons[r.actor].status2 & (1 << 20) != 0;
    let high = matches!(r.mv.effect.as_str(), "EFFECT_HIGH_CRITICAL" | "EFFECT_SKY_ATTACK" | "EFFECT_BLAZE_KICK" | "EFFECT_POISON_TAIL");
    // The attacker's held item's stages (SCOPE LENS, LUCKY PUNCH, STICK; battle_script_commands.c 1189-1191, D-275).
    let chance = (2 * usize::from(focus) + usize::from(high) + usize::from(item)).min(table.len() - 1);
    if matches!(b.mons[r.foe].ability, 4 | 75) {
        return false;
    }
    // Cmd_critcalc (1200): none in the first battle until OAK's first lesson.
    b.rng.told("crit", |v| if v.as_bool().unwrap_or(false) { 0 } else { 1 }) % table[chance] == 0 && (!b.first_battle || b.flags & 1 != 0)
}

/// `dealt * num / den` rounded to the nearest, a half up (JavaScript's Math.round on a positive number).
fn round_share(dealt: u16, num: i64, den: i64) -> i64 {
    (2 * i64::from(dealt) * num + den) / (2 * den)
}

/// MB-5: the newest games' recoil (Showdown battle-actions.ts applyRecoilDamage, at least 1): STRUGGLE a quarter of
/// the user's most HP; DOUBLE-EDGE and the other third-share moves 33/100 of what the hit took (moves.ts recoil
/// [33, 100]); TAKE DOWN and the other quarter-share moves 1/4; each rounded to the nearest.
fn recoil_share(move_id: &str, effect: u8, dealt: u16, max_hp: u16) -> i64 {
    let share = if move_id == battle::STRUGGLE {
        round_share(max_hp, 1, 4)
    } else if effect == 38 {
        round_share(dealt, 33, 100)
    } else {
        round_share(dealt, 1, 4)
    };
    share.max(1)
}

/// MB-7 (b.modern_types): a move the newest types make no effect on its target (Showdown's powder immunity of GRASS,
/// moves.ts flags powder: SLEEP POWDER, STUN SPORE, POISON POWDER, SPORE, COTTON SPORE; and ELECTRIC's to paralysis
/// for a move that only paralyses: THUNDER WAVE, STUN SPORE, GLARE; and GHOST's to being held: MEAN LOOK, BLOCK, SPIDER WEB).
fn modern_immune(b: &Battle, r: &Run) -> bool {
    if !b.modern_types || r.foe == r.actor {
        return false;
    }
    let types = b.mons[r.foe].types;
    let powder = matches!(r.move_id.as_str(), "MOVE_SLEEP_POWDER" | "MOVE_STUN_SPORE" | "MOVE_POISON_POWDER" | "MOVE_SPORE" | "MOVE_COTTON_SPORE");
    // GHOST cannot be held by MEAN LOOK, BLOCK or SPIDER WEB (EFFECT_MEAN_LOOK; the simulator answers -immune).
    (powder && types.contains(&12)) || (r.mv.effect == "EFFECT_PARALYZE" && types.contains(&13)) || (r.mv.effect == "EFFECT_MEAN_LOOK" && types.contains(&7))
}

/// The argument FireRed gives the arrows (B_ANIM_STATS_CHANGE) for ONE stat changing by `change` stages: STAT_ANIM_PLUS1 15,
/// PLUS2 39, MINUS1 22, MINUS2 46 (battle_anim.h 41-44), plus the stat (STAT_ATK 1 to STAT_EVASION 7), less one. FireRed
/// works it out in Cmd_setgraphicalstatchangevalues (battle_script_commands.c 3934-3955) and writes the same value by hand
/// wherever a stat changes without that command: a move's effect (2531, 2552, 2573, 2594: the effect's own byte), SPEED
/// BOOST (battle_util.c 1861: 14 + STAT_SPEED), the stat berries (battle_util.c 2478, 2663: 14 + the stat; 2718: 0x21 + 6 +
/// the stat's index for the two-stage one) and a trainer's X item (battle_main.c 4212, not in the game yet). Every such
/// path here asks this one function. A change of more than two stages (today's TAIL GLOW) shows as two do.
fn stat_arrows_arg(stat: u8, change: i8) -> u8 {
    let value: u8 = match (change.unsigned_abs(), change < 0) {
        (0, _) => 0,
        (1, false) => 15,
        (_, false) => 39,
        (1, true) => 22,
        (_, true) => 46,
    };
    (stat + value).saturating_sub(1)
}

/// ChangeStatBuffs: changes one stat stage of the attacker or the target, with FireRed's checks in order, and
/// says whether it worked (STAT_CHANGE_WORKED) and where the script goes when an ability stops it. Nothing in a
/// battle can set Mist or Protect yet, so their checks never stop a change.
fn change_stat_buffs(b: &mut Battle, r: &mut Run, change: i8, stat: u8, flags: u8, ptr: &str) -> (bool, Then) {
    let active = if flags & AFFECTS_USER != 0 { r.actor } else { r.foe };
    let certain = flags & CERTAIN != 0;
    let rest = flags & !(AFFECTS_USER | CERTAIN | NOT_PROTECT_AFFECTED);
    let curse = r.move_id == "MOVE_CURSE";
    r.buff1 = STAT_NAMES[usize::from(stat)].into();
    let i = usize::from(stat) - 1;
    let ability = b.mons[active].ability;
    // SIMPLE (an added ability, Showdown's number 86; data/abilities.ts simple onChangeBoost): every stat change of its holder is
    // doubled, whoever made it (a move's, its own, an item's). The animation reads the doubled change too.
    let change = if b.modern_abilities && ability == 86 { change.saturating_mul(2) } else { change };
    r.stat.1 = change;
    let stopped_by = |r: &mut Run, script: &'static str, once: bool| -> (bool, Then) {
        if rest != ALLOW_PTR {
            return (false, Then::Next);
        }
        if once && r.stat_lowered[active] {
            return (false, Then::Jump(ptr.into()));
        }
        r.scr = active;
        if once {
            r.stat_lowered[active] = true;
        }
        (false, Then::PushGoto(ptr.into(), script))
    };
    if change < 0 {
        if b.mist_turns[battle::side_of(active)] != 0 && !certain && !curse {
            return stopped_by(r, "BattleScript_MistProtected", true); // MIST
        }
        // Each records the ability when its line is shown (6721, 6736, 6749).
        let shown = |b: &mut Battle, out: (bool, Then)| {
            if matches!(out.1, Then::PushGoto(..)) {
                record_ability(b, active, ability);
            }
            out
        };
        if matches!(ability, 29 | 73) && !certain && !curse {
            return shown(b, stopped_by(r, "BattleScript_AbilityNoStatLoss", true)); // CLEAR BODY, WHITE SMOKE
        }
        if keeps_accuracy(b, ability) && !certain && stat == 6 {
            return shown(b, stopped_by(r, "BattleScript_AbilityNoSpecificStatLoss", false)); // KEEN EYE, today's ILLUMINATE
        }
        if ability == 52 && !certain && stat == 1 {
            return shown(b, stopped_by(r, "BattleScript_AbilityNoSpecificStatLoss", false)); // HYPER CUTTER
        }
        if ability == 19 && rest == 0 {
            return (false, Then::Next); // SHIELD DUST
        }
        r.buff2 = format!("{}fell!", if change <= -2 { "harshly " } else { "" });
        r.chooser = if b.mons[active].stages[i] == 0 { 2 } else { usize::from(r.foe == active) };
    } else {
        r.buff2 = rose_words(i32::from(change));
        r.chooser = if b.mons[active].stages[i] == 12 { 2 } else { usize::from(r.foe == active) };
    }
    b.mons[active].stages[i] = (i16::from(b.mons[active].stages[i]) + i16::from(change)).clamp(0, 12) as u8;
    // B_MSG_STAT_WONT_INCREASE and B_MSG_STAT_WONT_DECREASE are both 2: FireRed tests the number.
    if r.chooser == 2 {
        if rest & ALLOW_PTR != 0 {
            r.out.result |= MISSED;
        } else {
            return (false, Then::Next);
        }
    }
    (true, Then::Next)
}

/// SetMoveEffect for the effects M3 has built, in FireRed's order of checks.
/// The line's choice when a status is given or an ability stops it: 1 (B_MSG_STATUSED_BY_ABILITY,
/// B_MSG_ABILITY_PREVENTS_ABILITY_STATUS) when an ability gave it, the marker then cleared; else 0.
fn statused_by(r: &mut Run) -> usize {
    let bit = hit_marker_bit("HITMARKER_STATUS_ABILITY_EFFECT").unwrap_or(0);
    let by = r.hit_marker & bit != 0;
    r.hit_marker &= !bit;
    usize::from(by)
}

/// A chance "num in den" the simulator names (`name`, e.g. "onDamagingHit:3/10"): FireRed's `Random() % den < num` (its
/// 1 in 3 is `% 3 == 0`, its 1 in 10 `% 10 == 0`), unless a comparison case is told: then the case's value for the
/// name, a bool (true: it happens) or the roll itself (0 to den - 1, a chance happens when below num), so a case can
/// stand on the boundary where two forms of one ability part (1 in 3 against 3 in 10). The generator moves on as
/// FireRed's would.
fn chance_roll(b: &mut Battle, name: &str, num: u16, den: u16) -> bool {
    b.rng.told(name, |v| v.as_u64().map_or(if v.as_bool().unwrap_or(false) { 0 } else { den - 1 }, |n| n as u16)) % den < num
}

/// What a told "secondary" or "hit" roll says as the number the engine reads (0 to 99): a bool, as before (true: the
/// effect happens or the move hits), or the roll itself, so a case can stand on the boundary of a chance (AB-8).
fn told_percent(v: &serde_json::Value) -> u16 {
    v.as_u64().map_or(if v.as_bool().unwrap_or(false) { 0 } else { 99 }, |n| n as u16)
}

/// AB-1 and AB-6 (a): the effects an ability adds to its holder's move, as (the effect's byte, its chance in a hundred),
/// today's form only (`modern_abilities`); the holder's ability gives the rows, `add_effects` applies them. STENCH
/// (data/abilities.ts 4603-4619, onModifyMove): a flinch at 10% for every move that is not a status move. FireRed's STENCH
/// adds nothing (no battle read: wild_encounter.c 340). Serene Grace and the abilities to come add their rows here.
fn ability_added_effects(b: &Battle, data: &BattleData, r: &Run) -> Vec<(u8, u16)> {
    let mut out = Vec::new();
    let status_move = match battle::category(&r.move_id) {
        Some(c) => c == battle::Category::Status,
        None => r.mv.power == 0,
    };
    if b.modern_abilities && b.mons[r.actor].ability == 1 && !status_move {
        out.push((8, 10)); // MOVE_EFFECT_FLINCH
    }
    // POISON TOUCH (data/abilities.ts poisontouch onSourceDamagingHit): a contact move poisons its target, 3 in 10; SHIELD DUST
    // stops it as it stops a secondary (set_move_effect).
    let contact = data.moves.get(&r.move_id).is_some_and(|m| m.flags.iter().any(|f| f == "FLAG_MAKES_CONTACT"));
    if b.mons[r.actor].ability == 143 && contact && !status_move {
        out.push((2, 30)); // MOVE_EFFECT_POISON
    }
    out
}

/// Whether the move already carries `effect` as a secondary: its script set it (`setmoveeffect`), its row has it
/// (`extra_secondaries`). Today only the flinch is told apart. What an ability adds is the ability's, rolled on each hit
/// of the move (`Run::added_flinch`, Showdown's secondary left on the move and rolled per hit).
fn carries(r: &Run, effect: u8) -> bool {
    effect == 8 && r.flinches
}

/// AB-6 (a): what an ability adds to its holder's move is added only to a move that does not carry that effect already
/// (Showdown: `secondary.volatileStatus === 'flinch'` ends STENCH's onModifyMove, abilities.ts 4613, and KING'S ROCK's,
/// items.ts 3232), and is marked (`added_flinch`) whether its chance comes or not, so everything that adds the same effect
/// later in this hit (the held KING'S ROCK) sees it; it is rolled again on the next hit of a multi-hit move. Each is the simulator's secondary roll (random(100) below the
/// chance); the effect is set as a secondary (SHIELD DUST stops it, a SUBSTITUTE, a fainted target and a target that
/// already moved leave it). Called where the move's damage was done, at MOVEEND_KINGSROCK_SHELLBELL.
fn add_effects(b: &mut Battle, data: &BattleData, r: &mut Run) -> Result<(), String> {
    for (effect, chance) in ability_added_effects(b, data, r) {
        if carries(r, effect) {
            continue;
        }
        r.added_flinch |= effect == 8;
        if b.rng.told("secondary", told_percent) % 100 < chance {
            let (eff, scr, chooser, own) = (r.eff, r.scr, r.chooser, r.effect);
            r.effect = effect;
            let then = set_move_effect(b, r, false, false)?;
            // A status the ability gives says so (POISON TOUCH's "was poisoned!"): its script, run with this move's battlers.
            if let (2, Then::Call(label) | Then::Goto(label)) = (effect, then) {
                let mut s = script_run(data, "BattleScript_EffectHit", r.actor, 0)?;
                (s.foe, s.eff, s.scr, s.chooser, s.move_id) = (r.foe, r.eff, r.scr, r.chooser, r.move_id.clone());
                s.pc = *data.labels.get(label).ok_or_else(|| format!("no label {label}"))?;
                interpret(b, data, s, 0)?;
            }
            (r.eff, r.scr, r.chooser, r.effect) = (eff, scr, chooser, own);
        }
    }
    Ok(())
}

/// ABILITYEFFECT_ON_DAMAGE (battle_util.c 1964-2085) for the target's contact abilities that give a status:
/// EFFECT SPORE (one in ten: sleep, poison or paralysis), POISON POINT, STATIC, FLAME BODY (one in three each),
/// on a contact move that had an effect and damaged the target in this action, the user still standing and not hit by
/// itself in confusion. The draws only once the rest holds, in the source's order. Sets the effect on the user
/// with the ability's marker; COLOR CHANGE and ROUGH SKIN (0.17.2) run their own scripts. CUTE CHARM's love
/// is below. AB-2: FireRed's lines first, today's form (`modern_abilities`) beside them in
/// `on_damage_ability_today`.
fn on_damage_ability(b: &mut Battle, data: &BattleData, r: &mut Run) -> Option<&'static str> {
    let (a, t) = (r.actor, r.foe);
    let contact = data.moves.get(&r.move_id).is_some_and(|m| m.flags.iter().any(|f| f == "FLAG_MAKES_CONTACT"));
    // CURSED BODY (an added ability): any damaging hit, contact or not.
    if b.mons[t].ability == 130 && r.out.result & NO_EFFECT == 0 && b.mons[a].hp != 0 && !r.self_hit && r.damaged[t] {
        cursed_body(b, data, r);
    }
    // COLOR CHANGE (battle_util.c 1966-1980; data/abilities.ts colorchange onAfterMoveSecondary, the same rule): a damaging move that
    // took effect, not STRUGGLE, that damaged the holder who still stands and is not of the move's type: the holder becomes that
    // type (contact or not). BattleScript_ColorChangeActivates says it.
    if b.mons[t].ability == 16
        && r.out.result & NO_EFFECT == 0
        && r.move_id != battle::STRUGGLE
        && r.mv.power != 0
        && r.damaged[t]
        && !b.mons[t].types.contains(&r.mv.move_type)
        && b.mons[t].hp != 0
        && !r.self_hit
    {
        let ty = r.mv.move_type;
        b.mons[t].types = [ty, ty];
        r.buff1 = TYPE_SHORT_NAMES.get(usize::from(ty)).copied().unwrap_or("???").into();
        record_ability(b, t, 16);
        return Some("BattleScript_ColorChangeActivates");
    }
    let holds = r.out.result & NO_EFFECT == 0
        && b.mons[a].hp != 0
        && !r.self_hit
        && r.damaged[t]
        && contact;
    if !holds {
        return None;
    }
    // ROUGH SKIN (battle_util.c 1981-1996): the attacker loses a sixteenth of its largest HP (at least 1); today's form
    // (data/abilities.ts roughskin: baseMaxhp / 8) an eighth. Passive damage through BattleScript_RoughSkinActivates.
    if b.mons[t].ability == 24 {
        let max = i64::from(b.mons[a].stats[0]);
        r.damage = (max / if b.modern_abilities { 8 } else { 16 }).max(1);
        record_ability(b, t, 24);
        return Some("BattleScript_RoughSkinActivates");
    }
    // TANGLING HAIR (data/abilities.ts tanglinghair onDamagingHit): no roll; the attacker's SPEED down one, as a stat change it is
    // given (CLEAR BODY, MIST and the rest stop it as they stop any). Under both rule sets: an Alolan form already owned keeps it (FV-6f).
    if b.mons[t].ability == 221 {
        r.effect = 24 | AFFECTS_USER; // MOVE_EFFECT_SPD_MINUS_1
        record_ability(b, t, 221);
        return Some("BattleScript_ApplySecondaryEffect");
    }
    if b.modern_abilities {
        return on_damage_ability_today(b, data, r);
    }
    // CUTE CHARM (2065-2083): the target still standing, one in three, then the user not OBLIVIOUS, the two of
    // different genders, neither genderless, the user not in love already: the user falls in love with it.
    if b.mons[t].ability == 56 {
        if b.mons[t].hp != 0 && chance_roll(b, "onDamagingHit:1/3", 1, 3) && b.mons[a].ability != 12 {
            let (ga, gt) = (gender(data, &b.mons[a]), gender(data, &b.mons[t]));
            if ga != gt && b.mons[a].status2 & 0xf_0000 == 0 && ga != 255 && gt != 255 {
                b.mons[a].status2 |= 1 << (16 + t);
                record_ability(b, t, 56);
                return Some("BattleScript_CuteCharmActivates");
            }
        }
        return None;
    }
    let holder = b.mons[t].ability;
    let effect = match holder {
        27 if chance_roll(b, "onDamagingHit:1/10", 1, 10) => {
            let mut e = 0;
            while e == 0 {
                // A told case names the one of three (the simulator's sample of sleep, paralysis, poison: 0, 1, 2).
                e = b.rng.told("onDamagingHit:sample", |v| [1, 3, 2][v.as_u64().unwrap_or(0).min(2) as usize]) & 3;
            }
            // MOVE_EFFECT_BURN (3) becomes MOVE_EFFECT_PARALYSIS (5).
            if e == 3 { 5 } else { e as u8 }
        }
        38 if chance_roll(b, "onDamagingHit:1/3", 1, 3) => 2,
        9 if chance_roll(b, "onDamagingHit:1/3", 1, 3) => 5,
        49 if chance_roll(b, "onDamagingHit:1/3", 1, 3) => 3,
        _ => return None,
    };
    give_by_ability(b, r, effect)
}

/// CURSED BODY (data/abilities.ts cursedbody onDamagingHit, today's form): a damaging hit at its holder disables the move that hit
/// the holder for 3 in 10, unless a move of the attacker is disabled already, or the move is STRUGGLE or has no PP left; the
/// disabling lasts as DISABLE's does (`disablelastusedattack`), with its line.
fn cursed_body(b: &mut Battle, data: &BattleData, r: &mut Run) {
    let (a, t) = (r.actor, r.foe);
    if b.disabled_move[a].is_some() || r.move_id == battle::STRUGGLE || !chance_roll(b, "onDamagingHit:3/10", 3, 10) {
        return;
    }
    let Some(slot) = b.mons[a].moves.iter().position(|m| *m == r.move_id) else { return };
    if b.mons[a].pp[slot] == 0 {
        return;
    }
    b.disabled_move[a] = Some(r.move_id.clone());
    b.disable_timer[a] = if b.modern_details {
        4
    } else {
        let n = b.rng.told("durationCallback:2-6", |v| (v.as_u64().unwrap_or(2) as u16).saturating_sub(2));
        (n & 3) as u8 + 2
    };
    record_ability(b, t, 130);
    r.buff1 = data.move_names.get(&r.move_id).cloned().unwrap_or_else(|| r.move_id.trim_start_matches("MOVE_").replace('_', " "));
    let foe = r.foe;
    r.foe = a;
    let _ = say(b, data, "STRINGID_PKMNMOVEWASDISABLED", r);
    r.foe = foe;
}

/// The status a contact ability gives its user, by the effect's byte: AFFECTS_USER and the ability's marker, the
/// ability said, through BattleScript_ApplySecondaryEffect.
fn give_by_ability(b: &mut Battle, r: &mut Run, effect: u8) -> Option<&'static str> {
    r.effect = effect | AFFECTS_USER;
    r.hit_marker |= hit_marker_bit("HITMARKER_STATUS_ABILITY_EFFECT").unwrap_or(0);
    let ability = b.mons[r.foe].ability;
    record_ability(b, r.foe, ability);
    Some("BattleScript_ApplySecondaryEffect")
}

/// AB-1: ON_DAMAGE's contact abilities in today's form (`modern_abilities`; the simulator's data/abilities.ts,
/// onDamagingHit). STATIC (4537-4545), POISON POINT (3345-3353) and FLAME BODY (1317-1325) give their status 3 in 10
/// (`randomChance(3, 10)`; FireRed's is 1 in 3); CUTE CHARM (798-808) falls in love 3 in 10 as well, the roll drawn
/// before anything else is asked (FireRed asks for its holder to stand first; here a holder that fainted gives no
/// love, the simulator drops it at once, its source gone); EFFECT SPORE (1161-1175) draws `random(100)` and gives sleep
/// below 11, paralysis below 21, poison below 30 (FireRed: 1 in 10, then one of the three), not to a GRASS user while
/// the newest types' powder immunity is on (`runStatusImmunity('powder')`, MB-7; no draw then).
fn on_damage_ability_today(b: &mut Battle, data: &BattleData, r: &mut Run) -> Option<&'static str> {
    let (a, t) = (r.actor, r.foe);
    let holder = b.mons[t].ability;
    let effect = match holder {
        56 => {
            if chance_roll(b, "onDamagingHit:3/10", 3, 10) && b.mons[t].hp != 0 && b.mons[a].ability != 12 {
                let (ga, gt) = (gender(data, &b.mons[a]), gender(data, &b.mons[t]));
                if ga != gt && b.mons[a].status2 & 0xf_0000 == 0 && ga != 255 && gt != 255 {
                    b.mons[a].status2 |= 1 << (16 + t);
                    record_ability(b, t, 56);
                    return Some("BattleScript_CuteCharmActivates");
                }
            }
            return None;
        }
        27 => {
            if b.modern_types && b.mons[a].types.contains(&12) {
                return None;
            }
            let roll = b.rng.told("onDamagingHit:100-undefined", |v| told_percent(v)) % 100;
            match roll {
                0..=10 => 1,
                11..=20 => 5,
                21..=29 => 2,
                _ => return None,
            }
        }
        38 if chance_roll(b, "onDamagingHit:3/10", 3, 10) => 2,
        9 if chance_roll(b, "onDamagingHit:3/10", 3, 10) => 5,
        49 if chance_roll(b, "onDamagingHit:3/10", 3, 10) => 3,
        _ => return None,
    };
    give_by_ability(b, r, effect)
}

/// GetGenderFromSpeciesAndPersonality (pokemon.c 2733-2747): 0 male, 254 female, 255 genderless. A kind that is
/// all male, all female or genderless is so; else female when its ratio (PERCENT_FEMALE(p), species_info.h 3:
/// min(254, p * 255 / 100), so 12.5 gives 31) is above the personality's low byte. A kind not found reads as
/// genderless (no infatuation).
pub fn gender(data: &BattleData, m: &battle::Mon) -> u8 {
    let ratio = species_of(data, m).and_then(|s| s.get("genderRatio")?.as_str().map(str::to_string)).unwrap_or_default();
    let threshold = match ratio.as_str() {
        "MON_MALE" => return 0,
        "MON_FEMALE" => return 254,
        "MON_GENDERLESS" => return 255,
        p => match p.strip_prefix("PERCENT_FEMALE(").and_then(|x| x.strip_suffix(')')).and_then(|x| x.parse::<f64>().ok()) {
            Some(percent) => (percent * 255.0 / 100.0).min(254.0) as u8,
            None => return 255,
        },
    };
    if threshold > (m.personality & 0xff) as u8 { 254 } else { 0 }
}

fn set_move_effect(b: &mut Battle, r: &mut Run, primary: bool, certain: bool) -> Result<Then, String> {
    let affects_user = r.effect & AFFECTS_USER != 0;
    r.effect &= !AFFECTS_USER;
    r.eff = if affects_user { r.actor } else { r.foe };
    // gBattleScripting.battler: the other one (2117-2127), whose ability a status given by an ability names.
    r.scr = if affects_user { r.foe } else { r.actor };
    let (e, effect) = (r.eff, r.effect);
    let sure = primary || certain;
    let by_ability = r.hit_marker & hit_marker_bit("HITMARKER_STATUS_ABILITY_EFFECT").unwrap_or(0) != 0;
    let modern_types = b.modern_types;
    let mon = &b.mons[e];
    let of_type = |t: u8| mon.types.contains(&t);
    if mon.ability == 19 && !by_ability && !primary && effect <= 9 {
        return Ok(Then::Next); // SHIELD DUST
    }
    if b.safeguard_turns[battle::side_of(e)] != 0 && !by_ability && !primary && effect <= 7 {
        return Ok(Then::Next);
    }
    if mon.hp == 0 || (mon.status2 & (1 << 24) != 0 && !affects_user && !r.bypass_sub) {
        return Ok(Then::Next); // fainted, or behind a substitute
    }
    // The terrains' onSetStatus (moves.ts): ELECTRIC keeps a grounded battler awake, MISTY keeps it from any status and from confusion; a
    // status move says so, a secondary effect is silent.
    if (effect == 1 && terrain_blocks_sleep(b, e)) || ((2..=7).contains(&effect) && b.terrain == 3 && terrain_grounded(b, e)) {
        if !primary {
            return Ok(Then::Next);
        }
        r.chooser = if b.terrain == 1 { 3 } else { 4 };
        return Ok(Then::Call("BattleScript_ModernTerrainBlocks"));
    }
    let (status, ability) = (mon.status, mon.ability);
    let sunny = weather_has_effect(b) && b.weather & WEATHER_SUN != 0;
    let changed = match effect {
        1 => {
            // An UPROAR keeps everyone awake but a SOUNDPROOF Pokémon.
            let uproar = ability != 43 && b.mons.iter().any(|m| m.status2 & 0x70 != 0);
            if status != 0 || uproar || matches!(ability, 72 | 15) {
                return Ok(Then::Next); // VITAL SPIRIT, INSOMNIA
            }
            cancel_multi(b, e);
            // FireRed's (Random() & 3) + 2: 2 to 5 (1 to 4 turns asleep); MB-6 with Modern's status rules: 2 to 4 (1 to 3
            // turns, Showdown conditions.ts slp random(2, 5)), the same count down after it.
            let drawn = b.rng.told("onStart:2-5", |v| (v.as_u64().unwrap_or(2) as u16).saturating_sub(2));
            b.mons[e].status |= u32::from(if b.modern_status { drawn % 3 } else { drawn & 3 }) + 2;
            r.chooser = statused_by(r);
            return Ok(Then::Call("BattleScript_MoveEffectSleep"));
        }
        // An ability's sure status (SYNCHRONIZE's) on a POISON or STEEL target (2198-2206, 2322-2330): "had no
        // effect", the marker kept.
        2 | 6 if (of_type(3) || of_type(8)) && by_ability && sure && ability != 17 => {
            r.chooser = 2; // B_MSG_STATUS_HAD_NO_EFFECT
            return Ok(Then::Call("BattleScript_PSNPrevention"));
        }
        2 | 6 if ability == 17 && sure => {
            record_ability(b, e, 17);
            r.chooser = statused_by(r); // B_MSG_ABILITY_PREVENTS_MOVE_STATUS (or _ABILITY_STATUS): IMMUNITY
            return Ok(Then::Call("BattleScript_PSNPrevention"));
        }
        2 => !of_type(3) && !of_type(8) && status == 0 && ability != 17,
        3 if ability == 41 && sure => {
            record_ability(b, e, 41);
            r.chooser = statused_by(r); // WATER VEIL
            return Ok(Then::Call("BattleScript_BRNPrevention"));
        }
        // The same for a FIRE target of an ability's sure burn (2239-2247).
        3 if of_type(10) && by_ability && sure => {
            r.chooser = 2; // B_MSG_STATUS_HAD_NO_EFFECT
            return Ok(Then::Call("BattleScript_BRNPrevention"));
        }
        3 => !of_type(10) && ability != 41 && status == 0,
        // Nothing freezes in sunlight (noSunCanFreeze). A freeze ends a multi-turn move (below).
        4 => !sunny && !of_type(15) && status == 0 && ability != 40,
        5 if ability == 7 => {
            if sure {
                record_ability(b, e, 7);
                r.chooser = statused_by(r); // LIMBER
                return Ok(Then::Call("BattleScript_PRLZPrevention"));
            }
            false
        }
        // MB-7: an ELECTRIC Pokemon cannot be paralysed with the newest types' immunities.
        5 if modern_types && of_type(13) => false,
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
            b.mons[e].status2 |= u32::from(b.rng.told("onStart:2-6", |v| (v.as_u64().unwrap_or(2) as u16).saturating_sub(2)) % 4 + 2);
            return Ok(Then::Call("BattleScript_MoveEffectConfusion"));
        }
        8 => {
            if mon.status2 & (1 << 3) != 0 {
                return Ok(Then::Next);
            }
            if ability == 39 {
                // INNER FOCUS: said only when the flinch was sure.
                if sure {
                    record_ability(b, e, 39);
                }
                return Ok(if sure { Then::Goto("BattleScript_FlinchPrevention") } else { Then::Next });
            }
            if r.foe_moves_later {
                b.mons[e].status2 |= 1 << 3;
            }
            return Ok(Then::Next);
        }
        // ATTACK to evasion, +1, -1, +2 or -2: ChangeStatBuffs without ALLOW_PTR or CERTAIN, so an ability that
        // stops it says nothing.
        e if stat_effect(e).is_some() => {
            let (stat, change) = stat_effect(e).unwrap_or_default();
            let user = if affects_user { AFFECTS_USER } else { 0 };
            let (worked, _) = change_stat_buffs(b, r, change, stat, user, "");
            // SetMoveEffect gives the arrows their argument itself here: the effect's own byte without its two flags
            // (battle_script_commands.c 2531, 2552, 2573, 2594), which is the stat and the way: `stat_arrows_arg`'s value.
            r.anim_arg1 = stat_arrows_arg(stat, change);
            return Ok(if !worked {
                Then::Next
            } else if change > 0 {
                Then::Call("BattleScript_StatUp")
            } else {
                Then::Call("BattleScript_StatDown")
            });
        }
        // UPROAR: locked in for two to five turns (one draw), with its line; everyone in the battle stays awake.
        10 => {
            if mon.status2 & 0x70 != 0 {
                return Ok(Then::Next);
            }
            b.mons[e].status2 |= 1 << 12;
            b.locked_move[e] = Some(r.move_id.clone());
            // MA-0 name (MB-8): the simulator's generation 3 uproar durationCallback random(2, 6): the count itself.
            let n = b.rng.told("durationCallback:2-6", |v| (v.as_u64().unwrap_or(2) as u16).saturating_sub(2));
            b.mons[e].status2 |= ((u32::from(n) & 3) + 2) << 4;
            return Ok(Then::Call("BattleScript_MoveEffectUproar"));
        }
        // WRAP: trapped for three to six turns (the counter runs down at the end of each turn), with the line of
        // the trapping move (gTrappingMoves' order: BIND, WRAP, FIRE SPIN, CLAMP, WHIRLPOOL, SAND TOMB).
        13 => {
            if mon.status2 & (0b111 << 13) != 0 {
                return Ok(Then::Next);
            }
            // MA-0 name (MB-8): the simulator's generation 3 partiallytrapped durationCallback random(3, 7).
            let count = if b.modern_details {
                // MB-8: the newest games' 4 or 5 turns (Showdown partiallytrapped durationCallback random(5, 7), the
                // count as FireRed counts it).
                u32::from(b.rng.told("durationCallback:5-7", |v| (v.as_u64().unwrap_or(5) as u16).saturating_sub(5)) % 2) + 5
            } else {
                let n = b.rng.told("durationCallback:3-7", |v| (v.as_u64().unwrap_or(3) as u16).saturating_sub(3));
                (u32::from(n) & 3) + 3
            };
            b.mons[e].status2 |= count << 13;
            b.wrapped_move[e] = Some(r.move_id.clone());
            const TRAPPING: [&str; 6] = crate::battle_data::FIRERED_TRAPPING;
            // MA-3 part 1: an added trapping move (Modern's gTrappingMoves) says its own line.
            r.chooser = r.trap_chooser.unwrap_or_else(|| TRAPPING.iter().position(|m| *m == r.move_id).unwrap_or(TRAPPING.len() - 1).min(TRAPPING.len() - 1));
            return Ok(Then::Call("BattleScript_MoveEffectWrap"));
        }
        // THRASH: locked into the move for two or three turns (one draw), then confused by fatigue (end of turn).
        53 => {
            if mon.status2 & (0b11 << 10) == 0 {
                b.mons[e].status2 |= 1 << 12;
                b.locked_move[e] = Some(r.move_id.clone());
                // MA-0 name (MB-8): the simulator's lockedmove onStart random(2, 4).
                let n = b.rng.told("onStart:2-4", |v| (v.as_u64().unwrap_or(2) as u16).saturating_sub(2));
                b.mons[e].status2 |= ((u32::from(n) & 1) + 2) << 10;
            }
            return Ok(Then::Next);
        }
        // CHARGING: locked into the move for its second turn. RECHARGE: the next turn goes to recharging.
        12 | 29 => {
            let flag = status_flags(effect).map_or(0, |f| f.1);
            // MOVE_EFFECT_CHARGING (battle_script_commands.c 2476-2481): chargingTurn is set for this use of the move.
            if effect == 12 {
                r.charging_turn = true;
            }
            if mon.status2 & flag == 0 {
                b.mons[e].status2 |= flag;
                b.locked_move[e] = Some(r.move_id.clone());
                if effect == 29 {
                    b.recharge_timer[e] = 2;
                }
            }
            return Ok(Then::Next);
        }
        // ALL_STATS_UP (ANCIENT POWER, SILVER WIND) and SP_ATK_TWO_DOWN (OVERHEAT, PSYCHO BOOST): their scripts
        // (battle_script_commands.c 2682, 2765), no status flag to test first.
        34 => return Ok(Then::Call("BattleScript_AllStatsUp")),
        // RAPIDSPIN (2686): its script, rapidspinfree.
        35 => return Ok(Then::Call("BattleScript_RapidSpinAway")),
        // PREVENT_ESCAPE (MEAN LOOK, BLOCK, SPIDER WEB; 2673-2677): the target cannot run or switch (the user
        // leaving lifts it, send_in); NIGHTMARE (2678-2681): the target's nightmare.
        32 => {
            b.mons[r.foe].status2 |= 1 << 26;
            return Ok(Then::Next);
        }
        33 => {
            b.mons[r.foe].status2 |= 1 << 27;
            return Ok(Then::Next);
        }
        // E-1b RAGE (2606-2608): the user rages (STATUS2_RAGE), no line.
        30 => {
            b.mons[r.actor].status2 |= 1 << 23;
            return Ok(Then::Next);
        }
        // REMOVE_PARALYSIS (SMELLING SALT, battle_script_commands.c 2690-2706): the target's paralysis healed, with
        // its line; nothing without one.
        36 => {
            let t = r.foe;
            if b.mons[t].status & (1 << 6) == 0 {
                return Ok(Then::Next);
            }
            b.mons[t].status &= !(1 << 6);
            return Ok(Then::Call("BattleScript_TargetPRLZHeal"));
        }
        // STEAL_ITEM (THIEF, COVET; battle_script_commands.c 2610-2671): an opponent's never takes (not a link
        // battle, 2619-2627), nor one whose own item was knocked off (2628-2636); a target's STICKY HOLD keeps a held
        // item (BattleScript_StickyHoldActivates); a user holding something, or a target holding nothing, an ENIGMA
        // BERRY or mail, takes nothing; else the item goes from the target to the user ("X stole Y's ITEM!") and the
        // target's CHOICE BAND hold ends.
        // PAYDAY (PAY DAY; battle_script_commands.c 2455-2465): the player's side adds its level x 5 to gPaydayMoney (a u16,
        // full at 0xFFFF), given at the battle's end (Cmd_givepaydaymoney: the field); both sides say the coins line.
        11 => {
            if r.actor == 0 {
                b.payday_money = b.payday_money.saturating_add(b.mons[0].level.saturating_mul(5));
            }
            return Ok(Then::Call("BattleScript_MoveEffectPayDay"));
        }
        31 => {
            let (a, t) = (r.actor, r.foe);
            if a == 1 || b.mons[a].knocked_off {
                return Ok(Then::Next);
            }
            if b.mons[t].held_item.is_some() && b.mons[t].ability == 60 {
                record_ability(b, t, 60);
                r.with_ability = t;
                return Ok(Then::Goto("BattleScript_StickyHoldActivates"));
            }
            let item = b.mons[t].held_item.clone().unwrap_or_default();
            // MG-8: a Mega Stone held by its own kind cannot be taken (data/items.ts onTakeItem).
            if b.mons[a].held_item.is_some() || item.is_empty() || item == "ITEM_ENIGMA_BERRY" || item.ends_with("_MAIL") || crate::mega::item_locked(&b.mons[t]) {
                return Ok(Then::Next);
            }
            r.last_item = b.mons[t].held_item_name.clone();
            let target = &mut b.mons[t];
            let (name, id) = (std::mem::take(&mut target.held_item_name), std::mem::take(&mut target.held_item_id));
            target.held_item = None;
            let user = &mut b.mons[a];
            (user.held_item, user.held_item_name, user.held_item_id) = (Some(item), name, id);
            b.choiced_move[t] = None;
            return Ok(Then::Call("BattleScript_ItemSteal"));
        }
        // KNOCK_OFF (2731-2766): STICKY HOLD keeps a held item (its line); else a held item is gone for the battle
        // ("X knocked off Y's ITEM!"), the Pokemon marked so the party keeps it, and its CHOICE BAND hold ends.
        54 => {
            let e = r.eff;
            if b.mons[e].ability == 60 {
                if b.mons[e].held_item.is_none() {
                    return Ok(Then::Next);
                }
                record_ability(b, e, 60);
                r.with_ability = e;
                return Ok(Then::Goto("BattleScript_StickyHoldActivates"));
            }
            if b.mons[e].held_item.is_none() || crate::mega::item_locked(&b.mons[e]) {
                return Ok(Then::Next);
            }
            r.last_item = b.mons[e].held_item_name.clone();
            b.knock_off_active(e);
            b.choiced_move[e] = None;
            return Ok(Then::Call("BattleScript_KnockedOff"));
        }
        // ATK_DEF_DOWN (SUPERPOWER, 2707): its script, the user's ATTACK and DEFENSE one each.
        37 => return Ok(Then::Call("BattleScript_AtkDefDown")),
        59 => return Ok(Then::Call("BattleScript_SAtkDown2")),
        // RECOIL_25 (TAKE DOWN, STRUGGLE) and RECOIL_33 (DOUBLE-EDGE): a share of what the hit took, at least 1.
        // MB-5 (b.modern_fractions): the newest games' share, rounded to the nearest (recoil_share).
        14 | 38 => {
            r.damage = if let Some([n, d]) = r.recoil_share {
                // MA-3 part 2b: an added move's own share (HEAD SMASH 1/2), at least 1.
                round_share(r.hp_dealt, n, d).max(1)
            } else if b.modern_fractions {
                recoil_share(&r.move_id, effect, r.hp_dealt, b.mons[r.actor].stats[0])
            } else {
                i64::from((r.hp_dealt / if effect == 14 { 4 } else { 3 }).max(1))
            };
            return Ok(Then::Call("BattleScript_MoveEffectRecoil"));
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
    if effect == 4 {
        cancel_multi(b, e);
    }
    b.mons[e].status |= 1 << (effect + 1);
    r.chooser = statused_by(r); // B_MSG_STATUSED, or B_MSG_STATUSED_BY_ABILITY
    // For SYNCHRONIZE (2376-2386): a poison, toxic, burn or paralysis given is kept with the marker.
    if matches!(effect, 2 | 3 | 5 | 6) {
        r.sync_effect = effect;
        r.hit_marker |= hit_marker_bit("HITMARKER_SYNCHRONISE_EFFECT").unwrap_or(0);
    }
    Ok(Then::Call(match effect {
        2 => "BattleScript_MoveEffectPoison",
        3 => "BattleScript_MoveEffectBurn",
        4 => "BattleScript_MoveEffectFreeze",
        5 => "BattleScript_MoveEffectParalysis",
        _ => "BattleScript_MoveEffectToxic",
    }))
}

/// gBattleTextBuff2 of a stat that rose by `change` stages: sText_StatSharply, then gBattleText_Rose ("rose!", "sharply
/// rose!"). One place for the words: a move's stat change and an X item (item_use::stat_booster_lines) both use it.
pub fn rose_words(change: i32) -> String {
    format!("{}rose!", if change >= 2 { "sharply " } else { "" })
}

/// BattleScript_PlayerUseItem (battle_scripts_2.s): the script FireRed runs for the player's item, after its menu has
/// worked the effect out (`moveendcase 15`, `end`).
pub fn player_uses_item(b: &mut Battle, data: &BattleData) -> Result<(), String> {
    run_script(b, data, "BattleScript_PlayerUseItem", 0, 0)
}

/// Runs the move in `slot` of `actor`'s Pokémon against the other side: its effect's script from start to end.
pub fn run_move(b: &mut Battle, data: &BattleData, actor: usize, slot: usize) -> Result<Outcome, String> {
    run_move_in_turn(b, data, actor, slot, false)
}

/// `run_move`, told whether the foe still moves after it this turn (a flinch only counts then).
pub fn run_move_in_turn(b: &mut Battle, data: &BattleData, actor: usize, slot: usize, foe_moves_later: bool) -> Result<Outcome, String> {
    run_move_at(b, data, actor, slot, foe_moves_later, None)
}

/// The move that reaches the battle screen: `run_move_at`, and an error of the engine (a command or branch not built yet) never stops the
/// battle or the game. The turn goes on: the move says "But it failed!" (STRINGID_BUTITFAILED), and the error with the move, both Pokemon and
/// the game's version is written to crash-log.txt once for each move and error (battle-error-never-stops). `target` is `run_move_at`'s. Only the
/// question of a mid-move pick (AWAITING_PICK) still comes back as an error: the battle screen takes it as the stop it is.
pub fn run_move_or_fail(b: &mut Battle, data: &BattleData, actor: usize, slot: usize, foe_moves_later: bool, target: Option<usize>) -> Result<(), String> {
    match run_move_at(b, data, actor, slot, foe_moves_later, target) {
        // The player's pick in the middle of the move (BATON PASS, Battle::ask_mid_move) stops the run with its question: not a fault.
        Err(e) if e == AWAITING_PICK => Err(e),
        Err(e) => {
            move_failed(b, actor, slot, target, &e);
            Ok(())
        }
        Ok(_) => Ok(()),
    }
}

/// A move the engine could not play: says "But it failed!" and writes the error once (see `run_move_or_fail`).
pub fn move_failed(b: &mut Battle, actor: usize, slot: usize, target: Option<usize>, error: &str) {
    let move_id = b.mons.get(actor).and_then(|m| m.moves.get(slot)).cloned().unwrap_or_default();
    let foe = target.unwrap_or_else(|| battle::opposite(actor));
    let who = |i: usize| b.mons.get(i).map(|m| format!("{} L{}", m.species, m.level)).unwrap_or_default();
    let text = format!("{move_id} by {} on {} ({}): {error}; game version {}", who(actor), who(foe), if b.double { "double battle" } else { "single battle" }, env!("CARGO_PKG_VERSION"));
    note_failed_move(&move_id, error, &text);
    b.say("But it failed!", Some("STRINGID_BUTITFAILED"));
}

/// Every error `run_move_or_fail` met: (move, error), so crash-log.txt gets each once; the test reads them.
static FAILED_MOVES: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

fn note_failed_move(move_id: &str, error: &str, text: &str) {
    let mut seen = FAILED_MOVES.lock().unwrap_or_else(|p| p.into_inner());
    let key = (move_id.to_string(), error.to_string());
    if !seen.contains(&key) {
        seen.push(key);
        crate::crash_log::record("battle", text);
    }
}

/// The battler a move's effect reads as its target where the script says "the foe": gBattlerTarget in a double battle, the foe
/// facing the actor in a single one (the same battler there, so a single battle reads what it always read).
fn target_of(b: &Battle, r: &Run, actor: usize) -> usize {
    if b.double { r.foe } else { battle::opposite(actor) }
}

/// `run_move_in_turn` at a battler: `target` is gBattlerTarget as the double battle's turn resolved it (None: the foe
/// facing the actor, a single battle's only one). The move's script reads it as `r.foe` everywhere.
pub fn run_move_at(b: &mut Battle, data: &BattleData, actor: usize, slot: usize, foe_moves_later: bool, target: Option<usize>) -> Result<Outcome, String> {
    let move_id = b.mons[actor].moves.get(slot).cloned().ok_or("no move in that slot")?;
    let script = data.script_of(&move_id).ok_or_else(|| format!("{move_id} has no script"))?;
    let pc = *data.labels.get(script).ok_or_else(|| format!("no label {script}"))?;
    let mv = move_of(data, &move_id)?;
    let mut r = new_run(pc, actor, move_id, mv, foe_moves_later);
    if let Some(t) = target {
        (r.foe, r.eff) = (t, t);
    }
    // MODERN BATTLES' spread modifier (Showdown sim/battle-actions.ts 617, `targets.length > 1`): counted as the move starts, over
    // the living battlers it reaches: both foes (MOVE_TARGET_BOTH) or every other battler (MOVE_TARGET_FOES_AND_ALLY).
    if b.double && b.modern_formula {
        let reached = |foes_only: bool| b.battlers().filter(|&i| i != actor && b.mons[i].hp != 0 && (!foes_only || battle::side_of(i) != battle::side_of(actor))).count();
        r.spread_modern = match data.moves.get(&r.move_id).map(|m| m.target.as_str()) {
            Some("MOVE_TARGET_BOTH") => reached(true) > 1,
            Some("MOVE_TARGET_FOES_AND_ALLY") => reached(false) > 1,
            _ => false,
        };
    }
    // PARENTAL BOND (MODERN's row): a damaging single-target move hits twice, where its script comes to BattleScript_EffectHit
    // (EFFECT_HIT's own and every effect that sets its mark and goes there: `jump` takes it to the bond's script).
    if b.modern_abilities && b.mons[actor].ability == 185 && !r.spread_modern && r.mv.power > 0 && data.labels.contains_key("BattleScript_ModernParentalHit") {
        r.parental = true;
        if script == "BattleScript_EffectHit" {
            r.pc = data.labels["BattleScript_ModernParentalHit"];
        }
    }
    r.bypass_sub = data.moves.get(&r.move_id).is_some_and(|m| m.bypass_substitute);
    // An added move's row can carry a flinch of its own (FIRE FANG, ICE FANG, THUNDER FANG), rolled after the script.
    r.flinches = data.moves.get(&r.move_id).is_some_and(|m| m.extra_secondaries.iter().any(|x| x.effect == "flinch"));
    r.trap_chooser = data.string_tables.get("gTrappingMoves").and_then(|t| t.iter().position(|m| *m == r.move_id));
    if let Some(row) = data.moves.get(&r.move_id) {
        (r.drain_share, r.recoil_share) = (row.drain, row.recoil);
    }
    // GetMoveTarget (battle_util.c): a MOVE_TARGET_USER move's target is its user (REST's sleep check reads it).
    if data.moves.get(&r.move_id).is_some_and(|m| m.target == "MOVE_TARGET_USER") {
        r.foe = actor;
    }
    // MOLD BREAKER (MODERN's row): the abilities of MOLD_BREAKABLE do not act against this move; set aside while it runs.
    let aside = mold_breaker_aside(b, actor);
    let done = run_and_finish(b, data, r, script, slot);
    for (i, ability) in aside {
        if b.mons[i].ability == 0 {
            b.mons[i].ability = ability;
        }
    }
    done
}

/// The abilities Showdown flags `breakable` (data/abilities.ts, numbers up to FireRed's 77): what MOLD BREAKER's move ignores.
pub const MOLD_BREAKABLE: [u8; 32] =
    [4, 5, 6, 7, 8, 10, 11, 12, 15, 17, 18, 19, 20, 21, 25, 26, 29, 31, 35, 39, 40, 41, 43, 47, 51, 52, 60, 63, 72, 73, 75, 77];

/// A MOLD BREAKER user's move takes the breakable abilities off every other battler for its length (sim/pokemon.ts
/// ignoringAbility); the list is what to put back.
fn mold_breaker_aside(b: &mut Battle, actor: usize) -> Vec<(usize, u8)> {
    let mut aside = Vec::new();
    if b.modern_abilities && b.mons[actor].ability == 104 {
        for i in b.battlers().collect::<Vec<_>>() {
            let a = b.mons[i].ability;
            if i != actor && MOLD_BREAKABLE.contains(&a) {
                aside.push((i, a));
                b.mons[i].ability = 0;
            }
        }
    }
    aside
}

/// gTypeNames (FireRed's six-letter type names, for gBattleTextBuff1's PREPARE_TYPE_BUFFER).
const TYPE_SHORT_NAMES: [&str; 18] =
    ["NORMAL", "FIGHT", "FLYING", "POISON", "GROUND", "ROCK", "BUG", "GHOST", "STEEL", "???", "FIRE", "WATER", "GRASS", "ELECTR", "PSYCHC", "ICE", "DRAGON", "DARK"];

/// Cmd_settypetorandomresistance (battle_script_commands.c 7699-7752) after its two failure tests: up to 1000
/// tries, each drawing Random() % 128 until it is at most the table's length counting TYPE_ENDTABLE (an entry
/// past the table matches nothing), for an entry of the type that hit the user, at most NOT_EFFECTIVE, whose
/// defending type the user is not; then FireRed's walk of the table, which tests the user against the
/// defending type of the LAST drawn entry (its `i`) but sets the walked entry's: the source's own slip, kept.
/// GetMoveTarget(move, NO_TARGET_OVERRIDE) (battle_util.c) for a move another calls (NATURE POWER, ASSIST: FireRed
/// sets gBattlerTarget from it, and REST's sleep check, SNATCH and the rest read that), one battler a side: a move at
/// its user aims at the user; MOVE_TARGET_SELECTED draws Random() % gBattlersCount (2) until the draw is not the user
/// (each draw named); every other target is the foe. A told draw that can never end the loop stops the move with its
/// name rather than looping.
/// sMovesForbiddenToCopy (battle_script_commands.c 707-729) to METRONOME_FORBIDDEN_END: what ASSIST and METRONOME
/// never call.
const FORBIDDEN_TO_COPY: [&str; 18] = [
    "MOVE_METRONOME", "MOVE_STRUGGLE", "MOVE_SKETCH", "MOVE_MIMIC", "MOVE_COUNTER", "MOVE_MIRROR_COAT", "MOVE_PROTECT", "MOVE_DETECT", "MOVE_ENDURE",
    "MOVE_DESTINY_BOND", "MOVE_SLEEP_TALK", "MOVE_THIEF", "MOVE_FOLLOW_ME", "MOVE_SNATCH", "MOVE_HELPING_HAND", "MOVE_COVET", "MOVE_TRICK", "MOVE_FOCUS_PUNCH",
];

/// FireRed's move numbers (include/constants/moves.h, through the core data's ids): MOVE_NONE 0 to MOVE_PSYCHO_BOOST
/// 354, MOVES_COUNT 355; a number with no move of the battle data is empty.
fn move_numbers(data: &BattleData) -> &'static Vec<String> {
    static TABLE: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut out = vec![String::new(); 355];
        for (k, n) in &crate::core::Data::source().ids {
            if k.starts_with("MOVE_") && usize::from(*n) < out.len() && data.moves.contains_key(k) {
                out[usize::from(*n)] = k.clone();
            }
        }
        out
    })
}

/// What a move that draws, calls or copies another may take (the planning session's ruling on #99, D-374): under
/// FireRed's rules FireRed's own moves alone (an added move never); under MODERN BATTLES any move the engine claims.
fn may_take(b: &Battle, data: &BattleData, m: &str) -> bool {
    if b.modern_details {
        claims(data, m, b.split)
    } else {
        move_numbers(data).iter().any(|x| x == m)
    }
}

/// A move another calls, run in place of the caller (METRONOME, MIRROR MOVE): gCurrentMove becomes it, the
/// "used" line may be said again (HITMARKER_ATTACKSTRING_PRINTED off), gBattlerTarget is GetMoveTarget's, and its
/// effect's script runs (gBattleScriptsForMoveEffects). gChosenMove stays the caller.
fn run_called_move(b: &mut Battle, data: &BattleData, r: &mut Run, actor: usize, called: &str) -> Result<(), String> {
    let script = data.script_of(called).ok_or_else(|| format!("{called} has no script"))?;
    let pc = *data.labels.get(script).ok_or_else(|| format!("no label {script}"))?;
    r.hit_marker &= !hit_marker_bit("HITMARKER_ATTACKSTRING_PRINTED").unwrap_or(0);
    r.move_id = called.into();
    r.mv = move_of(data, called)?;
    // D-374: the called move's own pass through a SUBSTITUTE (METRONOME or MIRROR MOVE calling a sound move).
    r.bypass_sub = data.moves.get(called).is_some_and(|m| m.bypass_substitute);
    r.foe = called_move_target(b, data, actor, called)?;
    r.pc = pc;
    Ok(())
}

/// gCurrentTurnActionNumber != gBattlersCount - 1: the move is not the last action of the turn (SNATCH, MAGIC COAT, PROTECT). A single battle's
/// `foe_moves_later` is the same fact for two battlers.
fn not_last_action(b: &Battle, r: &Run) -> bool {
    if b.double { b.action_number + 1 < b.mons.len() } else { r.foe_moves_later }
}

fn called_move_target(b: &mut Battle, data: &BattleData, actor: usize, move_id: &str) -> Result<usize, String> {
    if b.double {
        return get_move_target_double(b, data, actor, move_id);
    }
    match data.moves.get(move_id).map(|m| m.target.as_str()) {
        Some("MOVE_TARGET_USER") => Ok(actor),
        Some("MOVE_TARGET_SELECTED") => {
            for _ in 0..256 {
                let t = usize::from(b.rng.told("GetMoveTarget:0-1", |v| v.as_u64().unwrap_or(0) as u16) % 2);
                if t != actor {
                    return Ok(t);
                }
            }
            Err(format!("{move_id}: the told GetMoveTarget draw is always the user"))
        }
        _ => Ok(battle::opposite(actor)),
    }
}

/// GetMoveTarget (battle_util.c 3054-3120) for a move another move calls in a double battle (METRONOME, ASSIST, NATURE POWER): FOLLOW ME
/// first; a SELECTED move draws Random() % gBattlersCount until it is a living foe (an ELECTRIC one goes to the flank when a foe has
/// LIGHTNING ROD and the drawn one has not); a move at many starts at the left foe (the flank when that place is empty); RANDOM draws
/// one bit for the flank; at the user it is the user.
fn get_move_target_double(b: &mut Battle, data: &BattleData, actor: usize, move_id: &str) -> Result<usize, String> {
    let mv = data.moves.get(move_id).ok_or_else(|| format!("{move_id} is not a move of the data"))?;
    let foes = battle::side_of(actor) ^ 1;
    let followed = b.follow_me[foes].filter(|&t| b.mons[t].hp != 0);
    match mv.target.as_str() {
        "MOVE_TARGET_USER" | "MOVE_TARGET_USER_OR_SELECTED" => Ok(actor),
        "MOVE_TARGET_SELECTED" => {
            if let Some(t) = followed {
                return Ok(t);
            }
            let count = b.mons.len();
            let mut drawn = None;
            for _ in 0..256 {
                let t = usize::from(b.rng.told("GetMoveTarget:0-3", |v| v.as_u64().unwrap_or(0) as u16)) % count;
                if t != actor && battle::side_of(t) != battle::side_of(actor) && !b.absent[t] {
                    drawn = Some(t);
                    break;
                }
            }
            let mut t = drawn.ok_or_else(|| format!("{move_id}: the told GetMoveTarget draw never reaches a foe"))?;
            if mv.kind == "TYPE_ELECTRIC" && b.mons[t].ability != 31 && b.battlers().any(|i| battle::side_of(i) == foes && b.mons[i].ability == 31) {
                t ^= 2;
                let ability = b.mons[t].ability;
                record_ability(b, t, ability);
                b.lightning_rod_redirected[t] = true;
            }
            Ok(t)
        }
        "MOVE_TARGET_DEPENDS" | "MOVE_TARGET_BOTH" | "MOVE_TARGET_FOES_AND_ALLY" | "MOVE_TARGET_OPPONENTS_FIELD" => Ok(if b.absent[foes] { foes ^ 2 } else { foes }),
        "MOVE_TARGET_RANDOM" => {
            if let Some(t) = followed {
                return Ok(t);
            }
            let left = b.rng.told("GetMoveTarget:0-1", |v| v.as_u64().unwrap_or(0) as u16) & 1 != 0;
            let t = if left { foes } else { foes ^ 2 };
            Ok(if b.absent[t] { t ^ 2 } else { t })
        }
        other => Err(format!("{move_id}: the target kind {other} of a called move is not on the double battle engine")),
    }
}

fn random_resistance(b: &mut Battle, table: &[(u8, u8, u8)], hit_type: u8, user_types: [u8; 2]) -> Option<u8> {
    let count = table.len() + 1;
    let mut i = 0usize;
    for _ in 0..1000 {
        // Named for the comparison (E-1: every roll named); a told value past the table ends the draws at once.
        for _ in 0..256 {
            i = usize::from(b.rng.told("settypetorandomresistance:0-127", |v| v.as_u64().unwrap_or(0) as u16) % 128);
            if i <= count {
                break;
            }
        }
        if let Some(&(atk, def, mul)) = table.get(i) {
            if atk == hit_type && mul <= 5 && !user_types.contains(&def) {
                return Some(def);
            }
        }
    }
    let last_def = table.get(i).map_or(0xFF, |e| e.1);
    table
        .iter()
        .find(|&&(atk, _, mul)| atk != FORESIGHT && atk == hit_type && mul <= 5 && !user_types.contains(&last_def))
        .map(|e| e.1)
}

fn run_and_finish(b: &mut Battle, data: &BattleData, r: Run, script: &str, slot: usize) -> Result<Outcome, String> {
    let actor = r.actor;
    eprintln!("[engine] {} by side {actor} runs {script}", r.move_id);
    let before = b.mons[actor].stages;
    let pile = b.stockpile[actor];
    let move_id = r.move_id.clone();
    b.current_move = move_id.clone();
    let r = interpret(b, data, r, slot)?;
    // A called move (METRONOME, ASSIST, NATURE POWER) leaves gCurrentMove the called one.
    b.current_move = r.move_id.clone();
    if b.modern_details {
        modern_stockpile(b, actor, pile);
        modern_extra_boosts(b, actor, &move_id, before, &r.out);
    }
    row_stat_changes(b, data, &r)?;
    row_secondaries(b, data, &r)?;
    row_after(b, data, &r)?;
    // HandleAction_ActionFinished (battle_main.c 4468-4469): the user's own record of what landed on it ends with
    // its action (the user as the run left it: MAGIC COAT and SNATCH change it).
    b.last_landed[r.actor] = None;
    b.last_hit_type[r.actor] = 0;
    Ok(r.out)
}

/// MA-3 part 2b: an added move's second secondary (its row's extra_secondaries: the fangs' flinch), rolled apart
/// ("secondary", as the simulator rolls each of a move's secondaries) after the script when the hit landed, and
/// given through SetMoveEffect with FireRed's own checks (SHIELD DUST, a substitute, INNER FOCUS, the target still to
/// move this turn).
/// D-374, after an added move's script: FLARE BLITZ's recoil (its row's share on an effect whose script takes none,
/// FLAME WHEEL's: FireRed's own MOVE_EFFECT_RECOIL_33 on the user, BattleScript_MoveEffectRecoil), CLEAR SMOG's clearing
/// of the target's stat changes (with its line) and ROOST's FLYING type set aside until the turn ends (after a heal).
fn row_after(b: &mut Battle, data: &BattleData, r: &Run) -> Result<(), String> {
    let Some(row) = data.moves.get(&r.move_id) else { return Ok(()) };
    let worked = r.out.result & NO_EFFECT == 0;
    let recoil_effect = matches!(r.mv.effect.as_str(), "EFFECT_RECOIL" | "EFFECT_DOUBLE_EDGE");
    if row.recoil.is_some() && !recoil_effect && worked && r.hp_dealt != 0 && b.mons[r.actor].hp != 0 {
        let mut s = script_run(data, "BattleScript_EffectHit", r.actor, 0)?;
        (s.foe, s.move_id, s.hp_dealt, s.recoil_share) = (r.foe, r.move_id.clone(), r.hp_dealt, row.recoil);
        s.effect = AFFECTS_USER | 38; // MOVE_EFFECT_RECOIL_33 on the user (certain: set_move_effect's own argument)
        if let Then::Call(label) | Then::Goto(label) = set_move_effect(b, &mut s, true, true)? {
            s.pc = *data.labels.get(label).ok_or_else(|| format!("no label {label}"))?;
            interpret(b, data, s, 0)?;
        }
    }
    if row.clear_target_stages && worked && r.out.hit && r.foe < b.mons.len() && b.mons[r.foe].hp != 0 {
        b.mons[r.foe].stages = [6; 7];
        say(b, data, "STRINGID_MODERN_CLEAR_SMOG", r)?;
    }
    // D-374 (MM-5): after a move that worked, the user still standing leaves for the one chosen (U-TURN; the player's
    // choice is made with the move, Battle::baton_target; a trainer's next able one), passing nothing. A hit on a
    // SUBSTITUTE still sends it out (Showdown's selfSwitch asks only that the move worked), so out.hit is not asked.
    if row.self_switch && worked && b.mons[r.actor].hp != 0 {
        interpret(b, data, script_run(data, "BattleScript_ModernSelfSwitch", r.actor, 0)?, 0)?;
    }
    // D-374 (MM-5): after a hit that worked, a target still standing is forced out (DRAGON TAIL): in a wild battle the
    // battle ends, as ROAR ends it; a trainer's is replaced by a random able one (ROAR's own draw, "forcerandomswitch");
    // none, nothing. The newest games have no level test for it (ROAR's TryDoForceSwitchOut is FireRed's). A SUCTION
    // CUPS (ability 21) or rooted (INGRAIN) target is not moved, as ROAR's script asks before its force-out (Showdown's
    // onDragOut); the hit stands.
    if row.force_switch
        && worked
        && r.out.hit
        && r.foe < b.mons.len()
        && b.mons[r.foe].hp != 0
        && b.mons[r.foe].ability != 21
        && b.mons[r.foe].status3 & STATUS3_ROOTED == 0
    {
        let t = r.foe;
        let able = |b: &Battle, i: usize| i != b.party_active[t] && b.party_order[battle::side_of(t)].get(i).is_some_and(|m| m.hp != 0);
        let mut s = script_run(data, "BattleScript_ModernForceOut", r.actor, 0)?;
        s.foe = t;
        if b.is_wild {
            s.pc = *data.labels.get("BattleScript_ModernForceOutFlee").ok_or("no BattleScript_ModernForceOutFlee")?;
            interpret(b, data, s, 0)?;
        } else if (0..b.party_order[battle::side_of(t)].len()).any(|i| able(b, i)) {
            let mut slot = None;
            for _ in 0..256 {
                let i = usize::from(b.rng.told("forcerandomswitch:0-5", |v| v.as_u64().unwrap_or(0) as u16) % 6);
                if able(b, i) {
                    slot = Some(i);
                    break;
                }
            }
            b.forced_switch[t] = Some(slot.ok_or_else(|| format!("{}: the told forcerandomswitch slot is never one that can come in", r.move_id))?);
            interpret(b, data, s, 0)?;
        }
    }
    if row.roost && worked && r.out.result & FAILED == 0 && b.roost_types[r.actor].is_none() {
        let types = b.mons[r.actor].types;
        if types.contains(&2) {
            b.roost_types[r.actor] = Some(types);
            let other = if types[0] == 2 { types[1] } else { types[0] };
            let kept = if other == 2 { 0 } else { other }; // a FLYING-only Pokemon roosts as NORMAL
            b.mons[r.actor].types = [kept, kept];
        }
    }
    Ok(())
}

fn row_secondaries(b: &mut Battle, data: &BattleData, r: &Run) -> Result<(), String> {
    let Some(row) = data.moves.get(&r.move_id).filter(|m| !m.extra_secondaries.is_empty()) else {
        return Ok(());
    };
    if r.out.result & NO_EFFECT != 0 || !r.out.hit {
        return Ok(());
    }
    for x in &row.extra_secondaries {
        let effect = match x.effect.as_str() {
            "flinch" => 8, // MOVE_EFFECT_FLINCH
            other => return Err(format!("{}: extra secondary {other} is not built", r.move_id)),
        };
        if b.rng.told("secondary", told_percent) % 100 >= u16::from(x.chance) {
            continue;
        }
        let mut s = script_run(data, "BattleScript_EffectHit", r.actor, 0)?;
        (s.foe, s.move_id, s.foe_moves_later, s.effect) = (r.foe, r.move_id.clone(), r.foe_moves_later, effect);
        let _ = set_move_effect(b, &mut s, false, false)?;
    }
    Ok(())
}

/// MA-3 part 2 (MM-4): an added move's extra stat changes (its row's extra_stat_changes; Modern's rows only), after
/// its script, when the move worked (a damaging move hit; a status move had effect). A chance is one roll for all of
/// them, as one secondary ("secondary"). Each goes through ChangeStatBuffs: the user's own changes are certain
/// (AFFECTS_USER | CERTAIN), the target's are a move's effect on it (SHIELD DUST, CLEAR BODY and MIST stop them), and
/// FireRed's line follows from gStatUpStringIds or gStatDownStringIds, "won't go higher" included.
fn row_stat_changes(b: &mut Battle, data: &BattleData, r: &Run) -> Result<(), String> {
    let Some(row) = data.moves.get(&r.move_id).filter(|m| !m.extra_stat_changes.is_empty()) else {
        return Ok(());
    };
    let worked = r.out.result & NO_EFFECT == 0 && (row.power == 0 || r.out.hit);
    if !worked {
        return Ok(());
    }
    let mut rolled: Option<bool> = None;
    for c in &row.extra_stat_changes {
        if c.chance != 0 {
            let on = *rolled.get_or_insert_with(|| b.rng.told("secondary", told_percent) % 100 < u16::from(c.chance));
            if !on {
                continue;
            }
        }
        let side = if c.user { r.actor } else { r.foe };
        if b.mons[side].hp == 0 {
            continue;
        }
        let mut s = script_run(data, "BattleScript_EffectHit", r.actor, 0)?;
        (s.foe, s.move_id) = (r.foe, r.move_id.clone());
        let flags = if c.user { AFFECTS_USER | CERTAIN } else { 0 };
        let (changed, _) = change_stat_buffs(b, &mut s, c.stages, c.stat, flags, "");
        if changed || s.chooser == 2 {
            let table = if c.stages > 0 { "gStatUpStringIds" } else { "gStatDownStringIds" };
            let id = data.string_tables.get(table).and_then(|t| t.get(s.chooser)).cloned().ok_or_else(|| format!("no line {} in {table}", s.chooser))?;
            say(b, data, &id, &s)?;
        }
    }
    Ok(())
}

/// MB-8: the stat changes the newest games added to FireRed's moves, after FireRed's own (Showdown moves.ts): GROWTH
/// raises ATTACK with SP. ATK, CHARGE raises SP. DEF, RAPID SPIN raises SPEED after its hit. Each only when the
/// move worked (GROWTH's SP. ATK rose, CHARGE charged, RAPID SPIN hit), never past +6. The battle's lines for them
/// come with the game's wiring (0.8.0); the comparison reads the stages.
/// MB-8: STOCKPILE in the newest games also raises DEFENSE and SP. DEF one stage each for every stockpile (never past
/// +6), and SPIT UP and SWALLOW, spending the stockpile, take back exactly the stages it gave (Showdown's stockpile:
/// onStart and onAddStack boost def and spd, onEnd removes what the layers gained). `before`: the count before the move.
fn modern_stockpile(b: &mut Battle, actor: usize, before: u8) {
    let now = b.stockpile[actor];
    let (m, gain) = (&mut b.mons[actor], &mut b.stockpile_gain[actor]);
    for (k, stat) in [(0, 1), (1, 4)] {
        if now > before && m.stages[stat] < 12 {
            m.stages[stat] += 1;
            gain[k] += 1;
        } else if now == 0 && before > 0 {
            m.stages[stat] = m.stages[stat].saturating_sub(gain[k]);
            gain[k] = 0;
        }
    }
}

fn modern_extra_boosts(b: &mut Battle, actor: usize, move_id: &str, before: [u8; 7], out: &Outcome) {
    let m = &mut b.mons[actor];
    let stat = match move_id {
        "MOVE_GROWTH" if m.stages[3] > before[3] => 0,
        "MOVE_CHARGE" if m.status3 & STATUS3_CHARGED_UP != 0 => 4,
        "MOVE_RAPID_SPIN" if out.hit => 2,
        _ => return,
    };
    m.stages[stat] = (m.stages[stat] + 1).min(12);
}

fn new_run(pc: usize, actor: usize, move_id: String, mv: battle::Move, foe_moves_later: bool) -> Run {
    Run {
        pc,
        stack: vec![],
        actor,
        foe: battle::opposite(actor),
        chosen: move_id.clone(),
        called: String::new(),
        move_id,
        mv,
        out: Outcome::default(),
        damage: 0,
        hp_dealt: 0,
        multiplier: 1,
        effect: 0,
        eff: battle::opposite(actor),
        chooser: 0,
        foe_moves_later,
        trap_chooser: None,
        drain_share: None,
        recoil_share: None,
        stat: (0, 0),
        anim_arg1: 0,
        buff1: String::new(),
        buff2: String::new(),
        scr: actor,
        last_item: String::new(),
        stat_lowered: [false; 4],
        hits_left: 0,
        hits: 0,
        multihit_effect: 0,
        moveend_state: 0,
        moveend_again: false,
        hit_marker: 0,
        self_hit: false,
        damaged: [false; 4],
        sync_effect: 0,
        twoturn: 0,
        bide_damage: 0,
        painsplit_hp: 0,
        with_ability: 0,
        no_pressure: false,
        ability_raised: None,
        aerilate: false,
        dynamic_power: 0,
        anim_turn: 0,
        stat_anim_played: false,
        bypass_sub: false,
        triple_kick: 0,
        obeys: false,
        chosen_unavailable: false,
        miss_type: 0,
        comm0: 0,
        scr_counter: 0,
        turn_order: vec![0, 1],
        canceller: 0,
        modern_stab: false,
        modern_steps: 0,
        modern_screen: false,
        modern_burn: false,
        flinches: false,
        sturdy_line: false,
        added_flinch: false,
        unable: false,
        charging_turn: false,
        spread_modern: false,
        parental: false,
    }
}

/// A script's state for a script that is not a move's (the end of the turn): the battler it is about as the
/// attacker (gBattlerAttacker), the other as the target, and gBattleMoveDamage set beforehand.
fn script_run(data: &BattleData, label: &str, attacker: usize, damage: i64) -> Result<Run, String> {
    let pc = *data.labels.get(label).ok_or_else(|| format!("no label {label}"))?;
    let mut r = new_run(pc, attacker, "MOVE_NONE".into(), move_of(data, "MOVE_NONE")?, false);
    r.damage = damage;
    // DoBattlerEndTurnEffects sets HITMARKER_SKIP_DMG_TRACK before each step: what the end of the turn takes does
    // not count for BIDE (the first datahpupdate clears it). It sets HITMARKER_GRUDGE with it (battle_util.c 748,
    // 1066): a faint at the end of the turn never sets off a GRUDGE.
    r.hit_marker |= hit_marker_bit("HITMARKER_SKIP_DMG_TRACK").unwrap_or(0) | hit_marker_bit("HITMARKER_GRUDGE").unwrap_or(0);
    Ok(r)
}

/// A battler argument: BS_ATTACKER the attacker, BS_SCRIPTING gBattleScripting.battler, anything else the target.
fn who(r: &Run, arg: &str) -> usize {
    match arg {
        "BS_ATTACKER" => r.actor,
        "BS_SCRIPTING" => r.scr,
        // gEffectBattler (SetMoveEffect: the target, or the attacker for an effect that AFFECTS_USER: a contact ability's status is the
        // attacker's): the status animation and the icon are the one who got the status, not the ability's holder.
        "BS_EFFECT_BATTLER" => r.eff,
        _ => r.foe,
    }
}

/// The hold effect of a battler's item from the battle data's item_holds (ItemId_GetHoldEffect and its param).
fn held_of(b: &Battle, data: &BattleData, side: usize) -> Option<crate::engine_items::Held> {
    mon_held(data, &b.mons[side])
}

/// The same for any fighter, built or not (the caller gates).
pub(crate) fn mon_held(data: &BattleData, m: &battle::Mon) -> Option<crate::engine_items::Held> {
    let (effect, param) = data.item_holds.get(m.held_item.as_deref()?)?;
    (effect != "HOLD_EFFECT_NONE").then(|| crate::engine_items::Held { effect: effect.clone(), param: *param as u8 })
}

/// ItemBattleEffects(ITEMEFFECT_NORMAL, side, moveTurn) for the built held items (D-275; battle_util.c 2552-2843): STARF
/// through random_stat_up (it draws), the rest through engine_items::normal, then the item's own script. A hold
/// effect not built yet does nothing (the battle gate, BATTLE-every-move-in-one-go.md 5c, keeps such a battle off the
/// engine). MOVE_IS_PERMANENT is always true: TRANSFORM and MIMIC are not built.
fn items_normal(b: &mut Battle, data: &BattleData, side: usize, move_turn: bool) -> Result<(), String> {
    let Some(held) = held_of(b, data, side) else { return Ok(()) };
    if !crate::engine_items::built(Some(&held)) || b.mons[side].hp == 0 {
        return Ok(());
    }
    let used = if held.effect == "HOLD_EFFECT_RANDOM_STAT_UP" {
        crate::engine_items::random_stat_up(&b.mons[side], &held, move_turn, || b.rng.next())
    } else {
        // CalculatePPWithBonus: the move's PP plus a fifth for each PP Up.
        let (moves, ups) = (b.mons[side].moves.clone(), b.mons[side].pp_bonuses);
        let max_pp = |i: usize| {
            let base = moves.get(i).and_then(|m| move_of(data, m).ok()).map_or(0, |m| u16::from(m.pp));
            let n = u16::from((ups >> (2 * i)) & 3);
            (base + base * 20 * n / 100) as u8
        };
        crate::engine_items::normal(&mut b.mons[side], &held, move_turn, max_pp, |_| true)
    };
    match used {
        Some(used) => apply_item(b, data, side, &used),
        None => Ok(()),
    }
}

/// A battler's held item when its effect is built (the gate's rule, D-275); None for none or one not built yet.
fn built_held(b: &Battle, data: &BattleData, side: usize) -> Option<crate::engine_items::Held> {
    held_of(b, data, side).filter(|h| crate::engine_items::built(Some(h)))
}

/// ItemBattleEffects(ITEMEFFECT_MOVE_END) over the battlers in order (battle_util.c 2847-2992): the first built held
/// item that acts (a status berry, WHITE HERB), with what it did; the holder's state is changed. None when none acts.
fn items_move_end(b: &mut Battle, data: &BattleData) -> Option<(usize, crate::engine_items::Used)> {
    b.battlers().find_map(|side| {
        let held = held_of(b, data, side).filter(|h| crate::engine_items::built(Some(h)))?;
        crate::engine_items::move_end(&mut b.mons[side], &held).map(|u| (side, u))
    })
}

/// D-275: what a held item did (engine_items: `normal`, `move_end`, `white_herb`, ...) said and done by its own script for
/// its holder, as BattleScriptExecute runs it from ItemBattleEffects: the holder is the attacker and gBattleScripting.battler,
/// gLastUsedItem its item. engine_items has already given a heal; FireRed gives it at the script's datahpupdate
/// (gBattleMoveDamage negative), so it is taken back first and the script gives it, in its place among the lines. A
/// stat berry's raise is SET_STATCHANGER(stat, n, FALSE) for the script's statbuffchange.
pub(crate) fn apply_item(b: &mut Battle, data: &BattleData, holder: usize, used: &crate::engine_items::Used) -> Result<(), String> {
    b.mons[holder].hp -= used.healed;
    let mut r = script_run(data, used.script, holder, -i64::from(used.healed))?;
    r.scr = holder;
    r.last_item = b.mons[holder].held_item_name.clone();
    if let Some((stage, n)) = used.raise {
        r.stat = ((stage + 1) as _, n as i8);
        // ItemBattleEffects sets the arrows' argument with the stat changer (battle_util.c 2478, 2663, 2718).
        r.anim_arg1 = stat_arrows_arg(r.stat.0, r.stat.1);
    }
    interpret(b, data, r, 0).map(|_| ())
}

/// Runs a script that is not a move's, to its end.
fn run_script(b: &mut Battle, data: &BattleData, label: &str, attacker: usize, damage: i64) -> Result<(), String> {
    run_script_with(b, data, label, attacker, damage, String::new())
}
/// The same with gBattleTextBuff1 set (the trapping move's name).
fn run_script_with(b: &mut Battle, data: &BattleData, label: &str, attacker: usize, damage: i64, buff1: String) -> Result<(), String> {
    let mut r = script_run(data, label, attacker, damage)?;
    r.buff1 = buff1;
    interpret(b, data, r, 0).map(|_| ())
}

/// Showdown's Pokemon.isGrounded() (sim/pokemon.ts 2170-2182), in its order: GRAVITY, INGRAIN, SMACK DOWN and an IRON BALL ground a battler; a
/// FLYING type (ROOST has already taken it off this battler's types, and a ???/FLYING one that used ROOST stays grounded) does not; LEVITATE
/// does not; neither do MAGNET RISE, TELEKINESIS or an AIR BALLOON. The engine has INGRAIN (STATUS3_ROOTED), the types with ROOST's change
/// (roost_types) and LEVITATE; it has no GRAVITY, SMACK DOWN, IRON BALL, MAGNET RISE, TELEKINESIS or AIR BALLOON yet (each moves its own part
/// of this function in when it is built). The fly, dig and dive states are NOT part of it.
fn is_grounded(b: &Battle, i: usize) -> bool {
    let m = &b.mons[i];
    if m.status3 & STATUS3_ROOTED != 0 {
        return true; // INGRAIN
    }
    !m.types.contains(&2) && m.ability != 26
}
/// Showdown's isSemiInvulnerable(): in the air (FLY, BOUNCE), under the ground (DIG) or under the water (DIVE). PHANTOM FORCE, SHADOW FORCE
/// and SKY DROP are not built.
fn is_semi_invulnerable(b: &Battle, i: usize) -> bool {
    b.mons[i].status3 & (1 << 6 | 1 << 7 | 1 << 18) != 0
}
/// `isGrounded() && !isSemiInvulnerable()`, the test most of the terrains' conditions make (moves.ts electricterrain, grassyterrain, mistyterrain).
fn terrain_grounded(b: &Battle, i: usize) -> bool {
    is_grounded(b, i) && !is_semi_invulnerable(b, i)
}
/// Whether the terrain keeps this battler from falling asleep (ELECTRIC and MISTY: 1 and 3).
fn terrain_blocks_sleep(b: &Battle, i: usize) -> bool {
    matches!(b.terrain, 1 | 3) && terrain_grounded(b, i)
}

/// CalculateBaseDamage (pokemon.c 2392-2652) for the move `r` runs: its power (a dynamic one first) with the sports'
/// and the pinch abilities' changes, the screen of its branch, the held items on the raw stats, then the formula.
/// damagecalc multiplies it; SPIT UP (stockpiletobasedamage) takes it times the stockpile.
fn calculate_base_damage(b: &Battle, data: &BattleData, r: &mut Run, actor: usize) -> Result<u32, String> {
    let physical = physical(b, r)?;
    let weather = if weather_has_effect2(b) { b.weather } else { 0 };
    let mut power = if r.dynamic_power != 0 { r.dynamic_power } else { r.mv.power };
    // CalculateBaseDamage (pokemon.c 2492-2495): MUD SPORT on any battler halves an ELECTRIC move's
    // power, WATER SPORT a FIRE move's (ABILITYEFFECT_FIELD_SPORT, no HP test).
    if b.modern_details {
        // MB-8: the newest games' field sports take an ELECTRIC / FIRE move's power to 1352/4096
        // (Showdown chainModify([1352, 4096]), rounded half down as a modifier).
        if (r.mv.move_type == 13 && b.modern_sports[0] != 0) || (r.mv.move_type == 10 && b.modern_sports[1] != 0) {
            power = battle::modern_modify(u32::from(power), 1352, 4096) as u16;
        }
        // The added abilities' base-power changes (D-376 step 3; the simulator's onBasePower): TOUGH CLAWS a contact
        // move's 5325/4096 (data/abilities.ts 5068-5079), MEGA LAUNCHER a pulse move's 1.5 (2547-2558).
        let flag = |f: &str| data.moves.get(&r.move_id).is_some_and(|m| m.flags.iter().any(|x| x == f));
        let ability = b.mons[actor].ability;
        // HELPING HAND (Showdown data/moves.ts helpinghand, onBasePower chainModify(1.5)): the base power times 1.5.
        if b.helping_hand[actor] {
            power = battle::modern_modify(u32::from(power), 3, 2) as u16;
        }
        // TECHNICIAN (data/abilities.ts technician, the first of these by its priority): a power of 60 or less, as it
        // stands now, gets 1.5.
        if ability == 101 && power <= 60 {
            power = battle::modern_modify(u32::from(power), 3, 2) as u16;
        }
        // AERILATE's power (data/abilities.ts aerilate, onBasePower 4915/4096) for the move it turned FLYING.
        if r.aerilate {
            power = battle::modern_modify(u32::from(power), 4915, 4096) as u16;
        }
        if ability == 181 && flag("FLAG_MAKES_CONTACT") {
            power = battle::modern_modify(u32::from(power), 5325, 4096) as u16;
        }
        if ability == 178 && flag("FLAG_PULSE") {
            power = battle::modern_modify(u32::from(power), 3, 2) as u16;
        }
        // IRON FIST (data/abilities.ts ironfist, onBasePower 4915/4096): a punching move.
        if ability == 89 && flag("FLAG_PUNCH") {
            power = battle::modern_modify(u32::from(power), 4915, 4096) as u16;
        }
        // The terrains' onBasePower (moves.ts electricterrain, grassyterrain, mistyterrain; priority 6): ELECTRIC and GRASSY moves of a
        // grounded user 5325/4096; GRASSY halves EARTHQUAKE, BULLDOZE and MAGNITUDE on a grounded target; MISTY halves a DRAGON move on one.
        if b.terrain != 0 {
            // ELECTRIC's boost asks isGrounded() and not semi-invulnerable of the user, GRASSY's only isGrounded(); GRASSY's and MISTY's halving ask
            // both of the target.
            let user_on = terrain_grounded(b, actor);
            let target_on = terrain_grounded(b, r.foe);
            let user_grounded = is_grounded(b, actor);
            let move_type = r.mv.move_type;
            if (b.terrain == 1 && move_type == 13 && user_on) || (b.terrain == 2 && move_type == 12 && user_grounded && !matches!(r.move_id.as_str(), "MOVE_EARTHQUAKE" | "MOVE_BULLDOZE" | "MOVE_MAGNITUDE")) {
                power = battle::modern_modify(u32::from(power), 5325, 4096) as u16;
            } else if (b.terrain == 2 && matches!(r.move_id.as_str(), "MOVE_EARTHQUAKE" | "MOVE_BULLDOZE" | "MOVE_MAGNITUDE") && target_on) || (b.terrain == 3 && move_type == 16 && target_on) {
                power = battle::modern_modify(u32::from(power), 2048, 4096) as u16;
            }
        }
    } else if (r.mv.move_type == 13 && b.mons.iter().any(|m| m.status3 & STATUS3_MUDSPORT != 0))
        || (r.mv.move_type == 10 && b.mons.iter().any(|m| m.status3 & STATUS3_WATERSPORT != 0))
    {
        power /= 2;
    }
    // TECHNICIAN under FireRed's rules (FV-6f: an Alolan MEOWTH keeps its ability): the same 1.5 for a power of 60 or less,
    // as the modern order above gives it in its place.
    if !b.modern_details && b.mons[actor].ability == 101 && power <= 60 {
        power = (150 * u32::from(power) / 100) as u16;
    }
    // OVERGROW, BLAZE, TORRENT, SWARM (pokemon.c 2496-2503): at a third of the most HP or less, a GRASS,
    // FIRE, WATER or BUG move of the user's has half again its power.
    let user = &b.mons[actor];
    // AB-1, today's form: the same condition, but the simulator's onModifyAtk / onModifySpA (x1.5 on the attacking stat in
    // the chain below, data/abilities.ts 3125, 460, 5048, 4768), not the move's power.
    let pinch = user.hp <= user.stats[0] / 3 && matches!((user.ability, r.mv.move_type), (65, 12) | (66, 10) | (67, 11) | (68, 6));
    if pinch && !b.modern_abilities {
        power = (150 * u32::from(power) / 100) as u16;
    }
    // AB-1: today's attacking-stat chain (battle::Today): THICK FAT of the target (data/abilities.ts 5016-5035, either
    // category, by the move's type: x0.5), then the holder's FLASH FIRE (1342-1381: x1.5 on a FIRE move) and the pinch
    // abilities (x1.5).
    let mut today = battle::Today::default();
    // PLUS and MINUS (pokemon.c 2484-2487, ABILITY_ON_FIELD2 over every battler): FireRed's form pairs the attacker's with ANY battler on
    // the field holding the other (a foe too, a fainted one too); today's form (data/abilities.ts plus, minus: onModifySpA) needs an
    // ally holding either, standing (sim/pokemon.ts allies), so a single battle never has one.
    if !physical && b.modern_abilities {
        let ally = battle::partner(actor);
        if matches!(user.ability, 57 | 58) && b.double && ally < b.mons.len() && b.mons[ally].hp != 0 && !b.absent[ally] && matches!(b.mons[ally].ability, 57 | 58) {
            today.on = true;
            today = today.chained(6144);
        }
    } else if !physical {
        today.plus_minus = (user.ability == 57 && b.mons.iter().any(|m| m.ability == 58)) || (user.ability == 58 && b.mons.iter().any(|m| m.ability == 57));
    }
    if b.modern_abilities {
        today.on = true;
        if b.mons[r.foe].ability == 47 && matches!(r.mv.move_type, 10 | 15) {
            today = today.chained(2048);
        }
        if user.ability == 18 && user.flash_fire && r.mv.move_type == 10 {
            today = today.chained(6144);
        }
        if pinch {
            today = today.chained(6144);
        }
        // HUGE POWER and PURE POWER, today's form (data/abilities.ts hugepower, purepower: onModifyAtk, chainModify(2)): on the stat after its stage.
        if physical && matches!(user.ability, 37 | 74) {
            today = today.chained(8192);
        }
    }
    // REFLECT halves the physical branch, LIGHT SCREEN the special (by the split's branch, RULES s3).
    let screen = if physical { b.reflect_turns[battle::side_of(r.foe)] != 0 } else { b.light_screen_turns[battle::side_of(r.foe)] != 0 };
    // CalculateBaseDamage's held items (pokemon.c 2450-2477), on the raw stats before GUTS: the attacker's
    // type boost, then each kind's own item and CHOICE BAND's Attack (the in-battle kinds; built items
    // only, D-275). The formula then reads copies with those stats.
    let (ah, dh) = (built_held(b, data, actor), built_held(b, data, r.foe));
    let (mut atk, mut def) = (b.mons[actor].clone(), b.mons[r.foe].clone());
    // MA-3 part 1: the row's other stats (Modern's added moves). FOUL PLAY: the target's ATTACK and its
    // stage, the user's own items and abilities still applied to it; PSYSHOCK: a special move against
    // DEFENSE and its stage. Raw stats, before the items, as the simulator's stat reads.
    if let Some(row) = data.moves.get(&r.move_id) {
        if row.offensive_pokemon.as_deref() == Some("target") {
            (atk.stats[1], atk.stats[4]) = (def.stats[1], def.stats[4]);
            (atk.stages[0], atk.stages[3]) = (def.stages[0], def.stages[3]);
        }
        if row.defensive_stat.as_deref() == Some("def") {
            def.stats[5] = def.stats[2];
            def.stages[4] = def.stages[1];
        }
    }
    // HUGE POWER and PURE POWER (pokemon.c 2437-2438): the ATTACK doubled, before the badges and the items.
    if physical && !b.modern_abilities && matches!(atk.ability, 37 | 74) {
        atk.stats[1] = (2 * u32::from(atk.stats[1])).min(u32::from(u16::MAX)) as u16;
    }
    // S-8, the badges (CalculateBaseDamage, pokemon.c 2440-2447; ShouldGetStatBadgeBoost 2381-2382): on the player's
    // Pokemon only, before the held items and the stages, each times 1.1: BOULDERBADGE the attacker's ATTACK,
    // SOULBADGE the defender's DEFENSE, VOLCANOBADGE the attacker's SP. ATK and the defender's SP. DEF. Under
    // the badges the field gives (BADGE STAT BOOSTS: none in today's games, the pinned simulator has no badge rule).
    {
        let boost = |v: u16| (110 * u32::from(v) / 100).min(u32::from(u16::MAX)) as u16;
        if atk.badges & 1 != 0 {
            atk.stats[1] = boost(atk.stats[1]);
        }
        if def.badges & (1 << 4) != 0 {
            def.stats[2] = boost(def.stats[2]);
        }
        if atk.badges & (1 << 6) != 0 {
            atk.stats[4] = boost(atk.stats[4]);
        }
        if def.badges & (1 << 6) != 0 {
            def.stats[5] = boost(def.stats[5]);
        }
    }
    let (attack, sp_attack) = crate::engine_items::type_boost(ah.as_ref(), r.mv.move_type, atk.stats[1], atk.stats[4]);
    let held_stats = crate::engine_items::Stats { attack, defense: def.stats[2], sp_attack, sp_defense: def.stats[5] };
    let s = crate::engine_items::stat_items((ah.as_ref(), &atk.species), (dh.as_ref(), &def.species), false, held_stats);
    (atk.stats[1], atk.stats[4], def.stats[2], def.stats[5]) = (s.attack, s.sp_attack, s.defense, s.sp_defense);
    // E-1b: SELF-DESTRUCT and EXPLOSION halve the target's DEFENSE (CalculateBaseDamage, pokemon.c 2505-2507), after its
    // items and before its stages; not with the newest games' formula.
    if !b.modern_formula && r.mv.effect == "EFFECT_EXPLOSION" {
        // MARVEL SCALE's x1.5 comes first (pokemon.c 2490-2491), then the half (2505-2507): take it here and let the core skip it.
        if physical && !b.modern_abilities && def.ability == 63 && def.status != 0 {
            def.stats[2] = (150 * u32::from(def.stats[2]) / 100).min(u32::from(u16::MAX)) as u16;
            def.status = 0;
        }
        def.stats[2] /= 2;
    }
    let base = if b.modern_formula {
        // MB-3: the newest games' order; the screen waits for the end (adjustnormaldamage).
        r.modern_screen = screen && !r.out.critical;
        // MB-4: one and a half times for a critical hit with Modern's critical hits, else FireRed's two.
        let crit = if b.modern_crit { (3, 2) } else { (2, 1) };
        // MB-6: the burn's ATTACK cut waits for the end too (modern_final), with Modern's status rules.
        r.modern_burn = b.modern_status && physical && atk.status & (1 << 4) != 0 && atk.ability != 62;
        // FUR COAT (an added ability, D-376 step 3; the simulator's onModifyDef, data/abilities.ts furcoat): the DEFENSE
        // read against a hit doubled after its stage (battle-actions.ts 1761 then 1767), a physical move's or PSYSHOCK's.
        let reads_defense = physical || data.moves.get(&r.move_id).is_some_and(|m| m.defensive_stat.as_deref() == Some("def"));
        let fur_coat = def.ability == 169 && reads_defense;
        battle::base_damage_modern_today(&atk, &def, power, r.mv.move_type, r.out.critical, crit, physical, weather, r.move_id == "MOVE_SOLAR_BEAM", b.modern_status, fur_coat, if r.spread_modern { Some((3, 4)) } else if r.parental && r.hits >= 1 { Some((1, 4)) } else { None }, today)
    } else {
        // A double battle, FireRed's rules (CalculateBaseDamage, pokemon.c 2541-2554, 2591-2605): with both of the target's side's places
        // occupied (CountAliveMonsInBattle(BATTLE_ALIVE_DEF_SIDE) == 2, which counts the places not absent), a screen takes two thirds
        // and a MOVE_TARGET_BOTH move is halved (not MOVE_TARGET_FOES_AND_ALLY).
        let defenders = b.battlers().filter(|&i| battle::side_of(i) == battle::side_of(r.foe) && !b.absent[i]).count();
        let both = data.moves.get(&r.move_id).is_some_and(|m| m.target == "MOVE_TARGET_BOTH");
        let doubles = battle::Doubles { two_defenders: b.double && defenders == 2, spread_half: b.double && defenders == 2 && both, today };
        battle::base_damage_doubles(&atk, &def, power, r.mv.move_type, r.out.critical, physical, weather, r.move_id == "MOVE_SOLAR_BEAM", screen, doubles)
    };
    Ok(base)
}

/// The first battler, counting from 0, that is not `actor` and is not absent (gAbsentBattlerFlags): where EXPLOSION, SELF-DESTRUCT,
/// EARTHQUAKE and MAGNITUDE start their walk over the targets (Cmd_selectfirstvalidtarget, battle_script_commands.c 8532-8542;
/// Cmd_tryexplosion 6276-6283). In a single battle that is the foe, as `opposite(actor)` was.
fn first_valid_target(b: &Battle, actor: usize) -> usize {
    b.battlers().find(|&t| t != actor && !b.absent[t]).unwrap_or(b.mons.len())
}

/// The script interpreter: runs from `r.pc` to the script's end (`slot` is the move's, for ppreduce).
fn interpret(b: &mut Battle, data: &BattleData, mut r: Run, slot: usize) -> Result<Run, String> {
    let actor = r.actor;
    for _ in 0..10_000 {
        let Some((op, args)) = data.instructions.get(r.pc).cloned() else { return Err(format!("ran off the scripts at {}", r.pc)) };
        r.pc += 1;
        if let (Some(trace), Some(c)) = (b.show_trace.as_mut(), show_command(&op)) {
            trace.push(c);
        }
        let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let jump = |r: &mut Run, label: &str| -> Result<(), String> {
            let label = if r.parental && r.hits_left == 0 && label == "BattleScript_EffectHit" { "BattleScript_ModernParentalHit" } else { label };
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
                Then::Jump(label) => jump(r, &label),
                Then::CursorCall(label) => {
                    r.stack.push(r.pc - 1);
                    jump(r, label)
                }
                Then::PushGoto(back, label) => {
                    r.stack.push(*data.labels.get(&back).ok_or_else(|| format!("no label {back}"))?);
                    jump(r, label)
                }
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
            // Cmd_finishaction (the wild success of a forced switch: the battle is over): the script ends here.
            "end" | "end2" | "end3" | "finishaction" => break,
            // Cmd_moveend through its macros: each sets the state (setbyte sMOVEEND_STATE), then runs cases in
            // mode 0 (to the end), 1 (one case) or 2 (up to a case). A case that shows something pushes this
            // command and runs its script; on return the command goes on from the next case.
            "moveendall" | "moveendcase" | "moveendfrom" | "moveendto" | "moveendfromto" => {
                let case = |i: usize| moveend_case(arg(i)).ok_or_else(|| format!("{}: {op} {}", r.move_id, arg(i)));
                let (start, mode, stop) = match op.as_str() {
                    "moveendall" => (0, 0, 0),
                    "moveendcase" => (case(0)?, 1, 0),
                    "moveendfrom" => (case(0)?, 0, 0),
                    "moveendto" => (0, 2, case(0)?),
                    _ => (case(0)?, 2, case(1)?),
                };
                if !std::mem::take(&mut r.moveend_again) {
                    r.moveend_state = start;
                }
                let (mut shown, mut cured, mut synced, mut rage) = (false, false, false, false);
                let mut next_target = false;
                let mut contact: Option<&'static str> = None;
                let mut item: Option<&'static str> = None;
                while r.moveend_state != MOVEEND_COUNT && !shown {
                    // E-1b MOVEEND_MIRROR_MOVE (4284-4305): a move MIRROR MOVE can copy (the one first chosen) that obeyed and
                    // had effect on another battler not fainted is that one's last taken move.
                    if r.moveend_state == 15
                        && r.obeys
                        && actor != r.foe
                        && r.foe < b.mons.len()
                        && b.mons[r.foe].hp != 0
                        && r.out.result & NO_EFFECT == 0
                        && data.moves.get(&r.chosen).is_some_and(|m| m.flags.iter().any(|f| f == "FLAG_MIRROR_MOVE_AFFECTED"))
                    {
                        b.last_taken[r.foe] = Some(r.chosen.clone());
                    }
                    // E-1b MOVEEND_SUBSTITUTE (4226-4233): a SUBSTITUTE with no HP left is gone.
                    if r.moveend_state == 13 {
                        for i in b.battlers() {
                            if b.substitute_hp[i] == 0 {
                                b.mons[i].status2 &= !(1 << 24);
                            }
                        }
                    }
                    // E-1b MOVEEND_RAGE (4086-4100): a raging target of the other side hit by a damaging move with effect
                    // this action, below the most ATTACK: ATTACK +1, "<target>'s RAGE is building!".
                    let t = r.foe;
                    if r.moveend_state == 0
                        && t < b.mons.len()
                        && b.mons[t].status2 & (1 << 23) != 0
                        && b.mons[t].hp != 0
                        && actor != t
                        && r.out.result & NO_EFFECT == 0
                        && r.damaged[t]
                        && r.mv.power != 0
                        && b.mons[t].stages[0] < 12
                    {
                        b.mons[t].stages[0] += 1;
                        (shown, rage) = (true, true);
                    }
                    // MOVEEND_DEFROST: a damaging FIRE move thaws a frozen target.
                    if r.moveend_state == 1
                        && b.mons[t].status & (1 << 5) != 0
                        && b.mons[t].hp != 0
                        && r.out.damage != 0
                        && r.out.result & NO_EFFECT == 0
                        && (r.mv.move_type == 10 || data.moves.get(&r.move_id).is_some_and(|m| m.thaws_target))
                    {
                        b.mons[t].status &= !(1 << 5);
                        shown = true;
                    }
                    // MOVEEND_UPDATE_LAST_MOVES (battle_script_commands.c 4247-4259): gLastResultingMoves is the move
                    // when it obeyed, MOVE_UNAVAILABLE (None) when the canceller stopped it (sleep, freeze, flinch,
                    // confusion, paralysis, recharge, TRUANT); the user still in, not BATON PASS. gLastMoves (last_move)
                    // the same (4251-4260, M4 note 17): gChosenMove when it obeyed, else MOVE_UNAVAILABLE; after MIMIC
                    // gChosenMove is MOVE_UNAVAILABLE itself. MIMIC, DISABLE, SPITE, TORMENT and the AI read it, so a
                    // turn the canceller stopped leaves nothing for them to take.
                    // The same step (4243-4246), first: gLastPrintedMoves is gChosenMove when its "used" line was printed
                    // (SKETCH reads it), whoever stands.
                    if r.moveend_state == 14 && r.hit_marker & hit_marker_bit("HITMARKER_ATTACKSTRING_PRINTED").unwrap_or(0) != 0 {
                        b.last_printed[r.actor] = Some(if r.chosen_unavailable { MOVE_UNAVAILABLE.into() } else { r.chosen.clone() });
                    }
                    if r.moveend_state == 14 && b.mons[r.actor].hp != 0 && r.mv.effect != "EFFECT_BATON_PASS" {
                        b.last_resulting_move[r.actor] = r.obeys.then(|| r.move_id.clone());
                        b.mons[r.actor].last_move =
                            Some(if r.obeys && !r.chosen_unavailable { r.chosen.clone() } else { MOVE_UNAVAILABLE.into() });
                        // The same step (4262-4280): the target's gLastHitBy (unless it fainted), and its
                        // gLastLandedMoves and gLastHitByType when the move obeyed and had effect, else
                        // MOVE_UNAVAILABLE. A move at its own user lands on the user, whose record its own
                        // ActionFinished then clears, so only a move at the other side is kept.
                        let at_user = data.moves.get(&r.move_id).is_some_and(|m| m.target == "MOVE_TARGET_USER");
                        let t = r.foe;
                        if !at_user && t != r.actor {
                            if b.mons[t].hp != 0 {
                                b.last_hit_by[t] = Some(r.actor);
                            }
                            if r.obeys && r.out.result & NO_EFFECT == 0 {
                                // gChosenMove MOVE_UNAVAILABLE (after MIMIC) lands as itself, with no type (4267-4270).
                                if r.chosen_unavailable {
                                    b.last_landed[t] = Some(MOVE_UNAVAILABLE.into());
                                } else {
                                    b.last_landed[t] = Some(r.move_id.clone());
                                    b.last_hit_type[t] = r.mv.move_type;
                                }
                            } else {
                                b.last_landed[t] = Some("MOVE_UNAVAILABLE".into());
                            }
                        }
                    }
                    // MOVEEND_SYNCHRONIZE_TARGET (4121-4125) and MOVEEND_SYNCHRONIZE_ATTACKER (4137-4141), the state
                    // going on.
                    let at_attacker = r.moveend_state == 5;
                    if matches!(r.moveend_state, 2 | 5) && synchronize(b, &mut r, at_attacker) {
                        (shown, synced) = (true, true);
                    }
                    // MOVEEND_CHOICE_MOVE (4142-4163): an obeying CHOICE BAND holder not yet held to a move is held to the
                    // one chosen (no called move is built, so gChosenMove is the move), never STRUGGLE, and not a BATON
                    // PASS that worked; then the hold ends if the move is no longer its own.
                    if r.moveend_state == 6 {
                        let band = built_held(b, data, actor).is_some_and(|h| h.effect == "HOLD_EFFECT_CHOICE_BAND");
                        if r.obeys && band && r.move_id != battle::STRUGGLE && b.choiced_move[actor].is_none()
                            && !(r.mv.effect == "EFFECT_BATON_PASS" && r.out.result & FAILED == 0)
                        {
                            // After MIMIC gChosenMove is MOVE_UNAVAILABLE whether or not it copied (Cmd_mimicattackcopy),
                            // which is no move of the holder's: the hold ends at once (4155-4160), never on MIMIC.
                            b.choiced_move[actor] = (!r.chosen_unavailable).then(|| r.chosen.clone());
                        }
                        if b.choiced_move[actor].as_ref().is_some_and(|c| !b.mons[actor].moves.contains(c)) {
                            b.choiced_move[actor] = None;
                        }
                    }
                    // MOVEEND_ON_DAMAGE_ABILITIES (4126-4130): the target's contact ability, the state going on.
                    if r.moveend_state == 3 {
                        if let Some(label) = on_damage_ability(b, data, &mut r) {
                            (shown, contact) = (true, Some(label));
                        }
                    }
                    // MOVEEND_IMMUNITY_ABILITIES (battle_script_commands.c 4131-4136): a cure shows its line and the
                    // case runs again (the state stays), until no battler has one.
                    if r.moveend_state == 4 {
                        if let Some((side, word)) = immunity_cure(b) {
                            r.scr = side;
                            r.buff1 = word.into();
                            (shown, cured) = (true, true);
                        }
                    }
                    // MOVEEND_ITEM_EFFECTS_ALL (4176-4181; ITEMEFFECT_MOVE_END, battle_util.c 2847-2992): each battler in
                    // turn, a status berry or WHITE HERB acts and runs its Ret script with gBattleScripting.battler (not
                    // the attacker) set to the holder; the case runs again (the state stays) until none acts.
                    if r.moveend_state == 11 {
                        if let Some((side, used)) = items_move_end(b, data) {
                            r.scr = side;
                            r.last_item = b.mons[side].held_item_name.clone();
                            (shown, item) = (true, Some(used.script));
                        }
                    }
                    // MOVEEND_KINGSROCK_SHELLBELL (4182-4186; ITEMEFFECT_KINGSROCK_SHELLBELL, battle_util.c 2996-3031), only
                    // while gBattleMoveDamage is not 0: the attacker's KING'S ROCK draws after its conditions and may
                    // flinch the target (SetMoveEffect(FALSE, 0), no line); its SHELL BELL gives back dealt / param with
                    // BattleScript_ItemHealHP_Ret. The state goes on either way.
                    if r.moveend_state == 12 {
                        let held = built_held(b, data, actor);
                        let move_damage = r.damage.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
                        let had_effect = r.out.result & NO_EFFECT == 0;
                        // AB-6 (a): what the attacker's ability adds to its move (today's STENCH: a flinch, 10 in 100),
                        // as the held KING'S ROCK's below: a hit that did damage to another battler; the chance is the
                        // simulator's secondary roll (random(100) below the chance), the effect set as a secondary
                        // (SHIELD DUST stops it, a SUBSTITUTE, a fainted target and a target that already moved leave it).
                        r.added_flinch = false;
                        if had_effect && move_damage != 0 && r.out.damage != 0 && r.damaged[r.foe] && r.foe != actor {
                            add_effects(b, data, &mut r)?;
                        }
                        // Today's rules: a move that carries a flinch already (its own, or one an ability added above) is given none by the
                        // KING'S ROCK (items.ts 3232).
                        let kings_rock_sees_it = b.modern_abilities && (carries(&r, 8) || r.added_flinch);
                        if !kings_rock_sees_it && crate::engine_items::kings_rock_draws(held.as_ref(), move_damage, had_effect, r.out.damage != 0) {
                            let roll = b.rng.told("kingsrock", told_percent) % 100;
                            let affected = data.moves.get(&r.move_id).is_some_and(|m| m.flags.iter().any(|f| f == "FLAG_KINGS_ROCK_AFFECTED"));
                            // AB-1, today's SERENE GRACE (data/abilities.ts 4129-4140, onModifyMove at priority -2, after the item's
                            // own at -1, items.ts 3226-3236): the held KING'S ROCK's chance doubled too; FireRed's does not touch it.
                            let doubled = b.modern_abilities && b.mons[actor].ability == 32;
                            let king = held.as_ref().map(|h| crate::engine_items::Held { param: if doubled { h.param.saturating_mul(2) } else { h.param }, ..h.clone() });
                            if king.as_ref().is_some_and(|h| crate::engine_items::kings_rock(h, roll, affected, b.mons[r.foe].hp)) {
                                r.effect = 8; // MOVE_EFFECT_FLINCH
                                set_move_effect(b, &mut r, false, false)?;
                            }
                        } else if let Some(heal) = crate::engine_items::shell_bell(held.as_ref(), move_damage, had_effect, r.out.damage, r.foe == actor, b.mons[actor].hp, b.mons[actor].stats[0]) {
                            r.scr = actor;
                            r.last_item = b.mons[actor].held_item_name.clone();
                            r.damage = -i64::from(heal);
                            (shown, item) = (true, Some("BattleScript_ItemHealHP_Ret"));
                        }
                    }
                    // MOVEEND_NEXT_TARGET (battle_script_commands.c 4308-4328, "for moves hitting two opposing Pokemon"): in a double battle
                    // a MOVE_TARGET_BOTH move that could be used and is not on its charging turn goes on to the other flank of the
                    // target's side; with that one still standing (HP, not the absent flag) the move's script starts again for it (no
                    // "used" line, no PP: HITMARKER_NO_ATTACKSTRING), after MoveValuesCleanUp. The marker is set whether or not
                    // there was a second foe. MOVE_TARGET_FOES_AND_ALLY has no case here: its scripts loop with jumpifnexttargetvalid.
                    if r.moveend_state == 16 && b.double && !r.unable && !r.charging_turn && data.moves.get(&r.move_id).is_some_and(|m| m.target == "MOVE_TARGET_BOTH") {
                        let no_string = hit_marker_bit("HITMARKER_NO_ATTACKSTRING").unwrap_or(0);
                        if r.hit_marker & no_string == 0 {
                            r.hit_marker |= no_string;
                            let other = r.foe ^ 2;
                            if b.mons[other].hp != 0 {
                                r.foe = other;
                                next_target = true;
                                break;
                            }
                        }
                    }
                    if !cured && (item.is_none() || r.moveend_state == 12) {
                        r.moveend_state += 1;
                    }
                    if (mode == 1 && !shown) || (mode == 2 && stop == r.moveend_state) {
                        r.moveend_state = MOVEEND_COUNT;
                    }
                }
                if next_target {
                    // MoveValuesCleanUp (battle_script_commands.c 3469-3478), then the move's effect script from its start.
                    r.moveend_state = 0;
                    r.miss_type = 0;
                    r.out.result = 0;
                    r.out.critical = false;
                    r.multiplier = 1;
                    r.effect = 0;
                    r.hit_marker &= !(hit_marker_bit("HITMARKER_DESTINYBOND").unwrap_or(0) | hit_marker_bit("HITMARKER_SYNCHRONISE_EFFECT").unwrap_or(0));
                    let script = data.script_of(&r.move_id).ok_or_else(|| format!("{} has no script", r.move_id))?;
                    jump(&mut r, script)?;
                    continue;
                }
                if shown {
                    r.moveend_again = true;
                    r.stack.push(r.pc - 1);
                    jump(
                        &mut r,
                        if let Some(label) = item {
                            label
                        } else if cured {
                            "BattleScript_AbilityCuredStatus"
                        } else if let Some(label) = contact {
                            label
                        } else if synced {
                            "BattleScript_SynchronizeActivates"
                        } else if rage {
                            "BattleScript_RageIsBuilding"
                        } else {
                            "BattleScript_DefrostedViaFireMove"
                        },
                    )?;
                    continue;
                }
            }
            "jumpifnotmove" => {
                if r.move_id != arg(0) {
                    jump(&mut r, arg(1))?;
                }
            }
            // Cmd_jumpifnostatus3: jump when the battler has none of the bits (GUST and TWISTER at FLY and
            // BOUNCE, EARTHQUAKE at DIG, SURF and WHIRLPOOL at DIVE, STOMP at MINIMIZE).
            "jumpifstatus3" => {
                let side = who(&r, arg(0));
                let bits = status3_bits(arg(1)).ok_or_else(|| format!("{}: jumpifstatus3 {}", r.move_id, arg(1)))?;
                if b.mons[side].status3 & bits != 0 {
                    jump(&mut r, arg(2))?;
                }
            }
            "jumpifnostatus3" => {
                let side = who(&r, arg(0));
                let bits = status3_bits(arg(1)).ok_or_else(|| format!("{}: jumpifnostatus3 {}", r.move_id, arg(1)))?;
                if b.mons[side].status3 & bits == 0 {
                    jump(&mut r, arg(2))?;
                }
            }
            "orword" | "orbyte" | "bicword" | "bicbyte" => {
                let bits = flag_target(&op, arg(0), arg(1)).ok_or_else(|| format!("{}: {op} {} {} is not built yet", r.move_id, arg(0), arg(1)))?;
                match (op.as_str(), arg(0)) {
                    ("orbyte", _) => r.out.result |= bits as u8,
                    ("bicbyte", _) => r.out.result &= !(bits as u8),
                    ("orword", _) => r.hit_marker |= bits,
                    _ => r.hit_marker &= !bits,
                }
            }
            "setbyte" => match arg(0) {
                "sDMG_MULTIPLIER" => r.multiplier = arg(1).parse().unwrap_or(1),
                // INTIMIDATE's walk over the targets starts at battler 0.
                "gBattlerTarget" => r.foe = arg(1).parse().unwrap_or(0),
                "cMULTISTRING_CHOOSER" => r.chooser = chooser_value(arg(1)).ok_or_else(|| format!("{}: setbyte cMULTISTRING_CHOOSER {}", r.move_id, arg(1)))?,
                "sTWOTURN_STRINGID" => r.twoturn = twoturn_value(arg(1)).ok_or_else(|| format!("{}: {}", r.move_id, arg(1)))?,
                // The animation's turn, its targets hit and whether the stats' animation has played: the director's (M4).
                "sB_ANIM_TURN" => r.anim_turn = arg(1).parse().unwrap_or(0),
                "sB_ANIM_TARGETS_HIT" | "sSTAT_ANIM_PLAYED" => {}
                "gBattleCommunication" => r.comm0 = arg(1).parse().unwrap_or(0),
                // The result flags set outright (the future attack's end clears them: setbyte gMoveResultFlags, 0).
                "gMoveResultFlags" => r.out.result = arg(1).parse().unwrap_or(0),
                // B_OUTCOME_PLAYER_TELEPORTED: the battle ends, fled (as today's TELEPORT ends it).
                "gBattleOutcome" if arg(1) == "B_OUTCOME_PLAYER_TELEPORTED" => {
                    b.fled = true;
                    b.winner = Some(2);
                }
                "sBATTLER" => {
                    r.scr_counter = arg(1).parse().unwrap_or(0);
                    // sBATTLER is gBattleScripting.battler (BS_SCRIPTING): a walk over the battlers names it too.
                    if (r.scr_counter as usize) < 2 {
                        r.scr = r.scr_counter as usize;
                    }
                }
                // PARENTAL BOND's script: each hit carries the effect the move set before it came to BattleScript_EffectHit.
                "sMULTIHIT_EFFECT" if arg(1) == "cEFFECT_CHOOSER" => r.multihit_effect = r.effect,
                "sMULTIHIT_EFFECT" => r.multihit_effect = if arg(1) == "0" { 0 } else { effect_byte(arg(1)).ok_or_else(|| format!("{}: {}", r.move_id, arg(1)))? },
                other => return Err(format!("{}: setbyte {other} is not built yet", r.move_id)),
            },
            "jumpifbyte" => {
                let (x, y) = match arg(1) {
                    "cMULTISTRING_CHOOSER" => (r.chooser, chooser_value(arg(2))),
                    "gMoveResultFlags" => (usize::from(r.out.result), result_flag(arg(2)).map(usize::from)),
                    // gBattleOutcome stays 0 in a script: the battle's result is worked out after (M4 note 10).
                    "gBattleOutcome" => (0, arg(2).parse().ok()),
                    "gBattleCommunication" => (r.comm0, arg(2).parse().ok()),
                    // cMISS_TYPE: SPIT UP's script asks whether the foe protected itself (B_MSG_PROTECTED, 1).
                    "cMISS_TYPE" => (r.miss_type, (arg(2) == "B_MSG_PROTECTED").then_some(1)),
                    // gCritMultiplier: 2 after a critical hit, else 1 (BEAT UP's script reads it after critcalc).
                    "gCritMultiplier" => (if r.out.critical { 2 } else { 1 }, arg(2).parse().ok()),
                    // E-1b: BRICK BREAK's animation turn; TRIPLE KICK's hits so far (sMULTIHIT_STRING's count).
                    "sB_ANIM_TURN" => (usize::from(r.anim_turn), arg(2).parse().ok()),
                    "sMULTIHIT_STRING + 4" => (r.hits as usize, arg(2).parse().ok()),
                    other => return Err(format!("{}: jumpifbyte on {other} is not built yet", r.move_id)),
                };
                let y = y.ok_or_else(|| format!("{}: jumpifbyte value {}", r.move_id, arg(2)))?;
                if compare(arg(0), x, y).ok_or_else(|| format!("{}: jumpifbyte {}", r.move_id, arg(0)))? {
                    jump(&mut r, arg(3))?;
                }
            }
            "jumpifstatus" => {
                let side = who(&r, arg(0));
                let bits = status1_bits(arg(1)).ok_or_else(|| format!("{}: jumpifstatus {} is not built yet", r.move_id, arg(1)))?;
                if b.mons[side].status & bits != 0 {
                    jump(&mut r, arg(2))?;
                }
            }
            "jumpifability" => {
                let side = who(&r, arg(0));
                let ability = data.abilities.iter().position(|a| a == arg(1)).ok_or_else(|| format!("{}: no ability {}", r.move_id, arg(1)))?;
                // AB-1, today's form: INTIMIDATE's list (the script's CLEAR BODY, HYPER CUTTER, WHITE SMOKE) has three more: INNER FOCUS,
                // OBLIVIOUS and OWN TEMPO (data/abilities.ts 2154-2163, 3009-3041, 3145-3170: onTryBoost against INTIMIDATE's ATTACK drop).
                let intimidate_list = b.modern_abilities && arg(2) == "BattleScript_IntimidateAbilityFail" && arg(1) == "ABILITY_WHITE_SMOKE";
                if usize::from(b.mons[side].ability) == ability || (intimidate_list && matches!(b.mons[side].ability, 39 | 12 | 20)) {
                    // Cmd_jumpifability records the ability it jumped on (battle_script_commands.c 3008).
                    record_ability(b, side, b.mons[side].ability);
                    r.with_ability = side;
                    jump(&mut r, arg(2))?;
                }
            }
            "jumpiftype" => {
                let side = who(&r, arg(0));
                if b.mons[side].types.contains(&battle::type_value(arg(1))?) {
                    jump(&mut r, arg(2))?;
                }
            }
            // Only SAFEGUARD is a side status so far.
            "jumpifsideaffecting" => {
                let side = who(&r, arg(0));
                if arg(1) != "SIDE_STATUS_SAFEGUARD" {
                    return Err(format!("{}: jumpifsideaffecting {} is not built yet", r.move_id, arg(1)));
                }
                if b.safeguard_turns[battle::side_of(side)] != 0 {
                    jump(&mut r, arg(2))?;
                }
            }
            // UproarWakeUpCheck, then INSOMNIA and VITAL SPIRIT.
            "jumpifcantmakeasleep" => {
                let t = r.foe;
                let uproar = if b.mons[t].ability == 43 { None } else { b.battlers().find(|i| b.mons[*i].status2 & 0x70 != 0) };
                if let Some(i) = uproar {
                    r.scr = i;
                    r.chooser = if i == t { 0 } else { 1 }; // B_MSG_CANT_SLEEP_UPROAR, B_MSG_UPROAR_KEPT_AWAKE
                    jump(&mut r, arg(0))?;
                } else if matches!(b.mons[t].ability, 15 | 72) {
                    let ability = b.mons[t].ability;
                    record_ability(b, t, ability); // 6560
                    r.chooser = 2; // B_MSG_STAYED_AWAKE_USING
                    jump(&mut r, arg(0))?;
                } else if terrain_blocks_sleep(b, t) {
                    r.eff = t;
                    r.chooser = if b.terrain == 1 { 3 } else { 4 }; // the terrains' entries of gUproarAwakeStringIds
                    jump(&mut r, arg(0))?;
                }
            }
            "seteffectprimary" => {
                let t = set_move_effect(b, &mut r, true, false)?;
                then(&mut r, t)?;
            }
            // Cmd_seteffectsecondary: SetMoveEffect(FALSE, 0) (BattleScript_ApplySecondaryEffect, a contact ability's).
            "seteffectsecondary" => {
                let t = set_move_effect(b, &mut r, false, false)?;
                then(&mut r, t)?;
            }
            "jumpifhasnohp" => {
                let side = who(&r, arg(0));
                if b.mons[side].hp == 0 {
                    jump(&mut r, arg(1))?;
                }
            }
            // gChosenMove is the move being used: nothing calls another move yet (SLEEP TALK, METRONOME).
            "jumpifhalfword" => match arg(1) {
                "gChosenMove" if arg(0) == "CMP_EQUAL" => {
                    if r.move_id == arg(2) {
                        jump(&mut r, arg(3))?;
                    }
                }
                // SOLAR BEAM's check for sun reads gBattleWeather as it is: CLOUD NINE does not stop it.
                "gBattleWeather" if arg(0) == "CMP_COMMON_BITS" => {
                    let bits = weather_bits(arg(2)).ok_or_else(|| format!("{}: {} is not built yet", r.move_id, arg(2)))?;
                    if b.weather & bits != 0 {
                        jump(&mut r, arg(3))?;
                    }
                }
                other => return Err(format!("{}: jumpifhalfword {} {other} is not built yet", r.move_id, arg(0))),
            },
            "jumpifmovehadnoeffect" => {
                if r.out.result & NO_EFFECT != 0 {
                    jump(&mut r, arg(0))?;
                }
            }
            // Multi-hit moves.
            "setmultihitcounter" => {
                r.hits_left = match arg(0).parse::<u8>().unwrap_or(0) {
                    0 => {
                        // Two or three hits three times in eight each, four or five once in eight each.
                        // MA-0 name (MB-8): the simulator's generation 3 hit count, a position in its sample list
                        // [2, 2, 2, 3, 3, 3, 4, 5]; FireRed's first draw (2 -> 0, 3 -> 1, 4 or 5 -> 2) and second
                        // (the count less 2) give the same count.
                        const LIST: [u16; 8] = [2, 2, 2, 3, 3, 3, 4, 5];
                        let count = |v: &serde_json::Value| LIST.get(v.as_u64().unwrap_or(0) as usize).copied().unwrap_or(2);
                        let n = (b.rng.told("hitStepMoveHitLoop:sample", |v| match count(v) { 2 => 0, 3 => 1, _ => 2 }) & 3) as u8;
                        if n > 1 { (b.rng.told("hitStepMoveHitLoop:sample", |v| count(v) - 2) & 3) as u8 + 2 } else { n + 2 }
                    }
                    n => n,
                };
            }
            "initmultihitstring" => r.hits = 0,
            "addbyte" => match arg(0) {
                "sMULTIHIT_STRING + 4" => r.hits += 1,
                "sTRIPLE_KICK_POWER" => r.triple_kick += arg(1).parse::<u16>().unwrap_or(0),
                "gBattlerTarget" => r.foe += 1,
                "gBattleCommunication" => r.comm0 += 1,
                "sBATTLER" => {
                    r.scr_counter += 1;
                    if (r.scr_counter as usize) < 2 {
                        r.scr = r.scr_counter as usize;
                    }
                }
                other => return Err(format!("{}: addbyte {other} is not built yet", r.move_id)),
            },
            "copyarray" => r.buff1 = r.hits.to_string(),
            "copybyte" => {
                if arg(0) == "gBattlerTarget" && arg(1) == "gBattlerAttacker" {
                    r.foe = actor; // CURSE (not a GHOST): its stat changes aim at the user
                } else if arg(0) == "gBattlerTarget" {
                    r.foe = r.scr; // BattleScript_WrapFree: the target back from sBATTLER
                } else if arg(0) == "cMULTISTRING_CHOOSER" {
                    r.chooser = r.twoturn;
                } else if arg(0) == "gEffectBattler" {
                    r.eff = r.foe;
                } else if arg(0) == "sBATTLER" {
                    // BattleScript_PrintBankAbilityMadeIneffective: the line names the battler with the ability.
                    r.scr = r.with_ability;
                } else {
                    r.effect = r.multihit_effect;
                }
            }
            "decrementmultihit" => {
                r.hits_left = r.hits_left.saturating_sub(1);
                if r.hits_left != 0 {
                    jump(&mut r, arg(0))?;
                }
            }
            // MoveValuesCleanUp.
            "movevaluescleanup" => {
                r.miss_type = 0;
                r.out.result = 0;
                r.out.critical = false;
                r.multiplier = 1;
                r.effect = 0;
            }
            "jumpifstatus2" => {
                let side = who(&r, arg(0));
                let mut bits = status2_bits(arg(1)).ok_or_else(|| format!("{}: jumpifstatus2 {} is not built yet", r.move_id, arg(1)))?;
                // D-374: a move that goes through a SUBSTITUTE is not stopped by the target's.
                if r.bypass_sub && side == r.foe && side != actor {
                    bits &= !(1 << 24);
                }
                if b.mons[side].status2 & bits != 0 {
                    jump(&mut r, arg(2))?;
                }
            }
            // Stat changes.
            "setstatchanger" => {
                let stat = stat_id(arg(0)).ok_or_else(|| format!("{}: setstatchanger {}", r.move_id, arg(0)))?;
                let n: i8 = arg(1).parse().map_err(|_| format!("{}: setstatchanger {}", r.move_id, arg(1)))?;
                // MB-8: the newest games' MINIMIZE raises evasion two stages (Showdown minimize boosts evasion 2).
                // TAIL GLOW raises SP. ATK three stages in the newest games (Showdown tailglow boosts spa 3).
                let n = match r.move_id.as_str() {
                    "MOVE_MINIMIZE" if b.modern_details => 2,
                    "MOVE_TAIL_GLOW" if b.modern_details => 3,
                    _ => n,
                };
                r.stat = (stat, if arg(2) == "TRUE" { -n } else { n });
            }
            "statbuffchange" => {
                let flags = stat_flags(arg(0)).ok_or_else(|| format!("{}: statbuffchange {}", r.move_id, arg(0)))?;
                let (stat, change) = r.stat;
                let (worked, t) = change_stat_buffs(b, &mut r, change, stat, flags, arg(1));
                if !worked {
                    if matches!(t, Then::Next) {
                        // FireRed would run the command again for ever; no script of a built move gets here.
                        return Err(format!("{}: statbuffchange did not work and has nowhere to go", r.move_id));
                    }
                    then(&mut r, t)?;
                }
            }
            // Cmd_setgraphicalstatchangevalues (battle_script_commands.c 3934-3955).
            "setgraphicalstatchangevalues" => r.anim_arg1 = stat_arrows_arg(r.stat.0, r.stat.1),
            // Cmd_trygetintimidatetarget (battle_script_commands.c 9174-9195): the scripting battler is the
            // intimidating one (the run's actor), its ability in the buffer; the target moves on past its own side and the
            // absent places; past the last battler, to the label.
            "trygetintimidatetarget" => {
                r.scr = r.actor;
                r.buff1 = data.abilities.get(usize::from(b.mons[r.actor].ability)).map_or(String::new(), |a| a.trim_start_matches("ABILITY_").replace('_', " "));
                // (INTIMIDATE's targets are each battler of the other side that is not absent: both foes in a double battle.)
                while r.foe < b.mons.len() && (battle::side_of(r.foe) == battle::side_of(r.actor) || b.absent[r.foe]) {
                    r.foe += 1;
                }
                if r.foe >= b.mons.len() {
                    jump(&mut r, arg(0))?;
                }
            }
            // The move's turn.
            // Cmd_attackcanceler: AtkCanceller_UnableToUseMove, the steps that stop a Pokémon before its move.
            "attackcanceler" => {
                if let Some(t) = atk_canceller(b, data, &mut r) {
                    // The cancellers that end the action (a Goto, not a call that comes back) set HITMARKER_UNABLE_TO_USE_MOVE
                    // (battle_util.c 1294, 1341, 1356, 1368, 1380, 1391, 1402, 1426, 1446, 1474).
                    if matches!(t, Then::Goto(_) | Then::PushGoto(..)) {
                        r.unable = true;
                    }
                    then(&mut r, t)?;
                    continue;
                }
                // AbilityBattleEffects(ABILITYEFFECT_MOVES_BLOCK) on the target, the step after the canceller
                // (battle_script_commands.c 836; battle_util.c 1874-1890): SOUNDPROOF stops a sound move, and a locked
                // move's PP is not taken (STATUS2_MULTIPLETURNS: HITMARKER_NO_PPDEDUCT).
                let at_self = data.moves.get(&r.move_id).is_some_and(|m| m.target == "MOVE_TARGET_USER");
                if r.foe < b.mons.len() && !at_self && b.mons[r.foe].ability == 43 && sound_move(data, &r.move_id) {
                    if b.mons[actor].status2 & (1 << 12) != 0 {
                        r.hit_marker |= hit_marker_bit("HITMARKER_NO_PPDEDUCT").unwrap_or(0);
                    }
                    record_ability(b, r.foe, 43);
                    then(&mut r, Then::Goto("BattleScript_SoundproofProtected"))?;
                    continue;
                }
                // AERILATE (an added ability, D-376 step 3; the simulator's onModifyType, data/abilities.ts aerilate): a
                // NORMAL move of its holder's is FLYING, and its power gets 4915/4096 (calculate_base_damage). Not
                // WEATHER BALL (its own type, the handler's list) and not STRUGGLE (typeless in the newest games).
                if b.mons[actor].ability == 184 && r.mv.move_type == 0 && !matches!(r.move_id.as_str(), "MOVE_WEATHER_BALL" | "MOVE_STRUGGLE") {
                    r.mv.move_type = 2;
                    r.aerilate = true;
                }
                // Cmd_attackcanceler 848-864: IsMonDisobedient, unless the move already obeyed or is a locked move's later turn
                // (HITMARKER_OBEYS, STATUS2_MULTIPLETURNS). Result 1 stops the move as missed, 2 goes on with the script it set. (The
                // no-PP stop, 838-844, is not built yet.) Past it the move obeys (before the target's PROTECT, so a
                // protected-against move counts as used).
                if !r.obeys && b.mons[actor].status2 & (1 << 12) == 0 {
                    if let Some((t, goes_on)) = disobedience(b, data, &mut r, actor)? {
                        if goes_on {
                            r.obeys = true;
                        } else {
                            r.out.result |= MISSED;
                        }
                        then(&mut r, t)?;
                        continue;
                    }
                }
                r.obeys = true;
                // D-374 SUCKER PUNCH (family 5, the pinned source's onTry): it fails unless the target chose a damaging
                // move this turn and has not moved yet.
                if data.moves.get(&r.move_id).and_then(|m| m.test.as_deref()) == Some("target_attacking") {
                    let attacking = b.chosen_move[target_of(b, &r, actor)].as_deref().is_some_and(|m| {
                        data.moves.get(m).is_some_and(|mv| if b.split { battle::category(m) != Some(battle::Category::Status) } else { mv.power != 0 })
                    });
                    // #106's read: and not while the target must recharge (the pinned onTry's mustrecharge).
                    let recharging = b.mons[target_of(b, &r, actor)].status2 & (1 << 22) != 0;
                    if !(attacking && r.foe_moves_later) || recharging {
                        r.out.result |= FAILED;
                        jump(&mut r, "BattleScript_ButItFailedAtkStringPpReduce")?;
                        continue;
                    }
                }
                // The end of Cmd_attackcanceler (battle_script_commands.c 896-905): a protected target makes the
                // move miss (CURSE only for a GHOST, a two-turn move only on its second turn); the multi-turn move
                // ends.
                // MAGIC COAT (868-874): the target's bounceMove and a FLAG_MAGIC_COAT_AFFECTED move: a PRESSURE user
                // takes one more PP of the target's MAGIC COAT (PressurePPLose), the bounce is used up, and
                // BattleScript_MagicCoatBounce runs (BattleScriptPushCursor: attackcanceler again after it, with the
                // user and the target changed places by setmagiccoattarget).
                if r.foe != actor
                    && b.bounce_move[r.foe]
                    && data.moves.get(&r.move_id).is_some_and(|m| m.flags.iter().any(|f| f == "FLAG_MAGIC_COAT_AFFECTED"))
                {
                    if b.mons[actor].ability == 46 {
                        if let Some(j) = b.mons[r.foe].moves.iter().position(|m| m == "MOVE_MAGIC_COAT") {
                            b.mons[r.foe].pp[j] = b.mons[r.foe].pp[j].saturating_sub(1);
                        }
                    }
                    b.bounce_move[r.foe] = false;
                    then(&mut r, Then::CursorCall("BattleScript_MagicCoatBounce"))?;
                    continue;
                }
                // SNATCH (876-887): another battler's stealMove and a FLAG_SNATCH_AFFECTED move: a PRESSURE user takes
                // one more PP of the snatcher's SNATCH, the steal is used up, the snatcher is gBattleScripting.battler,
                // and BattleScript_SnatchedMove runs (a cursor call: attackcanceler again, the snatcher now the user).
                let order: Vec<usize> = if b.double && !b.turn_order.is_empty() { b.turn_order.clone() } else { b.battlers().collect() };
                let snatcher = order.into_iter().find(|&i| b.steal_move[i]);
                if let (Some(other), true) = (snatcher, data.moves.get(&r.move_id).is_some_and(|m| m.flags.iter().any(|f| f == "FLAG_SNATCH_AFFECTED"))) {
                    if b.mons[actor].ability == 46 {
                        if let Some(j) = b.mons[other].moves.iter().position(|m| m == "MOVE_SNATCH") {
                            b.mons[other].pp[j] = b.mons[other].pp[j].saturating_sub(1);
                        }
                    }
                    b.steal_move[other] = false;
                    r.scr = other;
                    then(&mut r, Then::CursorCall("BattleScript_SnatchedMove"))?;
                    continue;
                }
                // LIGHTNING ROD (888-894): a move drawn to this target by its ability says so (BattleScript_TookAttack: the
                // attack string, "X's LIGHTNING ROD took the attack!"), once; the ability is recorded for battler 0's side.
                if b.lightning_rod_redirected[r.foe] {
                    b.lightning_rod_redirected[r.foe] = false;
                    record_ability(b, r.foe, 31);
                    then(&mut r, Then::CursorCall("BattleScript_TookAttack"))?;
                    continue;
                }
                let two_turns = matches!(
                    r.mv.effect.as_str(),
                    "EFFECT_SKULL_BASH" | "EFFECT_RAZOR_WIND" | "EFFECT_SKY_ATTACK" | "EFFECT_SOLAR_BEAM" | "EFFECT_SEMI_INVULNERABLE" | "EFFECT_BIDE"
                );
                // MA-3 part 1: a move that breaks PROTECT (the row's breaks_protect: FEINT) lifts it here, where PROTECT
                // would stop the move, and says so; the move goes on.
                if b.protected[r.foe] && r.foe != actor && data.moves.get(&r.move_id).is_some_and(|m| m.breaks_protect) {
                    // The newest games also end the target's PROTECT run (Showdown hitStepBreakProtect, generation 6
                    // on: the stall volatile deleted), so its next PROTECT has full odds.
                    b.protected[r.foe] = false;
                    b.protect_uses[r.foe] = 0;
                    say(b, data, "STRINGID_MODERN_FELL_FOR_FEINT", &r)?;
                }
                if protected_from(b, data, &r)
                    && (r.move_id != "MOVE_CURSE" || b.mons[actor].types.contains(&7))
                    && (!two_turns || b.mons[actor].status2 & (1 << 12) != 0)
                {
                    cancel_multi(b, actor);
                    r.out.result |= MISSED;
                    r.miss_type = 1; // B_MSG_PROTECTED
                }
            }
            "cancelmultiturnmoves" => {
                let side = who(&r, arg(0));
                cancel_multi(b, side);
            }
            // ApplyRandomDmgMultiplier (85 to 100 percent, drawn even for no damage); FOCUS BAND and ENDURE wait
            // for held items and ENDURE.
            "adjustnormaldamage2" => {
                let random = 100 - i64::from(b.rng.told("damage", |v| match v.as_str() { Some("high") => 0, Some("low") => 15, _ => v.as_u64().unwrap_or(0) as u16 }) % 16);
                if r.damage != 0 {
                    r.damage = (r.damage * random / 100).max(1);
                }
                hang_on(b, data, &mut r, false);
            }
            "status2animation" => {
                let side = who(&r, arg(0));
                let status2 = b.mons[side].status2 & status2_bits(arg(1)).unwrap_or(0);
                b.show(ShowEvent::Status2Animation { side: side as u8, status2 });
            }
            "nop" => {}
            // Cmd_playstatchangeanimation only chooses and plays the animation (the director's, M4).
            "playstatchangeanimation" => {
                let side = who(&r, arg(0));
                let event = stat_change_animation(b, &mut r, side, arg(1), arg(2));
                b.show(event);
            }
            // Cmd_jumpifstat: a stat stage against a value (MIN_STAT_STAGE 0 to MAX_STAT_STAGE 12).
            "jumpifstat" => {
                let side = who(&r, arg(0));
                let stat = stat_id(arg(2)).filter(|s| *s > 0).ok_or_else(|| format!("{}: jumpifstat {}", r.move_id, arg(2)))?;
                let value = stage_value(arg(3)).ok_or_else(|| format!("{}: jumpifstat {}", r.move_id, arg(3)))?;
                let stage = usize::from(b.mons[side].stages[usize::from(stat) - 1]);
                if compare(arg(1), stage, value).ok_or_else(|| format!("{}: jumpifstat {}", r.move_id, arg(1)))? {
                    jump(&mut r, arg(4))?;
                }
            }
            // Cmd_accuracycheck's NO_ACC_CALC and NO_ACC_CALC_CHECK_LOCK_ON (battle_script_commands.c 1002-1010):
            // no roll; a target out of reach makes it jump (no MISSED flag), else a protected one makes it miss.
            // LOCK-ON and MIND READER's sure hit (STATUS3_ALWAYS_HITS, set by this user) passes CHECK_LOCK_ON.
            "accuracycheck" if matches!(arg(1), "NO_ACC_CALC" | "NO_ACC_CALC_CHECK_LOCK_ON") => {
                // No JumpIfMoveFailed on these paths (battle_script_commands.c 1019-1027): DESTINY BOND is not armed
                // here (OHKO arms it itself after tryKO).
                if sure_hit(b, &r) && arg(1) == "NO_ACC_CALC_CHECK_LOCK_ON" {
                    // Taken aim at: on, with no PROTECT test.
                } else if b.mons[r.foe].status3 & battle::SEMI_INVULNERABLE != 0 && b.mons[actor].ability != 99 && b.mons[r.foe].ability != 99 {
                    // (NO GUARD, by or at the holder: out of reach is no matter.)
                    jump(&mut r, arg(0))?;
                } else if protected_from(b, data, &r) {
                    r.out.result |= MISSED;
                    r.miss_type = 1; // B_MSG_PROTECTED
                    jump(&mut r, arg(0))?;
                } else if modern_immune(b, &r) {
                    // MB-7: MEAN LOOK and its kin on a GHOST, the newest types' immunity: "It doesn't affect" (the
                    // result message reads DOESNT_AFFECT_FOE before FAILED).
                    r.out.result |= MISSED | DOESNT_AFFECT_FOE;
                    r.miss_type = 0;
                    jump(&mut r, arg(0))?;
                }
            }
            "accuracycheck" => {
                // Cmd_accuracycheck (battle_script_commands.c 1007-1018): in the first battle, the player's move while
                // OAK's lesson for it is untaught draws nothing and meets no PROTECT: JumpIfMoveFailed only. The
                // lesson is by the argument's move's power: ACC_CURR_MOVE (0) reads MOVE_NONE's 0, so STAT_CHG decides.
                let power = data.moves.get(arg(1)).map_or(0, |m| m.power);
                let untaught = if power != 0 { b.flags & 1 == 0 } else { b.flags & 2 == 0 };
                if b.first_battle && actor == 0 && untaught {
                    if r.out.result & NO_EFFECT != 0 {
                        jump(&mut r, arg(0))?;
                    } else {
                        arm_destiny_bond(b, &mut r, true);
                    }
                    continue;
                }
                // JumpIfMoveAffectedByProtect (battle_script_commands.c 942).
                if protected_from(b, data, &r) {
                    r.out.result |= MISSED;
                    r.miss_type = 1; // B_MSG_PROTECTED
                    jump(&mut r, arg(0))?;
                    continue;
                }
                // MB-7: the newest types' immunities, where the simulator tries them (hitStepTryImmunity, before
                // the accuracy roll): FireRed's "It doesn't affect" result.
                if modern_immune(b, &r) {
                    r.out.result |= MISSED | DOESNT_AFFECT_FOE;
                    r.miss_type = 0;
                    jump(&mut r, arg(0))?;
                    continue;
                }
                // NO GUARD (an added ability, D-376 step 3; the simulator's onAnyAccuracy and onAnyInvulnerability,
                // data/abilities.ts 2971-2986): a move by or at its holder hits, a target out of reach too.
                if b.mons[actor].ability == 99 || b.mons[r.foe].ability == 99 {
                    arm_destiny_bond(b, &mut r, true);
                    if let Some(label) = absorbing(b, &mut r) {
                        then(&mut r, Then::Goto(label))?;
                    }
                    continue;
                }
                // AccuracyCalcHelper (battle_script_commands.c 958-984): a target in the air, underground or
                // underwater is missed (no draw) unless the script set the matching HITMARKER_IGNORE_* (GUST,
                // TWISTER, THUNDER, SKY UPPERCUT; EARTHQUAKE, MAGNITUDE; SURF, WHIRLPOOL); each marker is cleared
                // once its check is passed. Before them all: a target this user took aim at (LOCK-ON, MIND
                // READER) is hit with no roll, out of reach or not (960-964).
                if sure_hit(b, &r) {
                    arm_destiny_bond(b, &mut r, true);
                    if let Some(label) = absorbing(b, &mut r) {
                        then(&mut r, Then::Goto(label))?;
                    }
                    continue;
                }
                let mut semi_miss = false;
                for (bit, marker) in [(1u32 << 6, "HITMARKER_IGNORE_ON_AIR"), (1 << 7, "HITMARKER_IGNORE_UNDERGROUND"), (1 << 18, "HITMARKER_IGNORE_UNDERWATER")] {
                    let m = hit_marker_bit(marker).unwrap_or(0);
                    if r.hit_marker & m == 0 && b.mons[r.foe].status3 & bit != 0 {
                        semi_miss = true;
                        break;
                    }
                    r.hit_marker &= !m;
                }
                if semi_miss {
                    r.out.result |= MISSED;
                    jump(&mut r, arg(0))?;
                    continue;
                }
                let weather = if weather_has_effect(b) { b.weather } else { 0 };
                // A target under FORESIGHT has its evasion left out (only the user's accuracy stage, 1045-1048).
                let mut target = b.mons[r.foe].clone();
                // AB-1: today's KEEN EYE (data/abilities.ts 2261-2278) and ILLUMINATE (2038-2052) give every move of the holder
                // `ignoreEvasion`; FireRed's KEEN EYE only keeps its accuracy from falling, its ILLUMINATE reads nothing here.
                if target.status2 & STATUS2_FORESIGHT != 0 || (b.modern_abilities && matches!(b.mons[actor].ability, 51 | 35)) {
                    target.stages[6] = 6;
                }
                let powder = built_held(b, data, r.foe);
                let hustle = b.mons[actor].ability == 55 && battle::is_physical(b.split, &r.mv);
                if !battle::accuracy_roll_for(&r.mv, actor, 3, &b.mons[actor], &target, &mut b.rng, weather, powder.as_ref(), b.modern_abilities, hustle) {
                    r.out.result |= MISSED;
                    // gBattleCommunication[MISS_TYPE] (battle_script_commands.c 1094-1100): in a double battle a miss of a move that hits
                    // both foes or all three others says B_MSG_AVOIDED_ATK, "X avoided the attack!" (its own roll for each target).
                    if b.double && matches!(data.moves.get(&r.move_id).map(|m| m.target.as_str()), Some("MOVE_TARGET_BOTH" | "MOVE_TARGET_FOES_AND_ALLY")) {
                        r.miss_type = 2;
                    }
                    // CheckWonderGuardAndLevitate (battle_script_commands.c 1102, 1345-1362): a damaging GROUND move
                    // (not STRUGGLE) that misses a LEVITATE target says the ground miss, the ability recorded. The type
                    // is GET_MOVE_TYPE's: r.mv carries the computed one (hiddenpowercalc writes it before this command).
                    if r.mv.power != 0 && r.move_id != "MOVE_STRUGGLE" && b.mons[r.foe].ability == 26 && r.mv.move_type == 4 {
                        r.miss_type = 4; // B_MSG_GROUND_MISS
                        record_ability(b, r.foe, 26);
                    }
                    jump(&mut r, arg(0))?;
                } else {
                    arm_destiny_bond(b, &mut r, true);
                    if let Some(label) = absorbing(b, &mut r) {
                        then(&mut r, Then::Goto(label))?;
                    }
                }
            }
            "attackstring" => {
                let said = hit_marker_bit("HITMARKER_ATTACKSTRING_PRINTED").unwrap_or(0) | hit_marker_bit("HITMARKER_NO_ATTACKSTRING").unwrap_or(0);
                if r.hit_marker & said != 0 {
                    continue;
                }
                r.hit_marker |= hit_marker_bit("HITMARKER_ATTACKSTRING_PRINTED").unwrap_or(0);
                // STRINGID_USEDMOVE is built in code (sText_AttackerUsedX with the move's name and "!").
                b.used.push((b.log.len(), actor));
                let l = line(b, data, "{B_ATK_NAME_WITH_PREFIX} used\\n{B_CURRENT_MOVE}!", &r);
                b.log.push(l);
                b.note_line(Some("STRINGID_USEDMOVE"));
                // gLastMoves is written at the move's end (MOVEEND_UPDATE_LAST_MOVES), not here.
            }
            "ppreduce" => {
                // Cmd_ppreduce (battle_script_commands.c 1122-1160): one PP, and one more for a target with PRESSURE
                // (not the user; a move at the foe's side or both counts the foes with it), unless this move's command
                // set ppNotAffectedByPressure. In a single battle each case is the foe's PRESSURE.
                // A double battle counts them all: ON_FIELD (a move at all others) every other battler with it, OTHER_SIDE (a move at both foes or
                // the foe's field) each foe with it. A single battle has the one foe.
                let mut deduct: u8 = 1;
                let kind = data.moves.get(&r.move_id).map(|m| m.target.as_str());
                let at_self = kind == Some("MOVE_TARGET_USER");
                if !r.no_pressure && !at_self {
                    let holders = |all: bool| b.battlers().filter(|&i| i != actor && b.mons[i].ability == 46 && (all || battle::side_of(i) != battle::side_of(actor))).count() as u8;
                    deduct += match kind {
                        Some("MOVE_TARGET_FOES_AND_ALLY") if b.double => holders(true),
                        Some("MOVE_TARGET_BOTH" | "MOVE_TARGET_OPPONENTS_FIELD") if b.double => holders(false),
                        _ => u8::from(b.mons[target_of(b, &r, actor)].ability == 46),
                    };
                }
                let skip = hit_marker_bit("HITMARKER_NO_PPDEDUCT").unwrap_or(0) | hit_marker_bit("HITMARKER_NO_ATTACKSTRING").unwrap_or(0);
                if r.hit_marker & skip != 0 {
                    continue;
                }
                if let Some(pp) = b.mons[actor].pp.get_mut(slot).filter(|pp| **pp != 0) {
                    b.not_first_strike[actor] = true;
                    *pp = pp.saturating_sub(deduct);
                }
            }
            "critcalc" => {
                // MA-3 part 1: a sure critical hit (the row's will_crit) draws nothing; BATTLE ARMOR and SHELL ARMOR
                // still stop it, as they stop critcalc's.
                if data.moves.get(&r.move_id).is_some_and(|m| m.will_crit) {
                    r.out.critical = !matches!(b.mons[r.foe].ability, 4 | 75) && (!b.first_battle || b.flags & 1 != 0);
                } else {
                    let item = crate::engine_items::crit_stages(built_held(b, data, actor).as_ref(), &b.mons[actor].species);
                    r.out.critical = critcalc(b, &r, item);
                }
            }
            // Cmd_typecalc: damagecalc has applied the type already (typed_damage_as); what is left is its result
            // flags for a move without damagecalc (THUNDER WAVE), and LEVITATE against a GROUND move.
            // Cmd_typecalc (battle_script_commands.c 1274-1342): not for STRUGGLE. STAB (x 15 / 10); LEVITATE
            // against GROUND; else every gTypeEffectiveness entry for the move's type in the table's order, each
            // rounding (ModulateDmgByType), the ones after TYPE_FORESIGHT skipped for a target under FORESIGHT.
            // WONDER GUARD (1328-1337) is at the end of this arm.
            "typecalc" => {
                if r.move_id != "MOVE_STRUGGLE" {
                    let move_type = r.mv.move_type;
                    let stab = b.mons[actor].types.contains(&move_type);
                    // MB-3: under the newest games' order the bonus and the type wait for the random factor
                    // (adjustnormaldamage); here they are only found.
                    if stab && !b.modern_formula {
                        r.damage = r.damage * 15 / 10;
                    }
                    r.modern_stab = stab;
                    let t = b.mons[r.foe].clone();
                    if t.ability == 26 && move_type == 4 {
                        r.out.result |= MISSED | DOESNT_AFFECT_FOE;
                        r.miss_type = 4; // B_MSG_GROUND_MISS
                    } else {
                        let power = data.moves.get(&r.move_id).map_or(0, |m| m.power);
                        let foresight = t.status2 & STATUS2_FORESIGHT != 0;
                        if b.modern_formula {
                            // The type's effect as a power of two, read by walking FireRed's table over 2^20 (each
                            // step x2 or x0.5 exactly); the result flags as FireRed sets them.
                            const PROBE: i64 = 1 << 20;
                            let (probe, result) = type_walk(&type_table(data)?, PROBE, r.out.result, move_type, t.types, foresight, power);
                            r.out.result = result;
                            r.modern_steps = if probe == 0 { 0 } else { (probe.ilog2() as i32) - 20 };
                            if result & DOESNT_AFFECT_FOE != 0 {
                                r.damage = 0;
                            }
                        } else {
                            (r.damage, r.out.result) = type_walk(&type_table(data)?, r.damage, r.out.result, move_type, t.types, foresight, power);
                        }
                    }
                    // WONDER GUARD (1328-1337): a damaging move that is not super effective (super and not very effective
                    // cancelled already) misses, "avoided damage"; today's form (data/abilities.ts wonderguard onTryHit) is the same.
                    if t.ability == 25 && attacks_this_turn(b, data, &r) && r.out.result & SUPER_EFFECTIVE == 0 && r.mv.power != 0 {
                        r.out.result |= MISSED;
                        r.miss_type = 3; // B_MSG_AVOIDED_DMG
                        record_ability(b, r.foe, 25);
                    }
                    if r.out.result & DOESNT_AFFECT_FOE != 0 {
                        b.unable[actor] = true; // gProtectStructs[].targetNotAffected
                    }
                }
            }
            // Cmd_damagecalc (battle_script_commands.c 1209-1223): CalculateBaseDamage (with the critical hit) times
            // sDMG_MULTIPLIER; STAB and the type come in typecalc, the random 85 to 100 in adjustnormaldamage, each
            // rounding where FireRed rounds. CHARGE and HELPING HAND are not built.
            "damagecalc" => {
                let base = calculate_base_damage(b, data, &mut r, actor)?;
                r.damage = i64::from(base) * i64::from(r.multiplier);
                // CHARGE doubles the user's ELECTRIC move (1217-1218).
                if b.mons[actor].status3 & STATUS3_CHARGED_UP != 0 && r.mv.move_type == 13 {
                    r.damage *= 2;
                }
                // HELPING HAND (1219-1220): the damage times 15 / 10. The newest games' is a base-power modifier (calculate_base_damage).
                if b.helping_hand[actor] && !b.modern_details {
                    r.damage = r.damage * 15 / 10;
                }
            }
            // Cmd_adjustnormaldamage: ApplyRandomDmgMultiplier (a draw every time; 85 to 100 percent of a damage that
            // is not 0, at least 1), then FALSE SWIPE and ENDURE (FOCUS BAND waits for held items).
            "adjustnormaldamage" => {
                let random = 100 - i64::from(b.rng.told("damage", |v| match v.as_str() { Some("high") => 0, Some("low") => 15, _ => v.as_u64().unwrap_or(0) as u16 }) % 16);
                if b.modern_formula {
                    // MB-3: the random factor, then the same-type bonus, the type and the screen (modern_final).
                    // STRUGGLE skips typecalc: no bonus, no type (typeless in the newest games).
                    if r.damage != 0 && r.out.result & DOESNT_AFFECT_FOE == 0 {
                        let damage = (r.damage * random / 100).clamp(0, i64::from(u32::MAX)) as u32;
                        // ADAPTABILITY (an added ability, D-376 step 3; the simulator's onModifySTAB, data/abilities.ts 43-56): the
                        // same-type bonus is 2 in place of 1.5 (an exact doubling, the simulator's modify by 2).
                        let adapt = r.modern_stab && b.mons[actor].ability == 91;
                        let damage = if adapt { damage.saturating_mul(2) } else { damage };
                        r.damage = i64::from(battle::modern_final(damage, r.modern_stab && !adapt, r.modern_steps, r.modern_burn, r.modern_screen));
                    }
                } else if r.damage != 0 {
                    r.damage = (r.damage * random / 100).max(1);
                }
                hang_on(b, data, &mut r, true);
            }
            // What is shown: the director plays these as beats (M4); the lines come from FireRed's strings.
            // Cmd_attackanimation (1662-1700): an animation that plays (no NO_EFFECT) counts a turn more; BRICK BREAK's
            // "The wall shattered!" reads it. The pictures are the director's (M4).
            "attackanimation" => {
                let plays = r.out.result & NO_EFFECT == 0;
                // The first turn of a two-turn move: FireRed's own marker, sB_ANIM_TURN, is 0 (the second turn's script sets it to 1
                // before its animation, and choosetwoturnanim picks the animation's half by it).
                let charging = plays
                    && r.anim_turn == 0
                    && matches!(r.mv.effect.as_str(), "EFFECT_SKULL_BASH" | "EFFECT_RAZOR_WIND" | "EFFECT_SKY_ATTACK" | "EFFECT_SOLAR_BEAM" | "EFFECT_SEMI_INVULNERABLE");
                // The turn number the animation plays for (gAnimMoveTurn: the controller is handed gBattleScripting.animTurn before
                // it counts up): the move's own sounds pick their turn by it (ML-6).
                let turn = r.anim_turn;
                if plays {
                    r.anim_turn = r.anim_turn.saturating_add(1);
                }
                let class = attack_class(b, &r);
                let at_self = r.foe == actor;
                b.show(ShowEvent::AttackAnimation { side: actor as u8, target: r.foe as u8, move_id: r.move_id.clone(), class, at_self, plays, charging, turn });
            }
            "waitanimation" => b.show(ShowEvent::WaitAnimation),
            "waitstate" => b.show(ShowEvent::WaitState),
            // Cmd_effectivenesssound (1883-1925): the target's side; a miss makes no sound, nor a move with no effect.
            "effectivenesssound" => {
                let result = effect_of(r.out.result);
                b.show(ShowEvent::EffectivenessSound { side: r.foe as u8, result });
            }
            // Cmd_hitanimation (5300-5320): nothing for a move with NO_EFFECT, nor where a SUBSTITUTE took the hit.
            "hitanimation" => {
                let side = who(&r, arg(0));
                let ignore = hit_marker_bit("HITMARKER_IGNORE_SUBSTITUTE").unwrap_or(0);
                let sub = b.mons[side].status2 & (1 << 24) != 0 && b.substitute_hp[side] != 0;
                let plays = r.out.result & NO_EFFECT == 0 && (r.hit_marker & ignore == 0 || !sub);
                b.show(ShowEvent::HitAnimation { side: side as u8, plays });
            }
            // Cmd_waitmessage and Cmd_pause: FireRed's waits, in sixtieths of a second as the script gives them.
            "waitmessage" => b.show(ShowEvent::WaitMessage { frames: show::wait_frames(arg(0)) }),
            "pause" => b.show(ShowEvent::Pause { frames: show::wait_frames(arg(0)) }),
            "playanimation" => {
                let side = who(&r, arg(0));
                let anim_arg = if arg(2) == "sB_ANIM_ARG1" { r.anim_arg1 } else { 0 };
                // B_ANIM_TURN_TRAP plays the trapping move's own look (General_TurnTrap reads gBattleStruct->wrappedMove).
                let anim = match (arg(1), b.wrapped_move[side].as_ref()) {
                    ("B_ANIM_TURN_TRAP", Some(m)) => format!("B_ANIM_TURN_TRAP:{m}"),
                    (a, _) => a.to_owned(),
                };
                b.show(ShowEvent::PlayAnimation { side: side as u8, anim, arg: anim_arg });
            }
            "makevisible" => {
                let side = who(&r, arg(0));
                b.show(ShowEvent::MakeVisible { side: side as u8 });
            }
            // The first battle: the foe's HP bar moving teaches OAK's first lesson (battle_controller_opponent.c 304,
            // PrintOakText_InflictingDamageIsKey), said once, as the bar stops.
            "healthbarupdate" => {
                // Cmd_healthbarupdate (1708-1745): the bar moves unless the move had NO_EFFECT or a SUBSTITUTE took the hit;
                // it runs from the HP the Pokemon has now to what the damage (or the heal, below zero) leaves.
                let side = who(&r, arg(0));
                let ignore = hit_marker_bit("HITMARKER_IGNORE_SUBSTITUTE").unwrap_or(0);
                let sub = b.mons[side].status2 & (1 << 24) != 0 && b.substitute_hp[side] != 0 && r.hit_marker & ignore == 0;
                let (from, max) = (b.mons[side].hp, b.mons[side].stats[0]);
                let to = if r.damage < 0 { (i64::from(from) - r.damage).min(i64::from(max)) as u16 } else { from.saturating_sub(r.damage.min(i64::from(u16::MAX)) as u16) };
                let plays = r.out.result & NO_EFFECT == 0 && !sub;
                b.show(ShowEvent::HealthBarUpdate { side: side as u8, from, to: if plays { to } else { from }, max, plays });
                if who(&r, arg(0)) == 1 && b.first_battle && b.flags & 1 == 0 {
                    b.flags |= 1;
                    say_oak(b, "gText_InflictingDamageIsKey", "");
                }
            }
            // Cmd_datahpupdate on the side its argument names: damage, or HP back when gBattleMoveDamage is
            // below zero (RECOVER), never past the most.
            "datahpupdate" => {
                let dside = who(&r, arg(0));
                let hp0 = b.mons[dside].hp;
                if r.out.result & NO_EFFECT == 0 {
                    let side = who(&r, arg(0));
                    let ignore = hit_marker_bit("HITMARKER_IGNORE_SUBSTITUTE").unwrap_or(0);
                    // E-1b SUBSTITUTE. Cmd_datahpupdate (1761-1785): a SUBSTITUTE with HP left takes the damage instead
                    // (at most what it has, gHpDealt); at 0 it fades (BattleScript_SubstituteFade); its bit goes at
                    // MOVEEND_SUBSTITUTE, so a move's own secondary effect still meets it.
                    if b.mons[side].status2 & (1 << 24) != 0 && b.substitute_hp[side] != 0 && r.hit_marker & ignore == 0 && !(r.bypass_sub && side == r.foe) {
                        let damage = r.damage.clamp(0, i64::from(u16::MAX)) as u16;
                        let dealt = damage.min(b.substitute_hp[side]);
                        b.substitute_hp[side] -= dealt;
                        r.hp_dealt = dealt;
                        if b.substitute_hp[side] == 0 {
                            r.stack.push(r.pc);
                            jump(&mut r, "BattleScript_SubstituteFade")?;
                        }
                        b.show(ShowEvent::DataHpUpdate { side: dside as u8, from: hp0, to: hp0, max: b.mons[dside].stats[0], substitute: true });
                        continue;
                    }
                    r.hit_marker &= !ignore;
                    let before = b.mons[side].hp;
                    if r.damage < 0 {
                        let max = b.mons[side].stats[0];
                        b.mons[side].hp = (i64::from(before) - r.damage).min(i64::from(max)) as u16;
                    } else {
                        let damage = r.damage.min(i64::from(u16::MAX)) as u16;
                        // gTakenDmg (gBattleMoveDamage, not what was left to take), unless HITMARKER_SKIP_DMG_TRACK.
                        let skip = hit_marker_bit("HITMARKER_SKIP_DMG_TRACK").unwrap_or(0);
                        if r.hit_marker & skip != 0 {
                            r.hit_marker &= !skip;
                        } else {
                            b.taken_damage[side] = b.taken_damage[side].saturating_add(r.damage.min(i64::from(u32::MAX)) as u32);
                            b.taken_by[side] = if arg(0) == "BS_TARGET" { r.actor } else { r.foe };
                        }
                        b.mons[side].hp = before.saturating_sub(damage);
                        r.hp_dealt = before - b.mons[side].hp;
                        let passive = hit_marker_bit("HITMARKER_PASSIVE_DAMAGE").unwrap_or(0);
                        // physicalDmg / specialDmg (1824-1853): not for passive damage or PAIN SPLIT.
                        if r.hit_marker & passive == 0 && r.move_id != "MOVE_PAIN_SPLIT" {
                            let by = if arg(0) == "BS_TARGET" { r.actor } else { r.foe };
                            b.record_hit(side, by, r.hp_dealt, physical(b, &r)?);
                            r.damaged[side] |= r.hp_dealt != 0;
                        }
                        if side == r.foe && side != r.actor && r.hit_marker & passive == 0 {
                            r.out.damage += r.hp_dealt;
                            r.out.hit = true;
                        }
                    }
                }
                b.show(ShowEvent::DataHpUpdate { side: dside as u8, from: hp0, to: b.mons[dside].hp, max: b.mons[dside].stats[0], substitute: false });
            }
            // Cmd_tryhealhalfhealth: half the most HP back (at least 1), or the fail script at full HP; with
            // BS_ATTACKER the user becomes the target for the rest of the move.
            "tryhealhalfhealth" => {
                if arg(1) == "BS_ATTACKER" {
                    r.foe = r.actor;
                }
                let t = &b.mons[r.foe];
                r.damage = -i64::from((t.stats[0] / 2).max(1));
                if t.hp == t.stats[0] {
                    jump(&mut r, arg(0))?;
                }
            }
            // The save's game statistics (GAME_STAT_USED_STRUGGLE and the like): the game keeps none, so there is
            // nothing to count yet.
            "incrementgamestat" => {}
            // Cmd_checkteamslost: outside link battles it sets gBattleOutcome and goes on; the battle's result is
            // worked out after the script (M4 note 10).
            "checkteamslost" => {}
            "clearstatusfromeffect" => {
                let side = who(&r, arg(0));
                let (s1, s2) = status_flags(r.effect).ok_or_else(|| format!("{}: clearstatusfromeffect for effect {} is not built yet", r.move_id, r.effect))?;
                b.mons[side].status &= !s1;
                b.mons[side].status2 &= !s2;
                r.effect = 0;
                r.multihit_effect = 0;
            }
            "jumpifword" if arg(1) == "gBattleMoveDamage" => {
                let y: i64 = if arg(2) == "NULL" { 0 } else { arg(2).parse().unwrap_or(0) };
                if compare(arg(0), r.damage.max(0) as usize, y as usize).ok_or_else(|| format!("{}: jumpifword {}", r.move_id, arg(0)))? {
                    jump(&mut r, arg(3))?;
                }
            }
            "jumpifword" => {
                if arg(1) != "gHitMarker" {
                    return Err(format!("{}: jumpifword {} is not built yet", r.move_id, arg(1)));
                }
                let bits = bits_of(arg(2), hit_marker_bit).ok_or_else(|| format!("{}: jumpifword {}", r.move_id, arg(2)))?;
                if compare(arg(0), r.hit_marker as usize, bits as usize).ok_or_else(|| format!("{}: jumpifword {}", r.move_id, arg(0)))? {
                    jump(&mut r, arg(3))?;
                }
            }
            "jumpifabilitypresent" => {
                let ability = data.abilities.iter().position(|a| a == arg(0)).ok_or_else(|| format!("{}: no ability {}", r.move_id, arg(0)))?;
                if b.mons.iter().any(|m| usize::from(m.ability) == ability && m.hp != 0) {
                    jump(&mut r, arg(1))?;
                }
            }
            // Cmd_setseeded: a miss, a seed already there or a GRASS target fail with their lines; otherwise the
            // target is seeded for the user (STATUS3_LEECHSEED and the user's battler in the low bits).
            "setseeded" => {
                let t = &mut b.mons[r.foe];
                if r.out.result & NO_EFFECT != 0 || t.status3 & (1 << 2) != 0 {
                    r.out.result |= MISSED;
                    r.chooser = 1; // B_MSG_LEECH_SEED_MISS
                } else if t.types.contains(&12) {
                    r.out.result |= MISSED;
                    r.chooser = 2; // B_MSG_LEECH_SEED_FAIL
                } else {
                    t.status3 |= (1 << 2) | r.actor as u32;
                    r.chooser = 0; // B_MSG_LEECH_SEED_SET
                }
            }
            "copyword" => match (arg(0), arg(1)) {
                ("gBattleMoveDamage", "gHpDealt") => r.damage = i64::from(r.hp_dealt),
                ("gBattleMoveDamage", "sBIDE_DMG") => r.damage = r.bide_damage,
                // PAIN SPLIT's second half: the target's share (Cmd_painsplitdmgcalc stored it).
                ("gBattleMoveDamage", "sPAINSPLIT_HP") => r.damage = r.painsplit_hp,
                // ENDEAVOR keeps its damage across the accuracy check and typecalc (gHpDealt is FireRed's s32).
                ("gHpDealt", "gBattleMoveDamage") => r.hp_dealt = r.damage.clamp(0, i64::from(u16::MAX)) as u16,
                _ => return Err(format!("{}: copyword {} {} is not built yet", r.move_id, arg(0), arg(1))),
            },
            // Cmd_adjustsetdamage: FOCUS BAND and ENDURE only, neither in a battle yet.
            "adjustsetdamage" => hang_on(b, data, &mut r, true),
            // Cmd_typecalc2: LEVITATE against GROUND, and "doesn't affect" (the other flags come with damagecalc).
            "typecalc2" => {
                let t = b.mons[r.foe].clone();
                // gBattleMoves[].type (not a dynamic type); a 0 for either type ends the walk with DOESNT_AFFECT_FOE;
                // the SE / NVE flags it gathers feed WONDER GUARD (4423-4433).
                let mv = move_of(data, &r.move_id)?;
                let move_type = mv.move_type;
                if t.ability == 26 && move_type == 4 {
                    r.out.result |= MISSED | DOESNT_AFFECT_FOE;
                    r.miss_type = 4; // B_MSG_GROUND_MISS
                } else {
                    let (mut se, mut nve) = (false, false);
                    for (atk, def, mul) in type_table(data)? {
                        if atk == FORESIGHT {
                            if t.status2 & STATUS2_FORESIGHT != 0 {
                                break;
                            }
                            continue;
                        }
                        if atk == move_type && (def == t.types[0] || (def == t.types[1] && t.types[0] != t.types[1])) {
                            match mul {
                                0 => {
                                    r.out.result |= DOESNT_AFFECT_FOE;
                                    break;
                                }
                                5 => nve = true,
                                20 => se = true,
                                _ => {}
                            }
                        }
                    }
                    if t.ability == 25 && attacks_this_turn(b, data, &r) && (!se || nve) && mv.power != 0 {
                        r.out.result |= MISSED;
                        r.miss_type = 3; // B_MSG_AVOIDED_DMG
                        record_ability(b, r.foe, 25);
                    }
                }
                if r.out.result & DOESNT_AFFECT_FOE != 0 {
                    b.unable[actor] = true; // gProtectStructs[].targetNotAffected
                }
            }
            "rolloutdamagecalculation" => {
                if r.out.result & NO_EFFECT != 0 {
                    cancel_multi(b, actor);
                    jump(&mut r, "BattleScript_MoveMissedPause")?;
                    continue;
                }
                if b.mons[actor].status2 & (1 << 12) == 0 {
                    b.rollout_timer[actor] = 5;
                    b.mons[actor].status2 |= 1 << 12;
                    b.locked_move[actor] = Some(r.move_id.clone());
                }
                b.rollout_timer[actor] = b.rollout_timer[actor].saturating_sub(1);
                if b.rollout_timer[actor] == 0 {
                    b.mons[actor].status2 &= !(1 << 12);
                }
                r.dynamic_power = rollout_power(r.mv.power, b.rollout_timer[actor], b.mons[actor].status2 & (1 << 30) != 0);
            }
            "furycuttercalc" => {
                if r.out.result & NO_EFFECT != 0 {
                    b.fury_cutter[actor] = 0;
                    jump(&mut r, "BattleScript_MoveMissedPause")?;
                    continue;
                }
                if b.fury_cutter[actor] != 5 {
                    b.fury_cutter[actor] += 1;
                }
                r.dynamic_power = fury_cutter_power(r.mv.power, b.fury_cutter[actor]);
            }
            // Cmd_setdefensecurlbit (DEFENSE CURL; ROLLOUT reads it).
            "setdefensecurlbit" => b.mons[actor].status2 |= 1 << 30,
            // Cmd_removeitem (battle_script_commands.c 5642-5655): the item is used up; usedHeldItems keeps which.
            "removeitem" => {
                let side = who(&r, arg(0));
                b.used_held_item[side] = b.mons[side].held_item.take();
                b.used_item_turn[side] = true;
            }
            // Cmd_setrain, setsunny, setsandstorm, sethail (battle_script_commands.c): five turns of the weather, or
            // "But it failed!" (MISSED, B_MSG_WEATHER_FAILED) when it is already that weather.
            "setrain" | "setsunny" | "setsandstorm" | "sethail" => {
                let (bits, set, chooser) = match op.as_str() {
                    "setrain" => (WEATHER_RAIN, 1 << 0, 0),
                    "setsunny" => (WEATHER_SUN, 1 << 5, 4),
                    "setsandstorm" => (WEATHER_SANDSTORM, 1 << 3, 3),
                    _ => (WEATHER_HAIL, 1 << 7, 5),
                };
                if b.weather & bits != 0 {
                    r.out.result |= MISSED;
                    r.chooser = 2; // B_MSG_WEATHER_FAILED
                } else {
                    b.weather = set;
                    b.weather_turns = 5;
                    r.chooser = chooser;
                }
            }
            // Cmd_trycastformdatachange (battle_script_commands.c 9302-9313): the battler sBATTLER (BattleScript_WeatherFormChanges walks the
            // battlers after a weather starts or ends) takes the look CastformDataTypeChange says, with BattleScript_CastformChange's line.
            "trycastformdatachange" => {
                let side = r.scr_counter as usize;
                if side < b.mons.len() {
                    castform_change(b, data, side)?;
                }
            }
            // Cmd_weatherdamage (battle_script_commands.c 7216): a sixteenth (at least 1) in a sandstorm (not
            // ROCK, STEEL, GROUND or SAND VEIL) or hail (not ICE), not while underground (DIG) or underwater
            // (DIVE), only while the weather has effect (no CLOUD NINE or AIR LOCK on the field). The ghost
            // battle without the SILPH SCOPE (no damage to the foe) is not in the game yet.
            "weatherdamage" => {
                let m = &b.mons[r.actor];
                let hidden = m.status3 & ((1 << 7) | (1 << 18)) != 0;
                let sixteenth = i64::from((m.stats[0] / 16).max(1));
                r.damage = 0;
                if weather_has_effect(b) && !hidden {
                    if b.weather & WEATHER_SANDSTORM != 0 && !m.types.iter().any(|t| matches!(t, 5 | 8 | 4)) && m.ability != 8 {
                        r.damage = sixteenth;
                    }
                    // SNOW CLOAK (an added ability; the simulator's onImmunity('hail')) takes no hail damage.
                    if b.weather & WEATHER_HAIL != 0 && !m.types.contains(&15) && m.ability != 81 {
                        r.damage = sixteenth;
                    }
                }
            }
            // gBattlerAttacker = gBattlerByTurnOrder[gBattleCommunication[0]] (the damaging weather's loop).
            "copyarraywithindex" => {
                r.actor = r.turn_order[r.comm0.min(r.turn_order.len() - 1)];
                r.foe = battle::opposite(r.actor);
            }
            "playanimation_var" => {
                let side = who(&r, arg(0));
                let anim_arg = if arg(2) == "sB_ANIM_ARG1" { r.anim_arg1 } else { 0 };
                // B_ANIM_TURN_TRAP plays the trapping move's own look (General_TurnTrap reads gBattleStruct->wrappedMove).
                let anim = match (arg(1), b.wrapped_move[side].as_ref()) {
                    ("B_ANIM_TURN_TRAP", Some(m)) => format!("B_ANIM_TURN_TRAP:{m}"),
                    (a, _) => a.to_owned(),
                };
                b.show(ShowEvent::PlayAnimation { side: side as u8, anim, arg: anim_arg });
            }
            // Two byte counters against gBattlersCount (2 in a single battle, 4 in a double).
            "jumpifbytenotequal" => {
                // gBattlersCount: 2 in a single battle, 4 in a double.
                let (x, y) = match (arg(0), arg(1)) {
                    ("gBattleCommunication", "gBattlersCount") => (r.comm0 as usize, b.mons.len()),
                    ("sBATTLER", "gBattlersCount") => (r.scr_counter as usize, b.mons.len()),
                    // E-1b: TEETER DANCE's walk over the battlers; CURSE's GHOST test of who it aims at.
                    ("gBattlerTarget", "gBattlersCount") => (r.foe, b.mons.len()),
                    ("gBattlerAttacker", "gBattlerTarget") => (actor, r.foe),
                    (x, y) => return Err(format!("{}: jumpifbytenotequal {x} {y} is not built yet", r.move_id)),
                };
                if x != y {
                    jump(&mut r, arg(2))?;
                }
            }
            // E-1b: TEETER DANCE passes over its user (jumpifbyteequal, the macro of jumpifarrayequal).
            "jumpifbyteequal" => {
                if actor == r.foe {
                    jump(&mut r, arg(2))?;
                }
            }
            // Cmd_recoverbasedonsunlight (battle_script_commands.c 8478): at full HP, jump; else half the most HP
            // back with no weather (or CLOUD NINE / AIR LOCK), two thirds in sun, a quarter in other weather.
            "recoverbasedonsunlight" => {
                r.foe = actor;
                let m = &b.mons[actor];
                if m.hp == m.stats[0] {
                    jump(&mut r, arg(0))?;
                } else {
                    let max = i64::from(m.stats[0]);
                    let heal = if b.weather == 0 || !weather_has_effect(b) {
                        max / 2
                    } else if b.weather & WEATHER_SUN != 0 {
                        20 * max / 30
                    } else {
                        max / 4
                    };
                    r.damage = -heal.max(1);
                }
            }
            // Cmd_setweatherballtype: in weather with effect, double damage and the weather's type.
            "setweatherballtype" => {
                if weather_has_effect(b) {
                    if b.weather != 0 {
                        r.multiplier = 2;
                    }
                    r.mv.move_type = if b.weather & WEATHER_RAIN != 0 {
                        11
                    } else if b.weather & WEATHER_SANDSTORM != 0 {
                        5
                    } else if b.weather & WEATHER_SUN != 0 {
                        10
                    } else if b.weather & WEATHER_HAIL != 0 {
                        15
                    } else {
                        0
                    };
                }
            }
            // Cmd_negativedamage (battle_script_commands.c): half the HP the hit took back, at least 1 (ABSORB,
            // MEGA DRAIN, GIGA DRAIN, LEECH LIFE, DREAM EATER).
            // MB-5 (b.modern_fractions): half rounded to the nearest (Showdown battle.ts drain, generation 5 on).
            // MA-3 part 2b: an added move's own share (DRAINING KISS 3/4), rounded as the newest games round.
            "negativedamage" => {
                r.damage = -(match r.drain_share {
                    Some([n, d]) => round_share(r.hp_dealt, n, d),
                    None if b.modern_fractions => round_share(r.hp_dealt, 1, 2),
                    None => i64::from(r.hp_dealt / 2),
                })
                .max(1);
                // AB-1, today's LIQUID OOZE (data/abilities.ts 2403-2416, onSourceTryHeal: the effect 'drain', which DREAM EATER's
                // drain is): the draining user loses what it would gain. FireRed's script asks only the plain absorbing moves.
                if b.modern_abilities && r.move_id == "MOVE_DREAM_EATER" && b.mons[r.foe].ability == 64 {
                    record_ability(b, r.foe, 64);
                    r.with_ability = r.foe;
                    r.hit_marker |= hit_marker_bit("HITMARKER_IGNORE_SUBSTITUTE").unwrap_or(0);
                    jump(&mut r, "BattleScript_AbsorbLiquidOoze")?;
                }
            }
            // Cmd_setprotectlike (battle_script_commands.c 6221): the uses in a row start again unless the last
            // move tried was PROTECT, DETECT or ENDURE; it works when a draw is at most sProtectSuccessRates[uses]
            // and the user is not the turn's last to act (the draw is made either way). Past four uses FireRed
            // reads beyond the table, into sMovesForbiddenToCopy (MOVE_METRONOME, STRUGGLE, SKETCH, MIMIC).
            "setprotectlike" => {
                let last = b.last_resulting_move[actor].as_deref();
                if !matches!(last, Some("MOVE_PROTECT" | "MOVE_DETECT" | "MOVE_ENDURE")) {
                    b.protect_uses[actor] = 0;
                }
                const RATES: [u16; 8] = [u16::MAX, u16::MAX / 2, u16::MAX / 4, u16::MAX / 8, 118, 165, 166, 102];
                let rate = *RATES.get(usize::from(b.protect_uses[actor])).ok_or_else(|| format!("{}: protect used {} times in a row", r.move_id, b.protect_uses[actor]))?;
                // MA-0 name (MB-8): the simulator's generation 3 stall onStallMove randomChance(1, 2) (true works: 0;
                // false: the highest draw, which only the first use's sure rate passes).
                let drawn = b.rng.told("onStallMove:1/2", |v| if v.as_bool().unwrap_or(true) { 0 } else { u16::MAX });
                if rate >= drawn && not_last_action(b, &r) {
                    if r.mv.effect == "EFFECT_PROTECT" {
                        b.protected[actor] = true;
                        r.chooser = 0; // B_MSG_PROTECTED_ITSELF
                    }
                    if r.mv.effect == "EFFECT_ENDURE" {
                        b.endured[actor] = true;
                        r.chooser = 1; // B_MSG_BRACED_ITSELF
                    }
                    b.protect_uses[actor] += 1;
                } else {
                    b.protect_uses[actor] = 0;
                    r.chooser = 2; // B_MSG_PROTECT_FAILED
                    r.out.result |= MISSED;
                }
            }
            // Cmd_setsemiinvulnerablebit and clearsemiinvulnerablebit (battle_script_commands.c 8618-8655): FLY
            // and BOUNCE in the air, DIG underground, DIVE underwater, by the move.
            "setsemiinvulnerablebit" | "clearsemiinvulnerablebit" => {
                let bit = match r.move_id.as_str() {
                    "MOVE_FLY" | "MOVE_BOUNCE" => 1 << 6,
                    "MOVE_DIG" => 1 << 7,
                    "MOVE_DIVE" => 1 << 18,
                    _ => 0,
                };
                if op == "setsemiinvulnerablebit" {
                    b.mons[actor].status3 |= bit;
                } else {
                    b.mons[actor].status3 &= !bit;
                }
            }
            // Cmd_dmgtolevel: the damage is the user's level (SEISMIC TOSS, NIGHT SHADE).
            "dmgtolevel" => r.damage = i64::from(b.mons[actor].level),
            // Cmd_trycopyability (ROLE PLAY, battle_script_commands.c 8884-8897): the user takes the target's ability,
            // unless it has none or WONDER GUARD (25).
            "trycopyability" => {
                let a = b.mons[r.foe].ability;
                if a != 0 && a != 25 {
                    b.mons[actor].ability = a;
                } else {
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_tryswapabilities (SKILL SWAP, 8999-9017): fails when neither has an ability, either has WONDER GUARD,
            // or the move had no effect; else they trade.
            "tryswapabilities" => {
                let (x, y) = (b.mons[actor].ability, b.mons[r.foe].ability);
                if (x == 0 && y == 0) || x == 25 || y == 25 || r.out.result & NO_EFFECT != 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    (b.mons[actor].ability, b.mons[r.foe].ability) = (y, x);
                }
            }
            // Cmd_stockpile (battle_script_commands.c 6568-6584): a fourth fails (MISSED, B_MSG_CANT_STOCKPILE); else one
            // more, its count in the line (B_MSG_STOCKPILED).
            "stockpile" => {
                if b.stockpile[actor] == 3 {
                    r.out.result |= MISSED;
                    r.chooser = 1;
                } else {
                    b.stockpile[actor] += 1;
                    r.buff1 = b.stockpile[actor].to_string();
                    r.chooser = 0;
                }
            }
            // Cmd_stockpiletobasedamage (6586-6609, SPIT UP): with none stockpiled it fails; else CalculateBaseDamage (no
            // critical hit) times the count, unless the foe protected itself, and the count is spent either way. HELPING
            // HAND's x1.5 is a double battle's.
            "stockpiletobasedamage" => {
                if b.stockpile[actor] == 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    if r.miss_type != 1 {
                        let critical = std::mem::replace(&mut r.out.critical, false);
                        r.damage = i64::from(calculate_base_damage(b, data, &mut r, actor)?) * i64::from(b.stockpile[actor]);
                        r.out.critical = critical;
                    }
                    b.stockpile[actor] = 0;
                }
            }
            // Cmd_settypetoterrain (9389-9402, CAMOUFLAGE): the type of the battle's rule ground (sTerrainToType 793-805:
            // GRASS for grass, GROUND for sand, WATER for water, pond and underwater, ROCK for mountain and cave,
            // NORMAL for a building or plain ground); when the user already has it as either type it fails, else both
            // its types become it, the type's name in gBattleTextBuff1.
            "settypetoterrain" => {
                use crate::ground::*;
                let t: u8 = match b.ground {
                    GRASS | LONG_GRASS => 12,
                    SAND => 4,
                    UNDERWATER | WATER | POND => 11,
                    MOUNTAIN | CAVE => 5,
                    _ => 0,
                };
                if b.mons[actor].types.contains(&t) {
                    jump(&mut r, arg(0))?;
                } else {
                    b.mons[actor].types = [t, t];
                    r.buff1 = TYPE_SHORT_NAMES.get(usize::from(t)).copied().unwrap_or("???").into();
                }
            }
            // Cmd_callterrainattack (8718-8725, NATURE POWER): gCurrentMove becomes the battle's rule ground's move
            // (sNaturePowerMoves 741-753: STUN SPORE, RAZOR LEAF, EARTHQUAKE, HYDRO PUMP, SURF, BUBBLEBEAM, ROCK SLIDE,
            // SHADOW BALL, SWIFT for a building or plain ground), its "used" line may be said again, and its script is
            // pushed, to run at NATURE POWER's `return`. gChosenMove stays NATURE POWER. One Pokemon a side: every
            // called move's target is the foe.
            "callterrainattack" => {
                use crate::ground::*;
                let called = match b.ground {
                    GRASS => "MOVE_STUN_SPORE",
                    LONG_GRASS => "MOVE_RAZOR_LEAF",
                    SAND => "MOVE_EARTHQUAKE",
                    UNDERWATER => "MOVE_HYDRO_PUMP",
                    WATER => "MOVE_SURF",
                    POND => "MOVE_BUBBLE_BEAM",
                    MOUNTAIN => "MOVE_ROCK_SLIDE",
                    CAVE => "MOVE_SHADOW_BALL",
                    _ => "MOVE_SWIFT",
                };
                r.hit_marker &= !hit_marker_bit("HITMARKER_ATTACKSTRING_PRINTED").unwrap_or(0);
                let script = data.script_of(called).ok_or_else(|| format!("{called} has no script"))?;
                let pc = *data.labels.get(script).ok_or_else(|| format!("no label {script}"))?;
                r.move_id = called.into();
                r.mv = move_of(data, called)?;
                r.foe = called_move_target(b, data, actor, called)?;
                r.stack.push(pc);
            }
            // Cmd_getsecretpowereffect (9226-9259, SECRET POWER): the hit's added effect by the battle's rule ground:
            // GRASS poison, LONG GRASS sleep, SAND accuracy -1, UNDERWATER Defense -1, WATER Attack -1, POND Speed -1,
            // MOUNTAIN confusion, CAVE flinch, anything else paralysis (its 30% chance is the move's own).
            "getsecretpowereffect" => {
                use crate::ground::*;
                let name = match b.ground {
                    GRASS => "MOVE_EFFECT_POISON",
                    LONG_GRASS => "MOVE_EFFECT_SLEEP",
                    SAND => "MOVE_EFFECT_ACC_MINUS_1",
                    UNDERWATER => "MOVE_EFFECT_DEF_MINUS_1",
                    WATER => "MOVE_EFFECT_ATK_MINUS_1",
                    POND => "MOVE_EFFECT_SPD_MINUS_1",
                    MOUNTAIN => "MOVE_EFFECT_CONFUSION",
                    CAVE => "MOVE_EFFECT_FLINCH",
                    _ => "MOVE_EFFECT_PARALYSIS",
                };
                r.effect = effect_byte(name).ok_or_else(|| format!("{}: the move effect {name} is not built yet", r.move_id))?;
            }
            // Cmd_setforcedtarget (FOLLOW ME): the side's FOLLOW ME timer, which only a double battle reads: in a single
            // battle the move says its line and nothing more.
            // Cmd_tryswapitems (battle_script_commands.c 8798-8881, TRICK): the opponent's side never swaps (not a link
            // battle); nor when either slot's item was knocked off (knockedOffMons), both hold nothing, or either holds an
            // ENIGMA BERRY or mail; a target's STICKY HOLD keeps it (BattleScript_StickyHoldActivates); else the items
            // change hands, both CHOICE BAND holds end, gBattleTextBuff1 the user's new item and 2 its old, and the line by
            // what moved (B_MSG_ITEM_SWAP_TAKEN 0, GIVEN 1, BOTH 2). Each is the Pokemon's own from now on (REQUEST_HELD-
            // ITEM_BATTLE): the write-back gives the player's Pokemon the item it took. The user's takes effect at once
            // here (FireRed's changedItems waits for MOVEEND_CHANGED_ITEMS, after this move's own steps, which read none).
            // Cmd_transformdataexecution (7398-7440, TRANSFORM): gChosenMove MOVE_UNAVAILABLE; a target already TRANSFORMED
            // or out of reach (DIG, FLY...) and it fails (B_MSG_TRANSFORM_FAILED); else the user is TRANSFORMED, its DISABLE
            // and MIMIC slots end, and it takes the target's kind, its five stats (not HP), moves, IVs, stat stages,
            // ability and types, each move's PP at most 5 (B_MSG_TRANSFORMED, gBattleTextBuff1 the kind). Nothing of it
            // reaches the party: its own PP as it was are kept (Mon::transform_pp), and a switch ends it (left_field).
            // BATON PASS (BattleScript_EffectBatonPass): Cmd_jumpifcantswitch (no other party Pokemon able to come in ->
            // jump; SWITCH_IGNORE_ESCAPE_PREVENTION: being trapped does not stop it); Cmd_openpartyscreen: the player's
            // choice (Battle::baton_target, made on choosing the move) or a trainer's next able one in party order (the
            // field's own rule for a trainer's next Pokemon; FireRed's GetMostSuitableMonToSwitchInto is not built), set
            // as the switch (Battle::forced_switch, written back by the field as ROAR's is); none -> jump.
            // switchhandleorder and hpthresholds change nothing in a single battle (turn order, the HP bar's colour).
            "jumpifcantswitch" => {
                let side = actor;
                let able = |b: &Battle, i: usize| i != b.party_active[side] && b.party_order[battle::side_of(side)].get(i).is_some_and(|m| m.hp != 0);
                if !(0..b.party_order[battle::side_of(side)].len()).any(|i| able(b, i)) {
                    jump(&mut r, arg(1))?;
                }
            }
            "openpartyscreen" => {
                let side = who(&r, arg(0));
                let able = |b: &Battle, i: usize| i != b.party_active[side] && b.party_order[battle::side_of(side)].get(i).is_some_and(|m| m.hp != 0);
                // BL-3150: the player's choice (asked here, in the middle of the move, when the screen asks: the run
                // stops for it, Battle::awaiting_pick); a trainer's is FireRed's GetMostSuitableMonToSwitchInto
                // (OpponentHandleChoosePokemon, battle_controller_opponent.c 1410-1443).
                let slot = if side == 0 {
                    if b.baton_target[0].is_none() && b.ask_mid_move && (0..b.party_order[0].len()).any(|i| able(b, i)) {
                        b.awaiting_pick = true;
                        return Err(AWAITING_PICK.into());
                    }
                    b.baton_target[0].take().filter(|&i| able(b, i))
                } else {
                    let slots: Vec<usize> = (0..b.party_order[battle::side_of(side)].len()).filter(|&i| able(b, i)).collect();
                    let mons: Vec<&battle::Mon> = slots.iter().map(|&i| &b.party_order[battle::side_of(side)][i]).collect();
                    most_suitable_switch_in(b, data, side, &mons)?.map(|k| slots[k])
                };
                match slot {
                    Some(slot) => b.forced_switch[side] = Some(slot),
                    None => jump(&mut r, arg(1))?,
                }
            }
            "switchhandleorder" | "hpthresholds" => {}
            "transformdataexecution" => {
                r.chosen_unavailable = true;
                let t = r.foe;
                if b.mons[t].status2 & (1 << 21) != 0 || b.mons[t].status3 & battle::SEMI_INVULNERABLE != 0 {
                    r.out.result |= FAILED;
                    r.chooser = 1;
                } else {
                    let target = b.mons[t].clone();
                    let pp = target.moves.iter().map(|m| move_of(data, m).map(|mv| mv.pp.min(5))).collect::<Result<Vec<_>, _>>()?;
                    (b.disabled_move[actor], b.disable_timer[actor]) = (None, 0);
                    r.buff1 = target.species.to_uppercase();
                    let user = &mut b.mons[actor];
                    if user.status2 & (1 << 21) == 0 {
                        user.transform_pp = Some(user.pp.clone());
                    }
                    user.status2 |= 1 << 21;
                    user.mimicked = 0;
                    user.species = target.species;
                    user.stats[1..].copy_from_slice(&target.stats[1..]);
                    (user.moves, user.ivs, user.stages, user.ability, user.types, user.pp) = (target.moves, target.ivs, target.stages, target.ability, target.types, pp);
                    r.chooser = 0;
                }
            }
            // Cmd_copymovepermanently (7768-7819, SKETCH): gChosenMove MOVE_UNAVAILABLE; a TRANSFORMED user, or a target
            // whose last printed move is none, STRUGGLE, SKETCH or MOVE_UNAVAILABLE, or one the user already knows in
            // another slot, and it fails; else SKETCH's slot becomes that move with its full PP, for good: the party
            // Pokemon keeps it (REQUEST_MOVES_PP_BATTLE; Mon::sync_to_pokemon writes a sketched slot's move).
            "copymovepermanently" => {
                r.chosen_unavailable = true;
                let m = b.last_printed[r.foe].clone().filter(|m| !matches!(m.as_str(), "MOVE_NONE" | MOVE_UNAVAILABLE | "MOVE_SKETCH") && m != battle::STRUGGLE);
                let known = |m: &str| b.mons[actor].moves.iter().any(|x| x != "MOVE_SKETCH" && x == m);
                match m.filter(|m| b.mons[actor].status2 & (1 << 21) == 0 && !known(m)) {
                    Some(m) if slot < b.mons[actor].moves.len() => {
                        let pp = move_of(data, &m)?.pp;
                        r.buff1 = data.move_names.get(&m).cloned().unwrap_or_else(|| m.trim_start_matches("MOVE_").replace('_', " "));
                        let user = &mut b.mons[actor];
                        user.moves[slot] = m;
                        if let Some(p) = user.pp.get_mut(slot) {
                            *p = pp;
                        }
                        user.sketched |= 1 << slot;
                        user.sketched_moves[slot] = Some(user.moves[slot].clone());
                        user.mimicked &= !(1 << slot);
                    }
                    _ => jump(&mut r, arg(0))?,
                }
            }
            "tryswapitems" => {
                let (a, t) = (actor, r.foe);
                let knocked = |b: &Battle, side: usize| b.knocked_off_slots[battle::side_of(side)] & (1 << b.party_active[side].min(7)) != 0;
                let unswappable = |i: &Option<String>| i.as_deref().is_some_and(|i| i == "ITEM_ENIGMA_BERRY" || i.ends_with("_MAIL"));
                let (ia, it) = (b.mons[a].held_item.clone(), b.mons[t].held_item.clone());
                if a == 1 || knocked(b, a) || knocked(b, t) || (ia.is_none() && it.is_none()) || unswappable(&ia) || unswappable(&it) || crate::mega::item_locked(&b.mons[a]) || crate::mega::item_locked(&b.mons[t]) {
                    jump(&mut r, arg(0))?;
                } else if b.mons[t].ability == 60 {
                    record_ability(b, t, 60);
                    r.with_ability = t;
                    jump(&mut r, "BattleScript_StickyHoldActivates")?;
                } else {
                    let old = (b.mons[a].held_item.take(), std::mem::take(&mut b.mons[a].held_item_name), std::mem::take(&mut b.mons[a].held_item_id));
                    let new = (b.mons[t].held_item.take(), std::mem::take(&mut b.mons[t].held_item_name), std::mem::take(&mut b.mons[t].held_item_id));
                    r.chooser = match (old.0.is_some(), new.0.is_some()) {
                        (true, true) => 2,
                        (false, true) => 0,
                        _ => 1,
                    };
                    (r.buff1, r.buff2) = (new.1.clone(), old.1.clone());
                    (b.mons[a].held_item, b.mons[a].held_item_name, b.mons[a].held_item_id) = new;
                    (b.mons[t].held_item, b.mons[t].held_item_name, b.mons[t].held_item_id) = old;
                    b.choiced_move = Default::default();
                }
            }
            // Cmd_setforcedtarget (battle_script_commands.c 8702-8707): the user's side's followmeTimer is 1 and its target the user:
            // the foes' MOVE_TARGET_SELECTED moves aim at it for the rest of the turn (HandleAction_UseMove, battle_main.c 4026-4033;
            // the counter-moves and COPYCAT-likes read it too, 6076, 7579, 7603). In a single battle it draws nothing that was not
            // already coming. MB-8: the newest games fail it outside a double battle (Showdown followme onTry: activePerHalf > 1).
            "setforcedtarget" => {
                if b.modern_details && !b.double {
                    r.out.result |= FAILED;
                    jump(&mut r, "BattleScript_ButItFailed")?;
                } else {
                    b.follow_me[battle::side_of(actor)] = Some(actor);
                }
            }
            // Cmd_trysethelpinghand (8779-8795): the target is the user's partner (position ^ BIT_FLANK); in a double battle, with the
            // partner's place not absent and neither it nor the user already helped, the partner's helpingHand is set (its move's
            // damage is 1.5 times, damagecalc 1219-1220); else it fails. Only the absent flag is read: not whether the partner has
            // moved already (that is Showdown's rule, data/moves.ts helpinghand onTryHit, not the decomp's) and not its HP.
            "trysethelpinghand" => {
                if b.double {
                    let partner = battle::partner(actor);
                    r.foe = partner;
                    if !b.absent[partner] && !b.helping_hand[actor] && !b.helping_hand[partner] {
                        b.helping_hand[partner] = true;
                    } else {
                        jump(&mut r, arg(0))?;
                    }
                } else {
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_assistattackselect (9100-9140, ASSIST): every move of the user's party but the one in battle, in party
            // order (a fainted one's too; IsInvalidForSleepTalkOrAssist and sMovesForbiddenToCopy left out), and one
            // drawn: (Random() & 0xFF) x their number >> 8; none fails it (BattleScript_ButItFailedPpReduce). The
            // "used" line may be said again; the target is the foe (one battler a side).
            "assistattackselect" => {
                const INVALID: [&str; 4] = ["MOVE_SLEEP_TALK", "MOVE_ASSIST", "MOVE_MIRROR_MOVE", "MOVE_METRONOME"];
                const FORBIDDEN: [&str; 18] = FORBIDDEN_TO_COPY;
                let pool: Vec<String> = b.party_order[battle::side_of(actor)]
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != b.party_active[actor])
                    .flat_map(|(_, m)| m.moves.iter().cloned())
                    .filter(|m| !m.is_empty() && m != "MOVE_NONE" && !INVALID.contains(&m.as_str()) && !FORBIDDEN.contains(&m.as_str()) && may_take(b, data, m))
                    .collect();
                if pool.is_empty() {
                    jump(&mut r, arg(0))?;
                } else {
                    let roll = usize::from(b.rng.told("assistattackselect:0-255", |v| v.as_u64().unwrap_or(0) as u16) & 0xff);
                    r.called = pool[roll * pool.len() >> 8].clone();
                    r.hit_marker &= !hit_marker_bit("HITMARKER_ATTACKSTRING_PRINTED").unwrap_or(0);
                    r.foe = called_move_target(b, data, actor, &r.called.clone())?;
                }
            }
            // Cmd_jumptocalledmove (8048-8056): gCurrentMove becomes gCalledMove (TRUE keeps gChosenMove: ASSIST's
            // own) and on to its effect's script.
            "jumptocalledmove" => {
                let called = std::mem::take(&mut r.called);
                let script = data.script_of(&called).ok_or_else(|| format!("{called} has no script"))?;
                let pc = *data.labels.get(script).ok_or_else(|| format!("no label {script}"))?;
                r.mv = move_of(data, &called)?;
                r.bypass_sub = data.moves.get(&called).is_some_and(|m| m.bypass_substitute);
                if arg(0) != "TRUE" {
                    r.chosen = called.clone();
                }
                r.move_id = called;
                r.pc = pc;
            }
            // Cmd_trysetfutureattack (battle_script_commands.c, FUTURE SIGHT and DOOM DESIRE): one already coming to the
            // target fails it; else the move, its user and 3 turns are kept for the target with the damage worked out
            // now (CalculateBaseDamage with the target's side's screens, no critical hit), and the line by the move.
            "trysetfutureattack" => {
                let t = r.foe;
                if b.future_counter[t] != 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    let critical = std::mem::replace(&mut r.out.critical, false);
                    let damage = i64::from(calculate_base_damage(b, data, &mut r, actor)?);
                    r.out.critical = critical;
                    (b.future_counter[t], b.future_move[t], b.future_attacker[t], b.future_damage[t]) = (3, Some(r.move_id.clone()), actor, damage);
                    r.chooser = usize::from(r.move_id == "MOVE_DOOM_DESIRE"); // B_MSG_DOOM_DESIRE 1, FUTURE_SIGHT 0
                }
            }
            // Cmd_trydobeatup (8571-8616, BEAT UP): with the target down it ends (arg 0); else from gBattleCommunication[0]
            // the next of the user's party in party order with HP, a species, not an egg and no status takes the hit:
            // its kind's base ATTACK x the move's power x (its level x 2 / 5 + 2) / the target kind's base DEFENSE,
            // / 50, + 2 (HELPING HAND is a double battle's), its name in gBattleTextBuff1, and the count goes on; none
            // left after at least one hit ends it (arg 0), none at all fails it (arg 1). No party order (a battle the
            // field does not run): the one in battle alone.
            "trydobeatup" => {
                if b.mons[r.foe].hp == 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    let party: Vec<battle::Mon> = if b.party_order[battle::side_of(actor)].is_empty() {
                        vec![b.mons[actor].clone()]
                    } else {
                        b.party_order[battle::side_of(actor)].iter().enumerate().map(|(i, m)| if i == b.party_active[actor] { b.mons[actor].clone() } else { m.clone() }).collect()
                    };
                    let before = r.comm0;
                    while r.comm0 < party.len() && (party[r.comm0].hp == 0 || party[r.comm0].status != 0) {
                        r.comm0 += 1;
                    }
                    if let Some(m) = party.get(r.comm0) {
                        let key = |name: &str| format!("SPECIES_{}", name.to_uppercase().replace(['\'', '.'], "").replace([' ', '-'], "_"));
                        let base = |name: &str, stat: &str| data.species.get(&key(name)).and_then(|s| s.get(stat)).and_then(|v| v.as_i64()).unwrap_or(1);
                        let mut damage = base(&m.species, "baseAttack") * i64::from(r.mv.power);
                        damage *= i64::from(m.level) * 2 / 5 + 2;
                        damage /= base(&b.mons[r.foe].species, "baseDefense").max(1);
                        r.damage = damage / 50 + 2;
                        let n = m.name.to_uppercase();
                        r.buff1 = if battle::side_of(actor) == 0 { n } else if b.is_wild { format!("Wild {n}") } else { format!("Foe {n}") };
                        r.comm0 += 1;
                    } else if before != 0 {
                        jump(&mut r, arg(0))?;
                    } else {
                        jump(&mut r, arg(1))?;
                    }
                }
            }
            // Cmd_forcerandomswitch (battle_script_commands.c 6905-7000, ROAR and WHIRLWIND), one battler a side. A
            // trainer battle: the target's party able to battle (species, not an egg, HP above 0) counted over the party
            // order; under 2 it fails; else TryDoForceSwitchOut (6882-6901: a user of a lower level passes only when
            // (Random() & 0xFF) * (both levels) >> 8, plus 1, is above the target's level / 4), then Random() % 6 until
            // a slot other than the one in battle that can battle (a draw per try), marked for the switch, and on to
            // BattleScript_SuccessForceOut. A wild battle: TryDoForceSwitchOut alone, and the success script ends the
            // battle (B_OUTCOME_PLAYER_TELEPORTED).
            "forcerandomswitch" => {
                let t = r.foe;
                let party_ok = |b: &Battle, i: usize| if i == b.party_active[t] { b.mons[t].hp != 0 } else { b.party_order[battle::side_of(t)].get(i).is_some_and(|m| m.hp != 0) };
                let valid = if b.party_order[battle::side_of(t)].is_empty() { usize::from(b.mons[t].hp != 0) } else { (0..b.party_order[battle::side_of(t)].len()).filter(|&i| party_ok(b, i)).count() };
                if !b.is_wild && valid < 2 {
                    jump(&mut r, arg(0))?;
                } else {
                    let (user, target) = (u32::from(b.mons[actor].level), u32::from(b.mons[t].level));
                    let out = user >= target || {
                        let roll = u32::from(b.rng.told("TryDoForceSwitchOut:0-255", |v| v.as_u64().unwrap_or(255) as u16) & 0xff);
                        ((roll * (user + target)) >> 8) + 1 > target / 4
                    };
                    if !out {
                        jump(&mut r, arg(0))?;
                    } else {
                        if !b.is_wild {
                            // A told slot that is the one in battle, empty or fainted could never end the draws: an
                            // error naming it, not a loop for ever.
                            let mut slot = None;
                            for _ in 0..256 {
                                let i = usize::from(b.rng.told("forcerandomswitch:0-5", |v| v.as_u64().unwrap_or(0) as u16) % 6);
                                if i != b.party_active[t] && party_ok(b, i) {
                                    slot = Some(i);
                                    break;
                                }
                            }
                            let slot = slot.ok_or_else(|| format!("{}: the told forcerandomswitch slot is never one that can come in", r.move_id))?;
                            b.forced_switch[t] = Some(slot);
                        }
                        jump(&mut r, "BattleScript_SuccessForceOut")?;
                    }
                }
            }
            // BattleScript_SuccessForceOut's switch (3283-3300): switchoutabilities (NATURAL CURE), the dragged-out
            // Mon's data (getswitchedmondata, switchindataupdate: SwitchInClearSetData), its line, then its switch-in
            // effects; the one that left goes back into the party order for the field to write back.
            "switchoutabilities" => b.switch_out_abilities(who(&r, arg(0))),
            // Cmd_returntoball (5093-5101) and Cmd_switchinanim (4512-4530): the Pokemon goes back into its ball, and the
            // one that replaces it comes out of its own (its data was set by switchindataupdate, which comes first).
            "returntoball" => {
                let side = who(&r, arg(0));
                let ball = b.mons[side].poke_ball;
                b.show(ShowEvent::ReturnToBall { side: side as u8, ball });
            }
            "getswitchedmondata" => {}
            "switchinanim" => {
                let side = who(&r, arg(0));
                let event = b.switch_in_event(side);
                b.show(event);
            }
            "switchindataupdate" => {
                let side = who(&r, arg(0));
                let slot = b.forced_switch[side].ok_or_else(|| format!("{}: switchindataupdate with no switch drawn", r.move_id))?;
                let old = b.party_active[side];
                let incoming = b.party_order[battle::side_of(side)].get(slot).cloned().ok_or_else(|| format!("{}: no party slot {slot}", r.move_id))?;
                // The one leaving goes back as FireRed keeps it (Mon::left_field: no copied ability, changed types or
                // MIMIC slot), to be dragged in again or put back on the bench by the field.
                // The one leaving as it came in (Battle::came_in), not the party order's copy of it, which the field may
                // have taken from it in battle on an earlier turn (#88 read, fix 2).
                let came = b.came_in[side].clone();
                if let Some(o) = b.party_order[battle::side_of(side)].get_mut(old) {
                    *o = b.mons[side].left_field(came.as_ref().unwrap_or(&*o));
                }
                // BATON PASS's switch keeps what SwitchInClearSetData keeps for it (Battle::enter_passing).
                if r.mv.effect == "EFFECT_BATON_PASS" {
                    b.enter_passing(side, incoming);
                } else {
                    b.enter(side, incoming);
                }
                // A switch in the middle of the turn, as a chosen one (Battle::switch_in's note).
                b.first_turn[side] = 3;
                b.set_active(side, slot);
            }
            "switchineffects" => switch_in_effects(b, data, who(&r, arg(0)))?,
            // Cmd_stockpiletohpheal (6612-6641, SWALLOW): with none stockpiled it fails (B_MSG_SWALLOW_FAILED); at full
            // HP the count is spent and it fails with B_MSG_SWALLOW_FULL_HP; else the user gets back most HP / 2^(3 -
            // count) (at least 1: a quarter, a half, all of it) and the count is spent. The user is the target.
            "stockpiletohpheal" => {
                let count = b.stockpile[actor];
                if count == 0 {
                    r.chooser = 0;
                    jump(&mut r, arg(0))?;
                } else if b.mons[actor].hp == b.mons[actor].stats[0] {
                    b.stockpile[actor] = 0;
                    r.foe = actor;
                    r.chooser = 1;
                    jump(&mut r, arg(0))?;
                } else {
                    r.damage = -i64::from((b.mons[actor].stats[0] >> (3 - count)).max(1));
                    b.stockpile[actor] = 0;
                    r.foe = actor;
                }
            }
            // Cmd_trywish (battle_script_commands.c 8899-8929). 0, WISH: fails while a wish is pending; else it comes true
            // at the end of the next turn (wishCounter 2), naming who wished. 1, BattleScript_WishComesTrue: half the
            // most HP back to the battler in that place (at least 1), or only the line when its HP is full.
            "trywish" => {
                if arg(0) == "0" {
                    if b.wish_counter[actor] == 0 {
                        b.wish_counter[actor] = 2;
                        let n = b.mons[actor].name.to_uppercase();
                        b.wish_name[actor] = if battle::side_of(actor) == 0 { n } else if b.is_wild { format!("Wild {n}") } else { format!("Foe {n}") };
                    } else {
                        jump(&mut r, arg(1))?;
                    }
                } else {
                    let t = r.foe;
                    r.buff1 = b.wish_name[t].clone();
                    r.damage = -i64::from((b.mons[t].stats[0] / 2).max(1));
                    if b.mons[t].hp == b.mons[t].stats[0] {
                        jump(&mut r, arg(1))?;
                    }
                }
            }
            // Cmd_tryrecycleitem (RECYCLE, battle_script_commands.c 9366-9387): the item the user used up comes back
            // when it holds none now (gLastUsedItem names it in the line); else it fails.
            "tryrecycleitem" => {
                if b.used_held_item[actor].is_some() && b.mons[actor].held_item.is_none() {
                    b.mons[actor].held_item = b.used_held_item[actor].take();
                    r.last_item = b.mons[actor].held_item_name.clone();
                } else {
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_setyawn (YAWN): fails on a target already drowsy or with any status; else drowsy, asleep at the end of
            // the next turn (STATUS3_YAWN_TURN(2), counted down at ENDTURN_YAWN).
            "setyawn" => {
                // ELECTRIC TERRAIN's onTryAddVolatile: a grounded target cannot be made drowsy.
                let kept_up = b.terrain == 1 && terrain_grounded(b, r.foe);
                let t = &mut b.mons[r.foe];
                if kept_up || t.status3 & STATUS3_YAWN != 0 || t.status & 0xff != 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    t.status3 |= 2 * STATUS3_YAWN_TURN;
                }
            }
            // Cmd_setdamagetohealthdifference (ENDEAVOR): fails when the target has no more HP than the user; else the
            // damage is the difference.
            "setdamagetohealthdifference" => {
                let (target, user) = (b.mons[r.foe].hp, b.mons[actor].hp);
                if target <= user && b.modern_details {
                    // MB-8: the newest games make it an immunity, "It doesn't affect ..." (Showdown endeavor
                    // onTryImmunity: target.hp > pokemon.hp), through FireRed's own miss path and its line.
                    r.out.result |= MISSED | DOESNT_AFFECT_FOE;
                    jump(&mut r, "BattleScript_MoveMissedPause")?;
                } else if target <= user {
                    jump(&mut r, arg(0))?;
                } else {
                    r.damage = i64::from(target - user);
                }
            }
            // Cmd_painsplitdmgcalc (PAIN SPLIT): fails against a substitute; else both end at the mean of their HP
            // (rounded down): the user's change now (gBattleMoveDamage, negative heals), the target's kept for the
            // script's copyword (gBattleScripting.painSplitHp). gSpecialStatuses' dmg 0xFFFF only keeps COUNTER and
            // MIRROR COAT from reading it, which no built path does from here.
            "painsplitdmgcalc" => {
                if b.mons[r.foe].status2 & (1 << 24) != 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    let mean = (i64::from(b.mons[actor].hp) + i64::from(b.mons[r.foe].hp)) / 2;
                    r.painsplit_hp = i64::from(b.mons[r.foe].hp) - mean;
                    r.damage = i64::from(b.mons[actor].hp) - mean;
                }
            }
            // Cmd_friendshiptodamagecalculation: RETURN's power is friendship x 10 / 25, FRUSTRATION's (255 -
            // friendship) x 10 / 25 (0 leaves the move's own power, as gDynamicBasePower 0 does).
            "friendshiptodamagecalculation" => {
                let f = u16::from(friendship(data, &b.mons[actor]).ok_or_else(|| format!("{}: no base friendship for {}", r.move_id, b.mons[actor].species))?);
                r.dynamic_power = if r.mv.effect == "EFFECT_RETURN" { 10 * f / 25 } else { 10 * (255 - f) / 25 };
            }
            // Cmd_remaininghptopower: FLAIL and REVERSAL by the HP left in 48ths (GetScaledHPFraction, at least 1
            // with any HP) against sFlailHpScaleToPowerTable.
            "remaininghptopower" => {
                let m = &b.mons[actor];
                r.dynamic_power = flail_power(m.hp, m.stats[0]);
            }
            // Cmd_scaledamagebyhealthratio: ERUPTION and WATER SPOUT, power x HP / most HP, at least 1.
            "scaledamagebyhealthratio" => {
                if r.dynamic_power == 0 {
                    let m = &b.mons[actor];
                    r.dynamic_power = ((u32::from(m.hp) * u32::from(r.mv.power as u8) / u32::from(m.stats[0])) as u16).max(1);
                }
            }
            // Cmd_tryKO (battle_script_commands.c Cmd_tryKO): STURDY stops it; else it works when a draw
            // Random() % 100 + 1 is below accuracy + the level difference and the user's level is at least the
            // target's (the draw is made either way): all the target's HP (MOVE_RESULT_ONE_HIT_KO), or all but 1
            // after ENDURE. Failing, it says "attack missed!" (user's level high enough) or "is unaffected!".
            // FOCUS BAND waits for held items in battle.
            "tryKO" => {
                let (user, target) = (&b.mons[actor], &b.mons[r.foe]);
                if target.ability == 5 {
                    record_ability(b, r.foe, 5);
                    r.out.result |= MISSED;
                    jump(&mut r, "BattleScript_SturdyPreventsOHKO")?;
                    continue;
                }
                let (ul, tl) = (user.level, target.level);
                // Taken aim at by this user with its level high enough: a sure KO, no draw; otherwise the draw.
                let hits = if sure_hit(b, &r) && ul >= tl {
                    true
                } else {
                    let chance = (r.mv.accuracy as u16).wrapping_add(ul.wrapping_sub(tl));
                    // MA-0 name (MB-8): the simulator's accuracy roll ("hit": true hits).
                    b.rng.told("hit", |v| if v.as_bool().unwrap_or(true) { 0 } else { 99 }) % 100 + 1 < chance && ul >= tl
                };
                if hits {
                    let hp = i64::from(b.mons[r.foe].hp);
                    if b.endured[r.foe] {
                        r.damage = hp - 1;
                        r.out.result |= FOE_ENDURED;
                    } else {
                        r.damage = hp;
                        r.out.result |= ONE_HIT_KO;
                    }
                } else {
                    r.out.result |= MISSED;
                    r.chooser = if ul >= tl { 0 } else { 1 }; // B_MSG_KO_MISS, B_MSG_KO_UNAFFECTED
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_trysetdestinybondtohappen (battle_script_commands.c 7922-7926): with no test of the move's result.
            "trysetdestinybondtohappen" => arm_destiny_bond(b, &mut r, false),
            // Cmd_settaunt (battle_script_commands.c 8765-8777): 2 turns, or to the label while it runs.
            "settaunt" => {
                // AB-1, today's OBLIVIOUS (data/abilities.ts 3009-3041, onTryHit): TAUNT does nothing to it (it says so, as a failed move).
                if b.modern_abilities && b.mons[r.foe].ability == 12 {
                    record_ability(b, r.foe, 12);
                    jump(&mut r, arg(0))?;
                } else if b.taunt_timer[r.foe] == 0 {
                    b.taunt_timer[r.foe] = 2;
                } else {
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_trysetencore (battle_script_commands.c 7642-7672): the target's last move (gLastMoves; not STRUGGLE,
            // ENCORE or MIRROR MOVE) in its slot with PP, and no ENCORE yet: held to it for 3 to 6 turns (one draw);
            // else to the label.
            "trysetencore" => {
                let t = r.foe;
                // gLastMoves (7648): MOVE_UNAVAILABLE (a stopped turn, or MIMIC's) is never among the four, so it fails.
                let last = b.mons[t].last_move.clone();
                let slot = last.as_ref().filter(|m| !matches!(m.as_str(), "MOVE_STRUGGLE" | "MOVE_ENCORE" | "MOVE_MIRROR_MOVE")).and_then(|m| b.mons[t].moves.iter().position(|x| x == m));
                match slot {
                    Some(i) if b.encored_move[t].is_none() && b.mons[t].pp[i] != 0 => {
                        b.encored_move[t] = Some(b.mons[t].moves[i].clone());
                        b.encore_pos[t] = i;
                        b.encore_timer[t] = (b.rng.next() & 3) as u8 + 3;
                    }
                    _ => jump(&mut r, arg(0))?,
                }
            }
            // Cmd_settorment (battle_script_commands.c 8744-8755): to the label when already tormented.
            "settorment" => {
                if b.mons[r.foe].status2 & STATUS2_TORMENT != 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    b.mons[r.foe].status2 |= STATUS2_TORMENT;
                }
            }
            // Cmd_setdestinybond (7904-7908).
            "setdestinybond" => b.mons[actor].status2 |= STATUS2_DESTINY_BOND,
            // Cmd_selectfirstvalidtarget (battle_script_commands.c 8532-8542): the first battler from 0 that is not the user and not
            // absent (a single battle: the foe).
            "selectfirstvalidtarget" => r.foe = first_valid_target(b, actor),
            // Cmd_jumpifnexttargetvalid (6307-6330): only a double battle has a next target (in a single battle it goes on):
            // the next battler after this one that is not the user and not absent; past the last, it goes on, else it jumps.
            "jumpifnexttargetvalid" if b.double => {
                let mut next = r.foe + 1;
                while next < b.mons.len() && (next == actor || b.absent[next]) {
                    next += 1;
                }
                // (FireRed leaves gBattlerTarget past the last battler; here the last target stays the one the rest of the run reads.)
                if next < b.mons.len() {
                    r.foe = next;
                    jump(&mut r, arg(0))?;
                }
            }
            "jumpifnexttargetvalid" => {}
            // Cmd_magnitudedamagecalculation: Random() % 100 picks MAGNITUDE 4 to 10 (5, 10, 20, 30, 20, 10, 5 in
            // 100) and its power (10 to 150), the number in gBattleTextBuff1; the target as selectfirstvalidtarget.
            "magnitudedamagecalculation" => {
                // MA-0 name (MB-8): the simulator's onModifyMove random(100), FireRed's own table.
                let roll = b.rng.told("onModifyMove:100-undefined", |v| v.as_u64().unwrap_or(50) as u16) % 100;
                let (power, magnitude) = match roll {
                    0..=4 => (10, 4),
                    5..=14 => (30, 5),
                    15..=34 => (50, 6),
                    35..=64 => (70, 7),
                    65..=84 => (90, 8),
                    85..=94 => (110, 9),
                    _ => (150, 10),
                };
                r.dynamic_power = power;
                r.buff1 = magnitude.to_string();
                r.foe = battle::opposite(actor);
            }
            // Cmd_jumpifconfusedandstatmaxed: jump when the target is confused and the stat is at +6 (SWAGGER's
            // ATTACK, FLATTER's SP. ATK): both would fail, so the move does.
            "jumpifconfusedandstatmaxed" => {
                let stat = stat_id(arg(0)).filter(|s| *s > 0).ok_or_else(|| format!("{}: jumpifconfusedandstatmaxed {}", r.move_id, arg(0)))?;
                let t = &b.mons[r.foe];
                if t.status2 & 7 != 0 && t.stages[usize::from(stat) - 1] == 12 {
                    jump(&mut r, arg(1))?;
                }
            }
            // Cmd_damagetohalftargethp: half the target's HP, at least 1 (SUPER FANG).
            "damagetohalftargethp" => r.damage = i64::from(b.mons[r.foe].hp / 2).max(1),
            // Cmd_cureifburnedparalysedorpoisoned: REFRESH clears a poison, burn or paralysis (not sleep or a
            // freeze); with none of them it jumps.
            "cureifburnedparalysedorpoisoned" => {
                let m = &mut b.mons[actor];
                if m.status & ((1 << 3) | (1 << 4) | (1 << 6) | (1 << 7)) != 0 {
                    m.status = 0;
                } else {
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_copyfoestats: PSYCH UP takes every stat stage of the target (the jump is never used).
            "copyfoestats" => b.mons[actor].stages = b.mons[r.foe].stages,
            // Cmd_setalwayshitflag: the target can be hit for sure by this user through the end of the next
            // turn (STATUS3_ALWAYS_HITS_TURN(2), a two-bit counter; gDisableStructs.battlerWithSureHit the user).
            "setalwayshitflag" => {
                // MB-8: with the newest games' details a LOCK-ON while still aimed fails (Showdown lockon onTryHit:
                // the user's lockon volatile); FireRed's script has no such branch (battle_scripts_1.s 1282-1292).
                if b.modern_details && b.sure_hit_by[r.foe] == Some(actor) && b.mons[r.foe].status3 & (0b11 << 3) != 0 {
                    jump(&mut r, "BattleScript_ButItFailed")?;
                    continue;
                }
                b.mons[r.foe].status3 = (b.mons[r.foe].status3 & !(0b11 << 3)) | (2 << 3);
                b.sure_hit_by[r.foe] = Some(actor);
            }
            // Cmd_setforesight: STATUS2_FORESIGHT on the target (FORESIGHT, ODOR SLEUTH).
            "setforesight" => {
                // MB-8: with the newest games' details FORESIGHT on a target already identified fails (Showdown: the
                // foresight volatile is not added twice); FireRed's script has no such branch (battle_scripts_1.s
                // 1551-1561).
                if b.modern_details && b.mons[r.foe].status2 & STATUS2_FORESIGHT != 0 {
                    jump(&mut r, "BattleScript_ButItFailed")?;
                    continue;
                }
                b.mons[r.foe].status2 |= STATUS2_FORESIGHT;
            }
            // Cmd_settypebasedhalvers: MUD SPORT and WATER SPORT on the user (STATUS3_MUDSPORT / WATERSPORT, until
            // it leaves the battle), with gSportsUsedStringIds' line; already up, it jumps (fails).
            "settypebasedhalvers" => {
                let (bit, chooser) = if r.mv.effect == "EFFECT_MUD_SPORT" { (STATUS3_MUDSPORT, 0) } else { (STATUS3_WATERSPORT, 1) };
                // MB-8: with the newest games' details a field state for 5 turns, failing while it is up (Showdown
                // mudsport / watersport pseudoWeather, duration 5).
                if b.modern_details {
                    if b.modern_sports[chooser] == 0 {
                        b.modern_sports[chooser] = 5;
                        r.chooser = chooser;
                    } else {
                        jump(&mut r, arg(0))?;
                    }
                    continue;
                }
                if b.mons[actor].status3 & bit == 0 {
                    b.mons[actor].status3 |= bit;
                    r.chooser = chooser;
                } else {
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_setword gBattleMoveDamage, n: a set damage (SONIC BOOM 20, DRAGON RAGE 40).
            "setword" => r.damage = arg(1).parse().map_err(|_| format!("{}: setword {}", r.move_id, arg(1)))?,
            // Cmd_setsafeguard (battle_script_commands.c): five turns of SAFEGUARD on the user's side, or "But it
            // failed!" (MISSED, B_MSG_SIDE_STATUS_FAILED) when it is up already.
            "setsafeguard" => {
                if b.safeguard_turns[battle::side_of(actor)] != 0 {
                    r.out.result |= MISSED;
                    r.chooser = 0; // B_MSG_SIDE_STATUS_FAILED
                } else {
                    b.safeguard_turns[battle::side_of(actor)] = 5;
                    r.chooser = 5; // B_MSG_SET_SAFEGUARD
                }
            }
            // Cmd_hiddenpowercalc: power 30 to 70 from the second bit of each IV, the type from the lowest bits
            // (FIGHTING to DARK, MYSTERY skipped); the type also picks physical or special (today's split aside).
            "hiddenpowercalc" => {
                (r.dynamic_power, r.mv.move_type) = hidden_power(b.mons[actor].ivs);
                // MB-8: the newest games' HIDDEN POWER has a fixed power of 60 (Showdown hiddenpower basePower 60), its type
                // still by the IVs; 60 itself, not the move's table power, so the rule stands without Modern's numbers
                // (FireRed's own is 1; build session's review of 8985baa).
                if b.modern_details {
                    r.dynamic_power = 60;
                }
            }
            // Cmd_maxattackhalvehp: BELLY DRUM, with ATTACK below +6 and more HP than half the most (at least 1):
            // ATTACK to +6 and half the most HP as damage to the user; otherwise it jumps (fails).
            "maxattackhalvehp" => {
                let m = &mut b.mons[actor];
                let half = (m.stats[0] / 2).max(1);
                if m.stages[0] < 12 && m.hp > half {
                    m.stages[0] = 12;
                    r.damage = i64::from(half);
                } else {
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_normalisebuffs: HAZE puts every stat stage of every battler back to 0.
            "normalisebuffs" => {
                for m in b.mons.iter_mut() {
                    m.stages = [6; 7];
                }
            }
            // Cmd_jumpifnotfirstturn: FAKE OUT works only while gDisableStructs.isFirstTurn is not 0 (the user's
            // first turn since it came in).
            "jumpifnotfirstturn" => {
                if b.first_turn[actor] == 0 {
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_trysetroots: INGRAIN roots the user (STATUS3_ROOTED: no switch or escape, battle.rs's checks);
            // rooted already, it jumps (fails).
            "trysetroots" => {
                if b.mons[actor].status3 & STATUS3_ROOTED != 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    b.mons[actor].status3 |= STATUS3_ROOTED;
                }
            }
            // Cmd_counterdamagecalculator and mirrorcoatdamagecalculator: twice the HP the last physical (COUNTER)
            // or special (MIRROR COAT) hit of this turn took, back at the foe that dealt it, if it is on the other
            // side and still standing; else they fail. No FOLLOW ME in a single battle.
            "counterdamagecalculator" | "mirrorcoatdamagecalculator" => {
                let (dmg, by) = if op == "counterdamagecalculator" { (b.physical_dmg[actor], b.physical_by[actor]) } else { (b.special_dmg[actor], b.special_by[actor]) };
                if dmg != 0 && by != actor && b.mons[by].hp != 0 {
                    r.damage = i64::from(dmg) * 2;
                    r.foe = by;
                } else {
                    r.no_pressure = true; // 7588, 7612
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_doubledamagedealtifdamaged: REVENGE at twice the damage when the target hit the user this turn.
            "doubledamagedealtifdamaged" => {
                if (b.physical_dmg[actor] != 0 && b.physical_by[actor] == r.foe) || (b.special_dmg[actor] != 0 && b.special_by[actor] == r.foe) {
                    r.multiplier = 2;
                }
            }
            // Cmd_psywavedamageeffect: a draw Random() % 16 until it is at most 10 (each draw made), then the
            // user's level x (draw x 10 + 50) / 100. PSYWAVE.
            "psywavedamageeffect" => {
                // MA-0 name (MB-8): the simulator's damageCallback random(50, 151), a percent of the level: FireRed's
                // draw (percent - 50) / 10.
                let mut n = b.rng.told("damageCallback:50-151", |v| (v.as_u64().unwrap_or(100) as u16).saturating_sub(50) / 10) % 16;
                while n > 10 {
                    n = b.rng.next() % 16;
                }
                r.damage = i64::from(b.mons[actor].level) * (i64::from(n) * 10 + 50) / 100;
            }
            // Cmd_presentdamagecalculation: Random() & 0xFF: below 102 power 40, below 178 80, below 204 120 (to
            // BattleScript_HitFromCritCalc); else a quarter of the target's most HP back (at least 1): "already at
            // full HP" when it is, else BattleScript_PresentHealTarget with DOESNT_AFFECT_FOE cleared. PRESENT.
            "presentdamagecalculation" => {
                // MA-0 name (MB-8): the simulator's onModifyMove random(10) (0-1 heals, 2-5 power 40, 6-8 80, 9 120):
                // a FireRed draw of the same outcome.
                let roll = b.rng.told("onModifyMove:10-undefined", |v| match v.as_u64().unwrap_or(5) { 0 | 1 => 204, 2..=5 => 0, 6..=8 => 102, _ => 178 }) & 0xFF;
                if roll < 204 {
                    r.dynamic_power = if roll < 102 { 40 } else if roll < 178 { 80 } else { 120 };
                    jump(&mut r, "BattleScript_HitFromCritCalc")?;
                } else {
                    let t = &b.mons[r.foe];
                    r.damage = -(i64::from(t.stats[0] / 4).max(1));
                    if t.hp == t.stats[0] {
                        jump(&mut r, "BattleScript_AlreadyAtFullHp")?;
                    } else {
                        r.out.result &= !DOESNT_AFFECT_FOE;
                        jump(&mut r, "BattleScript_PresentHealTarget")?;
                    }
                }
            }
            // Cmd_weightdamagecalculation: LOW KICK's power from the target kind's Pokédex weight (sWeightToDamageTable,
            // battle_script_commands.c 756: under 10 kg 20, 25 kg 40, 50 kg 60, 100 kg 80, 200 kg 100, else 120).
            "weightdamagecalculation" => {
                // MG-6: a Mega Evolution's own weight.
                let weight = crate::mega::weight_hg(&b.mons[r.foe]).or_else(|| species_of(data, &b.mons[r.foe]).and_then(|s| s.get("weight")?.as_u64())).ok_or_else(|| format!("{}: no weight for {}", r.move_id, b.mons[r.foe].species))?;
                r.dynamic_power = low_kick_power(weight);
            }
            // Cmd_rapidspinfree (8435-8470): RAPID SPIN frees its user from a wrap (its line with the wrapping move),
            // else from LEECH SEED (its line); SPIKES are not built (nothing can set them).
            "rapidspinfree" => {
                if b.mons[actor].status2 & (0b111 << 13) != 0 {
                    r.scr = r.foe;
                    b.mons[actor].status2 &= !(0b111 << 13);
                    r.buff1 = b.wrapped_move[actor].as_ref().and_then(|m| data.move_names.get(m)).cloned().unwrap_or_default();
                    // BattleScriptPushCursor (8449, 8456): the command runs again after the line, so a user both
                    // wrapped and seeded is freed of both.
                    r.stack.push(r.pc - 1);
                    jump(&mut r, "BattleScript_WrapFree")?;
                } else if b.mons[actor].status3 & (1 << 2) != 0 {
                    b.mons[actor].status3 &= !0b111;
                    r.stack.push(r.pc - 1);
                    jump(&mut r, "BattleScript_LeechSeedFree")?;
                } else if b.spikes[battle::side_of(actor)] != 0 {
                    // E-1b: the user's side's SPIKES blown away (BattleScript_SpikesFree).
                    b.spikes[battle::side_of(actor)] = 0;
                    r.stack.push(r.pc - 1);
                    jump(&mut r, "BattleScript_SpikesFree")?;
                } else if b.side_conditions[battle::side_of(actor)].iter().any(|c| c == "stealthrock") {
                    // D-374 (CF-5): RAPID SPIN clears the user's side of the hazard STEALTH ROCK, with its line.
                    b.side_conditions[battle::side_of(actor)].retain(|c| c != "stealthrock");
                    say(b, data, "STRINGID_MODERN_STEALTH_ROCK_FREE", &r)?;
                }
            }
            // jumpifbattletype BATTLE_TYPE_TRAINER (jumpifword CMP_COMMON_BITS, gBattleTypeFlags): a trainer battle.
            "jumpifbattletype" => {
                if arg(0) != "BATTLE_TYPE_TRAINER" {
                    return Err(format!("{}: jumpifbattletype {} is not built yet", r.move_id, arg(0)));
                }
                if !b.is_wild {
                    jump(&mut r, arg(1))?;
                }
            }
            // getifcantrunfrombattle (VARIOUS_IS_RUNNING_IMPOSSIBLE): gBattleCommunication[0] =
            // IsRunningFromBattleImpossible() for the user (battle_main.c 3002-3059).
            "getifcantrunfrombattle" => r.comm0 = running_impossible(b, &mut r, actor),
            // Cmd_disablelastusedattack (battle_script_commands.c 7617-7640): the target's last move, while it has
            // PP and nothing is disabled yet, is shut off for 2 to 5 turns (one draw); else to the label.
            "disablelastusedattack" => {
                let t = r.foe;
                let last = b.mons[t].last_move.clone();
                // STRUGGLE is never one of the four moves (its slot here lasts one turn): never found, so it fails.
                let slot = last.as_ref().filter(|m| m.as_str() != battle::STRUGGLE).and_then(|m| b.mons[t].moves.iter().position(|x| x == m));
                match slot {
                    Some(i) if b.disabled_move[t].is_none() && b.mons[t].pp[i] != 0 => {
                        let m = b.mons[t].moves[i].clone();
                        r.buff1 = data.move_names.get(&m).cloned().unwrap_or_else(|| m.trim_start_matches("MOVE_").replace('_', " "));
                        b.disabled_move[t] = Some(m);
                        // MA-0 name (MB-8): the simulator's generation 3 disable durationCallback random(2, 6).
                        // MB-8: the newest games' DISABLE lasts 4 turns, no draw (Showdown disable duration 4).
                        b.disable_timer[t] = if b.modern_details {
                            4
                        } else {
                            let n = b.rng.told("durationCallback:2-6", |v| (v.as_u64().unwrap_or(2) as u16).saturating_sub(2));
                            (n & 3) as u8 + 2
                        };
                    }
                    _ => jump(&mut r, arg(0))?,
                }
            }
            // Cmd_setfocusenergy (battle_script_commands.c 7383-7396): pumped, or FAILED with "But it failed!".
            "setfocusenergy" => {
                if b.mons[actor].status2 & (1 << 20) != 0 {
                    r.out.result |= FAILED;
                    r.chooser = 1; // B_MSG_FOCUS_ENERGY_FAILED
                } else {
                    b.mons[actor].status2 |= 1 << 20;
                    r.chooser = 0; // B_MSG_GETTING_PUMPED
                }
            }
            // Cmd_trysetrest (battle_script_commands.c 6480-6502): at full HP to the label; else asleep for 3 turns
            // (B_MSG_REST_STATUSED when it had another status) and all its HP back (the heal script that follows).
            "trysetrest" => {
                r.foe = actor;
                r.damage = -i64::from(b.mons[actor].stats[0]);
                if b.mons[actor].hp == b.mons[actor].stats[0] {
                    jump(&mut r, arg(0))?;
                } else {
                    r.chooser = usize::from(b.mons[actor].status & !7 & 0xff != 0);
                    b.mons[actor].status = 3;
                }
            }
            // Cmd_tryinfatuating (7275-7318): OBLIVIOUS says so; the same gender, a genderless one or one in love
            // already go to the label; else the target falls in love with the user.
            "tryinfatuating" => {
                let t = r.foe;
                if b.mons[t].ability == 12 {
                    record_ability(b, t, 12);
                    jump(&mut r, "BattleScript_ObliviousPreventsAttraction")?;
                } else {
                    let (ga, gt) = (gender(data, &b.mons[actor]), gender(data, &b.mons[t]));
                    if ga == gt || b.mons[t].status2 & 0xf_0000 != 0 || ga == 255 || gt == 255 {
                        jump(&mut r, arg(0))?;
                    } else {
                        b.mons[t].status2 |= 1 << (16 + actor);
                    }
                }
            }
            // Cmd_tryspiteppreduce (7943-7993): the target's last move, with more than 1 PP, loses 2 to 5 (one
            // draw; not below 0), "Reduced X's MOVE by N!"; at 0 its locked move ends; else to the label.
            "tryspiteppreduce" => {
                let t = r.foe;
                // As DISABLE: STRUGGLE is never found among the four moves.
                let slot = b.mons[t].last_move.as_ref().filter(|m| m.as_str() != battle::STRUGGLE).and_then(|m| b.mons[t].moves.iter().position(|x| x == m));
                match slot {
                    Some(i) if b.mons[t].pp[i] > 1 => {
                        let cut = (b.rng.next() & 3) as u8 + 2;
                        let cut = cut.min(b.mons[t].pp[i]);
                        let m = b.mons[t].moves[i].clone();
                        r.buff1 = data.move_names.get(&m).cloned().unwrap_or_else(|| m.trim_start_matches("MOVE_").replace('_', " "));
                        r.buff2 = cut.to_string();
                        b.mons[t].pp[i] -= cut;
                        if b.mons[t].pp[i] == 0 {
                            cancel_multi(b, t);
                        }
                    }
                    _ => jump(&mut r, arg(0))?,
                }
            }
            // Cmd_setcharge (battle_script_commands.c 8709-8715): CHARGED_UP for two of the user's turns' ends.
            "setcharge" => {
                b.mons[actor].status3 |= STATUS3_CHARGED_UP;
                b.charge_timer[actor] = 2;
            }
            // Cmd_setminimize (battle_script_commands.c 8656-8662): MINIMIZED when the move obeyed (STOMP doubles).
            "setminimize" => {
                if r.obeys {
                    b.mons[actor].status3 |= 1 << 8;
                }
            }
            // Cmd_setreflect, setlightscreen (battle_script_commands.c): five turns on the user's side, or MISSED
            // with B_MSG_SIDE_STATUS_FAILED; set, B_MSG_SET_REFLECT_SINGLE (1) or LIGHTSCREEN_SINGLE (3).
            "setreflect" | "setlightscreen" => {
                let reflect = op == "setreflect";
                let turns = if reflect { &mut b.reflect_turns[battle::side_of(actor)] } else { &mut b.light_screen_turns[battle::side_of(actor)] };
                if *turns != 0 {
                    r.out.result |= MISSED;
                    r.chooser = 0;
                } else {
                    *turns = 5;
                    r.chooser = if reflect { 1 } else { 3 };
                }
            }
            // Cmd_setmist: five turns of MIST on the user's side, or FAILED with B_MSG_MIST_FAILED.
            "setmist" => {
                if b.mist_turns[battle::side_of(actor)] != 0 {
                    r.out.result |= FAILED;
                    r.chooser = 1;
                } else {
                    b.mist_turns[battle::side_of(actor)] = 5;
                    r.chooser = 0;
                }
            }
            // Cmd_setbide: locked into BIDE for two more turns, the damage taken counted from now.
            "setbide" => {
                b.mons[actor].status2 |= (1 << 12) | (2 << 8);
                b.locked_move[actor] = Some(r.move_id.clone());
                b.taken_damage[actor] = 0;
            }
            // Cmd_manipulatedamage: DMG_CHANGE_SIGN, DMG_RECOIL_FROM_MISS (half, at least 1, at most half the
            // target's most HP), DMG_DOUBLED.
            "manipulatedamage" => match arg(0) {
                "0" | "DMG_CHANGE_SIGN" => r.damage = -r.damage,
                "1" | "DMG_RECOIL_FROM_MISS" => r.damage = (r.damage / 2).max(1).min(i64::from(b.mons[r.foe].stats[0] / 2)),
                "2" | "DMG_DOUBLED" => r.damage *= 2,
                other => return Err(format!("{}: manipulatedamage {other}", r.move_id)),
            },
            "confuseifrepeatingattackends" => {
                if b.mons[r.actor].status2 & (0b11 << 10) == 0 {
                    r.effect = 53 | AFFECTS_USER;
                }
            }
            "jumpifmove" => {
                if r.move_id == arg(0) {
                    jump(&mut r, arg(1))?;
                }
            }
            "critmessage" => {
                if r.out.critical && r.out.result & (MISSED | DOESNT_AFFECT_FOE) == 0 {
                    say(b, data, "STRINGID_CRITICALHIT", &r)?;
                }
            }
            // Cmd_resultmessage (battle_script_commands.c 1930): a miss gets gMissStringIds[MISS_TYPE] (a LEVITATE
            // miss its own line); otherwise the one result flag, or with several: "doesn't affect", ENDURE's line
            // (for a super effective hit too), "But it failed!". SE and NVE together say nothing.
            "resultmessage" => {
                if std::mem::take(&mut r.sturdy_line) {
                    say(b, data, "STRINGID_PKMNENDUREDHIT", &r)?;
                }
                let res = r.out.result;
                let mut again = false;
                let id = if res & MISSED != 0 && (res & DOESNT_AFFECT_FOE == 0 || r.miss_type > 2) {
                    data.string_tables.get("gMissStringIds").and_then(|t| t.get(r.miss_type)).cloned().ok_or_else(|| format!("no miss line {}", r.miss_type))?
                } else {
                    let id = match res & !MISSED {
                        SUPER_EFFECTIVE => "STRINGID_SUPEREFFECTIVE",
                        NOT_VERY_EFFECTIVE => "STRINGID_NOTVERYEFFECTIVE",
                        FOE_ENDURED => "STRINGID_PKMNENDUREDHIT",
                        FOE_HUNG_ON => FOCUS_BAND,
                        FAILED => "STRINGID_BUTITFAILED",
                        DOESNT_AFFECT_FOE => "STRINGID_ITDOESNTAFFECT",
                        ONE_HIT_KO => "STRINGID_ONEHITKO",
                        x if x & DOESNT_AFFECT_FOE != 0 => "STRINGID_ITDOESNTAFFECT",
                        x if x & ONE_HIT_KO != 0 => {
                            // BattleScript_OneHitKOMsg: the same line; the OHKO and effectiveness flags cleared.
                            r.out.result &= !(ONE_HIT_KO | SUPER_EFFECTIVE | NOT_VERY_EFFECTIVE);
                            "STRINGID_ONEHITKO"
                        }
                        x if x & FOE_ENDURED != 0 => {
                            // BattleScript_EnduredMsg (battle_scripts_1.s 3628): the line, the flag cleared, then back
                            // into resultmessage for the flags left ("It's super effective!" after it).
                            r.out.result &= !(FOE_ENDURED | FOE_HUNG_ON); // both, as 1986-1990
                            again = true;
                            "STRINGID_PKMNENDUREDHIT"
                        }
                        // After ENDURE (1986-2000): FOCUS BAND's script, then back into resultmessage.
                        x if x & FOE_HUNG_ON != 0 => FOCUS_BAND,
                        x if x & FAILED != 0 => "STRINGID_BUTITFAILED",
                        _ => "",
                    };
                    id.to_string()
                };
                // MOVE_RESULT_FOE_HUNG_ON (1965-1971, 1992-2000): gLastUsedItem the target's, both flags cleared, the
                // cursor pushed and BattleScript_FocusBandActivates run; its return comes back into resultmessage.
                if id == FOCUS_BAND {
                    r.last_item = b.mons[r.foe].held_item_name.clone();
                    r.out.result &= !(FOE_ENDURED | FOE_HUNG_ON);
                    r.stack.push(r.pc - 1);
                    jump(&mut r, "BattleScript_FocusBandActivates")?;
                    continue;
                }
                say(b, data, &id, &r)?;
                if again {
                    r.pc -= 1;
                }
            }
            // M3: the added effects.
            "setmoveeffect" => {
                r.effect = effect_byte(arg(0)).ok_or_else(|| format!("{}: the move effect {} is not built yet", r.move_id, arg(0)))?;
                r.flinches |= r.effect & !(AFFECTS_USER | CERTAIN) == 8;
            }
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
                } else if b.rng.told("secondary", told_percent) % 100 <= chance && r.effect != 0 && r.out.result & NO_EFFECT == 0 {
                    r.effect &= !CERTAIN;
                    set_move_effect(b, &mut r, false, chance >= 100)?
                } else {
                    Then::Next
                };
                r.effect = 0;
                then(&mut r, t)?;
            }
            // Cmd_statusanimation (5494-5507), Cmd_status2animation and Cmd_updatestatusicon (7320-7345): what the status
            // shows, and the icon changes now (BS_PLAYER2 is every battler).
            "statusanimation" => {
                let side = who(&r, arg(0));
                let status = b.mons[side].status;
                b.show(ShowEvent::StatusAnimation { side: side as u8, status });
            }
            "chosenstatus2animation" => {
                let side = who(&r, arg(0));
                b.show(ShowEvent::Status2Animation { side: side as u8, status2: status2_bits(arg(1)).unwrap_or(0) });
            }
            "updatestatusicon" => {
                let sides: Vec<usize> = if arg(0) == "BS_PLAYER2" || arg(0) == "BS_ATTACKER_WITH_PARTNER" { vec![0, 1] } else { vec![who(&r, arg(0))] };
                let icons = sides.into_iter().map(|side| (side as u8, b.mons[side].status, b.mons[side].status2)).collect();
                b.show(ShowEvent::UpdateStatusIcon { icons });
            }
            // D-374 CELEBRATE: its own line in place of SPLASH's "But nothing happened!".
            "printstring" => {
                let own = data.moves.get(&r.move_id).and_then(|m| m.line.clone()).filter(|_| matches!(arg(0), "STRINGID_BUTNOTHINGHAPPENED" | "STRINGID_SPIKESSCATTERED"));
                say(b, data, own.as_deref().unwrap_or(arg(0)), &r)?;
            }
            "printfromtable" => {
                let id = data.string_tables.get(arg(0)).and_then(|t| t.get(r.chooser)).ok_or_else(|| format!("no line {} in {}", r.chooser, arg(0)))?.clone();
                say(b, data, &id, &r)?;
            }
            // The faint itself (its line and what follows) is the battle's, after the move (resolve_faint).
            "tryfaintmon" => {
                if arg(0) != "BS_ATTACKER" && b.mons[r.foe].hp == 0 {
                    r.out.fainted = true;
                    // Cmd_tryfaintmon (2887-2893): an armed DESTINY BOND, the user still standing, takes all its HP
                    // (BattleScript_DestinyBondTakesLife, "X took Y with it!"), then the move goes on.
                    let bond = hit_marker_bit("HITMARKER_DESTINYBOND").unwrap_or(0);
                    if r.hit_marker & bond != 0 && b.mons[actor].hp != 0 {
                        r.hit_marker &= !bond;
                        r.damage = i64::from(b.mons[actor].hp);
                        r.stack.push(r.pc);
                        jump(&mut r, "BattleScript_DestinyBondTakesLife")?;
                    }
                    // Cmd_tryfaintmon (2894-2909): the fainted one's GRUDGE (no end-of-turn faint, the other side, the
                    // user still standing, not STRUGGLE) takes every PP of the move its foe chose, its name in
                    // gBattleTextBuff1 (BattleScript_GrudgeTakesPp, before a DESTINY BOND's script it pushes).
                    let grudge_marker = hit_marker_bit("HITMARKER_GRUDGE").unwrap_or(0);
                    if b.mons[r.foe].status3 & STATUS3_GRUDGE != 0
                        && r.hit_marker & grudge_marker == 0
                        && r.foe != actor
                        && b.mons[actor].hp != 0
                        && r.move_id != "MOVE_STRUGGLE"
                    {
                        if let Some(pp) = b.mons[actor].pp.get_mut(slot) {
                            *pp = 0;
                        }
                        let chosen = b.mons[actor].moves.get(slot).cloned().unwrap_or_default();
                        r.buff1 = data.move_names.get(&chosen).cloned().unwrap_or_else(|| chosen.trim_start_matches("MOVE_").replace('_', " "));
                        r.stack.push(r.pc);
                        jump(&mut r, "BattleScript_GrudgeTakesPp")?;
                    }
                }
            }
            // Cmd_settypetorandomresistance (7699-7752): no move landed on the user (or one without effect), or a
            // two-turn move whose user is still between its turns, and it jumps (fails); else the user takes a type
            // that resists the type that hit it (both its types), its name in gBattleTextBuff1, or it fails.
            // E-1b MEMENTO. Cmd_trymemento (8681-8699): a target not protected whose ATTACK and SP. ATK are both at the
            // bottom: it jumps (fails); else the user's HP is the damage (the bar drops at once).
            "trymemento" => {
                let t = &b.mons[r.foe];
                if t.stages[0] == 0 && t.stages[3] == 0 && r.miss_type != 1 {
                    jump(&mut r, arg(0))?;
                } else {
                    r.damage = i64::from(b.mons[actor].hp);
                }
            }
            // Cmd_setatkhptozero (6294-6305): the user's HP 0. Modern (MB-1, the pinned source): a protected target
            // stops MEMENTO whole and the user stays; FireRed's script makes it faint all the same.
            "setatkhptozero" => {
                if !(b.modern_details && r.miss_type == 1 && r.mv.effect == "EFFECT_MEMENTO") {
                    b.mons[actor].hp = 0;
                }
            }
            // Cmd_jumpiftype2 (3826-3834): either of the battler's types (CURSE's GHOST test).
            "jumpiftype2" => {
                let side = who(&r, arg(0));
                if b.mons[side].types.contains(&battle::type_value(arg(1))?) {
                    jump(&mut r, arg(2))?;
                }
            }
            // VARIOUS_GET_MOVE_TARGET (6084-6086): GetMoveTarget(CURSE: MOVE_TARGET_SELECTED). One against one it is
            // the one foe; its Random() draw runs only when the target was the user, which a single battle never makes.
            "getmovetarget" => {
                if !b.double {
                    r.foe = battle::opposite(actor);
                }
            }
            // Cmd_cursetarget (8093-8108): a target already cursed fails; else cursed, and half the user's most HP (at
            // least 1) is the damage the user takes.
            "cursetarget" => {
                if b.mons[r.foe].status2 & (1 << 28) != 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    b.mons[r.foe].status2 |= 1 << 28;
                    r.damage = i64::from((b.mons[actor].stats[0] / 2).max(1));
                }
            }
            // E-1b TRIPLE KICK: sethword (setbyte twice), setmultihit (3486-3490: gMultiHitCounter), copyhword
            // gDynamicBasePower (copyarray of two bytes).
            "sethword" => r.triple_kick = arg(1).parse().unwrap_or(0),
            "setmultihit" => r.hits_left = arg(0).parse().unwrap_or(0),
            "copyhword" => r.dynamic_power = r.triple_kick,
            // E-1b CONVERSION. Cmd_tryconversiontypechange (7003-7062): the user's moves (a TYPE_MYSTERY move, CURSE, is
            // GHOST for a GHOST, else NORMAL); none of a type the user is not, it fails; else Random() & 3 until a slot
            // holding one, and the user takes that type. MA-0 name: the pinned simulator's generation 3 "onHit:sample",
            // a position among the types of the user's moves it is not, each once, in the moves' order.
            // Modern (MB-1, the pinned source's conversion): the type of the user's first move; it fails if the user is
            // already of that type.
            "tryconversiontypechange" => {
                let (user_types, moves) = (b.mons[actor].types, b.mons[actor].moves.clone());
                let mut types = Vec::new();
                for m in &moves {
                    let t = move_of(data, m)?.move_type;
                    types.push(if t == 9 { if user_types.contains(&7) { 7 } else { 0 } } else { t });
                }
                let new = if b.modern_details {
                    types.first().copied().filter(|t| !user_types.contains(t))
                } else if types.iter().all(|t| user_types.contains(t)) {
                    None
                } else {
                    let mut others: Vec<u8> = Vec::new();
                    for t in &types {
                        if !user_types.contains(t) && !others.contains(t) {
                            others.push(*t);
                        }
                    }
                    loop {
                        let slot = usize::from(
                            b.rng.told("onHit:sample", |v| {
                                let ty = others.get(v.as_u64().unwrap_or(0) as usize).copied();
                                types.iter().position(|t| Some(*t) == ty).unwrap_or(0) as u16
                            }) & 3,
                        );
                        if slot < types.len() && !user_types.contains(&types[slot]) {
                            break Some(types[slot]);
                        }
                    }
                };
                match new {
                    Some(ty) => {
                        b.mons[actor].types = [ty, ty];
                        r.buff1 = TYPE_SHORT_NAMES.get(usize::from(ty)).copied().unwrap_or("???").into();
                    }
                    None => jump(&mut r, arg(0))?,
                }
            }
            // E-1b FOCUS PUNCH. Cmd_jumpifnodamage (8757-8763): no physical or special damage taken this turn
            // (gProtectStructs), it goes on to its hit; else it lost its focus.
            "jumpifnodamage" => {
                if b.physical_dmg[actor] == 0 && b.special_dmg[actor] == 0 {
                    jump(&mut r, arg(0))?;
                }
            }
            // E-1b BRICK BREAK. Cmd_removelightscreenreflect (9441-9461): the foe's side loses REFLECT and LIGHT SCREEN
            // (animation turn 1), else animation turn 0.
            // Modern (MB-1, the pinned source's brickbreak onTryHit: only when the target is not immune to it): a target
            // the move's type has no effect on keeps its screens.
            "removelightscreenreflect" => {
                // The side is the user's opposing side (9443); the modern immunity is the target's (the move's target in a double battle).
                let side = battle::opposite(actor);
                let immune = b.modern_details
                    && type_table(data)?.iter().any(|&(atk, def, mul)| atk == r.mv.move_type && b.mons[target_of(b, &r, actor)].types.contains(&def) && mul == 0);
                if !immune && (b.reflect_turns[battle::side_of(side)] != 0 || b.light_screen_turns[battle::side_of(side)] != 0) {
                    (b.reflect_turns[battle::side_of(side)], b.light_screen_turns[battle::side_of(side)]) = (0, 0);
                    r.anim_turn = 1;
                } else {
                    r.anim_turn = 0;
                }
            }
            // E-1b HEAL BELL and AROMATHERAPY. Cmd_healpartystatus (7995-8091), one against one: HEAL BELL cures the user
            // unless it is SOUNDPROOF (then B_MSG_BELL_SOUNDPROOF_ATTACKER) and every party Pokemon that is not
            // SOUNDPROOF (the one in battle by its battle ability, the rest by kind); AROMATHERAPY cures the user and the
            // whole party. A cure takes the status and a NIGHTMARE. The party slots cured are kept for the field to
            // write back to the team (Battle::party_healed); the party in order takes them at once.
            "healpartystatus" => {
                let active = b.party_active[actor];
                let mut to_heal: u8 = 0;
                if r.move_id == "MOVE_HEAL_BELL" {
                    r.chooser = 0; // B_MSG_BELL
                    // AB-1, today's SOUNDPROOF (data/abilities.ts 4437-4451: `target !== source`; moves.ts healbell cures
                    // `ally !== source` without the test): the user is cured whatever its ability.
                    let own = b.modern_abilities;
                    if b.mons[actor].ability != 43 || own {
                        b.mons[actor].status = 0;
                        b.mons[actor].status2 &= !(1 << 27);
                    } else {
                        r.chooser |= 1; // B_MSG_BELL_SOUNDPROOF_ATTACKER
                    }
                    for (i, m) in b.party_order[battle::side_of(actor)].iter().enumerate() {
                        let ability = if i == active { b.mons[actor].ability } else { m.ability };
                        if ability != 43 || (own && i == active) {
                            to_heal |= 1 << i;
                        }
                    }
                } else {
                    r.chooser = 4; // B_MSG_SOOTHING_AROMA
                    to_heal = (1 << 6) - 1;
                    b.mons[actor].status = 0;
                    b.mons[actor].status2 &= !(1 << 27);
                }
                for (i, m) in b.party_order[battle::side_of(actor)].iter_mut().enumerate() {
                    if to_heal & (1 << i) != 0 {
                        m.status = 0;
                    }
                }
                b.party_healed[battle::side_of(actor)] |= to_heal;
            }
            // E-1b SPIKES. Cmd_trysetspikes (8110-8125): three layers on the foe's side, then it fails.
            "trysetspikes" => {
                let side = battle::opposite(actor);
                // D-374, family 2 (CF-1, CF-2): a row's side condition in place of SPIKES' layer; it fails while up.
                if let Some(name) = data.moves.get(&r.move_id).and_then(|m| m.side_condition.clone()) {
                    if b.side_conditions[battle::side_of(side)].contains(&name) {
                        r.no_pressure = true; // the command's failure, as SPIKES' (8116)
                        jump(&mut r, arg(0))?;
                    } else {
                        b.side_conditions[battle::side_of(side)].push(name);
                    }
                } else if b.spikes[battle::side_of(side)] == 3 {
                    r.no_pressure = true; // 8116
                    jump(&mut r, arg(0))?;
                } else {
                    b.spikes[battle::side_of(side)] += 1;
                }
            }
            // E-1b SUBSTITUTE. Cmd_setsubstitute (7442-7467): at a quarter of the most HP or less it fails; else that
            // quarter (at least 1) is its HP and the user's damage, a trap ends, and the user's own hit is not stopped
            // by it.
            "setsubstitute" => {
                let quarter = (b.mons[actor].stats[0] / 4).max(1);
                if b.mons[actor].hp <= quarter {
                    r.damage = 0;
                    r.chooser = 1; // B_MSG_SUBSTITUTE_FAILED
                } else {
                    r.damage = i64::from(quarter);
                    b.mons[actor].status2 |= 1 << 24;
                    b.mons[actor].status2 &= !(0b111 << 13);
                    b.substitute_hp[actor] = quarter;
                    r.chooser = 0; // B_MSG_SET_SUBSTITUTE
                    r.hit_marker |= hit_marker_bit("HITMARKER_IGNORE_SUBSTITUTE").unwrap_or(0);
                }
            }
            // E-1b PERISH SONG. Cmd_trysetperishsong (8133-8159): each battler not already counted and not SOUNDPROOF is
            // counted from 3; none, it fails. First PressurePPLoseOnUsingPerishSong (8153; battle_util.c 137-165): one
            // more PP off the user's PERISH SONG for each other battler with PRESSURE.
            "trysetperishsong" => {
                // PressurePPLoseOnUsingPerishSong: one PP for every other battler with PRESSURE, whichever side it is on.
                for _ in b.battlers().filter(|&i| i != actor && b.mons[i].ability == 46).collect::<Vec<_>>() {
                    if let Some(j) = b.mons[actor].moves.iter().position(|m| m == "MOVE_PERISH_SONG") {
                        if let Some(pp) = b.mons[actor].pp.get_mut(j) {
                            *pp = pp.saturating_sub(1);
                        }
                    }
                }
                let mut not_affected = 0;
                for i in b.battlers() {
                    // AB-1, today's SOUNDPROOF lets the user's own PERISH SONG count it (`target !== source`, moves.ts perishsong).
                    if b.mons[i].status3 & (1 << 5) != 0 || (b.mons[i].ability == 43 && !(b.modern_abilities && i == actor)) {
                        not_affected += 1;
                    } else {
                        b.mons[i].status3 |= 1 << 5;
                        b.perish_timer[i] = 3;
                    }
                }
                if not_affected == b.mons.len() {
                    jump(&mut r, arg(0))?;
                }
            }
            // E-1b EXPLOSION and SELF-DESTRUCT. Cmd_tryexplosion (6255-6292): a DAMP battler stops it
            // (BattleScript_DampStopsExplosion); else the user's HP is its own damage and the target is the foe.
            "tryexplosion" => {
                if let Some(damp) = b.battlers().find(|&i| b.mons[i].ability == 6) {
                    // Cmd_tryexplosion leaves gBattlerTarget on the DAMP battler, whom its line names (B_DEF_...).
                    (r.scr, r.foe) = (damp, damp);
                    jump(&mut r, "BattleScript_DampStopsExplosion")?;
                } else {
                    r.damage = i64::from(b.mons[actor].hp);
                    // The first target, from battler 0 (battle_script_commands.c 6276-6283): in a single battle, the foe.
                    r.foe = first_valid_target(b, actor);
                }
            }
            // E-1b METRONOME. Cmd_metronome (7519-7549): (Random() & 0x1FF) + 1 until a move number below MOVES_COUNT
            // that sMovesForbiddenToCopy does not hold; that move runs (run_called_move). MA-0 name: "metronome:move",
            // the move drawn by name (the simulator samples its own list, "onHit:sample", which a case fixes to the same
            // move). Modern draws the same way, over FireRed's moves.
            "metronome" => {
                let numbers = move_numbers(data);
                let mut called = None;
                if b.modern_details {
                    // MODERN BATTLES (D-374's ruling): any move the engine claims but the forbidden ones, in name order,
                    // drawn by Random() % their number ("metronome:move" names it).
                    let mut pool: Vec<&String> = data.moves.keys().filter(|m| m.as_str() != "MOVE_NONE" && !FORBIDDEN_TO_COPY.contains(&m.as_str()) && may_take(b, data, m)).collect();
                    pool.sort();
                    let drawn = b.rng.told("metronome:move", |v| v.as_str().and_then(|m| pool.iter().position(|x| x.as_str() == m)).unwrap_or(0) as u16);
                    called = pool.get(usize::from(drawn) % pool.len().max(1)).map(|m| (*m).clone());
                }
                for _ in 0..if called.is_some() { 0 } else { 100_000 } {
                    let drawn = b.rng.told("metronome:move", |v| {
                        v.as_str().and_then(|m| numbers.iter().position(|x| x == m)).map_or(0, |n| n.saturating_sub(1) as u16)
                    });
                    let n = usize::from(drawn & 0x1FF) + 1;
                    match numbers.get(n).filter(|m| !m.is_empty()) {
                        Some(m) if !FORBIDDEN_TO_COPY.contains(&m.as_str()) => {
                            called = Some(m.clone());
                            break;
                        }
                        _ => {}
                    }
                }
                let called = called.ok_or_else(|| format!("{}: METRONOME drew no move", r.move_id))?;
                run_called_move(b, data, &mut r, actor, &called)?;
            }
            // E-1b SLEEP TALK. Cmd_trychoosesleeptalkmove (7866-7902): a slot is not chosen when its move is none, SLEEP
            // TALK, ASSIST, MIRROR MOVE, METRONOME (IsInvalidForSleepTalkOrAssist), FOCUS PUNCH, UPROAR or a two-turn
            // move (IsTwoTurnsMove), or CheckMoveLimitations (but PP) rules it out; none left goes on to fail; else
            // Random() & 3 until a slot left, which becomes gCalledMove against GetMoveTarget's battler. MA-0 name: the
            // simulator's "onHit:sample", a position among the slots left in slot order.
            "trychoosesleeptalkmove" => {
                let moves = b.mons[actor].moves.clone();
                let two_turn = |m: &str| {
                    data.moves.get(m).is_some_and(|mv| {
                        matches!(mv.effect.as_str(), "EFFECT_SKULL_BASH" | "EFFECT_RAZOR_WIND" | "EFFECT_SKY_ATTACK" | "EFFECT_SOLAR_BEAM" | "EFFECT_SEMI_INVULNERABLE" | "EFFECT_BIDE")
                    })
                };
                let mut unusable = 0u8;
                for i in 0..4 {
                    let m = moves.get(i).map(String::as_str).unwrap_or("MOVE_NONE");
                    let invalid = m.is_empty()
                        || matches!(m, "MOVE_NONE" | "MOVE_SLEEP_TALK" | "MOVE_ASSIST" | "MOVE_MIRROR_MOVE" | "MOVE_METRONOME" | "MOVE_FOCUS_PUNCH" | "MOVE_UPROAR");
                    if invalid || two_turn(m) || !may_take(b, data, m) || (i < moves.len() && b.is_limited(actor, i)) {
                        unusable |= 1 << i;
                    }
                }
                if unusable != 0xF {
                    let left: Vec<u16> = (0..4).filter(|i| unusable & (1 << i) == 0).collect();
                    let mut slot = None;
                    for _ in 0..10_000 {
                        let s = usize::from(b.rng.told("onHit:sample", |v| left.get(v.as_u64().unwrap_or(0) as usize).copied().unwrap_or(0)) & 3);
                        if unusable & (1 << s) == 0 {
                            slot = Some(s);
                            break;
                        }
                    }
                    let slot = slot.ok_or_else(|| format!("{}: no slot drawn", r.move_id))?;
                    r.called = moves[slot].clone();
                    r.hit_marker &= !hit_marker_bit("HITMARKER_ATTACKSTRING_PRINTED").unwrap_or(0);
                    r.foe = called_move_target(b, data, actor, &r.called.clone())?;
                    jump(&mut r, arg(0))?;
                }
            }
            // E-1b MIRROR MOVE. Cmd_trymirrormove (6350-6397): the move that last hit the user (gBattleStruct->lastTakenMove,
            // set at MOVEEND_MIRROR_MOVE) runs (run_called_move); none, it goes on to fail. One battler a side, the
            // lastTakenMoveFrom draw is the same move. Modern (MB-1, the pinned source's mirrormove): the target's last
            // move, when MIRROR MOVE can copy it.
            "trymirrormove" => {
                let mirror = |m: &String| data.moves.get(m).is_some_and(|mv| mv.flags.iter().any(|f| f == "FLAG_MIRROR_MOVE_AFFECTED"));
                let copied = if b.modern_details { b.mons[target_of(b, &r, actor)].last_move.clone().filter(|m| mirror(m)) } else { b.last_taken[actor].clone() };
                if let Some(m) = copied.filter(|m| m != "MOVE_NONE" && m != MOVE_UNAVAILABLE && may_take(b, data, m)) {
                    run_called_move(b, data, &mut r, actor, &m)?;
                } else {
                    r.no_pressure = true; // 6394
                }
            }
            "settypetorandomresistance" => {
                let landed = b.last_landed[actor].clone();
                let two_turn = |m: &str| {
                    data.moves.get(m).is_some_and(|mv| {
                        matches!(mv.effect.as_str(), "EFFECT_SKULL_BASH" | "EFFECT_RAZOR_WIND" | "EFFECT_SKY_ATTACK" | "EFFECT_SOLAR_BEAM" | "EFFECT_SEMI_INVULNERABLE" | "EFFECT_BIDE")
                    })
                };
                let fails = match landed.as_deref() {
                    None | Some("MOVE_UNAVAILABLE") => true,
                    Some(m) => two_turn(m) && b.last_hit_by[actor].is_some_and(|h| b.mons[h].status2 & (1 << 12) != 0),
                };
                let (fails, hit_type) = if b.modern_details {
                    // MB-8: the newest games read the target's last move used, landed or not (Showdown conversion2:
                    // target.lastMoveUsed, STRUGGLE as NORMAL); the type is drawn as FireRed draws it. CONVERSION 2 aims at
                    // its user in FireRed (gBattlerTarget is the user), so the foe is the other battler.
                    match b.mons[target_of(b, &r, actor)].last_move.as_deref() {
                        None | Some("MOVE_UNAVAILABLE") | Some("MOVE_NONE") => (true, 0),
                        Some(battle::STRUGGLE) => (false, 0),
                        Some(m) => (false, move_of(data, m)?.move_type),
                    }
                } else {
                    (fails, b.last_hit_type[actor])
                };
                let found = if fails { None } else { random_resistance(b, &type_table(data)?, hit_type, b.mons[actor].types) };
                match found {
                    Some(ty) => {
                        b.mons[actor].types = [ty, ty];
                        r.buff1 = TYPE_SHORT_NAMES.get(usize::from(ty)).copied().unwrap_or("???").into();
                    }
                    None => jump(&mut r, arg(0))?,
                }
            }
            // Cmd_mimicattackcopy (7478-7516): the target's last move (gLastMoves), unless MIMIC cannot copy it
            // (sMovesForbiddenToCopy up to MIMIC_FORBIDDEN_END: METRONOME, STRUGGLE, SKETCH, MIMIC), the user is
            // TRANSFORMed, there is none, or the user knows it already: then it jumps (fails). Else it takes MIMIC's
            // slot with at most 5 PP (the move's own if fewer), its name in gBattleTextBuff1, the slot marked mimicked.
            "mimicattackcopy" => {
                const FORBIDDEN: [&str; 5] = ["MOVE_METRONOME", "MOVE_STRUGGLE", "MOVE_SKETCH", "MOVE_MIMIC", MOVE_UNAVAILABLE];
                r.chosen_unavailable = true;
                let last = b.mons[r.foe].last_move.clone().filter(|m| !FORBIDDEN.contains(&m.as_str()) && may_take(b, data, m));
                let copied = last.filter(|m| b.mons[actor].status2 & (1 << 21) == 0 && !b.mons[actor].moves.contains(m));
                match copied {
                    Some(m) if slot < b.mons[actor].moves.len() => {
                        let pp = data.moves.get(&m).map_or(5, |mv| mv.pp.min(5)) as u8;
                        b.mons[actor].moves[slot] = m.clone();
                        b.mons[actor].pp[slot] = pp;
                        b.mons[actor].mimicked |= 1 << slot;
                        r.buff1 = data.move_names.get(&m).cloned().unwrap_or_else(|| m.trim_start_matches("MOVE_").replace('_', " "));
                    }
                    _ => jump(&mut r, arg(0))?,
                }
            }
            // Cmd_trysetsnatch (9160-9172): moving last it jumps (fails), else its steal is up for the rest of the turn.
            "trysetsnatch" => {
                r.no_pressure = true; // 9162
                if !not_last_action(b, &r) {
                    jump(&mut r, arg(0))?;
                } else {
                    b.steal_move[actor] = true;
                }
            }
            // Cmd_snatchsetbattlers (9500-9511): the snatcher (gBattleScripting.battler) becomes the target (and the
            // user too, for a move at its own user), and the old user gBattleScripting.battler, for the line.
            "snatchsetbattlers" => {
                let effect = r.actor;
                if r.actor == r.foe {
                    r.actor = r.scr;
                    r.foe = r.scr;
                } else {
                    r.foe = r.scr;
                }
                r.scr = effect;
                if r.actor != actor {
                    return interpret(b, data, r, slot);
                }
            }
            // Cmd_swapattackerwithtarget: the user and the target change places; the rest of the run goes on so.
            "swapattackerwithtarget" => {
                std::mem::swap(&mut r.actor, &mut r.foe);
                return interpret(b, data, r, slot);
            }
            // Cmd_trysetmagiccoat (9144-9157): the user is its own target; moving last it jumps (fails), else its
            // bounce is up for the rest of the turn.
            "trysetmagiccoat" => {
                r.no_pressure = true; // 9147
                r.foe = actor;
                if !not_last_action(b, &r) {
                    jump(&mut r, arg(0))?;
                } else {
                    b.bounce_move[actor] = true;
                }
            }
            // VARIOUS_SET_MAGIC_COAT_TARGET (6073-6080): the bounced move's target becomes its user and the old user
            // its target (one battler a side: no FOLLOW ME). The rest of the run goes on with the two changed.
            "setmagiccoattarget" => {
                std::mem::swap(&mut r.actor, &mut r.foe);
                return interpret(b, data, r, slot);
            }
            // Cmd_tryimprison (9019-9057): one up already, it jumps (fails); else PRESSURE on the other side takes one
            // more PP of IMPRISON (PressurePPLoseOnUsingImprison, battle_util.c 105-134), and IMPRISON is set when
            // the user shares a move with the other side, or it fails (generation 3).
            "tryimprison" => {
                let others: Vec<usize> = b.battlers().filter(|&i| battle::side_of(i) != battle::side_of(actor)).collect();
                if b.mons[actor].status3 & battle::STATUS3_IMPRISONED_OTHERS != 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    // PressurePPLoseOnUsingImprison: one PP for every battler of the other side with PRESSURE.
                    let holders = others.iter().filter(|&&i| b.mons[i].ability == 46).count();
                    for _ in 0..holders {
                        if let Some(j) = b.mons[actor].moves.iter().position(|m| m == "MOVE_IMPRISON") {
                            b.mons[actor].pp[j] = b.mons[actor].pp[j].saturating_sub(1);
                        }
                    }
                    let shares = others.iter().any(|&o| b.mons[actor].moves.iter().any(|m| m != "MOVE_NONE" && b.mons[o].moves.contains(m)));
                    if shares {
                        b.mons[actor].status3 |= battle::STATUS3_IMPRISONED_OTHERS;
                    } else {
                        jump(&mut r, arg(0))?;
                    }
                }
            }
            // added-moves-swaps-splits (Modern's added moves with a part of their own, Move::own): done on the target after the accuracy check; a
            // move that cannot work, or whose target stands behind a SUBSTITUTE it does not bypass, jumps to the failure.
            "modernown" => {
                let row = data.moves.get(&r.move_id).ok_or_else(|| format!("{} is not a move of the data", r.move_id))?;
                let own = row.own.clone().ok_or_else(|| format!("{}: EFFECT_MODERN_OWN with no part of its own", r.move_id))?;
                let (user, target) = (r.actor, r.foe);
                let blocked = target != user && b.mons[target].status2 & (1 << 24) != 0 && !row.bypass_substitute;
                let works = !blocked
                    && match own.as_str() {
                        // Showdown's powerswap/guardswap: the two battlers' boosts of those stats, swapped (FireRed's stages: ATTACK 0, DEFENSE 1, SPEED 2,
                        // SP. ATK 3, SP. DEF 4).
                        "power_swap" | "guard_swap" => {
                            let pair = if own == "power_swap" { [0, 3] } else { [1, 4] };
                            for i in pair {
                                let (a, t) = (b.mons[user].stages[i], b.mons[target].stages[i]);
                                (b.mons[user].stages[i], b.mons[target].stages[i]) = (t, a);
                            }
                            true
                        }
                        // powersplit/guardsplit: both get the mean of the two (stats: ATTACK 1, DEFENSE 2, SP. ATK 4, SP. DEF 5).
                        "power_split" | "guard_split" => {
                            let pair = if own == "power_split" { [1, 4] } else { [2, 5] };
                            for i in pair {
                                let mean = (b.mons[user].stats[i] + b.mons[target].stats[i]) / 2;
                                (b.mons[user].stats[i], b.mons[target].stats[i]) = (mean, mean);
                            }
                            true
                        }
                        // worryseed: not on a TRUANT or INSOMNIA holder; the ability becomes INSOMNIA and a sleeper wakes.
                        "worry_seed" => {
                            let ability = b.mons[target].ability;
                            if ability == 54 || ability == 15 {
                                false
                            } else {
                                b.mons[target].ability = 15;
                                if b.mons[target].status & 7 != 0 {
                                    b.mons[target].status &= !7;
                                }
                                true
                            }
                        }
                        // simplebeam: not on a SIMPLE or TRUANT holder; the ability becomes SIMPLE (Showdown's number 86).
                        "simple_beam" => {
                            let ability = b.mons[target].ability;
                            if ability == 86 || ability == 54 {
                                false
                            } else {
                                b.mons[target].ability = 86;
                                true
                            }
                        }
                        // entrainment: the target takes the user's ability, unless it has it already, is a TRUANT holder, or the user's is one that
                        // cannot be passed on (WONDER GUARD 25, TRACE 36, FORECAST 59: Showdown's noentrain flag).
                        "entrainment" => {
                            let (mine, theirs) = (b.mons[user].ability, b.mons[target].ability);
                            if mine == theirs || theirs == 54 || matches!(mine, 25 | 36 | 59) {
                                false
                            } else {
                                b.mons[target].ability = mine;
                                true
                            }
                        }
                        // soak: the target becomes pure WATER, unless it is that already.
                        "soak" => {
                            if b.mons[target].types == [11, 11] {
                                false
                            } else {
                                b.mons[target].types = [11, 11];
                                true
                            }
                        }
                        // reflecttype: the user takes the target's types, "???" left out.
                        "reflect_type" => {
                            let kept: Vec<u8> = b.mons[target].types.iter().copied().filter(|&t| t != 9).collect();
                            match kept.as_slice() {
                                [] => false,
                                [one] => {
                                    b.mons[user].types = [*one, *one];
                                    true
                                }
                                [a, c, ..] => {
                                    b.mons[user].types = [*a, *c];
                                    true
                                }
                            }
                        }
                        // moves.ts electricterrain, grassyterrain, mistyterrain: the field's terrain for five turns; it fails where that terrain is up already.
                        "electric_terrain" | "grassy_terrain" | "misty_terrain" => {
                            let which = match own.as_str() {
                                "electric_terrain" => 1,
                                "grassy_terrain" => 2,
                                _ => 3,
                            };
                            if b.terrain == which {
                                false
                            } else {
                                (b.terrain, b.terrain_turns) = (which, 5);
                                true
                            }
                        }
                        other => return Err(format!("{}: the part {other} is not built", r.move_id)),
                    };
                if !works {
                    jump(&mut r, arg(0))?;
                }
            }
            // Cmd_trysetgrudge (9061-9072): GRUDGE on its user, or it jumps (fails) when one is up already.
            "trysetgrudge" => {
                if b.mons[actor].status3 & STATUS3_GRUDGE != 0 {
                    jump(&mut r, arg(0))?;
                } else {
                    b.mons[actor].status3 |= STATUS3_GRUDGE;
                }
            }
            other => return Err(format!("{}: the command {other} is not built yet", r.move_id)),
        }
    }
    Ok(r)
}

/// Every command the engine has built (a command built only in part also needs `args_built`).
const BUILT: &[&str] = &[
    "goto", "call", "return", "end", "end2", "end3", "modernown", "moveendall", "jumpifnotmove", "jumpifnostatus3", "orword", "orbyte", "setbyte",
    "attackcanceler", "accuracycheck", "attackstring", "ppreduce", "critcalc", "damagecalc", "typecalc", "adjustnormaldamage",
    "attackanimation", "waitanimation", "effectivenesssound", "hitanimation", "waitstate", "healthbarupdate", "waitmessage", "pause",
    "playanimation", "datahpupdate", "critmessage", "resultmessage", "seteffectwithchance", "tryfaintmon",
    // M3: the added effects.
    "setmoveeffect", "statusanimation", "chosenstatus2animation", "updatestatusicon", "printstring", "printfromtable",
    // M3: stat changes.
    "setstatchanger", "statbuffchange", "setgraphicalstatchangevalues", "jumpifbyte", "jumpifstatus2",
    // M3: multi-hit moves and the move's end.
    "setmultihitcounter", "initmultihitstring", "jumpifhasnohp", "jumpifhalfword", "jumpifstatus", "movevaluescleanup", "copybyte",
    "jumpifmovehadnoeffect", "addbyte", "copyarray", "decrementmultihit", "moveendto", "moveendcase", "moveendfrom", "moveendfromto",
    "bicbyte", "bicword",
    // M3: status moves.
    "seteffectprimary", "seteffectsecondary", "jumpifability", "jumpiftype", "jumpifsideaffecting", "jumpifcantmakeasleep",
    // M3: recoil and healing.
    "tryhealhalfhealth", "jumpifmove", "incrementgamestat",
    // M3: two-turn and recharge moves.
    "clearstatusfromeffect", "jumpifword", "jumpifabilitypresent",
    "checkteamslost",
    // M3: AtkCanceller's scripts.
    "cancelmultiturnmoves", "adjustnormaldamage2", "status2animation",
    // M3: BIDE.
    "setbide", "adjustsetdamage",
    // M3: ROLLOUT, ICE BALL, FURY CUTTER, DEFENSE CURL.
    "typecalc2", "rolloutdamagecalculation", "furycuttercalc", "setdefensecurlbit",
    // D-275: held items.
    "removeitem",
    // M3: UPROAR.
    "nop",
    // M3: moves that change two stats (BULK UP, CALM MIND, COSMIC POWER, DRAGON DANCE, TICKLE).
    "jumpifstat", "playstatchangeanimation",
    // M3: weather.
    "setrain", "setsunny", "setsandstorm", "sethail", "trycastformdatachange", "weatherdamage", "copyarraywithindex",
    "playanimation_var", "jumpifbytenotequal", "recoverbasedonsunlight", "setweatherballtype",
    // M3: draining moves.
    "negativedamage",
    // M3: PROTECT, DETECT, ENDURE.
    "setprotectlike",
    // M3: FLY, DIG, DIVE, BOUNCE.
    "setsemiinvulnerablebit", "clearsemiinvulnerablebit",
    // M3 (D-225, the released moves): LOW KICK, RAPID SPIN, TELEPORT.
    "weightdamagecalculation", "rapidspinfree", "jumpifbattletype", "getifcantrunfrombattle",
    // M3: REFLECT, LIGHT SCREEN, MIST.
    "setreflect", "setlightscreen", "setmist",
    // M3: PSYWAVE, PRESENT (with ATK_DEF_DOWN, SUPERPOWER, in BUILT_EFFECTS).
    "psywavedamageeffect", "presentdamagecalculation",
    // M3: COUNTER, MIRROR COAT, REVENGE.
    "counterdamagecalculator", "mirrorcoatdamagecalculator", "doubledamagedealtifdamaged",
    // M3: INGRAIN.
    "trysetroots",
    // M3: HIDDEN POWER, BELLY DRUM, HAZE, FAKE OUT.
    "hiddenpowercalc", "maxattackhalvehp", "normalisebuffs", "jumpifnotfirstturn",
    // M3: SONIC BOOM, DRAGON RAGE, SAFEGUARD.
    "setword", "setsafeguard",
    // M3: MUD SPORT, WATER SPORT.
    "settypebasedhalvers",
    // M3: FORESIGHT, ODOR SLEUTH.
    "setforesight",
    // M3: LOCK-ON, MIND READER.
    "setalwayshitflag",
    // M3: MINIMIZE, CHARGE, DISABLE, REST, ATTRACT, SPITE.
    "setminimize", "setcharge", "disablelastusedattack", "trysetrest", "tryinfatuating", "tryspiteppreduce",
    // M3: FOCUS ENERGY.
    "setfocusenergy",
    // M3: SUPER FANG, REFRESH, PSYCH UP (with ALL_STATS_UP and SP_ATK_TWO_DOWN in BUILT_EFFECTS).
    "damagetohalftargethp", "cureifburnedparalysedorpoisoned", "copyfoestats",
    // M3: SWAGGER, FLATTER.
    "jumpifconfusedandstatmaxed",
    // M3: moves that hit every foe (EARTHQUAKE, MAGNITUDE), single battles.
    "selectfirstvalidtarget", "jumpifnexttargetvalid", "magnitudedamagecalculation",
    // M3: one-hit KO moves, and the NO_ACC_CALC accuracy paths.
    "tryKO", "trysetdestinybondtohappen",
    // M3: DESTINY BOND, TAUNT, TORMENT, ENCORE.
    "setdestinybond", "trysetgrudge", "tryimprison", "trysetmagiccoat", "setmagiccoattarget", "trysetsnatch", "snatchsetbattlers", "swapattackerwithtarget", "settypetorandomresistance", "mimicattackcopy", "settaunt", "settorment", "trysetencore",
    // M3: damage by level, friendship and HP.
    "dmgtolevel", "friendshiptodamagecalculation", "remaininghptopower", "scaledamagebyhealthratio",
    // E-1b (D-361): MEMENTO, CURSE, TRIPLE KICK, CONVERSION, FOCUS PUNCH, BRICK BREAK, HEAL BELL, AROMATHERAPY,
    // TEETER DANCE (RAGE is setmoveeffect and moveend's).
    "trymemento", "setatkhptozero", "jumpiftype2", "getmovetarget", "cursetarget", "sethword", "setmultihit", "copyhword",
    "tryconversiontypechange", "jumpifnodamage", "removelightscreenreflect", "healpartystatus", "jumpifbyteequal",
    // E-1b, the second part: SPIKES, SUBSTITUTE, PERISH SONG, EXPLOSION, SELF-DESTRUCT.
    "trysetspikes", "setsubstitute", "trysetperishsong", "tryexplosion",
    // E-1b, the third part: METRONOME, SLEEP TALK, MIRROR MOVE.
    "metronome", "trychoosesleeptalkmove", "trymirrormove",
    // Engine tail (D-308 4): ENDEAVOR, PAIN SPLIT.
    "setdamagetohealthdifference", "painsplitdmgcalc",
    // Engine tail: YAWN (with its end of the turn).
    "setyawn", "makevisible",
    // Engine tail: RECYCLE, WISH.
    "tryrecycleitem", "trywish",
    // Engine tail: STOCKPILE, SPIT UP.
    "stockpile", "stockpiletobasedamage", "stockpiletohpheal",
    // Engine tail: ROAR and WHIRLWIND (the forced switch, the planning ruling of 2026-11-30).
    "trydobeatup", "trysetfutureattack", "assistattackselect", "jumptocalledmove", "setforcedtarget", "trysethelpinghand",
    "tryswapitems", "copymovepermanently", "transformdataexecution", "jumpifcantswitch", "openpartyscreen",
    "switchhandleorder", "hpthresholds",
    "forcerandomswitch", "switchoutabilities", "returntoball", "getswitchedmondata", "switchindataupdate", "switchinanim", "switchineffects", "jumpifstatus3", "finishaction",
    // Engine tail: CAMOUFLAGE (the battle's rule ground).
    "settypetoterrain",
    // Engine tail: SECRET POWER (the same ground).
    "getsecretpowereffect",
    // Engine tail: NATURE POWER (calls the ground's move).
    "callterrainattack",
    // Engine tail: ROLE PLAY, SKILL SWAP.
    "trycopyability", "tryswapabilities",
    // M3: LEECH SEED and the trap's turns.
    "setseeded", "copyword", "manipulatedamage",
    // M3: THRASH, PETAL DANCE, OUTRAGE.
    "confuseifrepeatingattackends",
];

/// E-1b. CheckFocusPunch_ClearVarsBeforeTurnStarts (battle_main.c 3669-3700), once both have chosen: each one that
/// chose FOCUS PUNCH, not asleep and not loafing (TRUANT), says it is tightening its focus (BattleScript_FocusPunchSetUp);
/// then TryClearRageStatuses (battle_util.c 1222-1230): one raging that did not choose RAGE stops raging.
pub fn turn_starts(b: &mut Battle) -> Result<(), String> {
    let data = active().ok_or("The battle data (battle_all.json) could not be loaded.")?;
    // gProtectStructs' notFirstStrike, cleared with the turn's values.
    b.not_first_strike = [false; 4];
    for side in b.battlers() {
        let loafing = b.mons[side].ability == 54 && b.truant[side];
        if b.chosen_move[side].as_deref() == Some("MOVE_FOCUS_PUNCH") && b.mons[side].status & 7 == 0 && !loafing && b.mons[side].hp != 0 {
            run_script(b, data, "BattleScript_FocusPunchSetUp", side, 0)?;
        }
    }
    for side in b.battlers() {
        if b.mons[side].status2 & (1 << 23) != 0 && b.chosen_move[side].as_deref() != Some("MOVE_RAGE") {
            b.mons[side].status2 &= !(1 << 23);
        }
    }
    Ok(())
}

/// Whether a move's whole script uses only the commands built so far (for M2's coverage count).
pub fn runs_today(data: &BattleData, move_id: &str) -> bool {
    missing(data, move_id, BUILT).is_empty()
}

/// What keeps a move off the engine: each command (with its first argument) its script can reach that is not built
/// yet; empty when the move runs. "no script" for a move without one.
pub fn missing(data: &BattleData, move_id: &str, built: &[&str]) -> Vec<String> {
    let Some(label) = data.script_of(move_id) else { return vec!["no script".into()] };
    missing_from(data, label, built)
}

/// The same for any script by its label (an item's or an ability's, D-275): what it can reach that is not built.
pub fn missing_from(data: &BattleData, label: &str, built: &[&str]) -> Vec<String> {
    let Some(start) = data.labels.get(label) else { return vec!["no script".into()] };
    let mut out = Vec::new();
    // Follow the script and every label it can reach.
    let mut seen = std::collections::HashSet::new();
    let mut todo = vec![*start];
    while let Some(mut pc) = todo.pop() {
        while seen.insert(pc) {
            let Some((op, args)) = data.instructions.get(pc) else { break };
            if !built.contains(&op.as_str()) || !args_built(op, args) {
                let what = match args.first() {
                    Some(a) if built.contains(&op.as_str()) => format!("{op} {a}"),
                    _ => op.clone(),
                };
                if !out.contains(&what) {
                    out.push(what);
                }
            }
            for a in args {
                if let Some(t) = data.labels.get(a) {
                    todo.push(*t);
                }
            }
            if matches!(op.as_str(), "goto" | "return" | "end" | "end2" | "end3") {
                break;
            }
            pc += 1;
        }
    }
    out
}

/// BattleTurnPassed's middle (BL-3039 M3, end of turn): DoFieldEndTurnEffects, then DoBattlerEndTurnEffects for each
/// battler in ENDTURN_ORDER's order, then the turn's random number (gRandomTurnNumber = Random()). Built: the order
/// (GetWhoStrikesFirst with this turn's chosen moves, a draw on a speed tie), SAFEGUARD's end, and poison, bad
/// poison and burn damage, LEECH SEED's drain and a trap's turns. A state whose end-of-turn step is not built yet
/// (none now: E-1b built the curse's). UPROAR's and THRASH's turns run down here too. Not yet: the end-of-turn abilities (SPEED BOOST, SHED SKIN, M3's
/// abilities part) and held items. The faints are the battle's to resolve after (M4 note 10).
/// BattleTurnPassed (battle_main.c 2953-2969) is two parts: end_of_turn_effects (DoFieldEndTurnEffects and
/// DoBattlerEndTurnEffects), then, after a fainted Pokemon's replacement, turn_end_wishes (HandleWishPerishSongOnTurnEnd
/// and the turn's number). A turn with no faint runs both here, one after the other (BL-3144).
pub fn end_of_turn(b: &mut Battle, data: &BattleData) -> Result<(), String> {
    end_of_turn_effects(b, data)?;
    turn_end_wishes(b, data)?;
    b.sync_away();
    Ok(())
}

/// DoFieldEndTurnEffects and DoBattlerEndTurnEffects (battle_util.c 505-1068): run while the battle's outcome is
/// undecided, a turn with a faint among them (BL-3144); a Pokemon that has fainted is passed over, as FireRed passes
/// over an absent battler.
pub fn end_of_turn_effects(b: &mut Battle, data: &BattleData) -> Result<(), String> {
    let order = end_turn_order(b, data);
    b.end_order = order.clone();
    // D-374 ROOST: the FLYING type it set aside comes back as the turn ends.
    for side in b.battlers() {
        if let Some(types) = b.roost_types[side].take() {
            b.mons[side].types = types;
        }
    }
    // DoFieldEndTurnEffects (battle_util.c 505-578): REFLECT, then LIGHT SCREEN, then MIST, side 0 then 1: a turn
    // less, at 0 "<side>'s <move> wore off!" (BattleScript_SideStatusWoreOff, the setter's side). Then SAFEGUARD.
    for (which, name) in [(0, "MOVE_REFLECT"), (1, "MOVE_LIGHT_SCREEN"), (2, "MOVE_MIST")] {
        for side in 0..2 {
            let turns = match which {
                0 => &mut b.reflect_turns[battle::side_of(side)],
                1 => &mut b.light_screen_turns[battle::side_of(side)],
                _ => &mut b.mist_turns[battle::side_of(side)],
            };
            if *turns != 0 {
                *turns -= 1;
                if *turns == 0 {
                    let mut r = script_run(data, "BattleScript_SideStatusWoreOff", side, 0)?;
                    r.buff1 = data.move_names.get(name).cloned().unwrap_or_default();
                    interpret(b, data, r, 0)?;
                }
            }
        }
    }
    // SAFEGUARD, side 0 then 1.
    for side in 0..2 {
        if b.safeguard_turns[battle::side_of(side)] != 0 {
            b.safeguard_turns[battle::side_of(side)] -= 1;
            if b.safeguard_turns[battle::side_of(side)] == 0 {
                run_script(b, data, "BattleScript_SafeguardEnds", side, 0)?;
            }
        }
    }
    // MB-8: the newest games' field sports count down at the turn's end.
    for t in b.modern_sports.iter_mut() {
        *t = t.saturating_sub(1);
    }
    // ENDTURN_WISH (battle_util.c 603-622), in the end of the turn's order: a pending wish counts down, and at 0 comes
    // true for whoever stands in that place with HP left (BattleScript_WishComesTrue).
    for side in order.iter().copied() {
        if b.wish_counter[side] != 0 {
            b.wish_counter[side] -= 1;
            if b.wish_counter[side] == 0 && b.mons[side].hp != 0 {
                let mut r = script_run(data, "BattleScript_WishComesTrue", side, 0)?;
                r.foe = side;
                interpret(b, data, r, 0)?;
            }
        }
    }
    // ENDTURN_RAIN, SANDSTORM, SUN, HAIL (DoFieldEndTurnEffects, battle_util.c 624-711; after SAFEGUARD and WISH): a turn less unless the weather is permanent, then its line; a sandstorm or hail also
    // hits each battler in the end of the turn's order (BattleScript_DamagingWeatherLoop).
    let tick = |b: &mut Battle, permanent: u16| {
        if b.weather & permanent == 0 {
            b.weather_turns = b.weather_turns.saturating_sub(1);
            b.weather_turns == 0
        } else {
            false
        }
    };
    if b.weather & WEATHER_RAIN != 0 {
        let chooser = if tick(b, 1 << 2) {
            b.weather &= !0b011;
            2 // B_MSG_RAIN_STOPPED
        } else if b.weather & (1 << 1) != 0 {
            1 // B_MSG_DOWNPOUR_CONTINUES
        } else {
            0 // B_MSG_RAIN_CONTINUES
        };
        let mut r = script_run(data, "BattleScript_RainContinuesOrEnds", order[0], 0)?;
        r.chooser = chooser;
        interpret(b, data, r, 0)?;
    }
    if b.weather & WEATHER_SANDSTORM != 0 {
        let label = if tick(b, 1 << 4) {
            b.weather &= !(1 << 3);
            "BattleScript_SandStormHailEnds"
        } else {
            "BattleScript_DamagingWeatherContinues"
        };
        let mut r = script_run(data, label, order[0], 0)?;
        r.chooser = 0; // B_MSG_SANDSTORM
        r.turn_order = order.clone();
        interpret(b, data, r, 0)?;
    }
    if b.weather & WEATHER_SUN != 0 {
        let label = if tick(b, 1 << 6) {
            b.weather &= !(1 << 5);
            "BattleScript_SunlightFaded"
        } else {
            "BattleScript_SunlightContinues"
        };
        run_script(b, data, label, order[0], 0)?;
    }
    if b.weather & WEATHER_HAIL != 0 {
        let label = if tick(b, 0) {
            b.weather &= !WEATHER_HAIL;
            "BattleScript_SandStormHailEnds"
        } else {
            "BattleScript_DamagingWeatherContinues"
        };
        let mut r = script_run(data, label, order[0], 0)?;
        r.chooser = 1; // B_MSG_HAIL
        r.turn_order = order.clone();
        interpret(b, data, r, 0)?;
    }
    // DoBattlerEndTurnEffects, each battler through every step before the next; a fainted one is absent.
    for side in order.iter().copied() {
        if b.mons[side].hp == 0 {
            continue;
        }
        let max = i64::from(b.mons[side].stats[0]);
        // GRASSY TERRAIN's onResidual (moves.ts grassyterrain, order 5): a grounded battler heals a sixteenth of its HP (at least 1).
        if b.terrain == 2 && terrain_grounded(b, side) && b.mons[side].hp != b.mons[side].stats[0] {
            run_script(b, data, "BattleScript_ModernTerrainHeal", side, -(max / 16).max(1))?;
        }
        // ENDTURN_INGRAIN (battle_util.c 760-772): rooted, hurt and not fainted, a sixteenth back (at least 1).
        let m = &b.mons[side];
        if m.status3 & STATUS3_ROOTED != 0 && m.hp != m.stats[0] && m.hp != 0 {
            run_script(b, data, "BattleScript_IngrainTurnHeal", side, -(max / 16).max(1))?;
        }
        // ENDTURN_ABILITIES (after INGRAIN): RAIN DISH (a sixteenth back in rain), SHED SKIN (a third, drawn only
        // when there is a status), SPEED BOOST (not on the turn it came in), TRUANT's counter flips (the
        // canceller's TRUANT step reads it).
        if b.mons[side].hp != 0 {
            match { let held = b.mons[side].ability; held } {
                54 => b.truant[side] = !b.truant[side],
                44 if weather_has_effect(b) && b.weather & WEATHER_RAIN != 0 && b.mons[side].hp < b.mons[side].stats[0] => {
                    record_ability(b, side, 44);
                    run_script(b, data, "BattleScript_RainDishActivates", side, -(max / 16).max(1))?;
                }
                // AB-1, AB-5: SHED SKIN's chance is 1 in 3 in FireRed (Random() % 3 == 0) and 33 in 100 today (data/abilities.ts 4186-4198,
                // `randomChance(33, 100)`): a roll of 33 of 100 parts the two forms.
                61 if b.mons[side].status & 0xff != 0
                    && (if b.modern_abilities { chance_roll(b, "onResidual:33/100", 33, 100) } else { b.rng.next() % 3 == 0 }) =>
                {
                    let status = b.mons[side].status;
                    // As the source: the buffer gets gStatusConditionString_*Jpn (battle_main.c 593 to 597); the line
                    // shows its English word, as TryGetStatusString gives it (status_word, D-215).
                    let word = if status & (1 << 5) != 0 {
                        "gStatusConditionString_IceJpn"
                    } else if status & (1 << 4) != 0 {
                        "gStatusConditionString_BurnJpn"
                    } else if status & (1 << 6) != 0 {
                        "gStatusConditionString_ParalysisJpn"
                    } else if status & 7 != 0 {
                        "gStatusConditionString_SleepJpn"
                    } else {
                        "gStatusConditionString_PoisonJpn"
                    };
                    b.mons[side].status = 0;
                    b.mons[side].status2 &= !(1 << 27);
                    record_ability(b, side, 61);
                    run_script_with(b, data, "BattleScript_ShedSkinActivates", side, 0, word.into())?;
                }
                3 if b.mons[side].stages[2] < 12 && b.first_turn[side] != 2 => {
                    b.mons[side].stages[2] += 1;
                    record_ability(b, side, 3);
                    // AbilityBattleEffects (battle_util.c 1858-1863): the stage, then the arrows' argument (14 + STAT_SPEED),
                    // then the script.
                    let mut r = script_run(data, "BattleScript_SpeedBoostActivates", side, 0)?;
                    r.anim_arg1 = stat_arrows_arg(3, 1);
                    interpret(b, data, r, 0)?;
                }
                _ => {}
            }
        }
        // ENDTURN_ITEMS1 (after the abilities): ItemBattleEffects(ITEMEFFECT_NORMAL, battler, FALSE).
        items_normal(b, data, side, false)?;
        // ENDTURN_LEECH_SEED (after INGRAIN, the end-of-turn abilities and the first item step): the seeded one
        // loses an eighth, the one that seeded it gains what it lost (LIQUID OOZE: loses it instead).
        let seed = b.mons[side].status3;
        if seed & (1 << 2) != 0 && b.mons[(seed & 3) as usize].hp != 0 && b.mons[side].hp != 0 {
            // battle_util.c 798: gBattleScripting.animArg1 = gBattlerTarget (the seeder), the animation's other Pokemon.
            let mut r = script_run(data, "BattleScript_LeechSeedTurnDrain", side, (max / 8).max(1))?;
            r.anim_arg1 = (seed & 3) as u8;
            interpret(b, data, r, 0)?;
        }
        if b.mons[side].status & (1 << 3) != 0 && b.mons[side].hp != 0 {
            run_script(b, data, "BattleScript_PoisonTurnDmg", side, (max / 8).max(1))?;
        }
        if b.mons[side].status & (1 << 7) != 0 && b.mons[side].hp != 0 {
            if b.mons[side].status & 0xf00 != 0xf00 {
                b.mons[side].status += 1 << 8;
            }
            let count = i64::from((b.mons[side].status & 0xf00) >> 8);
            run_script(b, data, "BattleScript_PoisonTurnDmg", side, (max / 16).max(1) * count)?;
        }
        if b.mons[side].status & (1 << 4) != 0 && b.mons[side].hp != 0 {
            // MB-6: 1/16 with Modern's status rules (Showdown conditions.ts brn onResidual), FireRed's 1/8 without.
            let share = if b.modern_status { 16 } else { 8 };
            run_script(b, data, "BattleScript_BurnTurnDmg", side, (max / share).max(1))?;
        }
        // ENDTURN_NIGHTMARES (battle_util.c 841-860): asleep, a quarter (at least 1) with its line; awake, the
        // nightmare ends.
        if b.mons[side].status2 & (1 << 27) != 0 && b.mons[side].hp != 0 {
            if b.mons[side].status & 7 != 0 {
                run_script(b, data, "BattleScript_NightmareTurnDmg", side, (max / 4).max(1))?;
            } else {
                b.mons[side].status2 &= !(1 << 27);
            }
        }
        // E-1b ENDTURN_CURSE (battle_util.c 861-870): a quarter of the most HP (at least 1), with its line.
        if b.mons[side].status2 & (1 << 28) != 0 && b.mons[side].hp != 0 {
            run_script(b, data, "BattleScript_CurseTurnDmg", side, (max / 4).max(1))?;
        }
        // ENDTURN_WRAP (after nightmares and curse): one turn less; still trapped, a sixteenth; else freed.
        if b.mons[side].status2 & (0b111 << 13) != 0 && b.mons[side].hp != 0 {
            b.mons[side].status2 -= 1 << 13;
            let by = b.wrapped_move[side].as_ref().map(|m| data.move_names.get(m).cloned().unwrap_or_default()).unwrap_or_default();
            if b.mons[side].status2 & (0b111 << 13) != 0 {
                // MB-8: 1/8 a turn with the newest games' details (Showdown partiallytrapped onResidual), FireRed 1/16.
                let share = if b.modern_details { 8 } else { 16 };
                run_script_with(b, data, "BattleScript_WrapTurnDmg", side, (max / share).max(1), by)?;
            } else {
                run_script_with(b, data, "BattleScript_WrapEnds", side, 0, by)?;
            }
        }
        // ENDTURN_UPROAR: first every sleeper but a SOUNDPROOF one wakes ("woke up in the UPROAR!", the step run
        // again after each); then a turn less: "is making an UPROAR!" while it lasts, "calmed down." at its end
        // or when its user could not move this turn (CancelMultiTurnMoves).
        if b.mons[side].status2 & 0x70 != 0 {
            while let Some(sleeper) = b.battlers().find(|&i| b.mons[i].status & 7 != 0 && b.mons[i].ability != 43) {
                b.mons[sleeper].status &= !7;
                b.mons[sleeper].status2 &= !(1 << 27);
                run_script(b, data, "BattleScript_MonWokeUpInUproar", sleeper, 0)?;
            }
            b.mons[side].status2 -= 1 << 4;
            let chooser = if b.unable[side] {
                cancel_multi(b, side);
                1 // B_MSG_UPROAR_ENDS
            } else if b.mons[side].status2 & 0x70 != 0 {
                b.mons[side].status2 |= 1 << 12;
                0 // B_MSG_UPROAR_CONTINUES
            } else {
                cancel_multi(b, side);
                1
            };
            let mut r = script_run(data, "BattleScript_PrintUproarOverTurns", side, 0)?;
            r.chooser = chooser;
            interpret(b, data, r, 0)?;
        }
        // ENDTURN_THRASH: one turn less; a Pokémon that could not move this turn stops; at the last turn it is
        // confused by fatigue (SetMoveEffect, primary: OWN TEMPO stops it silently).
        if b.mons[side].status2 & (0b11 << 10) != 0 {
            b.mons[side].status2 -= 1 << 10;
            if b.unable[side] {
                cancel_multi(b, side);
            } else if b.mons[side].status2 & (0b11 << 10) == 0 && b.mons[side].status2 & (1 << 12) != 0 {
                b.mons[side].status2 &= !(1 << 12);
                if b.mons[side].status2 & 7 == 0 {
                    let mut r = script_run(data, "BattleScript_ThrashConfuses", side, 0)?;
                    r.effect = 7 | AFFECTS_USER;
                    set_move_effect(b, &mut r, true, false)?;
                    if b.mons[side].status2 & 7 != 0 {
                        interpret(b, data, r, 0)?;
                    }
                }
            }
        }
        // ENDTURN_DISABLE (battle_util.c 975-995): a turn less; a move no longer known lifts it silently; at 0 "is
        // disabled no more!".
        if b.disable_timer[side] != 0 {
            let known = b.disabled_move[side].as_ref().is_some_and(|m| b.mons[side].moves.contains(m));
            if !known {
                b.disabled_move[side] = None;
                b.disable_timer[side] = 0;
            } else {
                b.disable_timer[side] -= 1;
                if b.disable_timer[side] == 0 {
                    b.disabled_move[side] = None;
                    run_script(b, data, "BattleScript_DisabledNoMore", side, 0)?;
                }
            }
        }
        // ENDTURN_ENCORE (battle_util.c 998-1014): a move no longer in its slot lifts it silently; else a turn less,
        // and at 0 or with its PP gone "X's ENCORE ended!".
        if b.encore_timer[side] != 0 {
            let pos = b.encore_pos[side];
            if b.mons[side].moves.get(pos) != b.encored_move[side].as_ref() {
                b.encored_move[side] = None;
                b.encore_timer[side] = 0;
            } else {
                b.encore_timer[side] -= 1;
                if b.encore_timer[side] == 0 || b.mons[side].pp[pos] == 0 {
                    b.encored_move[side] = None;
                    b.encore_timer[side] = 0;
                    run_script(b, data, "BattleScript_EncoredNoMore", side, 0)?;
                }
            }
        }
        // ENDTURN_LOCK_ON (after DISABLE and ENCORE): the sure hit's turns run down.
        if b.mons[side].status3 & (0b11 << 3) != 0 {
            b.mons[side].status3 -= 1 << 3;
        }
        // ENDTURN_CHARGE (battle_util.c 1022-1026): a turn less; at 0 the charge is gone.
        if b.charge_timer[side] != 0 {
            b.charge_timer[side] -= 1;
            if b.charge_timer[side] == 0 {
                b.mons[side].status3 &= !STATUS3_CHARGED_UP;
            }
        }
        // ENDTURN_TAUNT (1027-1031): a turn less, silently.
        b.taunt_timer[side] = b.taunt_timer[side].saturating_sub(1);
        // ENDTURN_YAWN (battle_util.c 1032-1049): a turn less; at none left, a battler with no status, not VITAL SPIRIT or
        // INSOMNIA, and no uproar to keep it up (UproarWakeUpCheck: any battler in an uproar, unless it has SOUNDPROOF)
        // falls asleep for 2 to 5 turns, its locked move cancelled (BattleScript_YawnMakesAsleep).
        if b.mons[side].status3 & STATUS3_YAWN != 0 {
            b.mons[side].status3 -= STATUS3_YAWN_TURN;
            let m = &b.mons[side];
            let uproar = m.ability != 43 && b.mons.iter().any(|x| x.status2 & 0x70 != 0);
            if m.status3 & STATUS3_YAWN == 0 && m.status & 0xff == 0 && !matches!(m.ability, 72 | 15) && !uproar && !terrain_blocks_sleep(b, side) {
                cancel_multi(b, side);
                let turns = (b.rng.told("onStart:2-5", |v| (v.as_u64().unwrap_or(2) as u16).saturating_sub(2)) & 3) + 2;
                b.mons[side].status |= u32::from(turns);
                let mut r = script_run(data, "BattleScript_YawnMakesAsleep", side, 0)?;
                (r.foe, r.eff) = (side, side);
                interpret(b, data, r, 0)?;
            }
        }
        // ENDTURN_ITEMS2 (battle_util.c 784-788): ITEMEFFECT_NORMAL again with moveTurn TRUE, so
        // only what acts on a move's turn too acts here (a status berry for a status taken this turn; not LEFTOVERS).
        items_normal(b, data, side, true)?;
    }
    pickup_today(b, data, &order);
    // The terrain's onFieldResidual (order 27): a turn less; at none left it ends with its line.
    if b.terrain != 0 {
        b.terrain_turns = b.terrain_turns.saturating_sub(1);
        if b.terrain_turns == 0 {
            let mut r = script_run(data, "BattleScript_ModernTerrainEnds", order[0], 0)?;
            r.chooser = usize::from(b.terrain - 1);
            b.terrain = 0;
            interpret(b, data, r, 0)?;
        }
    }
    Ok(())
}

/// AB-1, AB-6 (c): today's PICKUP, the end of the turn's residual (data/abilities.ts 3263-3282, order 28, sub-order 2): a holder with
/// no item takes the item that a battler beside it used up this turn (`usedItemThisTurn` and `lastItem`), at random when
/// several (one draw, `sample`), with its line. FireRed's PICKUP does nothing in a battle (it finds items after it: core
/// State::pickup, on both rule sets). The turn's marks are cleared here.
fn pickup_today(b: &mut Battle, data: &BattleData, order: &[usize]) {
    if b.modern_abilities {
        for &side in order {
            if b.mons[side].ability != 53 || b.mons[side].hp == 0 || b.mons[side].held_item.is_some() {
                continue;
            }
            // Adjacent: a battler of the other side that is there (a single battle's foe; a double's both), not fainted.
            let found: Vec<usize> = order
                .iter()
                .copied()
                .filter(|&t| battle::side_of(t) != battle::side_of(side) && b.mons[t].hp != 0 && b.used_item_turn[t] && b.used_held_item[t].is_some())
                .collect();
            if found.is_empty() {
                continue;
            }
            let t = if found.len() == 1 { found[0] } else { found[usize::from(b.rng.told("onResidual:sample", |v| v.as_u64().unwrap_or(0) as u16)) % found.len()] };
            let Some(item) = b.used_held_item[t].take() else { continue };
            let (name, id) = if b.mons[t].held_item.is_none() {
                (std::mem::take(&mut b.mons[t].held_item_name), std::mem::take(&mut b.mons[t].held_item_id))
            } else {
                (item.trim_start_matches("ITEM_").replace('_', " "), 0)
            };
            let who = {
                let n = b.mons[side].name.to_uppercase();
                if battle::side_of(side) == 0 { n } else if b.is_wild { format!("Wild {n}") } else { format!("Foe {n}") }
            };
            let words = data.abilities.get(53).map_or(String::new(), |a| a.trim_start_matches("ABILITY_").replace('_', " "));
            b.log.push(format!("{who}'s {words}\npicked up {}!", name.to_uppercase())); // battle-line-without-id: today's PICKUP, no line in FireRed
            (b.mons[side].held_item, b.mons[side].held_item_name, b.mons[side].held_item_id) = (Some(item), name, id);
            record_ability(b, side, 53);
        }
    }
    b.used_item_turn = [false; 4];
}

/// HandleWishPerishSongOnTurnEnd's first part and the turn's number (battle_main.c 2968, 2999): after a fainted
/// Pokemon's replacement has come in, so a FUTURE SIGHT due at a fainted one's place hits the one that took it
/// (BL-3144); with no faint, straight after end_of_turn_effects.
pub fn turn_end_wishes(b: &mut Battle, data: &BattleData) -> Result<(), String> {
    // HandleWishPerishSongOnTurnEnd's first part (battle_util.c 1070-1097), after every battler's end of the turn, by
    // battler: a FUTURE SIGHT or DOOM DESIRE coming counts down, and at 0, the target still standing, it hits with the
    // damage worked out at its use (BattleScript_MonTookFutureAttack: its line, the move's accuracy, the random factor).
    for side in b.battlers() {
        if b.future_counter[side] != 0 {
            b.future_counter[side] -= 1;
            if b.future_counter[side] == 0 && b.mons[side].hp != 0 {
                let mv = b.future_move[side].take().unwrap_or_else(|| "MOVE_FUTURE_SIGHT".into());
                let mut r = script_run(data, "BattleScript_MonTookFutureAttack", b.future_attacker[side], b.future_damage[side])?;
                r.foe = side;
                r.chooser = usize::from(mv == "MOVE_DOOM_DESIRE");
                r.buff1 = data.move_names.get(&mv).cloned().unwrap_or_else(|| mv.trim_start_matches("MOVE_").replace('_', " "));
                r.mv = move_of(data, &mv)?;
                r.move_id = mv;
                interpret(b, data, r, 0)?;
            }
        }
    }
    // E-1b PERISH SONG (HandleWishPerishSongOnTurnEnd 1106-1131), by the turn's order: one counted says its count;
    // at 0 it faints (BattleScript_PerishSongTakesLife: its HP is the damage), else the count falls.
    for side in b.end_order.clone() {
        if b.mons[side].hp != 0 && b.mons[side].status3 & (1 << 5) != 0 {
            let count = b.perish_timer[side];
            let (label, damage) = if count == 0 {
                b.mons[side].status3 &= !(1 << 5);
                ("BattleScript_PerishSongTakesLife", i64::from(b.mons[side].hp))
            } else {
                b.perish_timer[side] -= 1;
                ("BattleScript_PerishSongCountGoesDown", 0)
            };
            let mut r = script_run(data, label, side, damage)?;
            r.buff1 = count.to_string();
            interpret(b, data, r, 0)?;
        }
    }
    // gRandomTurnNumber (HandleEndTurn_ContinueBattle, battle_main.c 2999): kept for the next turn's QUICK CLAW.
    b.random_turn = b.rng.told("turnnumber", |v| v.as_u64().unwrap_or(0xFFFF) as u16);
    Ok(())
}

/// Cmd_if_type_effectiveness's number (battle_ai_script_commands.c 1240-1274 with TypeCalc, battle_script_commands.c
/// 1455-1511): 40 (x1), half again for STAB, then gTypeEffectiveness in its order (FORESIGHT's cut); LEVITATE and
/// WONDER GUARD only set TypeCalc's flags, which the command does not read. Then 120 is x2 (80), 240 x4 (160), 30
/// x0.5 (20), 15 x0.25 (10): a STAB move of no special effectiveness (60) matches none of them, as in FireRed.
pub fn ai_effectiveness(data: &BattleData, user: &battle::Mon, foe: &battle::Mon, move_type: u8, power: u16) -> Result<u8, String> {
    let mut damage: i64 = 40;
    if user.types.contains(&move_type) {
        damage = damage * 15 / 10;
    }
    if !(foe.ability == 26 && move_type == 4) {
        let foresight = foe.status2 & STATUS2_FORESIGHT != 0;
        damage = type_walk(&type_table(data)?, damage, 0, move_type, foe.types, foresight, u32::from(power)).0;
    }
    Ok(match damage {
        120 => 80,
        240 => 160,
        30 => 20,
        15 => 10,
        d => d.clamp(0, 255) as u8,
    })
}

/// sDiscouragedPowerfulMoveEffects (battle_ai_script_commands.c 245-260).
const AI_DISCOURAGED: [&str; 12] = [
    "EFFECT_EXPLOSION", "EFFECT_DREAM_EATER", "EFFECT_RAZOR_WIND", "EFFECT_SKY_ATTACK", "EFFECT_RECHARGE", "EFFECT_SKULL_BASH",
    "EFFECT_SOLAR_BEAM", "EFFECT_SPIT_UP", "EFFECT_FOCUS_PUNCH", "EFFECT_SUPERPOWER", "EFFECT_ERUPTION", "EFFECT_OVERHEAT",
];

/// AI_CalcDmg then TypeCalc (battle_script_commands.c 1225-1238, 1455-1511): what the decisions weigh for `id`:
/// CalculateBaseDamage with no dynamic power, no critical hit and no random roll (the sports and the pinch
/// abilities in it), then STAB and the type chart. `weather` is gBattleWeather.
fn ai_damage(data: &BattleData, user: &battle::Mon, foe: &battle::Mon, id: &str, split: bool, weather: u16, foe_side: u32) -> Result<i64, String> {
    ai_damage_as(data, user, foe, id, id, split, weather, foe_side)
}

/// AI_CalcDmg for `base_id` (gCurrentMove: its power, type and class go into CalculateBaseDamage), then TypeCalc for
/// `typed_id` (battle_script_commands.c 1455-1511: its STAB by the user's types, LEVITATE and the type chart; STRUGGLE
/// returns at once). The two are one move but for GetMostSuitableMonToSwitchInto, which weighs each candidate's moves
/// on the damage of the battler leaving with the last move used.
#[allow(clippy::too_many_arguments)]
fn ai_damage_as(data: &BattleData, user: &battle::Mon, foe: &battle::Mon, base_id: &str, typed_id: &str, split: bool, weather: u16, foe_side: u32) -> Result<i64, String> {
    let mv = move_of(data, base_id)?;
    let id = base_id;
    let mut power = mv.power;
    if (mv.move_type == 13 && (user.status3 | foe.status3) & STATUS3_MUDSPORT != 0) || (mv.move_type == 10 && (user.status3 | foe.status3) & STATUS3_WATERSPORT != 0) {
        power /= 2;
    }
    if user.hp <= user.stats[0] / 3 && matches!((user.ability, mv.move_type), (65, 12) | (66, 10) | (67, 11) | (68, 6)) {
        power = (150 * u32::from(power) / 100) as u16;
    }
    // CalculateBaseDamage reads the target side's REFLECT and LIGHT SCREEN (sideStatus, AI_CalcDmg 1227).
    let physical = battle::is_physical(split, &mv);
    let screen = foe_side & if physical { 1 } else { 1 << 1 } != 0;
    let mut damage = i64::from(battle::base_damage_screened(user, foe, power, mv.move_type, false, physical, weather, id == "MOVE_SOLAR_BEAM", screen));
    if user.status3 & STATUS3_CHARGED_UP != 0 && mv.move_type == 13 {
        damage *= 2; // AI_CalcDmg 1234-1235
    }
    if typed_id == "MOVE_STRUGGLE" {
        return Ok(damage);
    }
    let typed = move_of(data, typed_id)?;
    if user.types.contains(&typed.move_type) {
        damage = damage * 15 / 10;
    }
    if !(foe.ability == 26 && typed.move_type == 4) {
        let foresight = foe.status2 & STATUS2_FORESIGHT != 0;
        damage = type_walk(&type_table(data)?, damage, 0, typed.move_type, foe.types, foresight, u32::from(typed.power)).0;
    }
    Ok(damage)
}

/// What Cmd_openpartyscreen returns when the player is to choose in the middle of the move (Battle::ask_mid_move).
pub const AWAITING_PICK: &str = "the player chooses who comes in";

/// TypeCalc's flags (battle_script_commands.c 1455-1511) for `id` from `user` at `foe`: STRUGGLE none; a GROUND move at
/// LEVITATE missed; else the type chart's (FORESIGHT's mark stops the walk at a foreseen foe).
fn type_calc_flags(data: &BattleData, table: &[(u8, u8, u8)], foe: &battle::Mon, id: &str) -> Result<u8, String> {
    if id == "MOVE_STRUGGLE" {
        return Ok(0);
    }
    let mv = move_of(data, id)?;
    if foe.ability == 26 && mv.move_type == 4 {
        return Ok(MISSED | DOESNT_AFFECT_FOE);
    }
    let foresight = foe.status2 & STATUS2_FORESIGHT != 0;
    Ok(type_walk(table, 0, 0, mv.move_type, foe.types, foresight, u32::from(mv.power)).1)
}

/// ModulateByTypeEffectiveness (battle_ai_switch_items.c 404-426): `var` times each chart entry of `atk` against the
/// types `def` (the second only when it differs), FORESIGHT's mark passed over, in u8.
fn modulate_by_type_effectiveness(table: &[(u8, u8, u8)], atk: u8, def: [u8; 2], mut var: u8) -> u8 {
    for &(a, d, mul) in table {
        if a == FORESIGHT || a != atk {
            continue;
        }
        if d == def[0] {
            var = (u32::from(var) * u32::from(mul) / 10) as u8;
        }
        if d == def[1] && def[0] != def[1] {
            var = (u32::from(var) * u32::from(mul) / 10) as u8;
        }
    }
    var
}

/// BL-3150: the Pokemon a trainer sends in, of `candidates` (its Pokemon able to come in, in party order): FireRed's
/// GetMostSuitableMonToSwitchInto (battle_ai_switch_items.c 428-543, a single battle) and OpponentHandleChoosePokemon's
/// fallback (battle_controller_opponent.c 1414-1435), under both rule sets. The leaving battler is `b.mons[side]`
/// (gActiveBattler: fainted or passing), the player's battler the opposing one. First the candidate whose types the
/// opposing battler's two types hit hardest (ModulateByTypeEffectiveness, each type in turn, starting from 10; the first
/// of equals; 0 never chosen), if one of its moves is super effective at the opposing battler (TypeCalc's flag); else
/// that one is passed over and the next tried. With none, the one whose move does the most damage, each move other
/// than one of power 1 weighed as AI_CalcDmg of the LEAVING battler with gCurrentMove (b.current_move) and TypeCalc of
/// that move (FireRed's own reading, kept), the best kept in a u8 as FireRed keeps it; none, the first able one.
/// The index into `candidates`; None when there are none.
pub fn most_suitable_switch_in(b: &Battle, data: &BattleData, side: usize, candidates: &[&battle::Mon]) -> Result<Option<usize>, String> {
    suitable_switch_in(b, data, side, battle::opposite(side), candidates)
}

/// The same choice for a DOUBLE battle's foe place `battler` (GetMostSuitableMonToSwitchInto's BATTLE_TYPE_DOUBLE branch,
/// battle_ai_switch_items.c 438-448, through OpponentHandleChoosePokemon): the player's battler it weighs against is ONE of the
/// two, `Random() & BIT_FLANK` (the left, 0, or the right, 2; the other when that one is absent: "it considers the opponent only
/// player's side"), one draw of the battle's generator. The candidates are the side's `reserve`: standing and not on the field,
/// which is the "not either battler's party index" and "not the other's chosen one" of FireRed's (a place already filled this
/// turn is on the field by then). The party slot to send in; None when nobody is left (the caller never asks then).
pub fn double_foe_replacement(b: &mut Battle, data: &BattleData, battler: usize) -> Result<Option<usize>, String> {
    let side = battle::side_of(battler);
    let slots = b.reserve(side);
    if slots.is_empty() {
        return Ok(None);
    }
    let mut opposing = usize::from(b.rng.next() & 2);
    if b.absent.get(opposing).copied().unwrap_or(false) {
        opposing ^= 2;
    }
    let mons: Vec<&battle::Mon> = slots.iter().map(|&i| &b.party_order[side][i]).collect();
    Ok(suitable_switch_in(b, data, battler, opposing, &mons)?.map(|k| slots[k]))
}

fn suitable_switch_in(b: &Battle, data: &BattleData, side: usize, opposing: usize, candidates: &[&battle::Mon]) -> Result<Option<usize>, String> {
    if candidates.is_empty() {
        return Ok(None);
    }
    let table = type_table(data)?;
    let (leaving, foe) = (&b.mons[side], &b.mons[opposing]);
    let moves = |c: &battle::Mon| c.moves.iter().take(4).filter(|m| m.as_str() != "MOVE_NONE").cloned().collect::<Vec<_>>();
    let mut invalid = vec![false; candidates.len()];
    loop {
        let mut best: (u8, Option<usize>) = (0, None);
        for (i, c) in candidates.iter().enumerate() {
            if invalid[i] {
                continue;
            }
            let mut type_dmg = 10u8;
            for atk in foe.types {
                type_dmg = modulate_by_type_effectiveness(&table, atk, c.types, type_dmg);
            }
            if best.0 < type_dmg {
                best = (type_dmg, Some(i));
            }
        }
        let Some(i) = best.1 else { break };
        let mut super_effective = false;
        for m in moves(candidates[i]) {
            if type_calc_flags(data, &table, foe, &m)? & SUPER_EFFECTIVE != 0 {
                super_effective = true;
                break;
            }
        }
        if super_effective {
            return Ok(Some(i));
        }
        invalid[i] = true;
    }
    // The damage pass: gCurrentMove's AI_CalcDmg, no dynamic power, no critical hit (538-541's resets).
    let current = if b.current_move.is_empty() || move_of(data, &b.current_move).is_err() { "MOVE_NONE" } else { b.current_move.as_str() };
    let weather = if weather_has_effect2(b) { b.weather } else { 0 };
    let foe_side = opposing;
    let side_status = u32::from(b.reflect_turns[battle::side_of(foe_side)] != 0) | u32::from(b.light_screen_turns[battle::side_of(foe_side)] != 0) << 1;
    let (mut best_dmg, mut best_id) = (0u8, None);
    for (i, c) in candidates.iter().enumerate() {
        for m in moves(c) {
            let damage = if move_of(data, &m)?.power != 1 { ai_damage_as(data, leaving, foe, current, &m, b.split, weather, side_status)? } else { 0 };
            if i64::from(best_dmg) < damage {
                best_dmg = damage as u8;
                best_id = Some(i);
            }
        }
    }
    Ok(Some(best_id.unwrap_or(0)))
}

/// Cmd_get_how_powerful_move_is (battle_ai_script_commands.c 966-1028): MOVE_POWER_DISCOURAGED for a move of
/// power 1 or less or of a discouraged effect; else each of the user's moves that is neither has its AI_CalcDmg
/// and TypeCalc times its simulated roll / 100 (at least 1), the rest 0, and the considered move is
/// MOVE_MOST_POWERFUL unless one does more.
#[allow(clippy::too_many_arguments)]
pub fn ai_how_powerful(data: &BattleData, user: &battle::Mon, foe: &battle::Mon, considered: usize, simulated: &[u16; 4], split: bool, weather: u16, foe_side: u32) -> Result<&'static str, String> {
    let counts = |id: &str| data.moves.get(id).is_some_and(|m| m.power > 1 && !AI_DISCOURAGED.contains(&m.effect.as_str()));
    if !user.moves.get(considered).is_some_and(|id| counts(id)) {
        return Ok("MOVE_POWER_DISCOURAGED");
    }
    let mut damage = [0i64; 4];
    for (i, id) in user.moves.iter().enumerate().take(4) {
        if counts(id) {
            damage[i] = (ai_damage(data, user, foe, id, split, weather, foe_side)? * i64::from(simulated[i]) / 100).max(1);
        }
    }
    Ok(if damage.iter().any(|d| *d > damage[considered]) { "MOVE_NOT_MOST_POWERFUL" } else { "MOVE_MOST_POWERFUL" })
}

/// RecordAbilityBattle (battle_ai_script_commands.c 481-485): the battle notes an ability it showed, for the
/// player's side only (what the trainers' get_ability may read).
/// AbilityBattleEffects(ABILITYEFFECT_ABSORBING) on the target (battle_util.c 1891-1958), JumpIfMoveFailed's step after
/// DESTINY BOND when the move has effect (battle_script_commands.c 913-929): VOLT ABSORB and WATER ABSORB take a
/// damaging move of their type (a quarter of the most HP back, at least 1; at full HP the move is made useless);
/// FLASH FIRE takes any FIRE move unless frozen (its flag set, or the line that it is already set). The script's
/// _PPLoss form when the user's ppreduce has not run this turn. The ability is recorded. The script to go to, or None.
fn absorbing(b: &mut Battle, r: &mut Run) -> Option<&'static str> {
    let t = r.foe;
    if r.out.result & NO_EFFECT != 0 || t >= 2 || r.move_id.is_empty() {
        return None;
    }
    let first = !b.not_first_strike[r.actor];
    let (ability, move_type, power) = (b.mons[t].ability, r.mv.move_type, r.mv.power);
    let label = match ability {
        // AB-1, today's form: VOLT ABSORB takes every ELECTRIC move, THUNDER WAVE too (data/abilities.ts 5342-5352;
        // mods/gen3/abilities.ts 266 leaves THUNDER WAVE out: FireRed's lines, `power != 0`).
        10 | 11 if (power != 0 || (ability == 10 && b.modern_abilities && t != r.actor)) && move_type == if ability == 10 { 13 } else { 11 } => {
            if b.mons[t].hp == b.mons[t].stats[0] {
                if first { "BattleScript_MonMadeMoveUseless_PPLoss" } else { "BattleScript_MonMadeMoveUseless" }
            } else {
                r.damage = -i64::from((b.mons[t].stats[0] / 4).max(1));
                if first { "BattleScript_MoveHPDrain_PPLoss" } else { "BattleScript_MoveHPDrain" }
            }
        }
        // AB-1, today's LIGHTNING ROD (data/abilities.ts 2344-2352): an ELECTRIC move aimed at it does nothing and raises its
        // SP. ATK one stage (at +6 it says the move is useless); FireRed's draws a move in only in a double battle.
        31 if b.modern_abilities && move_type == 13 && t != r.actor => {
            if b.mons[t].stages[3] < 12 {
                b.mons[t].stages[3] += 1;
                r.ability_raised = Some("SP. ATK");
            }
            if first { "BattleScript_MonMadeMoveUseless_PPLoss" } else { "BattleScript_MonMadeMoveUseless" }
        }
        // FLASH FIRE, FireRed's: not while frozen (battle_util.c 1918-1943); today's has no such exception (the simulator's
        // gen 3 and 4 mods have it, mods/gen3/abilities.ts 63-78; the pinned root form, 1342-1352, does not).
        18 if move_type == 10 && (b.modern_abilities || b.mons[t].status & (1 << 5) == 0) => {
            r.chooser = if b.mons[t].flash_fire { 1 } else { 0 }; // B_MSG_FLASH_FIRE_NO_BOOST, _BOOST
            b.mons[t].flash_fire = true;
            if first { "BattleScript_FlashFireBoost_PPLoss" } else { "BattleScript_FlashFireBoost" }
        }
        _ => return None,
    };
    record_ability(b, t, ability);
    Some(label)
}

/// A sound move for SOUNDPROOF: FireRed's sSoundMovesTable (battle_util.c 31-35); under MODERN BATTLES an added
/// move by its row's sound flag (the simulator's flags.sound, kept by tools/modern_class_a.py).
pub fn sound_move(data: &BattleData, id: &str) -> bool {
    const SOUND_MOVES: [&str; 10] = [
        "MOVE_GROWL", "MOVE_ROAR", "MOVE_SING", "MOVE_SUPERSONIC", "MOVE_SCREECH", "MOVE_SNORE", "MOVE_UPROAR",
        "MOVE_METAL_SOUND", "MOVE_GRASS_WHISTLE", "MOVE_HYPER_VOICE",
    ];
    SOUND_MOVES.contains(&id) || data.moves.get(id).is_some_and(|m| m.flags.iter().any(|f| f == "FLAG_SOUND"))
}

fn record_ability(b: &mut Battle, battler: usize, ability: u8) {
    if battler == 0 {
        b.ability_record = ability;
    }
}

/// A Pokémon's kind's two abilities (gSpeciesInfo[].abilities), as numbers; ABILITY_NONE is 0.
pub fn kind_abilities(data: &BattleData, m: &battle::Mon) -> [u8; 2] {
    let names = species_of(data, m).and_then(|s| s.get("abilities")).and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let id = |i: usize| names.get(i).and_then(|n| n.as_str()).and_then(|n| data.abilities.iter().position(|a| a == n)).map_or(0, |i| i as u8);
    [id(0), id(1)]
}

/// STATUS3_CHARGED_UP (include/constants/battle.h 142).
const STATUS3_CHARGED_UP: u32 = 1 << 9;

/// STATUS3_INTIMIDATE_POKES (include/constants/battle.h 152).
const STATUS3_INTIMIDATE_POKES: u32 = 1 << 19;

/// TryDoEventsBeforeFirstTurn's abilities (battle_main.c 2862-2892), on the new engine: the battlers in
/// GetWhoStrikesFirst(i, j, TRUE) order (speed, no move; a draw on a tie), each one's ABILITYEFFECT_ON_SWITCHIN in
/// that order, then ABILITYEFFECT_INTIMIDATE1 for each marked holder. Of the abilities built only INTIMIDATE acts
/// on coming in; the weather abilities, TRACE and FORECAST come with theirs.
pub fn battle_start(b: &mut Battle, data: &BattleData) -> Result<(), String> {
    let order: Vec<usize> = if b.double {
        // All four, sorted pair by pair by GetWhoStrikesFirst(.., TRUE) (battle_main.c 2862-2870: no chosen moves, so speed alone).
        let all: Vec<usize> = b.battlers().collect();
        sort_by_strike(b, data, all, |_, _| false)
    } else {
        let weather = if weather_has_effect(b) { b.weather } else { 0 };
        let (s0, s1) = (battle::weather_speed(&b.mons[0], weather, b.modern_status), battle::weather_speed(&b.mons[1], weather, b.modern_status));
        let second_first = if s0 == s1 { b.rng.told("speedtie", |v| u16::from(v.as_str() == Some("swap"))) & 1 != 0 } else { s0 < s1 };
        if second_first { vec![1, 0] } else { vec![0, 1] }
    };
    for &side in &order {
        on_switch_in(b, side);
        announce_abilities(b, data, side)?;
    }
    intimidate(b, data)?;
    trace(b, data)?;
    frisk(b, data)?;
    // Then ITEMEFFECT_ON_SWITCH_IN for each battler in the same order (battle_main.c 2893-2898, D-275).
    for &side in &order {
        items_switch_in(b, data, side)?;
    }
    // gRandomTurnNumber (2926), for the first turn's QUICK CLAW. The order above reads no held item: the number it
    // would read is the one left from before the battle (not kept here).
    b.random_turn = b.rng.told("turnnumber", |v| v.as_u64().unwrap_or(0xFFFF) as u16);
    Ok(())
}

/// Cmd_switchineffects's abilities for a Pokémon just sent in (battle_script_commands.c 4961-5010:
/// ABILITYEFFECT_ON_SWITCHIN), then the INTIMIDATE1 that follows the action (battle_util.c 1209), on the new engine.
pub fn switch_in_effects(b: &mut Battle, data: &BattleData, side: usize) -> Result<(), String> {
    switch_in_core(b, data, side, true)
}

/// Cmd_switchineffects for a double battle's replacement (BattleScript_FaintedMonSendOutNew, battle_scripts_1.s 2874): the spikes,
/// the abilities' marks (INTIMIDATE, TRACE) and the switch-in items; the INTIMIDATE1 and TRACE that act on the marks are
/// HandleFaintedMonActions' case 6 (`fainted_actions_case6`), run once every place is filled.
pub fn replacement_effects(b: &mut Battle, data: &BattleData, side: usize) -> Result<(), String> {
    switch_in_core(b, data, side, false)
}

/// HandleFaintedMonActions case 6 (battle_util.c 1206-1215): AbilityBattleEffects(ABILITYEFFECT_INTIMIDATE1), then ABILITYEFFECT_TRACE,
/// then ItemBattleEffects(ITEMEFFECT_NORMAL, 0, TRUE) (battler 0's held item, with moveTurn TRUE), then ABILITYEFFECT_FORECAST
/// (FORECAST: ability table, Forms::Same). Each repeats while it acts, as the case does.
pub fn fainted_actions_case6(b: &mut Battle, data: &BattleData) -> Result<(), String> {
    intimidate(b, data)?;
    trace(b, data)?;
    items_normal(b, data, 0, true)?;
    castform_all(b, data, false)
}

fn switch_in_core(b: &mut Battle, data: &BattleData, side: usize, acts: bool) -> Result<(), String> {
    // E-1b SPIKES (Cmd_switchineffects 4971-4998): one sent in to a side with SPIKES, not FLYING and not LEVITATE,
    // loses its most HP / ((5 - layers) * 2) (at least 1) with "... is hurt by SPIKES!" (BattleScript_PrintHurtBySpikes).
    if b.spikes[battle::side_of(side)] != 0 && b.mons[side].hp != 0 && !b.mons[side].types.contains(&2) && b.mons[side].ability != 26 {
        let damage = (b.mons[side].stats[0] / (u16::from(5 - b.spikes[battle::side_of(side)]) * 2)).max(1).min(b.mons[side].hp);
        b.mons[side].hp -= damage;
        let mut r = script_run(data, "BattleScript_PrintHurtBySpikes", side, i64::from(damage))?;
        r.scr = side;
        say(b, data, "STRINGID_PKMNHURTBYSPIKES", &r)?;
        if b.mons[side].hp == 0 {
            return Ok(());
        }
    }
    // D-374 STEALTH ROCK (family 2, h6; the pinned source's stealthrock onSwitchIn, battler's stealth_rock_test): one
    // sent in to a side with it loses its most HP x ROCK's match-up against its types / 8 (at least 1), with its line.
    if b.side_conditions[battle::side_of(side)].iter().any(|c| c == "stealthrock") && b.mons[side].hp != 0 {
        let table = type_table(data)?;
        let types = b.mons[side].types;
        let (mut num, mut den) = (u64::from(b.mons[side].stats[0]), 8u64);
        for (i, t) in types.iter().enumerate() {
            if i == 1 && types[0] == types[1] {
                break;
            }
            let mul = table.iter().find(|&&(atk, def, _)| atk == 5 && def == *t).map_or(10, |e| u64::from(e.2));
            num *= mul;
            den *= 10;
        }
        let damage = ((num / den).max(1) as u16).min(b.mons[side].hp);
        b.mons[side].hp -= damage;
        let mut r = script_run(data, "BattleScript_PrintHurtBySpikes", side, i64::from(damage))?;
        r.scr = side;
        say(b, data, "STRINGID_MODERN_STEALTH_ROCK_HURT", &r)?;
        if b.mons[side].hp == 0 {
            return Ok(());
        }
    }
    on_switch_in(b, side);
    announce_abilities(b, data, side)?;
    if acts {
        intimidate(b, data)?;
        trace(b, data)?;
        frisk(b, data)?;
    }
    // Cmd_switchineffects: then ItemBattleEffects(ITEMEFFECT_ON_SWITCH_IN) for the one switched in (D-275).
    items_switch_in(b, data, side)
}

/// ItemBattleEffects(ITEMEFFECT_ON_SWITCH_IN, side) (battle_util.c 2511-2550): of the built effects, WHITE HERB puts
/// every lowered stage back with BattleScript_WhiteHerbEnd2 (a stage lowered before the switch reaches here only through
/// BATON PASS, not built yet). SMOKE BALL's and AMULET COIN's parts are read where they act (DOUBLE_PRIZE at the money).
fn items_switch_in(b: &mut Battle, data: &BattleData, side: usize) -> Result<(), String> {
    let Some(held) = built_held(b, data, side).filter(|h| h.effect == "HOLD_EFFECT_RESTORE_STATS") else { return Ok(()) };
    match crate::engine_items::white_herb(&mut b.mons[side], &held, true) {
        Some(used) => apply_item(b, data, side, &used),
        None => Ok(()),
    }
}

/// The other switch-in abilities that act at once (the Mega Evolutions' G2): DROUGHT (battle_util.c 1766-1773: the sun, permanent,
/// with BattleScript_DroughtActivates; unless it is permanent already; MODERN's row, data/abilities.ts 1088-1096: five turns,
/// none when the sun is up already) and MOLD BREAKER's line (MODERN only, data/abilities.ts onStart).
/// CastformDataTypeChange for one battler and, when it changes, BattleScript_CastformChange (the animation is the picture's: the look's key,
/// `Mon::form_key`; then "{CASTFORM} transformed!"). True when it changed. FireRed's code, whatever the abilities rule (the MODERN FORECAST
/// : ability table, Forms::Same).
fn castform_change(b: &mut Battle, data: &BattleData, side: usize) -> Result<bool, String> {
    let m = &b.mons[side];
    let Some(look) = crate::fr_forms::castform::change(&m.species, m.ability, m.hp, m.types, b.weather, weather_has_effect(b)) else { return Ok(false) };
    let m = &mut b.mons[side];
    crate::fr_forms::castform::apply(&mut m.types, &mut m.castform, look);
    let r = script_run(data, "BattleScript_CastformChange", side, 0)?;
    say(b, data, "STRINGID_PKMNTRANSFORMED", &r)?;
    Ok(true)
}

/// The form's trigger points that walk the battlers: ABILITYEFFECT_FORECAST (HandleFaintedMonActions case 6) and a CLOUD NINE or AIR LOCK
/// coming in (AbilityBattleEffects, ABILITYEFFECT_ON_SWITCHIN 1797-1810, which stops at the first that changes) change every CASTFORM that
/// must; `stop_at_first` is the second's.
fn castform_all(b: &mut Battle, data: &BattleData, stop_at_first: bool) -> Result<(), String> {
    for side in 0..b.mons.len() {
        if castform_change(b, data, side)? && stop_at_first {
            break;
        }
    }
    Ok(())
}

fn announce_abilities(b: &mut Battle, data: &BattleData, side: usize) -> Result<(), String> {
    if b.mons[side].hp == 0 {
        return Ok(());
    }
    // ABILITYEFFECT_ON_SWITCHIN, FORECAST (battle_util.c 1782-1790): a CASTFORM coming in takes the weather's look; CLOUD NINE and AIR LOCK
    // coming in change any that must (1797-1810).
    match b.mons[side].ability {
        59 => {
            castform_change(b, data, side)?;
        }
        13 | 77 => castform_all(b, data, true)?,
        _ => {}
    }
    match b.mons[side].ability {
        // ABILITYEFFECT_ON_SWITCHIN (battle_util.c 1744-1773): DRIZZLE, SAND STREAM and DROUGHT set their weather unless it is permanent
        // already (FireRed's form: the weather stays for good, a temporary one becomes permanent); today's form (data/abilities.ts
        // 1078-1096, 3998-4006; sim/field.ts setWeather): five turns, and nothing when that weather is up already.
        weather_ability @ (2 | 45 | 70) => {
            let (group, temporary, permanent, script) = match weather_ability {
                2 => (WEATHER_RAIN, 1u16, 1u16 << 2, "BattleScript_DrizzleActivates"),
                45 => (WEATHER_SANDSTORM, 1 << 3, 1 << 4, "BattleScript_SandstreamActivates"),
                _ => (WEATHER_SUN, 1 << 5, 1 << 6, "BattleScript_DroughtActivates"),
            };
            let modern = b.modern_abilities;
            if modern && b.weather & group != 0 || !modern && b.weather & permanent != 0 {
                return Ok(());
            }
            if modern {
                (b.weather, b.weather_turns) = (temporary, 5);
            } else {
                // The decomp sets the permanent and the temporary bit (battle_util.c 1750, 1760, 1769), not the whole group: RAIN's
                // downpour bit stays clear.
                b.weather = temporary | permanent;
            }
            run_script(b, data, script, side, 0)?;
        }
        104 if b.modern_abilities => {
            let mut r = script_run(data, "BattleScript_ModernSwitchEnd", side, 0)?;
            r.scr = side;
            say(b, data, "STRINGID_MODERN_MOLD_BREAKER", &r)?;
        }
        _ => {}
    }
    Ok(())
}

/// What a Pokemon's CURRENT ability does as it takes the field, for a caller that changed the ability after the switch-in (the
/// MEGA EVOLUTION step): the marks of INTIMIDATE and TRACE with their acts, DROUGHT and MOLD BREAKER's line. No hazards, no item.
pub fn start_ability(b: &mut Battle, data: &BattleData, side: usize) -> Result<(), String> {
    on_switch_in(b, side);
    announce_abilities(b, data, side)?;
    intimidate(b, data)?;
    trace(b, data)
}

/// ABILITYEFFECT_ON_SWITCHIN (battle_util.c 1775-1781): INTIMIDATE marks its holder.
fn on_switch_in(b: &mut Battle, side: usize) {
    // battle_util.c 1698-1700: no INTIMIDATE or TRACE in a Tower battle against an unidentified GHOST.
    if b.ghost == battle::Ghost::Unknown {
        return;
    }
    if b.mons[side].ability == 22 {
        b.mons[side].status3 |= STATUS3_INTIMIDATE_POKES;
    }
    // TRACE (battle_util.c 1791-1797): marked once as it comes in (gSpecialStatuses' traced; status3 is new then).
    if b.mons[side].ability == 36 {
        b.mons[side].status3 |= STATUS3_TRACE;
    }
    // FRISK (an added ability; data/abilities.ts frisk onStart): marked as it comes in.
    if b.mons[side].ability == 119 {
        b.mons[side].status3 |= STATUS3_FRISK;
    }
}

/// FRISK's mark (a bit of status3 no FireRed effect uses).
const STATUS3_FRISK: u32 = 1 << 28;

/// FRISK (data/abilities.ts frisk onStart): a marked holder names each foe's held item as it comes in ("X frisked Y and found
/// its ITEM!"); a foe with none is not named. Run where TRACE is.
fn frisk(b: &mut Battle, data: &BattleData) -> Result<(), String> {
    while let Some(holder) = (0..b.mons.len()).find(|&i| b.mons[i].ability == 119 && b.mons[i].status3 & STATUS3_FRISK != 0) {
        b.mons[holder].status3 &= !STATUS3_FRISK;
        let foes: &[usize] = if b.double { &[0, 2] } else { &[0] };
        let found: Vec<usize> = foes.iter().map(|&flank| (battle::side_of(holder) ^ 1) + flank).filter(|&t| b.mons[t].hp != 0 && b.mons[t].held_item.is_some()).collect();
        for t in found {
            let mut r = script_run(data, "BattleScript_TraceActivates", holder, 0)?;
            r.foe = t;
            let item = &b.mons[t].held_item_name;
            r.last_item = if item.is_empty() { b.mons[t].held_item.clone().unwrap_or_default().trim_start_matches("ITEM_").replace('_', " ") } else { item.clone() };
            say(b, data, "STRINGID_MODERN_FRISK", &r)?;
        }
    }
    Ok(())
}

/// STATUS3_TRACE (include/constants/battle.h 153).
const STATUS3_TRACE: u32 = 1 << 20;

/// ABILITYEFFECT_TRACE (battle_util.c 2231-2287): a marked TRACE holder takes the foe's ability when the foe has one and
/// HP left ("X TRACED Y's Z!", BattleScript_TraceActivates); else it stays marked and tries again. Run after
/// INTIMIDATE1 at the battle's start (battle_main.c 2890) and after each action (HandleFaintedMonActions, battle_util.c
/// 1210), which is how one sent in acts; again while one takes.
fn trace(b: &mut Battle, data: &BattleData) -> Result<(), String> {
    // The foes TRACE can copy from: those with an ability and HP (ABILITYEFFECT_TRACE, battle_util.c 2231-2282): the left one is
    // `side`, the right `side + 2` (BIT_FLANK).
    let copyable = |b: &Battle, i: usize| -> Vec<usize> {
        let side = battle::side_of(i) ^ 1;
        let foes: &[usize] = if b.double { &[0, 2] } else { &[0] };
        foes.iter()
            .map(|&flank| side + flank)
            // AB-1, today's TRACE (data/abilities.ts 5120-5153): not an ability flagged `notrace` (TRACE itself, FORECAST: the
            // only two among FireRed's and the added ones); FireRed's copies any.
            .filter(|&t| b.mons[t].ability != 0 && b.mons[t].hp != 0 && !(b.modern_abilities && matches!(b.mons[t].ability, 36 | 59)))
            .collect()
    };
    while let Some(i) = b.battlers().find(|&i| b.mons[i].ability == 36 && b.mons[i].status3 & STATUS3_TRACE != 0 && !copyable(b, i).is_empty()) {
        // A double battle with both foes valid draws one: (Random() & 1) * 2 | side (2245-2250).
        let found = copyable(b, i);
        let t = if found.len() == 2 {
            let flank = usize::from(b.rng.told("trace:0-1", |v| v.as_u64().unwrap_or(0) as u16) & 1) * 2;
            battle::side_of(i) ^ 1 | flank
        } else {
            found[0]
        };
        let ability = b.mons[t].ability;
        b.mons[i].ability = ability;
        b.mons[i].status3 &= !STATUS3_TRACE;
        let mut r = script_run(data, "BattleScript_TraceActivates", i, 0)?;
        r.scr = i;
        let name = b.mons[t].name.to_uppercase();
        r.buff1 = if battle::side_of(t) == 0 { name } else if b.is_wild { format!("Wild {name}") } else { format!("Foe {name}") };
        r.buff2 = data.abilities.get(usize::from(ability)).map_or(String::new(), |a| a.trim_start_matches("ABILITY_").replace('_', " "));
        interpret(b, data, r, 0)?;
    }
    Ok(())
}

/// ABILITYEFFECT_INTIMIDATE1 (battle_util.c 2219-2232; at the battle's start, and after each action in
/// HandleFaintedMonActions, 1209, which is how one sent in acts; INTIMIDATE2 has no caller): the first marked holder in
/// battler order loses its mark and runs BattleScript_IntimidateActivates (each foe's ATTACK one down, with
/// "X's INTIMIDATE cuts Y's ATTACK!"; a SUBSTITUTE, CLEAR BODY, HYPER CUTTER or WHITE SMOKE stops it); again
/// while one is marked.
fn intimidate(b: &mut Battle, data: &BattleData) -> Result<(), String> {
    // The target is the foe that is on the field when it fires: a holder whose foe has fainted and not been replaced yet (a double faint: the
    // player's replacement is in before the foe's) keeps its mark and fires when the replacement is in, so the drop lands on the newcomer,
    // never on the one that fell (the owner's find, 0.17.3: "intimidate cut the stack of the previously fainted pkmn, not the incoming one").
    let foe_has_fallen = |b: &Battle, holder: usize| (0..b.mons.len()).any(|i| battle::side_of(i) != battle::side_of(holder) && !b.absent[i] && b.mons[i].hp == 0);
    while let Some(holder) = (0..b.mons.len()).find(|&i| b.mons[i].ability == 22 && b.mons[i].status3 & STATUS3_INTIMIDATE_POKES != 0 && !foe_has_fallen(b, i)) {
        b.mons[holder].status3 &= !STATUS3_INTIMIDATE_POKES;
        // AbilityBattleEffects(ABILITYEFFECT_INTIMIDATE1, 0, ...) records INTIMIDATE for battler 0, whoever has it
        // (battle_util.c 2421-2422).
        record_ability(b, 0, 22);
        run_script(b, data, "BattleScript_IntimidateActivatesEnd3", holder, 0)?;
    }
    Ok(())
}

/// GetWhoStrikesFirst(b1, b2, FALSE) (battle_main.c 3400-3524), as a yes/no: true when `b2` strikes first (FireRed's 1 or 2,
/// the swap SetActionsAndBattlersTurnOrder and ENDTURN_ORDER make). With this turn's chosen moves (their priority; a
/// battler with no move chosen counts MOVE_NONE, priority 0), speed with SWIFT SWIM or CHLOROPHYLL in their weather, its
/// stage, MACHO BRACE, paralysis and QUICK CLAW (this turn's number), and a draw only when the priorities are the same and
/// the speeds equal. No badge boost yet.
fn strikes_first(b: &mut Battle, data: &BattleData, b1: usize, b2: usize) -> bool {
    let weather = if weather_has_effect(b) { b.weather } else { 0 };
    let speed = |side: usize| battle::strike_speed(&b.mons[side], weather, built_held(b, data, side).as_ref(), b.random_turn, b.modern_status);
    let priority = |side: usize| b.chosen_move[side].as_ref().and_then(|m| data.moves.get(m)).map_or(0, |m| m.priority);
    let (p1, p2) = (priority(b1), priority(b2));
    let (s1, s2) = (speed(b1), speed(b2));
    if p1 != p2 {
        p1 < p2
    } else if s1 == s2 {
        b.rng.told("speedtie", |v| u16::from(v.as_str() == Some("swap"))) & 1 != 0
    } else {
        s1 < s2
    }
}

/// The battlers sorted by GetWhoStrikesFirst, pair by pair as FireRed's two loops do (i, then each j after it; a swap
/// when the later one strikes first): 0 and 1 in a single battle (one comparison, the same one draw), all four in a double.
/// `skip(i, j)` leaves a pair unsorted (SetActionsAndBattlersTurnOrder skips a pair where either action is an item or a switch).
fn sort_by_strike(b: &mut Battle, data: &BattleData, mut order: Vec<usize>, skip: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    for i in 0..order.len().saturating_sub(1) {
        for j in i + 1..order.len() {
            if !skip(order[i], order[j]) && strikes_first(b, data, order[i], order[j]) {
                order.swap(i, j);
            }
        }
    }
    order
}

/// ENDTURN_ORDER (battle_util.c 485-500): every battler in battler order, then sorted by GetWhoStrikesFirst with this turn's
/// chosen moves.
fn end_turn_order(b: &mut Battle, data: &BattleData) -> Vec<usize> {
    let order: Vec<usize> = b.battlers().collect();
    sort_by_strike(b, data, order, |_, _| false)
}

/// SetActionsAndBattlersTurnOrder (battle_main.c 3532-3640, no run and no link): the battlers whose action is an item or a
/// switch (`first_group`) in battler order, then every other battler in battler order, then the pairs sorted by
/// GetWhoStrikesFirst, a pair with an item or a switch in it left as it is. Every battler is in the list, an empty place
/// too (its action is nothing: MOVE_NONE, priority 0).
pub fn action_order(b: &mut Battle, data: &BattleData, first_group: [bool; 4]) -> Vec<usize> {
    let mut order: Vec<usize> = b.battlers().filter(|&i| first_group[i]).collect();
    order.extend(b.battlers().filter(|&i| !first_group[i]));
    sort_by_strike(b, data, order, |x, y| first_group[x] || first_group[y])
}

/// A test battle's Pokémon: today's data for the kind, a move list of the whole data's moves.
#[cfg(test)]
fn mon(data: &battle::Data, species: &str, level: u16, moves: &[&str], all: &BattleData) -> battle::Mon {
    let index = data.species.iter().position(|s| s.name == species).unwrap();
    let mut m = battle::Mon::create_at_level(data, index, level, [31; 6], [0; 6], 0).unwrap();
    m.moves = moves.iter().map(|s| s.to_string()).collect();
    m.pp = moves.iter().map(|s| all.moves[*s].pp as u8).collect();
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> (battle::Data, BattleData) {
        (battle::Data::source(), BattleData::load(&crate::game_data("battle_all.json")).unwrap())
    }

    /// D-275 hooks: an ORAN BERRY at half HP and a LIECHI BERRY at a quarter, through apply_item: each item's own
    /// script says its line with the item's FireRed name, the heal is given once (at the script's datahpupdate), the
    /// raise by the script's statbuffchange, and the item is gone and kept in usedHeldItems.
    #[test]
    fn a_held_berry_runs_its_own_script() {
        let (d, all) = data();
        let core = crate::core::Data::source();
        let mut b = Battle::new(&d, 3);
        b.flags = 3;
        b.mons[0] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
        b.mons[0].hp = b.mons[0].stats[0] / 2;
        b.mons[0].held_item = Some("ITEM_ORAN_BERRY".into());
        b.mons[0].held_item_name = "ORAN BERRY".into();
        let before = b.mons[0].hp;
        let oran = crate::engine_items::held(&core, "ITEM_ORAN_BERRY").unwrap();
        let used = crate::engine_items::normal(&mut b.mons[0], &oran, false, |_| 35, |_| false).unwrap();
        apply_item(&mut b, &all, 0, &used).unwrap();
        assert_eq!(b.mons[0].hp, before + 10, "healed once: {:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("ORAN BERRY") && !l.contains('{')), "{:?}", b.log);
        assert_eq!((b.mons[0].held_item.clone(), b.used_held_item[0].clone()), (None, Some("ITEM_ORAN_BERRY".into())));
        // LIECHI: ATTACK +1 at a quarter HP (its script raises it).
        b.mons[1].hp = b.mons[1].stats[0] / 4;
        b.mons[1].held_item = Some("ITEM_LIECHI_BERRY".into());
        b.mons[1].held_item_name = "LIECHI BERRY".into();
        let liechi = crate::engine_items::held(&core, "ITEM_LIECHI_BERRY").unwrap();
        let used = crate::engine_items::normal(&mut b.mons[1], &liechi, false, |_| 35, |_| false).unwrap();
        assert_eq!(b.mons[1].stages[0], 6, "engine_items leaves the stage to the script");
        apply_item(&mut b, &all, 1, &used).unwrap();
        assert_eq!(b.mons[1].stages[0], 7, "{:?}", b.log);
        assert_eq!(b.used_held_item[1].as_deref(), Some("ITEM_LIECHI_BERRY"));
        assert!(!b.log.iter().any(|l| l.contains('{')), "every buffer filled: {:?}", b.log);
    }

    /// D-275 hooks at the end of the turn: LEFTOVERS gives a sixteenth with its line at ENDTURN_ITEMS1 only (ITEMS2
    /// passes moveTurn TRUE) and stays; an ORAN BERRY below half is eaten once, at ITEMS1.
    #[test]
    fn held_items_act_at_the_end_of_the_turn() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 5);
        b.flags = 3;
        b.is_wild = true;
        b.mons[0] = mon(&d, "Pidgey", 30, &["MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
        b.mons[0].hp = 10;
        b.mons[0].held_item = Some("ITEM_LEFTOVERS".into());
        b.mons[0].held_item_name = "LEFTOVERS".into();
        b.mons[1].hp = b.mons[1].stats[0] / 2;
        b.mons[1].held_item = Some("ITEM_ORAN_BERRY".into());
        b.mons[1].held_item_name = "ORAN BERRY".into();
        let (max0, hp1) = (b.mons[0].stats[0], b.mons[1].hp);
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[0].hp, 10 + (max0 / 16).max(1), "a sixteenth once: ITEMS2 passes moveTurn TRUE: {:?}", b.log);
        assert_eq!(b.mons[0].held_item.as_deref(), Some("ITEM_LEFTOVERS"), "LEFTOVERS stays");
        assert_eq!(b.mons[1].hp, hp1 + 10, "the ORAN BERRY once: {:?}", b.log);
        assert_eq!((b.mons[1].held_item.clone(), b.used_held_item[1].as_deref()), (None, Some("ITEM_ORAN_BERRY")));
        assert!(b.log.iter().any(|l| l.contains("LEFTOVERS")) && !b.log.iter().any(|l| l.contains('{')), "{:?}", b.log);
    }

    /// D-275 hooks at a move's end (MOVEEND_ITEM_EFFECTS_ALL): THUNDER WAVE paralyses a foe holding a CHERI BERRY,
    /// and the berry cures it at once with its own line (BattleScript_BerryCureParRet) and is gone.
    #[test]
    fn a_status_berry_cures_at_the_move_s_end() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let mut b = Battle::new(&d, 9);
        b.flags = 3;
        b.is_wild = true;
        b.mons[0] = mon(&d, "Pikachu", 30, &["MOVE_THUNDER_WAVE"], &all);
        b.mons[1] = mon(&d, "Rattata", 10, &["MOVE_TAIL_WHIP"], &all);
        b.mons[1].types = [0, 0];
        b.mons[1].held_item = Some("ITEM_CHERI_BERRY".into());
        b.mons[1].held_item_name = "CHERI BERRY".into();
        let played = b.play(&d, 0);
        played.unwrap();
        let wave = b.log.iter().position(|l| l.contains("is paralyzed") || l.contains("paralyzed!"));
        let cure = b.log.iter().position(|l| l.contains("CHERI BERRY"));
        assert!(wave.is_some() && cure > wave, "{:?}", b.log);
        assert_eq!(b.mons[1].status & crate::engine_items::STATUS1_PARALYSIS, 0, "cured");
        assert_eq!((b.mons[1].held_item.clone(), b.used_held_item[1].as_deref()), (None, Some("ITEM_CHERI_BERRY")));
        assert!(!b.log.iter().any(|l| l.contains('{')), "{:?}", b.log);
    }
    /// #92 read: WISH and YAWN count through a turn in which the trainer's Pokemon faints (ENDTURN_WISH and ENDTURN_YAWN
    /// are in the end of the turn's effects): the player's due WISH comes true and its due YAWN puts it to sleep.
    #[test]
    fn wish_and_yawn_count_through_a_faint_turn() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let mut b = Battle::new(&d, 11);
        b.flags = 3;
        b.is_wild = false;
        b.mons[0] = mon(&d, "Pikachu", 40, &["MOVE_THUNDER_SHOCK"], &all);
        b.mons[1] = mon(&d, "Rattata", 40, &["MOVE_TAIL_WHIP"], &all);
        b.mons[1].hp = 1;
        b.party_others[1] = vec![(30, 0)];
        let max = b.mons[0].stats[0];
        b.mons[0].hp = max / 4;
        b.wish_counter[0] = 1;
        b.wish_name[0] = "PIKACHU".into();
        b.mons[0].status3 |= STATUS3_YAWN_TURN;
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false)), ("damage".to_string(), serde_json::json!("high")), ("secondary".to_string(), serde_json::json!(false)), ("turnnumber".to_string(), serde_json::json!(0)), ("foe_slot".to_string(), serde_json::json!(0))]));
        b.play(&d, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(b.winner, Some(0));
        assert_eq!(b.wish_counter[0], 0, "{:?}", b.log);
        assert!(b.mons[0].hp > max / 4, "the WISH came true: {} of {max}; {:?}", b.mons[0].hp, b.log);
        assert!(b.mons[0].status & 7 != 0, "YAWN put it to sleep: {:?}", b.log);
    }


    /// D-275 hooks in CalculateBaseDamage: a PIKACHU's LIGHT BALL doubles its Sp. Atk (THUNDERSHOCK about twice as hard
    /// on the same draws), a MAGNET gives an ELECTRIC move a tenth more, a CHARCOAL nothing; none changes the draws.
    /// BL-3144 (BattleTurnPassed, battle_main.c 2953-2969): a turn in which the trainer's Pokemon faints still runs the
    /// end of the turn for the one standing (the player's poison hurts it) while the battle goes on (the trainer has
    /// another); a wild foe's faint decides the battle and nothing more runs. FUTURE SIGHT due at the fainted one's
    /// place waits for the replacement and hits it (Battle::after_replacement).
    #[test]
    fn a_faint_turn_still_runs_the_end_of_the_turn() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let turn = |wild: bool| {
            let mut b = Battle::new(&d, 11);
            b.flags = 3;
            b.is_wild = wild;
            b.mons[0] = mon(&d, "Pikachu", 40, &["MOVE_THUNDER_SHOCK"], &all);
            b.mons[1] = mon(&d, "Rattata", 40, &["MOVE_TAIL_WHIP"], &all);
            b.mons[0].status = 1 << 3;
            b.mons[1].hp = 1;
            if !wild {
                b.party_others[1] = vec![(30, 0)];
            }
            (b.future_counter[1], b.future_damage[1], b.future_attacker[1], b.future_move[1]) = (1, 20, 0, Some("MOVE_FUTURE_SIGHT".into()));
            battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false)), ("damage".to_string(), serde_json::json!("high")), ("secondary".to_string(), serde_json::json!(false)), ("turnnumber".to_string(), serde_json::json!(0)), ("foe_slot".to_string(), serde_json::json!(0))]));
            b.play(&d, 0).unwrap();
            let _ = battle::untell();
            b
        };
        let b = turn(false);
        let max = b.mons[0].stats[0];
        assert_eq!((b.winner, b.mons[0].hp, b.end_turn_owed), (Some(0), max - max / 8, true), "{:?}", b.log);
        assert_eq!(b.future_counter[1], 1, "FUTURE SIGHT waits for the replacement");
        // BL-3225: the player changes Pokemon at BATTLE STYLE SHIFT's question while the fainted foe is still in its
        // place. Nothing of the turn's rest runs yet: the foe's faint is not resolved a second time, the newcomer gets
        // no experience and no line, FUTURE SIGHT still waits, and the rest stays owed for the foe's replacement.
        {
            let mut shifted = b.clone();
            shifted.mons[0] = mon(&d, "Pidgey", 30, &["MOVE_TACKLE"], &all);
            let (lines, exp) = (shifted.log.len(), shifted.mons[0].experience);
            shifted.after_replacement(&d).unwrap();
            assert_eq!((shifted.end_turn_owed, shifted.log.len(), shifted.mons[0].experience, shifted.future_counter[1]), (true, lines, exp, 1), "{:?}", shifted.log);
        }
        let mut b = b;
        let mut next = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
        (next.stats[0], next.hp) = (999, 999);
        b.send_in(&d, 1, next).unwrap();
        b.winner = None;
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("damage".to_string(), serde_json::json!("high")), ("turnnumber".to_string(), serde_json::json!(0))]));
        b.after_replacement(&d).unwrap();
        let _ = battle::untell();
        assert_eq!((b.mons[1].hp, b.future_counter[1], b.end_turn_owed), (979, 0, false), "{:?}", b.log);
        let b = turn(true);
        assert_eq!((b.winner, b.mons[0].hp, b.end_turn_owed), (Some(0), b.mons[0].stats[0], false), "a wild foe's faint decides the battle");
    }

    /// E-1c point 4 (AI-2, BATTLE-every-move-in-one-go.md 5b): a trainer's Pokemon that knows any move the engine
    /// claims, under either rule set, gets through FireRed's decision scripts without a command that is not built.
    /// Prints each stop with the moves that reach it (none must be left).
    #[test]
    fn the_decision_scripts_take_every_claimed_move() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let mut stops: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for split in [false, true] {
            for m in all.moves.keys().filter(|m| *m != "MOVE_NONE" && *m != battle::STRUGGLE && claims(&all, m, split)) {
                let user = mon(&d, "Rattata", 30, &[m.as_str(), "MOVE_TACKLE"], &all);
                let foe = mon(&d, "Pidgey", 30, &["MOVE_TACKLE"], &all);
                let mut rng = battle::Rng { state: 7, calls: 0 };
                let view = battle::AiView::default();
                if let Err(e) = battle::choose_in(&d, &user, &foe, &mut rng, split, view) {
                    stops.entry(e.chars().take(90).collect()).or_default().push(m.clone());
                }
            }
        }
        for (e, ms) in &stops {
            println!("{e}: {} ({})", ms.len(), ms.iter().take(5).cloned().collect::<Vec<_>>().join(", "));
        }
        assert!(stops.is_empty(), "{} decision stops", stops.len());
    }

    #[test]
    fn held_items_in_the_damage_formula() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let hit = |item: Option<&str>| {
            let mut b = Battle::new(&d, 11);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Pikachu", 40, &["MOVE_THUNDER_SHOCK"], &all);
            b.mons[1] = mon(&d, "Rattata", 40, &["MOVE_TAIL_WHIP"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b.mons[0].held_item = item.map(str::to_string);
            b.play(&d, 0).unwrap();
            (999 - b.mons[1].hp, b.rng.calls)
        };
        let (plain, calls) = hit(None);
        let (club, club_calls) = hit(Some("ITEM_LIGHT_BALL"));
        let (magnet, _) = hit(Some("ITEM_MAGNET"));
        let (charcoal, charcoal_calls) = hit(Some("ITEM_CHARCOAL"));
        // Doubled before the formula, whose flat +2 is not doubled: a little under twice (57 to 109 here).
        assert!(plain > 0 && club * 10 > plain * 18 && club <= 2 * plain, "{plain} {club}");
        assert_eq!(charcoal, plain, "a FIRE boost on an ELECTRIC move");
        assert!(magnet > plain && magnet <= plain * 12 / 10 + 1, "{plain} {magnet}");
        assert_eq!((club_calls, charcoal_calls), (calls, calls), "no draw added");
    }

    /// D-275 hooks in accuracycheck and critcalc: a target's BRIGHT POWDER (param 10) takes TACKLE's 95 to 85 (95 x
    /// 90 / 100: about 15 misses in 100 instead of 5); a held item's crit stage moves the chance from 1/16 to 1/8.
    #[test]
    fn held_items_in_accuracy_and_crits() {
        let (d, all) = data();
        let core = crate::core::Data::source();
        let tackle = move_of(&all, "MOVE_TACKLE").unwrap();
        let a = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
        let t = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
        let powder = crate::engine_items::held(&core, "ITEM_BRIGHT_POWDER").unwrap();
        let mut rng = battle::Rng { state: 3, calls: 0 };
        let misses = |item: Option<&crate::engine_items::Held>, rng: &mut battle::Rng| (0..4000).filter(|_| !battle::accuracy_roll_held(&tackle, 1, 3, &a, &t, rng, 0, item)).count();
        let (plain, m) = (misses(None, &mut rng), misses(Some(&powder), &mut rng));
        assert!((130..270).contains(&plain) && (480..720).contains(&m), "5% then 15%: {plain} {m}");
        let mut b = Battle::new(&d, 5);
        b.flags = 3;
        b.mons[0] = a.clone();
        b.mons[1] = t.clone();
        let r = new_run(0, 0, "MOVE_TACKLE".into(), tackle.clone(), false);
        let crits = |b: &mut Battle, item: u8| (0..8000).filter(|_| critcalc(b, &r, item)).count();
        let (plain, lens) = (crits(&mut b, 0), crits(&mut b, 1));
        assert!((400..600).contains(&plain) && (850..1150).contains(&lens), "1/16 then 1/8: {plain} {lens}");
    }

    /// D-275 hooks in adjustnormaldamage: a foe holding FOCUS BAND (param 10) that a hit would faint hangs on at 1 HP
    /// about one time in ten, with FireRed's line naming the band, and stays in the battle; it is kept.
    #[test]
    fn focus_band_holds_about_one_time_in_ten() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(missing_from(&all, "BattleScript_FocusBandActivates", BUILT).is_empty());
        let mut held_on = 0;
        for seed in 1..=200 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Pikachu", 50, &["MOVE_THUNDER_SHOCK"], &all);
            b.mons[1] = mon(&d, "Rattata", 5, &["MOVE_TAIL_WHIP"], &all);
            b.mons[1].held_item = Some("ITEM_FOCUS_BAND".into());
            b.mons[1].held_item_name = "FOCUS BAND".into();
            let _ = b.play(&d, 0);
            if b.mons[1].hp == 1 {
                held_on += 1;
                assert!(b.log.iter().any(|l| l.contains("hung on") && l.contains("FOCUS BAND")), "{:?}", b.log);
                assert_eq!(b.mons[1].held_item.as_deref(), Some("ITEM_FOCUS_BAND"), "the band is kept");
            }
        }
        assert!((8..40).contains(&held_on), "about a tenth of 200: {held_on}");
    }

    /// D-275 hooks in getexp: a LUCKY EGG holder gets its share x1.5 (rounded down) on the new engine; the same
    /// battle without it, the plain share.
    #[test]
    fn a_lucky_egg_holder_gets_half_again() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let gained = |egg: bool, foe_item: Option<&str>| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Pikachu", 50, &["MOVE_THUNDER_SHOCK"], &all);
            b.mons[1] = mon(&d, "Rattata", 5, &["MOVE_TAIL_WHIP"], &all);
            if egg {
                b.mons[0].held_item = Some("ITEM_LUCKY_EGG".into());
            }
            b.mons[1].held_item = foe_item.map(str::to_string);
            let before = b.mons[0].experience;
            for _ in 0..5 {
                if b.winner.is_some() {
                    break;
                }
                let _ = b.play(&d, 0);
            }
            assert_eq!(b.winner, Some(0), "{:?}", b.log);
            b.mons[0].experience - before
        };
        let (plain, egg) = (gained(false, None), gained(true, None));
        assert!(plain > 0);
        assert_eq!(egg, plain * 150 / 100);
        // A held item never takes the battle to today's rules (D-368 point 1): the foe's UP-GRADE (no battle effect)
        // leaves it the engine's, the egg's half again included.
        assert_eq!(gained(true, Some("ITEM_UP_GRADE")), egg);
    }

    /// D-275 hooks at MOVEEND_KINGSROCK_SHELLBELL: a faster PIKACHU's KING'S ROCK (10) flinches the slower foe about
    /// one time in ten; its SHELL BELL (8) gives back an eighth of the damage dealt, with its line, and is kept.
    #[test]
    fn kings_rock_and_shell_bell_after_a_hit() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let fight = |seed: u32, item: &str, name: &str| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Pikachu", 40, &["MOVE_QUICK_ATTACK"], &all);
            b.mons[1] = mon(&d, "Rattata", 10, &["MOVE_TAIL_WHIP"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b.mons[0].hp = b.mons[0].stats[0] / 2;
            b.mons[0].held_item = Some(item.into());
            b.mons[0].held_item_name = name.into();
            let _ = b.play(&d, 0);
            b
        };
        let flinched = (1..=300).filter(|&s| fight(s, "ITEM_KINGS_ROCK", "KING'S ROCK").log.iter().any(|l| l.contains("flinched"))).count();
        assert!((12..60).contains(&flinched), "about a tenth of 300: {flinched}");
        let b = fight(7, "ITEM_SHELL_BELL", "SHELL BELL");
        let dealt = 999 - b.mons[1].hp;
        let half = b.mons[0].stats[0] / 2;
        assert!(dealt > 0 && b.mons[0].hp == half + (dealt / 8).max(1), "{dealt} {} {:?}", b.mons[0].hp, b.log);
        assert!(b.log.iter().any(|l| l.contains("SHELL BELL")) && !b.log.iter().any(|l| l.contains('{')), "{:?}", b.log);
        assert_eq!(b.mons[0].held_item.as_deref(), Some("ITEM_SHELL_BELL"), "kept");
    }

    /// Held items part 5 (D-275), GetWhoStrikesFirst (battle_main.c 3423-3478): a slower QUICK CLAW holder (20) moves
    /// first when the turn's number (gRandomTurnNumber) is under 0xFFFF * 20 / 100, not above it; a faster MACHO BRACE
    /// holder at half its speed moves second. The engine draws the next turn's number at the turn's end.
    #[test]
    fn quick_claw_and_macho_brace_in_the_turn_order() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let first = |item: (&str, &str), side: usize, random_turn: u16| {
            let mut b = Battle::new(&d, 9);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Pikachu", 30, &["MOVE_THUNDER_SHOCK"], &all);
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_TAIL_WHIP"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            (b.mons[0].stats[3], b.mons[1].stats[3]) = (30, 20);
            b.mons[side].held_item = Some(item.0.into());
            b.mons[side].held_item_name = item.1.into();
            b.random_turn = random_turn;
            b.play(&d, 0).unwrap();
            let at = |who: &str| b.log.iter().position(|l| l.contains(who) && l.contains("used")).unwrap_or(usize::MAX);
            (at("RATTATA") < at("PIKACHU"), b.random_turn)
        };
        let claw = ("ITEM_QUICK_CLAW", "QUICK CLAW");
        assert_eq!(first(claw, 1, 0).0, true, "the claw's draw: the slower RATTATA first");
        assert_eq!(first(claw, 1, (0xFFFF_u32 * 20 / 100 - 1) as u16).0, true);
        assert_eq!(first(claw, 1, (0xFFFF_u32 * 20 / 100) as u16).0, false, "not under the line: PIKACHU first");
        assert_eq!(first(claw, 0, 0).0, false, "on the faster one it changes nothing");
        let brace = ("ITEM_MACHO_BRACE", "MACHO BRACE");
        assert_eq!(first(brace, 0, 0xFFFF).0, true, "PIKACHU at 15 against 20: RATTATA first");
        assert_eq!(first(brace, 1, 0xFFFF).0, false);
        let (_, next) = first(claw, 1, 0x1234);
        assert_ne!(next, 0x1234, "the turn's end drew the next number");
    }

    /// D-3 (design R-2-double-battles, B-3, B-4, B-8): four battlers play one turn. The actions go in FireRed's order
    /// (SetActionsAndBattlersTurnOrder, battle_main.c 3532-3640: every pair by GetWhoStrikesFirst, a higher priority first,
    /// then speed), the end of the turn walks the same four. The faints are handled after EVERY action (Cmd_end sets
    /// B_ACTION_TRY_FINISH, battle_script_commands.c 3802-3808; HandleAction_TryFinish, battle_main.c 4433-4440, runs
    /// HandleFaintedMonActions, battle_util.c 1144-1222): a place with nobody left is absent at once (Cmd_openpartyscreen,
    /// battle_script_commands.c 4647-4870), so a later move aimed at it goes to the other foe (battle_main.c 4028-4110); a place
    /// with a Pokemon left owes a replacement and the turn stops there. A side with both places empty and nobody left loses.
    #[test]
    fn double_turn_runs_in_firered_order() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let build = |speeds: [u16; 4], moves: [&str; 4], spare: bool| {
            // Battlers: 0 PIKACHU, 1 RATTATA (foe left), 2 PIDGEY, 3 SPEAROW (foe right).
            let party = |a: usize, b: usize| {
                let names = ["Pikachu", "Rattata", "Pidgey", "Spearow"];
                vec![mon(&d, names[a], 30, &[moves[a]], &all), mon(&d, names[b], 30, &[moves[b]], &all)]
            };
            let mut foes = party(1, 3);
            if spare {
                foes.push(mon(&d, "Rattata", 30, &["MOVE_POUND"], &all));
            }
            let mut b = Battle::from_double(&d, party(0, 2), foes, 11).unwrap();
            assert!(b.double && b.mons.len() == 4 && b.party_active == [0, 0, 1, 1]);
            for i in 0..4 {
                (b.mons[i].stats[0], b.mons[i].hp, b.mons[i].stats[3]) = (999, 999, speeds[i]);
            }
            b
        };
        let used = |b: &Battle| b.used.iter().map(|(_, who)| *who).collect::<Vec<usize>>();
        let go = |slot_target: [usize; 4]| -> [battle::DoubleAction; 4] {
            std::array::from_fn(|i| battle::DoubleAction::Move { slot: 0, target: Some(slot_target[i]) })
        };
        // Order: SPEAROW has QUICK ATTACK (priority +1) and is the slowest, so it goes first; then by speed.
        let mut b = build([40, 60, 80, 20], ["MOVE_POUND", "MOVE_POUND", "MOVE_POUND", "MOVE_QUICK_ATTACK"], false);
        b.play_double(&d, go([1, 0, 3, 2])).unwrap();
        assert_eq!(used(&b), vec![3, 2, 1, 0], "{:?}", b.log);
        assert_eq!(b.end_order, vec![3, 2, 1, 0], "the end of the turn walks the same four");
        assert!(b.winner.is_none() && b.mons.iter().all(|m| m.hp < 999), "each aimed at its own target: {:?}", b.log);

        // A chosen foe that faints first with nobody left for its place: PIKACHU (fastest) takes RATTATA down, the place is absent
        // at once, so PIDGEY's move aimed at RATTATA goes to SPEAROW; RATTATA does nothing, SPEAROW hits PIDGEY.
        let mut b = build([90, 10, 80, 5], ["MOVE_POUND"; 4], false);
        b.mons[1].hp = 1;
        b.play_double(&d, go([1, 0, 1, 2])).unwrap();
        assert_eq!(used(&b), vec![0, 2, 3], "{:?}", b.log);
        assert_eq!((b.mons[1].hp, b.mons[0].hp, b.mons[2].hp < 999, b.mons[3].hp < 999), (0, 999, true, true), "{:?}", b.log);
        assert_eq!(b.log.iter().filter(|l| l.contains("fainted!")).count(), 1, "{:?}", b.log);
        assert_eq!(b.absent, [false, true, false, false], "RATTATA's place is empty (nobody left to send in)");
        assert!(b.winner.is_none(), "the battle goes on two against one");

        // The next turn: the empty place does nothing; a move aimed at it (absent now) goes to the other foe, which takes the last HP: the
        // foe's side has both places empty and nobody left, so the player wins.
        b.mons[3].hp = 1;
        b.used.clear();
        let mut actions = go([1, 0, 1, 2]);
        actions[1] = battle::DoubleAction::Nothing;
        b.play_double(&d, actions).unwrap();
        assert_eq!((b.mons[3].hp, b.winner), (0, Some(0)), "{:?}", b.log);
        assert_eq!(used(&b), vec![0], "the turn ends when a side has lost: {:?}", b.log);

        // With a Pokemon left for the place the turn stops at the faint, which names the place; nobody is absent.
        let mut b = build([90, 10, 80, 5], ["MOVE_POUND"; 4], true);
        b.mons[1].hp = 1;
        let err = b.play_double(&d, go([1, 0, 1, 2])).unwrap_err();
        assert!(err.contains("[1] need a replacement"), "{err}");
        assert_eq!((b.replacement_owed, b.absent, used(&b)), ([false, true, false, false], [false; 4], vec![0]));
    }

    /// Both sides' replacements in a double battle, through the engine (B-8, battle_script_commands.c 4647-4870, battle_util.c 1144-1222):
    /// (1) the player picks the replacement for the fallen place: the turn stops with that place owed, the one on the field and the fallen
    /// one are refused, the pick comes in, the newcomer does not move this turn, and the turn runs on; (2) both of a side's places fall in
    /// one turn (a faint after each action): the first stops the turn, and so does the second, each filled in turn from the reserve, here
    /// the third and the fourth; (3) with one Pokemon in reserve the second place to fall is empty at once (absent) and the last one stands
    /// alone, the battle going on one against two, and the side loses when that one falls; (4) a trainer's replacement is the same call
    /// (`replace_double`) with the side's reserve, and its choice is `double_foe_replacement`'s.
    #[test]
    fn both_sides_replacements_two_faints_in_a_turn_and_the_last_one_alone() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        // Battlers: 0 and 2 the player's, 1 and 3 the foe's; the foe is faster and both of its places POUND the player's two.
        let build = |mine: usize, foes: usize| {
            let team = |names: &[&str], n: usize| (0..n).map(|i| mon(&d, names[i % names.len()], 30, &["MOVE_POUND"], &all)).collect::<Vec<_>>();
            let mut b = Battle::from_double(&d, team(&["Pikachu", "Pidgey"], mine), team(&["Rattata", "Spearow"], foes), 11).unwrap();
            for i in 0..4 {
                (b.mons[i].stats[0], b.mons[i].hp, b.mons[i].stats[3]) = (999, 999, if i % 2 == 1 { 90 } else { 10 });
            }
            b
        };
        let strike = |b: &mut Battle, who: [usize; 2]| {
            let actions: [battle::DoubleAction; 4] = std::array::from_fn(|i| match i {
                _ if b.absent[i] => battle::DoubleAction::Nothing,
                1 => battle::DoubleAction::Move { slot: 0, target: Some(who[0]) },
                3 => battle::DoubleAction::Move { slot: 0, target: Some(who[1]) },
                _ => battle::DoubleAction::Move { slot: 0, target: Some(1) },
            });
            b.play_double(&d, actions)
        };
        // (1) The player's choice.
        let mut b = build(3, 2);
        b.mons[0].hp = 1;
        let err = strike(&mut b, [0, 2]).unwrap_err();
        assert!(err.contains("[0] need a replacement"), "{err}");
        assert_eq!(b.replacement_owed, [true, false, false, false]);
        assert!(b.double_turn_waiting() && b.mons[0].hp == 0);
        for refused in [b.party_active[2], b.party_active[0]] {
            assert!(b.replace_double(&d, 0, refused, "Go!".into()).is_err(), "slot {refused} is out or down");
        }
        assert_eq!(b.reserve(0), vec![2]);
        b.replace_double(&d, 0, 2, "Go! PIKACHU!".into()).unwrap();
        assert_eq!((b.party_active[0], b.replacement_owed[0]), (2, false));
        b.resume_double(&d).unwrap();
        assert!(!b.double_turn_waiting() && b.winner.is_none(), "the turn ran on: {:?}", b.log);
        assert!(b.log.iter().any(|l| l.starts_with("Go! ")), "{:?}", b.log);
        // (2) Two places fall in one turn, and each is filled from the reserve in its turn (4 Pokemon: the third and fourth).
        let mut b = build(4, 2);
        (b.mons[0].hp, b.mons[2].hp) = (1, 1);
        let mut stops = Vec::new();
        let mut out = strike(&mut b, [0, 2]);
        for _ in 0..4 {
            let Err(e) = &out else { break };
            assert!(e.contains("need a replacement"), "{e}");
            let owed = b.battlers().find(|&i| b.replacement_owed[i]).expect("a place is owed");
            let slot = b.reserve(0)[0];
            stops.push((owed, slot));
            b.replace_double(&d, owed, slot, "Go!".into()).unwrap();
            out = b.resume_double(&d);
        }
        out.unwrap();
        let mut places: Vec<usize> = stops.iter().map(|s| s.0).collect();
        places.sort();
        assert_eq!(places, vec![0, 2], "each fall stops the turn, in the order they fell: {stops:?}");
        let mut now = [b.party_active[0], b.party_active[2]];
        now.sort();
        assert_eq!(now, [2, 3], "the third and the fourth came in: {:?}", b.party_active);
        assert!(b.winner.is_none() && !b.double_turn_waiting());
        // (3) One in reserve: the second place to fall is empty at once and the last stands alone; when it falls the side loses.
        let mut b = build(3, 2);
        (b.mons[0].hp, b.mons[2].hp) = (1, 1);
        let mut out = strike(&mut b, [0, 2]);
        while let Err(e) = &out {
            assert!(e.contains("need a replacement"), "{e}");
            let owed = b.battlers().find(|&i| b.replacement_owed[i]).unwrap();
            let slot = b.reserve(0)[0];
            b.replace_double(&d, owed, slot, "Go!".into()).unwrap();
            out = b.resume_double(&d);
        }
        out.unwrap();
        assert_eq!(b.absent.iter().filter(|&&a| a).count(), 1, "one place is empty, the other filled: {:?}", b.absent);
        assert!(b.winner.is_none(), "one against two goes on");
        let alone = b.battlers().find(|&i| i % 2 == 0 && !b.absent[i]).unwrap();
        b.mons[alone].hp = 1;
        b.used.clear();
        strike(&mut b, [alone, alone]).unwrap();
        assert_eq!(b.winner, Some(1), "the last one fell with nobody left: {:?}", b.log);
    }

    /// D-4 (design R-2-double-battles, B-5): a move that hits both foes (MOVE_TARGET_BOTH) runs its script once for each, rolling
    /// accuracy for each, and its damage is halved only when both of the target's side's places are occupied (pokemon.c 2552-2554,
    /// 2603-2605: CountAliveMonsInBattle(BATTLE_ALIVE_DEF_SIDE) == 2, which counts the places not absent, not the ones with HP).
    /// MOVE_TARGET_FOES_AND_ALLY (EARTHQUAKE) loops over the three others with jumpifnexttargetvalid and is never halved. A miss of
    /// either kind says "avoided the attack!" for each target (battle_script_commands.c 1094-1100). Under MODERN's formula any move
    /// that hits more than one target does 0.75 (Showdown sim/battle-actions.ts 1791-1795), and one that has a single target left none.
    /// The same battle's INTIMIDATE cuts both foes' ATTACK, not the partner's (battle_util.c 2219-2232, battle_script_commands.c 9174).
    #[test]
    fn spread_is_halved_only_with_both_foes_up() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        // Battlers: 0 RHYDON (the user), 1 and 3 the foes (the same kind, so the same stats), 2 the user's partner.
        let build = |modern: bool| {
            let party = |a: &str, b: &str| {
                vec![mon(&d, a, 50, &["MOVE_ROCK_SLIDE", "MOVE_EARTHQUAKE"], &all), mon(&d, b, 50, &["MOVE_ROCK_SLIDE", "MOVE_EARTHQUAKE"], &all)]
            };
            let mut b = Battle::from_double(&d, party("Rhydon", "Rattata"), party("Rattata", "Rattata"), 5).unwrap();
            b.modern_formula = modern;
            for m in &mut b.mons {
                (m.stats[0], m.hp, m.ability) = (999, 999, 0);
            }
            b
        };
        // One use of the move in `slot` by battler 0 at battler 1, every roll fixed: it hits, no critical hit, no extra effect, the highest damage.
        let run = |b: &mut Battle, slot: usize, hits: bool| {
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(hits)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]));
            let out = run_move_at(b, &all, 0, slot, false, Some(1));
            let _ = battle::untell();
            out.unwrap();
        };
        let lost = |b: &Battle, i: usize| 999 - b.mons[i].hp;
        let said = |b: &Battle, word: &str| b.log.iter().filter(|l| l.contains(word)).count();
        // Both foes in: ROCK SLIDE hits each once, with one "used" line and one PP, and each takes the halved damage.
        let mut b = build(false);
        let pp = b.mons[0].pp[0];
        run(&mut b, 0, true);
        let (halved, other) = (lost(&b, 1), lost(&b, 3));
        assert!(halved > 0 && halved == other, "both foes took the same: {halved} {other}: {:?}", b.log);
        assert_eq!((said(&b, "ROCK SLIDE"), b.mons[0].pp[0]), (1, pp - 1), "{:?}", b.log);
        assert_eq!((lost(&b, 0), lost(&b, 2)), (0, 0), "the partners are not hit");
        // One foe's place empty (absent): the one left takes the whole damage, about twice.
        let mut b = build(false);
        (b.mons[3].hp, b.absent[3]) = (0, true);
        run(&mut b, 0, true);
        let whole = lost(&b, 1);
        assert!(halved < whole && halved * 2 + 2 >= whole && halved * 2 <= whole + 8, "halved {halved}, whole {whole}");
        // A foe with no HP left whose place is not yet absent (it fainted in this action; HandleFaintedMonActions comes after it) still
        // counts: the other is halved, and the move does not go on to a foe with no HP.
        let mut b = build(false);
        b.mons[3].hp = 0;
        run(&mut b, 0, true);
        assert_eq!((lost(&b, 1), lost(&b, 3)), (halved, 999), "{:?}", b.log);
        // EARTHQUAKE hits all three others and is not halved, with both foes in or one: the same on the foe in front.
        let mut b = build(false);
        run(&mut b, 1, true);
        let (front, back, partner) = (lost(&b, 1), lost(&b, 3), lost(&b, 2));
        assert!(front > whole && front == back && front == partner, "{front} {back} {partner}: {:?}", b.log);
        let mut b = build(false);
        (b.mons[3].hp, b.absent[3]) = (0, true);
        run(&mut b, 1, true);
        assert_eq!((lost(&b, 1), lost(&b, 2)), (front, front), "one foe left: still the whole damage, partner too");
        // A miss says "avoided" for each target: two for ROCK SLIDE, three for EARTHQUAKE; nobody is hurt.
        let mut b = build(false);
        run(&mut b, 0, false);
        assert_eq!((said(&b, "avoided"), (1..4).map(|i| lost(&b, i)).sum::<u16>()), (2, 0), "{:?}", b.log);
        let mut b = build(false);
        // (EARTHQUAKE's accuracy is 100, which a told miss of 100 does not beat: its user's accuracy stage goes to the bottom.)
        b.mons[0].stages[5] = 0;
        run(&mut b, 1, false);
        assert_eq!((said(&b, "avoided"), (1..4).map(|i| lost(&b, i)).sum::<u16>()), (3, 0), "{:?}", b.log);
        // MODERN's formula: 0.75 for each of two foes, and for EARTHQUAKE's three; a single target left (the other foe and the partner
        // gone) takes the whole. FireRed's own halving is not applied on top.
        let near = |a: u16, b: u16| a.abs_diff(b) <= 8;
        let mut b = build(true);
        run(&mut b, 0, true);
        let (m_both, m_other) = (lost(&b, 1), lost(&b, 3));
        let mut b = build(true);
        (b.mons[3].hp, b.absent[3]) = (0, true);
        run(&mut b, 0, true);
        let m_whole = lost(&b, 1);
        assert!(m_both == m_other && near(m_both * 4, m_whole * 3), "modern ROCK SLIDE: both {m_both}, alone {m_whole}");
        let mut b = build(true);
        run(&mut b, 1, true);
        let m_quake = lost(&b, 1);
        let mut b = build(true);
        for i in [2, 3] {
            (b.mons[i].hp, b.absent[i]) = (0, true);
        }
        run(&mut b, 1, true);
        let m_quake_alone = lost(&b, 1);
        assert!(near(m_quake * 4, m_quake_alone * 3) && m_quake < m_quake_alone, "modern EARTHQUAKE: three {m_quake}, alone {m_quake_alone}");
        // INTIMIDATE at the start of a double: the holder cuts each foe's ATTACK, and only the foes'.
        let mut b = build(false);
        b.mons[0].ability = 22;
        battle_start(&mut b, &all).unwrap();
        assert_eq!(b.mons.iter().map(|m| m.stages[0]).collect::<Vec<_>>(), vec![6, 5, 6, 5], "{:?}", b.log);
        assert_eq!(said(&b, "cuts"), 2, "{:?}", b.log);
    }

    /// D-5 (design R-2-double-battles, B-6): FOLLOW ME on the player's right side draws BOTH foes' single-target moves to its user
    /// for the turn (Cmd_setforcedtarget, battle_script_commands.c 8702-8707; HandleAction_UseMove, battle_main.c 4026-4033: only
    /// MOVE_TARGET_SELECTED moves, and not the user's own side's), and the timer is gone the next turn (TurnValuesCleanUp, 3653).
    /// HELPING HAND (8779-8795) makes the partner's move's damage 1.5 times (1219-1220) and fails with the partner's place empty.
    /// LIGHTNING ROD (battle_main.c 4034-4090; 888-894) draws an ELECTRIC move aimed at the other foe to its holder, which says it
    /// "took the attack".
    #[test]
    fn follow_me_draws_both_foes_moves() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        // Battlers: 0 PIKACHU and 2 PIDGEY (the player's), 1 RATTATA and 3 SPEAROW (the foes). `second` is battler 2's two moves.
        let build = |first: &str, second: [&str; 2]| {
            let player = vec![mon(&d, "Pikachu", 30, &[first, "MOVE_POUND"], &all), mon(&d, "Pidgey", 30, &second, &all)];
            let foes = vec![mon(&d, "Rattata", 30, &["MOVE_POUND"], &all), mon(&d, "Spearow", 30, &["MOVE_POUND"], &all)];
            let mut b = Battle::from_double(&d, player, foes, 21).unwrap();
            for (i, speed) in [40, 60, 80, 20].into_iter().enumerate() {
                (b.mons[i].stats[0], b.mons[i].hp, b.mons[i].stats[3], b.mons[i].ability) = (999, 999, speed, 0);
            }
            b
        };
        let act = |slot: usize, target: usize| battle::DoubleAction::Move { slot, target: Some(target) };
        let fixed = || {
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(true)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]));
        };
        let lost = |b: &Battle, i: usize| 999 - b.mons[i].hp;
        let said = |b: &Battle, word: &str| b.log.iter().filter(|l| l.contains(word)).count();
        // Turn 1: PIDGEY uses FOLLOW ME (priority +3, first); both foes aim POUND at PIKACHU and hit PIDGEY; PIKACHU's own POUND at
        // RATTATA is not drawn. Turn 2: no FOLLOW ME, the same aims land where they were aimed.
        fixed();
        let mut b = build("MOVE_POUND", ["MOVE_FOLLOW_ME", "MOVE_POUND"]);
        b.play_double(&d, [act(0, 1), act(0, 0), act(0, 0), act(0, 0)]).unwrap();
        assert_eq!(said(&b, "became the center of attention"), 1, "{:?}", b.log);
        assert_eq!((lost(&b, 0), lost(&b, 1) > 0, lost(&b, 3)), (0, true, 0), "{:?}", b.log);
        assert!(lost(&b, 2) > 0 && said(&b, "RATTATA used POUND") == 1 && said(&b, "SPEAROW used POUND") == 1, "both foes hit PIDGEY: {:?}", b.log);
        assert_eq!(b.follow_me, [Some(2), None], "the timer is the player side's, for the turn");
        let before = lost(&b, 2);
        b.play_double(&d, [act(0, 1), act(0, 0), act(1, 3), act(0, 0)]).unwrap();
        assert_eq!(b.follow_me, [None, None], "gone with the turn (TurnValuesCleanUp)");
        assert!(lost(&b, 0) > 0 && lost(&b, 2) == before, "the foes' POUNDs land on PIKACHU now: {:?}", b.log);
        let _ = battle::untell();

        // HELPING HAND: PIKACHU's (+5) goes first; PIDGEY's POUND at RATTATA does about 1.5 times what it does without it, and
        // the partner's place empty fails it.
        let pound_at_rattata = |helped: bool| {
            fixed();
            // Without it PIKACHU uses TAIL WHIP on SPEAROW (no damage, and RATTATA's defense is not touched).
            let mut b = build(if helped { "MOVE_HELPING_HAND" } else { "MOVE_TAIL_WHIP" }, ["MOVE_POUND", "MOVE_POUND"]);
            b.play_double(&d, [act(0, if helped { 2 } else { 3 }), act(0, 0), act(0, 1), act(0, 2)]).unwrap();
            let _ = battle::untell();
            (lost(&b, 1), b)
        };
        let ((plain, _), (helped, hb)) = (pound_at_rattata(false), pound_at_rattata(true));
        assert!(plain > 0 && helped.abs_diff(plain * 3 / 2) <= 3 && helped > plain, "plain {plain}, helped {helped}: {:?}", hb.log);
        assert!(said(&hb, "help") >= 1, "{:?}", hb.log);
        fixed();
        let mut b = build("MOVE_HELPING_HAND", ["MOVE_POUND", "MOVE_POUND"]);
        (b.mons[2].hp, b.absent[2]) = (0, true);
        b.play_double(&d, [act(0, 2), act(0, 0), battle::DoubleAction::Nothing, act(0, 0)]).unwrap();
        let _ = battle::untell();
        assert!(said(&b, "But it failed!") >= 1 && b.helping_hand == [false; 4], "{:?}", b.log);

        // LIGHTNING ROD on SPEAROW: PIKACHU's THUNDER SHOCK aimed at RATTATA goes to SPEAROW, which says it took the attack.
        fixed();
        let mut b = build("MOVE_THUNDER_SHOCK", ["MOVE_POUND", "MOVE_POUND"]);
        b.mons[3].ability = 31;
        b.play_double(&d, [act(0, 1), act(0, 0), act(0, 0), act(0, 0)]).unwrap();
        let _ = battle::untell();
        assert!(lost(&b, 3) > 0 && lost(&b, 1) == 0, "{:?}", b.log);
        assert_eq!(said(&b, "took the attack"), 1, "{:?}", b.log);
    }

    /// Held items part 5 (D-275), Cmd_getexp in a battle the engine plays: with an EXP SHARE on the bench, the one in
    /// battle gets half the yield and the holders' half is kept for the field; with none, the one in battle gets it
    /// all. MACHO BRACE doubles its effort values.
    #[test]
    fn exp_share_on_the_bench_halves_the_one_in_battle() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let win = |bench_shares: u32, item: Option<(&str, &str)>| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Pikachu", 30, &["MOVE_THUNDER_SHOCK"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].hp = 1;
            b.bench_exp_shares = bench_shares;
            if let Some((id, name)) = item {
                b.mons[0].held_item = Some(id.into());
                b.mons[0].held_item_name = name.into();
            }
            let (exp, evs) = (b.mons[0].experience, b.mons[0].evs);
            b.play(&d, 0).unwrap();
            assert_eq!(b.winner, Some(0), "{:?}", b.log);
            (b.mons[0].experience - exp, b.exp_share, b.exp_share_holder, b.exp_items, b.mons[0].evs[3] - evs[3])
        };
        let calculated = d.species.iter().find(|s| s.name == "Pidgey").unwrap().exp_yield * 20 / 7;
        assert_eq!(win(0, None), (calculated, calculated, 0, true, 1), "no EXP SHARE: all of it; PIDGEY's 1 Speed EV");
        assert_eq!(win(1, None), (calculated / 2, calculated / 2, calculated / 2, true, 1), "a holder on the bench: half each");
        let (gain, _, holders, _, _) = win(1, Some(("ITEM_EXP_SHARE", "EXP. SHARE")));
        assert_eq!((gain, holders), (calculated / 2 + calculated / 4, calculated / 4), "it holds one too: its share and a holder's");
        assert_eq!(win(0, Some(("ITEM_MACHO_BRACE", "MACHO BRACE"))).4, 2, "MACHO BRACE: 2 Speed EVs");
    }

    /// Held items part 5 (D-275), CHOICE BAND's lock: the move its holder uses first is the only one it may choose
    /// (MOVEEND_CHOICE_MOVE), the others refused with sText_ItemAllowsOnlyYMove (TrySetCantSelectMoveBattleScript) and
    /// ruled out for STRUGGLE's question (CheckMoveLimitations); a send-in ends it, and so does forgetting the move.
    /// Without the band, nothing is held.
    #[test]
    fn choice_band_holds_its_holder_to_one_move() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let fight = |item: Option<(&str, &str)>| {
            let mut b = Battle::new(&d, 5);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Pikachu", 40, &["MOVE_QUICK_ATTACK", "MOVE_TAIL_WHIP"], &all);
            b.mons[1] = mon(&d, "Rattata", 10, &["MOVE_TAIL_WHIP"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            if let Some((id, name)) = item {
                b.mons[0].held_item = Some(id.into());
                b.mons[0].held_item_name = name.into();
            }
            b.play(&d, 0).unwrap();
            let refused = b.play(&d, 1).err();
            (b, refused)
        };
        let (mut b, refused) = fight(Some(("ITEM_CHOICE_BAND", "CHOICE BAND")));
        assert_eq!(b.choiced_move[0].as_deref(), Some("MOVE_QUICK_ATTACK"));
        assert_eq!(refused.as_deref(), Some("CHOICE BAND's effect allows only QUICK ATTACK to be used!"));
        assert!(b.is_limited(0, 1) && !b.is_limited(0, 0));
        // Forgetting the move it is held to ends the hold (VARIOUS_UPDATE_CHOICE_MOVE_ON_LVL_UP).
        let mut learned = b.clone();
        learned.mons[0].moves[0] = "MOVE_THUNDER_SHOCK".into();
        learned.update_choice_after_learning(0);
        assert_eq!(learned.choiced_move[0], None);
        // A send-in ends it.
        let again = b.mons[0].clone();
        b.send_in(&d, 0, again).unwrap();
        assert_eq!(b.choiced_move[0], None);
        // No band: both moves, nothing held.
        let (b, refused) = fight(None);
        assert_eq!((b.choiced_move[0].as_deref(), refused), (None, None));
    }

    /// D-275 hooks on switching in: a WHITE HERB holder that comes in with a lowered stage (as BATON PASS will pass
    /// one) has it put back by BattleScript_WhiteHerbEnd2, with its line; the herb is gone.
    #[test]
    fn white_herb_on_switching_in() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 2);
        b.flags = 3;
        b.mons[0] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
        b.mons[0].stages[1] = 4;
        b.mons[0].held_item = Some("ITEM_WHITE_HERB".into());
        b.mons[0].held_item_name = "WHITE HERB".into();
        switch_in_effects(&mut b, &all, 0).unwrap();
        assert_eq!(b.mons[0].stages[1], 6, "{:?}", b.log);
        assert_eq!(b.used_held_item[0].as_deref(), Some("ITEM_WHITE_HERB"));
        assert!(b.log.iter().any(|l| l.contains("WHITE HERB")) && !b.log.iter().any(|l| l.contains('{')), "{:?}", b.log);
    }

    /// D-275 hooks: what each held item's own script (the ones engine_items.rs hands back) can reach that the
    /// engine has not built. Run with --nocapture to read the list; it fails only on a script name not in the data.
    #[test]
    fn what_the_item_scripts_need() {
        let (_, all) = data();
        let src = include_str!("engine_items.rs");
        let mut labels: Vec<&str> = src.match_indices("BattleScript_").map(|(i, _)| &src[i..]).map(|s| &s[..s.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(s.len())]).collect();
        labels.sort_unstable();
        labels.dedup();
        let mut gaps = std::collections::BTreeMap::<String, Vec<&str>>::new();
        for l in &labels {
            let m = missing_from(&all, l, BUILT);
            assert!(m != ["no script"], "{l}: not in battle_all.json");
            for what in m {
                gaps.entry(what).or_default().push(l);
            }
        }
        println!("{} item scripts; not built:", labels.len());
        for (what, by) in &gaps {
            println!("  {what}: {}", by.len());
        }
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
        let _ = DATA.set(Some(all.clone()));
        let mut seen = false;
        for seed in 1..400 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            // A foe that survives the BITE (a fainted foe gets no flinch), and BITE first.
            b.mons[0] = mon(&d, "Charmander", 20, &["MOVE_BITE"], &all);
            b.mons[1] = mon(&d, "Rattata", 40, &["MOVE_TACKLE"], &all);
            b.mons[0].stats[3] = 999; // Speed
            b.mons[1].ability = 0; // RATTATA's RUN AWAY / GUTS are not built whole yet (D-222's gate)
            b.play(&d, 0).unwrap();
            if b.log.iter().any(|l| l.ends_with("flinched!")) {
                assert!(!b.log.iter().any(|l| l.contains("used TACKLE")), "{:?}", b.log);
                assert_eq!(b.mons[1].status2 & (1 << 3), 0, "a flinch is used up");
                seen = true;
                break;
            }
        }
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

    /// M3: FireRed's stat lines: a fall, "won't go lower!" at the floor (the move then counts as missed), a
    /// rise and "won't go higher!", and CLEAR BODY's line, said in FireRed's words.
    #[test]
    fn stat_changes_say_firered_s_lines() {
        let (d, all) = data();
        let hit = |moves: &[&str], prep: &dyn Fn(&mut Battle), done: &dyn Fn(&Battle) -> bool| {
            first_seed(
                &d,
                &all,
                |b| {
                    b.mons[0] = mon(&d, "Squirtle", 14, moves, &all);
                    b.mons[1] = mon(&d, "Pidgey", 13, &["MOVE_TACKLE"], &all);
                    prep(b);
                },
                |b, _| done(b),
                true,
            )
        };
        let said = |b: &Battle, s: &str| b.log.iter().any(|l| l.ends_with(s));
        let b = hit(&["MOVE_GROWL"], &|_| {}, &|b| b.mons[1].stages[0] == 5);
        assert!(said(&b, " PIDGEY's ATTACK fell!"), "{:?}", b.log);
        // At the floor: the line, no change, and a seed where GROWL hit says it (one that missed says so).
        let b = hit(&["MOVE_GROWL"], &|b| b.mons[1].stages[0] = 0, &|b| !b.log.iter().any(|l| l.contains("missed")));
        assert_eq!(b.mons[1].stages[0], 0);
        assert!(said(&b, " PIDGEY's ATTACK won't go lower!"), "{:?}", b.log);
        let b = hit(&["MOVE_HARDEN"], &|_| {}, &|_| true);
        assert_eq!(b.mons[0].stages[1], 7);
        assert!(said(&b, "SQUIRTLE's DEFENSE rose!"), "{:?}", b.log);
        let b = hit(&["MOVE_HARDEN"], &|b| b.mons[0].stages[1] = 12, &|_| true);
        assert_eq!(b.mons[0].stages[1], 12);
        assert!(said(&b, "SQUIRTLE's DEFENSE won't go higher!"), "{:?}", b.log);
        // CLEAR BODY (29) stops GROWL with its own line.
        let b = first_seed(
            &d,
            &all,
            |b| {
                b.mons[0] = mon(&d, "Squirtle", 14, &["MOVE_GROWL"], &all);
                b.mons[1] = mon(&d, "Pidgey", 13, &["MOVE_TACKLE"], &all);
                b.mons[1].ability = 29;
            },
            |b, _| !b.log.iter().any(|l| l.contains("missed")),
            true,
        );
        assert_eq!(b.mons[1].stages[0], 6);
        assert!(b.log.iter().any(|l| l.contains("CLEAR BODY") && !l.contains('{')), "{:?}", b.log);
        // BUBBLE's added SPEED drop, in FireRed's words.
        let b = first_seed(
            &d,
            &all,
            |b| {
                b.mons[0] = mon(&d, "Squirtle", 14, &["MOVE_BUBBLE"], &all);
                b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_TACKLE"], &all);
            },
            |b, _| b.mons[1].stages[2] == 5,
            true,
        );
        assert!(b.log.iter().any(|l| l.ends_with(" PIDGEY's SPEED fell!")), "{:?}", b.log);
    }

    /// M3: multi-hit moves. DOUBLE KICK hits twice and FURY ATTACK two to five times (three in eight each for two
    /// and three, one in eight each for four and five), each hit with its own critical roll and damage roll, then
    /// "Hit N time(s)!"; a fainted target ends the hits; a target the move cannot touch takes none.
    #[test]
    fn multi_hit_moves_hit_as_often_as_firered_says() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_DOUBLE_KICK") && runs_today(&all, "MOVE_FURY_ATTACK"));
        let hits_line = |b: &Battle| b.log.iter().find_map(|l| l.strip_prefix("Hit ")?.strip_suffix(" time(s)!")?.parse::<u32>().ok());
        let mut seen = [0u32; 6];
        for seed in 1..400 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_FURY_ATTACK"], &all);
            b.mons[1] = mon(&d, "Pidgey", 60, &["MOVE_TACKLE"], &all);
            b.log.clear();
            let calls = b.rng.calls;
            let out = run_move(&mut b, &all, 0, 0).unwrap();
            if !out.hit {
                assert_eq!(hits_line(&b), None, "{:?}", b.log);
                continue;
            }
            let n = hits_line(&b).unwrap_or_else(|| panic!("{:?}", b.log));
            assert!((2..=5).contains(&n), "{n}");
            seen[n as usize] += 1;
            // Accuracy, the count (one draw, or a second when the first is 2 or 3: four or five need it, two or
            // three may come from either), a critical and a damage roll each hit, then the added-effect chance.
            let count_draws = b.rng.calls - calls - (1 + 2 * n + 1);
            assert!(count_draws == 2 || (count_draws == 1 && n <= 3), "seed {seed}: {count_draws} {:?}", b.log);
        }
        assert!(seen[2] > seen[4] && seen[3] > seen[5] && seen[4] > 0 && seen[5] > 0, "{seen:?}");
        // DOUBLE KICK: twice, or once when the first hit knocks the target out.
        let b = first_seed(
            &d,
            &all,
            |b| {
                b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_DOUBLE_KICK"], &all);
                b.mons[1] = mon(&d, "Pidgey", 60, &["MOVE_TACKLE"], &all);
            },
            |_, out| out.hit,
            true,
        );
        assert_eq!(hits_line(&b), Some(2), "{:?}", b.log);
        let b = first_seed(
            &d,
            &all,
            |b| {
                b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_DOUBLE_KICK"], &all);
                b.mons[1] = mon(&d, "Pidgey", 5, &["MOVE_TACKLE"], &all);
                b.mons[1].hp = 1;
            },
            |_, out| out.hit,
            true,
        );
        assert_eq!((hits_line(&b), b.mons[1].hp), (Some(1), 0), "{:?}", b.log);
        // A Ghost takes no hits from a FIGHTING move: "It doesn't affect", no count.
        let b = first_seed(
            &d,
            &all,
            |b| {
                b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_DOUBLE_KICK"], &all);
                b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
                b.mons[1].types = [7, 7];
            },
            |b, _| !b.log.iter().any(|l| l.contains("missed")),
            true,
        );
        assert_eq!(hits_line(&b), None, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.starts_with("It doesn't affect")), "{:?}", b.log);
        assert_eq!(b.mons[1].hp, b.mons[1].stats[0]);
    }

    /// Review finding 1: FURY ATTACK's draws written out by hand: accuracy, the count, then a critical and a
    /// damage roll each hit, then the added-effect chance; the HP and the line follow from them. One seed each for
    /// two and five hits.
    #[test]
    fn fury_attack_draws_in_firered_s_order() {
        let (d, all) = data();
        let mv = move_of(&all, "MOVE_FURY_ATTACK").unwrap();
        let setup = |seed: u32| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_FURY_ATTACK"], &all);
            b.mons[1] = mon(&d, "Pidgey", 60, &["MOVE_TACKLE"], &all);
            b
        };
        // By hand, on a copy of the random numbers.
        let by_hand = |b: &Battle| {
            let mut rng = b.rng.clone();
            if u32::from(rng.next() % 100 + 1) > u32::from(mv.accuracy) {
                return None;
            }
            let first = rng.next() & 3;
            let n = if first > 1 { (rng.next() & 3) + 2 } else { first + 2 };
            let mut hp = b.mons[1].hp;
            for _ in 0..n {
                let critical = rng.next() % 16 == 0;
                let (base, _) = battle::typed_damage_as(&b.mons[0], &b.mons[1], mv.power, mv.move_type, critical, true);
                let random = 100 - u32::from(rng.next() % 16);
                hp = hp.saturating_sub((base * random / 100).max(1) as u16);
            }
            rng.next(); // seteffectwithchance
            Some((n, hp, rng.calls))
        };
        let mut found = [false; 6];
        for seed in 1..2000 {
            let mut b = setup(seed);
            let Some((n, hp, calls)) = by_hand(&b) else { continue };
            if found[n as usize] || !(n == 2 || n == 5) {
                continue;
            }
            found[n as usize] = true;
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!((b.mons[1].hp, b.rng.calls), (hp, calls), "seed {seed}, {n} hits: {:?}", b.log);
            assert!(b.log.contains(&format!("Hit {n} time(s)!")), "{:?}", b.log);
        }
        assert!(found[2] && found[5]);
    }

    /// Review finding 3: a flag the engine does not know stops the move, named; the ones it keeps are listed.
    #[test]
    fn unknown_flags_are_named_not_ignored() {
        assert_eq!(flag_target("orbyte", "gMoveResultFlags", "MOVE_RESULT_FAILED"), Some(u32::from(FAILED)));
        assert!(flag_target("orword", "gHitMarker", "HITMARKER_IGNORE_SUBSTITUTE | HITMARKER_PASSIVE_DAMAGE").is_some());
        assert_eq!(flag_target("orword", "gHitMarker", "HITMARKER_SOMETHING_NEW"), None);
        assert_eq!(flag_target("orbyte", "gBattleOutcome", "B_OUTCOME_WON"), None);
        assert!(!args_built("orword", &["gStatuses3".into(), "STATUS3_ROOTED".into()]));
    }

    /// M3: a status move's checks come before its accuracy roll, each with FireRed's line, and one that stops the
    /// move draws nothing (M4 note 7: today's rules roll the accuracy first).
    #[test]
    fn status_moves_say_why_they_fail_without_a_draw() {
        let (d, all) = data();
        let try_it = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 5);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 14, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 13, &["MOVE_GROWL"], &all);
            prep(&mut b);
            b.log.clear();
            let calls = b.rng.calls;
            run_move(&mut b, &all, 0, 0).unwrap();
            assert!(b.log.iter().all(|l| !l.contains('{')), "{:?}", b.log);
            (b.log.last().cloned().unwrap_or_default(), b.rng.calls - calls, b)
        };
        let cases: [(&str, &dyn Fn(&mut Battle), &str); 9] = [
            ("MOVE_THUNDER_WAVE", &|b| b.mons[1].status = 1 << 6, " PIDGEY is already paralyzed!"),
            ("MOVE_THUNDER_WAVE", &|b| b.mons[1].types = [4, 4], "It doesn't affect"),
            ("MOVE_THUNDER_WAVE", &|b| b.mons[1].ability = 7, "'s LIMBER prevents paralysis!"),
            ("MOVE_SING", &|b| b.mons[1].ability = 15, " PIDGEY stayed awake using its INSOMNIA!"),
            ("MOVE_SING", &|b| b.mons[1].ability = 72, " PIDGEY stayed awake using its VITAL SPIRIT!"),
            ("MOVE_SING", &|b| b.mons[1].status = 2, " PIDGEY is already asleep!"),
            ("MOVE_SUPERSONIC", &|b| b.mons[1].ability = 20, "'s OWN TEMPO prevents confusion!"),
            ("MOVE_POISON_POWDER", &|b| b.mons[1].types = [3, 3], "It doesn't affect"),
            ("MOVE_TOXIC", &|b| b.mons[1].status = 1 << 3, " PIDGEY is already poisoned."),
        ];
        for (m, prep, said) in cases {
            let (last, draws, _) = try_it(m, prep);
            assert!(last.contains(said), "{m}: {last}");
            assert_eq!(draws, 0, "{m}: {last}");
        }
        // SAFEGUARD stops it after the accuracy roll, with its line; on a hit the status comes with its line.
        let (last, draws, _) = try_it("MOVE_SPORE", &|b| b.safeguard_turns[1] = 5);
        assert_eq!((last.as_str(), draws), ("Foe PIDGEY's party is protected by SAFEGUARD!", 1));
        let (last, _, b) = try_it("MOVE_SPORE", &|_| {});
        assert!((2..=5).contains(&(b.mons[1].status & 7)) && last == "Foe PIDGEY fell asleep!", "{last}");
        let (last, _, b) = try_it("MOVE_TOXIC", &|_| {});
        if b.mons[1].status != 0 {
            assert_eq!((b.mons[1].status, last.as_str()), (1 << 7, "Foe PIDGEY is badly poisoned!"));
        }
    }

    /// M3: recoil and healing in FireRed's words: TAKE DOWN a quarter and DOUBLE-EDGE a third of what the hit took
    /// (at least 1), none with ROCK HEAD; RECOVER half the most HP, or "HP is full!"; a recoil that knocks the user
    /// out ends the battle for the other side.
    #[test]
    fn recoil_and_healing_follow_firered() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_TAKE_DOWN") && runs_today(&all, "MOVE_DOUBLE_EDGE"));
        for (m, share) in [("MOVE_TAKE_DOWN", 4), ("MOVE_DOUBLE_EDGE", 3)] {
            for rock_head in [false, true] {
                let b = first_seed(
                    &d,
                    &all,
                    |b| {
                        b.mons[0] = mon(&d, "Bulbasaur", 30, &[m], &all);
                        b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_TACKLE"], &all);
                        if rock_head {
                            b.mons[0].ability = 69;
                        }
                    },
                    |_, out| out.hit,
                    true,
                );
                let dealt = b.mons[1].stats[0] - b.mons[1].hp;
                let recoil = if rock_head { 0 } else { (dealt / share).max(1) };
                assert_eq!(b.mons[0].stats[0] - b.mons[0].hp, recoil, "{m} {rock_head}: {:?}", b.log);
                assert_eq!(b.log.iter().any(|l| l == "BULBASAUR is hit with recoil!"), !rock_head, "{:?}", b.log);
            }
        }
        // RECOVER: half back, never past the most; at full HP, its line and nothing else.
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_RECOVER"], &all);
        let max = b.mons[0].stats[0];
        b.mons[0].hp = 3;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[0].hp, 3 + max / 2);
        assert_eq!(b.log.last().map(String::as_str), Some("BULBASAUR regained health!"));
        b.mons[0].hp = max - 1;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[0].hp, max);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.last().map(String::as_str), Some("BULBASAUR's HP is full!"));
        // A recoil that knocks the user out: the battle ends for the foe.
        let _ = DATA.set(Some(all.clone()));
        let mut d2 = d.clone();
        d2.moves.insert("MOVE_TAKE_DOWN".into(), move_of(&all, "MOVE_TAKE_DOWN").unwrap());
        let mut done = false;
        for seed in 1..200 {
            let mut b = Battle::new(&d2, seed);
            b.flags = 3;
            b.mons[0] = mon(&d2, "Bulbasaur", 30, &["MOVE_TAKE_DOWN"], &all);
            b.mons[1] = mon(&d2, "Pidgey", 40, &["MOVE_GROWL"], &all);
            b.mons[0].hp = 1;
            b.mons[0].stats[3] = 999;
            b.play(&d2, 0).unwrap();
            if b.mons[0].hp == 0 {
                assert_eq!(b.winner, Some(1), "{:?}", b.log);
                assert!(!b.log.iter().any(|l| l.contains("used GROWL")), "{:?}", b.log);
                done = true;
                break;
            }
        }
        assert!(done, "TAKE DOWN never hit");
    }

    /// battle-error-never-stops: the moves the engine cannot play yet (a command or branch not built: `run_move_at` answers an error). Each is used once
    /// in a single battle and once in a double battle against a plain target (BULBASAUR and PIDGEY, a foe that only GROWLs); the list is what the
    /// engine returns today, and the test fails when a move joins it (a new error is a move the game stops on, which the battle screen now turns into
    /// "But it failed!"). A move that leaves the list is good news: remove it from KNOWN.
    const KNOWN_ERRORS: &[&str] = &[];

    /// Every move of FireRed's 354 and the 182 added ones, played once in a single and once in a double battle: the moves that answer an error.
    fn census_of_errors(only: Option<&str>, own: Option<BattleData>) -> Vec<String> {
        let (d, mut all) = data();
        match own {
            Some(own) => all = own, // a test's own data (a script broken on purpose); never the process's shared copy
            None => {
                let _ = DATA.set(Some(all.clone()));
            }
        }
        let run = |d: &battle::Data, all: &BattleData, m: &str, double: bool| -> Option<String> {
            let mut d = d.clone();
            d.moves.insert(m.to_string(), move_of(all, m).ok()?);
            d.moves.insert("MOVE_GROWL".to_string(), move_of(all, "MOVE_GROWL").unwrap());
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if double {
                    let party = |a: &str, b: &str, mv: &str| vec![mon(&d, a, 30, &[mv], all), mon(&d, b, 30, &[mv], all)];
                    let mut b = Battle::from_double(&d, party("Bulbasaur", "Pikachu", m), party("Pidgey", "Rattata", "MOVE_GROWL"), 5).unwrap();
                    b.split = battle::category(m).is_some();
                    // A foe with PRESSURE on each place: the PP count for a move at many (battle_script_commands.c 1130-1138) is on the census too.
                    (b.mons[1].ability, b.mons[3].ability) = (46, 46);
                    run_move_at(&mut b, all, 0, 0, false, Some(1)).err()
                } else {
                    let (mut b, _) = engine_battle(&d, all, 5, &[m], &["MOVE_GROWL"]);
                    b.split = battle::category(m).is_some();
                    b.mons[1].ability = 46;
                    run_move(&mut b, all, 0, 0).err()
                }
            }));
            match result {
                Ok(e) => e,
                Err(_) => Some("panicked".to_string()),
            }
        };
        let mut found: Vec<String> = Vec::new();
        let mut moves: Vec<String> = all.moves.keys().filter(|m| m.starts_with("MOVE_") && *m != "MOVE_NONE" && only.is_none_or(|o| o == m.as_str())).cloned().collect();
        moves.sort();
        let fr = moves.len();
        for m in &moves {
            for double in [false, true] {
                if let Some(e) = run(&d, &all, m, double) {
                    found.push(format!("{m} ({}): {e}", if double { "double" } else { "single" }));
                }
            }
        }
        if only.is_some() {
            return found; // one move of FireRed's, for the census's own test (W10)
        }
        set_modern(true);
        let (dm, allm) = (d.with_modern_numbers().unwrap(), all.with_modern_numbers().unwrap());
        let mut added: Vec<String> = battle::modern_table()["added_moves"].as_object().unwrap().keys().cloned().collect();
        added.sort();
        assert!(fr >= 354 && added.len() >= 182, "the census must see FireRed's 354 and the 182 added moves: {fr} and {}", added.len());
        for m in &added {
            for double in [false, true] {
                if let Some(e) = run(&dm, &allm, m, double) {
                    found.push(format!("{m} ({}): {e}", if double { "double" } else { "single" }));
                }
            }
        }
        set_modern(false);
        found
    }

    #[test]
    fn the_moves_that_answer_an_error_are_the_known_ones() {
        let found = census_of_errors(None, None);
        let names: std::collections::BTreeSet<String> = found.iter().map(|l| l.split(' ').next().unwrap().to_string()).collect();
        let new: Vec<&String> = names.iter().filter(|n| !KNOWN_ERRORS.contains(&n.as_str())).collect();
        eprintln!("moves with an error: {}
{}", names.len(), found.join("
"));
        assert!(new.is_empty(), "{} moves answer an error and are not in KNOWN_ERRORS: {new:#?}", new.len());
    }

    /// W10 (the error census's two cases): POUND, as FireRed's script has it, answers no error (the census says 0 of it); the same census with POUND's
    /// first command swapped for a jump to a label that is not there finds POUND (it says more than 0).
    #[test]
    fn the_error_census_says_zero_for_a_good_move_and_more_for_a_bad_one() {
        let good = census_of_errors(Some("MOVE_POUND"), None);
        assert!(good.is_empty(), "POUND as FireRed has it plays in both battles: {good:?}");
        let (_, all) = data();
        let mut broken = all.clone();
        let pc = broken.labels[broken.script_of("MOVE_POUND").unwrap()];
        broken.instructions[pc] = ("goto".to_string(), vec!["BattleScript_NoSuchLabel".to_string()]);
        let bad = census_of_errors(Some("MOVE_POUND"), Some(broken));
        assert!(bad.iter().any(|l| l.starts_with("MOVE_POUND ")), "the census must find the broken POUND: {bad:?}");
    }

    /// battle-error-never-stops: a move whose script reaches a command the engine has not built (POUND's first command swapped for a jump to a label that is
    /// not there, in a copy of the data this test's thread plays with) never stops the battle: through the real double turn the move says "But it failed!",
    /// the other three battlers still move, and the error is noted once.
    #[test]
    fn a_move_the_engine_cannot_play_fails_and_the_turn_goes_on() {
        let (d, all) = data();
        let mut broken = all.clone();
        let pc = broken.labels[broken.script_of("MOVE_POUND").unwrap()];
        // A jump to a label that is not there: the engine claims the move (its commands are built), and the run answers an error.
        broken.instructions[pc] = ("goto".to_string(), vec!["BattleScript_NoSuchLabel".to_string()]);
        TEST_DATA.with(|t| t.set(Some(Box::leak(Box::new(broken)))));
        let mut d = d.clone();
        for m in ["MOVE_POUND", "MOVE_GROWL"] {
            d.moves.insert(m.to_string(), move_of(&all, m).unwrap());
        }
        let party = |a: &str, b: &str, mv: &str| vec![mon(&d, a, 30, &[mv], &all), mon(&d, b, 30, &[mv], &all)];
        let mut b = Battle::from_double(&d, party("Pikachu", "Pidgey", "MOVE_POUND"), party("Rattata", "Spearow", "MOVE_GROWL"), 11).unwrap();
        for (i, speed) in [90u16, 60, 80, 20].into_iter().enumerate() {
            (b.mons[i].hp, b.mons[i].stats[3]) = (999, speed);
        }
        // Battlers 0 and 2 use the broken POUND; 1 and 3 GROWL.
        let go: [battle::DoubleAction; 4] = std::array::from_fn(|i| battle::DoubleAction::Move { slot: 0, target: Some([1, 0, 3, 2][i]) });
        let played = b.play_double(&d, go);
        TEST_DATA.with(|t| t.set(None));
        played.expect("an engine error does not stop the turn");
        assert_eq!(b.log.iter().filter(|l| l.as_str() == "But it failed!").count(), 2, "both POUNDs fail: {:?}", b.log);
        assert!(b.winner.is_none(), "{:?}", b.log);
        let who: Vec<usize> = b.used.iter().map(|(_, w)| *w).collect();
        assert!(who.contains(&1) && who.contains(&3), "the GROWLs after the failed moves still happen: {who:?} {:?}", b.log);
        assert!(b.mons[0].stages[0] < 6 && b.mons[2].stages[0] < 6, "and they land: {:?}", b.log);
        let seen = FAILED_MOVES.lock().unwrap_or_else(|p| p.into_inner());
        assert_eq!(seen.iter().filter(|(m, _)| m == "MOVE_POUND").count(), 1, "noted once, not once a use: {seen:?}");
    }

    /// pressure-pp-spread-moves-doubles (Cmd_ppreduce 1122-1160): a move at both foes takes one PP more for each foe with PRESSURE, a move at all
    /// others one more for each other battler with it (the user's partner too), and a move at one foe for that foe's.
    #[test]
    fn pressure_takes_pp_for_every_holder_a_move_reaches_in_a_double_battle() {
        let pp_after = |mv: &str, pressure: [bool; 4]| -> u8 {
            let (d, mut b) = known_doubles([&[mv], &["MOVE_GROWL"], &["MOVE_GROWL"], &["MOVE_GROWL"]], 21);
            for (i, p) in pressure.into_iter().enumerate() {
                b.mons[i].ability = if p { 46 } else { 0 };
            }
            let before = b.mons[0].pp[0];
            known_turn(&mut b, &d, [Some(3), None, None, None]);
            before - b.mons[0].pp[0]
        };
        // EARTHQUAKE (all others), SURF (both foes), TACKLE (one foe, aimed at battler 3).
        assert_eq!(pp_after("MOVE_EARTHQUAKE", [false, true, true, true]), 4, "foe, partner and the other foe");
        assert_eq!(pp_after("MOVE_EARTHQUAKE", [true, false, false, false]), 1, "the user's own PRESSURE counts for nothing");
        assert_eq!(pp_after("MOVE_SURF", [false, true, true, true]), 3, "both foes, not the partner");
        assert_eq!(pp_after("MOVE_SURF", [false, false, true, false]), 1, "the partner's PRESSURE is not reached");
        assert_eq!(pp_after("MOVE_TACKLE", [false, true, false, true]), 2, "the aimed foe's alone");
        assert_eq!(pp_after("MOVE_TACKLE", [false, true, true, false]), 1, "a PRESSURE holder that is not the target takes none");
    }

    /// firered-moves-known-errors: a double battle of Pikachu (0) and Pidgey (2) against Rattata (1) and Spearow (3), each with the moves given
    /// (battle 0, 1, 2, 3), fast to slow in that order of speed 90, 60, 80, 20 (so 0, 2, 1, 3), every one with hit points to spare.
    fn known_doubles(moves: [&[&str]; 4], seed: u32) -> (battle::Data, Battle) {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let mut d = d.clone();
        for m in moves.iter().flat_map(|l| l.iter()) {
            d.moves.insert(m.to_string(), move_of(&all, m).unwrap());
        }
        let party = |a: &str, x: &[&str], b: &str, y: &[&str]| vec![mon(&d, a, 30, x, &all), mon(&d, b, 30, y, &all)];
        let mut b = Battle::from_double(
            &d,
            party("Pikachu", moves[0], "Pidgey", moves[2]),
            party("Rattata", moves[1], "Spearow", moves[3]),
            seed,
        )
        .unwrap();
        for (i, speed) in [90u16, 60, 80, 20].into_iter().enumerate() {
            (b.mons[i].hp, b.mons[i].stats[3]) = (999, speed);
        }
        (d, b)
    }

    /// One real double turn: every battler uses its slot 0 against the foe in front of it (0 at 1, 1 at 0, 2 at 3, 3 at 2), or `at` where given.
    fn known_turn(b: &mut Battle, d: &battle::Data, at: [Option<usize>; 4]) {
        let go: [battle::DoubleAction; 4] = std::array::from_fn(|i| battle::DoubleAction::Move { slot: 0, target: Some(at[i].unwrap_or([1, 0, 3, 2][i])) });
        b.play_double(d, go).expect("the double turn");
    }

    /// SPIKES in a double battle (Cmd_trysetspikes 8110-8125: the user's opposing side, whichever foe it was aimed at): two users, two layers.
    #[test]
    fn known_error_spikes_in_a_double_battle() {
        let (d, mut b) = known_doubles([&["MOVE_SPIKES"], &["MOVE_GROWL"], &["MOVE_SPIKES"], &["MOVE_GROWL"]], 3);
        known_turn(&mut b, &d, [None; 4]);
        assert_eq!(b.spikes[1], 2, "{:?}", b.log);
        assert_eq!(b.spikes[0], 0);
        assert!(!b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
    }

    /// STEALTH ROCK in a double battle: the modern rock on the foe's side, a second use fails, as in a single battle.
    #[test]
    fn known_error_stealth_rock_in_a_double_battle() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        let mut d = d.with_modern_numbers().unwrap();
        d.moves.insert("MOVE_STEALTH_ROCK".into(), move_of(&all, "MOVE_STEALTH_ROCK").unwrap());
        let party = |a: &str, b: &str| vec![mon(&d, a, 30, &["MOVE_STEALTH_ROCK"], &all), mon(&d, b, 30, &["MOVE_STEALTH_ROCK"], &all)];
        let mut b = Battle::from_double(&d, party("Bulbasaur", "Pikachu"), party("Pidgey", "Rattata"), 4).unwrap();
        (b.split, b.modern_details, b.modern_types) = (true, true, true);
        run_move_at(&mut b, &all, 2, 0, false, Some(3)).unwrap();
        assert_eq!(b.side_conditions[1], vec!["stealthrock".to_string()], "{:?}", b.log);
        assert!(b.side_conditions[0].is_empty());
        b.log.clear();
        run_move_at(&mut b, &all, 0, 0, false, Some(1)).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "a second rock fails: {:?}", b.log);
    }

    /// BRICK BREAK in a double battle (Cmd_removelightscreenreflect 9441-9461): the user's opposing side loses both screens, aimed at either foe.
    #[test]
    fn known_error_brick_break_in_a_double_battle() {
        let (d, mut b) = known_doubles([&["MOVE_BRICK_BREAK"], &["MOVE_GROWL"], &["MOVE_GROWL"], &["MOVE_GROWL"]], 6);
        (b.reflect_turns[1], b.light_screen_turns[1], b.reflect_turns[0]) = (5, 5, 5);
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false))]));
        known_turn(&mut b, &d, [Some(3), None, None, None]);
        let _ = battle::untell();
        assert_eq!((b.reflect_turns[1], b.light_screen_turns[1]), (0, 0), "{:?}", b.log);
        assert_eq!(b.reflect_turns[0], 4, "the user's own side keeps its screen (one turn spent at the turn's end)");
        assert!(b.mons[3].hp < 999, "and it hits the foe it was aimed at: {:?}", b.log);
    }

    /// PERISH SONG in a double battle (Cmd_trysetperishsong 8133-8159, PressurePPLoseOnUsingPerishSong 137-165): all four are counted, and each
    /// other battler with PRESSURE takes one more PP of the move, whichever side it is on.
    #[test]
    fn known_error_perish_song_in_a_double_battle() {
        let (d, mut b) = known_doubles([&["MOVE_PERISH_SONG"], &["MOVE_GROWL"], &["MOVE_GROWL"], &["MOVE_GROWL"]], 8);
        (b.mons[1].ability, b.mons[2].ability) = (46, 46);
        let pp = b.mons[0].pp[0];
        known_turn(&mut b, &d, [None; 4]);
        for i in 0..4 {
            assert!(b.mons[i].status3 & (1 << 5) != 0, "battler {i} is counted: {:?}", b.log);
        }
        assert_eq!(b.mons[0].pp[0], pp - 3, "one for the move, one each for the two PRESSURE holders");
        let timers: Vec<u8> = (0..4).map(|i| b.perish_timer[i]).collect();
        assert!(timers.iter().all(|&t| t == timers[0] && t != 0), "{timers:?} {:?}", b.log);
    }

    /// IMPRISON in a double battle (Cmd_tryimprison 9019-9057): any foe sharing a move seals it, and that foe alone.
    #[test]
    fn known_error_imprison_in_a_double_battle() {
        let (d, mut b) = known_doubles([&["MOVE_IMPRISON", "MOVE_TACKLE"], &["MOVE_GROWL"], &["MOVE_GROWL"], &["MOVE_TACKLE"]], 9);
        known_turn(&mut b, &d, [None; 4]);
        assert!(b.mons[0].status3 & battle::STATUS3_IMPRISONED_OTHERS != 0, "{:?}", b.log);
        assert!(b.is_imprisoned(3, 0), "the foe that knows TACKLE cannot use it");
        assert!(!b.is_imprisoned(1, 0), "the foe that does not can use its GROWL");
        assert!(!b.is_imprisoned(2, 0), "and the user's own side is never sealed");
    }

    /// SNATCH in a double battle (attackcanceler 876-887, Cmd_trysetsnatch 9160-9172): the first battler in turn order with a steal up takes a
    /// snatchable move, whichever side; and the last of the four to move (gCurrentTurnActionNumber == gBattlersCount - 1) fails.
    #[test]
    fn known_error_snatch_in_a_double_battle() {
        let (d, mut b) = known_doubles([&["MOVE_SNATCH"], &["MOVE_SWORDS_DANCE"], &["MOVE_SPLASH"], &["MOVE_SPLASH"]], 10);
        known_turn(&mut b, &d, [None; 4]);
        assert_eq!(b.mons[0].stages[0], 8, "the snatcher gets the +2 ATTACK: {:?}", b.log);
        assert_eq!(b.mons[1].stages[0], 6, "the one snatched from gets nothing: {:?}", b.log);
        // All four SNATCH: they go in turn order and the one that moves last fails.
        let (d, mut b) = known_doubles([&["MOVE_SNATCH"], &["MOVE_SNATCH"], &["MOVE_SNATCH"], &["MOVE_SNATCH"]], 10);
        known_turn(&mut b, &d, [None; 4]);
        assert_eq!(b.log.iter().filter(|l| l.as_str() == "But it failed!").count(), 1, "{:?}", b.log);
    }

    /// MAGIC COAT in a double battle (Cmd_trysetmagiccoat 9144-9157): a foe's GROWL aimed at the user bounces back at the foe that used it.
    #[test]
    fn known_error_magic_coat_in_a_double_battle() {
        let (d, mut b) = known_doubles([&["MOVE_MAGIC_COAT"], &["MOVE_GROWL"], &["MOVE_SPLASH"], &["MOVE_SPLASH"]], 11);
        known_turn(&mut b, &d, [None, Some(0), None, None]);
        assert_eq!(b.mons[0].stages[0], 6, "the user's ATTACK is not lowered: {:?}", b.log);
        assert_eq!(b.mons[1].stages[0], 5, "the GROWL comes back on the foe that used it: {:?}", b.log);
    }

    /// ASSIST in a double battle (Cmd_assistattackselect 9100-9140 and GetMoveTarget 3054-3120): a move of the user's party, its own target
    /// chosen as a called move's is (GROWL, at both foes).
    #[test]
    fn known_error_assist_in_a_double_battle() {
        let (d, mut b) = known_doubles([&["MOVE_ASSIST"], &["MOVE_SPLASH"], &["MOVE_GROWL"], &["MOVE_SPLASH"]], 12);
        known_turn(&mut b, &d, [None; 4]);
        assert_eq!(b.mons[1].stages[0], 4, "ASSIST's GROWL and the partner's own: {:?}", b.log);
        assert_eq!(b.mons[3].stages[0], 4, "at both foes: {:?}", b.log);
    }

    /// METRONOME in a double battle (GetMoveTarget): a called TACKLE (one target) is aimed by Random() % 4 until a foe stands there; a called
    /// THUNDER SHOCK is drawn to the foe with LIGHTNING ROD when the drawn one has not got it.
    #[test]
    fn known_error_metronome_in_a_double_battle() {
        let (d, mut b) = known_doubles([&["MOVE_METRONOME"], &["MOVE_SPLASH"], &["MOVE_SPLASH"], &["MOVE_SPLASH"]], 13);
        battle::tell(serde_json::Map::from_iter([
            ("metronome:move".to_string(), serde_json::json!("MOVE_TACKLE")),
            ("GetMoveTarget:0-3".to_string(), serde_json::json!([2, 3])),
            ("hit".to_string(), serde_json::json!(true)),
            ("crit".to_string(), serde_json::json!(false)),
        ]));
        known_turn(&mut b, &d, [None; 4]);
        let _ = battle::untell();
        assert!(b.mons[3].hp < 999 && b.mons[1].hp == 999, "the draw of 2 is the user's own side, the next draw (3) the right foe: {:?}", b.log);
        let (d, mut b) = known_doubles([&["MOVE_METRONOME"], &["MOVE_SPLASH"], &["MOVE_SPLASH"], &["MOVE_SPLASH"]], 13);
        b.mons[3].ability = 31;
        battle::tell(serde_json::Map::from_iter([
            ("metronome:move".to_string(), serde_json::json!("MOVE_THUNDER_SHOCK")),
            ("GetMoveTarget:0-3".to_string(), serde_json::json!([1])),
            ("hit".to_string(), serde_json::json!(true)),
            ("crit".to_string(), serde_json::json!(false)),
        ]));
        known_turn(&mut b, &d, [None; 4]);
        let _ = battle::untell();
        assert!(b.mons[3].hp < 999 && b.mons[1].hp == 999, "LIGHTNING ROD takes it from the drawn foe: {:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("LIGHTNING ROD")), "{:?}", b.log);
    }

    /// NATURE POWER in a double battle: the move the ground gives (SWIFT on plain ground) is aimed as GetMoveTarget aims a called move.
    #[test]
    fn known_error_nature_power_in_a_double_battle() {
        let (d, mut b) = known_doubles([&["MOVE_NATURE_POWER"], &["MOVE_SPLASH"], &["MOVE_SPLASH"], &["MOVE_SPLASH"]], 14);
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false))]));
        known_turn(&mut b, &d, [None; 4]);
        let _ = battle::untell();
        assert!(b.log.iter().any(|l| l.contains("turned into")), "{:?}", b.log);
        assert!(b.mons[1].hp < 999 || b.mons[3].hp < 999, "{:?}", b.log);
        assert!(b.mons[0].hp == 999 && b.mons[2].hp == 999, "nothing on the user's own side: {:?}", b.log);
    }


    /// The added moves (modern.json added_moves, 182) the engine does not claim yet: their scripts reach a command not built. The list may only
    /// shrink (a claimed move is removed here); a move outside it that stops being claimed fails the test. Each is the engine's work to build,
    /// from Showdown's rule (showdown-src), and until then plays as "But it failed!" (run_move_or_fail) where the game reaches it.
    const ADDED_NOT_ON_ENGINE: &[&str] = &[
        "MOVE_ACROBATICS", "MOVE_ACUPRESSURE", "MOVE_AFTER_YOU", "MOVE_ALLY_SWITCH", "MOVE_AQUA_RING", "MOVE_ASSURANCE", "MOVE_AURORA_VEIL",
        "MOVE_AUTOTOMIZE", "MOVE_AVALANCHE", "MOVE_BELCH", "MOVE_BRINE", "MOVE_BUG_BITE", "MOVE_BURN_UP", "MOVE_COPYCAT", "MOVE_COTTON_GUARD",
        "MOVE_DEFOG", "MOVE_ECHOED_VOICE", "MOVE_EERIE_IMPULSE", "MOVE_ELECTRO_BALL", 
        "MOVE_FELL_STINGER", "MOVE_FINAL_GAMBIT", "MOVE_FLING", "MOVE_FLOWER_SHIELD", "MOVE_FREEZE_DRY", "MOVE_GASTRO_ACID", 
        "MOVE_GRASS_KNOT", "MOVE_GRAVITY", "MOVE_GYRO_BALL", "MOVE_HEALING_WISH", "MOVE_HEAL_PULSE",
        "MOVE_HEAVY_SLAM", "MOVE_HEX", "MOVE_HURRICANE", "MOVE_INCINERATE", "MOVE_LASER_FOCUS", "MOVE_LAST_RESORT", "MOVE_LIFE_DEW",
        "MOVE_MAGIC_ROOM", "MOVE_MAGNETIC_FLUX", "MOVE_MAGNET_RISE", "MOVE_METAL_BURST", "MOVE_PAYBACK", "MOVE_PHANTOM_FORCE",
        "MOVE_PLUCK", "MOVE_POWER_TRICK", "MOVE_PSYCHO_SHIFT", "MOVE_QUASH", "MOVE_QUICK_GUARD",
        "MOVE_RAGE_POWDER", "MOVE_ROUND", "MOVE_SMACK_DOWN", "MOVE_SPIKY_SHIELD",
        "MOVE_STICKY_WEB", "MOVE_STOMPING_TANTRUM", "MOVE_STORED_POWER", "MOVE_STRENGTH_SAP", "MOVE_TAILWIND", "MOVE_THROAT_CHOP",
        "MOVE_TOXIC_SPIKES", "MOVE_TOXIC_THREAD", "MOVE_TRICK_ROOM", "MOVE_VENOM_DRENCH", "MOVE_VENOSHOCK", "MOVE_WIDE_GUARD", "MOVE_WONDER_ROOM",
        
    ];


    /// added-moves-swaps-splits: a one-on-one battle under Modern's rules for a status move with a part of its own.
    fn own_battle(user_moves: &[&str], foe: &str) -> (Battle, BattleData) {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        let mut b = Battle::new(&d, 21);
        (b.flags, b.split, b.modern_details, b.modern_types) = (3, true, true, true);
        b.mons[0] = mon(&d, "Bulbasaur", 30, user_moves, &all);
        b.mons[1] = mon(&d, foe, 30, &["MOVE_SPLASH"], &all);
        (b.mons[0].hp, b.mons[1].hp) = (999, 999);
        (b, all)
    }

    #[test]
    fn power_swap_and_guard_swap_swap_their_stat_changes() {
        for (mv, pair, line) in [("MOVE_POWER_SWAP", [0usize, 3], "swapped its ATTACK/SP. ATK changes!"), ("MOVE_GUARD_SWAP", [1, 4], "swapped its DEFENSE/SP. DEF changes!")] {
            let (mut b, all) = own_battle(&[mv], "Pidgey");
            assert!(runs_today(&all, mv), "{mv}: {:?}", missing(&all, mv, BUILT));
            b.mons[0].stages[pair[0]] = 8;
            b.mons[1].stages[pair[1]] = 3;
            b.mons[1].stages[2] = 9; // SPEED: not a stat the move swaps
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!((b.mons[0].stages[pair[0]], b.mons[0].stages[pair[1]]), (6, 3), "{mv}: {:?}", b.log);
            assert_eq!((b.mons[1].stages[pair[0]], b.mons[1].stages[pair[1]]), (8, 6), "{mv}: {:?}", b.log);
            assert_eq!(b.mons[1].stages[2], 9, "{mv} leaves SPEED");
            assert!(b.log.iter().any(|l| l.contains(line)), "{mv}: {:?}", b.log);
        }
    }

    #[test]
    fn power_split_and_guard_split_average_the_stats() {
        for (mv, pair) in [("MOVE_POWER_SPLIT", [1usize, 4]), ("MOVE_GUARD_SPLIT", [2, 5])] {
            let (mut b, all) = own_battle(&[mv], "Pidgey");
            assert!(runs_today(&all, mv), "{mv}: {:?}", missing(&all, mv, BUILT));
            let (u, t) = (b.mons[0].stats, b.mons[1].stats);
            run_move(&mut b, &all, 0, 0).unwrap();
            for i in pair {
                let mean = (u[i] + t[i]) / 2;
                assert_eq!((b.mons[0].stats[i], b.mons[1].stats[i]), (mean, mean), "{mv} stat {i}: {:?}", b.log);
            }
            let other = [1usize, 2, 3, 4, 5].into_iter().find(|i| !pair.contains(i)).unwrap();
            assert_eq!((b.mons[0].stats[other], b.mons[1].stats[other]), (u[other], t[other]), "{mv} leaves the others");
        }
    }

    #[test]
    fn worry_seed_gives_insomnia_and_wakes_the_target() {
        let (mut b, all) = own_battle(&["MOVE_WORRY_SEED"], "Pidgey");
        assert!(runs_today(&all, "MOVE_WORRY_SEED"), "{:?}", missing(&all, "MOVE_WORRY_SEED", BUILT));
        b.mons[1].status = 3; // asleep
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[1].ability, 15, "{:?}", b.log);
        assert_eq!(b.mons[1].status & 7, 0, "asleep no more: {:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("acquired INSOMNIA!")), "{:?}", b.log);
        // INSOMNIA and TRUANT already: it fails.
        for held in [15u8, 54] {
            let (mut b, all) = own_battle(&["MOVE_WORRY_SEED"], "Pidgey");
            b.mons[1].ability = held;
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!(b.mons[1].ability, held);
            assert!(b.log.iter().any(|l| l == "But it failed!"), "{held}: {:?}", b.log);
        }
        // Behind a SUBSTITUTE it fails too (no bypass).
        let (mut b, all) = own_battle(&["MOVE_WORRY_SEED"], "Pidgey");
        b.mons[1].status2 |= 1 << 24;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.mons[1].ability != 15 && b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
    }

    /// The damage a move does to the second battler with `terrain` up (0 none), the same seed every time.
    fn terrain_damage(mv: &str, terrain: u8, foe: &str) -> u16 {
        let (mut b, all) = own_battle(&[mv], foe);
        (b.terrain, b.terrain_turns) = (terrain, 5);
        run_move(&mut b, &all, 0, 0).unwrap();
        999 - b.mons[1].hp
    }

    /// ELECTRIC TERRAIN (moves.ts electricterrain): five turns of it with its line; ELECTRIC moves of a grounded user are 5325/4096; a grounded
    /// battler cannot fall asleep (SPORE says so; a FLYING one still can); the move fails while it is up; it ends after its fifth turn.
    #[test]
    fn electric_terrain_boosts_electric_moves_keeps_the_grounded_awake_and_ends_after_five_turns() {
        let (mut b, all) = own_battle(&["MOVE_ELECTRIC_TERRAIN"], "Rattata");
        assert!(runs_today(&all, "MOVE_ELECTRIC_TERRAIN"), "{:?}", missing(&all, "MOVE_ELECTRIC_TERRAIN", BUILT));
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.terrain, b.terrain_turns), (1, 5), "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("An electric current runs across")), "{:?}", b.log);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!") && b.terrain_turns == 5, "up already: {:?}", b.log);
        // The boost.
        let (plain, boosted) = (terrain_damage("MOVE_THUNDERBOLT", 0, "Rattata"), terrain_damage("MOVE_THUNDERBOLT", 1, "Rattata"));
        assert!(plain > 0 && (125..=135).contains(&(u32::from(boosted) * 100 / u32::from(plain))), "{plain} -> {boosted}");
        assert_eq!(terrain_damage("MOVE_VINE_WHIP", 1, "Rattata"), terrain_damage("MOVE_VINE_WHIP", 0, "Rattata"), "only ELECTRIC moves");
        // The sleep block: a grounded target stays awake, with the line; a FLYING one sleeps; no terrain, it sleeps.
        for (foe, terrain, asleep) in [("Rattata", 1, false), ("Pidgey", 1, true), ("Rattata", 0, true)] {
            let (mut b, all) = own_battle(&["MOVE_SPORE"], foe);
            (b.terrain, b.terrain_turns) = (terrain, 5);
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!(b.mons[1].status & 7 != 0, asleep, "{foe} under terrain {terrain}: {:?}", b.log);
            assert_eq!(b.log.iter().any(|l| l.contains("with electrified terrain!")), !asleep && terrain == 1, "{foe}: {:?}", b.log);
        }
        // The end of the fifth turn: a turn less each, then its line.
        let (mut b, all) = own_battle(&["MOVE_ELECTRIC_TERRAIN"], "Rattata");
        (b.terrain, b.terrain_turns) = (1, 2);
        end_of_turn_effects(&mut b, &all).unwrap();
        assert_eq!((b.terrain, b.terrain_turns), (1, 1), "{:?}", b.log);
        end_of_turn_effects(&mut b, &all).unwrap();
        assert_eq!(b.terrain, 0, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("The electric current disappeared")), "{:?}", b.log);
    }

    /// GRASSY TERRAIN (moves.ts grassyterrain): GRASS moves of a grounded user 5325/4096; EARTHQUAKE halved against a grounded target (not a
    /// FLYING one, which it misses anyway: the DIGGING one is checked by the grounded rule); a grounded battler heals a sixteenth each end of turn.
    #[test]
    fn grassy_terrain_boosts_grass_halves_earthquake_and_heals_the_grounded() {
        let (mut b, all) = own_battle(&["MOVE_GRASSY_TERRAIN"], "Rattata");
        assert!(runs_today(&all, "MOVE_GRASSY_TERRAIN"), "{:?}", missing(&all, "MOVE_GRASSY_TERRAIN", BUILT));
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.terrain, b.terrain_turns), (2, 5), "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("Grass grew to cover")), "{:?}", b.log);
        let (plain, boosted) = (terrain_damage("MOVE_VINE_WHIP", 0, "Rattata"), terrain_damage("MOVE_VINE_WHIP", 2, "Rattata"));
        assert!(plain > 0 && (125..=135).contains(&(u32::from(boosted) * 100 / u32::from(plain))), "{plain} -> {boosted}");
        let (plain, halved) = (terrain_damage("MOVE_EARTHQUAKE", 0, "Rattata"), terrain_damage("MOVE_EARTHQUAKE", 2, "Rattata"));
        assert!(plain > 0 && (45..=55).contains(&(u32::from(halved) * 100 / u32::from(plain))), "{plain} -> {halved}");
        // The heal: a sixteenth of the most HP for the grounded; the FLYING one (PIDGEY) is not healed.
        for (foe, grows) in [("Rattata", true), ("Pidgey", false)] {
            let (mut b, all) = own_battle(&["MOVE_GRASSY_TERRAIN"], foe);
            (b.terrain, b.terrain_turns) = (2, 5);
            (b.mons[0].hp, b.mons[1].hp) = (10, 10);
            let (max0, max1) = (b.mons[0].stats[0], b.mons[1].stats[0]);
            end_of_turn_effects(&mut b, &all).unwrap();
            assert_eq!(b.mons[0].hp, 10 + (max0 / 16).max(1), "the grounded user: {:?}", b.log);
            assert_eq!(b.mons[1].hp, if grows { 10 + (max1 / 16).max(1) } else { 10 }, "{foe}: {:?}", b.log);
        }
        // One terrain at a time: another replaces it, and the same one fails.
        let (mut b, all) = own_battle(&["MOVE_GRASSY_TERRAIN"], "Rattata");
        (b.terrain, b.terrain_turns) = (3, 2);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.terrain, b.terrain_turns), (2, 5), "{:?}", b.log);
    }

    /// MISTY TERRAIN (moves.ts mistyterrain): a grounded battler takes no status (SPORE, TOXIC say so); a DRAGON move against a grounded target
    /// is halved; five turns, then its end line.
    #[test]
    fn misty_terrain_blocks_status_and_halves_dragon_moves_on_the_grounded() {
        let (mut b, all) = own_battle(&["MOVE_MISTY_TERRAIN"], "Rattata");
        assert!(runs_today(&all, "MOVE_MISTY_TERRAIN"), "{:?}", missing(&all, "MOVE_MISTY_TERRAIN", BUILT));
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.terrain, b.terrain_turns), (3, 5), "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("Mist swirled about")), "{:?}", b.log);
        let (plain, halved) = (terrain_damage("MOVE_DRAGON_CLAW", 0, "Rattata"), terrain_damage("MOVE_DRAGON_CLAW", 3, "Rattata"));
        assert!(plain > 0 && (45..=55).contains(&(u32::from(halved) * 100 / u32::from(plain))), "{plain} -> {halved}");
        for (mv, foe, terrain, hit) in [("MOVE_SPORE", "Rattata", 3, false), ("MOVE_TOXIC", "Rattata", 3, false), ("MOVE_TOXIC", "Pidgey", 3, true), ("MOVE_TOXIC", "Rattata", 0, true)] {
            let (mut b, all) = own_battle(&[mv], foe);
            (b.terrain, b.terrain_turns) = (terrain, 5);
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!(b.mons[1].status & 0xff != 0, hit, "{mv} on {foe} under terrain {terrain}: {:?}", b.log);
            assert_eq!(b.log.iter().any(|l| l.contains("with a protective mist!")), !hit, "{mv} {foe}: {:?}", b.log);
        }
        let (mut b, all) = own_battle(&["MOVE_MISTY_TERRAIN"], "Rattata");
        (b.terrain, b.terrain_turns) = (3, 1);
        end_of_turn_effects(&mut b, &all).unwrap();
        assert!(b.terrain == 0 && b.log.iter().any(|l| l.contains("The mist disappeared")), "{:?}", b.log);
    }

    /// Showdown's isGrounded() (sim/pokemon.ts 2170-2182) as far as the engine has its parts: INGRAIN grounds a FLYING battler; a FLYING type, then
    /// LEVITATE, does not; the fly, dig and dive states are not part of it (isSemiInvulnerable is a separate question the terrains also ask).
    #[test]
    fn grounded_is_showdown_s_is_grounded() {
        let (mut b, _) = own_battle(&["MOVE_SPLASH"], "Rattata");
        assert!(is_grounded(&b, 0) && is_grounded(&b, 1));
        b.mons[1].types = [2, 2]; // FLYING
        assert!(!is_grounded(&b, 1));
        b.mons[1].status3 |= STATUS3_ROOTED; // INGRAIN comes first
        assert!(is_grounded(&b, 1));
        b.mons[1].status3 &= !STATUS3_ROOTED;
        b.mons[1].types = [0, 0];
        b.mons[1].ability = 26; // LEVITATE
        assert!(!is_grounded(&b, 1));
        b.mons[1].ability = 0;
        b.mons[1].types = [4, 4]; // ROOST has taken the FLYING type off (roost_types): grounded again
        assert!(is_grounded(&b, 1));
        // In the air, under the ground, under the water: still grounded by isGrounded, but the terrains' conditions that ask for
        // isSemiInvulnerable too see none of them.
        for bit in [1u32 << 6, 1 << 7, 1 << 18] {
            b.mons[1].status3 |= bit;
            assert!(is_grounded(&b, 1) && is_semi_invulnerable(&b, 1) && !terrain_grounded(&b, 1));
            b.mons[1].status3 &= !bit;
        }
        assert!(terrain_grounded(&b, 1));
    }

    #[test]
    fn simple_beam_and_entrainment_change_the_targets_ability() {
        let (mut b, all) = own_battle(&["MOVE_SIMPLE_BEAM"], "Pidgey");
        assert!(runs_today(&all, "MOVE_SIMPLE_BEAM"), "{:?}", missing(&all, "MOVE_SIMPLE_BEAM", BUILT));
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[1].ability, 86, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("acquired SIMPLE!")), "{:?}", b.log);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "a SIMPLE holder: {:?}", b.log);
        // ENTRAINMENT: BULBASAUR's ability goes to the target; the same ability, a TRUANT target and a WONDER GUARD user all fail it.
        for (mine, theirs, works) in [(65u8, 51u8, true), (65, 65, false), (65, 54, false), (25, 51, false), (36, 51, false)] {
            let (mut b, all) = own_battle(&["MOVE_ENTRAINMENT"], "Pidgey");
            assert!(runs_today(&all, "MOVE_ENTRAINMENT"), "{:?}", missing(&all, "MOVE_ENTRAINMENT", BUILT));
            (b.mons[0].ability, b.mons[1].ability) = (mine, theirs);
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!(b.mons[1].ability, if works { mine } else { theirs }, "{mine} {theirs}: {:?}", b.log);
            assert_eq!(b.log.iter().any(|l| l == "But it failed!"), !works, "{mine} {theirs}: {:?}", b.log);
        }
    }

    /// SIMPLE (ability 86) doubles its holder's stat changes under Modern's abilities, and its name is the line's: ENTRAINMENT passing it on says
    /// so; FireRed's abilities leave a stat change as it is.
    #[test]
    fn simple_doubles_stat_changes_and_has_a_name() {
        let go = |modern: bool, mv: &str, holder: usize| {
            let (mut b, all) = own_battle(&[mv, "MOVE_GROWL"], "Pidgey");
            b.modern_abilities = modern;
            b.mons[holder].ability = 86;
            run_move(&mut b, &all, 0, if mv == "MOVE_SWORDS_DANCE" { 0 } else { 1 }).unwrap();
            b
        };
        // GROWL at a SIMPLE foe: -1 becomes -2 ("harshly fell!"); SWORDS DANCE by a SIMPLE user: +2 becomes +4.
        let b = go(true, "MOVE_SWORDS_DANCE", 0);
        assert_eq!(b.mons[0].stages[0], 10, "{:?}", b.log);
        let b = go(true, "MOVE_TACKLE", 1);
        assert_eq!(b.mons[1].stages[0], 4, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("harshly fell!")), "{:?}", b.log);
        let b = go(false, "MOVE_TACKLE", 1);
        assert_eq!(b.mons[1].stages[0], 5, "FireRed's abilities have no SIMPLE: {:?}", b.log);
        // ENTRAINMENT with the new ability: the line names it.
        let (mut b, all) = own_battle(&["MOVE_ENTRAINMENT"], "Pidgey");
        b.mons[0].ability = 86;
        b.mons[1].ability = 51;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[1].ability, 86, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("acquired SIMPLE!")), "{:?}", b.log);
    }

    #[test]
    fn switcheroo_swaps_the_two_items_as_trick_does() {
        let (mut b, all) = own_battle(&["MOVE_SWITCHEROO"], "Pidgey");
        assert!(runs_today(&all, "MOVE_SWITCHEROO"), "{:?}", missing(&all, "MOVE_SWITCHEROO", BUILT));
        (b.mons[0].held_item, b.mons[0].held_item_name, b.mons[0].held_item_id) = (Some("ITEM_ORAN_BERRY".into()), "ORAN BERRY".into(), 139);
        (b.mons[1].held_item, b.mons[1].held_item_name, b.mons[1].held_item_id) = (Some("ITEM_LEFTOVERS".into()), "LEFTOVERS".into(), 200);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].held_item.as_deref(), b.mons[0].held_item_id), (Some("ITEM_LEFTOVERS"), 200), "{:?}", b.log);
        assert_eq!((b.mons[1].held_item.as_deref(), b.mons[1].held_item_id), (Some("ITEM_ORAN_BERRY"), 139), "{:?}", b.log);
    }

    #[test]
    fn soak_makes_the_target_water_and_fails_on_a_pure_water_one() {
        let (mut b, all) = own_battle(&["MOVE_SOAK"], "Pidgey");
        assert!(runs_today(&all, "MOVE_SOAK"), "{:?}", missing(&all, "MOVE_SOAK", BUILT));
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[1].types, [11, 11], "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("into the WATER type!")), "{:?}", b.log);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "a pure WATER target: {:?}", b.log);
    }

    #[test]
    fn reflect_type_copies_the_targets_types() {
        let (mut b, all) = own_battle(&["MOVE_REFLECT_TYPE"], "Pidgey");
        assert!(runs_today(&all, "MOVE_REFLECT_TYPE"), "{:?}", missing(&all, "MOVE_REFLECT_TYPE", BUILT));
        let want = b.mons[1].types;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[0].types, want, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("became the same type as")), "{:?}", b.log);
        // The target's SUBSTITUTE does not stop it (the simulator's bypasssub).
        let (mut b, all) = own_battle(&["MOVE_REFLECT_TYPE"], "Pidgey");
        b.mons[1].status2 |= 1 << 24;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[0].types, b.mons[1].types, "{:?}", b.log);
    }

    /// The same moves in a double battle, at the foe in the right place: the move's target is the one it was aimed at.
    #[test]
    fn the_swap_and_split_moves_reach_the_aimed_foe_in_a_double_battle() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        let mut d = d.with_modern_numbers().unwrap();
        d.moves.insert("MOVE_POWER_SWAP".into(), move_of(&all, "MOVE_POWER_SWAP").unwrap());
        let party = |a: &str, b: &str| vec![mon(&d, a, 30, &["MOVE_POWER_SWAP"], &all), mon(&d, b, 30, &["MOVE_POWER_SWAP"], &all)];
        let mut b = Battle::from_double(&d, party("Bulbasaur", "Pikachu"), party("Pidgey", "Rattata"), 4).unwrap();
        (b.split, b.modern_details, b.modern_types) = (true, true, true);
        b.mons[0].stages[0] = 9;
        b.mons[3].stages[0] = 4;
        run_move_at(&mut b, &all, 0, 0, false, Some(3)).unwrap();
        assert_eq!((b.mons[0].stages[0], b.mons[3].stages[0]), (4, 9), "{:?}", b.log);
        assert_eq!(b.mons[1].stages[0], 6, "the other foe is not touched");
    }

    /// The owner's find of 2026-12-07 (IVYSAUR's SEED BOMB "looks like it's missing animation" in a trainer battle): every move added past
    /// FireRed's 354 that the engine plays is shown to the director by an AttackAnimation of its own id, used by the foe and by the player.
    #[test]
    fn every_added_move_the_engine_plays_shows_an_attack_animation_for_both_sides() {
        // The game's path for an added move: under MODERN BATTLES, on Modern's data (engine::active under set_modern(true)).
        let (d, all) = data();
        let (d, all) = (d.with_modern_numbers().unwrap(), all.with_modern_numbers().unwrap());
        set_modern(true);
        let names: Vec<String> = battle::modern_table()["added_moves"].as_object().unwrap().keys().cloned().collect();
        let (mut played, mut missing, mut unclaimed) = (0, Vec::new(), Vec::<String>::new());
        for m in &names {
            if !claims(&all, m, true) {
                unclaimed.push(m.clone());
                continue;
            }
            // The look the director would draw for it: a row with parts.
            if crate::move_looks::looks().row_for(m, false).is_none_or(|r| r.parts.is_empty()) {
                missing.push(format!("{m}: no look row with parts"));
            }
            for foe_uses in [true, false] {
                let (mine, theirs): (&[&str], &[&str]) = if foe_uses { (&["MOVE_GROWL"], &[m.as_str()]) } else { (&[m.as_str()], &["MOVE_GROWL"]) };
                let (mut b, d2) = engine_battle(&d, &all, 4, mine, theirs);
                b.split = true;
                let side = u8::from(foe_uses);
                if b.play(&d2, 0).is_err() {
                    missing.push(format!("{m}: the engine stopped"));
                    continue;
                }
                let shown = b.show_events().iter().any(|e| matches!(e, crate::show::ShowEvent::AttackAnimation { move_id, side: s, .. } if move_id == m && *s == side));
                // FireRed plays no animation for a move that did not happen: a miss, a failure, a heal at full HP (ROOST, "HP is full!").
                let no_effect = b.log.iter().any(|l| l.contains("attack missed!") || l.contains("But it failed!") || l.contains("HP is full!") || l.contains("avoided the attack"));
                if shown {
                    played += 1;
                } else if no_effect {
                    played += 1;
                } else {
                    missing.push(format!("{m} (foe {foe_uses}): {:?}", b.log));
                }
            }
        }
        // added-moves-all-on-engine: every added move the engine claims is played by both sides, and the moves it does not claim are the named list
        // above, which only shrinks (the first count was "more than 100", which let any number slip past unnamed).
        // What keeps each off the engine, counted by the command (a line for the next piece of work).
        let mut why: std::collections::BTreeMap<String, Vec<&str>> = std::collections::BTreeMap::new();
        for m in &unclaimed {
            for w in super::missing(&all, m, BUILT) {
                why.entry(w).or_default().push(m.as_str());
            }
        }
        eprintln!("not on the engine, by the command that is not built:
{why:#?}");
        let known: std::collections::BTreeSet<&str> = ADDED_NOT_ON_ENGINE.iter().copied().collect();
        let now: std::collections::BTreeSet<&str> = unclaimed.iter().map(String::as_str).collect();
        let grew: Vec<&&str> = now.difference(&known).collect();
        let shrank: Vec<&&str> = known.difference(&now).collect();
        assert!(grew.is_empty(), "added moves the engine stopped claiming (or new ones): {grew:?}");
        assert!(shrank.is_empty(), "added moves the engine now claims: remove them from ADDED_NOT_ON_ENGINE: {shrank:?}");
        assert_eq!(names.len(), 182);
        assert_eq!(played, (names.len() - unclaimed.len()) * 2, "every claimed added move is played by both sides");
        assert!(missing.is_empty(), "{} with no animation: {missing:#?}", missing.len());
    }


    /// The owner's find of 2026-12-07 (an item's heal "just jumps to full"; in battle the bar filled only when the foe's hit came): every way a
    /// Pokemon's HP rises in battle is a bar that runs up from the old value at FireRed's pace, as an event of its own (HealthBarUpdate): the
    /// moves that heal (RECOVER, REST, GIGA_DRAIN), LEFTOVERS and a berry at the turn's end. (The BAG's and the foe's items are tested where they
    /// are used, `battle_screen` and `battle`.)
    #[test]
    fn every_heal_source_runs_the_bar_up_from_the_old_value() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let rises = |b: &Battle, side: u8, from: u16, to: u16| {
            b.show_events().iter().any(|e| matches!(e, crate::show::ShowEvent::HealthBarUpdate { side: s, from: f, to: t, plays: true, .. } if *s == side && *f == from && *t == to))
        };
        let frames = |max: u16, from: u16, to: u16| -> Vec<u16> { (0..300).map(|f| crate::show::bar_value(max, from, to, f)).take_while(|v| *v != to).chain([to]).collect() };
        let mut seen = Vec::new();
        // The moves that heal the user.
        for m in ["MOVE_RECOVER", "MOVE_REST", "MOVE_GIGA_DRAIN"] {
            if !runs_today(&all, m) {
                seen.push(format!("{m} is not built"));
                continue;
            }
            let (mut b, d2) = engine_battle(&d, &all, 4, &[m, "MOVE_GROWL"], &["MOVE_GROWL"]);
            b.mons[1].hp = b.mons[1].stats[0];
            b.mons[0].hp = b.mons[0].stats[0] / 3;
            let (from, max) = (b.mons[0].hp, b.mons[0].stats[0]);
            b.play(&d2, 0).unwrap();
            let to = b.mons[0].hp;
            if to <= from {
                seen.push(format!("{m} did not heal ({from} -> {to}): {:?}", b.log));
            } else if !rises(&b, 0, from, to) {
                seen.push(format!("{m}: no bar runs up {from} -> {to}: {:?}", b.show_events()));
            } else if frames(max, from, to).len() < 3 {
                seen.push(format!("{m}: the bar takes under 3 frames"));
            }
        }
        // The turn's end: LEFTOVERS and an ORAN BERRY.
        let mut b = Battle::new(&d, 5);
        b.flags = 3;
        b.is_wild = true;
        b.mons[0] = mon(&d, "Pidgey", 30, &["MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
        b.mons[0].hp = 10;
        b.mons[0].held_item = Some("ITEM_LEFTOVERS".into());
        b.mons[0].held_item_name = "LEFTOVERS".into();
        b.mons[1].hp = b.mons[1].stats[0] / 2;
        b.mons[1].held_item = Some("ITEM_ORAN_BERRY".into());
        b.mons[1].held_item_name = "ORAN BERRY".into();
        let (hp0, hp1) = (b.mons[0].hp, b.mons[1].hp);
        end_of_turn(&mut b, &all).unwrap();
        for (what, side, from, to) in [("LEFTOVERS", 0u8, hp0, b.mons[0].hp), ("ORAN BERRY", 1u8, hp1, b.mons[1].hp)] {
            if !rises(&b, side, from, to) {
                seen.push(format!("{what}: no bar runs up {from} -> {to}: {:?}", b.show_events()));
            }
        }
        assert!(seen.is_empty(), "{seen:#?}");
    }
    /// The owner's 0.17.4 find ("Player defeated Lt. Surge"): every battle string that holds {B_PLAYER_NAME}, or FireRed's own "Player" where
    /// a name goes, is said with the save's name ("ASH") and never with the word; and the two lines that end a trainer battle too.
    #[test]
    fn every_battle_string_with_the_player_in_it_says_the_saves_name() {
        let (_d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let mut held = 0;
        for (id, raw) in &all.strings {
            if !raw.contains("{B_PLAYER_NAME}") {
                continue;
            }
            held += 1;
            let said = name_the_player(raw, "ASH");
            assert!(said.contains("ASH"), "{id}: {said}");
            assert!(!said.contains("Player") && !said.contains("{B_PLAYER_NAME}"), "{id}: {said}");
        }
        assert!(held >= 10, "the census saw {held} strings");
        assert_eq!(trainer_end_line(true, "ASH", "LT.SURGE"), "ASH defeated\nLT.SURGE!");
        assert_eq!(trainer_end_line(false, "ASH", "LT.SURGE"), "ASH lost against\nLT.SURGE!");
        assert_eq!(string_pages("STRINGID_PLAYERDEFEATEDTRAINER1", "ASH")[0], "ASH defeated\n{B_TRAINER1_CLASS} {B_TRAINER1_NAME}!");
    }

    /// A played battle on the new engine with some of the whole data's moves added to today's 52.
    fn engine_battle(d: &battle::Data, all: &BattleData, seed: u32, mine: &[&str], theirs: &[&str]) -> (Battle, battle::Data) {
        let mut d = d.clone();
        for m in mine.iter().chain(theirs) {
            d.moves.insert(m.to_string(), move_of(all, m).unwrap());
        }
        let mut b = Battle::new(&d, seed);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, mine, all);
        b.mons[1] = mon(&d, "Pidgey", 40, theirs, all);
        b.mons[0].stats[3] = 999; // the player moves first
        (b, d)
    }

    /// M3: a two-turn move charges with FireRed's line and one PP, then hits on the next turn whatever the player
    /// picks, without spending a PP; SKULL BASH raises DEFENSE as it charges; a locked foe is not asked what to do.
    #[test]
    fn two_turn_moves_charge_then_hit() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        for m in ["MOVE_RAZOR_WIND", "MOVE_SKULL_BASH", "MOVE_SKY_ATTACK", "MOVE_SOLAR_BEAM", "MOVE_HYPER_BEAM"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let (mut b, d2) = engine_battle(&d, &all, 3, &["MOVE_RAZOR_WIND", "MOVE_GROWL"], &["MOVE_GROWL"]);
        let (pp, hp) = (b.mons[0].pp[0], b.mons[1].hp);
        b.play(&d2, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "BULBASAUR whipped up a whirlwind!"), "{:?}", b.log);
        assert_eq!((b.mons[0].pp[0], b.mons[1].hp), (pp - 1, hp), "{:?}", b.log);
        assert_ne!(b.mons[0].status2 & (1 << 12), 0);
        // The look's rule (0.11.0 L1): the first turn's animation event says it is the charge.
        let razor = |charging: bool| b.show_events().iter().any(|e| matches!(e, crate::show::ShowEvent::AttackAnimation { move_id, charging: c, plays: true, side: 0, .. } if move_id == "MOVE_RAZOR_WIND" && *c == charging));
        assert!(razor(true) && !razor(false), "{:?}", b.show_events());
        // Next turn the player picks GROWL; RAZOR WIND comes instead, with no PP spent.
        b.play(&d2, 1).unwrap();
        assert!(b.log.iter().any(|l| l == "BULBASAUR used RAZOR WIND!"), "{:?}", b.log);
        assert!(b.show_events().iter().any(|e| matches!(e, crate::show::ShowEvent::AttackAnimation { move_id, charging: false, plays: true, side: 0, .. } if move_id == "MOVE_RAZOR_WIND")), "{:?}", b.show_events());
        assert!(!b.log.iter().any(|l| l.contains("BULBASAUR used GROWL")), "{:?}", b.log);
        assert_eq!((b.mons[0].pp[0], b.mons[0].pp[1]), (pp - 1, all.moves["MOVE_GROWL"].pp as u8));
        assert_eq!(b.mons[0].status2 & (1 << 12), 0);
        // SKULL BASH: DEFENSE up as it charges.
        let (mut b, d2) = engine_battle(&d, &all, 3, &["MOVE_SKULL_BASH"], &["MOVE_GROWL"]);
        b.play(&d2, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "BULBASAUR lowered its head!") && b.log.iter().any(|l| l == "BULBASAUR's DEFENSE rose!"), "{:?}", b.log);
        assert_eq!(b.mons[0].stages[1], 7);
        // A foe locked into RAZOR WIND: the AI is not asked on its second turn (no draw for it).
        let (mut b, d2) = engine_battle(&d, &all, 9, &["MOVE_GROWL"], &["MOVE_RAZOR_WIND", "MOVE_GROWL"]);
        b.mons[1].status2 |= 1 << 12;
        b.locked_move[1] = Some("MOVE_RAZOR_WIND".into());
        b.last_ai = None;
        b.play(&d2, 0).unwrap();
        assert!(b.last_ai.is_none(), "the AI was asked");
        assert!(b.log.iter().any(|l| l.ends_with("PIDGEY used RAZOR WIND!")), "{:?}", b.log);
    }

    /// The owner's find of 2026-12-07 (a DIG's second turn still showed the menu): a battler locked into a move is never asked (battle_main.c
    /// HandleTurnActionSelectionState 3118-3124: STATUS2_MULTIPLETURNS or STATUS2_RECHARGE). Every class of lock, from the first turn that
    /// begins it: the charge-then-hit moves, the rampages, ROLLOUT and ICE BALL, UPROAR, BIDE and the recharge of HYPER BEAM. `double_auto` is
    /// what the screens read to skip the menu.
    #[test]
    fn every_class_of_locked_move_is_chosen_for_the_player() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let classes: [(&str, &[&str]); 5] = [
            ("charge", &["MOVE_DIG", "MOVE_FLY", "MOVE_DIVE", "MOVE_SOLAR_BEAM", "MOVE_SKULL_BASH", "MOVE_SKY_ATTACK", "MOVE_RAZOR_WIND"]),
            ("rampage", &["MOVE_THRASH", "MOVE_PETAL_DANCE", "MOVE_OUTRAGE"]),
            ("rollout", &["MOVE_ROLLOUT", "MOVE_ICE_BALL"]),
            ("uproar and bide", &["MOVE_UPROAR", "MOVE_BIDE"]),
            ("recharge", &["MOVE_HYPER_BEAM"]),
        ];
        let mut missing = Vec::new();
        for (class, moves) in classes {
            for m in moves {
                if !runs_today(&all, m) {
                    missing.push(format!("{class}: {m} is not built"));
                    continue;
                }
                // Some seed lets the first turn start the lock (a rampage or a recharge needs its hit).
                let locked = (1..60).any(|seed| {
                    let (mut b, d2) = engine_battle(&d, &all, seed, &[m, "MOVE_GROWL"], &["MOVE_GROWL"]);
                    b.mons[1].stats[0] = 999;
                    b.mons[1].hp = 999;
                    b.play(&d2, 0).is_ok() && b.mons[0].hp > 0 && b.menu_skipped(0)
                });
                if !locked {
                    missing.push(format!("{class}: {m} never locks its user"));
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    /// M3: HYPER BEAM: after a hit the next turn goes to "must recharge!" (no move, not asked), then the player
    /// chooses again; after a miss there is nothing to recharge. A flinch ends a charging move (CANCELLER_FLINCH).
    #[test]
    fn recharge_takes_the_next_turn_and_a_flinch_ends_a_charge() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let mut checked = [false; 2];
        for seed in 1..60 {
            let (mut b, d2) = engine_battle(&d, &all, seed, &["MOVE_HYPER_BEAM", "MOVE_GROWL"], &["MOVE_GROWL"]);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.play(&d2, 0).unwrap();
            let hit = b.mons[1].hp < 999;
            checked[usize::from(hit)] = true;
            b.play(&d2, 1).unwrap();
            if hit {
                assert!(b.log.iter().any(|l| l == "BULBASAUR must recharge!"), "{:?}", b.log);
                assert!(!b.log.iter().any(|l| l.starts_with("BULBASAUR used")), "{:?}", b.log);
                b.play(&d2, 1).unwrap();
                assert!(b.log.iter().any(|l| l == "BULBASAUR used GROWL!"), "{:?}", b.log);
            } else {
                assert!(b.log.iter().any(|l| l == "BULBASAUR used GROWL!"), "{:?}", b.log);
            }
        }
        assert_eq!(checked, [true, true]);
        // A flinch on the second turn of a charge (a faster BITE): the move is lost and the lock ends.
        let mut seen = false;
        for seed in 1..400 {
            let (mut b, d2) = engine_battle(&d, &all, seed, &["MOVE_BITE"], &["MOVE_RAZOR_WIND", "MOVE_GROWL"]);
            b.mons[0] = mon(&d2, "Bulbasaur", 20, &["MOVE_BITE"], &all);
            b.mons[0].stats[3] = 999;
            b.mons[1].status2 |= 1 << 12;
            b.locked_move[1] = Some("MOVE_RAZOR_WIND".into());
            b.play(&d2, 0).unwrap();
            if b.log.iter().any(|l| l.ends_with("flinched!")) {
                assert_eq!(b.mons[1].status2 & (1 << 12), 0, "{:?}", b.log);
                assert!(!b.log.iter().any(|l| l.contains("used RAZOR WIND")), "{:?}", b.log);
                seen = true;
                break;
            }
        }
        assert!(seen, "no flinch in 400 seeds");
    }

    /// End of turn (M3): the faster battler's damage comes first and the turn goes on past a faint (ENDTURN_ORDER,
    /// DoBattlerEndTurnEffects); SAFEGUARD's end comes before the damage, with FireRed's line; the turn's own random
    /// number is drawn last; a speed tie draws for the order. Today's rules go player first and stop at a faint
    /// (M4 note 11).
    #[test]
    fn the_end_of_the_turn_follows_firered_s_order() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 2);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 16, &["MOVE_GROWL"], &all);
        b.mons[1] = mon(&d, "Charmander", 16, &["MOVE_GROWL"], &all);
        b.mons[0].stats[3] = 10;
        b.mons[1].stats[3] = 50;
        b.mons[0].status = 1 << 4; // burned
        b.mons[1].status = 1 << 3; // poisoned
        b.mons[0].hp = 1;
        b.safeguard_turns[0] = 1;
        b.chosen_move = [Some("MOVE_GROWL".into()), Some("MOVE_GROWL".into()), None, None];
        b.log.clear();
        let (hp1, calls) = (b.mons[1].hp, b.rng.calls);
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(
            b.log,
            vec![
                "Ally's party is no longer protected by SAFEGUARD!".to_string(),
                "Foe CHARMANDER is hurt by poison!".to_string(),
                "BULBASAUR is hurt by its burn!".to_string(),
            ]
        );
        assert_eq!((b.mons[0].hp, b.mons[1].hp), (0, hp1 - (b.mons[1].stats[0] / 8).max(1)));
        assert_eq!(b.rng.calls - calls, 1, "gRandomTurnNumber only");
        // A speed tie draws once more, for the order.
        b.mons[0].stats[3] = 50;
        b.mons[0].hp = b.mons[0].stats[0];
        let calls = b.rng.calls;
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.rng.calls - calls, 2);
        // E-1b: a curse's end of turn is built (a quarter of the most HP).
        b.mons[1].status2 |= 1 << 28;
        let hp = b.mons[1].hp;
        end_of_turn(&mut b, &all).unwrap();
        assert!(b.mons[1].hp < hp || hp == 0, "{:?}", b.log);
    }

    /// M3: WRAP traps for three to six turns from one draw, with the trapping move's line; each end of turn takes
    /// a sixteenth ("is hurt by WRAP!") until the last, "was freed from WRAP!"; the trap keeps it from switching.
    #[test]
    fn wrap_traps_then_frees_with_firered_s_lines() {
        let (d, all) = data();
        let b = first_seed(
            &d,
            &all,
            |b| {
                b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_WRAP"], &all);
                b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            },
            |_, out| out.hit,
            true,
        );
        let mut b = b;
        let turns = (b.mons[1].status2 >> 13) & 7;
        assert!((3..=6).contains(&turns), "{turns}");
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY was WRAPPED by BULBASAUR!"), "{:?}", b.log);
        assert_eq!(b.wrapped_move[1].as_deref(), Some("MOVE_WRAP"));
        b.chosen_move = [Some("MOVE_WRAP".into()), Some("MOVE_GROWL".into()), None, None];
        let sixteenth = (b.mons[1].stats[0] / 16).max(1);
        for left in (0..turns).rev() {
            b.log.clear();
            let hp = b.mons[1].hp;
            end_of_turn(&mut b, &all).unwrap();
            if left > 0 {
                assert_eq!((b.log.as_slice(), hp - b.mons[1].hp), (&["Foe PIDGEY is hurt by WRAP!".to_string()][..], sixteenth));
            } else {
                assert_eq!((b.log.as_slice(), hp), (&["Foe PIDGEY was freed from WRAP!".to_string()][..], b.mons[1].hp));
            }
        }
        assert_eq!(b.mons[1].status2 & (0b111 << 13), 0);
        // A trap ends when the one that set it leaves (SwitchInClearSetData).
        b.mons[1].status2 |= 4 << 13;
        b.wrapped_move[1] = Some("MOVE_WRAP".into());
        b.send_in(&d, 0, mon(&d, "Charmander", 20, &["MOVE_GROWL"], &all)).unwrap();
        assert_eq!((b.mons[1].status2 & (0b111 << 13), b.wrapped_move[1].clone()), (0, None));
    }

    /// M3: LEECH SEED seeds for the user ("was seeded!"), fails on GRASS ("It doesn't affect") and on one already
    /// seeded; each end of turn the seeded one loses an eighth and the user gains what it lost; LIQUID OOZE turns
    /// the gain into a loss.
    #[test]
    fn leech_seed_drains_at_the_end_of_the_turn() {
        let (d, all) = data();
        let seeded = |grass: bool| {
            first_seed(
                &d,
                &all,
                |b| {
                    b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_LEECH_SEED"], &all);
                    b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
                    if grass {
                        b.mons[1].types = [12, 12];
                    }
                },
                |b, _| !b.log.iter().any(|l| l.contains("evaded")),
                true,
            )
        };
        let b = seeded(true);
        assert_eq!(b.mons[1].status3, 0);
        assert!(b.log.iter().any(|l| l.starts_with("It doesn't affect")), "{:?}", b.log);
        let mut b = seeded(false);
        assert_eq!(b.mons[1].status3, (1 << 2) | 0, "seeded for side 0");
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY was seeded!"), "{:?}", b.log);
        // Seeding again fails.
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().rev().take(1).any(|l| l == "Foe PIDGEY evaded the attack!"), "{:?}", b.log);
        // The drain.
        b.chosen_move = [Some("MOVE_LEECH_SEED".into()), Some("MOVE_GROWL".into()), None, None];
        b.mons[0].hp = 1;
        let (hp1, eighth) = (b.mons[1].hp, (b.mons[1].stats[0] / 8).max(1));
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!((b.mons[1].hp, b.mons[0].hp), (hp1 - eighth, 1 + eighth));
        assert_eq!(b.log, vec!["Foe PIDGEY's health is sapped by LEECH SEED!".to_string()]);
        // The animation names the seeder in its argument (battle_util.c 798: animArg1 = gBattlerTarget), side 0 here.
        assert!(
            b.show_events().iter().any(|e| matches!(e, crate::show::ShowEvent::PlayAnimation { side: 1, anim, arg: 0 } if anim == "B_ANIM_LEECH_SEED_DRAIN")),
            "{:?}",
            b.show_events()
        );
        // LIQUID OOZE (64): the user loses it instead.
        b.mons[1].ability = 64;
        b.mons[0].hp = 30;
        let hp1 = b.mons[1].hp;
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!((b.mons[1].hp, b.mons[0].hp), (hp1 - eighth, 30 - eighth));
        assert_eq!(b.log, vec!["It sucked up the LIQUID OOZE!".to_string()]);
    }

    /// M3: MOVEEND_ON_DAMAGE_ABILITIES. A contact hit on STATIC, POISON POINT or FLAME BODY paralyses, poisons or
    /// burns its user one time in three, with the ability's line; EFFECT SPORE one in ten (sleep, poison or
    /// paralysis); never for a move without contact; the user's SAFEGUARD and SHIELD DUST do not stop it.
    #[test]
    fn contact_abilities_give_their_status() {
        let (d, all) = data();
        let go = |m: &str, ability: u8, seed: u32, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &[m], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].ability = ability;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log: Vec<String> = b.log.iter().map(|l| l.replace('\n', " ")).collect();
            (b, log)
        };
        let count =|ability: u8, m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut seen = std::collections::BTreeMap::<u32, usize>::new();
            let mut line = String::new();
            for seed in 1..=600 {
                let (b, log) = go(m, ability, seed, prep);
                if b.mons[0].status != 0 {
                    *seen.entry(if b.mons[0].status & 7 != 0 { 1 } else { b.mons[0].status }).or_default() += 1;
                    line = log.last().cloned().unwrap_or_default();
                }
            }
            (seen, line)
        };
        for (ability, bit, name) in [(9u8, 1u32 << 6, "STATIC"), (38, 1 << 3, "POISON POINT"), (49, 1 << 4, "FLAME BODY")] {
            let (seen, line) = count(ability, "MOVE_TACKLE", &|_| {});
            println!("{name}: {seen:?} {line}");
            assert_eq!(seen.keys().copied().collect::<Vec<_>>(), vec![bit], "{name}");
            assert!((140..260).contains(&seen[&bit]), "{name}: {seen:?} of 600");
            assert!(line.contains(name) && line.contains("RATTATA"), "{name}: {line}");
            let (none, _) = count(ability, "MOVE_EMBER", &|_| {});
            assert!(none.is_empty(), "{name} without contact: {none:?}");
            let (guarded, _) = count(ability, "MOVE_TACKLE", &|b| {
                b.safeguard_turns[0] = 5;
                b.mons[0].ability = 19;
            });
            assert!(!guarded.is_empty(), "{name} through SAFEGUARD and SHIELD DUST");
        }
        let (seen, line) = count(27, "MOVE_TACKLE", &|_| {});
        println!("EFFECT SPORE: {seen:?} {line}");
        assert_eq!(seen.keys().copied().collect::<Vec<_>>(), vec![1, 1 << 3, 1 << 6], "{seen:?}");
        let all_hits: usize = seen.values().sum();
        assert!((30..95).contains(&all_hits), "EFFECT SPORE: {all_hits} of 600");
    }

    /// TARGET_TURN_DAMAGED is this action's record (gSpecialStatuses, cleared after each action), not the turn's
    /// (gProtectStructs, COUNTER's): a target damaged earlier in the turn but not in this action gives nothing.
    #[test]
    fn a_contact_ability_needs_damage_in_this_action() {
        let (d, all) = data();
        let mut given = [0; 2];
        for seed in 1..=300 {
            for now in [false, true] {
                let mut b = Battle::new(&d, seed);
                b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
                b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
                b.mons[1].ability = 9; // STATIC
                b.physical_dmg[1] = 20; // from earlier in the turn
                let mut r = new_run(0, 0, "MOVE_TACKLE".into(), move_of(&all, "MOVE_TACKLE").unwrap(), false);
                r.foe = 1;
                r.damaged[1] = now;
                given[usize::from(now)] += usize::from(on_damage_ability(&mut b, &all, &mut r).is_some());
            }
        }
        assert_eq!(given[0], 0, "no damage in this action, no STATIC");
        assert!((70..130).contains(&given[1]), "{given:?}: one in three with it");
    }

    /// M3: REFLECT, LIGHT SCREEN and MIST. Five turns on the user's side with their lines ("But it failed!" when
    /// up); REFLECT halves a physical hit and LIGHT SCREEN a special one (not a critical one), before the +2;
    /// MIST stops the foe's stat drops with its line; each wears off with "<side>'s <move> wore off!".
    #[test]
    fn reflect_light_screen_and_mist() {
        let (d, all) = data();
        for m in ["MOVE_REFLECT", "MOVE_LIGHT_SCREEN", "MOVE_MIST"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let use_it = |m: &str| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.chosen_move = [Some(m.into()), Some("MOVE_GROWL".into()), None, None];
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            b
        };
        let mut b = use_it("MOVE_REFLECT");
        assert_eq!((b.reflect_turns[0], b.log.last().map(|l| l.replace('\n', " "))), (5, Some("Ally's REFLECT raised DEFENSE!".to_string())));
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.last().map(String::as_str), Some("But it failed!"));
        for _ in 0..4 {
            b.log.clear();
            end_of_turn(&mut b, &all).unwrap();
            assert!(b.log.is_empty(), "{:?}", b.log);
        }
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>(), vec!["Ally's REFLECT wore off!"]);
        let b = use_it("MOVE_LIGHT_SCREEN");
        assert_eq!((b.light_screen_turns[0], b.log.last().map(|l| l.replace('\n', " "))), (5, Some("Ally's LIGHT SCREEN raised SP. DEF!".to_string())));
        // MIST: the foe's GROWL does nothing, with MIST's line.
        let mut b = use_it("MOVE_MIST");
        assert_eq!(b.mist_turns[0], 5);
        b.log.clear();
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(b.mons[0].stages[0], 6);
        assert_eq!(b.log.last().map(String::as_str), Some("BULBASAUR is protected by MIST!"), "{:?}", b.log);
        // The halving, by the branch: same draws with and without the screen; a critical hit ignores it.
        let hit = |m: &str, reflect: bool, light: bool| {
            let mut b = Battle::new(&d, 3);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 50, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 50, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.mons[1].ability = 4; // BATTLE ARMOR: no critical hit
            b.reflect_turns[1] = if reflect { 5 } else { 0 };
            b.light_screen_turns[1] = if light { 5 } else { 0 };
            run_move(&mut b, &all, 0, 0).unwrap();
            999 - b.mons[1].hp
        };
        let (tackle, tackle_r, tackle_l) = (hit("MOVE_TACKLE", false, false), hit("MOVE_TACKLE", true, false), hit("MOVE_TACKLE", false, true));
        assert!(tackle_r < tackle && tackle_r * 2 <= tackle + 3 && tackle_l == tackle, "{tackle} {tackle_r} {tackle_l}");
        let (ember, ember_l, ember_r) = (hit("MOVE_EMBER", false, false), hit("MOVE_EMBER", false, true), hit("MOVE_EMBER", true, false));
        assert!(ember_l < ember && ember_l * 2 <= ember + 3 && ember_r == ember, "{ember} {ember_l} {ember_r}");
    }

    /// M3: DISABLE shuts off the target's last move for 2 to 5 turns (one draw) with its line, or fails without
    /// one; the disabled move stops at the canceller ("is disabled!"); the end of the turn counts it down to "is
    /// disabled no more!"; a Pokemon whose only move is disabled STRUGGLES.
    #[test]
    fn disable_and_its_turns() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_DISABLE"), "{:?}", missing(&all, "MOVE_DISABLE", BUILT));
        let flat = |log: &[String]| log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let mut b = Battle::new(&d, 11);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_DISABLE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(flat(&b.log).last().map(String::as_str), Some("But it failed!"), "no last move yet");
        b.mons[1].last_move = Some("MOVE_TACKLE".into());
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(flat(&b.log).last().map(String::as_str), Some("Foe PIDGEY's TACKLE was disabled!"), "{:?}", b.log);
        assert!(b.disabled_move[1].as_deref() == Some("MOVE_TACKLE") && (2..=5).contains(&b.disable_timer[1]));
        b.log.clear();
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(flat(&b.log), vec!["Foe PIDGEY's TACKLE is disabled!"]);
        let turns = b.disable_timer[1];
        for _ in 1..turns {
            end_of_turn(&mut b, &all).unwrap();
            assert!(b.disabled_move[1].is_some());
        }
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert!(b.disabled_move[1].is_none() && flat(&b.log).contains(&"Foe PIDGEY is disabled no more!".to_string()), "{:?}", b.log);
    }

    /// M3: MEAN LOOK keeps the target from running (once; "can't escape now!"), FOCUS ENERGY pumps once,
    /// NIGHTMARE only works on a sleeper and costs it a quarter of its HP at each end of turn while it sleeps.
    #[test]
    fn mean_look_focus_energy_and_nightmare() {
        let (d, all) = data();
        for m in ["MOVE_MEAN_LOOK", "MOVE_BLOCK", "MOVE_SPIDER_WEB", "MOVE_FOCUS_ENERGY", "MOVE_NIGHTMARE"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let fight = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 5);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log = b.log.clone();
            (b, log)
        };
        let (b, log) = fight("MOVE_MEAN_LOOK", &|_| {});
        assert!(b.mons[1].status2 & (1 << 26) != 0, "{log:?}");
        let (_, log) = fight("MOVE_MEAN_LOOK", &|b| b.mons[1].status2 |= 1 << 26);
        assert_eq!(log.last().map(String::as_str), Some("But it failed!"));
        let (b, _) = fight("MOVE_FOCUS_ENERGY", &|_| {});
        assert!(b.mons[0].status2 & (1 << 20) != 0);
        let (_, log) = fight("MOVE_FOCUS_ENERGY", &|b| b.mons[0].status2 |= 1 << 20);
        assert_eq!(log.last().map(String::as_str), Some("But it failed!"));
        let (_, log) = fight("MOVE_NIGHTMARE", &|_| {});
        assert_eq!(log.last().map(String::as_str), Some("But it failed!"), "awake");
        let (mut b, log) = fight("MOVE_NIGHTMARE", &|b| b.mons[1].status = 3);
        assert!(b.mons[1].status2 & (1 << 27) != 0, "{log:?}");
        let (hp, quarter) = (b.mons[1].hp, (b.mons[1].stats[0] / 4).max(1));
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].hp, hp - quarter);
        b.mons[1].status = 0;
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].status2 & (1 << 27), 0, "awake, the nightmare ends");
    }

    /// Review (batch 1): with both last Pokemon down by DESTINY BOND both faint lines are said, the taker's first,
    /// and it is the player's loss; a failed run and a ball end the FURY CUTTER count; the player's refusal is the
    /// last limit that applies (TAUNT over TORMENT over DISABLE), and only TORMENT's ends a multi-turn count.
    #[test]
    fn destiny_bond_faints_both_and_the_refusals_follow_the_source() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        // The player's RATTATA (faster) bonds; the wild PIDGEY's TACKLE faints it and is taken too.
        let mut b = Battle::new(&d, 3);
        b.flags = 3;
        b.is_wild = true;
        b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_DESTINY_BOND"], &all);
        b.mons[1] = mon(&d, "Pidgey", 10, &["MOVE_TACKLE"], &all);
        b.mons[0].hp = 1;
        b.play(&d, 0).unwrap();
        let at = |p: &dyn Fn(&str) -> bool| b.log.iter().position(|l| p(l));
        let took = at(&|l| l.ends_with("with it!") && l.contains(" took "));
        let foe = at(&|l| l == b.fainted_line(1));
        let mine = at(&|l| l == b.fainted_line(0));
        assert!(took.is_some() && took < foe && foe < mine, "{:?}", b.log);
        assert_eq!((b.mons[0].hp, b.mons[1].hp, b.winner), (0, 0, Some(1)));
        // A failed run ends the FURY CUTTER count.
        let mut r = Battle::new(&d, 3);
        r.is_wild = true;
        r.mons[0] = mon(&d, "Rattata", 5, &["MOVE_TACKLE"], &all);
        r.mons[1] = mon(&d, "Pidgey", 50, &["MOVE_TACKLE"], &all);
        r.fury_cutter[0] = 2;
        for _ in 0..20 {
            if r.run() == battle::RunResult::Failed {
                break;
            }
            r.winner = None;
            r.fled = false;
        }
        assert_eq!(r.fury_cutter[0], 0);
        // The refusals: DISABLE alone, then TORMENT's line over it, then TAUNT's over both.
        let mut c = Battle::new(&d, 3);
        c.flags = 3;
        c.mons[0] = mon(&d, "Rattata", 20, &["MOVE_GROWL", "MOVE_TACKLE"], &all);
        c.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
        c.disabled_move[0] = Some("MOVE_GROWL".into());
        let says = |c: &mut Battle| c.play(&d, 0).unwrap_err();
        assert_eq!(says(&mut c), "RATTATA's GROWL is disabled!");
        c.mons[0].status2 |= STATUS2_TORMENT;
        c.last_resulting_move[0] = Some("MOVE_GROWL".into());
        c.fury_cutter[0] = 1;
        assert_eq!(says(&mut c), "RATTATA can't use the same move in a row due to the TORMENT!");
        assert_eq!(c.fury_cutter[0], 0, "CancelMultiTurnMoves on the TORMENT refusal");
        c.taunt_timer[0] = 2;
        assert_eq!(says(&mut c), "RATTATA can't use GROWL after the TAUNT!");
    }

    /// DISABLE and SPITE look for the last move among the four (battle_script_commands.c 7617-7640, 7943-7993):
    /// STRUGGLE never is one, so both fail on a Pokemon that STRUGGLED, even while its STRUGGLE slot is there.
    #[test]
    fn disable_and_spite_fail_on_struggle() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        for m in ["MOVE_DISABLE", "MOVE_SPITE"] {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
            b.mons[1].moves.push(battle::STRUGGLE.into());
            // PP 10, so SPITE (which needs more than 1) would have something to take if it found STRUGGLE.
            b.mons[1].pp.push(10);
            b.mons[1].last_move = Some(battle::STRUGGLE.into());
            b.last_resulting_move[1] = Some(battle::STRUGGLE.into());
            run_move(&mut b, &all, 0, 0).unwrap();
            assert!(b.log.iter().any(|l| l == "But it failed!"), "{m}: {:?}", b.log);
            if m == "MOVE_DISABLE" {
                assert!(b.disabled_move[1].is_none(), "{m}: {:?}", b.log);
            } else {
                assert_eq!(b.mons[1].pp[1], 10, "SPITE took no PP: {:?}", b.log);
                assert!(!b.log.iter().any(|l| l.starts_with("Reduced")), "{:?}", b.log);
            }
        }
    }

    /// Review F2: under ENCORE a trainer's AI is not asked (battle_main.c 3155-3160): no decision is recorded.
    #[test]
    fn an_encored_trainer_foe_is_not_asked() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let mut b = Battle::new(&d, 3);
        b.flags = 3;
        b.is_wild = false;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_GROWL"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL", "MOVE_TACKLE"], &all);
        b.encored_move[1] = Some("MOVE_GROWL".into());
        b.encore_pos[1] = 0;
        b.encore_timer[1] = 4;
        b.play(&d, 0).unwrap();
        assert!(b.last_ai.is_none(), "the AI ran under ENCORE");
        assert_eq!(b.chosen_move[1].as_deref(), Some("MOVE_GROWL"));
    }

    /// Review F1: an ENCORE that moves first takes hold in the same turn (HandleAction_UseMove, battle_main.c
    /// 3994-3999): the slower foe chose TACKLE, its last move was GROWL, so it uses GROWL now and GROWL's PP drops.
    #[test]
    fn encore_takes_hold_in_the_turn_it_is_used() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        for seed in 1..=8 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_ENCORE"], &all);
            b.mons[1] = mon(&d, "Pidgey", 10, &["MOVE_GROWL", "MOVE_TACKLE"], &all);
            b.last_resulting_move[1] = Some("MOVE_GROWL".into());
            b.mons[1].last_move = Some("MOVE_GROWL".into());
            let growl_pp = b.mons[1].pp[0];
            b.play(&d, 0).unwrap();
            if b.encored_move[1].is_none() || b.chosen_move[1].as_deref() != Some("MOVE_TACKLE") {
                continue; // ENCORE missed, or the wild foe chose GROWL itself: nothing to show this seed
            }
            assert!(b.log.iter().any(|l| l == "Foe PIDGEY used GROWL!" || l == "Wild PIDGEY used GROWL!"), "seed {seed}: {:?}", b.log);
            assert!(!b.log.iter().any(|l| l.ends_with("used TACKLE!")), "seed {seed}: {:?}", b.log);
            assert_eq!(b.mons[1].pp[0], growl_pp - 1, "GROWL's PP pays");
            return;
        }
        panic!("no seed showed ENCORE taking hold");
    }

    /// M3: ENCORE: the target's last move for 3 to 6 turns; its other moves are limited (the AI's view and
    /// STRUGGLE), its choice is made for it, and the end of turn says "ENCORE ended!"; it fails on a move not used.
    #[test]
    fn encore_holds_the_last_move_and_ends() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_ENCORE"), "{:?}", missing(&all, "MOVE_ENCORE", BUILT));
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_ENCORE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL", "MOVE_TACKLE"], &all);
        // Nothing used yet: it fails.
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.encored_move[1].is_none() && b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
        run_move(&mut b, &all, 1, 0).unwrap();
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(!b.log.iter().any(|l| l.contains("missed")), "seed 7 hits: {:?}", b.log);
        assert_eq!(b.encored_move[1].as_deref(), Some("MOVE_GROWL"), "{:?}", b.log);
        assert!((3..=6).contains(&b.encore_timer[1]));
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY got an ENCORE!"), "{:?}", b.log);
        assert_eq!(b.encore_slot(1), Some(0));
        assert_eq!(b.ai_view().user_limited, [false, true, false, false], "TACKLE is ruled out");
        assert!(b.ai_view().encored[0]);
        // The end of turn counts it down to its line.
        let turns = b.encore_timer[1];
        b.log.clear();
        for _ in 0..turns {
            end_of_turn(&mut b, &all).unwrap();
        }
        assert!(b.encored_move[1].is_none() && b.encore_timer[1] == 0);
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY's ENCORE ended!"), "{:?}", b.log);
        // A switch clears it.
        b.encored_move[1] = Some("MOVE_GROWL".into());
        b.encore_timer[1] = 3;
        let fresh = b.mons[1].clone();
        b.switch_in(&d, 1, fresh).unwrap();
        assert!(b.encored_move[1].is_none() && b.encore_timer[1] == 0);
    }

    /// M3: TORMENT: the move used last cannot be chosen again (the AI's limited slot), until a switch; a second
    /// TORMENT fails.
    #[test]
    fn torment_rules_out_the_last_move() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_TORMENT"), "{:?}", missing(&all, "MOVE_TORMENT", BUILT));
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TORMENT"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE", "MOVE_GROWL"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_ne!(b.mons[1].status2 & STATUS2_TORMENT, 0, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY was subjected to TORMENT!"), "{:?}", b.log);
        assert_eq!(b.ai_view().user_limited, [false; 4], "nothing used yet");
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(b.ai_view().user_limited, [true, false, false, false]);
        run_move(&mut b, &all, 1, 1).unwrap();
        assert_eq!(b.ai_view().user_limited, [false, true, false, false]);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
        // A switch ends it.
        let fresh = b.mons[1].clone();
        b.switch_in(&d, 1, fresh).unwrap();
        assert_eq!(b.mons[1].status2 & STATUS2_TORMENT, 0);
    }

    /// M3: TAUNT: 2 turns with no move without power ("can't use X after the TAUNT!"), counted down at the turn's
    /// end; a second TAUNT while it runs fails.
    #[test]
    fn taunt_stops_moves_without_power_for_two_turns() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_TAUNT"), "{:?}", missing(&all, "MOVE_TAUNT", BUILT));
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TAUNT"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL", "MOVE_TACKLE"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        if b.log.iter().any(|l| l.contains("missed")) {
            return;
        }
        assert_eq!(b.taunt_timer[1], 2, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY fell for the TAUNT!"), "{:?}", b.log);
        b.log.clear();
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(b.mons[0].stages[0], 6, "GROWL stopped: {:?}", b.log);
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY can't use GROWL after the TAUNT!"), "{:?}", b.log);
        let hp = b.mons[0].hp;
        run_move(&mut b, &all, 1, 1).unwrap();
        assert!(b.mons[0].hp < hp || b.log.iter().any(|l| l.contains("missed")), "TACKLE goes on: {:?}", b.log);
        // A second TAUNT fails while it runs.
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.taunt_timer[1], 1);
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.taunt_timer[1], 0);
        b.log.clear();
        run_move(&mut b, &all, 1, 0).unwrap();
        assert!(!b.log.iter().any(|l| l.contains("TAUNT")), "{:?}", b.log);
    }

    /// M3: DESTINY BOND: the user's faint by the foe's move takes the foe too ("took X with it!"); it ends when its
    /// user moves again.
    #[test]
    fn destiny_bond_takes_the_foe_and_ends_on_the_next_move() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_DESTINY_BOND"), "{:?}", missing(&all, "MOVE_DESTINY_BOND", BUILT));
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_DESTINY_BOND", "MOVE_GROWL"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_ne!(b.mons[0].status2 & STATUS2_DESTINY_BOND, 0);
        assert!(b.log.iter().any(|l| l == "RATTATA is trying to take its foe with it!"), "{:?}", b.log);
        // Its next move ends it, before anything else (CANCELLER_FLAGS).
        let mut later = b.clone();
        run_move(&mut later, &all, 0, 1).unwrap();
        assert_eq!(later.mons[0].status2 & STATUS2_DESTINY_BOND, 0);
        // The foe's hit that faints it takes the foe too (TACKLE never misses at these stages).
        b.mons[0].hp = 1;
        b.log.clear();
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!((b.mons[0].hp, b.mons[1].hp), (0, 0), "{:?}", b.log);
        assert!(b.log.iter().any(|l| l == "RATTATA took Foe PIDGEY with it!"), "{:?}", b.log);
        // A move with no damage arms it but faints nothing: the foe stands.
        let mut b2 = Battle::new(&d, 7);
        b2.flags = 3;
        b2.mons[0] = mon(&d, "Rattata", 20, &["MOVE_DESTINY_BOND"], &all);
        b2.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
        run_move(&mut b2, &all, 0, 0).unwrap();
        run_move(&mut b2, &all, 1, 0).unwrap();
        assert!(b2.mons[1].hp > 0);
    }

    /// Engine tail: MIMIC (Cmd_mimicattackcopy): with no last move it fails; after the foe's TACKLE its slot holds
    /// TACKLE with 5 PP and is marked mimicked, with FireRed's line; a move it knows already, or METRONOME, fails.
    #[test]
    fn mimic_copies_the_last_move_into_its_slot() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_MIMIC"), "{:?}", missing(&all, "MOVE_MIMIC", BUILT));
        let fresh = || {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_MIMIC", "MOVE_GROWL"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE", "MOVE_GROWL"], &all);
            b
        };
        let mut none = fresh();
        run_move(&mut none, &all, 0, 0).unwrap();
        assert!(none.log.iter().any(|l| l == "But it failed!"), "{:?}", none.log);
        let mut b = fresh();
        run_move(&mut b, &all, 1, 0).unwrap();
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].moves[0].as_str(), b.mons[0].pp[0], b.mons[0].mimicked), ("MOVE_TACKLE", 5, 1), "{:?}", b.log);
        assert!(b.log.iter().any(|l| l == "RATTATA learned TACKLE!"), "{:?}", b.log);
        // GROWL, which it knows, fails.
        let mut knows = fresh();
        run_move(&mut knows, &all, 1, 1).unwrap();
        knows.log.clear();
        run_move(&mut knows, &all, 0, 0).unwrap();
        assert!(knows.log.iter().any(|l| l == "But it failed!"), "{:?}", knows.log);
        assert_eq!(knows.mons[0].mimicked, 0);
    }

    /// F1 (engine-tail review): gLastMoves is written at the move's end (MOVEEND_UPDATE_LAST_MOVES 4251-4260), not
    /// when the move is announced. (a) A turn the canceller stopped (asleep) leaves MOVE_UNAVAILABLE, so MIMIC after
    /// it fails rather than copying the older TACKLE. (c) MIMIC sets gChosenMove to MOVE_UNAVAILABLE (7480): its
    /// user's gLastMoves and the target's gLastLandedMoves are MOVE_UNAVAILABLE, so an ENCORE at the mimic user fails.
    #[test]
    fn last_moves_are_written_at_the_move_end() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let fresh = |foe: &[&str]| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_MIMIC", "MOVE_GROWL"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, foe, &all);
            b
        };
        // (a) TACKLE last turn, then a turn asleep: the record is MOVE_UNAVAILABLE and MIMIC fails.
        let mut b = fresh(&["MOVE_TACKLE", "MOVE_GROWL"]);
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(b.mons[1].last_move.as_deref(), Some("MOVE_TACKLE"));
        b.mons[1].status = 5;
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(b.mons[1].last_move.as_deref(), Some(MOVE_UNAVAILABLE), "{:?}", b.log);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
        assert_eq!((b.mons[0].moves[0].as_str(), b.mons[0].mimicked), ("MOVE_MIMIC", 0));
        // (c) MIMIC copies TACKLE; its own record and what landed on the foe are MOVE_UNAVAILABLE; ENCORE at it fails.
        let mut c = fresh(&["MOVE_TACKLE", "MOVE_ENCORE"]);
        run_move(&mut c, &all, 1, 0).unwrap();
        run_move(&mut c, &all, 0, 0).unwrap();
        assert_eq!(c.mons[0].moves[0].as_str(), "MOVE_TACKLE", "{:?}", c.log);
        assert_eq!((c.mons[0].last_move.as_deref(), c.last_landed[1].as_deref()), (Some(MOVE_UNAVAILABLE), Some(MOVE_UNAVAILABLE)));
        c.log.clear();
        run_move(&mut c, &all, 1, 1).unwrap();
        assert!(c.log.iter().any(|l| l == "But it failed!"), "{:?}", c.log);
        assert!(c.encored_move[0].is_none());
    }

    /// Engine tail: CONVERSION 2 (Cmd_settypetorandomresistance, gLastLandedMoves): with nothing landed it fails;
    /// after the foe's TACKLE the user takes a type resisting NORMAL (ROCK, GHOST or STEEL) with FireRed's line;
    /// its own action ending clears the record, so a second use fails.
    #[test]
    fn conversion_2_resists_the_last_hit() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_CONVERSION_2"), "{:?}", missing(&all, "MOVE_CONVERSION_2", BUILT));
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_CONVERSION_2"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(b.last_landed[0].as_deref(), Some("MOVE_TACKLE"), "{:?}", b.log);
        assert_eq!(b.last_hit_by[0], Some(1));
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        let ty = b.mons[0].types;
        assert!(ty[0] == ty[1] && [5, 7, 8].contains(&ty[0]), "{ty:?} {:?}", b.log);
        let name = TYPE_SHORT_NAMES[usize::from(ty[0])];
        assert!(b.log.iter().any(|l| *l == format!("RATTATA transformed into the {name} type!")), "{:?}", b.log);
        assert_eq!(b.last_landed[0], None);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
    }

    /// E-1b (D-361): the assistant's ten FireRed moves run on the engine by FireRed's own scripts. MEMENTO (the user
    /// faints, ATTACK and SP. ATK -2), CURSE (not a GHOST: SPEED -1, ATTACK and DEFENSE +1; a GHOST: half its HP, a
    /// quarter at each end of turn), TRIPLE KICK (three kicks), CONVERSION (FireRed's: a type of its moves it is not;
    /// Modern's: its first move's), FOCUS PUNCH (hurt this turn, it loses its focus), RAGE (hit while raging, ATTACK +1),
    /// BRICK BREAK (REFLECT goes), HEAL BELL and AROMATHERAPY (the user and the party in order cured, kept for the field),
    /// TEETER DANCE (the target confused); the turn's start says FOCUS PUNCH's line and ends a RAGE not chosen again.
    #[test]
    fn the_e1b_ten_run_on_the_engine() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let ten = ["MOVE_MEMENTO", "MOVE_CURSE", "MOVE_TRIPLE_KICK", "MOVE_CONVERSION", "MOVE_FOCUS_PUNCH", "MOVE_RAGE", "MOVE_BRICK_BREAK", "MOVE_AROMATHERAPY", "MOVE_HEAL_BELL", "MOVE_TEETER_DANCE"];
        for m in ten {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let fresh = |user: &str, moves: &[&str], foe: &str, foe_moves: &[&str]| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, user, 30, moves, &all);
            b.mons[1] = mon(&d, foe, 30, foe_moves, &all);
            b
        };
        let said = |b: &Battle, part: &str| b.log.iter().any(|l| l.contains(part));
        // MEMENTO.
        let mut b = fresh("Rattata", &["MOVE_MEMENTO"], "Bulbasaur", &["MOVE_SPLASH"]);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].hp, b.mons[1].stages[0], b.mons[1].stages[3]), (0, 4, 4), "{:?}", b.log);
        // CURSE, not a GHOST.
        let mut b = fresh("Bulbasaur", &["MOVE_CURSE"], "Rattata", &["MOVE_SPLASH"]);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].stages[2], b.mons[0].stages[0], b.mons[0].stages[1]), (5, 7, 7), "{:?}", b.log);
        // CURSE by a GHOST: half its most HP; the foe loses a quarter at the end of the turn.
        let mut b = fresh("Rattata", &["MOVE_CURSE"], "Bulbasaur", &["MOVE_SPLASH"]);
        b.mons[0].types = [7, 7]; // a GHOST
        let (max, foe_max) = (b.mons[0].stats[0], b.mons[1].stats[0]);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[0].hp, max - max / 2, "{:?}", b.log);
        assert_ne!(b.mons[1].status2 & (1 << 28), 0);
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].hp, foe_max - foe_max / 4, "{:?}", b.log);
        // TRIPLE KICK: three kicks.
        let mut b = fresh("Rattata", &["MOVE_TRIPLE_KICK"], "Pidgey", &["MOVE_SPLASH"]);
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(said(&b, "3"), "{:?}", b.log);
        // CONVERSION: FireRed's takes EMBER's FIRE (the only other type); Modern's the first move's, so with CONVERSION
        // first it fails.
        let mut b = fresh("Rattata", &["MOVE_EMBER", "MOVE_CONVERSION"], "Pidgey", &["MOVE_SPLASH"]);
        run_move(&mut b, &all, 0, 1).unwrap();
        assert_eq!(b.mons[0].types, [10, 10], "{:?}", b.log);
        let mut b = fresh("Rattata", &["MOVE_CONVERSION", "MOVE_EMBER"], "Pidgey", &["MOVE_SPLASH"]);
        b.modern_details = true;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(said(&b, "But it failed!"), "{:?}", b.log);
        // FOCUS PUNCH: hurt this turn, it loses its focus; not, it hits.
        let mut b = fresh("Bulbasaur", &["MOVE_FOCUS_PUNCH"], "Rattata", &["MOVE_SPLASH"]);
        b.physical_dmg[0] = 10;
        let hp = b.mons[1].hp;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(said(&b, "lost its focus") && b.mons[1].hp == hp, "{:?}", b.log);
        let mut b = fresh("Bulbasaur", &["MOVE_FOCUS_PUNCH"], "Pidgey", &["MOVE_SPLASH"]);
        let hp = b.mons[1].hp;
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].hp < hp, "{:?}", b.log);
        // RAGE: raging, then hit: ATTACK +1 with its line.
        let mut b = fresh("Rattata", &["MOVE_RAGE"], "Bulbasaur", &["MOVE_TACKLE"]);
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_ne!(b.mons[0].status2 & (1 << 23), 0, "{:?}", b.log);
        run_move(&mut b, &all, 1, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[0].stages[0] == 7 && said(&b, "RAGE is building"), "{:?}", b.log);
        // The turn's start: FOCUS PUNCH's line; a RAGE not chosen again ends.
        b.chosen_move = [Some("MOVE_TACKLE".into()), Some("MOVE_FOCUS_PUNCH".into()), None, None];
        b.mons[1].moves = vec!["MOVE_FOCUS_PUNCH".into()];
        b.log.clear();
        turn_starts(&mut b).unwrap();
        assert!(said(&b, "tightening its focus") && b.mons[0].status2 & (1 << 23) == 0, "{:?}", b.log);
        // BRICK BREAK: REFLECT goes, with its line.
        let mut b = fresh("Bulbasaur", &["MOVE_BRICK_BREAK"], "Pidgey", &["MOVE_SPLASH"]);
        b.reflect_turns[1] = 5;
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.reflect_turns[1] == 0 && said(&b, "wall shattered"), "{:?}", b.log);
        // HEAL BELL and AROMATHERAPY: the user and the party in order cured, kept for the field.
        for m in ["MOVE_HEAL_BELL", "MOVE_AROMATHERAPY"] {
            let mut b = fresh("Jigglypuff", &[m], "Bulbasaur", &["MOVE_SPLASH"]);
            b.mons[0].status = 1 << 3; // poisoned (a status that does not stop the move)
            let mut bench = b.mons[1].clone();
            bench.status = 1 << 4; // burned
            b.party_order[0] = vec![b.mons[0].clone(), bench];
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!((b.mons[0].status, b.party_order[0][1].status, b.party_healed[0] & 3), (0, 0, 3), "{m}: {:?}", b.log);
        }
        // TEETER DANCE: the target confused.
        let mut b = fresh("Rattata", &["MOVE_TEETER_DANCE"], "Bulbasaur", &["MOVE_SPLASH"]);
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_ne!(b.mons[1].status2 & 7, 0, "{:?}", b.log);
    }

    /// E-1b, the second part: SPIKES (a layer each use, three at most; one sent in loses its share), SUBSTITUTE (a
    /// quarter of the most HP; damage goes to it; at 0 it fades and its bit goes at the move's end; a status move
    /// against it fails), PERISH SONG (both counted from 3; the count falls each turn's end; at 0 it faints),
    /// EXPLOSION (the user faints; FireRed's formula halves DEFENSE, so it deals more than the same power would).
    #[test]
    fn the_e1b_second_part_runs_on_the_engine() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        for m in ["MOVE_SPIKES", "MOVE_SUBSTITUTE", "MOVE_PERISH_SONG", "MOVE_EXPLOSION", "MOVE_SELF_DESTRUCT"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let fresh = |user: &str, moves: &[&str], foe: &str, foe_moves: &[&str]| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, user, 30, moves, &all);
            b.mons[1] = mon(&d, foe, 30, foe_moves, &all);
            b
        };
        let told = || {
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(true)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]))
        };
        // SPIKES: three layers, the fourth fails; one sent in loses a quarter (three layers), a FLYING one nothing.
        let mut b = fresh("Rattata", &["MOVE_SPIKES"], "Bulbasaur", &["MOVE_SPLASH"]);
        for _ in 0..3 {
            run_move(&mut b, &all, 0, 0).unwrap();
        }
        assert_eq!(b.spikes[1], 3);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!") && b.spikes[1] == 3, "{:?}", b.log);
        let max = b.mons[1].stats[0];
        b.mons[1].hp = max;
        switch_in_effects(&mut b, &all, 1).unwrap();
        assert_eq!(b.mons[1].hp, max - max / 4, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("hurt by SPIKES")), "{:?}", b.log);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_SPLASH"], &all);
        let hp = b.mons[1].hp;
        switch_in_effects(&mut b, &all, 1).unwrap();
        assert_eq!(b.mons[1].hp, hp, "FLYING");
        // SUBSTITUTE: a quarter; the foe's hit goes to it; it fades; its bit goes at the move's end.
        let mut b = fresh("Rattata", &["MOVE_SUBSTITUTE"], "Bulbasaur", &["MOVE_TACKLE", "MOVE_THUNDER_WAVE"]);
        let max = b.mons[0].stats[0];
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].hp, b.substitute_hp[0]), (max - max / 4, max / 4), "{:?}", b.log);
        assert_ne!(b.mons[0].status2 & (1 << 24), 0);
        let hp = b.mons[0].hp;
        told();
        run_move(&mut b, &all, 1, 1).unwrap();
        assert!(b.mons[0].status & (1 << 6) == 0 && b.log.iter().any(|l| l == "But it failed!"), "a status move against it fails: {:?}", b.log);
        b.substitute_hp[0] = 1;
        run_move(&mut b, &all, 1, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(b.mons[0].hp, hp, "the hit went to the substitute: {:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("SUBSTITUTE faded")) && b.mons[0].status2 & (1 << 24) == 0, "{:?}", b.log);
        // At a quarter or less it fails.
        let mut b = fresh("Rattata", &["MOVE_SUBSTITUTE"], "Bulbasaur", &["MOVE_SPLASH"]);
        b.mons[0].hp = b.mons[0].stats[0] / 4;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.substitute_hp[0] == 0 && b.mons[0].status2 & (1 << 24) == 0, "{:?}", b.log);
        // PERISH SONG: both counted from 3; at each turn's end the count falls (3, 2, 1, 0 said), then both faint.
        let mut b = fresh("Rattata", &["MOVE_PERISH_SONG"], "Bulbasaur", &["MOVE_SPLASH"]);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.perish_timer, b.mons[0].status3 & (1 << 5), b.mons[1].status3 & (1 << 5)), ([3, 3, 0, 0], 1 << 5, 1 << 5));
        for count in [3, 2, 1] {
            b.log.clear();
            end_of_turn(&mut b, &all).unwrap();
            assert!(b.log.iter().any(|l| l.contains(&format!("PERISH count fell to {count}"))), "{:?}", b.log);
        }
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!((b.mons[0].hp, b.mons[1].hp), (0, 0), "{:?}", b.log);
        // EXPLOSION: the user faints; FireRed's formula halves the target's DEFENSE (#98's read): the same move with
        // the same rolls as a plain hit (EFFECT_HIT, no halving) deals less.
        let dealt = |data: &BattleData| {
            let mut b = fresh("Rattata", &["MOVE_EXPLOSION"], "Bulbasaur", &["MOVE_SPLASH"]);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            told();
            run_move(&mut b, data, 0, 0).unwrap();
            let _ = battle::untell();
            (999 - b.mons[1].hp, b.mons[0].hp)
        };
        let mut plain = all.clone();
        plain.moves.get_mut("MOVE_EXPLOSION").unwrap().effect = "EFFECT_HIT".into();
        let ((halved, user_hp), (whole, _)) = (dealt(&all), dealt(&plain));
        assert_eq!(user_hp, 0, "the user faints");
        assert!(halved > whole && whole > 0, "{halved} {whole}");
    }

    /// E-1b, the third part: METRONOME (the drawn move runs: "metronome:move" names it), SLEEP TALK (asleep, one of its
    /// usable moves; awake it fails), MIRROR MOVE (the move that last hit the user; none, it fails).
    #[test]
    fn the_e1b_third_part_runs_on_the_engine() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        for m in ["MOVE_METRONOME", "MOVE_SLEEP_TALK", "MOVE_MIRROR_MOVE"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let fresh = |user: &str, moves: &[&str], foe_moves: &[&str]| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, user, 30, moves, &all);
            b.mons[1] = mon(&d, "Bulbasaur", 30, foe_moves, &all);
            b
        };
        let tell = |extra: &[(&str, serde_json::Value)]| {
            let mut m = serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(true)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]);
            for (k, v) in extra {
                m.insert(k.to_string(), v.clone());
            }
            battle::tell(m);
        };
        let failed = |b: &Battle| b.log.iter().any(|l| l == "But it failed!" || l == "The MIRROR MOVE failed!");
        // METRONOME draws TACKLE (told by name): the foe is hit.
        let mut b = fresh("Rattata", &["MOVE_METRONOME"], &["MOVE_SPLASH"]);
        let hp = b.mons[1].hp;
        tell(&[("metronome:move", serde_json::json!("MOVE_TACKLE"))]);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].hp < hp && b.log.iter().any(|l| l.contains("TACKLE")), "{:?}", b.log);
        // SLEEP TALK: awake it fails; asleep it uses TACKLE (the only usable other move).
        let mut b = fresh("Rattata", &["MOVE_SLEEP_TALK", "MOVE_TACKLE"], &["MOVE_SPLASH"]);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(failed(&b), "{:?}", b.log);
        let mut b = fresh("Rattata", &["MOVE_SLEEP_TALK", "MOVE_TACKLE"], &["MOVE_SPLASH"]);
        b.mons[0].status = 3;
        let hp = b.mons[1].hp;
        tell(&[("onHit:sample", serde_json::json!(0))]);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].hp < hp, "{:?}", b.log);
        // MIRROR MOVE: nothing hit the user, it fails; after the foe's TACKLE it uses TACKLE.
        let mut b = fresh("Pidgey", &["MOVE_MIRROR_MOVE"], &["MOVE_TACKLE"]);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(failed(&b), "{:?}", b.log);
        tell(&[]);
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(b.last_taken[0].as_deref(), Some("MOVE_TACKLE"));
        let hp = b.mons[1].hp;
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].hp < hp, "{:?}", b.log);
        // The ruling on #99 (D-374): under FireRed's rules an added move is never called: ASSIST with only one on the
        // bench, and SLEEP TALK with only one beside it, fail (no battle stops on a move FireRed's table lacks).
        let mut b = fresh("Rattata", &["MOVE_ASSIST"], &["MOVE_SPLASH"]);
        let mut bench = b.mons[0].clone();
        bench.moves = vec!["MOVE_MOONBLAST".into()];
        b.party_order[0] = vec![b.mons[0].clone(), bench];
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(failed(&b), "{:?}", b.log);
        let mut b = fresh("Rattata", &["MOVE_SLEEP_TALK", "MOVE_TACKLE"], &["MOVE_SPLASH"]);
        b.mons[0].moves[1] = "MOVE_MOONBLAST".into();
        b.mons[0].status = 3;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(failed(&b), "{:?}", b.log);
    }

    /// D-374, Let's Go's moves, part A (Modern's rows): FLARE BLITZ (FLAME WHEEL's effect, then a third of the damage
    /// back as recoil), CLEAR SMOG (the target's stat changes cleared after the hit), ROOST (a heal; FLYING set aside
    /// until the turn ends), SUCKER PUNCH (only against a target that chose a damaging move and has not moved),
    /// CELEBRATE (its own line in place of SPLASH's).
    #[test]
    fn lets_go_part_a_on_the_engine() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        for m in ["MOVE_FLARE_BLITZ", "MOVE_CLEAR_SMOG", "MOVE_ROOST", "MOVE_SUCKER_PUNCH", "MOVE_CELEBRATE"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let fresh = |moves: &[&str], foe_moves: &[&str]| {
            let mut b = Battle::new(&d, 7);
            (b.flags, b.split, b.modern_details) = (3, true, true);
            b.mons[0] = mon(&d, "Pidgey", 30, moves, &all);
            b.mons[1] = mon(&d, "Bulbasaur", 30, foe_moves, &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b
        };
        let tell = || {
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(true)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]))
        };
        let said = |b: &Battle, part: &str| b.log.iter().any(|l| l.contains(part));
        // FLARE BLITZ: the hit, then a third of it (rounded) back as recoil.
        let mut b = fresh(&["MOVE_FLARE_BLITZ"], &["MOVE_SPLASH"]);
        let hp = b.mons[0].hp;
        tell();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        let dealt = 999 - b.mons[1].hp;
        assert!(dealt > 0 && hp - b.mons[0].hp == round_share(dealt, 33, 100).max(1) as u16, "{dealt} {} {:?}", hp - b.mons[0].hp, b.log);
        // CLEAR SMOG: the target's raised ATTACK cleared, with its line.
        let mut b = fresh(&["MOVE_CLEAR_SMOG"], &["MOVE_SPLASH"]);
        b.mons[1].stages[0] = 8;
        tell();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].stages[0] == 6 && said(&b, "stat changes"), "{:?}", b.log);
        // ROOST: half back; NORMAL alone until the turn's end, NORMAL and FLYING after.
        let mut b = fresh(&["MOVE_ROOST"], &["MOVE_SPLASH"]);
        let types = b.mons[0].types;
        b.mons[0].hp = 1;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.mons[0].hp > 1 && b.mons[0].types == [0, 0], "{:?} {:?}", b.mons[0].types, b.log);
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[0].types, types);
        // SUCKER PUNCH: against a chosen TACKLE still to come it hits; against SPLASH it fails.
        for (foe, hits) in [("MOVE_TACKLE", true), ("MOVE_SPLASH", false)] {
            let mut b = fresh(&["MOVE_SUCKER_PUNCH"], &[foe]);
            b.chosen_move = [Some("MOVE_SUCKER_PUNCH".into()), Some(foe.into()), None, None];
            tell();
            run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
            let _ = battle::untell();
            assert_eq!(b.mons[1].hp < 999, hits, "{foe}: {:?}", b.log);
        }
        // CELEBRATE: its own line, not SPLASH's.
        let mut b = fresh(&["MOVE_CELEBRATE"], &["MOVE_SPLASH"]);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(said(&b, "Congratulations!") && !said(&b, "nothing happened"), "{:?}", b.log);
    }

    /// D-374, Let's Go's moves, part B: STEALTH ROCK (family 2; the pinned source's stealthrock, battler's
    /// stealth_rock_test): set on the foe's side, a second use fails; one sent in loses its most HP x ROCK's match-up / 8
    /// (FLYING x2: a quarter; neutral: an eighth; GROUND x1/2 with ROCK x1/2... as the table says); RAPID SPIN clears it.
    #[test]
    fn lets_go_part_b_stealth_rock() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        assert!(runs_today(&all, "MOVE_STEALTH_ROCK"), "{:?}", missing(&all, "MOVE_STEALTH_ROCK", BUILT));
        let mut b = Battle::new(&d, 7);
        (b.flags, b.split, b.modern_details, b.modern_types) = (3, true, true, true);
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_STEALTH_ROCK", "MOVE_RAPID_SPIN"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_SPLASH"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.side_conditions[1], vec!["stealthrock".to_string()], "{:?}", b.log);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
        // The send-in: PIDGEY (FLYING, x2) a quarter; BULBASAUR (neutral) an eighth.
        for (kind, share) in [("Pidgey", 4u16), ("Bulbasaur", 8)] {
            b.mons[1] = mon(&d, kind, 30, &["MOVE_SPLASH"], &all);
            let max = b.mons[1].stats[0];
            b.mons[1].hp = max;
            switch_in_effects(&mut b, &all, 1).unwrap();
            assert_eq!(max - b.mons[1].hp, (max / share).max(1), "{kind}: {:?}", b.log);
        }
        assert!(b.log.iter().any(|l| l.contains("Pointed stones dug into")), "{:?}", b.log);
        // RAPID SPIN by the side it is on clears it.
        b.side_conditions[0].push("stealthrock".into());
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false))]));
        run_move(&mut b, &all, 0, 1).unwrap();
        let _ = battle::untell();
        assert!(b.side_conditions[0].is_empty() && b.log.iter().any(|l| l.contains("blew away")), "{:?}", b.log);
    }

    /// D-374, part B2: a move with the simulator's bypasssub goes through a SUBSTITUTE under Modern (BUG BUZZ, an added
    /// row; GROWL, FireRed's own by Modern's numbers): the hit reaches the Pokemon, the SUBSTITUTE keeps its HP, the
    /// added effect lands. Under FireRed's rules GROWL meets the SUBSTITUTE and fails. #106's notes: CLEAR SMOG whose
    /// hit the SUBSTITUTE took clears nothing; SUCKER PUNCH fails against a target that must recharge.
    #[test]
    fn lets_go_part_b2_through_a_substitute() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        assert!(runs_today(&all, "MOVE_BUG_BUZZ"), "{:?}", missing(&all, "MOVE_BUG_BUZZ", BUILT));
        let fresh = |data: &BattleData, moves: &[&str], modern: bool| {
            let mut b = Battle::new(&d, 7);
            (b.flags, b.split, b.modern_details) = (3, modern, modern);
            b.mons[0] = mon(&d, "Pidgey", 30, moves, data);
            b.mons[1] = mon(&d, "Bulbasaur", 30, &["MOVE_SPLASH"], data);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b.mons[1].status2 |= 1 << 24;
            b.substitute_hp[1] = 50;
            b
        };
        let tell = |secondary: bool| {
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(true)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(secondary)),
            ]))
        };
        // BUG BUZZ under Modern: the Pokemon is hit, the SUBSTITUTE untouched, SP. DEF down.
        let mut b = fresh(&all, &["MOVE_BUG_BUZZ"], true);
        tell(true);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].hp < 999 && b.substitute_hp[1] == 50 && b.mons[1].stages[4] == 5, "{:?}", b.log);
        // GROWL: through it under Modern, stopped by it under FireRed's rules.
        let mut b = fresh(&all, &["MOVE_GROWL"], true);
        tell(false);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(b.mons[1].stages[0], 5, "Modern: {:?}", b.log);
        let mut b = fresh(&fire, &["MOVE_GROWL"], false);
        tell(false);
        run_move(&mut b, &fire, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(b.mons[1].stages[0], 6, "FireRed's rules: {:?}", b.log);
        // CLEAR SMOG into a SUBSTITUTE: the SUBSTITUTE takes the hit, the stages stay.
        let mut b = fresh(&all, &["MOVE_CLEAR_SMOG"], true);
        b.mons[1].stages[0] = 8;
        tell(false);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].stages[0] == 8 && b.substitute_hp[1] < 50, "{:?}", b.log);
        // SUCKER PUNCH against a target that must recharge fails.
        let mut b = fresh(&all, &["MOVE_SUCKER_PUNCH"], true);
        (b.mons[1].status2, b.substitute_hp[1]) = (1 << 22, 0);
        b.chosen_move = [Some("MOVE_SUCKER_PUNCH".into()), Some("MOVE_TACKLE".into()), None, None];
        tell(false);
        run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].hp == 999 && b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
    }

    /// D-374, part C (MM-5): U-TURN hits, then its user leaves for the one chosen (Battle::baton_target; the switch is
    /// Battle::forced_switch for the field to write back), passing nothing; with no one to switch to it stays. DRAGON TAIL
    /// hits, then a trainer's target is replaced by a random able one ("forcerandomswitch"); a wild one's battle ends.
    #[test]
    fn lets_go_part_c_switch_after_the_hit() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        for m in ["MOVE_U_TURN", "MOVE_DRAGON_TAIL"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let tell = |extra: &[(&str, serde_json::Value)]| {
            let mut m = serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(true)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]);
            for (k, v) in extra {
                m.insert(k.to_string(), v.clone());
            }
            battle::tell(m);
        };
        let fresh = |moves: &[&str]| {
            let mut b = Battle::new(&d, 7);
            (b.flags, b.split, b.modern_details) = (3, true, true);
            b.mons[0] = mon(&d, "Pidgey", 30, moves, &all);
            b.mons[1] = mon(&d, "Bulbasaur", 30, &["MOVE_SPLASH"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b
        };
        // U-TURN with a bench: the user leaves for the one chosen; its raised ATTACK is not passed.
        let mut b = fresh(&["MOVE_U_TURN"]);
        let bench = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
        b.party_order[0] = vec![b.mons[0].clone(), bench];
        b.baton_target[0] = Some(1);
        b.mons[0].stages[0] = 8;
        tell(&[]);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].hp < 999, "{:?}", b.log);
        assert_eq!((b.forced_switch[0], b.mons[0].species.to_uppercase(), b.mons[0].stages[0]), (Some(1), "RATTATA".to_string(), 6), "{:?}", b.log);
        // U-TURN with no one to switch to: the hit, and it stays.
        let mut b = fresh(&["MOVE_U_TURN"]);
        tell(&[]);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].hp < 999 && b.forced_switch[0].is_none() && b.mons[0].species.to_uppercase() == "PIDGEY", "{:?}", b.log);
        // U-TURN into a SUBSTITUTE: the substitute takes the hit, and the user still leaves.
        let mut b = fresh(&["MOVE_U_TURN"]);
        let bench = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
        b.party_order[0] = vec![b.mons[0].clone(), bench];
        b.baton_target[0] = Some(1);
        b.mons[1].status2 |= 1 << 24;
        b.substitute_hp[1] = 500;
        tell(&[]);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.substitute_hp[1] < 500 && b.mons[1].hp == 999, "{:?}", b.log);
        assert_eq!((b.forced_switch[0], b.mons[0].species.to_uppercase()), (Some(1), "RATTATA".to_string()), "{:?}", b.log);
        // DRAGON TAIL against a trainer with a bench: the target replaced (told slot 1).
        let mut b = fresh(&["MOVE_DRAGON_TAIL"]);
        b.is_wild = false;
        let foe_bench = mon(&d, "Charmander", 30, &["MOVE_SCRATCH"], &all);
        b.party_order[1] = vec![b.mons[1].clone(), foe_bench];
        tell(&[("forcerandomswitch:0-5", serde_json::json!(1))]);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!((b.forced_switch[1], b.mons[1].species.to_uppercase()), (Some(1), "CHARMANDER".to_string()), "{:?}", b.log);
        // DRAGON TAIL against a SUCTION CUPS or a rooted target: the hit, and it stays.
        for (ability, rooted) in [(21, false), (0, true)] {
            let mut b = fresh(&["MOVE_DRAGON_TAIL"]);
            b.is_wild = false;
            b.mons[1].ability = ability;
            if rooted {
                b.mons[1].status3 |= STATUS3_ROOTED;
            }
            let foe_bench = mon(&d, "Charmander", 30, &["MOVE_SCRATCH"], &all);
            b.party_order[1] = vec![b.mons[1].clone(), foe_bench];
            tell(&[("forcerandomswitch:0-5", serde_json::json!(1))]);
            run_move(&mut b, &all, 0, 0).unwrap();
            let _ = battle::untell();
            assert!(b.mons[1].hp < 999 && b.forced_switch[1].is_none() && b.mons[1].species.to_uppercase() == "BULBASAUR", "{ability} {rooted}: {:?}", b.log);
        }
        // DRAGON TAIL in a wild battle: it ends.
        let mut b = fresh(&["MOVE_DRAGON_TAIL"]);
        b.is_wild = true;
        tell(&[]);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.fled, "{:?}", b.log);
    }

    /// D-376, abilities batch 5: TRACE takes the foe's ability at the battle's start ("TRACED Wild BULBASAUR's
    /// OVERGROW!"); against a foe with none it stays marked (battle_util.c 1791-1797, 2231-2287).
    #[test]
    fn abilities_batch_5_trace() {
        let (d, fire) = data();
        let start = |foe_ability: u8| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Pidgey", 30, &["MOVE_TACKLE"], &fire);
            b.mons[0].ability = 36;
            b.mons[1] = mon(&d, "Bulbasaur", 30, &["MOVE_TACKLE"], &fire);
            b.mons[1].ability = foe_ability;
            battle::tell(serde_json::Map::from_iter([("turnnumber".to_string(), serde_json::json!(0))]));
            battle_start(&mut b, &fire).unwrap();
            let _ = battle::untell();
            b
        };
        let b = start(65);
        assert_eq!(b.mons[0].ability, 65, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("TRACED") && l.contains("OVERGROW")), "{:?}", b.log);
        let b = start(0);
        assert!(b.mons[0].ability == 36 && b.mons[0].status3 & STATUS3_TRACE != 0, "{:?}", b.log);
    }

    /// D-376, abilities batch 3: THICK FAT halves the SP. ATK of a FIRE or ICE move against it (pokemon.c 2480-2481),
    /// not a NORMAL one's.
    #[test]
    fn abilities_batch_3_thick_fat() {
        let (d, fire) = data();
        let hit = |m: &str, ability: u8| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Charmander", 30, &[m], &fire);
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_SPLASH"], &fire);
            b.mons[1].ability = ability;
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(true)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]));
            run_move(&mut b, &fire, 0, 0).unwrap();
            let _ = battle::untell();
            999 - b.mons[1].hp
        };
        let (plain, fat) = (hit("MOVE_EMBER", 0), hit("MOVE_EMBER", 47));
        assert!(fat < plain && fat * 2 <= plain + 3, "{plain} {fat}");
        assert_eq!(hit("MOVE_TACKLE", 47), hit("MOVE_TACKLE", 0));
    }

    /// D-376, abilities batch 2: WATER ABSORB takes a WATER GUN for a quarter of the most HP (at full HP, "useless"),
    /// FLASH FIRE takes an EMBER and its own FIRE moves are then 1.5 times as strong, PRESSURE takes one PP more, and
    /// a frozen FLASH FIRE holder is hit (battle_util.c 1891-1958, pokemon.c 2643, battle_script_commands.c 1122).
    #[test]
    fn abilities_batch_2_absorbing_and_pressure() {
        let (d, fire) = data();
        let tell = || {
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(true)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]));
        };
        let fresh = |moves: &[&str], ability: u8| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Squirtle", 30, moves, &fire);
            b.mons[1] = mon(&d, "Bulbasaur", 30, &["MOVE_EMBER", "MOVE_SPLASH"], &fire);
            b.mons[1].ability = ability;
            b
        };
        // WATER ABSORB, hurt: a quarter back; its PP taken once.
        let mut b = fresh(&["MOVE_WATER_GUN"], 11);
        let max = b.mons[1].stats[0];
        b.mons[1].hp = max / 2;
        let pp = b.mons[0].pp[0];
        tell();
        run_move(&mut b, &fire, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!((b.mons[1].hp, b.mons[0].pp[0]), (max / 2 + max / 4, pp - 1), "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("restored HP")), "{:?}", b.log);
        // At full HP: "made WATER GUN useless!", no damage.
        let mut b = fresh(&["MOVE_WATER_GUN"], 11);
        tell();
        run_move(&mut b, &fire, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].hp == b.mons[1].stats[0] && b.log.iter().any(|l| l.contains("useless")), "{:?}", b.log);
        // FLASH FIRE: the EMBER taken, the flag set; then its own EMBER is 1.5 times as strong.
        let mut b = fresh(&["MOVE_EMBER"], 18);
        tell();
        run_move(&mut b, &fire, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].flash_fire && b.mons[1].hp == b.mons[1].stats[0], "{:?}", b.log);
        let hit = |boost: bool| {
            let mut b = fresh(&["MOVE_SPLASH"], 18);
            b.mons[1].flash_fire = boost;
            b.mons[0].stats[0] = 999;
            b.mons[0].hp = 999;
            tell();
            run_move(&mut b, &fire, 1, 0).unwrap();
            let _ = battle::untell();
            999 - b.mons[0].hp
        };
        let (plain, boosted) = (hit(false), hit(true));
        assert!(boosted > plain && boosted <= plain * 3 / 2 + 1, "{plain} {boosted}");
        // Frozen, FLASH FIRE takes nothing: the EMBER hits.
        let mut b = fresh(&["MOVE_EMBER"], 18);
        b.mons[1].status = 1 << 5;
        tell();
        run_move(&mut b, &fire, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(!b.mons[1].flash_fire && b.mons[1].hp < b.mons[1].stats[0], "{:?}", b.log);
        // PRESSURE: two PP for a move at it; a move at the user (WITHDRAW) one.
        for (m, taken) in [("MOVE_TACKLE", 2), ("MOVE_WITHDRAW", 1)] {
            let mut b = fresh(&[m], 46);
            let pp = b.mons[0].pp[0];
            tell();
            run_move(&mut b, &fire, 0, 0).unwrap();
            let _ = battle::untell();
            assert_eq!(pp - b.mons[0].pp[0], taken, "{m}: {:?}", b.log);
        }
    }

    /// D-376, abilities batch 1: SOUNDPROOF blocks GROWL at the canceller ("blocks"); a GROUND move that misses a
    /// LEVITATE target by accuracy says the ground miss (CheckWonderGuardAndLevitate, battle_script_commands.c 1102,
    /// 1345-1362), where the simulator says it is immune before any accuracy roll.
    #[test]
    fn abilities_batch_1_soundproof_blocks_and_levitate_s_miss_line() {
        let (d, fire) = data();
        let tell = |hit: bool| {
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(hit)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]));
        };
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_GROWL"], &fire);
        b.mons[1] = mon(&d, "Bulbasaur", 30, &["MOVE_SPLASH"], &fire);
        b.mons[1].ability = 43; // SOUNDPROOF (VOLTORB's; the test data has the released kinds)
        tell(true);
        run_move(&mut b, &fire, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(b.mons[1].stages[0], 6, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("blocks")), "{:?}", b.log);
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_EARTHQUAKE"], &fire);
        b.mons[1] = mon(&d, "Bulbasaur", 30, &["MOVE_SPLASH"], &fire);
        b.mons[1].ability = 26; // LEVITATE (KOFFING's)
        tell(false);
        run_move(&mut b, &fire, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.log.iter().any(|l| l.contains("makes GROUND moves miss")), "{:?}", b.log);
    }

    /// Engine tail: SNATCH (Cmd_trysetsnatch, attackcanceler 876-887, BattleScript_SnatchedMove): moving last it
    /// fails; up, the foe's SWORDS DANCE raises the snatcher's ATTACK instead, with FireRed's line.
    #[test]
    fn snatch_takes_a_self_move() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_SNATCH"), "{:?}", missing(&all, "MOVE_SNATCH", BUILT));
        let fresh = || {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_SWORDS_DANCE"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_SNATCH"], &all);
            b
        };
        let mut last = fresh();
        run_move(&mut last, &all, 1, 0).unwrap();
        assert!(!last.steal_move[1]);
        assert!(last.log.iter().any(|l| l == "But it failed!"), "{:?}", last.log);
        let mut b = fresh();
        run_move_in_turn(&mut b, &all, 1, 0, true).unwrap();
        assert!(b.steal_move[1], "{:?}", b.log);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(!b.steal_move[1]);
        assert_eq!((b.mons[0].stages[0], b.mons[1].stages[0]), (6, 8), "{:?}", b.log);
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY SNATCHED RATTATA's move!"), "{:?}", b.log);
        assert_eq!(b.log.iter().filter(|l| l.contains("used SWORDS DANCE!")).count(), 1, "{:?}", b.log);
    }

    /// Engine tail: MAGIC COAT (Cmd_trysetmagiccoat, attackcanceler 868-874, BattleScript_MagicCoatBounce): moving
    /// last it fails; up, the foe's GROWL comes back at the foe, with FireRed's lines, the user's ATTACK untouched.
    #[test]
    fn magic_coat_bounces_a_status_move_back() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_MAGIC_COAT"), "{:?}", missing(&all, "MOVE_MAGIC_COAT", BUILT));
        let fresh = || {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_MAGIC_COAT"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b
        };
        // Moving last: it fails.
        let mut last = fresh();
        run_move(&mut last, &all, 0, 0).unwrap();
        assert!(!last.bounce_move[0]);
        assert!(last.log.iter().any(|l| l == "But it failed!"), "{:?}", last.log);
        // Moving first: up, and the foe's GROWL comes back.
        let mut b = fresh();
        run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
        assert!(b.bounce_move[0], "{:?}", b.log);
        b.log.clear();
        run_move(&mut b, &all, 1, 0).unwrap();
        assert!(!b.bounce_move[0]);
        assert_eq!((b.mons[0].stages[0], b.mons[1].stages[0]), (6, 5), "{:?}", b.log);
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY's GROWL was bounced back by MAGIC COAT!"), "{:?}", b.log);
        assert_eq!(b.log.iter().filter(|l| l.contains("used GROWL!")).count(), 1, "{:?}", b.log);
    }

    /// Engine tail: IMPRISON (Cmd_tryimprison, CANCELLER_IMPRISONED, CheckMoveLimitations): it fails with no shared
    /// move; set, the other side's shared move stops with FireRed's line and cannot be chosen; a second use fails;
    /// PRESSURE takes one PP more.
    #[test]
    fn imprison_seals_the_shared_moves() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_IMPRISON"), "{:?}", missing(&all, "MOVE_IMPRISON", BUILT));
        // No move in common: it fails.
        let mut alone = Battle::new(&d, 7);
        alone.flags = 3;
        alone.mons[0] = mon(&d, "Rattata", 20, &["MOVE_IMPRISON", "MOVE_GROWL"], &all);
        alone.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
        run_move(&mut alone, &all, 0, 0).unwrap();
        assert_eq!(alone.mons[0].status3 & battle::STATUS3_IMPRISONED_OTHERS, 0);
        assert!(alone.log.iter().any(|l| l == "But it failed!"), "{:?}", alone.log);
        // TACKLE shared: set, and the foe's TACKLE stops; its GROWL does not.
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_IMPRISON", "MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE", "MOVE_GROWL"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_ne!(b.mons[0].status3 & battle::STATUS3_IMPRISONED_OTHERS, 0);
        assert!(b.log.iter().any(|l| l == "RATTATA sealed the opponent's move(s)!"), "{:?}", b.log);
        assert!(b.is_imprisoned(1, 0) && !b.is_imprisoned(1, 1) && !b.is_imprisoned(0, 1));
        let hp = b.mons[0].hp;
        b.log.clear();
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(b.mons[0].hp, hp, "{:?}", b.log);
        assert!(b.log.iter().any(|l| l == "Foe PIDGEY can't use the sealed TACKLE!"), "{:?}", b.log);
        // A second IMPRISON while one is up fails.
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
        // PRESSURE on the other side takes one PP more.
        let mut p = Battle::new(&d, 7);
        p.flags = 3;
        p.mons[0] = mon(&d, "Rattata", 20, &["MOVE_IMPRISON", "MOVE_TACKLE"], &all);
        p.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
        p.mons[1].ability = 46;
        let before = p.mons[0].pp[0];
        run_move(&mut p, &all, 0, 0).unwrap();
        assert_eq!(p.mons[0].pp[0], before - 2, "{:?}", p.log);
    }

    /// Engine tail: GRUDGE (Cmd_trysetgrudge, Cmd_tryfaintmon 2894-2909): set on its user (a second use fails), ended
    /// by the user's next move; the foe whose move faints the user loses every PP of that move, not with STRUGGLE.
    #[test]
    fn grudge_takes_the_fainting_moves_pp_and_ends_on_the_next_move() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_GRUDGE"), "{:?}", missing(&all, "MOVE_GRUDGE", BUILT));
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_GRUDGE", "MOVE_GROWL"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE", "MOVE_STRUGGLE"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_ne!(b.mons[0].status3 & STATUS3_GRUDGE, 0);
        assert!(b.log.iter().any(|l| l == "RATTATA wants the opponent to bear a GRUDGE!"), "{:?}", b.log);
        // A second GRUDGE while one is up fails (its CANCELLER_FLAGS clears it first, so it is set again: FireRed's
        // test can never pass from the user's own move; the flag is simply set once more).
        let mut again = b.clone();
        run_move(&mut again, &all, 0, 0).unwrap();
        assert_ne!(again.mons[0].status3 & STATUS3_GRUDGE, 0);
        // Its next move ends it.
        let mut later = b.clone();
        run_move(&mut later, &all, 0, 1).unwrap();
        assert_eq!(later.mons[0].status3 & STATUS3_GRUDGE, 0);
        // The foe's TACKLE that faints it loses all its PP, with FireRed's line.
        let mut hit = b.clone();
        hit.mons[0].hp = 1;
        hit.log.clear();
        let before = hit.mons[1].pp[0];
        assert!(before > 0);
        run_move(&mut hit, &all, 1, 0).unwrap();
        assert_eq!(hit.mons[0].hp, 0, "{:?}", hit.log);
        assert_eq!(hit.mons[1].pp[0], 0, "{:?}", hit.log);
        assert!(hit.log.iter().any(|l| l.contains("TACKLE lost all its PP due to the GRUDGE!")), "{:?}", hit.log);
        // STRUGGLE is never touched.
        let mut struggle = b.clone();
        struggle.mons[0].hp = 1;
        struggle.log.clear();
        run_move(&mut struggle, &all, 1, 1).unwrap();
        assert_eq!(struggle.mons[0].hp, 0, "{:?}", struggle.log);
        assert!(!struggle.log.iter().any(|l| l.contains("GRUDGE")), "{:?}", struggle.log);
    }

    /// M3: REST (full HP back, asleep for 3 turns; fails at full HP), ATTRACT (love of the other gender;
    /// OBLIVIOUS says so), SPITE (2 to 5 PP off the target's last move), FACADE (twice the power with a status).
    #[test]
    fn rest_attract_spite_and_facade() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        for m in ["MOVE_REST", "MOVE_ATTRACT", "MOVE_SPITE", "MOVE_FACADE"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let fight = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 5);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log: Vec<String> = b.log.clone();
            (b, log)
        };
        let (b, log) = fight("MOVE_REST", &|b| {
            b.mons[0].hp = 5;
            b.mons[0].status = 1 << 3;
        });
        assert_eq!((b.mons[0].hp, b.mons[0].status), (b.mons[0].stats[0], 3), "{log:?}");
        let (b, log) = fight("MOVE_REST", &|_| {});
        assert!(b.mons[0].status == 0 && log.iter().any(|l| l.contains("HP is full")), "{log:?}");
        // ATTRACT: RATTATA's low byte 200 is male, PIDGEY's 0 female (both 50%).
        let (b, log) = fight("MOVE_ATTRACT", &|b| {
            b.mons[0].personality = (b.mons[0].personality & !0xff) | 200;
            b.mons[1].personality &= !0xff;
        });
        if !log.iter().any(|l| l.contains("missed")) {
            assert_eq!(b.mons[1].status2 & 0xf_0000, 1 << 16, "in love with side 0: {log:?}");
            assert!(log.iter().any(|l| l == "Foe PIDGEY fell in love!"), "{log:?}");
        }
        let (b, _) = fight("MOVE_ATTRACT", &|b| {
            b.mons[0].personality &= !0xff;
            b.mons[1].personality &= !0xff;
        });
        assert_eq!(b.mons[1].status2 & 0xf_0000, 0, "same gender");
        // SPITE.
        let (b, log) = fight("MOVE_SPITE", &|b| b.mons[1].last_move = Some("MOVE_TACKLE".into()));
        if !log.iter().any(|l| l.contains("missed")) {
            let cut = 35 - b.mons[1].pp[0];
            assert!((2..=5).contains(&cut), "{cut}");
            assert_eq!(log.last().map(String::as_str), Some(format!("Reduced Foe PIDGEY's TACKLE by {cut}!").as_str()), "{log:?}");
        }
        // FACADE: twice the power with a status.
        let hit = |status: u32| {
            let (b, _) = fight("MOVE_FACADE", &|b| {
                b.mons[0].status = status;
                b.mons[1].ability = 4;
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
            });
            999 - b.mons[1].hp
        };
        let (plain, poisoned) = (hit(0), hit(1 << 3));
        assert!(poisoned >= plain * 2 - 2 && poisoned <= plain * 2 + 2, "{plain} {poisoned}");
    }

    /// M3: CHARGE doubles its user's next ELECTRIC hit, said with its line; the charge lasts to the end of the
    /// next turn (two ends of turn) and then is gone.
    #[test]
    fn charge_doubles_the_next_electric_move() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_CHARGE"), "{:?}", missing(&all, "MOVE_CHARGE", BUILT));
        let hit = |charged: bool| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Pikachu", 20, &["MOVE_THUNDER_SHOCK"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 4;
            b.mons[1].types = [0, 0];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            if charged {
                b.mons[0].status3 |= STATUS3_CHARGED_UP;
            }
            run_move(&mut b, &all, 0, 0).unwrap();
            999 - b.mons[1].hp
        };
        let (plain, charged) = (hit(false), hit(true));
        assert!(charged >= plain * 2 - 2 && charged <= plain * 2 + 2, "{plain} {charged}");
        let mut b = Battle::new(&d, 7);
        b.flags = 3;
        b.mons[0] = mon(&d, "Pikachu", 20, &["MOVE_CHARGE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].status3 & STATUS3_CHARGED_UP, b.charge_timer[0]), (STATUS3_CHARGED_UP, 2), "{:?}", b.log);
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[0].status3 & STATUS3_CHARGED_UP, STATUS3_CHARGED_UP);
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[0].status3 & STATUS3_CHARGED_UP, 0);
    }

    /// M3: MINIMIZE raises evasion and leaves its user MINIMIZED (STOMP's double); SMELLING SALT doubles against a
    /// paralysed target and heals it with its line, and is a plain hit otherwise.
    #[test]
    fn minimize_and_smelling_salt() {
        let (d, all) = data();
        for m in ["MOVE_MINIMIZE", "MOVE_SMELLING_SALT"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let mut b = Battle::new(&d, 3);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_MINIMIZE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].stages[6], b.mons[0].status3 & (1 << 8)), (7, 1 << 8), "{:?}", b.log);
        let salt = |status: u32, seed: u32| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_SMELLING_SALT"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 4; // no critical hit
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.mons[1].status = status;
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            (999 - b.mons[1].hp, b.mons[1].status, b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>())
        };
        let (plain, status, _) = salt(0, 5);
        let (doubled, healed, log) = salt(1 << 6, 5);
        assert_eq!((status, healed), (0, 0));
        assert!(doubled >= plain * 2 - 2 && doubled <= plain * 2 + 2, "{plain} {doubled}");
        assert_eq!(log.last().map(String::as_str), Some("Foe PIDGEY was healed of paralysis!"), "{log:?}");
    }

    /// STRUGGLE's recoil faints its user as its hit faints the last foe: the recoil's tryfaintmon runs first, so
    /// the user's line comes first, then the foe's; checkteamslost gives DREW, a loss (battle_script_commands.c
    /// 3385-3413, battle_main.c 585). The same on today's rules and on the engine's path.
    #[test]
    fn struggle_recoil_with_both_down_is_the_user_first_and_a_loss() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        for engine in [true] {
            let mut hit = 0;
            for seed in 1..=8 {
                let mut b = Battle::new(&d, seed);
                b.flags = 3;
                b.is_wild = true;
                b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
                b.mons[0].pp = vec![0];
                b.mons[0].hp = 1;
                b.mons[1] = mon(&d, "Pidgey", 2, &["MOVE_TACKLE"], &all);
                b.mons[1].hp = 1;
                let _ = b.play(&d, 0);
                if b.mons[1].hp != 0 {
                    continue; // STRUGGLE missed: the foe's TACKLE ends it another way
                }
                hit += 1;
                let at = |p: &dyn Fn(&str) -> bool| b.log.iter().position(|l| p(l));
                // The script's own lines print the name in capitals (FireRed's buffer); the test's Pokemon is "Rattata".
                let recoil = at(&|l| l.to_uppercase().starts_with(&format!("{} IS HIT WITH RECOIL!", b.mons[0].name.to_uppercase())));
                let mine = at(&|l| l == b.fainted_line(0));
                let foe = at(&|l| l == b.fainted_line(1));
                assert!(recoil.is_some() && recoil < mine && mine < foe, "engine {engine}, seed {seed}: {:?}", b.log);
                assert_eq!((b.mons[0].hp, b.winner), (0, Some(1)), "engine {engine}, seed {seed}: a loss");
            }
            assert!(hit > 0, "engine {engine}: STRUGGLE never landed in 8 seeds");
        }
    }

    /// HandleAction_UseItem's ClearFuryCutterDestinyBondGrudge (battle_main.c 4155): throwing a BALL ends the
    /// FURY CUTTER count and DESTINY BOND, whether the wild Pokemon is caught or the trainer blocks it.
    #[test]
    fn a_ball_ends_the_fury_cutter_count_and_destiny_bond() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        for wild in [true, false] {
            let mut b = Battle::new(&d, 5);
            b.is_wild = wild;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_FURY_CUTTER"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
            b.fury_cutter[0] = 3;
            b.mons[0].status2 |= 1 << 25;
            b.catch(4).unwrap();
            assert_eq!((b.fury_cutter[0], b.mons[0].status2 & (1 << 25)), (0, 0), "wild {wild}");
        }
    }

    /// M3 AI (D-241): Cmd_if_type_effectiveness's numbers, with FireRed's quirks (a STAB move of plain
    /// effectiveness is 60 and matches none; LEVITATE changes nothing here); Cmd_get_how_powerful_move_is by the
    /// moves' damage; and a decision: on the engine's path a trainer never chooses a NORMAL move against a GHOST
    /// (CheckBadMove's x0, -10), where today's shortcut (always x1) does.
    #[test]
    fn the_decisions_see_effectiveness_and_power_on_the_engine() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let mut user = mon(&d, "Charmander", 20, &["MOVE_SCRATCH", "MOVE_EMBER"], &all);
        user.types = [10, 10];
        let mut foe = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
        foe.types = [12, 12]; // GRASS
        assert_eq!(ai_effectiveness(&all, &user, &foe, 10, 40).unwrap(), 80, "FIRE on GRASS with STAB: 120, read as x2");
        assert_eq!(ai_effectiveness(&all, &user, &foe, 0, 40).unwrap(), 40, "NORMAL, no STAB: x1");
        foe.types = [0, 0];
        assert_eq!(ai_effectiveness(&all, &user, &foe, 10, 40).unwrap(), 60, "FIRE with STAB, plain: 60, no match");
        foe.types = [7, 7];
        assert_eq!(ai_effectiveness(&all, &user, &foe, 0, 40).unwrap(), 0, "NORMAL on GHOST");
        foe.types = [4, 4];
        foe.ability = 26;
        assert_eq!(ai_effectiveness(&all, &user, &foe, 4, 40).unwrap(), 40, "LEVITATE: flags only");
        foe.ability = 0;
        // EMBER (40, STAB, x2 on GRASS) does more than SCRATCH (40): SCRATCH is not the most powerful.
        foe.types = [12, 12];
        let rolls = [100u16; 4];
        assert_eq!(ai_how_powerful(&all, &user, &foe, 0, &rolls, false, 0, 0).unwrap(), "MOVE_NOT_MOST_POWERFUL");
        assert_eq!(ai_how_powerful(&all, &user, &foe, 1, &rolls, false, 0, 0).unwrap(), "MOVE_MOST_POWERFUL");
        // The target side's LIGHT SCREEN halves EMBER in AI_CalcDmg (sideStatus): SCRATCH becomes the most powerful.
        let mut plain = foe.clone();
        plain.types = [0, 0];
        assert_eq!(ai_how_powerful(&all, &user, &plain, 1, &rolls, false, 0, 0).unwrap(), "MOVE_MOST_POWERFUL");
        assert_eq!(ai_how_powerful(&all, &user, &plain, 1, &rolls, false, 0, 1 << 1).unwrap(), "MOVE_NOT_MOST_POWERFUL");
        assert_eq!(ai_how_powerful(&all, &user, &plain, 0, &rolls, false, 0, 1 << 1).unwrap(), "MOVE_MOST_POWERFUL");
        // CHARGE doubles an ELECTRIC move in AI_CalcDmg too (1234-1235): THUNDERSHOCK passes TACKLE only charged.
        let mut zapper = mon(&d, "Pikachu", 20, &["MOVE_TACKLE", "MOVE_THUNDER_SHOCK"], &all);
        zapper.types = [0, 0];
        let plain_foe = { let mut f = foe.clone(); f.types = [0, 0]; f };
        let shock_first = |z: &battle::Mon| ai_how_powerful(&all, z, &plain_foe, 1, &rolls, false, 0, 0).unwrap();
        assert_eq!(shock_first(&zapper), "MOVE_NOT_MOST_POWERFUL");
        zapper.status3 |= STATUS3_CHARGED_UP;
        assert_eq!(shock_first(&zapper), "MOVE_MOST_POWERFUL");
        let growl = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
        assert_eq!(ai_how_powerful(&all, &growl, &foe, 0, &rolls, false, 0, 0).unwrap(), "MOVE_POWER_DISCOURAGED");
        // The decision against a GHOST.
        foe.types = [7, 7];
        let picks = || {
            let view = battle::AiView::default();
            let n = (1..=200)
                .filter(|seed| {
                    let mut rng = battle::Rng { state: *seed, calls: 0 };
                    battle::choose_in(&d, &user, &foe, &mut rng, false, view.clone()).unwrap().slot == 0
                })
                .count();
            n
        };
        assert_eq!(picks(), 0, "the engine's decisions never pick SCRATCH against a GHOST");
        // With GROWL beside it SCRATCH is still the most powerful move: only the x0 (CheckBadMove's -10) keeps
        // it from being chosen.
        let user = mon(&d, "Charmander", 20, &["MOVE_SCRATCH", "MOVE_GROWL"], &all);
        let view = battle::AiView::default();
        let scratch = (1..=200)
            .filter(|seed| battle::choose_in(&d, &user, &foe, &mut battle::Rng { state: *seed, calls: 0 }, false, view.clone()).unwrap().slot == 0)
            .count();
        assert_eq!(scratch, 0, "x0 against a GHOST");
    }

    /// M3 AI (D-241): the battle records an ability it shows for the player's side (RecordAbilityBattle), and
    /// on the engine's path get_ability reads it: own ability known; the player's from the record, else the kind's
    /// only ability, or one of its two by a draw; today's shortcut says BLAZE or TORRENT.
    #[test]
    fn the_decisions_read_the_battle_s_record_of_abilities() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        // Shown by SING's stop ("stayed awake using its VITAL SPIRIT"): recorded for side 0 only.
        let mut b = Battle::new(&d, 5);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 14, &["MOVE_TACKLE"], &all);
        b.mons[0].ability = 72;
        b.mons[1] = mon(&d, "Jigglypuff", 13, &["MOVE_SING"], &all);
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!(b.ability_record, 72, "{:?}", b.log);
        let mut b2 = b.clone();
        b2.ability_record = 0;
        b2.mons[1].ability = 72;
        b2.mons[0].ability = 0;
        b2.mons.swap(0, 1);
        run_move(&mut b2, &all, 0, 0).unwrap();
        assert_eq!(b2.ability_record, 0, "the foe's ability is not recorded");
        // INTIMIDATE's start records for battler 0, whoever has it (FireRed's call with battler 0).
        let mut b3 = Battle::new(&d, 8);
        b3.flags = 3;
        b3.mons[0] = mon(&d, "Rattata", 12, &["MOVE_TACKLE"], &all);
        b3.mons[1] = mon(&d, "Ekans", 12, &["MOVE_WRAP"], &all);
        b3.mons[1].ability = 22;
        battle_start(&mut b3, &all).unwrap();
        assert_eq!(b3.ability_record, 22);
        // get_ability: kind_abilities, and what the scripts read.
        let rattata = mon(&d, "Rattata", 12, &["MOVE_TACKLE"], &all);
        let names: Vec<_> = kind_abilities(&all, &rattata).iter().map(|a| all.abilities[usize::from(*a)].clone()).collect();
        assert_eq!(names, ["ABILITY_RUN_AWAY", "ABILITY_GUTS"]);
        // A decision: WATER ABSORB on record keeps WATER GUN out (CheckBadMove, -12); nothing on record, a guess
        // between RUN AWAY and GUTS, does not.
        let absorb = all.abilities.iter().position(|a| a == "ABILITY_WATER_ABSORB").unwrap() as u8;
        let user = mon(&d, "Squirtle", 12, &["MOVE_WATER_GUN", "MOVE_TACKLE"], &all);
        let water_gun = |recorded: u8| {
            let view = battle::AiView { recorded_ability: recorded, target_abilities: kind_abilities(&all, &rattata), ..Default::default() };
            let n = (1..=200).filter(|s| battle::choose_in(&d, &user, &rattata, &mut battle::Rng { state: *s, calls: 0 }, false, view.clone()).unwrap().slot == 0).count();
            n
        };
        assert_eq!(water_gun(absorb), 0);
        assert!(water_gun(0) > 20);
    }

    /// INTIMIDATE: at the battle's start the holder cuts the foe's ATTACK one stage with its line, after a
    /// speed-ordered pass (a draw only on a tie); a Pokémon sent in with it does the same; not at -6.
    #[test]
    fn intimidate_at_the_start_and_on_coming_in() {
        let (d, all) = data();
        let fresh = |speed_tie: bool| {
            let mut b = Battle::new(&d, 8);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Ekans", 12, &["MOVE_WRAP"], &all);
            b.mons[0].ability = 22;
            b.mons[1] = mon(&d, "Pidgey", 12, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 51;
            if speed_tie {
                b.mons[1].stats[3] = b.mons[0].stats[3];
            } else {
                b.mons[1].stats[3] = b.mons[0].stats[3] + 1;
            }
            b.log.clear();
            b
        };
        let mut b = fresh(false);
        let calls = b.rng.calls;
        battle_start(&mut b, &all).unwrap();
        assert_eq!(b.rng.calls - calls, 1, "no draw for the order without a tie; gRandomTurnNumber (2926)");
        assert_eq!(b.mons[1].stages[0], 5);
        assert_eq!(b.mons[0].status3 & STATUS3_INTIMIDATE_POKES, 0);
        assert_eq!(b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>(), vec!["EKANS's INTIMIDATE cuts Wild PIDGEY's ATTACK!".to_string()]);
        let mut b = fresh(true);
        let calls = b.rng.calls;
        battle_start(&mut b, &all).unwrap();
        assert_eq!(b.rng.calls - calls, 2, "a tie draws once, then gRandomTurnNumber");
        // Coming in with it.
        let mut b = fresh(false);
        b.mons[0].ability = 0;
        let mut ekans = mon(&d, "Ekans", 12, &["MOVE_WRAP"], &all);
        ekans.ability = 22;
        // send_in runs Cmd_switchineffects itself: every battle is the engine's (E-1d).
        b.send_in(&d, 0, ekans).unwrap();
        assert_eq!(b.mons[1].stages[0], 5);
        // At -6 it says so instead.
        let mut b = fresh(false);
        b.mons[1].stages[0] = 0;
        battle_start(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].stages[0], 0);
        assert!(b.log.iter().all(|l| !l.contains("cuts")), "{:?}", b.log);
        // No holder, nothing.
        let mut b = fresh(false);
        b.mons[0].ability = 0;
        battle_start(&mut b, &all).unwrap();
        assert!(b.log.is_empty() && b.mons[1].stages[0] == 6);
    }

    /// The owner's find (0.17.3 on): INTIMIDATE cut the stage of the foe that had fainted, not the one that came in. A holder whose foe has
    /// fallen and not been replaced keeps its mark (nothing is cut, nothing said); when the replacement is in, the drop lands on it. Through the
    /// real path the game takes: the faint's end-of-action step with the foe down, then the foe's send-in.
    #[test]
    fn intimidate_waits_for_the_replacement_and_cuts_the_one_that_came_in() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 8);
        b.flags = 3;
        b.mons[0] = mon(&d, "Ekans", 12, &["MOVE_WRAP"], &all);
        b.mons[0].ability = 22;
        b.mons[0].status3 |= STATUS3_INTIMIDATE_POKES;
        b.mons[1] = mon(&d, "Pidgey", 12, &["MOVE_GROWL"], &all);
        b.mons[1].hp = 0;
        b.log.clear();
        fainted_actions_case6(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].stages[0], 6, "nothing is cut on the one that fell");
        assert_ne!(b.mons[0].status3 & STATUS3_INTIMIDATE_POKES, 0, "the holder keeps its mark");
        assert!(b.log.iter().all(|l| !l.contains("cuts")), "{:?}", b.log);
        let mut next = mon(&d, "Rattata", 12, &["MOVE_TACKLE"], &all);
        next.ability = 0;
        b.send_in(&d, 1, next).unwrap();
        assert_eq!(b.mons[1].species.to_uppercase(), "RATTATA");
        assert_eq!(b.mons[1].stages[0], 5, "the drop lands on the incoming Pokemon");
        assert_eq!(b.mons[0].status3 & STATUS3_INTIMIDATE_POKES, 0);
        assert!(b.log.iter().any(|l| l.contains("cuts")), "{:?}", b.log);
    }

    /// CUTE CHARM: a contact hit on it makes a user of the other gender fall in love one time in three, with the
    /// ability's line; never one of the same gender, a genderless one or an OBLIVIOUS one. In love, the user is
    /// "in love with" the holder each turn and half the time "immobilized by love!" with its move lost.
    #[test]
    fn cute_charm_and_love() {
        let (d, all) = data();
        assert_eq!(gender(&all, &mon(&d, "Staryu", 10, &["MOVE_TACKLE"], &all)), 255);
        // RATTATA is PERCENT_FEMALE(50) = 127: female while the low byte is below it.
        let rattata = |low: u32| {
            let mut m = mon(&d, "Rattata", 10, &["MOVE_TACKLE"], &all);
            m.personality = (m.personality & !0xff) | low;
            gender(&all, &m)
        };
        assert_eq!((rattata(126), rattata(127)), (254, 0));
        let go = |seed: u32, user_low: u32, user_ability: u8, user: &str| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, user, 20, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = user_ability;
            b.mons[0].personality = (b.mons[0].personality & !0xff) | user_low;
            b.mons[1] = mon(&d, "Jigglypuff", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 56;
            b.mons[1].personality &= !0xff; // 0: female (JIGGLYPUFF is 75% female, 191)
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            run_move(&mut b, &all, 0, 0).unwrap();
            b
        };
        let count = |user_low: u32, ability: u8, user: &str| (1..=600).filter(|s| go(*s, user_low, ability, user).mons[0].status2 & 0xf_0000 != 0).count();
        // RATTATA is 50% female (127): a low byte of 200 is male, 0 female.
        let male = count(200, 0, "Rattata");
        assert!((140..260).contains(&male), "{male} of 600");
        assert_eq!(count(0, 0, "Rattata"), 0, "same gender");
        assert_eq!(count(200, 12, "Rattata"), 0, "OBLIVIOUS");
        assert_eq!(count(200, 0, "Staryu"), 0, "genderless");
        let b = (1..600).map(|s| go(s, 200, 0, "Rattata")).find(|b| b.mons[0].status2 & 0xf_0000 != 0).unwrap();
        assert_eq!(b.mons[0].status2 & 0xf_0000, 1 << 17, "in love with side 1");
        assert_eq!(b.log.last().map(|l| l.replace('\n', " ")), Some("Foe JIGGLYPUFF's CUTE CHARM infatuated RATTATA!".to_string()));
        // In love: every move says so; about half are lost.
        let mut lost = 0;
        for seed in 1..=400 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
            b.mons[0].status2 |= 1 << 17;
            b.mons[1] = mon(&d, "Jigglypuff", 20, &["MOVE_GROWL"], &all);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log: Vec<String> = b.log.iter().map(|l| l.replace('\n', " ")).collect();
            assert_eq!(log.first().map(String::as_str), Some("RATTATA is in love with Foe JIGGLYPUFF!"), "{log:?}");
            if log.iter().any(|l| l == "RATTATA is immobilized by love!") {
                assert_eq!(b.mons[1].hp, 999, "{log:?}");
                lost += 1;
            }
        }
        assert!((160..240).contains(&lost), "{lost} of 400");
    }

    /// SYNCHRONIZE: a holder poisoned, burned or paralysed by a move gives the same back to its user, with the
    /// ability's line (a toxic as a poison); a POISON user is not affected ("had no effect"); a holder that gives a
    /// status through STATIC... is not in play here; a user statused by the holder's contact ability with
    /// SYNCHRONIZE of its own passes it on (MOVEEND_SYNCHRONIZE_ATTACKER).
    #[test]
    fn synchronize_gives_it_back() {
        let (d, all) = data();
        let go_seed = |m: &str, user: &str, prep: &dyn Fn(&mut Battle), seed: u32| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, user, 20, &[m], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Abra", 20, &["MOVE_TELEPORT"], &all);
            b.mons[1].ability = 28;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log: Vec<String> = b.log.iter().map(|l| l.replace('\n', " ")).collect();
            assert!(log.iter().all(|l| !l.contains('{')), "{log:?}");
            (b, log)
        };
        let go = |m: &str, user: &str, prep: &dyn Fn(&mut Battle)| go_seed(m, user, prep, 4);
        // The first seed on which the move lands on the holder.
        let landed = |m: &str, user: &str| (1..100).map(|seed| go_seed(m, user, &|_| {}, seed)).find(|(b, _)| b.mons[1].status != 0).unwrap();
        let (b, log) = go("MOVE_THUNDER_WAVE", "Pikachu", &|_| {});
        assert_eq!((b.mons[0].status, b.mons[1].status), (1 << 6, 1 << 6), "{log:?}");
        assert_eq!(log.last().map(String::as_str), Some("Foe ABRA's SYNCHRONIZE paralyzed PIKACHU! It may be unable to move!"), "{log:?}");
        let (b, log) = landed("MOVE_TOXIC", "Rattata");
        assert_eq!((b.mons[0].status, b.mons[1].status), (1 << 3, 1 << 7), "a toxic comes back as a poison: {log:?}");
        let (b, log) = landed("MOVE_POISON_POWDER", "Oddish");
        assert_eq!(b.mons[0].status, 0, "{log:?}");
        assert_eq!(log.last().map(String::as_str), Some("Foe ABRA's SYNCHRONIZE had no effect on ODDISH!"), "{log:?}");
        // Without SYNCHRONIZE nothing comes back.
        let (b, _) = go("MOVE_THUNDER_WAVE", "Pikachu", &|b| b.mons[1].ability = 0);
        assert_eq!(b.mons[0].status, 0);
        // The user's own SYNCHRONIZE passes on what the holder's STATIC gave it (MOVEEND_SYNCHRONIZE_ATTACKER).
        let mut passed = 0;
        for seed in 1..60 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Abra", 20, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = 28;
            b.mons[1] = mon(&d, "Pikachu", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 9;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            run_move(&mut b, &all, 0, 0).unwrap();
            if b.mons[0].status == 1 << 6 {
                assert_eq!(b.mons[1].status, 1 << 6, "seed {seed}: {:?}", b.log);
                passed += 1;
            }
        }
        assert!(passed > 5, "{passed}");
    }

    /// NATURAL CURE: a Pokémon leaving by choice loses its status on the new engine; not on today's rules, and
    /// not without the ability.
    #[test]
    fn natural_cure_on_the_way_out() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let go = |ability: u8| {
            let mut b = Battle::new(&d, 3);
            b.flags = 3;
            b.mons[0] = mon(&d, "Staryu", 10, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = ability;
            b.mons[0].status = 1 << 3;
            b.mons[1] = mon(&d, "Pidgey", 10, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 51;
            b.switch_out_abilities(0);
            b.mons[0].status
        };
        assert_eq!(go(30), 0);
        assert_eq!(go(0), 1 << 3);
    }

    /// RUN AWAY on the new engine: a sure escape with its own line, past being wrapped; without it a wrapped
    /// player cannot choose RUN (no turn spent, "Can't escape!"); a SMOKE BALL is read first, with its line.
    /// Today's rules keep their path.
    #[test]
    fn run_away_and_the_run_choice() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let go = |ability: u8, wrapped: bool, smoke: bool| {
            let mut b = Battle::new(&d, 3);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Rattata", 10, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = ability;
            b.mons[0].always_run = ability == 50 || smoke;
            b.mons[0].smoke_ball = smoke;
            b.mons[0].stats[3] = 1; // slow: an ordinary try can fail
            b.mons[1] = mon(&d, "Pidgey", 10, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 51;
            if wrapped {
                b.mons[0].status2 |= 3 << 13;
            }
            b.log.clear();
            let out = b.run();
            (out, b.fled, b.log.last().cloned().unwrap_or_default().replace('\n', " "))
        };
        assert_eq!(go(50, false, false), (battle::RunResult::Escaped, true, "RATTATA fled using RUN AWAY!".into()));
        assert_eq!(go(50, true, false), (battle::RunResult::Escaped, true, "RATTATA fled using RUN AWAY!".into()));
        assert_eq!(go(50, true, true), (battle::RunResult::Escaped, true, "RATTATA fled using its SMOKE BALL!".into()));
        assert_eq!(go(0, true, false), (battle::RunResult::Forbidden, false, "Can't escape!".into()));
    }

    /// COMPOUND EYES multiplies the move's accuracy after the stages by 130 / 100 (a 70 becomes 91); GUTS gives
    /// half again the ATTACK (before its stage) with any status, and a burn does not halve it; neither changes
    /// today's rules (D-221).
    #[test]
    fn compound_eyes_and_guts() {
        let (d, all) = data();
        let user = mon(&d, "Butterfree", 30, &["MOVE_STUN_SPORE"], &all);
        let foe = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        let stun = move_of(&all, "MOVE_STUN_SPORE").unwrap();
        let hits = |ability: u8, engine: bool| {
            let mut a = user.clone();
            a.ability = ability;
            let mut rng = battle::Rng { state: 7, calls: 0 };
            (0..10_000)
                .filter(|_| if engine { battle::accuracy_roll_in(&stun, 1, 3, &a, &foe, &mut rng, 0) } else { battle::accuracy_roll(&stun, 1, 3, &a, &foe, &mut rng) })
                .count()
        };
        // STUN SPORE: accuracy 75; 75 x 1.3 = 97.
        let (plain, eyes, today) = (hits(0, true), hits(14, true), hits(14, false));
        assert!((7300..7700).contains(&plain) && (9550..9850).contains(&eyes), "{plain} {eyes}");
        assert!((7300..7700).contains(&today), "today's rules unchanged: {today}");
        let mut a = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
        let mut t = foe.clone();
        t.types = [0, 0];
        let dmg = |a: &battle::Mon, engine: bool| if engine { battle::base_damage_in(a, &t, 35, 0, false, true, 0, false) } else { battle::base_damage_as(a, &t, 35, 0, false, true) };
        a.ability = 62;
        let healthy = dmg(&a, true);
        a.status = 1 << 3; // poisoned
        let poisoned = dmg(&a, true);
        a.status = 1 << 4; // burned: boosted and not halved
        let burned = dmg(&a, true);
        assert!(poisoned > healthy * 13 / 10 && burned == poisoned, "{healthy} {poisoned} {burned}");
        a.stages[0] = 8; // the boost is on the stat before its stage
        let staged = dmg(&a, true);
        let mut plain_a = a.clone();
        plain_a.status = 0;
        assert!(staged > dmg(&plain_a, true) * 13 / 10, "{staged}");
        a.stages[0] = 6;
        assert_eq!(dmg(&a, false), healthy, "today's rules: burned, no boost, no halving");
        a.ability = 0;
        assert!(dmg(&a, true) < healthy, "a burn halves without GUTS");
    }

    /// M3: MOVEEND_IMMUNITY_ABILITIES. At a move's end each battler, in order, whose ability cures what it has is
    /// cured with its line (WATER VEIL a burn; VITAL SPIRIT sleep, and a nightmare with it); the case runs again
    /// until none has one. Without those abilities nothing is cured.
    #[test]
    fn abilities_cure_their_status_at_a_moves_end() {
        let (d, all) = data();
        let go = |abilities: [u8; 2]| {
            let mut b = Battle::new(&d, 3);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_GROWL"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[0].ability = abilities[0];
            b.mons[0].status = 1 << 4;
            b.mons[1].ability = abilities[1];
            b.mons[1].status = 3;
            b.mons[1].status2 |= 1 << 27;
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log: Vec<String> = b.log.iter().map(|l| l.replace('\n', " ")).collect();
            (b, log)
        };
        let (b, log) = go([41, 72]);
        assert_eq!((b.mons[0].status, b.mons[1].status, b.mons[1].status2 & (1 << 27)), (0, 0, 0));
        assert_eq!(
            log[log.len() - 2..],
            ["BULBASAUR's WATER VEIL cured its burn problem!", "Foe PIDGEY's VITAL SPIRIT cured its sleep problem!"],
            "{log:?}"
        );
        let (b, log) = go([65, 51]);
        assert_eq!((b.mons[0].status, b.mons[1].status), (1 << 4, 3));
        assert!(log.iter().all(|l| !l.contains("cured")), "{log:?}");
    }

    /// M3: the end-of-turn abilities. SPEED BOOST raises SPEED at the end of each turn but the one its Pokémon came
    /// in (isFirstTurn), never past +6; SHED SKIN draws a third only when there is a status, and cures it with its
    /// line; with no status nothing is drawn.
    #[test]
    fn end_of_turn_abilities_follow_firered() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 4);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_GROWL"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
        b.mons[1].ability = 3; // SPEED BOOST
        b.chosen_move = [Some("MOVE_GROWL".into()), Some("MOVE_GROWL".into()), None, None];
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].stages[2], 6, "not on the turn it came in");
        b.first_turn = [1, 1, 1, 1];
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].stages[2], 7);
        assert_eq!(b.log.last().map(String::as_str), Some("Foe PIDGEY's SPEED BOOST raised its SPEED!"));
        b.mons[1].stages[2] = 12;
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert!(b.log.is_empty() && b.mons[1].stages[2] == 12, "{:?}", b.log);
        // SHED SKIN (61): no status, no draw (only the turn's own).
        b.mons[1].ability = 61;
        let calls = b.rng.calls;
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.rng.calls - calls, 1);
        // Poisoned: one draw more each turn, a cure one time in three, with its line.
        let mut cured = None;
        for turn in 0..60 {
            b.mons[1].status = 1 << 3;
            b.mons[1].hp = b.mons[1].stats[0];
            b.log.clear();
            let calls = b.rng.calls;
            end_of_turn(&mut b, &all).unwrap();
            assert_eq!(b.rng.calls - calls, 2, "turn {turn}");
            if b.mons[1].status == 0 {
                cured = Some(b.log.clone());
                break;
            }
        }
        let log = cured.expect("never cured in 60 turns");
        assert_eq!(log.first().map(String::as_str), Some("Foe PIDGEY's SHED SKIN cured its poison problem!"), "{log:?}");
        // Cured before the poison step: no poison damage that turn.
        assert_eq!(b.mons[1].hp, b.mons[1].stats[0]);
    }

    /// M3: THRASH locks its user in for two or three turns (one PP), whatever the player picks, then confuses it
    /// by fatigue with FireRed's line; a turn it could not move ends the rampage with no confusion; OWN TEMPO
    /// keeps it from the confusion without a line.
    #[test]
    fn thrash_rampages_then_confuses() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_THRASH") && runs_today(&all, "MOVE_OUTRAGE") && runs_today(&all, "MOVE_PETAL_DANCE"));
        let mut checked = 0;
        for seed in 1..40 {
            let (mut b, d2) = engine_battle(&d, &all, seed, &["MOVE_THRASH", "MOVE_GROWL"], &["MOVE_GROWL"]);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            let pp = b.mons[0].pp[0];
            b.play(&d2, 0).unwrap();
            if b.mons[0].status2 & (0b11 << 10) == 0 {
                continue; // missed: no rampage
            }
            let turns = 1 + ((b.mons[0].status2 >> 10) & 3);
            let mut played = 1;
            while b.mons[0].status2 & (1 << 12) != 0 && played < 5 {
                b.play(&d2, 1).unwrap();
                assert!(!b.log.iter().any(|l| l.contains("BULBASAUR used GROWL")), "{:?}", b.log);
                played += 1;
            }
            assert!((2..=3).contains(&played) && played == turns, "seed {seed}: {played} of {turns}");
            assert_eq!(b.mons[0].pp[0], pp - 1, "one PP for the whole rampage");
            assert!((1..=5).contains(&(b.mons[0].status2 & 7)), "confused");
            assert!(b.log.iter().any(|l| l == "BULBASAUR became confused due to fatigue!"), "{:?}", b.log);
            checked += 1;
        }
        assert!(checked >= 10, "{checked}");
        // The end of the turn by itself: a turn it could not move ends the rampage; OWN TEMPO, no confusion.
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_GROWL"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
        b.chosen_move = [Some("MOVE_GROWL".into()), Some("MOVE_GROWL".into()), None, None];
        b.mons[0].status2 |= (1 << 12) | (2 << 10);
        b.unable[0] = true;
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[0].status2 & ((1 << 12) | (0b11 << 10) | 7), 0);
        b.unable[0] = false;
        b.mons[0].status2 |= (1 << 12) | (1 << 10);
        b.mons[0].ability = 20; // OWN TEMPO
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[0].status2 & ((1 << 12) | 7), 0);
        assert!(b.log.is_empty(), "{:?}", b.log);
    }

    /// M3: AtkCanceller in the engine's attackcanceler, step by step with FireRed's lines and draws.
    #[test]
    fn what_stops_a_pokemon_before_its_move() {
        let (d, all) = data();
        let run = |seed: u32, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_TACKLE", "MOVE_FLAME_WHEEL"], &all);
            b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
            prep(&mut b);
            b.log.clear();
            let (hp, calls) = (b.mons[1].hp, b.rng.calls);
            run_move(&mut b, &all, 0, 0).unwrap();
            assert!(b.log.iter().all(|l| !l.contains('{')), "{:?}", b.log);
            (b.mons[1].hp < hp, b.rng.calls - calls, b)
        };
        let used = |b: &Battle| b.log.iter().any(|l| l == "BULBASAUR used TACKLE!");
        // Asleep, two turns left: one less, "is fast asleep.", no move, no draw.
        let (_, draws, b) = run(1, &|b| b.mons[0].status = 2);
        assert_eq!((b.mons[0].status, draws, used(&b)), (1, 0, false));
        assert_eq!(b.log, vec!["BULBASAUR is fast asleep.".to_string()]);
        // The last turn: "woke up!", then the move.
        let (_, _, b) = run(1, &|b| b.mons[0].status = 1);
        assert_eq!(b.mons[0].status, 0);
        assert_eq!(b.log.first().map(String::as_str), Some("BULBASAUR woke up!"));
        assert!(used(&b), "{:?}", b.log);
        // EARLY BIRD: two less, so from two it wakes.
        let (_, _, b) = run(1, &|b| {
            b.mons[0].status = 2;
            b.mons[0].ability = 48;
        });
        assert!(b.mons[0].status == 0 && used(&b), "{:?}", b.log);
        // Frozen: one draw; four in five stays ("is frozen solid!", no "used"), else "was defrosted!" and moves.
        let mut seen = [false; 2];
        for seed in 1..60 {
            let (_, _, b) = run(seed, &|b| b.mons[0].status = 1 << 5);
            if b.mons[0].status == 0 {
                assert_eq!(b.log.first().map(String::as_str), Some("BULBASAUR was defrosted!"), "{:?}", b.log);
                assert!(used(&b));
                seen[1] = true;
            } else {
                assert_eq!(b.log, vec!["BULBASAUR is frozen solid!".to_string()]);
                seen[0] = true;
            }
        }
        assert_eq!(seen, [true, true]);
        // FLAME WHEEL thaws its user at the THAW step.
        let mut thawed = false;
        for seed in 1..60 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_FLAME_WHEEL"], &all);
            b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
            b.mons[0].status = 1 << 5;
            run_move(&mut b, &all, 0, 0).unwrap();
            if b.log.iter().any(|l| l == "BULBASAUR was defrosted by FLAME WHEEL!") {
                assert_eq!(b.mons[0].status, 0);
                thawed = true;
            }
        }
        assert!(thawed);
        // Confused: one turn less; half the time it moves ("is confused!" then "used"), else hits itself.
        let mut seen = [false; 2];
        for seed in 1..60 {
            let (_, _, b) = run(seed, &|b| b.mons[0].status2 = 3);
            assert_eq!(b.mons[0].status2 & 7, 2);
            assert_eq!(b.log.first().map(String::as_str), Some("BULBASAUR is confused!"));
            if used(&b) {
                seen[0] = true;
            } else {
                assert!(b.log.iter().any(|l| l == "It hurt itself in its confusion!") && b.mons[0].hp < b.mons[0].stats[0] && b.unable[0], "{:?}", b.log);
                seen[1] = true;
            }
        }
        assert_eq!(seen, [true, true]);
        // The last turn of confusion: "snapped out of confusion!", then the move.
        let (_, _, b) = run(1, &|b| b.mons[0].status2 = 1);
        assert_eq!(b.log.first().map(String::as_str), Some("BULBASAUR snapped out of confusion!"));
        assert!(used(&b));
        // Paralysed: one in four "is paralyzed! It can't move!", which also ends a locked move.
        let mut stopped = false;
        for seed in 1..60 {
            let (_, _, b) = run(seed, &|b| {
                b.mons[0].status = 1 << 6;
                b.mons[0].status2 |= 1 << 12;
            });
            if !used(&b) {
                assert_eq!(b.log, vec!["BULBASAUR is paralyzed! It can't move!".to_string()]);
                assert_eq!(b.mons[0].status2 & (1 << 12), 0, "the lock ends");
                stopped = true;
            }
        }
        assert!(stopped);
        // TRUANT: loafs while its counter is set; the counter flips at the end of each turn.
        let (_, _, mut b) = run(1, &|b| {
            b.mons[0].ability = 54;
            b.truant[0] = true;
        });
        assert_eq!(b.log, vec!["BULBASAUR is loafing around!".to_string()]);
        b.chosen_move = [Some("MOVE_TACKLE".into()), Some("MOVE_GROWL".into()), None, None];
        end_of_turn(&mut b, &all).unwrap();
        assert!(!b.truant[0]);
    }

    /// Obedience (battle_util.c IsMonDisobedient): a traded level 25 Pokemon with no badges disobeys; over fixed seeds
    /// it shows the random move, the nap, hitting itself and a loaf line. At level 10, with the EARTHBADGE, or with
    /// the player as its original trainer it obeys on every seed.
    #[test]
    fn a_traded_pokemon_above_its_badges_disobeys() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let run = |seed: u32, level: u16, badges: u8, traded: bool| {
            let (mut b, d2) = engine_battle(&d, &all, seed, &["MOVE_TACKLE", "MOVE_GROWL", "MOVE_LEER"], &["MOVE_GROWL"]);
            b.owner = Some((1234, "RED".to_string()));
            b.mons[0].level = level;
            b.mons[0].ot_id = if traded { 5678 } else { 1234 };
            b.mons[0].ot_name = Some(if traded { "SAIGE" } else { "RED" }.to_string());
            b.set_obedience_badges(badges);
            b.log.clear();
            b.play(&d2, 0).unwrap();
            b.log
        };
        let has = |log: &[String], s: &str| log.iter().any(|l| l.contains(s));
        let (mut random, mut nap, mut hurt, mut loaf) = (false, false, false, false);
        for seed in 1..400 {
            let log = run(seed, 25, 0, true);
            random |= has(&log, "ignored orders!") && has(&log, "used");
            nap |= has(&log, "began to nap!");
            hurt |= has(&log, "hurt itself");
            loaf |= has(&log, "loafing around") || has(&log, "won't obey") || has(&log, "turned away");
            for (level, badges, traded) in [(10, 0, true), (25, 1 << 7, true), (25, 0, false)] {
                let log = run(seed, level, badges, traded);
                assert!(!has(&log, "ignored") && !has(&log, "nap") && !has(&log, "loafing") && !has(&log, "obey") && !has(&log, "turned away"), "{seed} {level} {badges} {traded}: {log:?}");
            }
        }
        assert!(random && nap && hurt && loaf, "{random} {nap} {hurt} {loaf}");
    }

    /// M3: BIDE stores energy for two turns ("is storing energy!") and then gives back twice the damage taken since
    /// it began ("unleashed energy!"), at whoever gave it; with nothing taken, "But it failed!". The end of the
    /// turn's damage (poison) does not count (HITMARKER_SKIP_DMG_TRACK).
    #[test]
    fn bide_gives_back_twice_what_it_took() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        assert!(runs_today(&all, "MOVE_BIDE"));
        let mut checked = 0;
        for seed in 1..30 {
            let (mut b, d2) = engine_battle(&d, &all, seed, &["MOVE_BIDE", "MOVE_GROWL"], &["MOVE_TACKLE"]);
            b.mons[0].stats[0] = 999;
            b.mons[0].hp = 999;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.mons[0].status = 1 << 3; // poisoned: its damage must not count
            b.play(&d2, 0).unwrap();
            let after_first = b.taken_damage[0];
            b.play(&d2, 1).unwrap();
            assert!(b.log.iter().any(|l| l == "BULBASAUR is storing energy!"), "{:?}", b.log);
            let taken = b.taken_damage[0];
            let (foe_hp, hp2) = (b.mons[1].hp, b.mons[0].hp);
            b.play(&d2, 1).unwrap();
            assert!(b.log.iter().any(|l| l == "BULBASAUR unleashed energy!"), "{:?}", b.log);
            if taken == 0 {
                assert!(b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
                continue;
            }
            // The poison of two ends of turn is not in it: only TACKLE's hits.
            assert_eq!(taken, u32::from(999 - hp2) - 2 * (999 / 8), "seed {seed}");
            if b.mons[1].hp < foe_hp {
                assert_eq!(u32::from(foe_hp - b.mons[1].hp), 2 * taken, "seed {seed}: after_first {after_first}");
                checked += 1;
            }
        }
        assert!(checked >= 5, "{checked}");
        // Nothing taken: "But it failed!".
        let (mut b, d2) = engine_battle(&d, &all, 3, &["MOVE_BIDE", "MOVE_GROWL"], &["MOVE_GROWL"]);
        for pick in [0, 1, 1] {
            b.play(&d2, pick).unwrap();
        }
        assert!(b.log.iter().any(|l| l == "But it failed!"), "{:?}", b.log);
    }

    /// BIDE with a faster foe (Fable's review): the sum is read at the canceller on the third turn, so the foe's hit
    /// that turn is in the return too.
    #[test]
    fn bide_reads_its_sum_when_it_unleashes() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let mut checked = 0;
        for seed in 1..30 {
            let (mut b, d2) = engine_battle(&d, &all, seed, &["MOVE_BIDE", "MOVE_GROWL"], &["MOVE_TACKLE"]);
            b.mons[0].stats[3] = 1; // the foe moves first every turn
            b.mons[1].stats[3] = 999;
            for m in 0..2 {
                b.mons[m].stats[0] = 999;
                b.mons[m].hp = 999;
            }
            b.play(&d2, 0).unwrap();
            b.play(&d2, 1).unwrap();
            let (taken2, foe_hp) = (b.taken_damage[0], b.mons[1].hp);
            b.play(&d2, 1).unwrap();
            let taken3 = b.taken_damage[0];
            if b.mons[1].hp < foe_hp && taken3 > taken2 {
                assert_eq!(u32::from(foe_hp - b.mons[1].hp), 2 * taken3, "seed {seed}: the third hit counts");
                checked += 1;
            }
        }
        assert!(checked >= 5, "{checked}");
    }

    /// M3: ROLLOUT and FURY CUTTER's powers (Cmd_rolloutdamagecalculation, Cmd_furycuttercalc).
    #[test]
    fn rollout_and_fury_cutter_powers_double() {
        assert_eq!([4, 3, 2, 1, 0].map(|t| rollout_power(30, t, false)), [30, 60, 120, 240, 480]);
        assert_eq!([4, 3, 2, 1, 0].map(|t| rollout_power(30, t, true)), [60, 120, 240, 480, 960]);
        assert_eq!([1, 2, 3, 4, 5].map(|c| fury_cutter_power(10, c)), [10, 20, 40, 80, 160]);
    }

    /// M3: ROLLOUT locks its user in for five hits, then lets go; a miss ends it at once; a stop on its second turn
    /// (a flinch, CancelMultiTurnMoves) resets its timer (M4 note 16). FURY CUTTER's counter climbs to 5 and a miss
    /// resets it.
    #[test]
    fn rollout_rolls_five_times_and_fury_cutter_counts() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_ROLLOUT") && runs_today(&all, "MOVE_ICE_BALL") && runs_today(&all, "MOVE_FURY_CUTTER"));
        let _ = DATA.set(Some(all.clone()));
        let mut full = false;
        for seed in 1..40 {
            let (mut b, d2) = engine_battle(&d, &all, seed, &["MOVE_ROLLOUT", "MOVE_GROWL"], &["MOVE_GROWL"]);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            let pp = b.mons[0].pp[0];
            let mut timers = vec![];
            for turn in 0..5 {
                b.play(&d2, if turn == 0 { 0 } else { 1 }).unwrap();
                timers.push(b.rollout_timer[0]);
                if b.rollout_timer[0] == 0 {
                    break;
                }
            }
            if timers == [4, 3, 2, 1, 0] {
                assert_eq!(b.mons[0].status2 & (1 << 12), 0, "let go after five");
                assert_eq!(b.mons[0].pp[0], pp - 1, "one PP");
                full = true;
            } else {
                // A miss on the way: the lock and the timer go at once.
                assert_eq!((b.rollout_timer[0], b.mons[0].status2 & (1 << 12)), (0, 0), "{timers:?}");
            }
        }
        assert!(full, "no five-hit ROLLOUT in 40 seeds");
        // The second hit's power is double the first's (Cmd_rolloutdamagecalculation).
        let base = all.moves["MOVE_ROLLOUT"].power;
        assert_eq!(rollout_power(base as u16, 3, false), 2 * rollout_power(base as u16, 4, false));
        // A flinch on the second turn: the timer and the lock go (the canceller's CancelMultiTurnMoves).
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_ROLLOUT"], &all);
        b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
        b.mons[0].status2 |= (1 << 12) | (1 << 3);
        b.rollout_timer[0] = 4;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.rollout_timer[0], b.mons[0].status2 & (1 << 12)), (0, 0));
        // FURY CUTTER: the counter climbs on each hit, stops at 5, and a miss resets it.
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_FURY_CUTTER"], &all);
        b.mons[1] = mon(&d, "Pidgey", 60, &["MOVE_GROWL"], &all);
        b.mons[1].stats[0] = 999;
        let mut last = 0;
        for _ in 0..12 {
            b.mons[1].hp = 999;
            let out = run_move(&mut b, &all, 0, 0).unwrap();
            let now = b.fury_cutter[0];
            if out.hit {
                assert_eq!(now, (last + 1).min(5));
            } else {
                assert_eq!(now, 0);
            }
            last = now;
        }
    }

    /// Fable's review: the doubled power reaches the damage. FURY CUTTER's second hit does what typed_damage_as gives
    /// at twice the power, with the same draws in FireRed's order (accuracy, critical, the 85-100 roll).
    #[test]
    fn fury_cutter_s_second_hit_hits_at_twice_the_power() {
        let (d, all) = data();
        let mv = move_of(&all, "MOVE_FURY_CUTTER").unwrap();
        let mut checked = 0;
        for seed in 1..80 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_FURY_CUTTER"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            if !run_move(&mut b, &all, 0, 0).unwrap().hit || b.fury_cutter[0] != 1 {
                continue;
            }
            let mut rng = b.rng.clone();
            if u32::from(rng.next() % 100 + 1) > u32::from(mv.accuracy) {
                continue;
            }
            let critical = rng.next() % 16 == 0;
            let (base, _) = battle::typed_damage_as(&b.mons[0], &b.mons[1], 2 * mv.power, mv.move_type, critical, battle::is_physical(b.split, &mv));
            let expected = (base * (100 - u32::from(rng.next() % 16)) / 100).max(1) as u16;
            let hp = b.mons[1].hp;
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!((b.fury_cutter[0], hp - b.mons[1].hp), (2, expected), "seed {seed}");
            checked += 1;
        }
        assert!(checked >= 10, "{checked}");
    }

    /// M3: UPROAR locks its user in for two to five turns with "caused an UPROAR!", one PP; each end of turn says
    /// "is making an UPROAR!" until "calmed down."; while it lasts every sleeper but a SOUNDPROOF one wakes ("woke
    /// up in the UPROAR!") at the end of the turn, and a sleeper about to move wakes there (the canceller).
    #[test]
    fn uproar_keeps_everyone_awake() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_UPROAR"));
        let _ = DATA.set(Some(all.clone()));
        let mut full = false;
        for seed in 1..40 {
            let (mut b, d2) = engine_battle(&d, &all, seed, &["MOVE_UPROAR", "MOVE_GROWL"], &["MOVE_GROWL"]);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            let pp = b.mons[0].pp[0];
            b.play(&d2, 0).unwrap();
            if !b.log.iter().any(|l| l == "BULBASAUR caused an UPROAR!") {
                continue; // missed
            }
            let turns = 1 + ((b.mons[0].status2 >> 4) & 7);
            assert!((2..=5).contains(&turns), "{turns}");
            let mut played = 1;
            while !b.log.iter().any(|l| l == "BULBASAUR calmed down.") && played < 7 {
                assert!(b.log.iter().any(|l| l == "BULBASAUR is making an UPROAR!"), "{:?}", b.log);
                b.play(&d2, 1).unwrap();
                assert!(!b.log.iter().any(|l| l == "BULBASAUR used GROWL!"), "{:?}", b.log);
                played += 1;
            }
            assert_eq!(played, turns, "seed {seed}");
            assert_eq!(b.mons[0].pp[0], pp - 1, "one PP");
            assert_eq!(b.mons[0].status2 & ((1 << 12) | 0x70), 0);
            full = true;
            break;
        }
        assert!(full);
        // The end of the turn wakes a sleeper; a SOUNDPROOF one sleeps on.
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_UPROAR"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
        b.chosen_move = [Some("MOVE_UPROAR".into()), Some("MOVE_GROWL".into()), None, None];
        b.mons[0].status2 |= (1 << 12) | (3 << 4);
        b.mons[1].status = 3;
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].status & 7, 0);
        assert_eq!(b.log[..2].to_vec(), vec!["Foe PIDGEY woke up in the UPROAR!".to_string(), "BULBASAUR is making an UPROAR!".to_string()]);
        b.mons[1].status = 3;
        b.mons[1].ability = 43; // SOUNDPROOF
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].status & 7, 3);
        // The canceller: a sleeper about to move during an UPROAR wakes, then moves.
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_GROWL"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_UPROAR"], &all);
        b.mons[1].status2 |= 0x20;
        b.mons[0].status = 3;
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[0].status & 7, 0);
        assert_eq!(b.log.first().map(String::as_str), Some("BULBASAUR woke up in the UPROAR!"));
        assert!(b.log.iter().any(|l| l == "BULBASAUR used GROWL!"), "{:?}", b.log);
    }

    /// What still keeps moves off the engine, most moves first (run with --nocapture to read it).
    #[test]
    fn what_keeps_moves_off_the_engine() {
        let (_, all) = data();
        let mut count: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
        for m in all.moves.keys().filter(|m| *m != "MOVE_NONE") {
            let miss = missing(&all, m, BUILT);
            for x in &miss {
                let e = count.entry(x.clone()).or_default();
                e.0 += 1;
                if miss.len() == 1 {
                    e.1 += 1;
                }
            }
        }
        let on = all.moves.keys().filter(|m| *m != "MOVE_NONE" && runs_today(&all, m)).count();
        println!("{on} moves on the engine, {} still off", all.moves.len() - 1 - on);
        // SWEEP_DETAIL=1: each move still off with everything it lacks.
        if std::env::var("SWEEP_DETAIL").is_ok() {
            let mut off: Vec<_> = all.moves.keys().filter(|m| *m != "MOVE_NONE").map(|m| (m.clone(), missing(&all, m, BUILT))).filter(|(_, x)| !x.is_empty()).collect();
            off.sort_by_key(|(m, x)| (x.len(), m.clone()));
            for (m, x) in off {
                println!("  {m}: {}", x.join("; "));
            }
        }
        let mut v: Vec<_> = count.into_iter().collect();
        v.sort_by(|a, b| (b.1 .0, b.1 .1).cmp(&(a.1 .0, a.1 .1)));
        for (what, (all_n, alone)) in v.iter().take(30) {
            println!("{alone:3} alone {all_n:3} in all  {what}");
        }
    }

    /// M3: the moves that change two stats. BULK UP raises ATTACK and DEFENSE with a line each; with one at +6
    /// only the other goes up; with both at +6 the move says neither can (BattleScript_CantRaiseMultipleStats).
    /// TICKLE lowers the foe's ATTACK and DEFENSE the same way, after its accuracy roll.
    #[test]
    fn two_stat_moves_change_both_or_say_why_not() {
        let (d, all) = data();
        for m in ["MOVE_BULK_UP", "MOVE_CALM_MIND", "MOVE_COSMIC_POWER", "MOVE_DRAGON_DANCE", "MOVE_TICKLE"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let go = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 2);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 20, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            assert!(b.log.iter().all(|l| !l.contains('{')), "{:?}", b.log);
            b
        };
        let b = go("MOVE_BULK_UP", &|_| {});
        assert_eq!((b.mons[0].stages[0], b.mons[0].stages[1]), (7, 7));
        assert!(b.log.contains(&"BULBASAUR's ATTACK rose!".to_string()) && b.log.contains(&"BULBASAUR's DEFENSE rose!".to_string()), "{:?}", b.log);
        let b = go("MOVE_BULK_UP", &|b| b.mons[0].stages[0] = 12);
        assert_eq!((b.mons[0].stages[0], b.mons[0].stages[1]), (12, 7), "{:?}", b.log);
        let b = go("MOVE_BULK_UP", &|b| {
            b.mons[0].stages[0] = 12;
            b.mons[0].stages[1] = 12;
        });
        assert_eq!(b.log.len(), 2, "{:?}", b.log);
        assert!(b.log[1].contains("won't go") && b.log[1].contains("higher"), "{:?}", b.log);
        let b = go("MOVE_DRAGON_DANCE", &|_| {});
        assert_eq!((b.mons[0].stages[0], b.mons[0].stages[2]), (7, 7));
        // TICKLE: both down on a hit; at -6 both, it says neither can go lower.
        let mut seen = false;
        for seed in 1..20 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_TICKLE"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            run_move(&mut b, &all, 0, 0).unwrap();
            if b.mons[1].stages[0] == 5 {
                assert_eq!(b.mons[1].stages[1], 5);
                seen = true;
            }
        }
        assert!(seen);
        let b = go("MOVE_TICKLE", &|b| {
            b.mons[1].stages[0] = 0;
            b.mons[1].stages[1] = 0;
        });
        assert!(b.log.last().is_some_and(|l| l.contains("won't go") && l.contains("lower")), "{:?}", b.log);
    }

    /// M3: weather. RAIN DANCE, SUNNY DAY, SANDSTORM and HAIL set five turns of their weather with FireRed's line
    /// ("But it failed!" when it is up already); each end of turn says it goes on, then that it ends on the
    /// fifth; a sandstorm or hail takes a sixteenth from each battler it can hurt, in the end of the turn's order.
    #[test]
    fn weather_lasts_five_turns_with_firered_s_lines() {
        let (d, all) = data();
        for m in ["MOVE_RAIN_DANCE", "MOVE_SUNNY_DAY", "MOVE_SANDSTORM", "MOVE_HAIL"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let flat = |log: &[String]| log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let fresh = |m: &str| {
            let mut b = Battle::new(&d, 3);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 20, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[0].stats[3] = 999;
            b.chosen_move = [Some(m.into()), Some("MOVE_GROWL".into()), None, None];
            b.log.clear();
            b
        };
        let ends = |b: &mut Battle| {
            b.log.clear();
            end_of_turn(b, &all).unwrap();
            flat(&b.log)
        };
        let mut b = fresh("MOVE_RAIN_DANCE");
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(flat(&b.log), vec!["BULBASAUR used RAIN DANCE!", "It started to rain!"]);
        assert_eq!((b.weather, b.weather_turns), (1, 5));
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.last().map(String::as_str), Some("But it failed!"), "{:?}", b.log);
        assert_eq!(b.weather_turns, 5, "a failed RAIN DANCE does not restart the count");
        for _ in 0..4 {
            assert_eq!(ends(&mut b), vec!["Rain continues to fall."]);
        }
        assert_eq!(ends(&mut b), vec!["The rain stopped."]);
        assert_eq!(b.weather, 0);
        assert!(ends(&mut b).is_empty());

        let mut b = fresh("MOVE_SUNNY_DAY");
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "The sunlight got bright!"), "{:?}", b.log);
        for _ in 0..4 {
            assert_eq!(ends(&mut b), vec!["The sunlight is strong."]);
        }
        assert_eq!(ends(&mut b), vec!["The sunlight faded."]);

        // A sandstorm buffets both (the faster first); ROCK, STEEL, GROUND and SAND VEIL are spared.
        let mut b = fresh("MOVE_SANDSTORM");
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "A sandstorm brewed!"), "{:?}", b.log);
        let hp = [b.mons[0].hp, b.mons[1].hp];
        assert_eq!(
            ends(&mut b),
            vec!["The sandstorm rages.", "BULBASAUR is buffeted by the sandstorm!", "Foe PIDGEY is buffeted by the sandstorm!"]
        );
        assert_eq!(b.mons[0].hp, hp[0] - (b.mons[0].stats[0] / 16).max(1));
        assert_eq!(b.mons[1].hp, hp[1] - (b.mons[1].stats[0] / 16).max(1));
        b.mons[0].types = [5, 5]; // ROCK
        b.mons[1].ability = 8; // SAND VEIL
        assert_eq!(ends(&mut b), vec!["The sandstorm rages."]);
        b.mons[0].types = [0, 0];
        b.mons[1].ability = 77; // AIR LOCK: the weather has no effect, but its turns still count
        assert_eq!(ends(&mut b), vec!["The sandstorm rages."]);
        b.mons[1].ability = 0;
        b.mons[0].types = [8, 8]; // STEEL
        b.mons[1].types = [4, 4]; // GROUND
        assert_eq!(ends(&mut b), vec!["The sandstorm rages."]);
        assert_eq!(ends(&mut b), vec!["The sandstorm subsided."]);
        assert_eq!(b.weather, 0);

        // Hail spares ICE; a sixteenth is at least 1.
        let mut b = fresh("MOVE_HAIL");
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l == "It started to hail!"), "{:?}", b.log);
        b.mons[0].types = [15, 15];
        b.mons[1].stats[0] = 10;
        b.mons[1].hp = 10;
        assert_eq!(ends(&mut b), vec!["Hail continues to fall.", "Foe PIDGEY is pelted by HAIL!"]);
        assert_eq!(b.mons[1].hp, 9);
        for _ in 0..3 {
            ends(&mut b);
        }
        assert_eq!(ends(&mut b), vec!["The hail stopped."]);
        assert_eq!(b.weather, 0);
    }

    /// M3: what weather changes. In CalculateBaseDamage rain boosts WATER and halves FIRE, sun the reverse, and any
    /// weather but sun halves SOLAR BEAM (CLOUD NINE or AIR LOCK anywhere stops it all). THUNDER cannot miss in
    /// rain (no draw) and has 50 accuracy in sun; SAND VEIL takes a fifth off accuracy in a sandstorm. Nothing
    /// freezes in sun. MORNING SUN heals a half, two thirds in sun, a quarter in other weather. WEATHER BALL
    /// takes the weather's type at twice the damage. SOLAR BEAM fires at once in sun. RAIN DISH heals a
    /// sixteenth in rain. SWIFT SWIM and CHLOROPHYLL double speed in their weather.
    #[test]
    fn weather_changes_damage_accuracy_healing_and_speed() {
        let (d, all) = data();
        for m in ["MOVE_MORNING_SUN", "MOVE_SYNTHESIS", "MOVE_MOONLIGHT", "MOVE_WEATHER_BALL", "MOVE_SOLAR_BEAM", "MOVE_THUNDER"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let a = mon(&d, "Bulbasaur", 30, &["MOVE_GROWL"], &all);
        let t = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        let dmg = |ty: u8, w: u16, sb: bool| battle::base_damage_in(&a, &t, 80, ty, false, false, w, sb);
        let (water, fire, grass) = (dmg(11, 0, false), dmg(10, 0, false), dmg(12, 0, true));
        // base_damage_in is the formula plus 2; the weather acts on the part before the 2.
        assert_eq!(dmg(11, 1, false), (water - 2) * 15 / 10 + 2);
        assert_eq!(dmg(10, 1, false), (fire - 2) / 2 + 2);
        assert_eq!(dmg(10, 1 << 5, false), (fire - 2) * 15 / 10 + 2);
        assert_eq!(dmg(11, 1 << 5, false), (water - 2) / 2 + 2);
        assert_eq!(dmg(12, 1 << 3, true), (grass - 2) / 2 + 2);
        assert_eq!(dmg(12, 1 << 7, true), (grass - 2) / 2 + 2);
        assert_eq!(dmg(12, 1 << 5, true), grass);
        assert_eq!(dmg(13, 1, false), dmg(13, 0, false), "rain leaves ELECTRIC alone");
        assert_eq!(dmg(11, 1 << 1, false), water, "a downpour without RAIN_TEMPORARY does not boost (FireRed's check)");
        let mut b = Battle::new(&d, 1);
        b.mons[1].ability = 13;
        b.mons[1].hp = 0;
        assert!(weather_has_effect(&b) && !weather_has_effect2(&b), "a fainted CLOUD NINE still stops weather's damage");

        // THUNDER's accuracy.
        let thunder = move_of(&all, "MOVE_THUNDER").unwrap();
        let mut rng = battle::Rng { state: 5, calls: 0 };
        let before = format!("{rng:?}");
        for _ in 0..50 {
            assert!(battle::accuracy_roll_in(&thunder, 1, 3, &a, &t, &mut rng, 1));
        }
        assert_eq!(format!("{rng:?}"), before, "no draw in rain");
        let hits = |w: u16, ab: u8| {
            let mut t = t.clone();
            t.ability = ab;
            let mut rng = battle::Rng { state: 9, calls: 0 };
            (0..2000).filter(|_| battle::accuracy_roll_in(&thunder, 1, 3, &a, &t, &mut rng, w)).count()
        };
        let (plain, sun, veil) = (hits(0, 0), hits(1 << 5, 0), hits(1 << 3, 8));
        assert!((1300..1500).contains(&plain) && (900..1100).contains(&sun) && (1020..1220).contains(&veil), "{plain} {sun} {veil}");

        // Freezing: ICE BEAM's tenth never freezes in sun.
        let frozen = |sun: bool| {
            (1..300).any(|seed| {
                let mut b = Battle::new(&d, seed);
                b.flags = 3;
                b.mons[0] = mon(&d, "Bulbasaur", 50, &["MOVE_ICE_BEAM"], &all);
                b.mons[1] = mon(&d, "Pidgey", 60, &["MOVE_GROWL"], &all);
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
                if sun {
                    b.weather = 1 << 5;
                    b.weather_turns = 5;
                }
                run_move(&mut b, &all, 0, 0).unwrap();
                b.mons[1].status & (1 << 5) != 0
            })
        };
        assert!(frozen(false) && !frozen(true));

        // MORNING SUN.
        let heal = |w: u16, ab: u8| {
            let mut b = Battle::new(&d, 2);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_MORNING_SUN"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].ability = ab;
            b.mons[0].stats[0] = 90;
            b.mons[0].hp = 1;
            b.weather = w;
            b.weather_turns = 5;
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            assert!(b.log.iter().any(|l| l.replace('\n', " ") == "BULBASAUR regained health!"), "{:?}", b.log);
            b.mons[0].hp - 1
        };
        assert_eq!((heal(0, 0), heal(1 << 5, 0), heal(1, 0), heal(1 << 7, 0), heal(1 << 5, 13)), (45, 60, 22, 22, 45));
        let mut b = Battle::new(&d, 2);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_MOONLIGHT"], &all);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.last().map(|l| l.replace('\n', " ")), Some("BULBASAUR's HP is full!".to_string()));

        // WEATHER BALL: a WATER move in rain (super effective on a FIRE foe), NORMAL with no weather.
        let ball = |w: u16| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_WEATHER_BALL"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].types = [10, 10];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.weather = w;
            b.weather_turns = 5;
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            (999 - b.mons[1].hp, b.log.iter().any(|l| l == "It's super effective!"))
        };
        let ((plain, se0), (rain, se1)) = (ball(0), ball(1));
        assert!(!se0 && se1 && rain > plain * 4, "{plain} {rain}");

        // SOLAR BEAM: one turn in sun, two otherwise.
        for (w, at_once) in [(1u16 << 5, true), (0, false)] {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_SOLAR_BEAM"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.weather = w;
            b.weather_turns = 5;
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!(b.mons[1].hp < 999, at_once, "{:?}", b.log);
        }

        // RAIN DISH at the end of the turn.
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_GROWL"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        b.chosen_move = [Some("MOVE_GROWL".into()), Some("MOVE_GROWL".into()), None, None];
        b.mons[0].ability = 44;
        b.mons[0].stats[0] = 64;
        b.mons[0].hp = 10;
        b.weather = 1;
        b.weather_turns = 5;
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[0].hp, 14);
        assert!(b.log.iter().any(|l| l.replace('\n', " ") == "BULBASAUR's RAIN DISH restored its HP a little!"), "{:?}", b.log);

        // Speed.
        let mut m = a.clone();
        m.ability = 33;
        assert_eq!(battle::weather_speed(&m, 1, false), battle::stage(m.stats[3] * 2, m.stages[2]));
        assert_eq!(battle::weather_speed(&m, 1 << 5, false), battle::stage(m.stats[3], m.stages[2]));
        m.ability = 34;
        assert_eq!(battle::weather_speed(&m, 1 << 5, false), battle::stage(m.stats[3] * 2, m.stages[2]));
    }

    /// MA-2 (MM-1, MM-4): an added move that is one of FireRed's effects with numbers is a row of the table under
    /// Modern only, with its name, and runs FireRed's script: DRAIN PUNCH is ABSORB's at 75 power (FIGHTING,
    /// physical under the split), and gives back half the HP the hit took with FireRed's line. FireRed original
    /// has no such row and claims none of them; every Class A row is claimed under Modern.
    #[test]
    fn an_added_class_a_move_is_a_firered_effect_under_modern_only() {
        let (d, fire) = data();
        assert!(!fire.moves.contains_key("MOVE_DRAIN_PUNCH") && !claims(&fire, "MOVE_DRAIN_PUNCH", false));
        let (d, all) = (d.with_modern_numbers().unwrap(), fire.with_modern_numbers().unwrap());
        let rows = battle::modern_class_a()["rows"].as_object().unwrap();
        assert!(rows.len() > 60, "{}", rows.len());
        for id in rows.keys() {
            assert!(claims(&all, id, true), "{id}: not claimed under Modern: {:?}", missing(&all, id, BUILT));
        }
        let m = &all.moves["MOVE_DRAIN_PUNCH"];
        assert_eq!((m.effect.as_str(), m.power, m.kind.as_str()), ("EFFECT_ABSORB", 75, "TYPE_FIGHTING"));
        assert_eq!(battle::category("MOVE_DRAIN_PUNCH"), Some(battle::Category::Physical));
        assert_eq!(all.move_names["MOVE_DRAIN_PUNCH"], "DRAIN PUNCH");
        let mut b = Battle::new(&d, 6);
        (b.flags, b.split) = (3, true);
        b.mons[0] = mon(&d, "Bulbasaur", 40, &["MOVE_DRAIN_PUNCH"], &all);
        b.mons[1] = mon(&d, "Charmander", 30, &["MOVE_GROWL"], &all);
        (b.mons[1].stats[0], b.mons[1].hp, b.mons[0].hp) = (999, 999, 1);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        let dealt = 999 - b.mons[1].hp;
        assert!(dealt > 2, "{:?}", b.log);
        assert_eq!(b.mons[0].hp, 1 + dealt / 2);
        let flat: Vec<String> = b.log.iter().map(|l| l.replace('\n', " ")).collect();
        assert!(flat.iter().any(|l| l == "BULBASAUR used DRAIN PUNCH!"), "{flat:?}");
        assert_eq!(flat.last().map(String::as_str), Some("Foe CHARMANDER had its energy drained!"), "{flat:?}");
    }

    /// MA-3 part 1 (MM-5): five Modern-only row fields read at FireRed's own commands, and INFESTATION's own trap line.
    /// FROST BREATH is always critical with no roll; FEINT lifts PROTECT, says so and hits; FOUL PLAY uses the target's
    /// ATTACK (a stronger target takes more); PSYSHOCK hits a special move against DEFENSE (more DEFENSE, less damage);
    /// SCALD thaws a frozen target; INFESTATION traps with its own line. FireRed's own table carries none of the fields
    /// and is left as it was by them.
    #[test]
    fn class_b_row_fields_are_read_at_firered_s_own_commands() {
        let (d, fire) = data();
        assert!(fire.moves.values().all(|m| !m.will_crit && !m.breaks_protect && m.defensive_stat.is_none()
            && m.offensive_pokemon.is_none() && !m.thaws_target && m.trap_line.is_none()));
        assert!(!fire.string_tables.contains_key("gTrappingMoves") && !fire.strings.contains_key("STRINGID_MODERN_FELL_FOR_FEINT"));
        let (d, all) = (d.with_modern_numbers().unwrap(), fire.with_modern_numbers().unwrap());
        let go = |m: &str, foe_move: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 6);
            (b.flags, b.split) = (3, true);
            b.mons[0] = mon(&d, "Bulbasaur", 40, &[m], &all);
            b.mons[1] = mon(&d, "Charmander", 30, &[foe_move], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let flat: Vec<String> = b.log.iter().map(|l| l.replace('\n', " ")).collect();
            (b, flat)
        };
        // FROST BREATH: critical without the critical roll being asked (the roll is told "no critical hit").
        // Told "no critical hit" for any critical roll: a critical hit shows that none was drawn.
        battle::tell(serde_json::Map::from_iter([
            ("crit".to_string(), serde_json::json!(false)),
            ("hit".to_string(), serde_json::json!(true)),
            ("damage".to_string(), serde_json::json!("high")),
        ]));
        let (b, log) = go("MOVE_FROST_BREATH", "MOVE_GROWL", &|_| {});
        let _ = battle::untell();
        assert!(log.iter().any(|l| l == "A critical hit!"), "{log:?}");
        assert!(b.mons[1].hp < 999);
        // FEINT through PROTECT: the line, the hit, PROTECT gone.
        let (b, log) = go("MOVE_FEINT", "MOVE_GROWL", &|b| b.protected[1] = true);
        assert!(log.iter().any(|l| l == "Foe CHARMANDER fell for the FEINT!"), "{log:?}");
        assert!(b.mons[1].hp < 999 && !b.protected[1], "{log:?}");
        let (b, _) = go("MOVE_FEINT", "MOVE_GROWL", &|b| (b.protected[1], b.protect_uses[1]) = (true, 2));
        assert_eq!(b.protect_uses[1], 0, "the PROTECT run ends with it");
        // FOUL PLAY: the target's ATTACK decides; a stronger target takes more.
        let (weak, _) = go("MOVE_FOUL_PLAY", "MOVE_GROWL", &|b| b.mons[1].stats[1] = 20);
        let (strong, _) = go("MOVE_FOUL_PLAY", "MOVE_GROWL", &|b| b.mons[1].stats[1] = 200);
        assert!(999 - strong.mons[1].hp > 999 - weak.mons[1].hp);
        // PSYSHOCK: special, against DEFENSE: more DEFENSE, less damage; SP. DEF does not matter.
        let (soft, _) = go("MOVE_PSYSHOCK", "MOVE_GROWL", &|b| (b.mons[1].stats[2], b.mons[1].stats[5]) = (20, 300));
        let (hard, _) = go("MOVE_PSYSHOCK", "MOVE_GROWL", &|b| (b.mons[1].stats[2], b.mons[1].stats[5]) = (300, 20));
        assert!(999 - soft.mons[1].hp > 999 - hard.mons[1].hp);
        // SCALD thaws a frozen target.
        let (b, log) = go("MOVE_SCALD", "MOVE_GROWL", &|b| b.mons[1].status = 1 << 5);
        assert_eq!(b.mons[1].status & (1 << 5), 0, "{log:?}");
        // INFESTATION: trapped, with its own line.
        let (b, log) = go("MOVE_INFESTATION", "MOVE_GROWL", &|_| {});
        assert!(log.iter().any(|l| l == "Foe CHARMANDER was infested by BULBASAUR!"), "{log:?}");
        assert_ne!(b.mons[1].status2 & (0b111 << 13), 0);
    }

    /// MA-3 part 2 (MM-4): an added move's extra stat changes after its script, with FireRed's lines. CLOSE COMBAT's
    /// own DEFENSE and SP. DEF drops after its hit; CHARGE BEAM's SP. ATK by its 70 in a hundred (told on, then off);
    /// TEARFUL LOOK lowers ATTACK (its FireRed effect) then SP. ATK (the extra); SHIELD DUST stops ACID SPRAY's drop.
    #[test]
    fn extra_stat_changes_run_after_the_script_with_firered_s_lines() {
        let (d, fire) = data();
        let (d, all) = (d.with_modern_numbers().unwrap(), fire.with_modern_numbers().unwrap());
        let go = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 6);
            (b.flags, b.split) = (3, true);
            b.mons[0] = mon(&d, "Bulbasaur", 40, &[m], &all);
            b.mons[1] = mon(&d, "Charmander", 30, &["MOVE_GROWL"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let flat: Vec<String> = b.log.iter().map(|l| l.replace('\n', " ")).collect();
            (b, flat)
        };
        let (b, log) = go("MOVE_CLOSE_COMBAT", &|_| {});
        assert_eq!((b.mons[0].stages[1], b.mons[0].stages[4]), (5, 5), "{log:?}");
        assert!(log.iter().any(|l| l == "BULBASAUR's DEFENSE fell!"), "{log:?}");
        assert!(log.iter().any(|l| l == "BULBASAUR's SP. DEF fell!"), "{log:?}");
        let charge = |on: bool| {
            battle::tell(serde_json::Map::from_iter([
                ("secondary".to_string(), serde_json::json!(on)),
                ("crit".to_string(), serde_json::json!(false)),
                ("hit".to_string(), serde_json::json!(true)),
                ("damage".to_string(), serde_json::json!("high")),
            ]));
            let (b, _) = go("MOVE_CHARGE_BEAM", &|_| {});
            let _ = battle::untell();
            b.mons[0].stages[3]
        };
        assert_eq!((charge(true), charge(false)), (7, 6));
        let (b, log) = go("MOVE_TEARFUL_LOOK", &|_| {});
        assert_eq!((b.mons[1].stages[0], b.mons[1].stages[3]), (5, 5), "{log:?}");
        let (b, _) = go("MOVE_ACID_SPRAY", &|b| b.mons[1].ability = 19);
        assert_eq!(b.mons[1].stages[4], 6);
        let (b, _) = go("MOVE_ACID_SPRAY", &|_| {});
        assert_eq!(b.mons[1].stages[4], 4);
    }

    /// MA-3 part 2b: DRAINING KISS gives back three quarters of what it took; HEAD SMASH takes half back as recoil;
    /// FIRE FANG's flinch is its own roll after the burn's (told on: the slower target flinches).
    #[test]
    fn shares_and_a_second_secondary_from_the_row() {
        let (d, fire) = data();
        let (d, all) = (d.with_modern_numbers().unwrap(), fire.with_modern_numbers().unwrap());
        let go = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 6);
            (b.flags, b.split, b.modern_fractions) = (3, true, true);
            b.mons[0] = mon(&d, "Bulbasaur", 40, &[m], &all);
            b.mons[1] = mon(&d, "Charmander", 30, &["MOVE_GROWL"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            prep(&mut b);
            b.log.clear();
            let out = run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
            (b, out)
        };
        // Every roll told: a hit, no critical hit, the highest damage, no secondary.
        let told = || {
            battle::tell(serde_json::Map::from_iter([
                ("secondary".to_string(), serde_json::json!(false)),
                ("crit".to_string(), serde_json::json!(false)),
                ("hit".to_string(), serde_json::json!(true)),
                ("damage".to_string(), serde_json::json!("high")),
            ]))
        };
        told();
        let (b, _) = go("MOVE_DRAINING_KISS", &|b| b.mons[0].hp = 1);
        let _ = battle::untell();
        let dealt = 999 - b.mons[1].hp;
        assert_eq!(i64::from(b.mons[0].hp), 1 + round_share(dealt, 3, 4));
        told();
        let (b, _) = go("MOVE_HEAD_SMASH", &|b| (b.mons[0].stats[0], b.mons[0].hp) = (999, 999));
        let _ = battle::untell();
        let dealt = 999 - b.mons[1].hp;
        assert_eq!(i64::from(999 - b.mons[0].hp), round_share(dealt, 1, 2).max(1));
        let flinch = |on: bool| {
            battle::tell(serde_json::Map::from_iter([
                ("secondary".to_string(), serde_json::json!(on)),
                ("crit".to_string(), serde_json::json!(false)),
                ("hit".to_string(), serde_json::json!(true)),
                ("damage".to_string(), serde_json::json!("high")),
            ]));
            let (b, _) = go("MOVE_FIRE_FANG", &|_| {});
            let _ = battle::untell();
            b.mons[1].status2 & (1 << 3) != 0
        };
        assert_eq!((flinch(true), flinch(false)), (true, false));
    }

    /// M3: draining moves. ABSORB's family gives back half the HP the hit took (at least 1, never past the most)
    /// with "had its energy drained!"; against LIQUID OOZE the user loses that much instead ("It sucked up the
    /// LIQUID OOZE!"). DREAM EATER works only on a sleeping foe ("wasn't affected!" otherwise, one PP spent).
    #[test]
    fn draining_moves_give_back_half_the_hp_taken() {
        let (d, all) = data();
        for m in ["MOVE_ABSORB", "MOVE_MEGA_DRAIN", "MOVE_GIGA_DRAIN", "MOVE_LEECH_LIFE", "MOVE_DREAM_EATER"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let flat = |log: &[String]| log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let go = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 6);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 40, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.mons[0].hp = 1;
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            b
        };
        let b = go("MOVE_GIGA_DRAIN", &|_| {});
        let dealt = 999 - b.mons[1].hp;
        assert!(dealt > 2);
        assert_eq!(b.mons[0].hp, 1 + dealt / 2);
        assert_eq!(flat(&b.log).last().map(String::as_str), Some("Foe PIDGEY had its energy drained!"), "{:?}", b.log);
        // One point dealt still gives one back (Cmd_negativedamage's -1).
        let b = go("MOVE_ABSORB", &|b| {
            b.mons[1].hp = 1;
        });
        assert_eq!((b.mons[1].hp, b.mons[0].hp), (0, 2));
        // Never past the most HP.
        let b = go("MOVE_MEGA_DRAIN", &|b| b.mons[0].hp = b.mons[0].stats[0] - 1);
        assert_eq!(b.mons[0].hp, b.mons[0].stats[0]);
        // LIQUID OOZE.
        let b = go("MOVE_LEECH_LIFE", &|b| {
            b.mons[1].ability = 64;
            b.mons[0].hp = 200;
            b.mons[0].stats[0] = 200;
        });
        let dealt = 999 - b.mons[1].hp;
        assert_eq!(b.mons[0].hp, 200 - (dealt / 2).max(1));
        assert_eq!(flat(&b.log).last().map(String::as_str), Some("It sucked up the LIQUID OOZE!"), "{:?}", b.log);
        // DREAM EATER.
        let b = go("MOVE_DREAM_EATER", &|_| {});
        assert_eq!(b.mons[1].hp, 999);
        assert_eq!(flat(&b.log), vec!["BULBASAUR used DREAM EATER!", "Foe PIDGEY wasn't affected!"]);
        assert_eq!(b.mons[0].pp[0], all.moves["MOVE_DREAM_EATER"].pp as u8 - 1);
        let b = go("MOVE_DREAM_EATER", &|b| b.mons[1].status = 3);
        let dealt = 999 - b.mons[1].hp;
        assert!(dealt > 0);
        assert_eq!(b.mons[0].hp, 1 + dealt / 2);
        assert_eq!(flat(&b.log).last().map(String::as_str), Some("Foe PIDGEY's dream was eaten!"), "{:?}", b.log);
    }

    /// M3: PROTECT, DETECT and ENDURE. They go first (priority +3, with the engine on); PROTECT makes the foe's
    /// move miss with "protected itself!"; again in a row it works half the time, then a quarter (a draw each
    /// time), and a move in between starts the count again; the turn's last to act fails. ENDURE leaves 1 HP
    /// with "ENDURED the hit!". FALSE SWIPE leaves 1 HP. LEVITATE's miss has its own line.
    #[test]
    fn protect_detect_and_endure_follow_firered() {
        let (d, all) = data();
        for m in ["MOVE_PROTECT", "MOVE_DETECT", "MOVE_ENDURE"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let _ = DATA.set(Some(all.clone()));
        let flat = |log: &[String]| log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        // PROTECT goes first though slower, and the foe's TACKLE misses.
        let (mut b, d2) = engine_battle(&d, &all, 1, &["MOVE_PROTECT", "MOVE_GROWL"], &["MOVE_TACKLE"]);
        b.mons[0].stats[3] = 1;
        let hp = b.mons[0].hp;
        b.play(&d2, 0).unwrap();
        assert_eq!(
            flat(&b.log),
            vec!["BULBASAUR used PROTECT!", "BULBASAUR protected itself!", "Foe PIDGEY used TACKLE!", "BULBASAUR protected itself!"]
        );
        assert_eq!(b.mons[0].hp, hp);
        assert_eq!(b.protect_uses[0], 1);
        // Again: about half work; a failure says "But it failed!" and starts the count again.
        let (mut worked, mut failed) = (0, 0);
        for seed in 1..200 {
            let (mut b, d2) = engine_battle(&d, &all, seed, &["MOVE_DETECT", "MOVE_GROWL"], &["MOVE_TACKLE"]);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.play(&d2, 0).unwrap();
            b.play(&d2, 0).unwrap();
            if b.protect_uses[0] == 2 {
                worked += 1;
                assert!(b.mons[0].hp == b.mons[0].stats[0], "{:?}", b.log);
            } else {
                failed += 1;
                assert_eq!(b.protect_uses[0], 0);
                assert!(flat(&b.log).contains(&"But it failed!".to_string()), "{:?}", b.log);
            }
            // A GROWL between starts the count again: the next DETECT always works.
            if seed < 20 {
                b.play(&d2, 1).unwrap();
                b.play(&d2, 0).unwrap();
                assert_eq!(b.protect_uses[0], 1, "{:?}", b.log);
            }
        }
        assert!((70..130).contains(&worked) && worked + failed == 199, "{worked} {failed}");
        // The turn's last to act fails (gCurrentTurnActionNumber is the last): run as the turn's second move.
        // (A foe cannot be given PROTECT yet: today's AI has no get_protect_count.)
        let (mut b, _) = engine_battle(&d, &all, 3, &["MOVE_PROTECT"], &["MOVE_TACKLE"]);
        b.log.clear();
        run_move_in_turn(&mut b, &all, 0, 0, false).unwrap();
        assert_eq!(flat(&b.log), vec!["BULBASAUR used PROTECT!", "But it failed!"]);
        assert!(!b.protected[0]);
        // ENDURE: a hit that would faint leaves 1 HP.
        let (mut b, d2) = engine_battle(&d, &all, 2, &["MOVE_ENDURE"], &["MOVE_TACKLE"]);
        b.mons[0].hp = 1;
        b.play(&d2, 0).unwrap();
        assert_eq!(b.mons[0].hp, 1, "{:?}", b.log);
        assert_eq!(flat(&b.log).last().map(String::as_str), Some("BULBASAUR ENDURED the hit!"), "{:?}", b.log);
        // FALSE SWIPE leaves 1 HP; LEVITATE's miss line.
        let mut b = Battle::new(&d, 4);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 50, &["MOVE_FALSE_SWIPE", "MOVE_MUD_SLAP"], &all);
        b.mons[1] = mon(&d, "Pidgey", 5, &["MOVE_GROWL"], &all);
        b.mons[1].hp = 3;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.mons[1].hp, 1, "{:?}", b.log);
        b.mons[1].ability = 26;
        b.log.clear();
        run_move(&mut b, &all, 0, 1).unwrap();
        assert_eq!(flat(&b.log), vec!["BULBASAUR used MUD-SLAP!", "Foe PIDGEY makes GROUND moves miss with LEVITATE!"]);
    }

    /// M3: FLY, DIG, DIVE and BOUNCE. The first turn says only where the user went and puts it out of reach: the foe's
    /// move misses without a draw, unless it is one that reaches it (GUST in the air, SURF underwater), which
    /// hits for double. The second turn comes back and hits, with no PP spent. A cancel (a stop on the second
    /// turn) brings the user back.
    #[test]
    fn fly_dig_dive_and_bounce_go_out_of_reach() {
        let (d, all) = data();
        for m in ["MOVE_FLY", "MOVE_DIG", "MOVE_DIVE", "MOVE_BOUNCE"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let _ = DATA.set(Some(all.clone()));
        let flat = |log: &[String]| log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        for (m, line, bit) in [
            ("MOVE_DIG", "BULBASAUR dug a hole!", 1u32 << 7),
            ("MOVE_FLY", "BULBASAUR flew up high!", 1 << 6),
            ("MOVE_DIVE", "BULBASAUR hid underwater!", 1 << 18),
            ("MOVE_BOUNCE", "BULBASAUR sprang up!", 1 << 6),
        ] {
            let (mut b, d2) = engine_battle(&d, &all, 5, &[m, "MOVE_GROWL"], &["MOVE_TACKLE"]);
            b.mons[1].types = [0, 0]; // NORMAL: DIG reaches it
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            let (hp, pp) = (b.mons[0].hp, b.mons[0].pp[0]);
            b.play(&d2, 0).unwrap();
            assert_eq!(
                flat(&b.log),
                // BattleScriptFirstChargingTurn has no attackstring: the first turn's only line is where it went.
                vec![line.to_string(), "Foe PIDGEY used TACKLE!".into(), "Foe PIDGEY's attack missed!".into()]
            );
            assert_eq!((b.mons[0].hp, b.mons[0].status3 & bit != 0, b.mons[0].pp[0]), (hp, true, pp - 1));
            b.play(&d2, 1).unwrap();
            assert!(flat(&b.log)[0] == format!("BULBASAUR used {}!", m.trim_start_matches("MOVE_")), "{:?}", b.log);
            assert!(b.mons[1].hp < 999, "{m} {:?}", b.log);
            assert_eq!((b.mons[0].status3 & battle::SEMI_INVULNERABLE, b.mons[0].pp[0]), (0, pp - 1));
        }
        // GUST reaches a flying Pokémon at double damage; SURF one underwater.
        for (m, reach) in [("MOVE_FLY", "MOVE_GUST"), ("MOVE_DIVE", "MOVE_SURF")] {
            let dealt = |out_of_reach: bool| {
                let (mut b, d2) = engine_battle(&d, &all, 8, &[m, "MOVE_GROWL"], &[reach]);
                b.mons[0].stats[0] = 999;
                b.mons[0].hp = 999;
                b.play(&d2, if out_of_reach { 0 } else { 1 }).unwrap();
                999 - b.mons[0].hp
            };
            let (away, here) = (dealt(true), dealt(false));
            assert!(here > 0 && away > here * 3 / 2, "{m} {reach}: {away} {here}");
        }
        // A cancel (CancelMultiTurnMoves) brings the user back.
        let mut b = Battle::new(&d, 1);
        b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_DIG"], &all);
        b.mons[0].status3 |= 1 << 7;
        cancel_multi(&mut b, 0);
        assert_eq!(b.mons[0].status3, 0);
    }

    /// M3: damage by level, friendship and HP. SEISMIC TOSS and NIGHT SHADE deal the user's level (NIGHT SHADE
    /// does not affect a NORMAL foe). RETURN's power is friendship x 10 / 25, FRUSTRATION's the reverse; a
    /// Pokémon made for the battle has its kind's base friendship. FLAIL and REVERSAL by sFlailHpScaleToPowerTable;
    /// ERUPTION and WATER SPOUT by the HP left. Also (D-221): VITAL THROW never draws for accuracy, and the
    /// engine's damage is at least 1 in the physical branch only.
    #[test]
    fn damage_by_level_friendship_and_hp() {
        let (d, all) = data();
        for m in ["MOVE_SEISMIC_TOSS", "MOVE_NIGHT_SHADE", "MOVE_RETURN", "MOVE_FRUSTRATION", "MOVE_FLAIL", "MOVE_REVERSAL", "MOVE_ERUPTION", "MOVE_WATER_SPOUT"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let hit = |m: &str, seed: u32, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 37, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            (999 - b.mons[1].hp, b.log.clone())
        };
        assert_eq!(hit("MOVE_SEISMIC_TOSS", 1, &|_| {}).0, 37);
        let (dealt, log) = hit("MOVE_NIGHT_SHADE", 1, &|_| {});
        assert_eq!(dealt, 0);
        assert!(log.iter().any(|l| l.replace('\n', " ") == "It doesn't affect Foe PIDGEY…"), "{log:?}");
        assert_eq!(hit("MOVE_NIGHT_SHADE", 1, &|b| b.mons[1].types = [1, 1]).0, 37);
        // RETURN and FRUSTRATION, same draws for each.
        let ret = |m: &str, f: Option<u8>| hit(m, 9, &|b| b.mons[0].friendship = f).0;
        assert!(ret("MOVE_RETURN", Some(255)) > ret("MOVE_RETURN", Some(127)) && ret("MOVE_RETURN", Some(127)) > ret("MOVE_RETURN", Some(10)));
        assert!(ret("MOVE_FRUSTRATION", Some(0)) > ret("MOVE_FRUSTRATION", Some(200)));
        assert_eq!(ret("MOVE_RETURN", None), ret("MOVE_RETURN", Some(70)), "BULBASAUR's base friendship is 70");
        // FLAIL's table at 48ths.
        assert_eq!(
            // 48ths: 1 (at least 1 with any HP), 1, 4, 9, 16, 17, 32, 33, 48.
            [(1, 100), (3, 100), (10, 100), (20, 100), (35, 100), (36, 100), (68, 100), (69, 100), (100, 100)].map(|(hp, most)| flail_power(hp, most)),
            [200, 200, 150, 100, 80, 40, 40, 20, 20]
        );
        let low = hit("MOVE_REVERSAL", 4, &|b| b.mons[0].hp = 1).0;
        let full = hit("MOVE_REVERSAL", 4, &|_| {}).0;
        assert!(low > full * 5, "{low} {full}");
        // ERUPTION.
        let full = hit("MOVE_ERUPTION", 4, &|_| {}).0;
        let half = hit("MOVE_ERUPTION", 4, &|b| b.mons[0].hp = b.mons[0].stats[0] / 2).0;
        let one = hit("MOVE_ERUPTION", 4, &|b| b.mons[0].hp = 1).0;
        assert!(full > half && half > one && one > 0, "{full} {half} {one}");
        // VITAL THROW: no draw, a hit at -6 accuracy.
        let vital = move_of(&all, "MOVE_VITAL_THROW").unwrap();
        let mut a = mon(&d, "Bulbasaur", 30, &["MOVE_GROWL"], &all);
        a.stages[5] = 0;
        let t = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        let mut rng = battle::Rng { state: 3, calls: 0 };
        let before = format!("{rng:?}");
        assert!((0..30).all(|_| battle::accuracy_roll_in(&vital, 1, 3, &a, &t, &mut rng, 0)));
        assert_eq!(format!("{rng:?}"), before);
        // At least 1 in the physical branch only (the engine's); today's rules keep it for both (BL-3084).
        let mut weak = mon(&d, "Bulbasaur", 2, &["MOVE_GROWL"], &all);
        weak.stats[1] = 1;
        weak.stats[3] = 1;
        let mut wall = mon(&d, "Pidgey", 100, &["MOVE_GROWL"], &all);
        wall.stats[2] = 999;
        wall.stats[5] = 999;
        assert_eq!(battle::base_damage_in(&weak, &wall, 10, 0, false, true, 0, false), 3);
        assert_eq!(battle::base_damage_in(&weak, &wall, 10, 10, false, false, 0, false), 2);
        assert_eq!(battle::base_damage_as(&weak, &wall, 10, 10, false, false), 3);
    }

    /// M3 (Fable's review of part 18): a turn stopped before its move leaves gLastResultingMoves MOVE_UNAVAILABLE
    /// (HITMARKER_OBEYS is set only past the canceller), so PROTECT's count starts again: PROTECT worked, an
    /// asleep turn, then PROTECT works at the full rate. And an endured super effective hit says both lines,
    /// "ENDURED the hit!" first (BattleScript_EnduredMsg returns into resultmessage).
    #[test]
    fn a_stopped_turn_is_no_last_move_and_endure_says_both_lines() {
        let (d, all) = data();
        for seed in 1..40 {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 20, &["MOVE_PROTECT"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.last_resulting_move[0] = Some("MOVE_PROTECT".into());
            b.protect_uses[0] = 1;
            b.mons[0].status = 3; // asleep for a while yet
            b.log.clear();
            run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
            assert!(b.log.iter().any(|l| l.contains("fast asleep")), "{:?}", b.log);
            assert_eq!(b.last_resulting_move[0], None, "MOVE_UNAVAILABLE");
            b.mons[0].status = 0;
            run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
            assert!(b.protected[0], "seed {seed}: the count started again, so it works: {:?}", b.log);
            assert_eq!(b.last_resulting_move[0].as_deref(), Some("MOVE_PROTECT"));
        }
        let _ = DATA.set(Some(all.clone()));
        let flat = |log: &[String]| log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let (mut b, d2) = engine_battle(&d, &all, 2, &["MOVE_ENDURE"], &["MOVE_GUST"]);
        b.mons[0].hp = 1;
        b.play(&d2, 0).unwrap();
        let log = flat(&b.log);
        assert_eq!(b.mons[0].hp, 1, "{log:?}");
        assert_eq!(log[log.len() - 2..].to_vec(), vec!["BULBASAUR ENDURED the hit!", "It's super effective!"], "{log:?}");
    }

    /// M3: the one-hit KO moves. A draw Random() % 100 + 1 below accuracy + the level difference KOs with "It's a
    /// one-hit KO!" (a draw every time); otherwise "attack missed!", or "is unaffected!" against a higher level.
    /// STURDY stops it with its line. Their accuracycheck is NO_ACC_CALC_CHECK_LOCK_ON: no roll, "But it failed!"
    /// against a target out of reach, "protected itself!" against PROTECT.
    #[test]
    fn one_hit_ko_moves_follow_firered() {
        let (d, all) = data();
        for m in ["MOVE_FISSURE", "MOVE_GUILLOTINE", "MOVE_HORN_DRILL", "MOVE_SHEER_COLD"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let flat = |log: &[String]| log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let go = |seed: u32, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_GUILLOTINE"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            prep(&mut b);
            b.log.clear();
            let calls = b.rng.calls;
            run_move(&mut b, &all, 0, 0).unwrap();
            (b.mons[1].hp, flat(&b.log), b.rng.calls - calls)
        };
        let (mut ko, mut missed) = (0, 0);
        for seed in 1..300 {
            let (hp, log, _) = go(seed, &|_| {});
            if hp == 0 {
                ko += 1;
                assert!(log.contains(&"It's a one-hit KO!".to_string()), "{log:?}");
            } else {
                missed += 1;
                assert_eq!(log.last().map(String::as_str), Some("BULBASAUR's attack missed!"), "{log:?}");
            }
        }
        // 30 + 0: a draw of 1 to 29 out of 100.
        assert!((55..120).contains(&ko) && ko + missed == 299, "{ko} {missed}");
        // A higher-level target is never KO'd (the chance is 29 here, but the level test fails), on any draw.
        for seed in 1..100 {
            let (hp, log, draws) = go(seed, &|b| b.mons[1].level = 31);
            assert_eq!((hp, log.last().map(String::as_str)), (999, Some("Foe PIDGEY is unaffected!")), "seed {seed}");
            assert!(draws >= 1, "the draw is made even when the level is too low");
        }
        let (hp, log, _) = go(1, &|b| b.mons[1].ability = 5);
        assert_eq!((hp, log.last().map(String::as_str)), (999, Some("Foe PIDGEY was protected by STURDY!")));
        let (hp, log, _) = go(1, &|b| b.mons[1].status3 |= 1 << 7);
        assert_eq!((hp, log.last().map(String::as_str)), (999, Some("But it failed!")));
        let (hp, log, _) = go(1, &|b| b.protected[1] = true);
        assert_eq!((hp, log.last().map(String::as_str)), (999, Some("Foe PIDGEY protected itself!")));
    }

    /// M3: EARTHQUAKE and MAGNITUDE (BattleScript_HitsAllWithUndergroundBonusLoop, one target in a single
    /// battle): they reach a Pokémon underground at double damage. MAGNITUDE draws its strength first, says
    /// "MAGNITUDE n!" and hits at that power (4 to 10 in 5, 10, 20, 30, 20, 10, 5 out of 100).
    #[test]
    fn earthquake_and_magnitude_hit_dig_for_double() {
        let (d, all) = data();
        for m in ["MOVE_EARTHQUAKE", "MOVE_MAGNITUDE"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let go = |m: &str, seed: u32, dug: bool| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            if dug {
                b.mons[1].status3 |= 1 << 7;
            }
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            (999 - b.mons[1].hp, b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>())
        };
        let (plain, _) = go("MOVE_EARTHQUAKE", 3, false);
        let (dug, _) = go("MOVE_EARTHQUAKE", 3, true);
        assert!(plain > 0 && dug > plain * 3 / 2, "{plain} {dug}");
        let mut seen = [0; 11];
        for seed in 1..400 {
            let (dealt, log) = go("MOVE_MAGNITUDE", seed, false);
            let n: usize = log.iter().find_map(|l| l.strip_prefix("MAGNITUDE ").and_then(|x| x.strip_suffix('!'))).expect("the line").parse().unwrap();
            assert!((4..=10).contains(&n), "{log:?}");
            assert_eq!(log[0], "BULBASAUR used MAGNITUDE!");
            if dealt > 0 {
                seen[n] += 1;
            }
        }
        assert!(seen[4] > 5 && seen[7] > 90 && seen[10] > 5 && seen[7] > seen[6] && seen[6] > seen[5], "{seen:?}");
        let (_, log) = go("MOVE_MAGNITUDE", 5, true);
        assert!(!log.iter().any(|l| l.ends_with("attack missed!")), "MAGNITUDE reaches DIG: {log:?}");
    }

    /// M3: SWAGGER and FLATTER raise the target's ATTACK by two (SP. ATK by one) and confuse it. A confused
    /// target at +6 makes the move fail; at +6 alone it is only confused; OWN TEMPO stops the confusion with its
    /// line.
    #[test]
    fn swagger_and_flatter_raise_then_confuse() {
        let (d, all) = data();
        for m in ["MOVE_SWAGGER", "MOVE_FLATTER"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let go = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log = b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
            (b.mons[1].stages, b.mons[1].status2 & 7, log)
        };
        let (stages, confused, log) = go("MOVE_SWAGGER", &|_| {});
        assert_eq!((stages[0], confused != 0), (8, true), "{log:?}");
        assert!(log[1].contains("ATTACK") && log[1].contains("rose"), "{log:?}");
        assert_eq!(log.last().map(String::as_str), Some("Foe PIDGEY became confused!"), "{log:?}");
        let (stages, confused, log) = go("MOVE_FLATTER", &|_| {});
        assert_eq!((stages[3], confused != 0), (7, true), "{log:?}");
        // Confused and at +6: it fails, nothing changes.
        let (stages, _, log) = go("MOVE_SWAGGER", &|b| {
            b.mons[1].stages[0] = 12;
            b.mons[1].status2 |= 2;
        });
        assert_eq!((stages[0], log.last().map(String::as_str)), (12, Some("But it failed!")), "{log:?}");
        // At +6 but not confused: only the confusion.
        let (_, confused, log) = go("MOVE_SWAGGER", &|b| b.mons[1].stages[0] = 12);
        assert!(confused != 0, "{log:?}");
        assert_eq!(log.len(), 2, "{log:?}");
        // OWN TEMPO.
        let (stages, confused, log) = go("MOVE_SWAGGER", &|b| b.mons[1].ability = 20);
        assert_eq!((stages[0], confused), (8, 0));
        assert_eq!(log.last().map(String::as_str), Some("Foe PIDGEY's OWN TEMPO prevents confusion!"), "{log:?}");
    }

    /// M3: a bundle of single-turn effects. SUPER FANG takes half the target's HP (at least 1; not a GHOST).
    /// REFRESH clears a poison, burn or paralysis with its line, and fails with none. PSYCH UP copies the
    /// target's stages. OVERHEAT always lowers the user's SP. ATK by two after its hit. ANCIENT POWER raises
    /// all five of the user's stats one in ten times.
    /// Engine tail: ROLE PLAY copies the target's ability with FireRed's line, and fails against none or WONDER GUARD;
    /// SKILL SWAP trades the two, and fails when neither has one or either has WONDER GUARD.
    #[test]
    fn role_play_and_skill_swap() {
        let (d, all) = data();
        for m in ["MOVE_ROLE_PLAY", "MOVE_SKILL_SWAP"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let go = |m: &str, mine: u8, theirs: u8| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            (b.mons[0].ability, b.mons[1].ability) = (mine, theirs);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log = b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
            (b.mons[0].ability, b.mons[1].ability, log)
        };
        // ROLE PLAY: KEEN EYE (51) copied.
        let (mine, theirs, log) = go("MOVE_ROLE_PLAY", 65, 51);
        assert_eq!((mine, theirs), (51, 51), "{log:?}");
        assert_eq!(log.last().map(String::as_str), Some("BULBASAUR copied Foe PIDGEY's KEEN EYE!"));
        for theirs in [0, 25] {
            let (mine, _, log) = go("MOVE_ROLE_PLAY", 65, theirs);
            assert_eq!((mine, log.last().map(String::as_str)), (65, Some("But it failed!")));
        }
        // SKILL SWAP: OVERGROW (65) and KEEN EYE (51) traded.
        let (mine, theirs, log) = go("MOVE_SKILL_SWAP", 65, 51);
        assert_eq!((mine, theirs), (51, 65), "{log:?}");
        for (a, t) in [(0, 0), (25, 51), (65, 25)] {
            let (mine, theirs, log) = go("MOVE_SKILL_SWAP", a, t);
            assert_eq!((mine, theirs, log.last().map(String::as_str)), (a, t, Some("But it failed!")));
        }
    }

    /// MB-8: under Modern's details each STOCKPILE also raises DEFENSE and SP. DEF one stage (never past +6) and SPIT UP
    /// takes back exactly what it gave; under FireRed's it changes no stage.
    #[test]
    fn modern_stockpile_raises_defense_and_spit_up_takes_it_back() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.modern_details = true;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_STOCKPILE", "MOVE_SPIT_UP"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
        for n in 1..=2u8 {
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!((b.mons[0].stages[1], b.mons[0].stages[4]), (6 + n, 6 + n), "after STOCKPILE {n}");
        }
        b.mons[0].stages[1] = 12;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].stages[1], b.mons[0].stages[4], b.stockpile_gain[0]), (12, 9, [2, 3]), "never past +6, and only what it gave is kept");
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false))]));
        run_move(&mut b, &all, 0, 1).unwrap();
        let _ = battle::untell();
        assert_eq!((b.mons[0].stages[1], b.mons[0].stages[4], b.stockpile[0], b.stockpile_gain[0]), (10, 6, 0, [0, 0]), "SPIT UP takes back the stages STOCKPILE gave");
        // FireRed's details: STOCKPILE changes no stage.
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_STOCKPILE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].stages[1], b.mons[0].stages[4]), (6, 6));
    }

    /// Engine tail: STOCKPILE counts to 3 with FireRed's lines and refuses a fourth; SPIT UP does CalculateBaseDamage
    /// times the count (no random factor: two stockpiles do exactly twice one's damage), spends the count, and with
    /// none fails with its line; a switch loses the count.
    #[test]
    fn stockpile_and_spit_up() {
        let (d, all) = data();
        for m in ["MOVE_STOCKPILE", "MOVE_SPIT_UP"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let fresh = || {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_STOCKPILE", "MOVE_SPIT_UP"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b
        };
        let mut b = fresh();
        for n in 1..=3 {
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!(lines(&b).last().cloned(), Some(format!("BULBASAUR STOCKPILED {n}!")));
        }
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(lines(&b).last().map(String::as_str), Some("BULBASAUR can't STOCKPILE any more!"));
        assert_eq!(b.stockpile[0], 3);
        // SPIT UP with one, then with two: exactly twice the damage, the count spent each time.
        let spit = |count: u8| {
            let mut b = fresh();
            b.stockpile[0] = count;
            run_move(&mut b, &all, 0, 1).unwrap();
            assert_eq!(b.stockpile[0], 0);
            999 - b.mons[1].hp
        };
        let (one, two) = (spit(1), spit(2));
        assert!(one > 0 && two == 2 * one, "{one} {two}");
        // With none: its line, no damage.
        let mut b = fresh();
        run_move(&mut b, &all, 0, 1).unwrap();
        assert_eq!((b.mons[1].hp, lines(&b).last().map(String::as_str)), (999, Some("But it failed to SPIT UP a thing!")));
    }

    /// Engine tail: CAMOUFLAGE (Cmd_settypetoterrain 9389-9402) makes the user the type of the battle's rule ground
    /// (GROUND on sand, WATER on water, ROCK in a cave, NORMAL on plain ground) with FireRed's line; a user that has
    /// the type already (BULBASAUR in grass) fails.
    #[test]
    fn camouflage_takes_the_type_of_the_ground() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_CAMOUFLAGE"), "{:?}", missing(&all, "MOVE_CAMOUFLAGE", BUILT));
        let camo = |ground: u8| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_CAMOUFLAGE"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.ground = ground;
            run_move(&mut b, &all, 0, 0).unwrap();
            (b.mons[0].types, b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>())
        };
        use crate::ground::*;
        for (g, t, name) in [(SAND, 4, "GROUND"), (WATER, 11, "WATER"), (POND, 11, "WATER"), (CAVE, 5, "ROCK"), (PLAIN, 0, "NORMAL"), (BUILDING, 0, "NORMAL")] {
            let (types, log) = camo(g);
            assert_eq!(types, [t, t], "{log:?}");
            assert!(log.iter().any(|l| *l == format!("BULBASAUR transformed into the {name} type!")), "{log:?}");
        }
        let (types, log) = camo(GRASS);
        assert_eq!(types, [12, 3]);
        assert!(log.iter().any(|l| l == "But it failed!"), "{log:?}");
    }

    /// Engine tail: SECRET POWER (Cmd_getsecretpowereffect 9226-9259): over many seeds, on SAND its 30% effect lowers
    /// the foe's accuracy and never paralyses; on PLAIN ground it paralyses and never touches accuracy; in a CAVE it
    /// makes the foe flinch (status2 bit 3) and nothing else.
    #[test]
    fn secret_power_effect_follows_the_ground() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_SECRET_POWER"), "{:?}", missing(&all, "MOVE_SECRET_POWER", BUILT));
        let hit = |ground: u8, seed: u32| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_SECRET_POWER"], &all);
            // RATTATA: no ability that keeps its accuracy (PIDGEY's KEEN EYE would); the move runs first in the turn,
            // so a flinch can take (SetMoveEffect flinches only a battler that moves later).
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_GROWL"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b.ground = ground;
            run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
            // stages: ATK, DEF, SPD, SP_ATK, SP_DEF, ACC, EVS (6 is neutral).
            (b.mons[1].stages[5], b.mons[1].status & (1 << 6) != 0, b.mons[1].status2 & (1 << 3) != 0)
        };
        use crate::ground::*;
        let (mut acc, mut par, mut flinch) = ([0u32; 3], [0u32; 3], [0u32; 3]);
        for seed in 1..200 {
            for (i, g) in [SAND, PLAIN, CAVE].into_iter().enumerate() {
                let (accuracy, paralysed, flinched) = hit(g, seed);
                acc[i] += u32::from(accuracy < 6);
                par[i] += u32::from(paralysed);
                flinch[i] += u32::from(flinched);
            }
        }
        assert!(acc[0] > 0 && par[0] == 0 && flinch[0] == 0, "SAND {acc:?} {par:?} {flinch:?}");
        assert!(par[1] > 0 && acc[1] == 0 && flinch[1] == 0, "PLAIN {acc:?} {par:?} {flinch:?}");
        assert!(flinch[2] > 0 && acc[2] == 0 && par[2] == 0, "CAVE {acc:?} {par:?} {flinch:?}");
    }

    /// Engine tail: NATURE POWER (Cmd_callterrainattack 8718-8725) turns into the ground's move with FireRed's lines
    /// ("used NATURE POWER!", "NATURE POWER turned into SWIFT!", "used SWIFT!"), the called move does its work (SWIFT
    /// hits), one PP comes off NATURE POWER's slot, and gLastMoves stays NATURE POWER (gChosenMove, F1 case b) while
    /// gLastResultingMoves is the called move. Every called move's script is built.
    #[test]
    fn nature_power_calls_the_grounds_move() {
        let (d, all) = data();
        for m in ["MOVE_NATURE_POWER", "MOVE_STUN_SPORE", "MOVE_EARTHQUAKE", "MOVE_SURF", "MOVE_BUBBLE_BEAM", "MOVE_ROCK_SLIDE", "MOVE_SHADOW_BALL", "MOVE_SWIFT"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let nature = |ground: u8| {
            let mut b = Battle::new(&d, 3);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_NATURE_POWER"], &all);
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_GROWL"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b.ground = ground;
            run_move(&mut b, &all, 0, 0).unwrap();
            b
        };
        use crate::ground::*;
        let b = nature(PLAIN);
        let log = lines(&b);
        for want in ["RATTATA used NATURE POWER!", "NATURE POWER turned into SWIFT!", "RATTATA used SWIFT!"] {
            assert!(log.iter().any(|l| l == want), "{want}: {log:?}");
        }
        assert!(b.mons[1].hp < 999, "{log:?}");
        assert_eq!(b.mons[0].pp[0], all.moves["MOVE_NATURE_POWER"].pp as u8 - 1);
        assert_eq!(b.mons[0].last_move.as_deref(), Some("MOVE_NATURE_POWER"));
        assert_eq!(b.last_resulting_move[0].as_deref(), Some("MOVE_SWIFT"));
        for (g, called) in [(GRASS, "STUN SPORE"), (SAND, "EARTHQUAKE"), (WATER, "SURF"), (POND, "BUBBLEBEAM"), (CAVE, "SHADOW BALL"), (BUILDING, "SWIFT")] {
            let log = lines(&nature(g));
            assert!(log.iter().any(|l| *l == format!("NATURE POWER turned into {called}!")), "{called}: {log:?}");
        }
    }

    /// Engine tail: ROAR (Cmd_forcerandomswitch 6905-7000, TryDoForceSwitchOut 6882-6901). In a trainer battle: with
    /// fewer than two able to battle it fails; with a bench the slot draw (told) picks the one that comes in, it says
    /// "was dragged out!", the one that left is kept in the party order and the switch is marked; a draw that lands on
    /// the one in battle or a fainted slot is drawn again. A user of a lower level can fail on the level roll. In a
    /// wild battle it ends the battle. SUCTION CUPS and roots refuse with FireRed's lines.
    #[test]
    fn a_dragged_out_pokemon_goes_back_as_it_came_in() {
        // #88 read, fix 2: the trainer's party order may hold a copy of the one in battle taken on an earlier turn (the
        // field's keep_parties); what goes back when it is dragged out is what came in (Battle::came_in), with this
        // battle's HP, so a SKILL SWAP ability or CONVERSION 2 type changed since is not kept.
        let (d, all) = data();
        let mut b = Battle::new(&d, 4);
        b.flags = 3;
        b.is_wild = false;
        b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_ROAR"], &all);
        let came = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        b.mons[1] = came.clone();
        b.came_in[1] = Some(came.clone());
        (b.mons[1].ability, b.mons[1].types, b.mons[1].hp) = (came.ability.wrapping_add(1), [10, 10], 5);
        b.party_order = [vec![b.mons[0].clone()], vec![b.mons[1].clone(), mon(&d, "Bulbasaur", 30, &["MOVE_GROWL"], &all)]];
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("forcerandomswitch:0-5".to_string(), serde_json::json!(1))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        let back = &b.party_order[1][0];
        assert_eq!((back.ability, back.types, back.hp), (came.ability, came.types, 5), "{:?}", b.log);
        assert_eq!(b.came_in[1].as_ref().map(|m| m.species.as_str()), Some("Bulbasaur"), "the one dragged in is now the one as it came");
    }

    #[test]
    fn roar_drags_out_the_drawn_party_slot() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_ROAR"), "{:?}", missing(&all, "MOVE_ROAR", BUILT));
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let tell = |rolls: &[(&str, serde_json::Value)]| battle::tell(serde_json::Map::from_iter(rolls.iter().map(|(k, v)| (k.to_string(), v.clone()))));
        let fresh = |wild: bool, user_level: u16, bench: usize| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.is_wild = wild;
            b.mons[0] = mon(&d, "Rattata", user_level, &["MOVE_ROAR"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            let foe = |kind: &str| mon(&d, kind, 30, &["MOVE_GROWL"], &all);
            let mut order = vec![b.mons[1].clone()];
            order.extend(["Bulbasaur", "Charmander"].into_iter().take(bench).map(foe));
            b.party_order = [vec![b.mons[0].clone()], order];
            b
        };
        // One each: fewer than two able, it fails.
        let mut b = fresh(false, 30, 0);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l == "But it failed!"), "{:?}", b.log);
        assert_eq!(b.forced_switch[1], None);
        // A bench of two, the slot draw told 2 -> CHARMANDER is dragged out.
        let mut b = fresh(false, 30, 2);
        tell(&[("hit", serde_json::json!(true)), ("forcerandomswitch:0-5", serde_json::json!(2))]);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!((b.mons[1].species.as_str(), b.party_active[1], b.forced_switch[1]), ("Charmander", 2, Some(2)), "{:?}", b.log);
        assert_eq!(b.party_order[1][0].species, "Pidgey", "the one that left is kept in its place");
        assert!(lines(&b).iter().any(|l| l == "Foe CHARMANDER was dragged out!"), "{:?}", lines(&b));
        // A fainted slot is never drawn: with BULBASAUR down, the draw of 1 is drawn again (here: told 1 forever would
        // loop, so the untold generator draws until CHARMANDER).
        let mut b = fresh(false, 30, 2);
        b.party_order[1][1].hp = 0;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.forced_switch[1], Some(2), "{:?}", b.log);
        // The level roll: a user of a lower level, the roll told 0 -> ((0 * 60) >> 8) + 1 = 1 is not above 30 / 4: fails.
        let mut b = fresh(false, 10, 2);
        b.mons[1].level = 50;
        tell(&[("hit", serde_json::json!(true)), ("TryDoForceSwitchOut:0-255", serde_json::json!(0))]);
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(lines(&b).iter().any(|l| l == "But it failed!") && b.forced_switch[1].is_none(), "{:?}", b.log);
        // Wild: the battle ends (B_OUTCOME_PLAYER_TELEPORTED).
        let mut b = fresh(true, 30, 0);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.fled && b.winner == Some(2), "{:?}", b.log);
        // SUCTION CUPS (21) and roots refuse with their lines.
        let mut b = fresh(false, 30, 2);
        b.mons[1].ability = 21;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l.ends_with("anchors itself with SUCTION CUPS!")), "{:?}", lines(&b));
        let mut b = fresh(false, 30, 2);
        b.mons[1].status3 |= STATUS3_ROOTED;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l.ends_with("anchored itself with its roots!")), "{:?}", lines(&b));
        assert_eq!(b.forced_switch[1], None);
    }

    /// Engine tail: BEAT UP (Cmd_trydobeatup 8571-8616): one hit per party member in party order with HP and no status
    /// ("X's attack!"), each base ATTACK x 10 x (level x 2 / 5 + 2) / the target's base DEFENSE / 50 + 2; a burned one
    /// sits out. RATTATA (56) and BULBASAUR (49) at level 30 into PIDGEY (40): 5 and 5 with the roll told high. Alone
    /// (no party order) it hits once; with nobody able it fails.
    #[test]
    fn beat_up_hits_once_per_able_party_member() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_BEAT_UP"), "{:?}", missing(&all, "MOVE_BEAT_UP", BUILT));
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let fresh = || {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_BEAT_UP"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b
        };
        let rolls = || battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false)), ("damage".to_string(), serde_json::json!("high"))]));
        let mut b = fresh();
        let mut burned = mon(&d, "Charmander", 30, &["MOVE_GROWL"], &all);
        burned.status = 1 << 4;
        b.party_order[0] = vec![b.mons[0].clone(), mon(&d, "Bulbasaur", 30, &["MOVE_GROWL"], &all), burned];
        rolls();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        let log = lines(&b);
        assert!(log.iter().any(|l| l == "RATTATA's attack!") && log.iter().any(|l| l == "BULBASAUR's attack!"), "{log:?}");
        assert!(!log.iter().any(|l| l == "CHARMANDER's attack!"), "{log:?}");
        assert_eq!(999 - b.mons[1].hp, 10, "{log:?}");
        // No party order: the one in battle alone.
        let mut b = fresh();
        rolls();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(999 - b.mons[1].hp, 5, "{:?}", lines(&b));
        // Nobody able (the user burned, alone): it fails.
        let mut b = fresh();
        b.mons[0].status = 1 << 4;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l == "But it failed!"), "{:?}", lines(&b));
    }

    /// Engine tail: FUTURE SIGHT and DOOM DESIRE (Cmd_trysetfutureattack; HandleWishPerishSongOnTurnEnd 1070-1097):
    /// the use says its line and keeps the damage worked out now; a second use while one is coming fails; nothing
    /// happens at the first two ends of the turn, and at the third the target "took the FUTURE SIGHT attack!" for
    /// that damage (the random factor told high). DOOM DESIRE says its own line.
    #[test]
    fn future_sight_hits_at_the_third_turn_end() {
        let (d, all) = data();
        for m in ["MOVE_FUTURE_SIGHT", "MOVE_DOOM_DESIRE"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        // The hit at the turn's end runs its own script: all of it built, its miss included.
        assert_eq!(missing_from(&all, "BattleScript_MonTookFutureAttack", BUILT), Vec::<String>::new());
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let fresh = |m: &str| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Abra", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b
        };
        let mut b = fresh("MOVE_FUTURE_SIGHT");
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l == "ABRA foresaw an attack!"), "{:?}", lines(&b));
        let stored = b.future_damage[1];
        assert!(stored > 0 && b.future_counter[1] == 3);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l == "But it failed!"), "{:?}", lines(&b));
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("damage".to_string(), serde_json::json!("high")), ("turnnumber".to_string(), serde_json::json!(0))]));
        for turn in 1..=3 {
            b.log.clear();
            end_of_turn(&mut b, &all).unwrap();
            let hit = lines(&b).iter().any(|l| l == "Foe PIDGEY took the FUTURE SIGHT attack!");
            assert_eq!(hit, turn == 3, "turn {turn}: {:?}", lines(&b));
        }
        let _ = battle::untell();
        assert_eq!(i64::from(999 - b.mons[1].hp), stored);
        assert_eq!(b.future_counter[1], 0);
        let mut b = fresh("MOVE_DOOM_DESIRE");
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l == "ABRA chose DOOM DESIRE as its destiny!"), "{:?}", lines(&b));
        // DOOM DESIRE's hit takes the script's other branch (cMULTISTRING_CHOOSER B_MSG_DOOM_DESIRE).
        let stored = b.future_damage[1];
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("damage".to_string(), serde_json::json!("high")), ("turnnumber".to_string(), serde_json::json!(0))]));
        for turn in 1..=3 {
            b.log.clear();
            end_of_turn(&mut b, &all).unwrap();
            let hit = lines(&b).iter().any(|l| l == "Foe PIDGEY took the DOOM DESIRE attack!");
            assert_eq!(hit, turn == 3, "turn {turn}: {:?}", lines(&b));
        }
        let _ = battle::untell();
        assert_eq!(i64::from(999 - b.mons[1].hp), stored);
    }

    /// Engine tail: THIEF and COVET (MOVE_EFFECT_STEAL_ITEM) and KNOCK OFF (MOVE_EFFECT_KNOCK_OFF). The player's THIEF
    /// takes the foe's item with FireRed's line and the user holds it; the foe's never takes; a user holding something
    /// takes nothing; STICKY HOLD keeps it with its line. KNOCK OFF takes the item for the battle with its line and marks
    /// the Pokemon, and the write-back (Mon::sync_to_pokemon) then leaves the party Pokemon's own item, while a stolen
    /// one is the party Pokemon's.
    #[test]
    fn thief_takes_the_item_and_knock_off_only_for_the_battle() {
        let (d, all) = data();
        for m in ["MOVE_THIEF", "MOVE_COVET", "MOVE_KNOCK_OFF"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let fresh = |m: &str| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.is_wild = false;
            b.mons[0] = mon(&d, "Rattata", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &[m], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            let foe = &mut b.mons[1];
            (foe.held_item, foe.held_item_name, foe.held_item_id) = (Some("ITEM_ORAN_BERRY".into()), "ORAN BERRY".into(), 139);
            b
        };
        let rolls = || battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false)), ("damage".to_string(), serde_json::json!("high"))]));
        // The player's THIEF takes it.
        let mut b = fresh("MOVE_THIEF");
        rolls();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(lines(&b).iter().any(|l| l == "RATTATA stole Foe PIDGEY's ORAN BERRY!"), "{:?}", lines(&b));
        assert_eq!((b.mons[0].held_item.as_deref(), b.mons[0].held_item_id, b.mons[1].held_item.as_deref()), (Some("ITEM_ORAN_BERRY"), 139, None));
        // The foe's THIEF never takes (the foe holding nothing, the player holding a BLACK BELT).
        let mut b = fresh("MOVE_THIEF");
        b.mons[1].held_item = None;
        (b.mons[0].held_item, b.mons[0].held_item_name) = (Some("ITEM_BLACK_BELT".into()), "BLACK BELT".into());
        rolls();
        run_move(&mut b, &all, 1, 0).unwrap();
        let _ = battle::untell();
        assert_eq!((b.mons[0].held_item.as_deref(), b.mons[1].held_item.as_deref()), (Some("ITEM_BLACK_BELT"), None));
        // A user holding something takes nothing.
        let mut b = fresh("MOVE_COVET");
        b.mons[0].held_item = Some("ITEM_BLACK_BELT".into());
        rolls();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(b.mons[1].held_item.as_deref(), Some("ITEM_ORAN_BERRY"));
        // STICKY HOLD (60) keeps it, with its line.
        let mut b = fresh("MOVE_THIEF");
        b.mons[1].ability = 60;
        rolls();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(lines(&b).iter().any(|l| l.ends_with("made THIEF ineffective!")), "{:?}", lines(&b));
        assert_eq!(b.mons[1].held_item.as_deref(), Some("ITEM_ORAN_BERRY"));
        // KNOCK OFF: gone for the battle, with its line.
        let mut b = fresh("MOVE_KNOCK_OFF");
        rolls();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(lines(&b).iter().any(|l| l == "RATTATA knocked off Foe PIDGEY's ORAN BERRY!"), "{:?}", lines(&b));
        assert!(b.mons[1].held_item.is_none() && b.mons[1].knocked_off);
        // The write-back: knocked off -> the party keeps its own; stolen -> the party Pokemon's; used up -> none.
        let core = crate::core::Data::source();
        let mut rng = crate::core::Rng { state: 1, calls: 0 };
        let mut party = crate::core::Pokemon::create(&core, &mut rng, 19, 30, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
        party.held_item = 207;
        let mut knocked = b.mons[1].clone();
        knocked.held_item_id = 207;
        knocked.sync_to_pokemon(&mut party);
        assert_eq!(party.held_item, 207, "knocked off: the party keeps it");
        let mut stole = knocked.clone();
        (stole.knocked_off, stole.held_item, stole.held_item_id) = (false, Some("ITEM_ORAN_BERRY".into()), 139);
        stole.sync_to_pokemon(&mut party);
        assert_eq!(party.held_item, 139, "stolen: the party Pokemon's now");
        stole.held_item = None;
        stole.sync_to_pokemon(&mut party);
        assert_eq!(party.held_item, 0, "used up: gone");
    }

    /// Engine tail: ASSIST (Cmd_assistattackselect, jumptocalledmove TRUE): a move of the rest of the party, PROTECT and
    /// the other forbidden ones left out, drawn ((Random() & 0xFF) x count >> 8; told 0: the first), used with its own
    /// "used" line, while gLastMoves stays ASSIST; a party with only forbidden moves fails it (one PP spent).
    #[test]
    fn assist_uses_a_move_of_the_rest_of_the_party() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_ASSIST"), "{:?}", missing(&all, "MOVE_ASSIST", BUILT));
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let fresh = |others: &[&str]| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_ASSIST"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b.party_order[0] = vec![b.mons[0].clone(), mon(&d, "Bulbasaur", 30, others, &all)];
            b
        };
        let mut b = fresh(&["MOVE_PROTECT", "MOVE_TACKLE"]);
        battle::tell(serde_json::Map::from_iter([("assistattackselect:0-255".to_string(), serde_json::json!(0)), ("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false)), ("damage".to_string(), serde_json::json!("high"))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        let log = lines(&b);
        assert!(log.iter().any(|l| l == "RATTATA used ASSIST!") && log.iter().any(|l| l == "RATTATA used TACKLE!"), "{log:?}");
        assert!(b.mons[1].hp < 999, "{log:?}");
        assert_eq!(b.mons[0].last_move.as_deref(), Some("MOVE_ASSIST"));
        let mut b = fresh(&["MOVE_PROTECT", "MOVE_METRONOME"]);
        let pp = b.mons[0].pp[0];
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l == "But it failed!"), "{:?}", lines(&b));
        assert_eq!(b.mons[0].pp[0], pp - 1);
    }

    /// Engine tail: FOLLOW ME and HELPING HAND in a single battle (they are for double battles): FOLLOW ME says "X
    /// became the center of attention!", HELPING HAND fails.
    #[test]
    fn follow_me_and_helping_hand_in_a_single_battle() {
        let (d, all) = data();
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        for (m, want) in [("MOVE_FOLLOW_ME", "RATTATA became the center of attention!"), ("MOVE_HELPING_HAND", "But it failed!")] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            run_move(&mut b, &all, 0, 0).unwrap();
            assert!(lines(&b).iter().any(|l| l == want), "{m}: {:?}", lines(&b));
        }
    }

    /// MB-8, the newest games' details for three tail moves: FOLLOW ME fails outside a double battle; CONVERSION 2 reads
    /// the target's last move used, landed or not (a foe's SPLASH, NORMAL: the user takes a type that resists it);
    /// ENDEAVOR against a target with no more HP is "It doesn't affect ...".
    #[test]
    fn modern_details_for_follow_me_conversion_2_and_endeavor() {
        let (d, all) = data();
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let fresh = |m: &str| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.modern_details = true;
            b.mons[0] = mon(&d, "Rattata", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_SPLASH"], &all);
            b
        };
        let mut b = fresh("MOVE_FOLLOW_ME");
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l == "But it failed!"), "{:?}", lines(&b));
        let mut b = fresh("MOVE_CONVERSION_2");
        run_move(&mut b, &all, 1, 0).unwrap();
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(!lines(&b).iter().any(|l| l.contains("But it failed")), "{:?}", lines(&b));
        assert!(b.mons[0].types[0] != 0, "a type resisting NORMAL: {:?}", b.mons[0].types);
        let mut b = fresh("MOVE_ENDEAVOR");
        b.mons[1].hp = b.mons[0].hp;
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(lines(&b).iter().any(|l| l.starts_with("It doesn't affect")), "{:?}", lines(&b));
    }

    /// Read of #88, 1: KNOCK OFF's record is the battle's, by side and party slot (gWishFutureKnock.knockedOffMons): the
    /// Pokemon of that slot comes back in with no item after a switch out and back; another slot keeps its own.
    #[test]
    fn knock_off_holds_through_a_switch() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 4);
        b.flags = 3;
        b.is_wild = false;
        b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_KNOCK_OFF"], &all);
        let mut foe = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        (foe.held_item, foe.held_item_name, foe.held_item_id) = (Some("ITEM_ORAN_BERRY".into()), "ORAN BERRY".into(), 139);
        (foe.stats[0], foe.hp) = (999, 999);
        b.mons[1] = foe.clone();
        b.set_active(1, 0);
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false)), ("damage".to_string(), serde_json::json!("high"))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.mons[1].held_item.is_none());
        // Out, another in (slot 1, holding its own), then the first back in (slot 0, a fresh copy with its item).
        b.enter(1, foe.clone());
        b.set_active(1, 1);
        assert_eq!(b.mons[1].held_item.as_deref(), Some("ITEM_ORAN_BERRY"), "another slot keeps its item");
        b.enter(1, foe.clone());
        b.set_active(1, 0);
        assert!(b.mons[1].held_item.is_none() && b.mons[1].knocked_off, "the knocked-off slot comes back with none");
    }

    /// Read of #88, 2: what a Pokemon keeps when it leaves the field (Mon::left_field): its HP, status, item and PP,
    /// not a ROLE PLAY / SKILL SWAP ability, CAMOUFLAGE / CONVERSION 2 types or a MIMIC slot (switchindataupdate reloads
    /// them from the party, 4483-4485).
    #[test]
    fn leaving_the_field_keeps_only_the_party_data() {
        let (d, all) = data();
        let came = mon(&d, "Pidgey", 30, &["MOVE_TACKLE", "MOVE_GROWL"], &all);
        let mut now = came.clone();
        (now.ability, now.types) = (came.ability.wrapping_add(1), [10, 10]);
        (now.moves[0], now.pp[0], now.mimicked) = ("MOVE_EMBER".into(), 5, 1);
        (now.hp, now.status, now.pp[1]) = (7, 1 << 3, 3);
        now.stages[1] = 9;
        let back = now.left_field(&came);
        assert_eq!((back.ability, back.types, back.moves[0].as_str(), back.pp[0], back.mimicked), (came.ability, came.types, "MOVE_TACKLE", came.pp[0], 0));
        assert_eq!((back.hp, back.status, back.pp[1]), (7, 1 << 3, 3));
    }

    /// Read of #88, 3: a called move's target is GetMoveTarget's (called_move_target): ASSIST calling REST aims at the
    /// user, so REST's own checks read the user (damaged, it sleeps and heals) and not the foe at full HP.
    #[test]
    fn a_called_move_at_its_user_aims_at_the_user() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 4);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_ASSIST"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_SPLASH"], &all);
        b.mons[0].hp = 5;
        b.party_order[0] = vec![b.mons[0].clone(), mon(&d, "Pidgey", 30, &["MOVE_REST"], &all)];
        b.party_active[0] = 0;
        battle::tell(serde_json::Map::from_iter([("assistattackselect:0-255".to_string(), serde_json::json!(0))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!((b.mons[0].hp, b.mons[0].status & 7 != 0), (b.mons[0].stats[0], true), "{:?}", b.log);
    }

    /// Read of #88, 4: a CHOICE BAND holder's MIMIC that fails leaves no hold (gChosenMove MOVE_UNAVAILABLE).
    #[test]
    fn a_failed_mimic_holds_no_choice_band() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 4);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_MIMIC", "MOVE_TACKLE"], &all);
        (b.mons[0].held_item, b.mons[0].held_item_name) = (Some("ITEM_CHOICE_BAND".into()), "CHOICE BAND".into());
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_SPLASH"], &all);
        battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true))]));
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(b.log.iter().any(|l| l.contains("But it failed")), "{:?}", b.log);
        assert_eq!(b.choiced_move[0], None);
    }

    /// Read of #88, 5: a failed run or a ball thrown ends GRUDGE too and clears what last landed on the player
    /// (ClearFuryCutterDestinyBondGrudge; HandleAction_ActionFinished).
    #[test]
    fn a_ball_or_a_failed_run_ends_grudge_and_the_last_landed_records() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 4);
        b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_SPLASH"], &all);
        b.is_wild = false;
        b.mons[0].status3 |= STATUS3_GRUDGE;
        (b.last_landed[0], b.last_hit_type[0]) = (Some("MOVE_TACKLE".into()), 1);
        let _ = b.catch(4);
        assert_eq!((b.mons[0].status3 & STATUS3_GRUDGE, b.last_landed[0].clone(), b.last_hit_type[0]), (0, None, 0));
    }

    /// E-1b, BATON PASS (BattleScript_EffectBatonPass; SwitchInClearSetData's keep branch): the player's chosen slot comes
    /// in keeping the stat stages and CONFUSION; with no other able Pokemon it fails; a trainer passes to its next able
    /// one in party order.
    #[test]
    fn baton_pass_passes_the_stages_to_the_chosen_one() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_BATON_PASS"), "{:?}", missing(&all, "MOVE_BATON_PASS", BUILT));
        let fresh = |bench: bool| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.is_wild = false;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_BATON_PASS"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_BATON_PASS"], &all);
            let mut order0 = vec![b.mons[0].clone()];
            let mut order1 = vec![b.mons[1].clone()];
            if bench {
                order0.push(mon(&d, "Pidgey", 18, &["MOVE_GUST"], &all));
                order1.push(mon(&d, "Spearow", 18, &["MOVE_PECK"], &all));
            }
            b.party_order = [order0, order1];
            b.party_active = [0, 0, 0, 0];
            b
        };
        let mut b = fresh(true);
        (b.mons[0].stages[0], b.mons[0].status2) = (8, 2);
        b.baton_target[0] = Some(1);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].species.as_str(), b.mons[0].stages[0], b.mons[0].status2 & 7, b.forced_switch[0]), ("Pidgey", 8, 1, Some(1)), "the confusion as passed (its count went down as the move was used): {:?}", b.log);
        let mut b = fresh(false);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert!(b.log.iter().any(|l| l.contains("But it failed")), "no one to pass to: {:?}", b.log);
        let mut b = fresh(true);
        run_move(&mut b, &all, 1, 0).unwrap();
        assert_eq!((b.mons[1].species.as_str(), b.forced_switch[1]), ("Spearow", Some(1)), "{:?}", b.log);
    }
    /// 0.11.0 W-1: a turn that stops in the middle of BATON PASS for the player's pick and is played again from its start
    /// with the pick (battle_screen: baton_turn) has ONE list of events, the replayed turn's own: the first, stopped run's
    /// events go with the copy it was played on, and the replay is the events of the turn played straight with that pick.
    #[test]
    fn a_turn_replayed_after_the_pick_has_one_event_list() {
        use crate::show::ShowEvent;
        let (d, all) = data();
        let fresh = || {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.is_wild = false;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_BATON_PASS"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TACKLE"], &all);
            b.party_order = [vec![b.mons[0].clone(), mon(&d, "Pidgey", 18, &["MOVE_GUST"], &all)], vec![b.mons[1].clone()]];
            b.party_active = [0, 0, 0, 0];
            b
        };
        let kinds = |b: &Battle| b.show_events().iter().map(|e| format!("{:?}", std::mem::discriminant(e))).collect::<Vec<_>>();
        // The first run stops at the pick.
        let start = fresh();
        let mut stopped = start.clone();
        stopped.ask_mid_move = true;
        // The run stops with its question (battle_screen takes it as the stop, not as a fault).
        assert!(stopped.play(&d, 0).is_err());
        assert!(stopped.awaiting_pick, "the run stops at openpartyscreen: {:?}", stopped.log);
        // The pick replays the turn from the copy taken before it.
        let mut replayed = start.clone();
        replayed.baton_target[0] = Some(1);
        replayed.play(&d, 0).unwrap();
        // The turn played straight with the same pick.
        let mut straight = fresh();
        straight.baton_target[0] = Some(1);
        straight.play(&d, 0).unwrap();
        assert_eq!(replayed.show_events(), straight.show_events(), "one list, the replayed turn's own");
        assert_eq!(kinds(&replayed), kinds(&straight));
        let sent_out = |b: &Battle| b.show_events().iter().filter(|e| matches!(e, ShowEvent::SwitchInAnim { .. } | ShowEvent::ReturnToBall { .. })).count();
        assert_eq!(sent_out(&replayed), sent_out(&straight));
        assert!(replayed.show_events().len() < stopped.show_events().len() + straight.show_events().len(), "not both lists");
        // The log's lines are events in the same places.
        let lines: Vec<String> = replayed.show_events().iter().filter_map(|e| if let ShowEvent::Line { text, .. } = e { Some(text.clone()) } else { None }).collect();
        assert_eq!(lines, replayed.log);
    }
    /// BATON PASS keeps what SwitchInClearSetData keeps for it: a SUBSTITUTE with its HP, the PERISH SONG count, and
    /// the foe the passer trapped stays trapped; a plain send-in clears all three.
    #[test]
    fn baton_pass_keeps_the_substitute_the_perish_count_and_the_trap() {
        let (d, all) = data();
        let set_up = || {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_BATON_PASS"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_SPLASH"], &all);
            b.mons[0].status2 |= 1 << 24;
            b.mons[0].status3 |= 1 << 5;
            (b.substitute_hp[0], b.perish_timer[0]) = (11, 2);
            b.mons[1].status2 |= 1 << 26;
            b
        };
        let incoming = mon(&d, "Pidgey", 18, &["MOVE_GUST"], &all);
        let mut b = set_up();
        b.enter_passing(0, incoming.clone());
        assert_eq!((b.substitute_hp[0], b.mons[0].status2 & (1 << 24) != 0), (11, true), "the SUBSTITUTE passes");
        assert_eq!((b.perish_timer[0], b.mons[0].status3 & (1 << 5) != 0), (2, true), "the PERISH count passes");
        assert_ne!(b.mons[1].status2 & (1 << 26), 0, "the foe stays trapped");
        let mut b = set_up();
        b.enter(0, incoming);
        assert_eq!((b.substitute_hp[0], b.perish_timer[0], b.mons[0].status2 & (1 << 24), b.mons[0].status3 & (1 << 5)), (0, 0, 0, 0));
        assert_eq!(b.mons[1].status2 & (1 << 26), 0, "a plain send-in frees the foe");
    }

    /// E-1d part 1, FireRed's first battle on the engine (BATTLE_TYPE_FIRST_BATTLE): the player's moves draw no
    /// accuracy roll until a foe's stat falls (ACC_CURR_MOVE reads MOVE_NONE's power, so STAT_CHG decides), no
    /// critical hit until the foe's HP bar moves; each lesson is OAK's line, once; the foe's moves roll as ever;
    /// running is forbidden with OAK's line (chooser 1). An ordinary battle is untouched.
    #[test]
    fn the_first_battle_teaches_oaks_lessons() {
        let (d, all) = data();
        let told = |hit: bool, crit: bool| {
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(hit)),
                ("crit".to_string(), serde_json::json!(crit)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]))
        };
        let fresh = |first: bool| {
            let mut b = Battle::new(&d, 4);
            (b.flags, b.first_battle) = if first { (0, true) } else { (3, false) };
            b.mons[0] = mon(&d, "Charmander", 5, &["MOVE_TACKLE", "MOVE_GROWL"], &all);
            b.mons[1] = mon(&d, "Squirtle", 5, &["MOVE_TACKLE", "MOVE_TAIL_WHIP"], &all);
            b
        };
        let oak = |b: &Battle, line: &str| b.log.iter().filter(|l| *l == line).count();
        let (damage, stats) = (string_pages("gText_InflictingDamageIsKey", "")[0].clone(), string_pages("gText_LoweringStats", "")[0].clone());
        let mut b = fresh(true);
        assert_eq!(run_impossible(&b, 0), (1, None), "no running in the first battle");
        // TACKLE (95) told to miss and to crit: it hits, no critical, and the first lesson follows the foe's HP bar.
        told(false, true);
        let out = run_move(&mut b, &all, 0, 0).unwrap();
        assert!(out.hit && !out.critical, "{out:?} {:?}", b.log);
        assert_eq!((b.flags, oak(&b, &damage)), (1, 1), "{:?}", b.log);
        // Still no roll (STAT_CHG untaught), now a critical hit can land; the lesson is not said again.
        let out = run_move(&mut b, &all, 0, 0).unwrap();
        assert!(out.hit && out.critical, "{out:?} {:?}", b.log);
        assert_eq!(oak(&b, &damage), 1);
        // The foe's TACKLE told to miss misses: the lessons are the player's.
        run_move(&mut b, &all, 1, 0).unwrap();
        assert!(b.log.iter().any(|l| l.contains("attack missed")), "{:?}", b.log);
        // GROWL: the foe's ATTACK fell, the second lesson; then TACKLE told to miss misses.
        run_move(&mut b, &all, 0, 1).unwrap();
        assert_eq!((b.flags, oak(&b, &stats)), (3, 1), "{:?}", b.log);
        let out = run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(!out.hit, "{:?}", b.log);
        assert_eq!(run_impossible(&b, 0), (1, None), "still the first battle");
        // An ordinary battle: the told miss misses, no OAK line, running allowed.
        let mut b = fresh(false);
        told(false, false);
        let out = run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert!(!out.hit && oak(&b, &damage) == 0, "{:?}", b.log);
        assert_eq!(run_impossible(&b, 0), (0, None));
    }

    /// E-1b, TRANSFORM (Cmd_transformdataexecution 7398-7440): the user takes the target's kind, five stats (not HP),
    /// moves (PP at most 5), stages, ability and types; nothing of it reaches the party Pokemon (its own stats, moves and
    /// PP stay); a TRANSFORMED target fails it.
    #[test]
    fn transform_copies_the_target_for_the_battle_only() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_TRANSFORM"), "{:?}", missing(&all, "MOVE_TRANSFORM", BUILT));
        let mut b = Battle::new(&d, 4);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TRANSFORM", "MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 25, &["MOVE_GUST", "MOVE_GROWL"], &all);
        b.mons[1].stages[0] = 8;
        let (own_hp, own_pp) = (b.mons[0].stats[0], b.mons[0].pp.clone());
        run_move(&mut b, &all, 0, 0).unwrap();
        let (u, t) = (&b.mons[0], &b.mons[1]);
        assert!(u.status2 & (1 << 21) != 0, "{:?}", b.log);
        assert_eq!((u.species.as_str(), u.types, u.ability, u.stages[0]), (t.species.as_str(), t.types, t.ability, 8));
        assert_eq!((u.moves.clone(), u.pp.clone()), (t.moves.clone(), vec![5, 5]));
        assert_eq!((u.stats[0], &u.stats[1..]), (own_hp, &t.stats[1..]));
        let core = crate::core::Data::source();
        let mut rng = crate::core::Rng { state: 1, calls: 0 };
        let mut party = crate::core::Pokemon::create(&core, &mut rng, core.ids["SPECIES_RATTATA"], 20, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
        let (moves, stats) = (party.moves, party.stats);
        b.mons[0].sync_to_pokemon(&mut party);
        assert_eq!((party.moves, party.stats), (moves, stats), "the party keeps its own");
        // ppreduce comes before transformdataexecution, so TRANSFORM's own PP is spent first and kept.
        assert_eq!((party.pp[0], party.pp[1]), (own_pp[0] - 1, own_pp[1]), "its own PP as it was when it transformed");
        let mut b2 = Battle::new(&d, 4);
        b2.flags = 3;
        b2.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TRANSFORM"], &all);
        b2.mons[1] = mon(&d, "Pidgey", 25, &["MOVE_GUST"], &all);
        b2.mons[1].status2 |= 1 << 21;
        run_move(&mut b2, &all, 0, 0).unwrap();
        assert!(b2.mons[0].status2 & (1 << 21) == 0, "a TRANSFORMED target: {:?}", b2.log);
    }

    /// E-1b, SKETCH (Cmd_copymovepermanently 7768-7819): SKETCH's slot becomes the target's last printed move with its
    /// full PP for good: the write-back gives the party Pokemon the move, and a switch keeps it; STRUGGLE or nothing
    /// printed fails it.
    #[test]
    fn sketch_copies_the_last_printed_move_for_good() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_SKETCH"), "{:?}", missing(&all, "MOVE_SKETCH", BUILT));
        let fresh = |last: Option<&str>| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_SKETCH", "MOVE_TACKLE"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.last_printed[1] = last.map(str::to_string);
            b
        };
        let mut b = fresh(Some("MOVE_GROWL"));
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!((b.mons[0].moves[0].as_str(), b.mons[0].sketched), ("MOVE_GROWL", 1), "{:?}", b.log);
        assert_eq!(b.mons[0].pp[0], move_of(&all, "MOVE_GROWL").unwrap().pp);
        let core = crate::core::Data::source();
        let mut rng = crate::core::Rng { state: 1, calls: 0 };
        let mut party = crate::core::Pokemon::create(&core, &mut rng, core.ids["SPECIES_RATTATA"], 20, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
        b.mons[0].sync_to_pokemon(&mut party);
        assert_eq!(party.moves[0], core.ids["MOVE_GROWL"], "the party Pokemon keeps the sketched move");
        let came = mon(&d, "Rattata", 20, &["MOVE_SKETCH", "MOVE_TACKLE"], &all);
        assert_eq!(b.mons[0].left_field(&came).moves[0], "MOVE_GROWL", "a switch keeps it");
        for last in [Some("MOVE_STRUGGLE"), None] {
            let mut b = fresh(last);
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!(b.mons[0].moves[0], "MOVE_SKETCH", "{last:?}");
        }
    }

    /// E-1b, TRICK (Cmd_tryswapitems 8798-8881): the player's TRICK swaps the two items (their ids too, so the write-back
    /// gives the Pokemon the one it took) with "obtained" lines; the foe's fails; STICKY HOLD keeps the target's; a slot
    /// whose item was knocked off cannot swap.
    #[test]
    fn trick_swaps_the_items() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_TRICK"), "{:?}", missing(&all, "MOVE_TRICK", BUILT));
        let fresh = || {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.is_wild = false;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TRICK"], &all);
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_TRICK"], &all);
            (b.mons[0].held_item, b.mons[0].held_item_name, b.mons[0].held_item_id) = (Some("ITEM_ORAN_BERRY".into()), "ORAN BERRY".into(), 139);
            (b.mons[1].held_item, b.mons[1].held_item_name, b.mons[1].held_item_id) = (Some("ITEM_LEFTOVERS".into()), "LEFTOVERS".into(), 200);
            b
        };
        let hit = || battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true))]));
        let mut b = fresh();
        hit();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!((b.mons[0].held_item.as_deref(), b.mons[0].held_item_id, b.mons[1].held_item.as_deref(), b.mons[1].held_item_id), (Some("ITEM_LEFTOVERS"), 200, Some("ITEM_ORAN_BERRY"), 139), "{:?}", b.log);
        assert!(b.log.iter().any(|l| l.contains("LEFTOVERS")), "{:?}", b.log);
        let mut b = fresh();
        hit();
        run_move(&mut b, &all, 1, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(b.mons[1].held_item.as_deref(), Some("ITEM_LEFTOVERS"), "the foe's TRICK fails");
        let mut b = fresh();
        b.mons[1].ability = 60;
        hit();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(b.mons[1].held_item.as_deref(), Some("ITEM_LEFTOVERS"), "STICKY HOLD");
        let mut b = fresh();
        b.knocked_off_slots[1] = 1;
        hit();
        run_move(&mut b, &all, 0, 0).unwrap();
        let _ = battle::untell();
        assert_eq!(b.mons[0].held_item.as_deref(), Some("ITEM_ORAN_BERRY"), "a knocked-off slot cannot swap");
    }

    /// E-1b, PAY DAY (MOVE_EFFECT_PAYDAY, battle_script_commands.c 2455-2465; Cmd_givepaydaymoney 7064-7080): the
    /// player's PAY DAY scatters its level x 5 with FireRed's line, the foe's only the line; the coins are given once at the
    /// battle's end, twice over with an AMULET COIN.
    #[test]
    fn pay_day_scatters_coins_for_the_player() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_PAY_DAY"), "{:?}", missing(&all, "MOVE_PAY_DAY", BUILT));
        let mut b = Battle::new(&d, 4);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_PAY_DAY"], &all);
        b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_PAY_DAY"], &all);
        (b.mons[1].stats[0], b.mons[1].hp, b.mons[0].stats[0], b.mons[0].hp) = (999, 999, 999, 999);
        let rolls = || battle::tell(serde_json::Map::from_iter([("hit".to_string(), serde_json::json!(true)), ("crit".to_string(), serde_json::json!(false)), ("damage".to_string(), serde_json::json!("high"))]));
        rolls();
        run_move(&mut b, &all, 0, 0).unwrap();
        run_move(&mut b, &all, 0, 0).unwrap();
        run_move(&mut b, &all, 1, 0).unwrap();
        let _ = battle::untell();
        assert!(b.log.iter().any(|l| l.replace('\n', " ") == "Coins scattered everywhere!"), "{:?}", b.log);
        assert_eq!(b.payday_money, 200, "two of the player's at level 20, none of the foe's");
        b.prize_doubled = true;
        assert_eq!(b.give_payday(), 400);
        assert_eq!(b.give_payday(), 0, "given once");
    }

    /// F4 (engine-tail review): SWALLOW (Cmd_stockpiletohpheal 6612-6641) heals most HP / 2^(3 - count): a quarter
    /// with one, all of it with three, the count spent; with none it fails with its line; at full HP the count is
    /// spent and it fails with "HP is full".
    #[test]
    fn swallow_heals_by_the_stockpile() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_SWALLOW"), "{:?}", missing(&all, "MOVE_SWALLOW", BUILT));
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let swallow = |count: u8, hp: u16| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_SWALLOW"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            (b.mons[0].stats[0], b.mons[0].hp) = (200, hp);
            b.stockpile[0] = count;
            run_move(&mut b, &all, 0, 0).unwrap();
            (b.mons[0].hp, b.stockpile[0], lines(&b).last().cloned().unwrap_or_default())
        };
        assert_eq!(swallow(1, 50).0, 100);
        assert_eq!(swallow(2, 50).0, 150);
        let (hp, left, _) = swallow(3, 50);
        assert_eq!((hp, left), (200, 0));
        let (hp, _, line) = swallow(0, 50);
        assert_eq!((hp, line.as_str()), (50, "But it failed to SWALLOW a thing!"));
        let (hp, left, line) = swallow(2, 200);
        assert!(hp == 200 && left == 0 && line.ends_with("HP is full!"), "{hp} {left} {line}");
    }

    /// Engine tail: WISH comes true at the end of the next turn, not this one: half the most HP back with FireRed's two
    /// lines naming who wished; only the first line at full HP; a second WISH while one is pending fails.
    #[test]
    fn wish_comes_true_at_the_end_of_the_next_turn() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_WISH"), "{:?}", missing(&all, "MOVE_WISH", BUILT));
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_WISH"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        (b.mons[0].stats[0], b.mons[0].hp) = (101, 10);
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.wish_counter[0], 2);
        // A second wish while one is pending fails.
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(lines(&b).last().map(String::as_str), Some("But it failed!"));
        // The end of this turn: nothing yet.
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!((b.mons[0].hp, b.wish_counter[0]), (10, 1));
        // The end of the next: half of 101 (50) back, with both lines.
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!((b.mons[0].hp, b.wish_counter[0]), (60, 0));
        let l = lines(&b);
        assert!(l.iter().any(|x| x == "BULBASAUR's WISH came true!") && l.iter().any(|x| x == "BULBASAUR regained health!"), "{l:?}");
        // At full HP: only the first line.
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        b.mons[0].hp = 101;
        end_of_turn(&mut b, &all).unwrap();
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        let l = lines(&b);
        assert!(l.iter().any(|x| x == "BULBASAUR's WISH came true!") && !l.iter().any(|x| x.contains("regained")), "{l:?}");
    }

    /// Engine tail: RECYCLE gives back the item the user used up, with FireRed's line, only while it holds none; with
    /// nothing used up, or holding an item again, it fails.
    #[test]
    fn recycle_gives_back_the_item_used_up() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_RECYCLE"), "{:?}", missing(&all, "MOVE_RECYCLE", BUILT));
        let go = |prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_RECYCLE"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[0].held_item_name = "ORAN BERRY".into();
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log = b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
            (b, log)
        };
        let (b, log) = go(&|b| b.used_held_item[0] = Some("ITEM_ORAN_BERRY".into()));
        assert_eq!((b.mons[0].held_item.as_deref(), b.used_held_item[0].clone()), (Some("ITEM_ORAN_BERRY"), None));
        assert_eq!(log.last().map(String::as_str), Some("BULBASAUR found one ORAN BERRY!"));
        let (b, log) = go(&|_| {});
        assert_eq!((b.mons[0].held_item.clone(), log.last().map(String::as_str)), (None, Some("But it failed!")));
        let (b, log) = go(&|b| {
            b.used_held_item[0] = Some("ITEM_ORAN_BERRY".into());
            b.mons[0].held_item = Some("ITEM_LEFTOVERS".into());
        });
        assert_eq!((b.mons[0].held_item.as_deref(), log.last().map(String::as_str)), (Some("ITEM_LEFTOVERS"), Some("But it failed!")));
    }

    /// Engine tail: YAWN makes the target drowsy (its line); at the end of the next turn, not this one, it falls asleep
    /// for 2 to 5 turns with FireRed's line. It fails on a target already drowsy or with a status, and does not work
    /// on INSOMNIA or VITAL SPIRIT; a target that took a status meanwhile does not fall asleep.
    #[test]
    fn yawn_puts_the_target_to_sleep_at_the_end_of_the_next_turn() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_YAWN"), "{:?}", missing(&all, "MOVE_YAWN", BUILT));
        let setup = |prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_YAWN"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            b
        };
        let lines = |b: &Battle| b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
        let mut b = setup(&|_| {});
        assert_eq!(lines(&b).last().map(String::as_str), Some("BULBASAUR made Foe PIDGEY drowsy!"), "{:?}", lines(&b));
        assert_eq!(b.mons[1].status3 & STATUS3_YAWN, 2 * STATUS3_YAWN_TURN);
        // The end of this turn: still awake, a turn left.
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!((b.mons[1].status & 7, b.mons[1].status3 & STATUS3_YAWN), (0, STATUS3_YAWN_TURN));
        // The end of the next: asleep for 2 to 5 turns, with the line.
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert!((2..=5).contains(&(b.mons[1].status & 7)), "{}", b.mons[1].status);
        assert_eq!(b.mons[1].status3 & STATUS3_YAWN, 0);
        assert!(lines(&b).iter().any(|l| l == "Foe PIDGEY fell asleep!"), "{:?}", lines(&b));
        // Already drowsy, or with a status: it fails.
        let b = setup(&|b| b.mons[1].status3 |= STATUS3_YAWN_TURN);
        assert_eq!(lines(&b).last().map(String::as_str), Some("But it failed!"));
        let b = setup(&|b| b.mons[1].status = 1 << 3);
        assert_eq!(lines(&b).last().map(String::as_str), Some("But it failed!"));
        // INSOMNIA (15) and VITAL SPIRIT (72): its ability makes it ineffective, and it never becomes drowsy.
        for ability in [15, 72] {
            let b = setup(&|b| b.mons[1].ability = ability);
            assert_eq!(b.mons[1].status3 & STATUS3_YAWN, 0, "{:?}", lines(&b));
        }
        // Drowsy, then poisoned before it would sleep: it stays awake.
        let mut b = setup(&|_| {});
        end_of_turn(&mut b, &all).unwrap();
        b.mons[1].status = 1 << 3;
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].status & 7, 0);
    }

    /// Engine tail (D-308 4): ENDEAVOR brings the target down to the user's HP (a hit: GHOST is immune, and it fails
    /// when the target has no more HP than the user); PAIN SPLIT sets both to the mean of their HP, rounded down,
    /// with FireRed's line, and fails against a substitute.
    #[test]
    fn endeavor_and_pain_split() {
        let (d, all) = data();
        for m in ["MOVE_ENDEAVOR", "MOVE_PAIN_SPLIT"] {
            assert!(runs_today(&all, m), "{m}: {:?}", missing(&all, m, BUILT));
        }
        let go = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[0].stats[0] = 200;
            b.mons[1].stats[0] = 300;
            (b.mons[0].hp, b.mons[1].hp) = (40, 250);
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log = b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
            (b, log)
        };
        // ENDEAVOR: 250 down to 40.
        let (b, log) = go("MOVE_ENDEAVOR", &|_| {});
        assert_eq!((b.mons[0].hp, b.mons[1].hp), (40, 40), "{log:?}");
        // The target at or under the user's HP: it fails, nothing changes.
        let (b, log) = go("MOVE_ENDEAVOR", &|b| b.mons[1].hp = 40);
        assert_eq!((b.mons[1].hp, log.last().map(String::as_str)), (40, Some("But it failed!")));
        // A GHOST target is not affected (typecalc).
        let (b, log) = go("MOVE_ENDEAVOR", &|b| b.mons[1].types = [7, 7]);
        assert_eq!(b.mons[1].hp, 250, "{log:?}");
        // PAIN SPLIT: (40 + 250) / 2 = 145 each; the user can go past nothing, the target down.
        let (b, log) = go("MOVE_PAIN_SPLIT", &|_| {});
        assert_eq!((b.mons[0].hp, b.mons[1].hp), (145, 145), "{log:?}");
        assert_eq!(log.last().map(String::as_str), Some("The battlers shared their pain!"));
        // Rounded down: (40 + 251) / 2 = 145; and a user with more HP gives some away.
        let (b, _) = go("MOVE_PAIN_SPLIT", &|b| b.mons[1].hp = 251);
        assert_eq!((b.mons[0].hp, b.mons[1].hp), (145, 145));
        let (b, _) = go("MOVE_PAIN_SPLIT", &|b| (b.mons[0].hp, b.mons[1].hp) = (180, 20));
        assert_eq!((b.mons[0].hp, b.mons[1].hp), (100, 100));
        // A target behind a substitute: it fails.
        let (b, log) = go("MOVE_PAIN_SPLIT", &|b| b.mons[1].status2 |= 1 << 24);
        assert_eq!((b.mons[0].hp, b.mons[1].hp, log.last().map(String::as_str)), (40, 250, Some("But it failed!")));
    }

    #[test]
    fn super_fang_refresh_psych_up_overheat_and_ancient_power() {
        let (d, all) = data();
        for m in ["MOVE_SUPER_FANG", "MOVE_REFRESH", "MOVE_PSYCH_UP", "MOVE_OVERHEAT", "MOVE_PSYCHO_BOOST", "MOVE_ANCIENT_POWER", "MOVE_SILVER_WIND"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let go = |m: &str, seed: u32, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log = b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
            (b, log)
        };
        let (b, _) = go("MOVE_SUPER_FANG", 2, &|_| {});
        assert_eq!(b.mons[1].hp, 500);
        let (b, _) = go("MOVE_SUPER_FANG", 2, &|b| b.mons[1].hp = 1);
        assert_eq!(b.mons[1].hp, 0);
        let (b, log) = go("MOVE_SUPER_FANG", 2, &|b| b.mons[1].types = [7, 7]);
        assert_eq!(b.mons[1].hp, 999, "{log:?}");
        // REFRESH.
        let (b, log) = go("MOVE_REFRESH", 1, &|b| b.mons[0].status = 1 << 4);
        assert_eq!((b.mons[0].status, log.last().map(String::as_str)), (0, Some("BULBASAUR's status returned to normal!")));
        // With nothing to cure it fails (a frozen user never gets to it: the canceller stops it first).
        let (b, log) = go("MOVE_REFRESH", 1, &|_| {});
        assert_eq!((b.mons[0].status, log.last().map(String::as_str)), (0, Some("But it failed!")));
        // PSYCH UP.
        let (b, log) = go("MOVE_PSYCH_UP", 1, &|b| {
            b.mons[1].stages = [8, 6, 4, 6, 6, 7, 5];
            b.mons[0].stages = [3; 7];
        });
        assert_eq!(b.mons[0].stages, [8, 6, 4, 6, 6, 7, 5]);
        assert_eq!(log.last().map(String::as_str), Some("BULBASAUR copied Foe PIDGEY's stat changes!"));
        // OVERHEAT: always, after the hit.
        for seed in 1..20 {
            let (b, log) = go("MOVE_OVERHEAT", seed, &|_| {});
            if b.mons[1].hp < 999 {
                assert_eq!(b.mons[0].stages[3], 4, "{log:?}");
                assert!(log.last().is_some_and(|l| l.contains("SP. ATK") && l.contains("fell")), "{log:?}");
            }
        }
        // ANCIENT POWER: one in ten raises ATTACK to SP. DEF by one each.
        let mut raised = 0;
        for seed in 1..300 {
            let (b, log) = go("MOVE_ANCIENT_POWER", seed, &|_| {});
            match b.mons[0].stages {
                [7, 7, 7, 7, 7, 6, 6] => {
                    raised += 1;
                    assert_eq!(log.iter().filter(|l| l.contains("rose")).count(), 5, "{log:?}");
                }
                [6, 6, 6, 6, 6, 6, 6] => {}
                other => panic!("{other:?} {log:?}"),
            }
        }
        assert!((10..55).contains(&raised), "{raised}");
    }

    /// M3: LOCK-ON and MIND READER. The user takes aim ("took aim at"); until the end of the next turn its moves
    /// hit that target with no roll, even at -6 accuracy and out of reach, and a one-hit KO move KOs it with no
    /// draw (the user's level high enough). Two ends of turn wear it off; a send-in ends it.
    #[test]
    fn lock_on_makes_the_next_move_hit() {
        let (d, all) = data();
        for m in ["MOVE_LOCK_ON", "MOVE_MIND_READER"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let aim = |seed: u32, second: &str| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_LOCK_ON", second], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.chosen_move = [Some("MOVE_LOCK_ON".into()), Some("MOVE_GROWL".into()), None, None];
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            b
        };
        let b = aim(1, "MOVE_TACKLE");
        assert_eq!(b.log.iter().map(|l| l.replace('\n', " ")).last(), Some("BULBASAUR took aim at Foe PIDGEY!".to_string()));
        assert_eq!(b.mons[1].status3 & (0b11 << 3), 2 << 3);
        for seed in 1..60 {
            // At -6 accuracy and the target underground, TACKLE still hits: no roll.
            let mut b = aim(seed, "MOVE_TACKLE");
            b.mons[0].stages[5] = 0;
            b.mons[1].status3 |= 1 << 7;
            run_move(&mut b, &all, 0, 1).unwrap();
            assert!(b.mons[1].hp < 999, "seed {seed}: {:?}", b.log);
            // SHEER COLD KOs at the same level, with no draw.
            let mut b = aim(seed, "MOVE_SHEER_COLD");
            let calls = b.rng.calls;
            run_move(&mut b, &all, 0, 1).unwrap();
            assert_eq!(b.mons[1].hp, 0, "seed {seed}: {:?}", b.log);
            assert!(b.rng.calls - calls <= 1, "the critical draw at most");
        }
        // Two ends of turn wear it off.
        let mut b = aim(1, "MOVE_TACKLE");
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].status3 & (0b11 << 3), 1 << 3);
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[1].status3 & (0b11 << 3), 0);
        // A send-in on the user's side ends it.
        let mut b = aim(1, "MOVE_TACKLE");
        let fresh = mon(&d, "Bulbasaur", 30, &["MOVE_TACKLE"], &all);
        b.send_in(&d, 0, fresh).unwrap();
        assert_eq!(b.mons[1].status3 & (0b11 << 3), 0);
    }

    /// M3 (Fable's review of part 25): the sure hit is this user's only (battlerWithSureHit), and it lasts through
    /// the turn after it was set: one end of turn leaves it, the second takes it off, and the move rolls again.
    #[test]
    fn lock_on_is_the_users_and_lasts_one_more_turn() {
        let (d, all) = data();
        let setup = |seed: u32| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_LOCK_ON", "MOVE_TACKLE"], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.chosen_move = [Some("MOVE_TACKLE".into()), Some("MOVE_GROWL".into()), None, None];
            run_move(&mut b, &all, 0, 0).unwrap();
            assert_eq!(b.sure_hit_by[1], Some(0));
            b.mons[0].stages[5] = 0; // -6 accuracy: about a third hit without the sure hit
            b
        };
        let tackle_hits = |b: &mut Battle| {
            let hp = b.mons[1].hp;
            run_move(b, &all, 0, 1).unwrap();
            b.mons[1].hp < hp
        };
        let (mut after_one, mut after_two) = (0, 0);
        for seed in 1..80 {
            let mut b = setup(seed);
            end_of_turn(&mut b, &all).unwrap();
            after_one += usize::from(tackle_hits(&mut b));
            let mut b = setup(seed);
            end_of_turn(&mut b, &all).unwrap();
            end_of_turn(&mut b, &all).unwrap();
            after_two += usize::from(tackle_hits(&mut b));
        }
        assert_eq!(after_one, 79, "the turn after: still sure");
        assert!(after_two < 60, "two ends of turn later it rolls again: {after_two}");
        // The bits with someone else as battlerWithSureHit are no sure hit for this user.
        let mut misses = 0;
        for seed in 1..80 {
            let mut b = setup(seed);
            b.sure_hit_by[1] = Some(1);
            misses += usize::from(!tackle_hits(&mut b));
        }
        assert!(misses > 20, "{misses}");
    }

    /// M3: the type in FireRed's order, and FORESIGHT. Cmd_typecalc walks gTypeEffectiveness in the table's order,
    /// rounding at each entry: FIRE against WATER/GRASS halves before doubling (3 -> 1 -> 2), and GROUND against
    /// FLYING/ROCK leaves 1 after the x0 (no effect still). FORESIGHT stops the walk before NORMAL and FIGHTING
    /// against GHOST, and leaves the target's evasion out of the accuracy.
    #[test]
    fn the_type_in_firered_s_order_and_foresight() {
        let (d, all) = data();
        for m in ["MOVE_FORESIGHT", "MOVE_ODOR_SLEUTH"] {
            assert!(runs_today(&all, m), "{m}");
        }
        // The imported gTypeEffectiveness: 108 entries, the marker, NORMAL and FIGHTING against GHOST.
        let table = type_table(&all).unwrap();
        assert_eq!(table.len(), 111);
        assert_eq!((table[0], table[108], table[109], table[110]), ((0, 5, 5), (FORESIGHT, FORESIGHT, 0), (0, 7, 0), (1, 7, 0)));
        assert_eq!(type_walk(&table, 3, 0, 10, [12, 11], false, 40), (2, 0), "WATER's x0.5 first, then GRASS's x2");
        assert_eq!(type_walk(&table, 3, 0, 10, [11, 12], false, 40), (2, 0), "the slots' order does not matter");
        assert_eq!(type_walk(&table, 10, 0, 4, [5, 2], false, 40), (1, DOESNT_AFFECT_FOE), "FLYING's x0, then ROCK's x2 on 0");
        assert_eq!(type_walk(&table, 10, 0, 0, [7, 7], false, 40), (0, DOESNT_AFFECT_FOE));
        assert_eq!(type_walk(&table, 10, 0, 0, [7, 7], true, 40), (10, 0), "FORESIGHT");
        assert_eq!(type_walk(&table, 10, 0, 1, [7, 0], true, 40), (20, SUPER_EFFECTIVE), "FIGHTING on GHOST/NORMAL under FORESIGHT");
        assert_eq!(type_walk(&table, 10, 0, 12, [11, 11], false, 0), (20, 0), "no SE flag for a move without power");
        // FORESIGHT in a battle: the line, then TACKLE reaches a GHOST.
        let mut b = Battle::new(&d, 3);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_FORESIGHT", "MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        b.mons[1].types = [7, 7];
        b.mons[1].stats[0] = 999;
        b.mons[1].hp = 999;
        run_move(&mut b, &all, 0, 1).unwrap();
        assert_eq!(b.mons[1].hp, 999);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.iter().map(|l| l.replace('\n', " ")).last(), Some("BULBASAUR identified Foe PIDGEY!".to_string()));
        run_move(&mut b, &all, 0, 1).unwrap();
        assert!(b.mons[1].hp < 999, "{:?}", b.log);
        // Evasion at +6 is left out under FORESIGHT.
        let hits = |foresight: bool| {
            (1..100)
                .filter(|&seed| {
                    let mut b = Battle::new(&d, seed);
                    b.flags = 3;
                    b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_TACKLE"], &all);
                    b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
                    b.mons[1].stats[0] = 999;
                    b.mons[1].hp = 999;
                    b.mons[1].stages[6] = 12;
                    if foresight {
                        b.mons[1].status2 |= STATUS2_FORESIGHT;
                    }
                    run_move(&mut b, &all, 0, 0).unwrap();
                    b.mons[1].hp < 999
                })
                .count()
        };
        let (without, with) = (hits(false), hits(true));
        assert!(without < 50 && with > 85, "{without} {with}");
    }

    /// M3: MUD SPORT and WATER SPORT. The user gets the sport with its line ("But it failed!" if it has it); while
    /// any battler has it, ELECTRIC (MUD SPORT) or FIRE (WATER SPORT) moves have half their power. A send-in
    /// starts with no status2 or status3 (SwitchInClearSetData), so the sport leaves with its user.
    #[test]
    fn mud_and_water_sport_halve_power() {
        let (d, all) = data();
        for m in ["MOVE_MUD_SPORT", "MOVE_WATER_SPORT"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_MUD_SPORT", "MOVE_WATER_SPORT"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.iter().map(|l| l.replace('\n', " ")).last(), Some("Electricity's power was weakened!".to_string()));
        assert_ne!(b.mons[0].status3 & STATUS3_MUDSPORT, 0);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.last().map(String::as_str), Some("But it failed!"));
        run_move(&mut b, &all, 0, 1).unwrap();
        assert_ne!(b.mons[0].status3 & STATUS3_WATERSPORT, 0);
        // The foe's moves (the sport is on any battler): same draws, with and without.
        let dealt = |m: &str, sport: u32| {
            let mut b = Battle::new(&d, 5);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 40, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.mons[1].status3 |= sport;
            run_move(&mut b, &all, 0, 0).unwrap();
            999 - b.mons[1].hp
        };
        let (plain, mud) = (dealt("MOVE_THUNDER_SHOCK", 0), dealt("MOVE_THUNDER_SHOCK", STATUS3_MUDSPORT));
        assert!(mud < plain && mud * 2 <= plain + 3, "{plain} {mud}");
        let (plain, wet) = (dealt("MOVE_EMBER", 0), dealt("MOVE_EMBER", STATUS3_WATERSPORT));
        assert!(wet < plain && wet * 2 <= plain + 3, "{plain} {wet}");
        assert_eq!(dealt("MOVE_EMBER", STATUS3_MUDSPORT), plain, "MUD SPORT leaves FIRE alone");
        // A send-in clears it.
        let fresh = mon(&d, "Bulbasaur", 30, &["MOVE_TACKLE"], &all);
        b.send_in(&d, 0, fresh).unwrap();
        assert_eq!((b.mons[0].status2, b.mons[0].status3), (0, 0));
    }

    /// SwitchInClearSetData (Fable's review of part 27): the one coming in has its stages at 0 and no last move;
    /// on the other side what it set goes (escape prevention, infatuation with it, its wrap, its sure hit), and
    /// what the other side set on it stays with the other side.
    #[test]
    fn a_send_in_clears_as_switch_in_clear_set_data() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 1);
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        let mut fresh = mon(&d, "Ivysaur", 30, &["MOVE_TACKLE"], &all);
        fresh.stages = [8; 7];
        fresh.last_move = Some("MOVE_TACKLE".into());
        fresh.status2 = 7;
        b.mons[1].status2 |= (1 << 26) | (1 << 16) | (2 << 13) | (1 << 17);
        b.mons[1].status3 |= 2 << 3;
        b.sure_hit_by[1] = Some(0);
        b.protect_uses[0] = 2;
        b.send_in(&d, 0, fresh).unwrap();
        assert_eq!((b.mons[0].stages, b.mons[0].last_move.clone(), b.mons[0].status2), ([6; 7], None, 0));
        assert_eq!(b.mons[1].status2, 1 << 17, "infatuation with side 1 is not side 0's");
        assert_eq!((b.mons[1].status3, b.sure_hit_by[1], b.protect_uses[0], b.first_turn[0]), (0, None, 0, 2));
    }

    /// M3: SONIC BOOM and DRAGON RAGE deal 20 and 40 whatever the stats (not a GHOST for SONIC BOOM; ENDURE and
    /// FALSE SWIPE's "1 HP left" through adjustsetdamage). SAFEGUARD covers the user's side for five turns with its
    /// line, or fails when it is up.
    #[test]
    fn set_damage_and_safeguard() {
        let (d, all) = data();
        for m in ["MOVE_SONIC_BOOM", "MOVE_DRAGON_RAGE", "MOVE_SAFEGUARD"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let hit = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 60, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 10, &["MOVE_GROWL"], &all);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            (999 - b.mons[1].hp, b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>())
        };
        assert_eq!(hit("MOVE_SONIC_BOOM", &|_| {}).0, 20);
        assert_eq!(hit("MOVE_DRAGON_RAGE", &|_| {}).0, 40);
        assert_eq!(hit("MOVE_SONIC_BOOM", &|b| b.mons[1].types = [7, 7]).0, 0);
        let (dealt, log) = hit("MOVE_DRAGON_RAGE", &|b| {
            b.mons[1].hp = 30;
            b.endured[1] = true;
        });
        assert_eq!((dealt, log.last().map(String::as_str)), (999 - 1, Some("Foe PIDGEY ENDURED the hit!")));
        // SAFEGUARD.
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_SAFEGUARD"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.safeguard_turns[0], 5);
        assert_eq!(b.log.last().map(|l| l.replace('\n', " ")), Some("Ally's party is covered by a veil!".to_string()));
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.last().map(String::as_str), Some("But it failed!"));
    }

    /// M3: HIDDEN POWER's power and type from the IVs (all 31: DARK at 70; all 30: FIGHTING at 70); BELLY DRUM to
    /// +6 for half the most HP, failing at half or below; HAZE resets everyone's stages; FAKE OUT works on the
    /// user's first turn only. A switch by choice starts isFirstTurn one higher (Battle::switch_in).
    #[test]
    fn hidden_power_belly_drum_haze_and_fake_out() {
        let (d, all) = data();
        for m in ["MOVE_HIDDEN_POWER", "MOVE_BELLY_DRUM", "MOVE_HAZE", "MOVE_FAKE_OUT"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let go = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 4);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 40, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log = b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
            (b, log)
        };
        // All IVs 31: DARK, super effective on a PSYCHIC target; all 30: FIGHTING, super effective on NORMAL.
        let (_, log) = go("MOVE_HIDDEN_POWER", &|b| {
            b.mons[0].ivs = [31; 6];
            b.mons[1].types = [14, 14];
        });
        assert!(log.contains(&"It's super effective!".to_string()), "{log:?}");
        let (_, log) = go("MOVE_HIDDEN_POWER", &|b| {
            b.mons[0].ivs = [30; 6];
            b.mons[1].types = [0, 0];
        });
        assert!(log.contains(&"It's super effective!".to_string()), "{log:?}");
        let (b, _) = go("MOVE_HIDDEN_POWER", &|b| {
            b.mons[0].ivs = [30; 6];
            b.mons[1].types = [7, 7];
        });
        assert_eq!(b.mons[1].hp, 999, "FIGHTING does not affect a GHOST");
        // BELLY DRUM.
        let (b, log) = go("MOVE_BELLY_DRUM", &|b| {
            b.mons[0].stats[0] = 100;
            b.mons[0].hp = 51;
        });
        assert_eq!((b.mons[0].stages[0], b.mons[0].hp), (12, 1));
        assert_eq!(log.last().map(String::as_str), Some("BULBASAUR cut its own HP and maximized ATTACK!"));
        let (b, log) = go("MOVE_BELLY_DRUM", &|b| {
            b.mons[0].stats[0] = 100;
            b.mons[0].hp = 50;
        });
        assert_eq!((b.mons[0].stages[0], b.mons[0].hp, log.last().map(String::as_str)), (6, 50, Some("But it failed!")));
        // HAZE.
        let (b, log) = go("MOVE_HAZE", &|b| {
            b.mons[0].stages = [8, 4, 6, 6, 12, 6, 6];
            b.mons[1].stages = [0, 12, 3, 6, 6, 9, 2];
        });
        assert_eq!((b.mons[0].stages, b.mons[1].stages), ([6; 7], [6; 7]));
        assert_eq!(log.last().map(String::as_str), Some("All stat changes were eliminated!"));
        // FAKE OUT: on the first turn it flinches the foe (who moves later), after it fails.
        let mut b = Battle::new(&d, 4);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 40, &["MOVE_FAKE_OUT"], &all);
        b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
        b.mons[1].stats[0] = 999;
        b.mons[1].hp = 999;
        b.first_turn = [1, 1, 1, 1];
        run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
        assert!(b.mons[1].hp < 999 && b.mons[1].status2 & (1 << 3) != 0, "{:?}", b.log);
        b.first_turn = [0, 0, 0, 0];
        b.log.clear();
        run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
        assert_eq!(b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>(), vec!["BULBASAUR used FAKE OUT!", "But it failed!"]);
        // send_in between turns: 2; a switch by choice mid-turn: 3.
        let next = mon(&d, "Ivysaur", 30, &["MOVE_TACKLE"], &all);
        b.send_in(&d, 0, next.clone()).unwrap();
        assert_eq!(b.first_turn[0], 2);
        b.switch_in(&d, 0, next).unwrap();
        assert_eq!(b.first_turn[0], 3);
    }

    /// M3 (Fable's review of part 29): isFirstTurn as FireRed reads it, in whole turns with the engine on. A lead
    /// uses FAKE OUT on turn 1 and gets SPEED BOOST at its end; one switched in by choice gets no SPEED BOOST at
    /// the end of the turn it came in, can use FAKE OUT on its first own turn but not its second; one sent in
    /// after a faint (between turns) behaves like a lead.
    #[test]
    fn first_turn_for_a_lead_a_switch_and_a_replacement() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        let flinched = |b: &Battle| b.log.iter().any(|l| l.contains("flinched"));
        let failed = |b: &Battle| b.log.iter().any(|l| l == "But it failed!");
        let fresh = |d: &battle::Data| {
            let mut m = mon(d, "Ivysaur", 30, &["MOVE_FAKE_OUT", "MOVE_GROWL"], &all);
            m.ability = 3; // SPEED BOOST
            m.stats[3] = 999;
            m
        };
        // The lead.
        let (mut b, d2) = engine_battle(&d, &all, 3, &["MOVE_FAKE_OUT", "MOVE_GROWL"], &["MOVE_GROWL"]);
        b.mons[0].ability = 3;
        b.mons[1].stats[0] = 999;
        b.mons[1].hp = 999;
        b.play(&d2, 0).unwrap();
        assert!(flinched(&b) && b.mons[0].stages[2] == 7, "{:?}", b.log);
        b.play(&d2, 0).unwrap();
        assert!(failed(&b), "{:?}", b.log);
        // A switch by choice: the switch's turn has no SPEED BOOST; then FAKE OUT works once.
        b.switch_in(&d2, 0, fresh(&d2)).unwrap();
        b.enemy_turn(&d2).unwrap();
        assert_eq!(b.mons[0].stages[2], 6, "no SPEED BOOST on the turn it came in: {:?}", b.log);
        b.play(&d2, 0).unwrap();
        assert!(flinched(&b) && b.mons[0].stages[2] == 7, "{:?}", b.log);
        b.play(&d2, 0).unwrap();
        assert!(failed(&b), "{:?}", b.log);
        // Sent in after a faint, between turns: like a lead.
        b.send_in(&d2, 0, fresh(&d2)).unwrap();
        b.play(&d2, 0).unwrap();
        assert!(flinched(&b) && b.mons[0].stages[2] == 7, "{:?}", b.log);
        b.play(&d2, 0).unwrap();
        assert!(failed(&b), "{:?}", b.log);
    }

    /// M3: INGRAIN roots the user with its line ("But it failed!" when rooted); each end of turn a rooted, hurt
    /// Pokémon gets a sixteenth back (at least 1) with "absorbed nutrients", before the end-of-turn abilities; a
    /// rooted one cannot be switched out or run away.
    #[test]
    fn ingrain_roots_and_heals() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_INGRAIN"));
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.is_wild = true;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_INGRAIN"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        b.chosen_move = [Some("MOVE_INGRAIN".into()), Some("MOVE_GROWL".into()), None, None];
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.last().map(|l| l.replace('\n', " ")), Some("BULBASAUR planted its roots!".to_string()));
        assert_ne!(b.mons[0].status3 & STATUS3_ROOTED, 0);
        b.log.clear();
        run_move(&mut b, &all, 0, 0).unwrap();
        assert_eq!(b.log.last().map(String::as_str), Some("But it failed!"));
        // The end of the turn: a sixteenth back; none at full HP.
        b.mons[0].stats[0] = 100;
        b.mons[0].hp = 50;
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert_eq!(b.mons[0].hp, 56);
        assert!(b.log.iter().any(|l| l.replace('\n', " ") == "BULBASAUR absorbed nutrients with its roots!"), "{:?}", b.log);
        b.mons[0].hp = 100;
        b.log.clear();
        end_of_turn(&mut b, &all).unwrap();
        assert!(b.log.is_empty(), "{:?}", b.log);
        // Rooted: no switch, no escape.
        assert!(b.switch_blocked().is_some_and(|l| l.contains("can't be switched out")));
    }

    /// M3: COUNTER, MIRROR COAT and REVENGE, in whole turns with the engine on (all move last by priority).
    /// COUNTER sends back twice the HP a physical hit took this turn, MIRROR COAT a special one; each fails
    /// against the other kind or with no hit. REVENGE hits twice as hard after being hit by the target.
    #[test]
    fn counter_mirror_coat_and_revenge() {
        let (d, all) = data();
        for m in ["MOVE_COUNTER", "MOVE_MIRROR_COAT", "MOVE_REVENGE"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let _ = DATA.set(Some(all.clone()));
        // The first seed on which nothing misses (both moves' accuracy draws).
        let turn = |mine: &str, theirs: &str| {
            (1..50)
                .map(|seed| {
                    let (mut b, d2) = engine_battle(&d, &all, seed, &[mine], &[theirs]);
                    b.mons[0].stats[0] = 999;
                    b.mons[0].hp = 999;
                    b.mons[1].stats[0] = 999;
                    b.mons[1].hp = 999;
                    b.mons[1].types = [0, 0];
                    b.play(&d2, 0).unwrap();
                    (999 - b.mons[0].hp, 999 - b.mons[1].hp, b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>())
                })
                .find(|(_, _, log)| !log.iter().any(|l| l.ends_with("missed!")))
                .unwrap()
        };
        let (taken, dealt, log) = turn("MOVE_COUNTER", "MOVE_TACKLE");
        assert!(taken > 0 && dealt == taken * 2, "{taken} {dealt} {log:?}");
        assert!(log[0].starts_with("Foe PIDGEY used"), "COUNTER moves last: {log:?}");
        let (taken, dealt, log) = turn("MOVE_COUNTER", "MOVE_EMBER");
        assert!(taken > 0 && dealt == 0 && log.last().map(String::as_str) == Some("But it failed!"), "{log:?}");
        let (taken, dealt, log) = turn("MOVE_MIRROR_COAT", "MOVE_EMBER");
        assert!(taken > 0 && dealt == taken * 2, "{taken} {dealt} {log:?}");
        let (_, dealt, log) = turn("MOVE_MIRROR_COAT", "MOVE_GROWL");
        assert!(dealt == 0 && log.last().map(String::as_str) == Some("But it failed!"), "{log:?}");
        // REVENGE: the same draws, hit first or not.
        let (_, hit, _) = turn("MOVE_REVENGE", "MOVE_TACKLE");
        let (_, not_hit, _) = turn("MOVE_REVENGE", "MOVE_SPLASH");
        assert!(hit > not_hit * 3 / 2, "{hit} {not_hit}");
    }

    /// M3 (Fable's review of part 29): HIDDEN POWER with uneven IVs, so a wrong order of the six would show. Type:
    /// 31, 30, 31, 30, 31, 30 give typeBits 21, 15 x 21 / 63 + 1 = 6, BUG (SPEED and SP. ATK swapped would give
    /// GROUND). Power: only SP. DEF's second bit gives 50, only HP's gives 30; in a battle the damage follows.
    #[test]
    fn hidden_power_reads_the_ivs_in_order() {
        let (d, all) = data();
        assert_eq!(hidden_power([31, 30, 31, 30, 31, 30]), (70, 6));
        assert_eq!(hidden_power([31, 30, 31, 31, 30, 30]).1, 4, "SPEED and SP. ATK swapped: GROUND");
        assert_eq!(hidden_power([0, 0, 0, 0, 0, 2]), (50, 1));
        assert_eq!(hidden_power([2, 0, 0, 0, 0, 0]), (30, 1));
        let dealt = |ivs: [u16; 6]| {
            let mut b = Battle::new(&d, 8);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 50, &["MOVE_HIDDEN_POWER"], &all);
            b.mons[1] = mon(&d, "Pidgey", 50, &["MOVE_GROWL"], &all);
            b.mons[1].types = [11, 11];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.mons[0].ivs = ivs;
            run_move(&mut b, &all, 0, 0).unwrap();
            999 - b.mons[1].hp
        };
        // Both FIGHTING (neutral on WATER), same draws: the damage goes as the power, 50 against 30.
        let (fifty, thirty) = (dealt([0, 0, 0, 0, 0, 2]), dealt([2, 0, 0, 0, 0, 0]));
        assert!(fifty * 3 > thirty * 4 && fifty * 3 < thirty * 6, "{fifty} {thirty}");
    }

    /// M3 (Fable, part 31): under the split a hit is recorded for COUNTER and MIRROR COAT by its category, without
    /// it by its type (RULES-modern-mechanics.md section 3). VINE WHIP: physical by category, special by its GRASS
    /// type. COUNTER and MIRROR COAT take their own category from Modern's table since MB-1, so under the split
    /// they are the engine's; the record is checked directly.
    #[test]
    fn hits_are_recorded_by_the_split() {
        let (d, all) = data();
        assert!(claims(&all, "MOVE_COUNTER", true) && claims(&all, "MOVE_MIRROR_COAT", true));
        let recorded = |split: bool| {
            (1..50)
                .map(|seed| {
                    let mut b = Battle::new(&d, seed);
                    b.flags = 3;
                    b.split = split;
                    b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_GROWL"], &all);
                    b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_VINE_WHIP"], &all);
                    b.mons[0].stats[0] = 999;
                    b.mons[0].hp = 999;
                    run_move(&mut b, &all, 1, 0).unwrap();
                    (b.physical_dmg[0], b.special_dmg[0], b.physical_by[0], b.special_by[0])
                })
                .find(|t| t.0 + t.1 > 0)
                .unwrap()
        };
        let (phys, spec, by, _) = recorded(true);
        assert!(phys > 0 && spec == 0 && by == 1, "split: VINE WHIP is physical");
        let (phys, spec, _, by) = recorded(false);
        assert!(phys == 0 && spec > 0 && by == 1, "no split: GRASS is special");
    }

    /// M3: PSYWAVE deals level x (50 to 150 in tens) / 100, redrawing above 10; PRESENT hits at 40, 80 or 120 (in
    /// 102, 76, 26 out of 256) or heals the target a quarter (52 in 256; "HP is full!" at full); SUPERPOWER lowers
    /// the user's ATTACK and DEFENSE after its hit.
    #[test]
    fn psywave_present_and_superpower() {
        let (d, all) = data();
        for m in ["MOVE_PSYWAVE", "MOVE_PRESENT", "MOVE_SUPERPOWER"] {
            assert!(runs_today(&all, m), "{m}");
        }
        let go = |m: &str, seed: u32, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 40, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 500;
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log = b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
            (b, log)
        };
        let mut seen = std::collections::BTreeSet::new();
        for seed in 1..200 {
            let (b, _) = go("MOVE_PSYWAVE", seed, &|_| {});
            let dealt = 500 - b.mons[1].hp;
            if dealt > 0 {
                assert!((0..=10).any(|k| dealt == 40 * (50 + 10 * k) / 100), "{dealt}");
                seen.insert(dealt);
            }
        }
        // 40 x (50, 60, ... 150) / 100: 20, 24, 28, ... 60, eleven values.
        assert_eq!(seen.len(), 11, "{seen:?}");
        let (mut hits, mut heals, mut full) = (0, 0, 0);
        for seed in 1..400 {
            let (b, log) = go("MOVE_PRESENT", seed, &|_| {});
            if b.mons[1].hp > 500 {
                heals += 1;
                assert_eq!(b.mons[1].hp, 500 + 999 / 4, "{log:?}");
                assert!(log.contains(&"Foe PIDGEY regained health!".to_string()), "{log:?}");
            } else if b.mons[1].hp < 500 {
                hits += 1;
            }
            let (_, log) = go("MOVE_PRESENT", seed, &|b| b.mons[1].hp = 999);
            if log.last().is_some_and(|l| l.ends_with("HP is full!")) {
                full += 1;
            }
        }
        assert!(heals > 40 && heals < 120 && hits > 250 && full > 40, "{heals} {hits} {full}");
        // The three powers: no critical hit against BATTLE ARMOR, so each hit is 85 to 100 % of 40, 80 or 120's
        // damage: bands at about 1, 2 and 3 times the smallest, in 102, 76 and 26 out of 204.
        let mut dealt: Vec<u16> = (1..600)
            .filter_map(|seed| {
                let (b, _) = go("MOVE_PRESENT", seed, &|b| b.mons[1].ability = 4);
                (b.mons[1].hp < 500).then(|| 500 - b.mons[1].hp)
            })
            .collect();
        dealt.sort();
        let least = u32::from(dealt[0]);
        let band = |lo: u32, hi: u32| dealt.iter().filter(|&&x| u32::from(x) * 10 >= lo * least && u32::from(x) * 10 < hi * least).count();
        let (one, two, three) = (band(10, 15), band(15, 27), band(27, 40));
        let n = dealt.len();
        assert_eq!(one + two + three, n, "{dealt:?}");
        assert!(one * 100 > n * 38 && two * 100 > n * 26 && three * 100 > n * 6 && three * 100 < n * 22, "{one} {two} {three}");
        // SUPERPOWER.
        for seed in 1..10 {
            let (b, log) = go("MOVE_SUPERPOWER", seed, &|_| {});
            if b.mons[1].hp < 500 {
                assert_eq!((b.mons[0].stages[0], b.mons[0].stages[1]), (5, 5), "{log:?}");
            }
        }
    }

    /// D-223 with D-303 MB-1: under the split the category comes from Modern's table. FIRE PUNCH (no D-111 row,
    /// FIRE so special by type in FireRed) is physical there and the engine's; BITE likewise. A move the table
    /// lacks is not the engine's, and the engine's own path stops on it by name rather than play it as special.
    #[test]
    fn under_the_split_the_category_is_modern_s() {
        let (d, all) = data();
        for m in ["MOVE_FIRE_PUNCH", "MOVE_BITE", "MOVE_TACKLE"] {
            assert_eq!(battle::category(m), Some(battle::Category::Physical), "{m}");
            assert!(runs_today(&all, m) && claims(&all, m, true) && claims(&all, m, false), "{m}");
        }
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.split = true;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_FIRE_PUNCH"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        let mv = move_of(&all, "MOVE_FIRE_PUNCH").unwrap();
        assert_eq!(physical(&b, &new_run(0, 0, "MOVE_FIRE_PUNCH".into(), mv.clone(), false)), Ok(true));
        b.split = false;
        assert_eq!(physical(&b, &new_run(0, 0, "MOVE_FIRE_PUNCH".into(), mv.clone(), false)), Ok(false));
        // A move with no category in the table: under the split, a stop that names it.
        b.split = true;
        let none = battle::Move { category: None, ..mv };
        let err = physical(&b, &new_run(0, 0, "MOVE_UNLISTED".into(), none, false)).unwrap_err();
        assert!(err.contains("MOVE_UNLISTED") && err.contains("D-223"), "{err}");
    }

    /// MB-7 (D-303, EM-15; D-312 ruling): FAIRY is type 18 under Modern only. A FireRed-original battle never meets it:
    /// not in FireRed's chart, on a kind, on a move or on STRUGGLE. With Modern's table: CLEFAIRY FAIRY, JIGGLYPUFF
    /// NORMAL and FAIRY, CHARM FAIRY; DRAGON does nothing to FAIRY, STEEL and POISON hit it twice as hard, BUG, DARK
    /// and FIGHTING half; DARK and GHOST no longer halved by STEEL; NORMAL and FIGHTING against GHOST still after the
    /// FORESIGHT separator.
    #[test]
    fn fairy_is_modern_s_alone() {
        let (d, all) = data();
        let fire = type_table(&all).unwrap();
        assert!(fire.iter().all(|&(a, t, _)| a != 18 && t != 18), "FireRed's chart");
        assert!(all.moves.values().all(|m| m.kind != "TYPE_FAIRY"), "FireRed's moves");
        assert!(d.species.iter().all(|s| !s.types.contains(&18)), "FireRed's kinds");
        assert!(d.moves.values().chain(d.struggle.iter()).all(|m| m.move_type != 18), "the battle's moves");
        let modern = all.with_modern_numbers().unwrap();
        let dm = d.with_modern_numbers().unwrap();
        let kind = |n: &str| dm.species.iter().find(|s| s.name == n).unwrap().types;
        assert_eq!(kind("Clefairy"), [18, 18]);
        assert_eq!(kind("Jigglypuff"), [0, 18]);
        assert_eq!(kind("Pikachu"), [13, 13]);
        assert_eq!(move_of(&modern, "MOVE_CHARM").unwrap().move_type, 18);
        let chart = type_table(&modern).unwrap();
        let mul = |a: u8, t: u8| chart.iter().find(|&&(x, y, _)| x == a && y == t).map_or(10, |&(_, _, m)| m);
        assert_eq!((mul(16, 18), mul(8, 18), mul(3, 18)), (0, 20, 20));
        assert_eq!((mul(6, 18), mul(17, 18), mul(1, 18)), (5, 5, 5));
        assert_eq!((mul(17, 8), mul(7, 8)), (10, 10));
        let sep = chart.iter().position(|&(a, _, _)| a == FORESIGHT).unwrap();
        assert!(chart[sep + 1..].iter().all(|&(a, t, m)| t == 7 && m == 0 && (a == 0 || a == 1)), "{:?}", &chart[sep..]);
    }

    /// MB-6 (D-303): sleep's count. FireRed's (Random() & 3) + 2 starts it at 2 to 5; with Modern's status rules 2 to
    /// 4 (Showdown random(2, 5): 1 to 3 turns asleep). SLEEP POWDER over 300 seeds each way.
    #[test]
    fn modern_sleep_lasts_one_to_three_turns() {
        let (d, all) = data();
        let _ = DATA.set(Some(all.clone()));
        for modern in [false, true] {
            let mut seen = std::collections::BTreeSet::new();
            for seed in 1..300 {
                let (mut b, _) = engine_battle(&d, &all, seed, &["MOVE_SLEEP_POWDER"], &["MOVE_SPLASH"]);
                b.modern_status = modern;
                run_move(&mut b, &all, 0, 0).unwrap();
                let count = b.mons[1].status & 7;
                if count != 0 {
                    seen.insert(count);
                }
            }
            let want: Vec<u32> = if modern { vec![2, 3, 4] } else { vec![2, 3, 4, 5] };
            assert_eq!(seen.into_iter().collect::<Vec<_>>(), want, "modern {modern}");
        }
    }

    /// MB-5 (D-303): recoil and drain rounded as the newest games round. TAKE DOWN's quarter of what the hit took,
    /// from the simulator's generation 9 (RATTATA into PIDGEY; harness takedown high, low, crit): 78 -> 20, 66 -> 17,
    /// 115 -> 29, where FireRed's rounding down gives 19, 16, 28; DOUBLE-EDGE 33/100; STRUGGLE a quarter of the most HP
    /// (105 -> 26, harness mb2-struggle); half of what was drained, a half up; at least 1.
    #[test]
    fn modern_recoil_and_drain_round_to_the_nearest() {
        for (dealt, want, firered) in [(78, 20, 19), (66, 17, 16), (115, 29, 28)] {
            assert_eq!(recoil_share("MOVE_TAKE_DOWN", 14, dealt, 105), want);
            assert_eq!(i64::from(dealt / 4), firered);
        }
        assert_eq!(recoil_share("MOVE_DOUBLE_EDGE", 38, 100, 105), 33);
        assert_eq!(recoil_share("MOVE_DOUBLE_EDGE", 38, 50, 105), 17, "16.5 rounds up");
        assert_eq!(recoil_share(battle::STRUGGLE, 14, 3, 105), 26, "STRUGGLE: a quarter of the most HP, not of the hit");
        assert_eq!(recoil_share("MOVE_TAKE_DOWN", 14, 1, 105), 1, "at least 1");
        assert_eq!(round_share(13, 1, 2), 7, "drain: 6.5 rounds up");
        assert_eq!(round_share(12, 1, 2), 6);
    }

    /// MB-4 (D-303): a critical hit's chance by stage. With Modern's critical hits the same stages (FOCUS ENERGY two, a
    /// high-critical move one) take 1/24, 1/8, 1/2 and always (stage 3 and up, FOCUS ENERGY with SLASH); FireRed's
    /// stay 1/16, 1/8, 1/4, 1/3. For 500 seeds each, critcalc says critical exactly when the draw is a multiple of
    /// the stage's chance.
    #[test]
    fn critical_chances_by_stage() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Bulbasaur", 30, &["MOVE_TACKLE"], &all);
        b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        // (Modern's critical hits, FOCUS ENERGY, the move, its chance)
        for (modern, focus, id, chance) in [
            (false, false, "MOVE_TACKLE", 16),
            (false, false, "MOVE_SLASH", 8),
            (false, true, "MOVE_TACKLE", 4),
            (false, true, "MOVE_SLASH", 3),
            (true, false, "MOVE_TACKLE", 24),
            (true, false, "MOVE_SLASH", 8),
            (true, true, "MOVE_TACKLE", 2),
            (true, true, "MOVE_SLASH", 1),
        ] {
            b.modern_crit = modern;
            b.mons[0].status2 = if focus { 1 << 20 } else { 0 };
            let r = new_run(0, 0, id.into(), move_of(&all, id).unwrap(), false);
            let mut crits = 0;
            for seed in 0..500 {
                b.rng = battle::Rng { state: seed, calls: 0 };
                let drawn = b.rng.clone().next();
                let crit = critcalc(&mut b, &r, 0);
                assert_eq!(crit, drawn % chance == 0, "{id} modern {modern} focus {focus} seed {seed}");
                crits += usize::from(crit);
            }
            if chance == 1 {
                assert_eq!(crits, 500, "always at stage 3");
            }
        }
    }

    /// MB-2 (D-303) gate: with Modern's table on, the numbers the engine plays every FireRed move with (move_of:
    /// power, accuracy, PP, type; the data's priority) equal data/modern.json's, read here from the file and not
    /// through the game's reader; a null accuracy is FireRed's 0 (no draw). The battle data's moves, STRUGGLE and
    /// kinds' base stats too. THUNDER WAVE (accuracy 100 -> 90) and CURSE (??? -> GHOST) are named.
    #[test]
    fn modern_numbers_equal_the_table() {
        let (d, all) = data();
        let table: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::game_data("modern.json")).unwrap()).unwrap();
        let modern = all.with_modern_numbers().unwrap();
        // A type with no number yet (FAIRY's placeholder, D-308 1) is the move's FireRed type until MB-7.
        let want = |id: &str| {
            let m = &table["moves"][id];
            let fire = move_of(&all, id).unwrap().move_type;
            // A move whose power its effect works out keeps FireRed's when the table has none (MB-8).
            let fire_power = move_of(&all, id).unwrap().power;
            let power = m["power"].as_u64().unwrap() as u16;
            (if power == 0 && fire_power != 0 { fire_power } else { power }, m["accuracy"].as_u64().unwrap_or(0) as u16, m["pp"].as_u64().unwrap() as u8, m["type"].as_u64().map_or(fire, |t| t as u8), m["priority"].as_i64().unwrap() as i32)
        };
        // Only FAIRY's placeholder may lack a type number: anything else would be the importer dropping a real type
        // (Workhorse's review of 6509d24).
        let untyped: Vec<&String> = table["moves"].as_object().unwrap().iter().filter(|(_, m)| m["type"].as_u64().is_none()).map(|(id, _)| id).collect();
        for id in &untyped {
            assert_eq!(table["moves"][id.as_str()]["type_name"], "FAIRY", "{id} has no type number and is not FAIRY");
        }
        let mut differ = Vec::new();
        let mut checked = 0;
        for id in all.moves.keys().filter(|id| *id != "MOVE_NONE") {
            let mv = move_of(&modern, id).unwrap();
            let got = (mv.power, mv.accuracy, mv.pp, mv.move_type, modern.moves[id].priority);
            if got != want(id) {
                differ.push(format!("{id}: {got:?} vs {:?}", want(id)));
            }
            checked += 1;
        }
        assert!(differ.is_empty() && checked == 354, "{checked} checked; {differ:?}");
        assert_eq!(move_of(&modern, "MOVE_THUNDER_WAVE").unwrap().accuracy, 90);
        assert_eq!(move_of(&all, "MOVE_THUNDER_WAVE").unwrap().accuracy, 100);
        assert_eq!(modern.moves["MOVE_CURSE"].kind, "TYPE_GHOST");
        assert_eq!(modern.moves["MOVE_ROAR"].accuracy, 0);
        // The shipped path's table and the kinds.
        let dm = d.with_modern_numbers().unwrap();
        let struggle = dm.struggle.clone().expect("STRUGGLE");
        for (id, mv) in dm.moves.iter().map(|(id, mv)| (id.as_str(), mv)).chain([(battle::STRUGGLE, &struggle)]) {
            let w = want(id);
            assert_eq!((mv.power, mv.accuracy, mv.pp, mv.move_type), (w.0, w.1, w.2, w.3), "{id}");
        }
        for s in dm.species.iter().filter(|s| s.label.is_none()) {
            let b: Vec<u16> = table["species"][format!("SPECIES_{}", s.name.to_ascii_uppercase())]["base_stats"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u16).collect();
            assert_eq!(s.base.to_vec(), b, "{}", s.name);
        }
        assert!(dm.species.iter().zip(&d.species).any(|(m, f)| m.base != f.base), "some kind's stats changed (e.g. PIDGEOT's SPEED)");
    }

    /// BL-3115 (MB-1): under the split SPLASH (Status in Modern's table) is the engine's, and a whole turn of it
    /// plays FireRed's BattleScript_EffectSplash line, "But nothing happened!" (battle_scripts_1.s 1168,
    /// STRINGID_BUTNOTHINGHAPPENED), with the split on or off and the engine on or off. Before the fix every turn
    /// with SPLASH under the split stopped with "Unsupported move effect".
    #[test]
    fn splash_plays_under_the_split_on_both_paths() {
        let (d, all) = data();
        assert!(runs_today(&all, "MOVE_SPLASH") && battle::category("MOVE_SPLASH") == Some(battle::Category::Status));
        assert!(claims(&all, "MOVE_SPLASH", true) && claims(&all, "MOVE_SPLASH", false));
        let _ = DATA.set(Some(all.clone()));
        for engine in [true] {
            for split in [true, false] {
                let (mut b, d2) = engine_battle(&d, &all, 1, &["MOVE_SPLASH"], &["MOVE_GROWL"]);
                b.split = split;
                let foe_hp = b.mons[1].hp;
                b.play(&d2, 0).unwrap_or_else(|e| panic!("engine {engine} split {split}: {e}"));
                let log: Vec<String> = b.log.iter().map(|l| l.replace('\n', " ")).collect();
                let used = log.iter().position(|l| l.contains("used SPLASH!")).unwrap_or_else(|| panic!("{log:?}"));
                assert_eq!(log.get(used + 1).map(String::as_str), Some("But nothing happened!"), "engine {engine} split {split}: {log:?}");
                assert_eq!(b.mons[1].hp, foe_hp);
            }
        }
    }

    /// M3 (D-225): the last three of the 52 released moves. LOW KICK's power by the target kind's weight (PIDGEY,
    /// 1.8 kg: 20); RAPID SPIN frees its user from a wrap or LEECH SEED after its hit, with their lines; TELEPORT
    /// leaves a wild battle ("fled from battle!"), fails in a trainer battle or when the user is held, and names
    /// the foe's trapping ability.
    #[test]
    fn low_kick_rapid_spin_and_teleport() {
        let (d, all) = data();
        for m in ["MOVE_LOW_KICK", "MOVE_RAPID_SPIN", "MOVE_TELEPORT"] {
            assert!(runs_today(&all, m) && claims(&all, m, true), "{m}");
        }
        assert_eq!(
            [0, 99, 100, 249, 250, 499, 500, 999, 1000, 1999, 2000, 4600].map(low_kick_power),
            [20, 20, 40, 40, 60, 60, 80, 80, 100, 100, 120, 120]
        );
        let pidgey = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        assert_eq!(species_of(&all, &pidgey).and_then(|s| s.get("weight")?.as_u64()), Some(18));
        let go = |m: &str, prep: &dyn Fn(&mut Battle)| {
            let mut b = Battle::new(&d, 5);
            b.flags = 3;
            b.is_wild = true;
            b.mons[0] = mon(&d, "Bulbasaur", 30, &[m], &all);
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            prep(&mut b);
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let log = b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>();
            (b, log)
        };
        let (b, log) = go("MOVE_LOW_KICK", &|_| {});
        assert!(b.mons[1].hp < 999, "{log:?}");
        // RAPID SPIN.
        let (b, log) = go("MOVE_RAPID_SPIN", &|b| {
            b.mons[0].status2 |= 3 << 13;
            b.wrapped_move[0] = Some("MOVE_WRAP".into());
        });
        assert_eq!(b.mons[0].status2 & (0b111 << 13), 0);
        assert_eq!(log.last().map(String::as_str), Some("BULBASAUR got free of Wild PIDGEY's WRAP!"), "{log:?}");
        let (b, log) = go("MOVE_RAPID_SPIN", &|b| b.mons[0].status3 |= (1 << 2) | 1);
        assert_eq!(b.mons[0].status3 & 0b111, 0);
        assert_eq!(log.last().map(String::as_str), Some("BULBASAUR shed LEECH SEED!"), "{log:?}");
        // Wrapped and seeded at once: freed of both, the wrap first (the command runs again after each line).
        let (b, log) = go("MOVE_RAPID_SPIN", &|b| {
            b.mons[0].status2 |= 3 << 13;
            b.wrapped_move[0] = Some("MOVE_WRAP".into());
            b.mons[0].status3 |= (1 << 2) | 1;
        });
        assert_eq!((b.mons[0].status2 & (0b111 << 13), b.mons[0].status3 & 0b111), (0, 0));
        assert_eq!(log[log.len() - 2..], ["BULBASAUR got free of Wild PIDGEY's WRAP!", "BULBASAUR shed LEECH SEED!"], "{log:?}");
        // TELEPORT.
        let (b, log) = go("MOVE_TELEPORT", &|_| {});
        assert!(b.fled && b.winner == Some(2), "{log:?}");
        assert_eq!(log, vec!["BULBASAUR used TELEPORT!", "BULBASAUR fled from battle!"]);
        let (b, log) = go("MOVE_TELEPORT", &|b| b.is_wild = false);
        assert!(!b.fled && log.last().map(String::as_str) == Some("But it failed!"), "{log:?}");
        let (b, log) = go("MOVE_TELEPORT", &|b| b.mons[0].status3 |= STATUS3_ROOTED);
        assert!(!b.fled && log.last().map(String::as_str) == Some("But it failed!"), "{log:?}");
        let (b, log) = go("MOVE_TELEPORT", &|b| b.mons[1].ability = 23);
        assert!(!b.fled && log.last().map(String::as_str) == Some("Wild PIDGEY's SHADOW TAG made it ineffective!"), "{log:?}");
        let (b, _) = go("MOVE_TELEPORT", &|b| {
            b.mons[1].ability = 23;
            b.mons[0].always_run = true;
        });
        assert!(b.fled, "RUN AWAY or SMOKE BALL first");
    }

    /// S-8: the badges under FireRed's rules (pokemon.c 2440-2447, battle_main.c 3442-3471): BOULDERBADGE makes the
    /// player's TACKLE stronger, SOULBADGE what the player takes weaker, THUNDERBADGE the player's speed 1.1 times; a
    /// foe gets none; the badges are the ones the field gives the battle (BADGE STAT BOOSTS: none given in today's games' rules).
    #[test]
    fn the_badges_boost_the_player_s_side_under_firered_s_rules() {
        let (d, fire) = data();
        let hit = |actor: usize, badges: u8, modern: bool| {
            let mut b = Battle::new(&d, 7);
            b.flags = 3;
            b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &fire);
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &fire);
            for m in &mut b.mons {
                (m.stats[0], m.hp) = (999, 999);
            }
            b.set_badges(badges);
            b.modern_formula = modern;
            battle::tell(serde_json::Map::from_iter([
                ("hit".to_string(), serde_json::json!(true)),
                ("crit".to_string(), serde_json::json!(false)),
                ("damage".to_string(), serde_json::json!("high")),
                ("secondary".to_string(), serde_json::json!(false)),
            ]));
            run_move(&mut b, &fire, actor, 0).unwrap();
            let _ = battle::untell();
            999 - b.mons[actor ^ 1].hp
        };
        let plain = hit(0, 0, false);
        assert!(hit(0, 1, false) > plain, "BOULDERBADGE: the player's ATTACK");
        assert!(hit(1, 1 << 4, false) < hit(1, 0, false), "SOULBADGE: the player's DEFENSE");
        assert_eq!(hit(1, 1, false), hit(1, 0, false), "the foe's ATTACK is not the player's");
        assert_eq!(hit(0, 0, true), plain, "no badges given: none");
        assert!(hit(0, 1, true) > hit(0, 0, true), "the badges given count, as the field decides");
        let mut m = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &fire);
        m.stats[3] = 100;
        let plain = battle::weather_speed(&m, 0, false);
        m.badges = 1 << 2;
        assert_eq!((battle::weather_speed(&m, 0, false), battle::weather_speed(&m, 0, true)), (plain * 110 / 100, plain * 110 / 100));
    }

    /// D-222: the abilities still to build whole, most kinds first (run with --nocapture to read it); the gate leaves
    /// a battle with one of them in it to today's rules. The released kinds' 27 first (D-225).
    #[test]
    fn what_keeps_abilities_off_the_engine() {
        let (d, all) = data();
        let released: std::collections::BTreeSet<String> = d
            .species
            .iter()
            .flat_map(|s| all.species.get(&format!("SPECIES_{}", s.name.to_uppercase().replace(['\'', '.'], "").replace([' ', '-'], "_"))))
            .flat_map(|s| s["abilities"].as_array().cloned().unwrap_or_default())
            .filter_map(|a| a.as_str().map(str::to_string))
            .filter(|a| a != "ABILITY_NONE")
            .collect();
        let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
        for s in all.species.values() {
            for a in s["abilities"].as_array().into_iter().flatten().filter_map(|a| a.as_str()) {
                *kinds.entry(a.to_string()).or_default() += 1;
            }
        }
        // An added ability has its number from Modern's table (the battle data holds them under MODERN BATTLES only).
        let number = |name: &str| {
            all.abilities.iter().position(|a| a == name).or_else(|| {
                let table = battle::modern_table()["added_abilities"].as_object()?;
                table.values().find(|a| format!("ABILITY_{}", a["name"].as_str().unwrap_or("").to_uppercase().replace([' ', '-'], "_")) == name)?["num"].as_u64().map(|n| n as usize)
            })
        };
        let built = |name: &str| number(name).is_some_and(|i| ABILITIES_WHOLE.iter().any(|(id, _)| usize::from(*id) == i));
        let mut left: Vec<_> = kinds.iter().filter(|(a, _)| *a != "ABILITY_NONE" && !built(a)).collect();
        left.sort_by_key(|(a, n)| (!released.contains(*a), std::cmp::Reverse(**n)));
        let released_left = left.iter().filter(|(a, _)| released.contains(*a)).count();
        // The count FireRed's own and the added ones apart (AB-3): the table's 77 are FireRed's; the rows above 77 are
        // the added abilities (D-376 step 3).
        let firered_built = ABILITIES_WHOLE.iter().filter(|(a, _)| (1..=77).contains(a)).count();
        let added_built = ABILITIES_WHOLE.iter().filter(|(a, _)| *a > 77).count();
        assert_eq!(firered_built + added_built, ABILITIES_WHOLE.len() - 1, "every row but ABILITY_NONE is one or the other");
        println!(
            "{firered_built} of FireRed's 77 abilities built whole, and {added_built} added ones; of the battle kinds' {}, {} left",
            released.len(),
            released_left
        );
        // D-370, D-376: every ability of a kind in the battle data is built whole (the count grows as kinds are added
        // area by area; it was the released 55 kinds' 27). 0.17.2 (every kind can battle): the battle data holds all 386 kinds
        // of FireRed's table, so the kinds past the 151 bring abilities no battle builds yet. They are this list, which only
        // shrinks (an ability built leaves it): a battle with one is not the engine's whole play (abilities_whole), and
        // roam::battle_ready keeps a kind that holds one off the roaming maps; the kind itself battles.
        // The list is empty since the abilities of the kinds past 151 were built (0.17.2); an ability not built again would be named here.
        const NOT_YET_BUILT: [&str; 0] = [];
        assert!(NOT_YET_BUILT.iter().all(|a| !built(a)), "an ability on the list is built: take it off");
        for s in d.species.iter().take(151) {
            let key = format!("SPECIES_{}", s.name.to_uppercase().replace(['\'', '.'], "").replace([' ', '-'], "_"));
            for a in all.species.get(&key).and_then(|s| s["abilities"].as_array()).into_iter().flatten().filter_map(|a| a.as_str()) {
                assert!(!NOT_YET_BUILT.contains(&a), "{} (of the first 151) holds {a}, not built", s.name);
            }
        }
        let unlisted: Vec<_> = left.iter().filter(|(a, _)| released.contains(*a) && !NOT_YET_BUILT.contains(&a.as_str())).collect();
        assert!(unlisted.is_empty(), "an ability of a kind in the battle data that is neither built nor on the list: {unlisted:?}");
        for (a, n) in left.iter().take(30) {
            println!("{n:3} kinds  {a}{}", if released.contains(*a) { "  (released)" } else { "" });
        }
    }

    /// AB-3 (BL-3151): the table of FireRed's 77 abilities and how each stands in its two forms. It has every ability once,
    /// by FireRed's own names; no ability that is built is "waiting" (an ability is not built in one form, AB-4); a row
    /// that is built in both says so only where today's form is in the engine (`Both` abilities read `modern_abilities`);
    /// the one list of what is still to come only shrinks: the abilities no kind of the first 151 holds and no battle
    /// builds yet (13), and the Mega and Alolan forms' (other pieces).
    #[test]
    fn every_ability_stands_in_both_forms_or_waits_unbuilt() {
        let (_, all) = data();
        assert_eq!(ABILITY_FORMS.len(), 77);
        for (i, (n, name, form)) in ABILITY_FORMS.iter().enumerate() {
            assert_eq!(usize::from(*n), i + 1, "the table runs in FireRed's order");
            assert_eq!(all.abilities[i + 1], format!("ABILITY_{}", name.replace(' ', "_")), "row {n} is {name}");
            let built = ability_whole(*n);
            match form {
                Forms::Waiting => assert!(!built, "{name} is built, so it cannot wait: both forms, or the same"),
                Forms::Both => assert!(built, "{name} is not built, so it waits"),
                Forms::Same => {}
            }
        }
        let count = |f: Forms| ABILITY_FORMS.iter().filter(|(_, _, x)| *x == f).count();
        // The ones that are built in both forms: the first pull request's ten (STATIC, POISON POINT, FLAME BODY, CUTE CHARM,
        // EFFECT SPORE, SYNCHRONIZE, KEEN EYE, ILLUMINATE, STURDY, STENCH), and the rest of the first 151's: the abilities that
        // stop INTIMIDATE or take a move in, the damage, accuracy and end-of-turn ones, TRACE, PICKUP, SERENE GRACE, LIQUID OOZE.
        let both: Vec<&str> = ABILITY_FORMS.iter().filter(|(_, _, f)| *f == Forms::Both).map(|(_, n, _)| *n).collect();
        let mut want = vec![
            "STENCH", "STURDY", "STATIC", "EFFECT SPORE", "SYNCHRONIZE", "POISON POINT", "ILLUMINATE", "FLAME BODY", "CUTE CHARM", "KEEN EYE",
            "VOLT ABSORB", "OBLIVIOUS", "FLASH FIRE", "OWN TEMPO", "INTIMIDATE", "LIGHTNING ROD", "INNER FOCUS", "SOUNDPROOF", "THICK FAT",
            "SERENE GRACE", "TRACE", "PICKUP", "LIQUID OOZE", "SAND VEIL", "COMPOUND EYES", "SHED SKIN", "OVERGROW", "BLAZE", "TORRENT", "SWARM", "SHADOW TAG", "DROUGHT",
            "DRIZZLE", "SAND STREAM", "ROUGH SKIN", "PLUS", "MINUS",
        ];
        let mut got = both.clone();
        want.sort_unstable();
        got.sort_unstable();
        assert_eq!(got, want);
        // What waits only shrinks: the abilities not built, with a difference.
        assert!(count(Forms::Waiting) == 0, "abilities that wait unbuilt with a difference (none since 0.17.2)");
        assert_eq!(count(Forms::Same) + count(Forms::Both) + count(Forms::Waiting), 77);
        // The abilities of the kinds in the game (the first 151 among them) are each `Same` or `Both` or built: none waits.
        let (d, _) = data();
        for s in d.species.iter().take(151) {
            let key = format!("SPECIES_{}", s.name.to_uppercase().replace(['\'', '.'], "").replace([' ', '-'], "_"));
            for a in all.species.get(&key).and_then(|s| s["abilities"].as_array()).into_iter().flatten().filter_map(|a| a.as_str()) {
                let row = ABILITY_FORMS.iter().find(|(_, name, _)| format!("ABILITY_{}", name.replace(' ', "_")) == a);
                assert!(row.is_none_or(|(_, _, form)| *form != Forms::Waiting), "{} holds {name_of} which waits", s.name, name_of = a);
            }
        }
    }

    /// AB-9 (BL-3151): a move run with its rolls told by name (as a comparison case tells them), the names it asked for
    /// back; an engine roll no name covers is an error. Every case of the abilities' two forms stands on one roll.
    fn told_move(b: &mut Battle, all: &BattleData, actor: usize, later: bool, extra: serde_json::Value) -> Result<Vec<String>, String> {
        let mut rolls = serde_json::json!({ "hit": true, "crit": false, "damage": "high", "secondary": false, "onStart:2-5": 3 });
        for (k, v) in extra.as_object().expect("rolls are an object") {
            rolls[k] = v.clone();
        }
        battle::tell(rolls.as_object().cloned().expect("an object"));
        let played = run_move_in_turn(b, all, actor, 0, later);
        let t = battle::untell();
        played?;
        t.unnamed.map_or(Ok(t.used), Err)
    }

    /// AB-1, AB-9: STATIC, POISON POINT and FLAME BODY in both forms, at the roll where they part. FireRed's is one time in
    /// three (a roll of 0 in 3 gives it, 1 does not: battle_util.c 2020-2060); today's three in ten
    /// (data/abilities.ts 4537, 3345, 1317: `randomChance(3, 10)`, a roll below 3 of 10 gives it), so a roll of 1 or 2 of
    /// 10 gives it today and not in FireRed's form (`mods/gen3/abilities.ts` 173, 222, 53: 1 in 3).
    #[test]
    fn contact_statuses_in_both_forms_at_the_boundary_roll() {
        let (d, all) = data();
        let go = |ability: u8, modern: bool, rolls: serde_json::Value| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE", "MOVE_EMBER"], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].ability = ability;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            let used = told_move(&mut b, &all, 0, false, rolls).unwrap();
            (b.mons[0].status, used)
        };
        for (ability, bit, name) in [(9u8, 1u32 << 6, "STATIC"), (38, 1 << 3, "POISON POINT"), (49, 1 << 4, "FLAME BODY")] {
            // FireRed's form (the flag off): the roll 0 of 3 gives it, 1 and 2 do not; today's name is never asked.
            let (status, used) = go(ability, false, serde_json::json!({ "onDamagingHit:1/3": 0 }));
            assert_eq!(status, bit, "{name}");
            assert!(used.contains(&"onDamagingHit:1/3".to_string()) && !used.iter().any(|u| u == "onDamagingHit:3/10"), "{name}: {used:?}");
            for roll in [1, 2] {
                assert_eq!(go(ability, false, serde_json::json!({ "onDamagingHit:1/3": roll })).0, 0, "{name} FireRed's form, roll {roll} of 3");
            }
            // Today's form: the roll 0, 1 or 2 of 10 gives it, 3 and above do not; FireRed's name is never asked.
            for roll in [0, 1, 2] {
                let (status, used) = go(ability, true, serde_json::json!({ "onDamagingHit:3/10": roll }));
                assert_eq!(status, bit, "{name} today, roll {roll} of 10");
                assert!(used.contains(&"onDamagingHit:3/10".to_string()) && !used.iter().any(|u| u == "onDamagingHit:1/3"), "{name}: {used:?}");
            }
            for roll in [3, 9] {
                assert_eq!(go(ability, true, serde_json::json!({ "onDamagingHit:3/10": roll })).0, 0, "{name} today, roll {roll} of 10");
            }
            // Where the forms part: the same roll of 1, one form gives it and the other does not.
            assert_eq!(
                (go(ability, false, serde_json::json!({ "onDamagingHit:1/3": 1 })).0, go(ability, true, serde_json::json!({ "onDamagingHit:3/10": 1 })).0),
                (0, bit),
                "{name}"
            );
            // No contact, no roll in either form (EMBER).
            for modern in [false, true] {
                let mut b = Battle::new(&d, 1);
                b.flags = 3;
                b.modern_abilities = modern;
                b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_EMBER"], &all);
                b.mons[0].ability = 0;
                b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
                b.mons[1].ability = ability;
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
                let used = told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
                assert!(!used.iter().any(|u| u.starts_with("onDamagingHit")) && b.mons[0].status == 0, "{name} {modern}: {used:?}");
            }
        }
    }

    /// AB-1, AB-9: CUTE CHARM in both forms: FireRed's one time in three, today's three in ten (data/abilities.ts 798-808;
    /// mods/gen3/abilities.ts 18-27); a user of the same gender, a genderless one and an OBLIVIOUS one never fall in love in
    /// either; a holder that fainted gives none today (the simulator drops the love, its source gone), and the roll is
    /// drawn all the same today, where FireRed asks that the holder stands first.
    #[test]
    fn cute_charm_in_both_forms_at_the_boundary_roll() {
        let (d, all) = data();
        let go = |modern: bool, user_low: u32, user_ability: u8, holder_hp: u16, rolls: serde_json::Value| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = user_ability;
            b.mons[0].personality = (b.mons[0].personality & !0xff) | user_low;
            b.mons[1] = mon(&d, "Jigglypuff", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 56;
            b.mons[1].personality &= !0xff; // female
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = holder_hp;
            let used = told_move(&mut b, &all, 0, false, rolls).unwrap();
            (b.mons[0].status2 & 0xf_0000 != 0, used)
        };
        let (fr, today) = (|roll: u16| serde_json::json!({ "onDamagingHit:1/3": roll }), |roll: u16| serde_json::json!({ "onDamagingHit:3/10": roll }));
        // RATTATA with a low byte of 200 is male, JIGGLYPUFF with 0 female.
        assert!(go(false, 200, 0, 999, fr(0)).0 && !go(false, 200, 0, 999, fr(1)).0, "FireRed's form: 1 in 3");
        assert!(go(true, 200, 0, 999, today(2)).0 && !go(true, 200, 0, 999, today(3)).0, "today: 3 in 10");
        assert!(!go(false, 200, 0, 999, fr(1)).0 && go(true, 200, 0, 999, today(1)).0, "the forms part at the roll 1");
        for modern in [false, true] {
            let roll = if modern { today(0) } else { fr(0) };
            assert!(!go(modern, 0, 0, 999, roll.clone()).0, "same gender, modern {modern}");
            assert!(!go(modern, 200, 12, 999, roll.clone()).0, "OBLIVIOUS, modern {modern}");
        }
        // A holder that faints (1 HP): no love in either form; today's roll is drawn, FireRed's is not.
        let (love, used) = go(true, 200, 0, 1, today(0));
        assert!(!love && used.contains(&"onDamagingHit:3/10".to_string()), "today: {used:?}");
        let (love, used) = go(false, 200, 0, 1, fr(0));
        assert!(!love && !used.contains(&"onDamagingHit:1/3".to_string()), "FireRed's form: {used:?}");
    }

    /// AB-1, AB-9: EFFECT SPORE in both forms. FireRed's: one time in ten (the roll 0 of 10), then one of three (sleep,
    /// paralysis, poison, a third each: battle_util.c 1997-2019). Today's: `random(100)` below 11 sleeps, below 21
    /// paralyses, below 30 poisons (data/abilities.ts 1161-1175), and a GRASS user is let alone by a powder (no draw) while
    /// the newest types are on (`runStatusImmunity('powder')`).
    #[test]
    fn effect_spore_in_both_forms_at_the_boundary_roll() {
        let (d, all) = data();
        let go = |modern: bool, types: Option<[u8; 2]>, rolls: serde_json::Value| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.modern_types = true;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = 0;
            if let Some(t) = types {
                b.mons[0].types = t;
            }
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 27;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            let used = told_move(&mut b, &all, 0, false, rolls).unwrap();
            (b.mons[0].status, used)
        };
        let status = |s: u32| if s & 7 != 0 { "sleep" } else if s & (1 << 6) != 0 { "paralysis" } else if s & (1 << 3) != 0 { "poison" } else { "none" };
        // FireRed's: the 1 in 10, then the sample's place.
        for (pick, want) in [(0, "sleep"), (1, "paralysis"), (2, "poison")] {
            assert_eq!(status(go(false, None, serde_json::json!({ "onDamagingHit:1/10": 0, "onDamagingHit:sample": pick })).0), want);
        }
        assert_eq!(status(go(false, None, serde_json::json!({ "onDamagingHit:1/10": 1, "onDamagingHit:sample": 0 })).0), "none", "1 of 10 is a miss");
        // Today's: random(100) at each edge.
        for (roll, want) in [(0, "sleep"), (10, "sleep"), (11, "paralysis"), (20, "paralysis"), (21, "poison"), (29, "poison"), (30, "none"), (99, "none")] {
            let (s, used) = go(true, None, serde_json::json!({ "onDamagingHit:100-undefined": roll }));
            assert_eq!(status(s), want, "random(100) = {roll}");
            assert!(!used.iter().any(|u| u.starts_with("onDamagingHit:1/10")), "{used:?}");
        }
        // A GRASS user: today it draws nothing and is let alone (the newest types on); FireRed's form poisons it.
        let (s, used) = go(true, Some([12, 12]), serde_json::json!({ "onDamagingHit:100-undefined": 25 }));
        assert_eq!((status(s), used.iter().any(|u| u.starts_with("onDamagingHit"))), ("none", false));
        assert_eq!(status(go(false, Some([12, 12]), serde_json::json!({ "onDamagingHit:1/10": 0, "onDamagingHit:sample": 2 })).0), "poison");
    }

    /// AB-1, AB-9: SYNCHRONIZE gives a bad poison back as a bad poison today (data/abilities.ts 4859-4866), as a plain
    /// poison in FireRed's form (battle_util.c 2185-2216; mods/gen4/abilities.ts 510-520); paralysis and burn are the same.
    #[test]
    fn synchronize_passes_a_bad_poison_on_by_form() {
        let (d, all) = data();
        let go = |modern: bool, m: &str, user: &str| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, user, 20, &[m], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Abra", 20, &["MOVE_TELEPORT"], &all);
            b.mons[1].ability = 28;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            (b.mons[0].status, b.mons[1].status)
        };
        assert_eq!(go(false, "MOVE_TOXIC", "Rattata"), (1 << 3, 1 << 7), "FireRed's form: a plain poison back");
        assert_eq!(go(true, "MOVE_TOXIC", "Rattata"), (1 << 7, 1 << 7), "today: a bad poison back");
        for modern in [false, true] {
            assert_eq!(go(modern, "MOVE_THUNDER_WAVE", "Pikachu"), (1 << 6, 1 << 6), "paralysis, modern {modern}");
        }
        // A user that cannot be badly poisoned has no effect, as before, in both forms.
        for modern in [false, true] {
            assert_eq!(go(modern, "MOVE_TOXIC", "Oddish").0, 0, "a POISON user, modern {modern}");
        }
    }

    /// AB-1, AB-9: KEEN EYE and ILLUMINATE. Today (data/abilities.ts 2261-2278, 2038-2052) both keep the holder's accuracy from
    /// falling and let every move of the holder ignore the target's evasion; FireRed's KEEN EYE only keeps its accuracy
    /// (battle_script_commands.c 6727), its ILLUMINATE does nothing in battle. At the roll 90 against +1 evasion (95 times
    /// three quarters is 71; ignored, 95) the forms part.
    #[test]
    fn keen_eye_and_illuminate_by_form() {
        let (d, all) = data();
        let hit = |modern: bool, ability: u8, roll: u64, evasion: u8| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = ability;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].stages[6] = evasion;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            told_move(&mut b, &all, 0, false, serde_json::json!({ "hit": roll })).unwrap();
            b.mons[1].hp != 999
        };
        for (ability, name) in [(51u8, "KEEN EYE"), (35, "ILLUMINATE")] {
            assert!(hit(true, ability, 90, 7), "{name} today ignores +1 evasion");
            assert!(hit(true, ability, 95, 7) && !hit(true, ability, 96, 7), "{name} today: accuracy 95, the roll 95 hits and 96 does not");
            assert!(!hit(false, ability, 90, 7), "{name} in FireRed's form takes the evasion into account");
            assert!(hit(false, ability, 71, 7) && !hit(false, ability, 72, 7), "{name} in FireRed's form: 71 at +1 evasion");
            // Evasion lowered: ignoring it also leaves the accuracy as it was (neutral), today.
            assert!(!hit(true, ability, 96, 5) && hit(false, ability, 96, 5), "{name}: a -1 evasion helps only where it is not ignored");
        }
        assert!(!hit(true, 0, 90, 7), "no ability: the evasion counts today too");
        // The accuracy drop (SAND-ATTACK) of the foe: KEEN EYE stops it in both forms, ILLUMINATE only today.
        let dropped = |modern: bool, ability: u8| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[0].ability = ability;
            b.mons[1] = mon(&d, "Rattata", 20, &["MOVE_SAND_ATTACK"], &all);
            b.mons[1].ability = 0;
            told_move(&mut b, &all, 1, false, serde_json::json!({})).unwrap();
            b.mons[0].stages[5] < 6
        };
        assert_eq!([dropped(false, 51), dropped(true, 51)], [false, false], "KEEN EYE");
        assert_eq!([dropped(false, 35), dropped(true, 35)], [true, false], "ILLUMINATE");
        assert_eq!([dropped(false, 0), dropped(true, 0)], [true, true], "no ability");
    }

    /// AB-1, AB-9: STURDY today (data/abilities.ts 4674-4690) leaves 1 HP to a hit that would faint a holder at its full HP
    /// (not one that is hurt; ENDURE comes first); FireRed's STURDY only stops a one-hit KO move (battle_script_commands.c 7127,
    /// Cmd_tryKO), both forms.
    #[test]
    fn sturdy_by_form() {
        let (d, all) = data();
        let go = |modern: bool, m: &str, hp: u16, endure: bool| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Rattata", 50, &[m], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Pidgey", 5, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 5;
            b.mons[1].hp = if hp == u16::MAX { b.mons[1].stats[0] } else { hp };
            b.endured[1] = endure;
            b.log.clear();
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            let log: Vec<String> = b.log.iter().map(|l| l.replace('\n', " ")).collect();
            (b.mons[1].hp, b.mons[1].stats[0], log)
        };
        let (hp, max, log) = go(false, "MOVE_TACKLE", u16::MAX, false);
        assert_eq!(hp, 0, "FireRed's form: fainted from full HP ({max} HP): {log:?}");
        let (hp, max, log) = go(true, "MOVE_TACKLE", u16::MAX, false);
        assert_eq!(hp, 1, "today: 1 HP left from full HP ({max} HP): {log:?}");
        assert!(log.iter().any(|l| l.contains("ENDURED the hit")), "{log:?}");
        assert_eq!(go(true, "MOVE_TACKLE", 10, false).0, 0, "hurt: fainted today too");
        assert_eq!(go(false, "MOVE_TACKLE", 10, false).0, 0, "hurt: fainted in FireRed's form");
        assert_eq!(go(true, "MOVE_TACKLE", u16::MAX, true).0, 1, "ENDURE first, still 1 HP");
        // A one-hit KO move: no effect in both forms (the line of STURDY), the holder untouched.
        for modern in [false, true] {
            let (hp, max, log) = go(modern, "MOVE_FISSURE", u16::MAX, false);
            assert_eq!(hp, max, "FISSURE, modern {modern}: {log:?}");
        }
    }

    /// AB-1, AB-9: VOLT ABSORB takes THUNDER WAVE today (data/abilities.ts 5342-5352: any ELECTRIC move aimed at it) and not in
    /// FireRed's form (the damaging moves only, battle_util.c 1895-1906; the simulator's gen 3 mod leaves THUNDER WAVE out,
    /// mods/gen3/abilities.ts 266). A damaging ELECTRIC move is taken in both.
    #[test]
    fn volt_absorb_takes_thunder_wave_today() {
        let (d, all) = data();
        let go = |modern: bool, m: &str| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Pikachu", 20, &[m], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 10;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 500;
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            (b.mons[1].status, b.mons[1].hp)
        };
        assert_eq!(go(false, "MOVE_THUNDER_WAVE"), (1 << 6, 500), "FireRed's form: paralysed");
        assert_eq!(go(true, "MOVE_THUNDER_WAVE"), (0, 500 + 999 / 4), "today: taken in, a quarter back");
        for modern in [false, true] {
            assert_eq!(go(modern, "MOVE_THUNDER_SHOCK"), (0, 500 + 999 / 4), "a damaging move is taken in, modern {modern}");
        }
    }

    /// AB-1, AB-9: OBLIVIOUS today is immune to TAUNT (data/abilities.ts 3009-3041, onTryHit); FireRed's only to love.
    #[test]
    fn oblivious_stops_taunt_today() {
        let (d, all) = data();
        let go = |modern: bool, ability: u8| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TAUNT"], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = ability;
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            b.taunt_timer[1]
        };
        assert_eq!([go(false, 12), go(true, 12)], [2, 0], "OBLIVIOUS: taunted in FireRed's form, not today");
        assert_eq!([go(false, 51), go(true, 51)], [2, 2], "another ability: taunted in both");
    }

    /// AB-1, AB-9: INTIMIDATE is stopped today (data/abilities.ts 2194-2210 with the onTryBoost of 2154-2163, 3009-3041, 3145-3170) by
    /// INNER FOCUS, OBLIVIOUS and OWN TEMPO as well as by CLEAR BODY, HYPER CUTTER and WHITE SMOKE (FireRed's script lists only those three).
    #[test]
    fn intimidate_is_stopped_by_three_more_today() {
        let (d, all) = data();
        let lowered = |modern: bool, ability: u8| {
            let mut b = Battle::new(&d, 8);
            b.flags = 3;
            b.is_wild = true;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Ekans", 12, &["MOVE_WRAP"], &all);
            b.mons[0].ability = 22;
            b.mons[1] = mon(&d, "Pidgey", 12, &["MOVE_GROWL"], &all);
            b.mons[1].ability = ability;
            b.mons[1].stats[3] = b.mons[0].stats[3] + 1;
            b.log.clear();
            battle_start(&mut b, &all).unwrap();
            (b.mons[1].stages[0] == 5, b.log.iter().any(|l| l.contains("prevent")))
        };
        for (ability, name) in [(39u8, "INNER FOCUS"), (12, "OBLIVIOUS"), (20, "OWN TEMPO")] {
            assert_eq!(lowered(false, ability), (true, false), "{name} in FireRed's form: cut");
            assert_eq!(lowered(true, ability), (false, true), "{name} today: stopped, with its line");
        }
        for modern in [false, true] {
            assert_eq!(lowered(modern, 29), (false, true), "CLEAR BODY stops it in both, modern {modern}");
            assert_eq!(lowered(modern, 0), (true, false), "no ability: cut in both, modern {modern}");
        }
    }

    /// AB-1, AB-9: FLASH FIRE. Today (data/abilities.ts 1342-1381) it takes a FIRE move even while frozen, and its boost is a
    /// x1.5 of the ATTACKING stat in the stat chain (the pinned root form); FireRed's does not act while frozen (battle_util.c
    /// 1918-1943) and boosts the damage after the weather (pokemon.c 2643-2645). The same move with the stat raised by hand
    /// and no ability gives today's damage.
    #[test]
    fn flash_fire_by_form() {
        let (d, all) = data();
        let setup = |modern: bool, holder_status: u32| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Pidgey", 30, &["MOVE_EMBER"], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 18;
            b.mons[1].status = holder_status;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b
        };
        // Frozen: FireRed's form is hit; today it takes the move in and its flag is set.
        let (mut fr, mut today) = (setup(false, 1 << 5), setup(true, 1 << 5));
        told_move(&mut fr, &all, 0, false, serde_json::json!({})).unwrap();
        told_move(&mut today, &all, 0, false, serde_json::json!({})).unwrap();
        assert!(fr.mons[1].hp < 999 && !fr.mons[1].flash_fire, "FireRed: a frozen holder does not take it");
        assert!(today.mons[1].hp == 999 && today.mons[1].flash_fire, "today: taken in while frozen");
        // The boost, today: the damage of a user whose SP. ATK is 1.5 times (rounded down) and has no ability.
        let lost = |modern: bool, flash: bool, spa_times_1_5: bool| {
            let mut b = setup(modern, 0);
            b.mons[0] = mon(&d, "Pidgey", 30, &["MOVE_EMBER"], &all);
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_GROWL"], &all);
            b.mons[0].ability = if flash { 18 } else { 0 };
            b.mons[0].flash_fire = flash;
            b.mons[1].ability = 0;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            if spa_times_1_5 {
                b.mons[0].stats[4] = b.mons[0].stats[4] * 3 / 2;
            }
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            999 - b.mons[1].hp
        };
        assert_eq!(lost(true, true, false), lost(true, false, true), "today: the stat times 1.5 in the chain");
        assert!(lost(false, true, false) > lost(false, false, false), "FireRed's form boosts too, after the weather");
        assert!(lost(true, true, false) > lost(true, false, false));
    }

    /// AB-1, AB-9: OWN TEMPO and INNER FOCUS and OBLIVIOUS are tested against INTIMIDATE above; THICK FAT today halves the attacking
    /// stat of a FIRE or ICE move of either category (data/abilities.ts 5016-5035); FireRed's halves the raw SP. ATK of a special one
    /// only (pokemon.c 2480-2481), so a physical FIRE PUNCH under the split is not weakened in FireRed's form.
    #[test]
    fn thick_fat_by_form() {
        let (d, all) = data();
        let lost = |modern: bool, m: &str, thick: bool, half_stat: bool| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.split = true;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Pidgey", 30, &[m], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Rattata", 30, &["MOVE_GROWL"], &all);
            b.mons[1].ability = if thick { 47 } else { 0 };
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            if half_stat {
                b.mons[0].stats[1] /= 2;
                b.mons[0].stats[4] /= 2;
            }
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            999 - b.mons[1].hp
        };
        // A physical FIRE PUNCH: weakened today, not in FireRed's form.
        assert_eq!(lost(false, "MOVE_FIRE_PUNCH", true, false), lost(false, "MOVE_FIRE_PUNCH", false, false), "FireRed: physical, not halved");
        assert_eq!(lost(true, "MOVE_FIRE_PUNCH", true, false), lost(true, "MOVE_FIRE_PUNCH", false, true), "today: the stat halved");
        // A special ICE BEAM: halved in both.
        for modern in [false, true] {
            assert_eq!(lost(modern, "MOVE_ICE_BEAM", true, false), lost(modern, "MOVE_ICE_BEAM", false, true), "ICE BEAM, modern {modern}");
        }
        // Another type: no change in either form.
        for modern in [false, true] {
            assert_eq!(lost(modern, "MOVE_TACKLE", true, false), lost(modern, "MOVE_TACKLE", false, false));
        }
    }

    /// AB-1, AB-9: LIGHTNING ROD today (data/abilities.ts 2344-2352) takes an ELECTRIC move aimed at it, whatever its category, and
    /// raises its SP. ATK; at +6 it says the move is useless. FireRed's draws a move in only in a double battle (nothing in a single one).
    #[test]
    fn lightning_rod_takes_electric_moves_today() {
        let (d, all) = data();
        let go = |modern: bool, m: &str, stage: u8| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Pikachu", 20, &[m], &all);
            b.mons[0].ability = 0;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 31;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.mons[1].stages[3] = stage;
            b.log.clear();
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            (b.mons[1].hp, b.mons[1].stages[3], b.mons[1].status, b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>())
        };
        let (hp, stage, _, _) = go(false, "MOVE_THUNDER_SHOCK", 6);
        assert!(hp < 999 && stage == 6, "FireRed's form: hit, no boost");
        let (hp, stage, _, log) = go(true, "MOVE_THUNDER_SHOCK", 6);
        assert_eq!((hp, stage), (999, 7), "today: taken in, SP. ATK +1: {log:?}");
        assert!(log.iter().any(|l| l.contains("LIGHTNING ROD raised its SP. ATK!")), "{log:?}");
        assert_eq!(go(false, "MOVE_THUNDER_WAVE", 6).2, 1 << 6, "THUNDER WAVE paralyses in FireRed's form");
        let (hp, stage, status, _) = go(true, "MOVE_THUNDER_WAVE", 6);
        assert_eq!((hp, stage, status), (999, 7, 0), "THUNDER WAVE is taken in today");
        let (_, stage, _, log) = go(true, "MOVE_THUNDER_SHOCK", 12);
        assert!(stage == 12 && log.iter().any(|l| l.contains("useless")), "at +6 it is useless: {log:?}");
    }

    /// AB-1, AB-9: SOUNDPROOF today does not protect its own user from a sound move aimed at all (`target !== source`, data/abilities.ts
    /// 4437-4451): its own PERISH SONG counts it and its own HEAL BELL cures it; FireRed's leaves it out of both (battle_script_commands.c
    /// 8012-8060, 8133-8159). The foe is counted either way.
    #[test]
    fn soundproof_user_of_perish_song_and_heal_bell_by_form() {
        let (d, all) = data();
        let go = |modern: bool, m: &str| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Rattata", 20, &[m], &all);
            b.mons[0].ability = 43;
            b.mons[0].status = 1 << 3;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 0;
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            (b.mons[0].status3 & (1 << 5) != 0, b.mons[1].status3 & (1 << 5) != 0, b.mons[0].status)
        };
        assert_eq!(go(false, "MOVE_PERISH_SONG"), (false, true, 1 << 3), "FireRed's form: the user is left out");
        assert_eq!(go(true, "MOVE_PERISH_SONG"), (true, true, 1 << 3), "today: counted");
        assert_eq!(go(false, "MOVE_HEAL_BELL").2, 1 << 3, "FireRed's form: not cured");
        assert_eq!(go(true, "MOVE_HEAL_BELL").2, 0, "today: cured");
    }

    /// AB-1, AB-6 (a), AB-9: SERENE GRACE today doubles the chance of the KING'S ROCK its holder holds too (the item adds its flinch at
    /// priority -1, the ability doubles every secondary at -2: data/abilities.ts 4129-4140, items.ts 3226-3236); FireRed's leaves the item
    /// at one in ten. The roll 15 of 100 flinches today, not in FireRed's form; 5 flinches in both, 25 in neither.
    #[test]
    fn serene_grace_doubles_a_kings_rock_today() {
        let (d, all) = data();
        let go = |modern: bool, roll: u64| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = 32;
            b.mons[0].held_item = Some("ITEM_KINGS_ROCK".into());
            b.mons[0].held_item_name = "KING'S ROCK".into();
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 0;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            told_move(&mut b, &all, 0, true, serde_json::json!({ "kingsrock": roll })).unwrap();
            b.mons[1].status2 & (1 << 3) != 0
        };
        assert_eq!([go(false, 5), go(false, 15), go(false, 25)], [true, false, false], "FireRed's form: one in ten");
        assert_eq!([go(true, 5), go(true, 15), go(true, 25)], [true, true, false], "today: one in five");
    }

    /// AB-1, AB-9: TRACE today copies no TRACE and no FORECAST (their `notrace` flag, data/abilities.ts 5120-5153) and goes on waiting;
    /// FireRed's takes any ability the foe has (battle_util.c 2231-2287).
    #[test]
    fn trace_does_not_copy_the_notrace_list_today() {
        let (d, all) = data();
        let go = |modern: bool, foe: u8| {
            let mut b = Battle::new(&d, 8);
            b.flags = 3;
            b.is_wild = true;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Abra", 12, &["MOVE_TELEPORT"], &all);
            b.mons[0].ability = 36;
            b.mons[1] = mon(&d, "Pidgey", 12, &["MOVE_GROWL"], &all);
            b.mons[1].ability = foe;
            b.mons[1].stats[3] = b.mons[0].stats[3] + 1;
            b.log.clear();
            battle_start(&mut b, &all).unwrap();
            (b.mons[0].ability, b.mons[0].status3 & STATUS3_TRACE != 0, b.log.iter().any(|l| l.contains("TRACED")))
        };
        assert_eq!(go(false, 59), (59, false, true), "FireRed's form copies FORECAST");
        assert_eq!(go(true, 59), (36, true, false), "today: waits, nothing copied");
        assert_eq!(go(false, 36), (36, false, true), "FireRed's form copies TRACE");
        assert_eq!(go(true, 36), (36, true, false), "today: waits");
        assert_eq!(go(true, 51), (51, false, true), "an ordinary ability is copied today too");
    }

    /// AB-1, AB-6 (c), AB-9: PICKUP today takes, at the end of the turn, the item a battler beside it used up this turn (data/abilities.ts
    /// 3263-3282); FireRed's does nothing in a battle (its finds come after a won battle). Not an item used a turn ago, nor with an item held.
    #[test]
    fn pickup_takes_the_item_used_this_turn_today() {
        let (d, all) = data();
        let core = crate::core::Data::source();
        let go = |modern: bool, used_this_turn: bool, holds: bool| {
            let mut b = Battle::new(&d, 3);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Meowth", 20, &["MOVE_SCRATCH"], &all);
            b.mons[0].ability = 53;
            b.mons[1] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
            b.mons[1].ability = 0;
            b.mons[1].hp = b.mons[1].stats[0] / 2;
            b.mons[1].held_item = Some("ITEM_ORAN_BERRY".into());
            b.mons[1].held_item_name = "ORAN BERRY".into();
            if holds {
                b.mons[0].held_item = Some("ITEM_LEFTOVERS".into());
            }
            let oran = crate::engine_items::held(&core, "ITEM_ORAN_BERRY").unwrap();
            let used = crate::engine_items::normal(&mut b.mons[1], &oran, false, |_| 35, |_| false).unwrap();
            apply_item(&mut b, &all, 1, &used).unwrap();
            assert_eq!(b.used_held_item[1].as_deref(), Some("ITEM_ORAN_BERRY"));
            assert!(b.used_item_turn[1], "the use is marked for the turn");
            if !used_this_turn {
                b.used_item_turn[1] = false;
            }
            b.log.clear();
            end_of_turn_effects(&mut b, &all).unwrap();
            assert_eq!(b.used_item_turn, [false; 4], "the marks end with the turn");
            (b.mons[0].held_item.clone(), b.used_held_item[1].clone(), b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>())
        };
        let (held, left, log) = go(true, true, false);
        assert_eq!((held.as_deref(), left), (Some("ITEM_ORAN_BERRY"), None), "today: picked up: {log:?}");
        assert!(log.iter().any(|l| l.contains("PICKUP picked up ORAN BERRY!")), "{log:?}");
        assert_eq!(go(false, true, false).0, None, "FireRed's form: nothing in battle");
        assert_eq!(go(true, false, false).0, None, "an item used a turn ago stays");
        assert_eq!(go(true, true, true).0.as_deref(), Some("ITEM_LEFTOVERS"), "an item held is kept");
    }

    /// AB-1, AB-9: LIQUID OOZE today hurts a DREAM EATER user too (data/abilities.ts 2403-2416: the effect 'drain'); FireRed's script asks
    /// only the plain draining moves (battle_scripts_1.s 347), so DREAM EATER heals.
    #[test]
    fn liquid_ooze_hurts_a_dream_eater_user_today() {
        let (d, all) = data();
        let go = |modern: bool| {
            let mut b = Battle::new(&d, 6);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Bulbasaur", 40, &["MOVE_DREAM_EATER"], &all);
            b.mons[0].hp = 100;
            b.mons[0].stats[0] = 200;
            b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 64;
            b.mons[1].status = 3;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            b.log.clear();
            run_move(&mut b, &all, 0, 0).unwrap();
            let dealt = 999 - b.mons[1].hp;
            (b.mons[0].hp, dealt, b.log.iter().map(|l| l.replace('\n', " ")).collect::<Vec<_>>())
        };
        let (hp, dealt, log) = go(false);
        assert!(dealt > 1 && hp == 100 + dealt / 2, "FireRed's form heals: {hp} {dealt} {log:?}");
        let (hp, dealt, log) = go(true);
        assert_eq!(hp, 100 - dealt / 2, "today the user loses it: {log:?}");
        assert_eq!(log.last().map(String::as_str), Some("It sucked up the LIQUID OOZE!"), "{log:?}");
    }

    /// AB-1, AB-5, AB-9: SAND VEIL in a sandstorm takes a move's accuracy to 3277/4096 today (data/abilities.ts 4007-4017; the sum
    /// rounded to the nearest, half down) and to 80 percent rounded down in FireRed's form (battle_script_commands.c 1071). ZAP CANNON
    /// (50) at +1 accuracy is 66 first: 52 in FireRed's form, 53 today, so the roll 53 parts them.
    #[test]
    fn sand_veil_accuracy_by_form() {
        let (d, all) = data();
        let hit = |modern: bool, roll: u64| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.weather = WEATHER_SANDSTORM;
            b.mons[0] = mon(&d, "Pikachu", 20, &["MOVE_ZAP_CANNON"], &all);
            b.mons[0].ability = 0;
            b.mons[0].stages[5] = 7;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 8;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            told_move(&mut b, &all, 0, false, serde_json::json!({ "hit": roll })).unwrap();
            b.mons[1].hp != 999
        };
        assert_eq!([hit(false, 52), hit(false, 53), hit(false, 54)], [true, false, false], "FireRed's form: 52");
        assert_eq!([hit(true, 52), hit(true, 53), hit(true, 54)], [true, true, false], "today: 53");
    }

    /// AB-1, AB-5, AB-9: COMPOUND EYES takes accuracy to 5325/4096 today (data/abilities.ts 666), to 130 percent rounded down in FireRed's
    /// form (battle_script_commands.c 1069). ZAP CANNON (50) at -3 accuracy is 25 first: 32 in FireRed's form, 33 today.
    #[test]
    fn compound_eyes_accuracy_by_form() {
        let (d, all) = data();
        let hit = |modern: bool, roll: u64| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Pikachu", 20, &["MOVE_ZAP_CANNON"], &all);
            b.mons[0].ability = 14;
            b.mons[0].stages[5] = 3;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 0;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            told_move(&mut b, &all, 0, false, serde_json::json!({ "hit": roll })).unwrap();
            b.mons[1].hp != 999
        };
        assert_eq!([hit(false, 32), hit(false, 33), hit(false, 34)], [true, false, false], "FireRed's form: 32");
        assert_eq!([hit(true, 32), hit(true, 33), hit(true, 34)], [true, true, false], "today: 33");
    }

    /// AB-1, AB-5, AB-9: SHED SKIN cures at one time in three in FireRed's form (Random() % 3, battle_util.c 1835) and at 33 in 100 today
    /// (data/abilities.ts 4186-4198, `randomChance(33, 100)`): today the roll 32 cures and 33 does not.
    #[test]
    fn shed_skin_chance_by_form() {
        let (d, all) = data();
        let go = |modern: bool, seed: u32, roll: Option<u64>| {
            let mut b = Battle::new(&d, seed);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Ekans", 20, &["MOVE_WRAP"], &all);
            b.mons[0].ability = 61;
            b.mons[0].status = 1 << 4;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 0;
            if let Some(r) = roll {
                battle::tell(serde_json::json!({ "onResidual:33/100": r, "speedtie": "stay", "turnnumber": 0 }).as_object().cloned().unwrap());
            }
            let ended = end_of_turn_effects(&mut b, &all);
            if roll.is_some() {
                battle::untell();
            }
            ended.unwrap();
            b.mons[0].status == 0
        };
        assert!(go(true, 1, Some(32)) && !go(true, 1, Some(33)) && go(true, 1, Some(0)), "today: 32 of 100 cures, 33 does not");
        let cured = (1..=300).filter(|&s| go(false, s, None)).count();
        assert!((80..120).contains(&cured), "FireRed's form: about a third of 300: {cured}");
    }

    /// AB-1, AB-5, AB-9: OVERGROW, BLAZE, TORRENT and SWARM today are the simulator's onModifyAtk / onModifySpA (x1.5 on the attacking
    /// stat at a third of the most HP or less; data/abilities.ts 3125, 460, 5048, 4768); FireRed's raise the move's power by half (pokemon.c
    /// 2496-2503). Today's damage is the damage of the stat raised by half and no ability; both forms boost; another type's move is not.
    #[test]
    fn pinch_abilities_are_a_stat_boost_today() {
        let (d, all) = data();
        let lost = |modern: bool, ability: u8, m: &str, hp_third: bool, stat_boost: bool| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Bulbasaur", 40, &[m], &all);
            b.mons[0].types = [0, 0];
            b.mons[0].ability = ability;
            b.mons[0].hp = if hp_third { b.mons[0].stats[0] / 3 } else { b.mons[0].stats[0] };
            if stat_boost {
                b.mons[0].stats[1] = b.mons[0].stats[1] * 3 / 2;
                b.mons[0].stats[4] = b.mons[0].stats[4] * 3 / 2;
            }
            b.mons[1] = mon(&d, "Rattata", 40, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].ability = 0;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            999 - b.mons[1].hp
        };
        for (ability, name, m) in [(65u8, "OVERGROW", "MOVE_VINE_WHIP"), (66, "BLAZE", "MOVE_EMBER"), (67, "TORRENT", "MOVE_WATER_GUN"), (68, "SWARM", "MOVE_LEECH_LIFE")] {
            assert_eq!(lost(true, ability, m, true, false), lost(true, 0, m, true, true), "{name} today: the stat times 1.5");
            for modern in [false, true] {
                assert!(lost(modern, ability, m, true, false) > lost(modern, ability, m, false, false), "{name} boosts at a third, modern {modern}");
                assert_eq!(lost(modern, ability, m, false, false), lost(modern, 0, m, false, false), "{name} at full HP: nothing, modern {modern}");
                assert_eq!(lost(modern, ability, "MOVE_TACKLE", true, false), lost(modern, 0, "MOVE_TACKLE", true, false), "{name}: another type, modern {modern}");
            }
        }
    }


    /// AB-1, AB-9 (G2): DROUGHT as the sun comes in. FireRed's form (battle_util.c 1766-1773): the sun stays for good, at the battle's
    /// start and on a send-in, unless it is permanent already. Today's form (data/abilities.ts 1088-1096): five turns, and nothing
    /// when the sun is up already. `start_ability` does the same for a Pokemon whose ability changed after it came in.
    #[test]
    fn drought_by_form() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        let come_in = |modern: bool, before: (u16, u8), via_start: bool| {
            let mut b = Battle::new(&d, 1);
            (b.flags, b.modern_abilities) = (3, modern);
            b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = 70;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 0;
            (b.weather, b.weather_turns) = before;
            b.log.clear();
            if via_start { start_ability(&mut b, &all, 0).unwrap() } else { switch_in_effects(&mut b, &all, 0).unwrap() }
            (b.weather, b.weather_turns, b.log.iter().filter(|l| l.contains("sun")).count())
        };
        for via_start in [false, true] {
            assert_eq!(come_in(false, (0, 0), via_start), (WEATHER_SUN, 0, 1), "FireRed's form: the sun for good, its line said");
            assert_eq!(come_in(true, (0, 0), via_start), (1 << 5, 5, 1), "today: five turns");
            // A temporary sun up: FireRed's form makes it permanent; today's leaves it as it was, with no line.
            assert_eq!(come_in(false, (1 << 5, 2), via_start), (WEATHER_SUN, 2, 1), "FireRed's form: a temporary sun becomes permanent");
            assert_eq!(come_in(true, (1 << 5, 2), via_start), (1 << 5, 2, 0), "today: the sun is up already");
            // A permanent sun: nothing in both forms.
            assert_eq!(come_in(false, (WEATHER_SUN, 0), via_start), (WEATHER_SUN, 0, 0));
            assert_eq!(come_in(true, (WEATHER_SUN, 0), via_start), (WEATHER_SUN, 0, 0));
            // Rain: replaced in both forms.
            assert_eq!(come_in(false, (1, 3), via_start).0, WEATHER_SUN);
            assert_eq!(come_in(true, (1, 3), via_start).0, 1 << 5);
        }
    }

    /// AB-1, AB-9 (G2): SHADOW TAG's holder keeps the foe from switching and from running (battle_main.c 3018-3030, 3202). Today
    /// (data/abilities.ts 4157-4170, sim/pokemon.ts runTrappingImmunity) a GHOST and another SHADOW TAG holder are not held.
    #[test]
    fn shadow_tag_by_form() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        let held = |modern: bool, foe_species: &str, foe_ability: u8| {
            let mut b = Battle::new(&d, 1);
            (b.flags, b.modern_abilities) = (3, modern);
            b.mons[1] = mon(&d, "Abra", 20, &["MOVE_TELEPORT"], &all);
            b.mons[1].ability = 23;
            b.mons[0] = mon(&d, foe_species, 20, &["MOVE_TACKLE"], &all);
            b.mons[0].ability = foe_ability;
            (shadow_tag_holds(modern, &b.mons[1], &b.mons[0]), b.switch_blocked().is_some())
        };
        for modern in [false, true] {
            assert_eq!(held(modern, "Rattata", 50), (true, true), "a plain foe is held, modern {modern}");
        }
        assert_eq!(held(false, "Gastly", 26), (true, true), "FireRed's form holds a GHOST");
        assert_eq!(held(true, "Gastly", 26), (false, false), "today does not");
        assert_eq!(held(false, "Rattata", 23), (true, true), "FireRed's form holds another holder");
        assert_eq!(held(true, "Rattata", 23), (false, false), "today does not");
    }

    /// AB-1, AB-9 (G2): MOLD BREAKER (data/abilities.ts 2690-2700 and the `breakable` flag of the abilities it passes). Today a
    /// move of its holder ignores a breakable ability of the target (LEVITATE against EARTHQUAKE) and the ability is back after it;
    /// one that is not breakable (STATIC) stays. It says "breaks the mold!" as it comes in. FireRed has no such ability: in its
    /// form the number does nothing.
    #[test]
    fn mold_breaker_ignores_a_breakable_ability() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        let go = |modern: bool, foe_ability: u8, m: &str| {
            let mut b = Battle::new(&d, 1);
            (b.flags, b.modern_abilities) = (3, modern);
            b.mons[0] = mon(&d, "Rattata", 20, &[m], &all);
            b.mons[0].ability = 104;
            b.mons[1] = mon(&d, "Rattata", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = foe_ability;
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            (b.mons[1].hp < 999, b.mons[1].ability)
        };
        assert_eq!(go(true, 26, "MOVE_EARTHQUAKE"), (true, 26), "LEVITATE ignored, and back after the move");
        assert_eq!(go(false, 26, "MOVE_EARTHQUAKE"), (false, 26), "FireRed's form: nothing breaks it");
        assert_eq!(go(true, 11, "MOVE_WATER_GUN"), (true, 11), "WATER ABSORB ignored");
        assert_eq!(go(true, 0, "MOVE_EARTHQUAKE"), (true, 0), "no ability, the move lands as ever");
        let mut b = Battle::new(&d, 1);
        (b.flags, b.modern_abilities) = (3, true);
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
        b.mons[0].ability = 104;
        b.mons[1] = mon(&d, "Rattata", 20, &["MOVE_GROWL"], &all);
        b.mons[1].ability = 9;
        assert!(mold_breaker_aside(&mut b, 0).is_empty() && b.mons[1].ability == 9, "STATIC is not breakable");
        b.log.clear();
        start_ability(&mut b, &all, 0).unwrap();
        assert!(b.log.iter().any(|l| l.replace('\n', " ").contains("breaks the mold!")), "{:?}", b.log);
        b.modern_abilities = false;
        b.log.clear();
        start_ability(&mut b, &all, 0).unwrap();
        assert!(b.log.is_empty(), "FireRed's form says nothing: {:?}", b.log);
    }

    /// AB-1, AB-9 (G2): PARENTAL BOND (data/abilities.ts 3171-3188; sim/battle-actions.ts 1796-1800): a damaging single-target
    /// move hits twice, the second at a quarter of the damage, "Hit 2 time(s)!" after; a status move and a foe's move are as
    /// before; FireRed's form has no such ability (the number does nothing).
    #[test]
    fn parental_bond_hits_twice_the_second_at_a_quarter() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        let go = |modern: bool, ability: u8, m: &str| {
            let mut b = Battle::new(&d, 1);
            (b.flags, b.modern_abilities, b.modern_formula) = (3, modern, true);
            b.mons[0] = mon(&d, "Rattata", 20, &[m], &all);
            b.mons[0].ability = ability;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = 0;
            (b.mons[1].stats[0], b.mons[1].hp) = (999, 999);
            b.log.clear();
            told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
            (999 - b.mons[1].hp, b.log.iter().any(|l| l.contains("Hit 2 time(s)!")))
        };
        let (plain, said) = go(true, 50, "MOVE_TACKLE");
        assert!(plain > 8 && !said, "the plain hit: {plain}");
        let (total, said) = go(true, 185, "MOVE_TACKLE");
        let second = total - plain;
        assert!(said, "its count said");
        assert!((i32::from(plain) / 4 - i32::from(second)).abs() <= 2, "a quarter of {plain}: {second}");
        assert_eq!(go(false, 185, "MOVE_TACKLE"), (plain, false), "FireRed's form has no PARENTAL BOND");
        assert_eq!(go(true, 185, "MOVE_GROWL"), (0, false), "a status move hits once, as it did");
    }

    /// AB-1, AB-6 (a), AB-9: STENCH adds a flinch at 10% to every move of its holder that is not a status move and has no
    /// flinch of its own, today (data/abilities.ts 4603-4619, the simulator's secondary roll: below 10 of 100); FireRed's STENCH
    /// adds nothing (mods/gen4/abilities.ts 473). The target flinches only if it moves later, SHIELD DUST stops it, and a
    /// move that flinches already draws no second roll.
    #[test]
    fn stench_adds_a_flinch_today_only() {
        let (d, all) = data();
        let go = |modern: bool, m: &str, roll: u64, later: bool, foe_ability: u8| {
            let mut b = Battle::new(&d, 1);
            b.flags = 3;
            b.modern_abilities = modern;
            b.mons[0] = mon(&d, "Rattata", 20, &[m], &all);
            b.mons[0].ability = 1;
            b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
            b.mons[1].ability = foe_ability;
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            let used = told_move(&mut b, &all, 0, later, serde_json::json!({ "secondary": roll })).unwrap();
            (b.mons[1].status2 & (1 << 3) != 0, used.iter().filter(|u| *u == "secondary").count())
        };
        // The edge of 10 in 100: the roll 9 flinches, 10 does not, today; never in FireRed's form (one draw, the move's own).
        assert_eq!(go(true, "MOVE_TACKLE", 9, true, 0), (true, 2));
        assert_eq!(go(true, "MOVE_TACKLE", 10, true, 0), (false, 2));
        assert_eq!(go(true, "MOVE_TACKLE", 0, true, 0), (true, 2));
        assert_eq!(go(false, "MOVE_TACKLE", 0, true, 0), (false, 1));
        assert_eq!(go(false, "MOVE_TACKLE", 9, true, 0), (false, 1));
        // The target already moved: no flinch. SHIELD DUST keeps a secondary effect off.
        assert!(!go(true, "MOVE_TACKLE", 0, false, 0).0, "it moved already");
        assert!(!go(true, "MOVE_TACKLE", 0, true, 19).0, "SHIELD DUST");
        // A status move gets none (SAND-ATTACK); a move with a flinch of its own draws one roll and flinches in both forms.
        assert_eq!(go(true, "MOVE_SAND_ATTACK", 0, true, 0), (false, 0));
        for modern in [false, true] {
            assert_eq!(go(modern, "MOVE_BITE", 0, true, 0), (true, 1), "BITE's own flinch, modern {modern}");
        }
    }

    /// D-222: a battle is the engine's only when both Pokémon in it have abilities built whole; OVERGROW, BLAZE,
    /// TORRENT and SWARM give half again the power of their type's move at a third of the most HP or less.
    #[test]
    fn the_ability_gate_and_the_pinch_boosts() {
        let (d, all) = data();
        let mut b = Battle::new(&d, 1);
        b.mons[0].ability = 65;
        b.mons[1].ability = 51;
        assert!(abilities_whole(&b));
        b.mons[1].ability = (1u8..=255).find(|a| !ability_whole(*a)).expect("an ability not built"); // one the list lacks
        assert!(!abilities_whole(&b));
        let hit = |m: &str, ability: u8, hp: u16| {
            let mut b = Battle::new(&d, 9);
            b.flags = 3;
            b.mons[0] = mon(&d, "Bulbasaur", 40, &[m], &all);
            b.mons[0].ability = ability;
            b.mons[0].stats[0] = 90;
            b.mons[0].hp = hp;
            b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
            b.mons[1].types = [0, 0];
            b.mons[1].ability = 4; // BATTLE ARMOR: no critical hit
            b.mons[1].stats[0] = 999;
            b.mons[1].hp = 999;
            run_move(&mut b, &all, 0, 0).unwrap();
            999 - b.mons[1].hp
        };
        for (m, ability) in [("MOVE_VINE_WHIP", 65), ("MOVE_EMBER", 66), ("MOVE_WATER_GUN", 67), ("MOVE_LEECH_LIFE", 68)] {
            let (full, pinch, at_third) = (hit(m, ability, 90), hit(m, ability, 31), hit(m, ability, 30));
            assert!(full > 0 && pinch == full && at_third > full * 4 / 3, "{m}: {full} {pinch} {at_third}");
            assert_eq!(hit(m, 0, 30), full, "{m} without the ability");
        }
    }

    /// The engine says which moves it can run today. E-1b (D-361, D-370): every one of FireRed's moves now does, so
    /// the sweep's count of FireRed moves off the engine is zero; a command not built is still named, not guessed
    /// (with a shorter list of built commands, TACKLE's script names what is missing).
    #[test]
    fn a_command_not_built_yet_is_named_not_guessed() {
        let (_d, all) = data();
        let off: Vec<&String> = all.moves.keys().filter(|m| m.as_str() != "MOVE_NONE" && !runs_today(&all, m)).collect();
        println!("E-1b: {} of FireRed's moves off the engine", off.len());
        assert!(off.is_empty(), "off the engine: {off:?}");
        let named = missing(&all, "MOVE_TACKLE", &["attackcanceler"]);
        assert!(named.iter().any(|c| c.starts_with("accuracycheck")), "{named:?}");
    }

    /// FV-6d: the Alolan forms' abilities act in a battle, whichever rule set it follows (FV-6f: one already owned keeps it).
    /// TANGLING HAIR lowers a contact attacker's SPEED, and says so; none for a move without contact.
    #[test]
    fn tangling_hair_lowers_the_speed_of_a_contact_attacker() {
        let (d, all) = data();
        for modern in [false, true] {
            let go = |m: &str| {
                let mut b = Battle::new(&d, 1);
                b.flags = 3;
                b.modern_abilities = modern;
                b.mons[0] = mon(&d, "Rattata", 20, &[m], &all);
                b.mons[0].ability = 0;
                b.mons[1] = mon(&d, "Diglett_Alola", 20, &["MOVE_GROWL"], &all);
                b.mons[1].ability = 221;
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
                told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
                b
            };
            let b = go("MOVE_TACKLE");
            assert_eq!(b.mons[0].stages[2], 5, "SPEED one down (modern {modern}): {:?}", b.log);
            assert!(b.log.iter().any(|l| l.contains("SPEED fell")), "{:?}", b.log);
            assert_eq!(go("MOVE_EMBER").mons[0].stages[2], 6, "no contact, no change");
        }
    }

    /// FV-6d: POISON TOUCH poisons the target of its holder's contact move, 3 in 10 (the roll below 30 of 100), and SHIELD DUST stops it.
    #[test]
    fn poison_touch_poisons_on_contact_at_three_in_ten() {
        let (d, all) = data();
        for modern in [false, true] {
            let go = |m: &str, roll: u16, shield: bool| {
                let mut b = Battle::new(&d, 1);
                under_rules(&mut b, modern);
                b.mons[0] = mon(&d, "Grimer_Alola", 20, &[m], &all);
                b.mons[0].ability = 143;
                b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
                b.mons[1].ability = if shield { 19 } else { 0 };
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
                told_move(&mut b, &all, 0, false, serde_json::json!({ "secondary": roll })).unwrap();
                b
            };
            let b = go("MOVE_TACKLE", 29, false);
            assert_ne!(b.mons[1].status & (1 << 3), 0, "poisoned at the roll 29: {:?}", b.log);
            assert!(b.log.iter().any(|l| l.contains("was poisoned")), "{:?}", b.log);
            assert_eq!(go("MOVE_TACKLE", 30, false).mons[1].status, 0, "not at 30");
            assert_eq!(go("MOVE_EMBER", 0, false).mons[1].status & (1 << 3), 0, "no contact, no poison");
            assert_eq!(go("MOVE_TACKLE", 0, true).mons[1].status, 0, "SHIELD DUST stops it");
        }
    }

    /// FV-6d: CURSED BODY disables the move that hit its holder, 3 in 10, contact or not, and not again while one is disabled.
    #[test]
    fn cursed_body_disables_the_move_that_hit_it() {
        let (d, all) = data();
        for modern in [false, true] {
            let go = |m: &str, roll: u16| {
                let mut b = Battle::new(&d, 1);
                under_rules(&mut b, modern);
                b.mons[0] = mon(&d, "Rattata", 20, &[m, "MOVE_GROWL"], &all);
                b.mons[0].ability = 0;
                b.mons[1] = mon(&d, "Marowak_Alola", 20, &["MOVE_GROWL"], &all);
                b.mons[1].ability = 130;
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
                told_move(&mut b, &all, 0, false, serde_json::json!({ "onDamagingHit:3/10": roll, "durationCallback:2-6": 3 })).unwrap();
                b
            };
            let b = go("MOVE_EMBER", 2);
            assert_eq!(b.disabled_move[0].as_deref(), Some("MOVE_EMBER"), "{:?}", b.log);
            assert!(b.log.iter().any(|l| l.contains("EMBER") && l.contains("disabled")), "{:?}", b.log);
            assert_eq!(go("MOVE_EMBER", 3).disabled_move[0], None, "not at 3 of 10");
            assert_eq!(go("MOVE_GROWL", 0).disabled_move[0], None, "a move that did no damage");
        }
    }

    /// FV-6d: FRISK names each foe's held item as its holder comes in, and nothing for a foe with none.
    #[test]
    fn frisk_names_the_foes_item_on_coming_in() {
        let (d, all) = data();
        for modern in [false, true] {
            let go = |item: bool| {
                let mut b = Battle::new(&d, 1);
                under_rules(&mut b, modern);
                b.mons[0] = mon(&d, "Exeggutor_Alola", 40, &["MOVE_TACKLE"], &all);
                b.mons[0].ability = 119;
                b.mons[1] = mon(&d, "Pidgey", 20, &["MOVE_GROWL"], &all);
                if item {
                    b.mons[1].held_item = Some("ITEM_ORAN_BERRY".into());
                    b.mons[1].held_item_name = "ORAN BERRY".into();
                }
                battle_start(&mut b, &all).unwrap();
                b.log
            };
            assert!(go(true).iter().any(|l| l == "EXEGGUTOR frisked Foe PIDGEY
and found its ORAN BERRY!"), "{:?}", go(true));
            assert!(!go(false).iter().any(|l| l.contains("frisked")));
        }
    }

    /// FV-6d: GLUTTONY eats a quarter-HP berry at half HP.
    #[test]
    fn gluttony_eats_the_pinch_berries_at_half_hp() {
        let (d, all) = data();
        let core = crate::core::Data::source();
        let liechi = crate::engine_items::held(&core, "ITEM_LIECHI_BERRY").unwrap();
        let go = |ability: u8, hp: u16| {
            let mut m = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
            m.ability = ability;
            m.stats[0] = 100;
            m.hp = hp;
            crate::engine_items::normal(&mut m, &liechi, false, |_| 35, |_| false).is_some()
        };
        assert!(go(82, 50) && !go(0, 50), "at half HP only the GLUTTONY holder eats it");
        assert!(go(0, 25) && go(82, 25), "at a quarter both do");
        assert!(!go(82, 51));
    }

    /// FV-6d: HUSTLE, FireRed's own: half again the ATTACK of a physical move, and its accuracy at 80 in 100.
    #[test]
    fn hustle_raises_the_attack_and_lowers_the_accuracy() {
        let (d, all) = data();
        let plain = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
        let mut hustler = plain.clone();
        hustler.ability = 55;
        let foe = mon(&d, "Pidgey", 30, &["MOVE_GROWL"], &all);
        let (a, b) = (battle::base_damage_in(&plain, &foe, 40, 0, false, true, 0, false), battle::base_damage_in(&hustler, &foe, 40, 0, false, true, 0, false));
        assert!(b > a, "{a} {b}");
        let tackle = &d.moves["MOVE_TACKLE"];
        let hits = |hustle: bool| {
            let mut rng = battle::Rng { state: 7, calls: 0 };
            (0..4000).filter(|_| battle::accuracy_roll_hustle(tackle, 1, 3, &plain, &foe, &mut rng, 0, None, hustle)).count()
        };
        let (full, slow) = (hits(false), hits(true));
        assert!(full > slow + 400, "{full} {slow}");
    }

    /// FV-6, FV-7, V2 (real path): a Pokemon of an Alolan form, made as a trade makes it, enters a battle with its form's own
    /// ability (the bit of its personality value picks the second: TANGLING HAIR), and the ability acts on the foe's contact move.
    #[test]
    fn an_alolan_pokemon_battles_with_its_form_s_ability() {
        let (d, all) = data();
        let core = crate::core::Data::source();
        let mut rng = crate::core::Rng { state: 5, calls: 0 };
        let diglett = core.ids["SPECIES_DIGLETT"];
        let mut p = crate::core::Pokemon::create_form(&core, &mut rng, diglett, crate::forms::ALOLAN, 20, 31, Some(0x1A2B3C01), crate::core::OtId::Player, 12345).unwrap();
        p.ability_num = 1;
        let me = battle::Mon::from_pokemon(&d, &core, &p).unwrap();
        assert_eq!(me.ability, 221, "the second of the form's two, TANGLING HAIR");
        assert_eq!(me.name, "DIGLETT", "its kind's name");
        let mut b = Battle::new(&d, 1);
        b.flags = 3;
        b.mons[0] = mon(&d, "Rattata", 20, &["MOVE_TACKLE"], &all);
        b.mons[0].ability = 0;
        b.mons[1] = me;
        b.mons[1].stats[0] = 999;
        b.mons[1].hp = 999;
        told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
        assert_eq!(b.mons[0].stages[2], 5, "the Alolan DIGLETT's ability lowered the attacker's SPEED: {:?}", b.log);
    }

    /// A battle of one rule set: FireRed's (`modern` false) or the newest games' (`modern` true), the flags the engine reads.
    fn under_rules(b: &mut Battle, modern: bool) {
        (b.flags, b.modern_abilities, b.modern_details, b.split, b.modern_status, b.modern_crit) = (3, modern, modern, modern, modern, modern);
    }

    /// FV-6d, FV-6f through the battle (a move run through the engine, both rule sets): TECHNICIAN gives a power of 60 or less
    /// half again its damage (a power over 60 gets none); FUR COAT takes a physical hit's damage to under two thirds of what
    /// it would be (a special one is the same); an Alolan form's own ability needs no rule to work.
    #[test]
    fn technician_and_fur_coat_act_in_a_battle_under_both_rule_sets() {
        let (d, all) = data();
        for modern in [false, true] {
            let hit = |attacker_ability: u8, mv: &str, foe_ability: u8| {
                let mut b = Battle::new(&d, 9);
                under_rules(&mut b, modern);
                b.mons[0] = mon(&d, "Meowth_Alola", 40, &[mv], &all);
                b.mons[0].ability = attacker_ability;
                b.mons[1] = mon(&d, "Persian_Alola", 40, &["MOVE_GROWL"], &all);
                b.mons[1].types = [0, 0];
                b.mons[1].ability = foe_ability;
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
                told_move(&mut b, &all, 0, false, serde_json::json!({})).unwrap();
                999 - b.mons[1].hp
            };
            let (plain, tech) = (hit(0, "MOVE_SCRATCH", 0), hit(101, "MOVE_SCRATCH", 0));
            assert!(plain > 0 && tech * 10 >= plain * 13, "TECHNICIAN on SCRATCH (modern {modern}): {plain} {tech}");
            let (plain, tech) = (hit(0, "MOVE_SLASH", 0), hit(101, "MOVE_SLASH", 0));
            assert_eq!(plain, tech, "a power of 70 gets none (modern {modern})");
            let (plain, coat) = (hit(0, "MOVE_SCRATCH", 0), hit(0, "MOVE_SCRATCH", 169));
            assert!(coat * 10 <= plain * 6, "FUR COAT on a physical hit (modern {modern}): {plain} {coat}");
            let (plain, coat) = (hit(0, "MOVE_EMBER", 0), hit(0, "MOVE_EMBER", 169));
            assert_eq!(plain, coat, "FUR COAT leaves a special hit (modern {modern})");
        }
    }

    /// IRON FIST (an added ability, the simulator's data/abilities.ts ironfist: a punching move's power 4915/4096) through the
    /// battle: FIRE PUNCH hits about a fifth harder, a move that is no punch (EMBER) is as it was, and under FireRed's rules the
    /// ability does nothing. The three abilities of this piece stand on the whole-built list.
    #[test]
    fn iron_fist_acts_on_a_punch_under_modern_abilities_only() {
        let (d, all) = data();
        for modern in [false, true] {
            let rules = if modern { all.with_modern_numbers().unwrap() } else { all.clone() };
            let hit = |ability: u8, mv: &str| {
                let mut b = Battle::new(&d, 9);
                under_rules(&mut b, modern);
                b.mons[0] = mon(&d, "Pidgey", 40, &[mv], &all);
                b.mons[0].ability = ability;
                b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
                b.mons[1].types = [0, 0];
                b.mons[1].ability = 0;
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
                told_move(&mut b, &rules, 0, false, serde_json::json!({})).unwrap();
                999 - b.mons[1].hp
            };
            let (plain, fist) = (hit(0, "MOVE_FIRE_PUNCH"), hit(89, "MOVE_FIRE_PUNCH"));
            if modern {
                assert!(plain > 0 && fist * 100 >= plain * 115 && fist * 100 <= plain * 125, "IRON FIST on FIRE PUNCH: {plain} {fist}");
            } else {
                assert_eq!(plain, fist, "FireRed's abilities have no IRON FIST");
            }
            assert_eq!(hit(0, "MOVE_EMBER"), hit(89, "MOVE_EMBER"), "no punch, no change (modern {modern})");
        }
        for ability in [86, 89, 76] {
            assert!(ability_whole(ability), "ability {ability} is on the whole-built list");
        }
    }

    /// FV-6d, FV-6f through the battle: HUSTLE gives a physical move half again its damage (a special one none) and takes its
    /// accuracy to 80 in 100 (a told roll of 80 hits, 81 misses; without it 100 hits), under both rule sets.
    #[test]
    fn hustle_acts_in_a_battle_under_both_rule_sets() {
        let (d, all) = data();
        for modern in [false, true] {
            let go = |ability: u8, mv: &str, roll: u16| {
                let mut b = Battle::new(&d, 9);
                under_rules(&mut b, modern);
                b.mons[0] = mon(&d, "Raichu_Alola", 40, &[mv], &all);
                b.mons[0].ability = ability;
                b.mons[1] = mon(&d, "Pidgey", 40, &["MOVE_GROWL"], &all);
                b.mons[1].ability = 4;
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
                told_move(&mut b, &all, 0, false, serde_json::json!({ "hit": roll })).unwrap();
                999 - b.mons[1].hp
            };
            let (plain, hustle) = (go(0, "MOVE_TACKLE", 0), go(55, "MOVE_TACKLE", 0));
            assert!(plain > 0 && hustle * 10 >= plain * 13, "ATTACK x1.5 (modern {modern}): {plain} {hustle}");
            assert_eq!(go(0, "MOVE_EMBER", 0), go(55, "MOVE_EMBER", 0), "a special move none (modern {modern})");
            // The highest told roll that still hits is the accuracy the move has: HUSTLE's is four fifths of the plain one.
            let reach = |ability: u8| (1..=100u16).rev().find(|roll| go(ability, "MOVE_TACKLE", *roll) > 0).unwrap_or(0);
            let (plain, slowed) = (reach(0), reach(55));
            assert!(plain >= 90 && slowed == plain * 80 / 100, "accuracy at 80 in 100 (modern {modern}): {plain} {slowed}");
        }
    }

    /// FV-6d through the battle: GLUTTONY makes its holder eat a LIECHI BERRY at under half HP at the end of the turn (a
    /// quarter is the other's), both rule sets.
    #[test]
    fn gluttony_eats_its_berry_in_a_battle_under_both_rule_sets() {
        let (d, all) = data();
        for modern in [false, true] {
            let go = |ability: u8| {
                let mut b = Battle::new(&d, 5);
                under_rules(&mut b, modern);
                b.is_wild = true;
                b.mons[0] = mon(&d, "Rattata", 30, &["MOVE_TACKLE"], &all);
                b.mons[0].ability = ability;
                b.mons[0].hp = b.mons[0].stats[0] * 2 / 5;
                b.mons[0].held_item = Some("ITEM_LIECHI_BERRY".into());
                b.mons[0].held_item_name = "LIECHI BERRY".into();
                b.mons[1] = mon(&d, "Pidgey", 30, &["MOVE_TACKLE"], &all);
                end_of_turn(&mut b, &all).unwrap();
                b
            };
            let (eaten, kept) = (go(82), go(0));
            assert_eq!((eaten.mons[0].stages[0], eaten.mons[0].held_item.as_deref()), (7, None), "modern {modern}: {:?}", eaten.log);
            assert_eq!((kept.mons[0].stages[0], kept.mons[0].held_item.as_deref()), (6, Some("ITEM_LIECHI_BERRY")), "modern {modern}");
        }
    }

    /// FV-6d through the battle: SNOW CLOAK takes an attacker's accuracy to 80 in 100 in hail (a told roll of 80 hits, 81 misses)
    /// and not otherwise, both rule sets.
    #[test]
    fn snow_cloak_acts_in_a_battle_under_both_rule_sets() {
        let (d, all) = data();
        for modern in [false, true] {
            let go = |ability: u8, hail: bool, roll: u16| {
                let mut b = Battle::new(&d, 9);
                under_rules(&mut b, modern);
                if hail {
                    b.weather = WEATHER_HAIL;
                }
                b.mons[0] = mon(&d, "Rattata", 40, &["MOVE_TACKLE"], &all);
                b.mons[0].ability = 0;
                b.mons[1] = mon(&d, "Vulpix_Alola", 40, &["MOVE_GROWL"], &all);
                b.mons[1].types = [0, 0];
                b.mons[1].ability = ability;
                b.mons[1].stats[0] = 999;
                b.mons[1].hp = 999;
                told_move(&mut b, &all, 0, false, serde_json::json!({ "hit": roll })).unwrap();
                999 - b.mons[1].hp
            };
            let reach = |ability: u8, hail: bool| (1..=100u16).rev().find(|roll| go(ability, hail, *roll) > 0).unwrap_or(0);
            let plain = reach(0, false);
            assert!(plain >= 90, "{plain}");
            assert_eq!(reach(81, false), plain, "no hail, no cloak (modern {modern})");
            assert_eq!(reach(0, true), plain, "no ability, no cloak (modern {modern})");
            let cloaked = reach(81, true);
            assert!(cloaked * 100 >= plain * 79 && cloaked * 100 <= plain * 81, "accuracy at 3277 in 4096 in hail (modern {modern}): {plain} {cloaked}");
        }
    }

    // 0.17.2, the abilities of the kinds past 151: each through the real battle path (run_move_in_turn, switch_in_effects).

    /// A battle of two mons at level 50 (battler 0 the user), the foe's and the user's abilities set, rule set chosen; a fixed seed.
    fn ab386_battle(d: &battle::Data, all: &BattleData, seed: u32, modern: bool, user: (&str, u8, &[&str]), foe: (&str, u8)) -> Battle {
        let mut b = Battle::new(d, seed);
        (b.flags, b.modern_abilities) = (3, modern);
        b.mons[0] = mon(d, user.0, 50, user.2, all);
        b.mons[0].ability = user.1;
        b.mons[1] = mon(d, foe.0, 50, &["MOVE_GROWL"], all);
        b.mons[1].ability = foe.1;
        b.log.clear();
        b
    }

    /// The damage the user's first move does at the foe in a fresh battle on one seed (the same seed gives the same rolls).
    fn ab386_damage(d: &battle::Data, all: &BattleData, modern: bool, user: (&str, u8, &[&str]), foe: (&str, u8), status: u32) -> u16 {
        let mut b = ab386_battle(d, all, 7, modern, user, foe);
        b.mons[1].status = status;
        let out = run_move_in_turn(&mut b, all, 0, 0, true).unwrap();
        assert!(out.hit && out.damage > 0, "the move hit: {:?} {:?}", out, b.log);
        out.damage
    }

    /// DRIZZLE and SAND STREAM as their holder comes in, like DROUGHT: FireRed's form the weather for good (a temporary one becomes
    /// permanent), today's five turns and nothing when that weather is up; each said once.
    #[test]
    fn ab386_drizzle_and_sand_stream_by_form() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        for (ability, group, temporary, permanent) in [(2u8, WEATHER_RAIN, 1u16, 1u16 << 2), (45, WEATHER_SANDSTORM, 1 << 3, 1 << 4)] {
            let come_in = |modern: bool, before: (u16, u8), via_start: bool| {
                let mut b = ab386_battle(&d, &all, 1, modern, ("Rattata", ability, &["MOVE_TACKLE"]), ("Pidgey", 0));
                (b.weather, b.weather_turns) = before;
                if via_start { start_ability(&mut b, &all, 0).unwrap() } else { switch_in_effects(&mut b, &all, 0).unwrap() }
                (b.weather, b.weather_turns, b.log.len())
            };
            for via_start in [false, true] {
                assert_eq!(come_in(false, (0, 0), via_start), (temporary | permanent, 0, 1), "FireRed: for good, said ({ability})");
                assert_eq!(come_in(true, (0, 0), via_start), (temporary, 5, 1), "today: five turns ({ability})");
                assert_eq!(come_in(false, (temporary, 2), via_start), (temporary | permanent, 2, 1), "FireRed: a temporary one becomes permanent ({ability})");
                assert_eq!(come_in(true, (temporary, 2), via_start), (temporary, 2, 0), "today: it is up already ({ability})");
                assert_eq!(come_in(false, (permanent, 0), via_start).2, 0, "FireRed: permanent already, nothing ({ability})");
                // The decomp sets permanent + temporary only: RAIN's downpour bit (0b10) stays clear (battle_util.c 1750).
                assert_eq!(come_in(false, (0, 0), via_start).0 & 0b10, 0, "no downpour bit ({ability})");
                assert_eq!(come_in(true, (WEATHER_HAIL, 3), via_start).0, temporary, "another weather is replaced ({ability})");
            }
        }
    }

    /// HUGE POWER and PURE POWER double the ATTACK of a physical move (pokemon.c 2437-2438), not a special move's.
    #[test]
    fn ab386_huge_and_pure_power_double_attack() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        for modern in [false, true] {
            let plain = ab386_damage(&d, &all, modern, ("Machop", 62, &["MOVE_TACKLE"]), ("Snorlax", 0), 0);
            for ability in [37u8, 74] {
                let doubled = ab386_damage(&d, &all, modern, ("Machop", ability, &["MOVE_TACKLE"]), ("Snorlax", 0), 0);
                assert!(doubled * 10 >= plain * 17 && doubled * 10 <= plain * 21, "physical doubled ({ability}, modern {modern}): {plain} {doubled}");
                let special_plain = ab386_damage(&d, &all, modern, ("Machop", 0, &["MOVE_WATER_GUN"]), ("Snorlax", 0), 0);
                let special = ab386_damage(&d, &all, modern, ("Machop", ability, &["MOVE_WATER_GUN"]), ("Snorlax", 0), 0);
                assert_eq!(special, special_plain, "a special move is not doubled ({ability}, modern {modern})");
            }
        }
    }

    /// MARVEL SCALE: a physical move's DEFENSE x1.5 at a holder with a status, not without one, not a special move's.
    #[test]
    fn ab386_marvel_scale_needs_a_status() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        for modern in [false, true] {
            let plain = ab386_damage(&d, &all, modern, ("Machop", 0, &["MOVE_TACKLE"]), ("Milotic", 0), 8);
            let scaled = ab386_damage(&d, &all, modern, ("Machop", 0, &["MOVE_TACKLE"]), ("Milotic", 63), 8);
            assert!(scaled < plain && scaled * 10 >= plain * 6, "a poisoned holder takes less ({modern}): {plain} {scaled}");
            let healthy = ab386_damage(&d, &all, modern, ("Machop", 0, &["MOVE_TACKLE"]), ("Milotic", 63), 0);
            assert_eq!(healthy, ab386_damage(&d, &all, modern, ("Machop", 0, &["MOVE_TACKLE"]), ("Milotic", 0), 0), "no status, no change ({modern})");
            let special = ab386_damage(&d, &all, modern, ("Machop", 0, &["MOVE_WATER_GUN"]), ("Milotic", 63), 8);
            assert_eq!(special, ab386_damage(&d, &all, modern, ("Machop", 0, &["MOVE_WATER_GUN"]), ("Milotic", 0), 8), "special: no change ({modern})");
        }
    }

    /// PLUS and MINUS: FireRed's form (pokemon.c 2484-2487) is the SP. ATK x1.5 with the other ability on any battler of the field, a
    /// foe too; today's form (data/abilities.ts plus, minus) needs an ally, which a single battle has none of.
    #[test]
    fn ab386_plus_and_minus_by_form() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        let hit = |modern: bool, user: u8, foe: u8| ab386_damage(&d, &all, modern, ("Machop", user, &["MOVE_WATER_GUN"]), ("Snorlax", foe), 0);
        let plain = hit(false, 0, 0);
        for (user, foe) in [(57u8, 58u8), (58, 57)] {
            let paired = hit(false, user, foe);
            assert!(paired * 10 >= plain * 13 && paired * 10 <= plain * 17, "FireRed: x1.5 with the other on the field ({user},{foe}): {plain} {paired}");
            assert_eq!(hit(true, user, foe), hit(true, 0, 0), "today: a foe does not count ({user},{foe})");
            assert_eq!(hit(false, user, user), plain, "the same ability does not pair ({user})");
            assert_eq!(hit(false, user, 0), plain, "alone, nothing ({user})");
        }
        // A physical move is not changed.
        let phys = |user: u8, foe: u8| ab386_damage(&d, &all, false, ("Machop", user, &["MOVE_TACKLE"]), ("Snorlax", foe), 0);
        assert_eq!(phys(57, 58), phys(0, 0));
    }

    /// ROUGH SKIN: a contact move at the holder costs the attacker a sixteenth of its largest HP (FireRed), an eighth (today); a move
    /// without contact costs nothing.
    #[test]
    fn ab386_rough_skin_hurts_a_contact_attacker() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        for (modern, part) in [(false, 16u16), (true, 8)] {
            for (mv, hurt) in [("MOVE_TACKLE", true), ("MOVE_WATER_GUN", false)] {
                let mut b = ab386_battle(&d, &all, 7, modern, ("Machop", 0, &[mv]), ("Snorlax", 24));
                let (before, max) = (b.mons[0].hp, b.mons[0].stats[0]);
                let out = run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
                assert!(out.hit, "{:?}", b.log);
                let lost = before - b.mons[0].hp;
                assert_eq!(lost, if hurt { (max / part).max(1) } else { 0 }, "{mv}, modern {modern}: {:?}", b.log);
                assert_eq!(b.log.iter().any(|l| l.contains("ROUGH SKIN")), hurt, "{:?}", b.log);
            }
        }
    }

    /// COLOR CHANGE: a damaging hit that took effect makes the holder the move's type (once it is that type already, nothing).
    #[test]
    fn ab386_color_change_takes_the_hit_type() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        for modern in [false, true] {
            let mut b = ab386_battle(&d, &all, 7, modern, ("Machop", 0, &["MOVE_TACKLE", "MOVE_WATER_GUN", "MOVE_GROWL"]), ("Snorlax", 16));
            assert_eq!(b.mons[1].types, [0, 0]);
            let out = run_move_in_turn(&mut b, &all, 0, 1, true).unwrap();
            assert!(out.hit, "{:?}", b.log);
            assert_eq!(b.mons[1].types, [11, 11], "WATER GUN made it WATER ({modern}): {:?}", b.log);
            assert!(b.log.iter().any(|l| l.contains("COLOR CHANGE")), "{:?}", b.log);
            let before = b.log.len();
            run_move_in_turn(&mut b, &all, 0, 1, true).unwrap();
            assert!(!b.log[before..].iter().any(|l| l.contains("COLOR CHANGE")), "already WATER: no second line");
            // A status move (GROWL, power 0) changes nothing.
            run_move_in_turn(&mut b, &all, 0, 2, true).unwrap();
            assert_eq!(b.mons[1].types, [11, 11]);
        }
    }

    /// WONDER GUARD: only a super effective move touches the holder (a damaging move: a move without power is not stopped).
    #[test]
    fn ab386_wonder_guard_lets_only_super_effective_in() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        for modern in [false, true] {
            for (mv, lands) in [("MOVE_TACKLE", false), ("MOVE_QUICK_ATTACK", false), ("MOVE_THUNDER_SHOCK", true), ("MOVE_ROCK_THROW", true), ("MOVE_DRAGON_RAGE", false), ("MOVE_SEISMIC_TOSS", false)] {
                let mut seen_line = false;
                let mut landed = false;
                for seed in 1..60 {
                    let mut b = ab386_battle(&d, &all, seed, modern, ("Machop", 0, &[mv]), ("Pidgey", 25));
                    let before = b.mons[1].hp;
                    let out = run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
                    seen_line |= b.log.iter().any(|l| l.contains("WONDER GUARD"));
                    landed |= b.mons[1].hp < before;
                    if !lands {
                        assert_eq!(b.mons[1].hp, before, "{mv} seed {seed}: {:?} {:?}", out, b.log);
                    }
                }
                assert_eq!(landed, lands, "{mv} (modern {modern})");
                assert_eq!(seen_line, !lands, "{mv}: the ability is said when it stops the move (modern {modern})");
            }
        }
    }

    /// MAGMA ARMOR cures a freeze at once (battle_util.c 2129); WHITE SMOKE keeps a foe's STAT drop off (3989).
    #[test]
    fn ab386_magma_armor_and_white_smoke() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        for modern in [false, true] {
            let mut b = ab386_battle(&d, &all, 7, modern, ("Machop", 0, &["MOVE_TACKLE", "MOVE_GROWL"]), ("Snorlax", 40));
            b.mons[1].status = 1 << 5;
            run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
            assert_eq!(b.mons[1].status & (1 << 5), 0, "a frozen MAGMA ARMOR holder is cured ({modern}): {:?}", b.log);
            let mut b = ab386_battle(&d, &all, 7, modern, ("Machop", 0, &["MOVE_TACKLE", "MOVE_GROWL"]), ("Snorlax", 0));
            b.mons[1].status = 1 << 5;
            run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
            assert_ne!(b.mons[1].status & (1 << 5), 0, "no ability: still frozen ({modern})");
            let growl = |ability: u8| {
                let mut b = ab386_battle(&d, &all, 7, modern, ("Machop", 0, &["MOVE_GROWL"]), ("Snorlax", ability));
                let before = b.mons[1].stages;
                run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
                (before, b.mons[1].stages)
            };
            let (before, after) = growl(73);
            assert_eq!(before, after, "WHITE SMOKE stops the drop ({modern})");
            let (before, after) = growl(0);
            assert_ne!(before, after, "without it the drop lands ({modern})");
        }
    }

    /// FORECAST: a CASTFORM coming in takes the weather's look; AIR LOCK on the field stops the weather's effect (a rain that does
    /// not change it).
    #[test]
    fn ab386_forecast_and_air_lock() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        let mut b = ab386_battle(&d, &all, 1, false, ("Castform", 59, &["MOVE_TACKLE"]), ("Pidgey", 0));
        b.weather = WEATHER_RAIN;
        switch_in_effects(&mut b, &all, 0).unwrap();
        assert_eq!(b.mons[0].types, [11, 11], "rain: WATER");
        let mut b = ab386_battle(&d, &all, 1, false, ("Castform", 59, &["MOVE_TACKLE"]), ("Pidgey", 77));
        b.weather = WEATHER_RAIN;
        switch_in_effects(&mut b, &all, 0).unwrap();
        assert_ne!(b.mons[0].types, [11, 11], "AIR LOCK on the field: the rain has no effect");
    }

    /// Fable's read of #475, the damage paths beside the move's own: the confusion self-hit (FireRed's form) has HUGE POWER, PURE POWER,
    /// HUSTLE, GUTS and MARVEL SCALE; the trainer AI's damage has HUGE POWER, PURE POWER, PLUS and MINUS; EXPLOSION halves the DEFENSE
    /// after MARVEL SCALE; today's HUGE POWER and MARVEL SCALE are chains on the stat after its stage.
    #[test]
    fn ab386_damage_paths_beside_the_move() {
        let (d, fire) = data();
        let all = fire.with_modern_numbers().unwrap();
        // The self-hit.
        let hit = |ability: u8, status: u32| {
            let mut m = mon(&d, "Machop", 50, &["MOVE_TACKLE"], &all);
            m.ability = ability;
            m.status = status;
            battle::base_damage_self_hit(&m)
        };
        let plain = hit(0, 0);
        for ability in [37u8, 74] {
            let doubled = hit(ability, 0);
            assert!(doubled * 10 >= plain * 17 && doubled * 10 <= plain * 21, "{ability}: {plain} {doubled}");
        }
        assert!(hit(55, 0) > plain, "HUSTLE");
        assert!(hit(62, 8) > hit(0, 8), "GUTS with a status");
        assert!(hit(63, 8) < hit(0, 8), "MARVEL SCALE with a status, the Pokemon its own target");
        assert_eq!(hit(63, 0), plain);
        // Through the real path: a confused HUGE POWER holder hurts itself for more than a plain one, in FireRed's form only.
        let confused = |ability: u8, modern: bool| {
            let mut b = ab386_battle(&d, &all, 7, modern, ("Machop", ability, &["MOVE_TACKLE"]), ("Snorlax", 0));
            b.mons[0].status2 |= 3;
            for _ in 0..40 {
                let before = b.mons[0].hp;
                b.mons[0].hp = b.mons[0].stats[0];
                let _ = before;
                b.mons[0].status2 |= 3;
                run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
                if b.log.iter().any(|l| l.contains("hurt itself")) {
                    return b.mons[0].stats[0] - b.mons[0].hp;
                }
                b.log.clear();
            }
            panic!("never hurt itself");
        };
        assert!(confused(37, false) > confused(0, false), "FireRed's self-hit has HUGE POWER");
        assert_eq!(confused(37, true), confused(0, true), "today's confusion reads no ability");
        // The trainer AI.
        let ai = |user: &str, ability: u8, foe_ability: u8, mv: &str| {
            let mut u = mon(&d, user, 50, &[mv], &all);
            u.ability = ability;
            let mut f = mon(&d, "Snorlax", 50, &["MOVE_TACKLE"], &all);
            f.ability = foe_ability;
            ai_damage(&all, &u, &f, mv, false, 0, 0).unwrap()
        };
        let (p, h) = (ai("Machop", 0, 0, "MOVE_TACKLE"), ai("Machop", 37, 0, "MOVE_TACKLE"));
        assert!(h * 10 >= p * 17, "the AI sees HUGE POWER: {p} {h}");
        assert!(ai("Machop", 57, 58, "MOVE_WATER_GUN") * 10 >= ai("Machop", 0, 0, "MOVE_WATER_GUN") * 13, "the AI sees PLUS against MINUS");
        assert_eq!(ai("Machop", 57, 0, "MOVE_WATER_GUN"), ai("Machop", 0, 0, "MOVE_WATER_GUN"));
        // EXPLOSION at a statused MARVEL SCALE holder: DEFENSE 103 -> 154 -> 77, as a plain DEFENSE of 77 (not 51 -> 76).
        let boom = |ability: u8, status: u32, defense: u16| {
            let mut b = ab386_battle(&d, &all, 7, false, ("Machop", 0, &["MOVE_EXPLOSION"]), ("Milotic", ability));
            b.mons[1].status = status;
            b.mons[1].stats[2] = defense;
            b.mons[1].hp = b.mons[1].stats[0];
            run_move_in_turn(&mut b, &all, 0, 0, true).unwrap().damage
        };
        assert_eq!(boom(63, 8, 103), boom(0, 0, 154), "MARVEL SCALE first, then EXPLOSION's half (both read 77)");
        assert_ne!(boom(0, 0, 154), boom(0, 0, 152), "the check can tell 77 from 76");
        // Today's form: HUGE POWER and MARVEL SCALE on the stat after its stage.
        let today = |seed: u32, attack: (u16, u8, u8), defense: (u16, u8, u8, u32)| {
            let mut b = ab386_battle(&d, &all, seed, true, ("Machop", attack.2, &["MOVE_TACKLE"]), ("Snorlax", defense.2));
            (b.mons[0].stats[1], b.mons[0].stages[0]) = (attack.0, attack.1);
            (b.mons[1].stats[2], b.mons[1].stages[1], b.mons[1].status) = (defense.0, defense.1, defense.3);
            let out = run_move_in_turn(&mut b, &all, 0, 0, true).unwrap();
            (out.damage, out.critical)
        };
        // A seed without a critical hit (it ignores the target's raised stages) for both sides of each comparison.
        let same = |a: (u16, u8, u8), da: (u16, u8, u8, u32), b: (u16, u8, u8), db: (u16, u8, u8, u32)| {
            (1..60).any(|seed| {
                let (x, y) = (today(seed, a, da), today(seed, b, db));
                if !x.1 && !y.1 {
                    assert_eq!(x.0, y.0);
                    true
                } else {
                    false
                }
            })
        };
        assert!(same((101, 7, 37), (200, 6, 0, 0), (302, 6, 0), (200, 6, 0, 0)), "ATTACK 101 at +1: 151, then x2 = 302");
        assert!(same((200, 6, 0), (101, 7, 63, 8), (200, 6, 0), (226, 6, 0, 0)), "DEFENSE 101 at +1: 151, then x1.5 = 226");
    }
}

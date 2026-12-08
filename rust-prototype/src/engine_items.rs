//! Held items in battle, built whole against the original (D-275; BL-3039 items). Pure functions, one per place
//! the original reads a hold effect; the engine calls them (engine.rs is the Workhorse's, one line per hook).
//!
//! Part 1, in the order of research/held-items-ranking.md (who holds them in FireRed):
//! - the 17 type boosts (FIGHTING_POWER = BLACK BELT first; CalculateBaseDamage, pokemon.c 2450-2461);
//! - ItemBattleEffects ITEMEFFECT_NORMAL (battle_util.c 2552-2843): RESTORE_HP, RESTORE_PP, CURE_PAR, CURE_PSN,
//!   CURE_BRN, CURE_FRZ, CURE_SLP, CURE_CONFUSION, CURE_STATUS, CURE_ATTRACT;
//! - ItemBattleEffects ITEMEFFECT_MOVE_END (battle_util.c 2847-2992): the same cures after every move.
//!
//! Part 2: the four held effects part 1 left of the twenty FireRed's trainers and wild Pokemon hold (THICK_CLUB,
//! METAL_POWDER, FOCUS_BAND, LUCKY_EGG), the rest of the damage formula's item boosts (LIGHT_BALL, DEEP_SEA_TOOTH,
//! DEEP_SEA_SCALE, SOUL_DEW; CHOICE_BAND's Attack, whose move lock is not built yet), and LEFTOVERS.
//!
//! Where the original asks them (for the engine's calls):
//! - ITEMEFFECT_NORMAL with moveTurn FALSE at ENDTURN_ITEMS1 (battle_util.c 779-783), with moveTurn TRUE at
//!   ENDTURN_ITEMS2 (784-788) and in the fainted-actions state 6 (1211). moveTurn TRUE skips the HP and PP berries.
//! - ITEMEFFECT_MOVE_END for every battler at MOVEEND_ITEM_EFFECTS_ALL (battle_script_commands.c 4176-4181).
//! - The type boost inside the damage formula, before the other item boosts (pokemon.c 2450-2462).
//! Each berry's script removes the item (removeitem in every one, data/battle_scripts_1.s 4212-4321).

use crate::battle::Mon;

/// A held item's hold effect and its parameter (ItemId_GetHoldEffect, ItemId_GetHoldEffectParam).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub effect: String,
    pub param: u8,
}

/// The hold effects built so far (for the gate of BATTLE-every-move-in-one-go.md section 5c, as D-222 does for
/// abilities: a battle is the engine's only when every held item in it has a built effect; HOLD_EFFECT_NONE always
/// counts as built).
pub const BUILT: &[&str] = &[
    // Part 1: the 17 type boosts.
    "HOLD_EFFECT_BUG_POWER", "HOLD_EFFECT_STEEL_POWER", "HOLD_EFFECT_GROUND_POWER", "HOLD_EFFECT_ROCK_POWER",
    "HOLD_EFFECT_GRASS_POWER", "HOLD_EFFECT_DARK_POWER", "HOLD_EFFECT_FIGHTING_POWER", "HOLD_EFFECT_ELECTRIC_POWER",
    "HOLD_EFFECT_WATER_POWER", "HOLD_EFFECT_FLYING_POWER", "HOLD_EFFECT_POISON_POWER", "HOLD_EFFECT_ICE_POWER",
    "HOLD_EFFECT_GHOST_POWER", "HOLD_EFFECT_PSYCHIC_POWER", "HOLD_EFFECT_FIRE_POWER", "HOLD_EFFECT_DRAGON_POWER",
    "HOLD_EFFECT_NORMAL_POWER",
    // Part 1: the HP, PP and status berries.
    "HOLD_EFFECT_RESTORE_HP", "HOLD_EFFECT_RESTORE_PP", "HOLD_EFFECT_CURE_PAR", "HOLD_EFFECT_CURE_PSN",
    "HOLD_EFFECT_CURE_BRN", "HOLD_EFFECT_CURE_FRZ", "HOLD_EFFECT_CURE_SLP", "HOLD_EFFECT_CURE_CONFUSION",
    "HOLD_EFFECT_CURE_STATUS", "HOLD_EFFECT_CURE_ATTRACT",
    // Part 2 (CHOICE_BAND's Attack is in stat_items; it is listed with its lock, part 5).
    "HOLD_EFFECT_THICK_CLUB", "HOLD_EFFECT_METAL_POWDER", "HOLD_EFFECT_LIGHT_BALL", "HOLD_EFFECT_DEEP_SEA_TOOTH",
    "HOLD_EFFECT_DEEP_SEA_SCALE", "HOLD_EFFECT_SOUL_DEW", "HOLD_EFFECT_FOCUS_BAND", "HOLD_EFFECT_LUCKY_EGG",
    "HOLD_EFFECT_LEFTOVERS",
    // Part 3: the berries of ItemBattleEffects left, and WHITE HERB.
    "HOLD_EFFECT_CONFUSE_SPICY", "HOLD_EFFECT_CONFUSE_DRY", "HOLD_EFFECT_CONFUSE_SWEET", "HOLD_EFFECT_CONFUSE_BITTER",
    "HOLD_EFFECT_CONFUSE_SOUR", "HOLD_EFFECT_ATTACK_UP", "HOLD_EFFECT_DEFENSE_UP", "HOLD_EFFECT_SPEED_UP",
    "HOLD_EFFECT_SP_ATTACK_UP", "HOLD_EFFECT_SP_DEFENSE_UP", "HOLD_EFFECT_CRITICAL_UP", "HOLD_EFFECT_RANDOM_STAT_UP",
    "HOLD_EFFECT_RESTORE_STATS",
    // Part 4: turn order, accuracy, critical hits, KING'S ROCK, SHELL BELL.
    "HOLD_EFFECT_QUICK_CLAW", "HOLD_EFFECT_EVASION_UP", "HOLD_EFFECT_SCOPE_LENS", "HOLD_EFFECT_LUCKY_PUNCH",
    "HOLD_EFFECT_STICK", "HOLD_EFFECT_FLINCH", "HOLD_EFFECT_SHELL_BELL",
    // Part 5: CHOICE_BAND's move lock (its Attack was part 2's); MACHO_BRACE (speed, EVs); EXP_SHARE.
    "HOLD_EFFECT_CHOICE_BAND", "HOLD_EFFECT_MACHO_BRACE", "HOLD_EFFECT_EXP_SHARE",
    // Part 5c: those whose effect is read outside the battle's turns: AMULET COIN (Battle::prize_doubled), SMOKE BALL
    // (Mon::smoke_ball, read by the run), SOOTHE BELL (friendship_delta), EVERSTONE (Data::evolution_target), CLEANSE
    // TAG (encounter.rs, by its item as wild_encounter.c does).
    "HOLD_EFFECT_DOUBLE_PRIZE", "HOLD_EFFECT_CAN_ALWAYS_RUN", "HOLD_EFFECT_FRIENDSHIP_UP", "HOLD_EFFECT_PREVENT_EVOLVE",
    "HOLD_EFFECT_REPEL",
    // E-1c: hold effects no battle code reads (DRAGON SCALE and UP-GRADE are for trade evolution only: no line of
    // pokefirered's battle code names them), so holding one changes nothing in battle and the battle stays the engine's.
    "HOLD_EFFECT_DRAGON_SCALE", "HOLD_EFFECT_UP_GRADE",
];

/// Whether a held item's effect is built (the gate's question); no item or HOLD_EFFECT_NONE is.
pub fn built(held: Option<&Held>) -> bool {
    held.is_none_or(|h| BUILT.contains(&h.effect.as_str()))
}

/// The hold effect of `item` (an ITEM_ id) from the core data's items (items.json's holdEffect and
/// holdEffectParam, imported whole by tools/import_core.py). None for no item or HOLD_EFFECT_NONE.
pub fn held(core: &crate::core::Data, item: &str) -> Option<Held> {
    let id = core.ids.get(item)?;
    let fields = &core.items.get(id)?.fields;
    let effect = fields.get("holdEffect")?.as_str()?.to_string();
    if effect == "HOLD_EFFECT_NONE" {
        return None;
    }
    let param = fields.get("holdEffectParam").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
    Some(Held { effect, param })
}

/// sHoldEffectToType (pokemon.c 1461-1480): each type-boosting hold effect and its type (TYPE_ numbers,
/// include/constants/pokemon.h 97-114).
pub const TYPE_BOOSTS: [(&str, u8); 17] = [
    ("HOLD_EFFECT_BUG_POWER", 6),
    ("HOLD_EFFECT_STEEL_POWER", 8),
    ("HOLD_EFFECT_GROUND_POWER", 4),
    ("HOLD_EFFECT_ROCK_POWER", 5),
    ("HOLD_EFFECT_GRASS_POWER", 12),
    ("HOLD_EFFECT_DARK_POWER", 17),
    ("HOLD_EFFECT_FIGHTING_POWER", 1),
    ("HOLD_EFFECT_ELECTRIC_POWER", 13),
    ("HOLD_EFFECT_WATER_POWER", 11),
    ("HOLD_EFFECT_FLYING_POWER", 2),
    ("HOLD_EFFECT_POISON_POWER", 3),
    ("HOLD_EFFECT_ICE_POWER", 15),
    ("HOLD_EFFECT_GHOST_POWER", 7),
    ("HOLD_EFFECT_PSYCHIC_POWER", 14),
    ("HOLD_EFFECT_FIRE_POWER", 10),
    ("HOLD_EFFECT_DRAGON_POWER", 16),
    ("HOLD_EFFECT_NORMAL_POWER", 0),
];

/// The type boost in CalculateBaseDamage (pokemon.c 2450-2461): when the attacker's hold effect is the one of the
/// move's type, its Attack (a physical type, below TYPE_MYSTERY) or its Sp. Atk (a special type) becomes
/// stat * (param + 100) / 100. Returns (attack, sp_attack). The attack stat here is the raw stat, before stages, as
/// the original applies it there.
pub fn type_boost(held: Option<&Held>, move_type: u8, attack: u16, sp_attack: u16) -> (u16, u16) {
    let Some(h) = held else { return (attack, sp_attack) };
    if !TYPE_BOOSTS.iter().any(|(e, t)| *e == h.effect && *t == move_type) {
        return (attack, sp_attack);
    }
    let boost = |s: u16| (u32::from(s) * (u32::from(h.param) + 100) / 100) as u16;
    if move_type < 9 { (boost(attack), sp_attack) } else { (attack, boost(sp_attack)) }
}

/// The four stats the damage formula reads, after the held items' boosts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stats {
    pub attack: u16,
    pub defense: u16,
    pub sp_attack: u16,
    pub sp_defense: u16,
}

/// CalculateBaseDamage's item boosts after the type boost (pokemon.c 2463-2477), in the original's order, for an
/// attacker and a defender by their kinds' names: CHOICE_BAND's Attack x1.5; SOUL_DEW x1.5 to a LATIAS's or LATIOS's
/// Sp. Atk (attacking) and Sp. Def (defending), not in the Battle Tower; DEEP_SEA_TOOTH doubles a CLAMPERL's Sp. Atk;
/// DEEP_SEA_SCALE a CLAMPERL's Sp. Def; LIGHT_BALL a PIKACHU's Sp. Atk; METAL_POWDER a DITTO's Defense; THICK_CLUB a
/// CUBONE's or MAROWAK's Attack. Each x1.5 is (150 * stat) / 100, rounded down; the stats are u16 as there.
/// The kinds are the battlers' IN-BATTLE species (gBattleMons[].species), which TRANSFORM changes: a transformed DITTO
/// loses METAL POWDER, and a DITTO transformed into PIKACHU holding LIGHT BALL gets it (review N1).
pub fn stat_items(attacker: (Option<&Held>, &str), defender: (Option<&Held>, &str), battle_tower: bool, s: Stats) -> Stats {
    let is = |h: Option<&Held>, e: &str| h.is_some_and(|h| h.effect == e);
    let kind = |name: &str, k: &[&str]| k.iter().any(|x| name.eq_ignore_ascii_case(x));
    let half_more = |v: u16| (150 * u32::from(v) / 100) as u16;
    let (ah, ak) = attacker;
    let (dh, dk) = defender;
    let mut s = s;
    if is(ah, "HOLD_EFFECT_CHOICE_BAND") {
        s.attack = half_more(s.attack);
    }
    if is(ah, "HOLD_EFFECT_SOUL_DEW") && !battle_tower && kind(ak, &["LATIAS", "LATIOS"]) {
        s.sp_attack = half_more(s.sp_attack);
    }
    if is(dh, "HOLD_EFFECT_SOUL_DEW") && !battle_tower && kind(dk, &["LATIAS", "LATIOS"]) {
        s.sp_defense = half_more(s.sp_defense);
    }
    if is(ah, "HOLD_EFFECT_DEEP_SEA_TOOTH") && kind(ak, &["CLAMPERL"]) {
        s.sp_attack = s.sp_attack.wrapping_mul(2);
    }
    if is(dh, "HOLD_EFFECT_DEEP_SEA_SCALE") && kind(dk, &["CLAMPERL"]) {
        s.sp_defense = s.sp_defense.wrapping_mul(2);
    }
    if is(ah, "HOLD_EFFECT_LIGHT_BALL") && kind(ak, &["PIKACHU"]) {
        s.sp_attack = s.sp_attack.wrapping_mul(2);
    }
    if is(dh, "HOLD_EFFECT_METAL_POWDER") && kind(dk, &["DITTO"]) {
        s.defense = s.defense.wrapping_mul(2);
    }
    if is(ah, "HOLD_EFFECT_THICK_CLUB") && kind(ak, &["CUBONE", "MAROWAK"]) {
        s.attack = s.attack.wrapping_mul(2);
    }
    s
}

/// FOCUS_BAND (Cmd_adjustnormaldamage and its two siblings, battle_script_commands.c 1596-1600, 1639-1643,
/// 5619-5623): whether the band holds this hit. The original draws Random() % 100 ONLY when the target's effect is
/// FOCUS_BAND (the && short-circuits), so the caller draws `roll` only when `holds_focus_band` says so. A band that
/// holds leaves the target at 1 HP when the hit would faint it (not through a SUBSTITUTE): the caller's part.
pub fn holds_focus_band(held: Option<&Held>) -> bool {
    held.is_some_and(|h| h.effect == "HOLD_EFFECT_FOCUS_BAND")
}
pub fn focus_band(held: &Held, roll: u16) -> bool {
    held.effect == "HOLD_EFFECT_FOCUS_BAND" && roll < u16::from(held.param)
}

/// LUCKY_EGG (Cmd_getexp, battle_script_commands.c 3232-3233): the experience x1.5, rounded down, after EXP. SHARE's
/// part is added and before the trainer battle's own x1.5.
pub fn lucky_egg(held: Option<&Held>, exp: u32) -> u32 {
    if held.is_some_and(|h| h.effect == "HOLD_EFFECT_LUCKY_EGG") { exp * 150 / 100 } else { exp }
}

/// QUICK CLAW (GetWhoStrikesFirst, battle_main.c 3451, 3476): the holder's speed counts as the highest when the
/// turn's one random number (gRandomTurnNumber, drawn once per turn for both) is below 0xFFFF * param / 100.
pub fn quick_claw(held: Option<&Held>, random_turn_number: u16) -> bool {
    held.is_some_and(|h| h.effect == "HOLD_EFFECT_QUICK_CLAW" && u32::from(random_turn_number) < 0xFFFF * u32::from(h.param) / 100)
}

/// A team member's held item (`item`, its id) as the gate sees it: its hold effect and parameter from the item's own
/// data, when built (else None, as no item).
pub fn held_item(core: &crate::core::Data, item: u16) -> Option<Held> {
    let fields = &core.items.get(&item)?.fields;
    let effect = fields.get("holdEffect")?.as_str()?;
    let held = Held { effect: effect.to_owned(), param: fields.get("holdEffectParam").and_then(|v| v.as_u64()).unwrap_or(0) as u8 };
    (effect != "HOLD_EFFECT_NONE" && built(Some(&held))).then_some(held)
}

/// Cmd_getexp case 1 (battle_script_commands.c 3143-3185): from the fainted foe's yield * level / 7 (`calculated`), the
/// share of each sent-in Pokemon still standing and EXP SHARE's (gExpShareExp), each at least 1. With an EXP SHARE
/// held by a standing team member (`via_exp_share` of them), half goes to the sent-in ones and half to the holders;
/// else all to the sent-in ones and none to holders. SAFE_DIV by no one sent in is 0 (made 1).
pub fn exp_shares(calculated: u32, via_sent_in: u32, via_exp_share: u32) -> (u32, u32) {
    let div = |a: u32, b: u32| a.checked_div(b).unwrap_or(0).max(1);
    if via_exp_share > 0 { (div(calculated / 2, via_sent_in), div(calculated / 2, via_exp_share)) } else { (div(calculated, via_sent_in), 0) }
}

/// Cmd_getexp case 2 (3215-3233): what one standing team member gets: its sent-in share if it was sent in, plus
/// gExpShareExp if it holds an EXP SHARE; then LUCKY EGG's x1.5 and a trainer battle's x1.5, each rounded down. One
/// neither sent in nor holding an EXP SHARE gets nothing (case 2 skips it). Then, as 3236-3242, a traded Pokemon's x1.5
/// (IsTradedMon: its original trainer is not the player), rounded down after the other two.
pub fn exp_gained(share: u32, share_exp: u32, sent_in: bool, held: Option<&Held>, trainer: bool, traded: bool) -> u32 {
    let is = |e: &str| held.is_some_and(|h| h.effect == e);
    let mut exp = if sent_in { share } else { 0 };
    if is("HOLD_EFFECT_EXP_SHARE") {
        exp += share_exp;
    }
    exp = lucky_egg(held, exp);
    if trainer {
        exp = exp * 150 / 100;
    }
    if traded { exp * 150 / 100 } else { exp }
}

/// The EXP. SHARE rule row ON (D-297 ES-2): a team member that did not battle, has not fainted and is below level 100
/// gets half of what it would have got for battling (its own LUCKY EGG and the trainer battle's x1.5 counted), rounding
/// down; one at level 100 gets none.
pub fn team_share_gain(share: u32, held: Option<&Held>, trainer: bool, traded: bool, level: u8) -> u32 {
    if level >= 100 { 0 } else { exp_gained(share, 0, true, held, trainer, traded) / 2 }
}

/// The most EVs one stat can hold (pokemon.h MAX_PER_STAT_EVS 255; under Modern 252, STATS ST-3: the last three could never add a point).
pub fn ev_stat_limit(modern: bool) -> u16 {
    if modern { u16::from(crate::judge::EV_LIMIT) } else { 255 }
}

/// MonGainEVs (pokemon.c 5512-5583): the defeated kind's effort yields added stat by stat in order (HP, Attack, Defense,
/// Speed, Sp. Atk, Sp. Def), doubled by POKeRUS once the Pokemon has had it (`pokerus`, its byte: pokerus::ev_multiplier, 5529-5540)
/// and by MACHO BRACE, each cut so the total stays at most 510 and each stat at most `max_stat` (`ev_stat_limit`); it stops once
/// the total reaches 510. The one rule of every battle's EVs (a single battle, a double, the benched Pokemon).
pub fn gain_evs(evs: [u16; 6], yields: [u16; 6], held: Option<&Held>, pokerus: u8, max_stat: u16) -> [u16; 6] {
    const MAX_TOTAL: u16 = 510;
    let mut evs = evs;
    let mut total: u16 = evs.iter().sum();
    for i in 0..6 {
        if total >= MAX_TOTAL {
            break;
        }
        let mut inc = yields[i] * crate::pokerus::ev_multiplier(pokerus);
        if held.is_some_and(|h| h.effect == "HOLD_EFFECT_MACHO_BRACE") {
            inc *= 2;
        }
        if total + inc > MAX_TOTAL {
            inc = MAX_TOTAL - total;
        }
        if evs[i] + inc > max_stat {
            inc = max_stat.saturating_sub(evs[i]);
        }
        evs[i] += inc;
        total += inc;
    }
    evs
}

/// SOOTHE BELL (HOLD_EFFECT_FRIENDSHIP_UP; AdjustFriendship, pokemon.c 5484-5486, and the item macro 3982): a friendship
/// gain x1.5, rounding down; a loss as it is. The game has no friendship gain yet (only the faint outside battle's
/// loss, which the bell leaves alone): each gain that comes must pass through this.
pub fn friendship_delta(held: Option<&Held>, delta: i16) -> i16 {
    crate::core::soothe_bell_delta(delta, held.is_some_and(|h| h.effect == "HOLD_EFFECT_FRIENDSHIP_UP"))
}

/// MACHO BRACE (GetWhoStrikesFirst, battle_main.c 3447-3448, 3472-3473): the holder's speed halved, rounding down, after
/// its stage and the badge boost and before paralysis (the two halvings give the same whole number in either order).
pub fn macho_brace_speed(held: Option<&Held>, speed: u32) -> u32 {
    if held.is_some_and(|h| h.effect == "HOLD_EFFECT_MACHO_BRACE") { speed / 2 } else { speed }
}

/// BRIGHT POWDER (EVASION_UP; Cmd_accuracycheck, battle_script_commands.c 1089-1090): the TARGET's item makes the hit
/// chance calc * (100 - param) / 100, rounded down, before the final roll.
pub fn evasion_up(target: Option<&Held>, calc: u32) -> u32 {
    match target {
        Some(h) if h.effect == "HOLD_EFFECT_EVASION_UP" => calc * (100 - u32::from(h.param.min(100))) / 100,
        _ => calc,
    }
}

/// The attacker's item in Cmd_critcalc's stage sum (battle_script_commands.c 1189-1191): SCOPE LENS +1; LUCKY PUNCH
/// +2 for a CHANSEY; STICK +2 for a FARFETCH'D (the in-battle species).
pub fn crit_stages(attacker: Option<&Held>, species: &str) -> u8 {
    let Some(h) = attacker else { return 0 };
    match h.effect.as_str() {
        "HOLD_EFFECT_SCOPE_LENS" => 1,
        "HOLD_EFFECT_LUCKY_PUNCH" if species.eq_ignore_ascii_case("CHANSEY") => 2,
        "HOLD_EFFECT_STICK" if species.eq_ignore_ascii_case("FARFETCHD") || species.eq_ignore_ascii_case("FARFETCH'D") => 2,
        _ => 0,
    }
}

/// KING'S ROCK (FLINCH; ItemBattleEffects ITEMEFFECT_KINGSROCK_SHELLBELL, battle_util.c 3000-3012): after a damaging
/// move. The whole case runs only when gBattleMoveDamage is not 0 (`move_damage`; review F1), and the conditions before
/// the roll short-circuit: the roll (Random() % 100) is drawn only when the move had an effect, the target was damaged
/// this turn, and the holder holds KING'S ROCK; then the roll below param, the move's
/// FLAG_KINGS_ROCK_AFFECTED and a target still standing give MOVE_EFFECT_FLINCH. `kings_rock_draws` says whether to
/// draw; `kings_rock` decides with the roll.
pub fn kings_rock_draws(attacker: Option<&Held>, move_damage: i32, had_effect: bool, target_damaged: bool) -> bool {
    move_damage != 0 && attacker.is_some_and(|h| h.effect == "HOLD_EFFECT_FLINCH") && had_effect && target_damaged
}
pub fn kings_rock(held: &Held, roll: u16, move_kings_rock_affected: bool, target_hp: u16) -> bool {
    roll < u16::from(held.param) && move_kings_rock_affected && target_hp != 0
}

/// SHELL BELL (same case, 3013-3031): the attacker heals the damage it dealt this move / param (at least 1; the
/// heal's datahpupdate caps it at the most HP), not when the move had no effect, dealt nothing, hit itself, or the
/// holder is at full HP or fainted, and not when gBattleMoveDamage (`move_damage`) is 0 (the case's own guard). Returns
/// the heal; the caller clears the target's dmg and runs
/// BattleScript_ItemHealHP_Ret (the item is kept).
pub fn shell_bell(attacker: Option<&Held>, move_damage: i32, had_effect: bool, dealt: u16, hit_itself: bool, hp: u16, max_hp: u16) -> Option<u16> {
    let h = attacker.filter(|h| h.effect == "HOLD_EFFECT_SHELL_BELL" && h.param != 0)?;
    (move_damage != 0 && had_effect && dealt != 0 && dealt != 0xFFFF && !hit_itself && hp != max_hp && hp != 0).then(|| (dealt / u16::from(h.param)).max(1))
}

// The status bits (include/constants/battle.h 91-127).
pub const STATUS1_SLEEP: u32 = 0b111;
pub const STATUS1_POISON: u32 = 1 << 3;
pub const STATUS1_BURN: u32 = 1 << 4;
pub const STATUS1_FREEZE: u32 = 1 << 5;
pub const STATUS1_PARALYSIS: u32 = 1 << 6;
pub const STATUS1_TOXIC_POISON: u32 = 1 << 7;
pub const STATUS1_TOXIC_COUNTER: u32 = 0b1111 << 8;
pub const STATUS1_PSN_ANY: u32 = STATUS1_POISON | STATUS1_TOXIC_POISON;
pub const STATUS1_ANY: u32 =
    STATUS1_SLEEP | STATUS1_POISON | STATUS1_BURN | STATUS1_FREEZE | STATUS1_PARALYSIS | STATUS1_TOXIC_POISON;
pub const STATUS2_CONFUSION: u32 = 0b111;
pub const STATUS2_INFATUATION: u32 = 0b1111 << 16;
pub const STATUS2_NIGHTMARE: u32 = 1 << 27;
pub const STATUS2_FOCUS_ENERGY: u32 = 1 << 20;

/// What a held item did, with the battle script that says it (and removes the item); the engine runs the script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub script: &'static str,
    /// HP healed (RESTORE_HP; gBattleMoveDamage as a heal).
    pub healed: u16,
    /// The move slot whose PP was restored and its new PP (RESTORE_PP).
    pub pp: Option<(usize, u8)>,
    /// For CURE_STATUS: more than one problem cured (B_MSG_NORMALIZED_STATUS) rather than one (B_MSG_CURED_PROBLEM).
    pub several: bool,
    /// A stat-raising berry: the stage (Mon.stages' index: ATK 0 .. SPDEF 4) and by how much. Its script's
    /// statbuffchange raises it (SET_STATCHANGER), so the stage is NOT changed here.
    pub raise: Option<(usize, u8)>,
}

impl Used {
    fn script(script: &'static str) -> Self {
        Used { script, healed: 0, pp: None, several: false, raise: None }
    }
}

/// sPokeblockFlavorCompatibilityTable (pokemon.c 1398-1424): per nature (personality % 25), the relation to each
/// flavour SPICY, DRY, SWEET, BITTER, SOUR: 1 liked, -1 disliked (GetFlavorRelationByPersonality).
const FLAVOR: [[i8; 5]; 25] = [
    [0, 0, 0, 0, 0], [1, 0, 0, 0, -1], [1, 0, -1, 0, 0], [1, -1, 0, 0, 0], [1, 0, 0, -1, 0],
    [-1, 0, 0, 0, 1], [0, 0, 0, 0, 0], [0, 0, -1, 0, 1], [0, -1, 0, 0, 1], [0, 0, 0, -1, 1],
    [-1, 0, 1, 0, 0], [0, 0, 1, 0, -1], [0, 0, 0, 0, 0], [0, -1, 1, 0, 0], [0, 0, 1, -1, 0],
    [-1, 1, 0, 0, 0], [0, 1, 0, 0, -1], [0, 1, -1, 0, 0], [0, 0, 0, 0, 0], [0, 1, 0, -1, 0],
    [-1, 0, 0, 1, 0], [0, 0, 0, 1, -1], [0, 0, -1, 1, 0], [0, -1, 0, 1, 0], [0, 0, 0, 0, 0],
];
pub fn dislikes(personality: u32, flavor: usize) -> bool {
    FLAVOR[(personality % 25) as usize][flavor] < 0
}

/// The stat-up berries' stage (TRY_EAT_STAT_UP_BERRY, battle_util.c 2471-2482, and ATTACK_UP's own case).
fn stat_up_stage(effect: &str) -> Option<usize> {
    ["HOLD_EFFECT_ATTACK_UP", "HOLD_EFFECT_DEFENSE_UP", "HOLD_EFFECT_SPEED_UP", "HOLD_EFFECT_SP_ATTACK_UP", "HOLD_EFFECT_SP_DEFENSE_UP"]
        .iter()
        .position(|e| *e == effect)
}

/// RANDOM_STAT_UP (STARF; battle_util.c 2672-2707), apart from normal() because it draws: not on a move's turn, at
/// HP max / param or below, when any of ATK to SPDEF is below +6, a stat drawn by Random() % 5 until one below +6
/// is found, raised by 2 (its script raises it). `rng` is Random(); nothing is drawn when the berry does not act.
pub fn random_stat_up(mon: &Mon, held: &Held, move_turn: bool, mut rng: impl FnMut() -> u16) -> Option<Used> {
    if held.effect != "HOLD_EFFECT_RANDOM_STAT_UP" || move_turn || mon.hp == 0 || held.param == 0 {
        return None;
    }
    if mon.hp > mon.stats[0] / u16::from(held.param) || !mon.stages[..5].iter().any(|&s| s < 12) {
        return None;
    }
    let stat = loop {
        let i = usize::from(rng() % 5);
        if mon.stages[i] != 12 {
            break i;
        }
    };
    Some(Used { raise: Some((stat, 2)), ..Used::script("BattleScript_BerryStatRaiseEnd2") })
}

/// WHITE HERB (RESTORE_STATS; battle_util.c 2536-2550, 2605-2619, 2974-2988): every lowered stage back to 0 (ATK to
/// EVASION). It acts on switching in (End2 script), at the end of the turn and after every move; its scripts remove
/// it. `end2` picks the End2 script, else the Ret one (after a move).
/// ITEMEFFECT_MOVE_END runs it for EVERY battler in turn, not only the mover: the hook's loop (review N2).
pub fn white_herb(mon: &mut Mon, held: &Held, end2: bool) -> Option<Used> {
    if held.effect != "HOLD_EFFECT_RESTORE_STATS" || !mon.stages.iter().any(|&s| s < 6) {
        return None;
    }
    for s in mon.stages.iter_mut().filter(|s| **s < 6) {
        *s = 6;
    }
    Some(Used::script(if end2 { "BattleScript_WhiteHerbEnd2" } else { "BattleScript_WhiteHerbRet" }))
}

/// GLUTTONY (an added ability, data/abilities.ts gluttony): a berry that waits for a quarter of the most HP is eaten at a half
/// instead (the divisor 2 for a parameter of 4); every other holder and every other parameter, as the item's own.
fn pinch(mon: &Mon, param: u8) -> u16 {
    if mon.ability == 82 && param == 4 { 2 } else { u16::from(param) }
}

/// ItemBattleEffects(ITEMEFFECT_NORMAL, battler, moveTurn) for part 1's hold effects (battle_util.c 2552-2843).
/// Nothing happens for a fainted holder. `max_pp(slot)` is CalculatePPWithBonus for the move in that slot;
/// `permanent(slot)` is MOVE_IS_PERMANENT (not a TRANSFORM or MIMIC copy), which decides whether the battle's PP
/// changes too. Returns what happened, or None; the holder's state is changed here as the original changes it.
pub fn normal(mon: &mut Mon, held: &Held, move_turn: bool, max_pp: impl Fn(usize) -> u8, permanent: impl Fn(usize) -> bool) -> Option<Used> {
    if mon.hp == 0 {
        return None;
    }
    let max_hp = mon.stats[0];
    match held.effect.as_str() {
        // 2558-2569: at or below half, not on a move's turn: the parameter's HP (Oran 10, Sitrus 30, Berry Juice
        // 20), no more than is missing.
        "HOLD_EFFECT_RESTORE_HP" if mon.hp <= max_hp / 2 && !move_turn => {
            let heal = u16::from(held.param).min(max_hp - mon.hp);
            mon.hp += heal;
            Some(Used { healed: heal, ..Used::script("BattleScript_ItemHealHP_RemoveItem") })
        }
        // 2570-2604: the first move (in slot order) at 0 PP gets the parameter's PP, up to its maximum.
        "HOLD_EFFECT_RESTORE_PP" if !move_turn => {
            let slot = (0..mon.moves.len().min(4)).find(|&i| mon.pp.get(i) == Some(&0))?;
            let to = mon.pp[slot].saturating_add(held.param).min(max_pp(slot));
            if permanent(slot) {
                mon.pp[slot] = to;
            }
            Some(Used { pp: Some((slot, to)), ..Used::script("BattleScript_BerryPPHealEnd2") })
        }
        // 2620-2631: below full HP, not on a move's turn: a sixteenth of the most HP (at least 1), no more than is
        // missing. Its script keeps the item (BattleScript_ItemHealHP_End2 has no removeitem); the original also
        // records it for the AI (RecordItemEffectBattle).
        "HOLD_EFFECT_LEFTOVERS" if mon.hp < max_hp && !move_turn => {
            let heal = (max_hp / 16).max(1).min(max_hp - mon.hp);
            mon.hp += heal;
            Some(Used { healed: heal, ..Used::script("BattleScript_ItemHealHP_End2") })
        }
        // TRY_EAT_CONFUSE_BERRY (2454-2469): at half HP or below, not on a move's turn: max HP / param (at least 1,
        // no more than is missing); a nature that dislikes the flavour is confused by it too (its script).
        e if e.starts_with("HOLD_EFFECT_CONFUSE_") && mon.hp <= max_hp / 2 && !move_turn && held.param != 0 => {
            let flavor = ["SPICY", "DRY", "SWEET", "BITTER", "SOUR"].iter().position(|f| e.ends_with(f))?;
            let heal = (max_hp / u16::from(held.param)).max(1).min(max_hp - mon.hp);
            mon.hp += heal;
            let script = if dislikes(mon.personality, flavor) { "BattleScript_BerryConfuseHealEnd2" } else { "BattleScript_ItemHealHP_RemoveItem" };
            Some(Used { healed: heal, ..Used::script(script) })
        }
        // TRY_EAT_STAT_UP_BERRY (2471-2482) and ATTACK_UP's case: at HP max / param or below, not on a move's turn,
        // below +6: +1 (its script raises it).
        e if stat_up_stage(e).is_some() && held.param != 0 && mon.hp <= max_hp / pinch(mon, held.param) && !move_turn => {
            let stage = stat_up_stage(e)?;
            (mon.stages[stage] < 12).then(|| Used { raise: Some((stage, 1)), ..Used::script("BattleScript_BerryStatRaiseEnd2") })
        }
        // CRITICAL_UP (LANSAT; 2661-2669): FOCUS ENERGY's status, if not set already.
        "HOLD_EFFECT_CRITICAL_UP" if held.param != 0 && mon.hp <= max_hp / pinch(mon, held.param) && !move_turn && mon.status2 & STATUS2_FOCUS_ENERGY == 0 => {
            mon.status2 |= STATUS2_FOCUS_ENERGY;
            Some(Used::script("BattleScript_BerryFocusEnergyEnd2"))
        }
        "HOLD_EFFECT_RESTORE_STATS" => white_herb(mon, held, true),
        _ => cure(mon, held, true),
    }
}

/// ItemBattleEffects(ITEMEFFECT_MOVE_END) for one battler (battle_util.c 2847-2992): the status cures after every
/// move (no HP or PP berry here). The same cures as at the end of the turn, with the Ret scripts.
pub fn move_end(mon: &mut Mon, held: &Held) -> Option<Used> {
    if held.effect == "HOLD_EFFECT_RESTORE_STATS" {
        return white_herb(mon, held, false);
    }
    cure(mon, held, false)
}

/// A berry eaten at once, its trigger not asked (BUG BITE and PLUCK give the eater the berry's effect whatever its HP): the same effects and
/// the same scripts (so the same lines) as `normal` gives a holder, without its HP, move-turn and status tests' being met first. As there, the
/// stat berries' stage is raised by their script, not here. None when the berry has nothing to do.
pub fn eat_now(mon: &mut Mon, held: &Held, max_pp: impl Fn(usize) -> u8) -> Option<Used> {
    let max_hp = mon.stats[0];
    match held.effect.as_str() {
        "HOLD_EFFECT_RESTORE_HP" if mon.hp != 0 && mon.hp < max_hp => {
            let heal = u16::from(held.param).min(max_hp - mon.hp);
            mon.hp += heal;
            Some(Used { healed: heal, ..Used::script("BattleScript_ItemHealHP_RemoveItem") })
        }
        "HOLD_EFFECT_RESTORE_PP" => {
            let n = mon.moves.len().min(4);
            let slot = (0..n).find(|&i| mon.pp.get(i) == Some(&0)).or_else(|| (0..n).find(|&i| mon.pp.get(i).is_some_and(|&p| p < max_pp(i))))?;
            let to = mon.pp[slot].saturating_add(held.param).min(max_pp(slot));
            mon.pp[slot] = to;
            Some(Used { pp: Some((slot, to)), ..Used::script("BattleScript_BerryPPHealEnd2") })
        }
        e if e.starts_with("HOLD_EFFECT_CONFUSE_") && held.param != 0 && mon.hp != 0 && mon.hp < max_hp => {
            let flavor = ["SPICY", "DRY", "SWEET", "BITTER", "SOUR"].iter().position(|f| e.ends_with(f))?;
            let heal = (max_hp / u16::from(held.param)).max(1).min(max_hp - mon.hp);
            mon.hp += heal;
            let script = if dislikes(mon.personality, flavor) { "BattleScript_BerryConfuseHealEnd2" } else { "BattleScript_ItemHealHP_RemoveItem" };
            Some(Used { healed: heal, ..Used::script(script) })
        }
        e if stat_up_stage(e).is_some() => {
            let stage = stat_up_stage(e)?;
            (mon.stages[stage] < 12).then(|| Used { raise: Some((stage, 1)), ..Used::script("BattleScript_BerryStatRaiseEnd2") })
        }
        "HOLD_EFFECT_CRITICAL_UP" if mon.status2 & STATUS2_FOCUS_ENERGY == 0 => {
            mon.status2 |= STATUS2_FOCUS_ENERGY;
            Some(Used::script("BattleScript_BerryFocusEnergyEnd2"))
        }
        _ => cure(mon, held, true),
    }
}

/// The status-curing berries, shared by both cases; `end2` picks the End2 script (ITEMEFFECT_NORMAL) or the Ret
/// one (ITEMEFFECT_MOVE_END). The original's ITEMEFFECT_MOVE_END does not check HP; the normal case does (above).
fn cure(mon: &mut Mon, held: &Held, end2: bool) -> Option<Used> {
    let s = |a: &'static str, b: &'static str| if end2 { a } else { b };
    match held.effect.as_str() {
        "HOLD_EFFECT_CURE_PAR" if mon.status & STATUS1_PARALYSIS != 0 => {
            mon.status &= !STATUS1_PARALYSIS;
            Some(Used::script(s("BattleScript_BerryCurePrlzEnd2", "BattleScript_BerryCureParRet")))
        }
        "HOLD_EFFECT_CURE_PSN" if mon.status & STATUS1_PSN_ANY != 0 => {
            mon.status &= !(STATUS1_PSN_ANY | STATUS1_TOXIC_COUNTER);
            Some(Used::script(s("BattleScript_BerryCurePsnEnd2", "BattleScript_BerryCurePsnRet")))
        }
        "HOLD_EFFECT_CURE_BRN" if mon.status & STATUS1_BURN != 0 => {
            mon.status &= !STATUS1_BURN;
            Some(Used::script(s("BattleScript_BerryCureBrnEnd2", "BattleScript_BerryCureBrnRet")))
        }
        "HOLD_EFFECT_CURE_FRZ" if mon.status & STATUS1_FREEZE != 0 => {
            mon.status &= !STATUS1_FREEZE;
            Some(Used::script(s("BattleScript_BerryCureFrzEnd2", "BattleScript_BerryCureFrzRet")))
        }
        "HOLD_EFFECT_CURE_SLP" if mon.status & STATUS1_SLEEP != 0 => {
            mon.status &= !STATUS1_SLEEP;
            mon.status2 &= !STATUS2_NIGHTMARE;
            Some(Used::script(s("BattleScript_BerryCureSlpEnd2", "BattleScript_BerryCureSlpRet")))
        }
        "HOLD_EFFECT_CURE_CONFUSION" if mon.status2 & STATUS2_CONFUSION != 0 => {
            mon.status2 &= !STATUS2_CONFUSION;
            Some(Used::script(s("BattleScript_BerryCureConfusionEnd2", "BattleScript_BerryCureConfusionRet")))
        }
        "HOLD_EFFECT_CURE_ATTRACT" if mon.status2 & STATUS2_INFATUATION != 0 => {
            mon.status2 &= !STATUS2_INFATUATION;
            Some(Used::script(s("BattleScript_BerryCureChosenStatusEnd2", "BattleScript_BerryCureChosenStatusRet")))
        }
        // 2774-2815 / 2944-2973: every problem and confusion. ITEMEFFECT_NORMAL counts them for its line (one: "cured
        // its X problem", more: "normalized its status"); ITEMEFFECT_MOVE_END always says the one-problem line.
        "HOLD_EFFECT_CURE_STATUS" if mon.status & STATUS1_ANY != 0 || mon.status2 & STATUS2_CONFUSION != 0 => {
            let problems = [STATUS1_PSN_ANY, STATUS1_SLEEP, STATUS1_PARALYSIS, STATUS1_BURN, STATUS1_FREEZE]
                .iter()
                .filter(|&&b| mon.status & b != 0)
                .count()
                + usize::from(mon.status2 & STATUS2_CONFUSION != 0);
            if mon.status & STATUS1_SLEEP != 0 {
                mon.status2 &= !STATUS2_NIGHTMARE;
            }
            mon.status = 0;
            mon.status2 &= !STATUS2_CONFUSION;
            Some(Used {
                several: end2 && problems > 1,
                ..Used::script(s("BattleScript_BerryCureChosenStatusEnd2", "BattleScript_BerryCureChosenStatusRet"))
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holder(hp: u16) -> Mon {
        let data = crate::battle::Data::source();
        let index = data.species.iter().position(|s| s.name == "Rattata").unwrap();
        let mut m = Mon::create_at_level(&data, index, 30, [31; 6], [0; 6], 0).unwrap();
        m.moves = vec!["MOVE_TACKLE".into(), "MOVE_TAIL_WHIP".into()];
        m.pp = vec![25, 30];
        m.hp = hp.min(m.stats[0]);
        m
    }
    /// D-297 ES-2: half a battler's gain with the team's multipliers, rounding down; nothing at level 100.
    #[test]
    fn the_team_share_is_half() {
        assert_eq!(team_share_gain(10, None, false, false, 8), 5);
        assert_eq!(team_share_gain(10, None, true, false, 8), 7, "(10 x1.5) / 2");
        assert_eq!(team_share_gain(10, Some(&h("HOLD_EFFECT_LUCKY_EGG", 0)), false, false, 8), 7, "its own LUCKY EGG counts");
        assert_eq!(team_share_gain(10, None, false, false, 100), 0);
    }

    /// Part 5c, SOOTHE BELL: a gain x1.5 rounding down (3 to 4, 5 to 7), a loss unchanged, other items nothing.
    #[test]
    fn soothe_bell_raises_gains_only() {
        let bell = h("HOLD_EFFECT_FRIENDSHIP_UP", 0);
        assert_eq!([3, 5, 2, -5].map(|d| friendship_delta(Some(&bell), d)), [4, 7, 3, -5]);
        assert_eq!(friendship_delta(None, 5), 5);
        assert_eq!(friendship_delta(Some(&h("HOLD_EFFECT_LUCKY_EGG", 0)), 5), 5);
    }

    /// Part 5, MACHO BRACE (GetWhoStrikesFirst 3447-3448): half the speed, rounding down; other items keep it.
    #[test]
    fn macho_brace_halves_speed() {
        assert_eq!(macho_brace_speed(Some(&h("HOLD_EFFECT_MACHO_BRACE", 0)), 45), 22);
        assert_eq!(macho_brace_speed(Some(&h("HOLD_EFFECT_QUICK_CLAW", 20)), 45), 45);
        assert_eq!(macho_brace_speed(None, 45), 45);
    }

    /// Part 5, MonGainEVs (pokemon.c 5512-5583): the yields in stat order, x2 with MACHO BRACE, the total kept at most
    /// 510 and each stat at most 255, nothing once the total is 510.
    #[test]
    fn effort_values_with_macho_brace_and_the_caps() {
        let brace = h("HOLD_EFFECT_MACHO_BRACE", 0);
        let firered = ev_stat_limit(false);
        assert_eq!(gain_evs([0; 6], [0, 0, 1, 0, 0, 0], None, 0, firered), [0, 0, 1, 0, 0, 0]);
        assert_eq!(gain_evs([0; 6], [0, 0, 1, 0, 0, 0], Some(&brace), 0, firered), [0, 0, 2, 0, 0, 0]);
        assert_eq!(gain_evs([254, 0, 0, 0, 0, 0], [2, 0, 0, 0, 0, 0], None, 0, firered), [255, 0, 0, 0, 0, 0], "a stat stops at 255");
        assert_eq!(gain_evs([255, 254, 0, 0, 0, 0], [0, 3, 0, 0, 0, 0], None, 0, firered), [255, 255, 0, 0, 0, 0]);
        // 509 in all: the first stat that gains takes the last one; then it stops.
        assert_eq!(gain_evs([255, 254, 0, 0, 0, 0], [0, 0, 2, 2, 0, 0], None, 0, firered), [255, 254, 1, 0, 0, 0]);
        assert_eq!(gain_evs([255, 255, 0, 0, 0, 0], [3, 3, 3, 3, 3, 3], Some(&brace), 0, firered), [255, 255, 0, 0, 0, 0], "510: nothing");
    }

    /// JE-3, JE-5: POKeRUS doubles the yield once the Pokemon has had it (cured too), before MACHO BRACE doubles it again; under Modern a
    /// stat stops at 252 (ST-3), a Pokemon of an older save above it gains nothing more there.
    #[test]
    fn effort_values_double_with_pokerus_and_stop_at_252_under_modern() {
        let brace = h("HOLD_EFFECT_MACHO_BRACE", 0);
        let (firered, modern) = (ev_stat_limit(false), ev_stat_limit(true));
        assert_eq!((firered, modern), (255, 252));
        assert_eq!(gain_evs([0; 6], [0, 0, 1, 0, 2, 0], None, 0x21, firered), [0, 0, 2, 0, 4, 0], "has it now");
        assert_eq!(gain_evs([0; 6], [0, 0, 1, 0, 0, 0], None, 0x20, firered), [0, 0, 2, 0, 0, 0], "cured: it has had it");
        assert_eq!(gain_evs([0; 6], [0, 0, 1, 0, 0, 0], Some(&brace), 0x21, firered), [0, 0, 4, 0, 0, 0], "both double");
        assert_eq!(gain_evs([251, 0, 0, 0, 0, 0], [3, 0, 0, 0, 0, 0], None, 0, modern), [252, 0, 0, 0, 0, 0]);
        assert_eq!(gain_evs([253, 0, 0, 0, 0, 0], [3, 0, 0, 0, 0, 0], None, 0, modern), [253, 0, 0, 0, 0, 0]);
        assert_eq!(gain_evs([251, 0, 0, 0, 0, 0], [3, 0, 0, 0, 0, 0], None, 0, firered), [254, 0, 0, 0, 0, 0]);
    }

    /// Part 5, Cmd_getexp (3143-3233): with no EXP SHARE the sent-in Pokemon split it all; with holders, half each way,
    /// each at least 1; a holder gets both parts if it was sent in too; LUCKY EGG then the trainer battle, x1.5 each.
    #[test]
    fn experience_with_and_without_exp_share() {
        let share = h("HOLD_EFFECT_EXP_SHARE", 0);
        let egg = h("HOLD_EFFECT_LUCKY_EGG", 0);
        assert_eq!(exp_shares(64, 2, 0), (32, 0));
        assert_eq!(exp_shares(64, 1, 1), (32, 32));
        assert_eq!(exp_shares(64, 2, 3), (16, 10));
        assert_eq!(exp_shares(1, 1, 1), (1, 1), "at least 1 each");
        assert_eq!(exp_shares(64, 0, 0), (1, 0), "SAFE_DIV by no one: 0, made 1");
        assert_eq!(exp_gained(32, 32, true, None, false, false), 32, "sent in, no item");
        assert_eq!(exp_gained(32, 32, false, Some(&share), false, false), 32, "benched holder: the share only");
        assert_eq!(exp_gained(32, 32, true, Some(&share), true, false), 96, "sent-in holder in a trainer battle: (32 + 32) x1.5");
        assert_eq!(exp_gained(32, 0, true, Some(&egg), true, false), 72, "LUCKY EGG then the trainer battle: 32 x1.5 x1.5");
        assert_eq!(exp_gained(32, 32, false, None, false, false), 0, "neither sent in nor holding: nothing");
        assert_eq!(exp_gained(32, 0, true, None, true, true), 72, "a traded Pokemon in a trainer battle: 32 x1.5 x1.5 (3236-3242)");
        assert_eq!(exp_gained(31, 0, true, None, false, true), 46, "a traded one: 31 x1.5 rounded down");
    }

    fn h(effect: &str, param: u8) -> Held {
        Held { effect: effect.into(), param }
    }

    /// The items' own data: BLACK BELT is FIGHTING_POWER 10, SITRUS BERRY RESTORE_HP 30, ORAN BERRY 10, LEPPA
    /// BERRY RESTORE_PP 10, a NUGGET has no effect (items.json).
    #[test]
    fn the_items_data_gives_the_effect_and_its_parameter() {
        let core = crate::core::Data::source();
        assert_eq!(held(&core, "ITEM_BLACK_BELT"), Some(h("HOLD_EFFECT_FIGHTING_POWER", 10)));
        assert_eq!(held(&core, "ITEM_SITRUS_BERRY"), Some(h("HOLD_EFFECT_RESTORE_HP", 30)));
        assert_eq!(held(&core, "ITEM_ORAN_BERRY"), Some(h("HOLD_EFFECT_RESTORE_HP", 10)));
        assert_eq!(held(&core, "ITEM_LEPPA_BERRY"), Some(h("HOLD_EFFECT_RESTORE_PP", 10)));
        assert_eq!(held(&core, "ITEM_NUGGET"), None);
        assert_eq!(held(&core, "ITEM_NONE"), None);
    }

    /// A party Pokemon holding BLACK BELT comes into battle holding it (gBattleMons[].item from MON_DATA_HELD_ITEM),
    /// and one holding nothing holds nothing.
    #[test]
    fn a_held_item_comes_into_battle() {
        let core = crate::core::Data::source();
        let data = crate::battle::Data::source();
        let mut rng = crate::core::Rng { state: 7, calls: 0 };
        let species = core.ids["SPECIES_BULBASAUR"];
        let mut p = crate::core::Pokemon::create(&core, &mut rng, species, 20, 31, None, crate::core::OtId::Player, 1).unwrap();
        assert_eq!(Mon::from_pokemon(&data, &core, &p).unwrap().held_item, None);
        p.held_item = core.ids["ITEM_BLACK_BELT"];
        let m = Mon::from_pokemon(&data, &core, &p).unwrap();
        assert_eq!(m.held_item.as_deref(), Some("ITEM_BLACK_BELT"));
        assert_eq!(held(&core, m.held_item.as_deref().unwrap()), Some(h("HOLD_EFFECT_FIGHTING_POWER", 10)));
    }

    /// The gate's list names FireRed's own hold effects (battle_data's 67, from hold_effects.h), each once; a
    /// LEFTOVERS holder is not built yet, no item is.
    #[test]
    fn the_gate_lists_real_effects_once() {
        let all = crate::battle_data::BattleData::load(&crate::game_data("battle_all.json")).unwrap();
        for e in BUILT {
            assert!(all.hold_effects.iter().any(|x| x == e), "{e}");
        }
        let mut sorted = BUILT.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), BUILT.len());
        assert_eq!(BUILT.len(), 66);
        assert!(BUILT.contains(&"HOLD_EFFECT_CHOICE_BAND"), "its move lock is built (part 5)");
        assert!(built(None) && built(Some(&h("HOLD_EFFECT_FIGHTING_POWER", 10))));
        // E-1c: every item's hold effect is built now, so no held item sends a battle to today's rules.
        assert!(built(Some(&h("HOLD_EFFECT_UP_GRADE", 0))) && built(Some(&h("HOLD_EFFECT_DRAGON_SCALE", 0))));
        let core = crate::core::Data::source();
        let unbuilt: Vec<String> = core.items.values().filter_map(|i| i.fields.get("holdEffect").and_then(|v| v.as_str())).filter(|e| *e != "HOLD_EFFECT_NONE" && !BUILT.contains(e)).map(str::to_string).collect();
        assert!(unbuilt.is_empty(), "items whose hold effect is not built: {unbuilt:?}");
    }

    /// pokemon.c 2450-2461: BLACK BELT (10) raises Attack by a tenth for a FIGHTING move only, rounding down; a
    /// special type raises Sp. Atk; another type or no item changes nothing.
    #[test]
    fn a_type_boost_raises_the_stat_of_its_own_type_only() {
        let belt = h("HOLD_EFFECT_FIGHTING_POWER", 10);
        assert_eq!(type_boost(Some(&belt), 1, 57, 40), (62, 40), "57 * 110 / 100 = 62");
        assert_eq!(type_boost(Some(&belt), 0, 57, 40), (57, 40), "a NORMAL move: no boost");
        assert_eq!(type_boost(None, 1, 57, 40), (57, 40));
        let magnet = h("HOLD_EFFECT_ELECTRIC_POWER", 10);
        assert_eq!(type_boost(Some(&magnet), 13, 57, 40), (57, 44), "ELECTRIC is special: Sp. Atk");
        let tooth = h("HOLD_EFFECT_DRAGON_POWER", 10);
        assert_eq!(type_boost(Some(&tooth), 16, 100, 100), (100, 110));
        assert_eq!(TYPE_BOOSTS.len(), 17);
        let mut types: Vec<u8> = TYPE_BOOSTS.iter().map(|(_, t)| *t).collect();
        types.sort();
        assert_eq!(types, (0..=17).filter(|&t| t != 9).collect::<Vec<_>>(), "every type but MYSTERY, once");
    }

    /// pokemon.c 2463-2477: each kind's own item doubles its stat (x1.5 for SOUL DEW and CHOICE BAND), only for that
    /// kind and only on its side (the attacker's or the defender's); SOUL DEW not in the Battle Tower.
    #[test]
    fn the_kinds_own_items_in_the_damage_formula() {
        let s = Stats { attack: 101, defense: 80, sp_attack: 51, sp_defense: 60 };
        let none = (None, "BULBASAUR");
        let club = h("HOLD_EFFECT_THICK_CLUB", 0);
        assert_eq!(stat_items((Some(&club), "MAROWAK"), none, false, s).attack, 202);
        assert_eq!(stat_items((Some(&club), "Cubone"), none, false, s).attack, 202, "the kind's name in any case");
        assert_eq!(stat_items((Some(&club), "MACHOP"), none, false, s), s, "another kind: nothing");
        assert_eq!(stat_items(none, (Some(&club), "MAROWAK"), false, s), s, "a defender's club: nothing");
        assert_eq!(stat_items((None, "MAROWAK"), (Some(&club), "BULBASAUR"), false, s), s, "the club is the attacker's own");
        let powder = h("HOLD_EFFECT_METAL_POWDER", 0);
        assert_eq!(stat_items(none, (Some(&powder), "DITTO"), false, s).defense, 160);
        assert_eq!(stat_items((Some(&powder), "DITTO"), none, false, s), s, "the attacker's powder: nothing");
        let ball = h("HOLD_EFFECT_LIGHT_BALL", 0);
        assert_eq!(stat_items((Some(&ball), "PIKACHU"), none, false, s).sp_attack, 102);
        let tooth = h("HOLD_EFFECT_DEEP_SEA_TOOTH", 0);
        let scale = h("HOLD_EFFECT_DEEP_SEA_SCALE", 0);
        assert_eq!(stat_items((Some(&tooth), "CLAMPERL"), (Some(&scale), "CLAMPERL"), false, s), Stats { sp_attack: 102, sp_defense: 120, ..s });
        let dew = h("HOLD_EFFECT_SOUL_DEW", 0);
        assert_eq!(stat_items((Some(&dew), "LATIOS"), (Some(&dew), "LATIAS"), false, s), Stats { sp_attack: 76, sp_defense: 90, ..s }, "51*150/100 = 76");
        assert_eq!(stat_items((Some(&dew), "LATIOS"), none, true, s), s, "not in the Battle Tower");
        let band = h("HOLD_EFFECT_CHOICE_BAND", 0);
        assert_eq!(stat_items((Some(&band), "MAROWAK"), none, false, s).attack, 151, "101*150/100");
    }

    /// battle_script_commands.c 1596: FOCUS BAND (10) holds on a roll below its parameter; the roll is drawn only
    /// for a FOCUS BAND holder. 3232: LUCKY EGG gives x1.5 experience, rounded down.
    #[test]
    fn focus_band_and_lucky_egg() {
        let band = h("HOLD_EFFECT_FOCUS_BAND", 10);
        assert!(holds_focus_band(Some(&band)) && !holds_focus_band(None) && !holds_focus_band(Some(&h("HOLD_EFFECT_LEFTOVERS", 0))));
        assert!(focus_band(&band, 9) && !focus_band(&band, 10), "Random() % 100 < 10");
        let egg = h("HOLD_EFFECT_LUCKY_EGG", 0);
        assert_eq!((lucky_egg(Some(&egg), 101), lucky_egg(None, 101)), (151, 101));
    }

    /// battle_util.c 2454-2469, pokemon.c 1398: a confusion berry heals max HP / param at half HP or below; a nature
    /// that dislikes its flavour gets the confusing script (Adamant dislikes DRY; Hardy dislikes nothing).
    #[test]
    fn a_confusion_berry_heals_and_confuses_who_dislikes_it() {
        let wiki = h("HOLD_EFFECT_CONFUSE_DRY", 8);
        let mut m = holder(1000);
        m.stats[0] = 80;
        m.hp = 40;
        m.personality = 3; // Adamant
        let used = normal(&mut m, &wiki, false, |_| 0, |_| true).unwrap();
        assert_eq!((used.healed, m.hp, used.script), (10, 50, "BattleScript_BerryConfuseHealEnd2"));
        m.hp = 40;
        m.personality = 25; // Hardy
        assert_eq!(normal(&mut m, &wiki, false, |_| 0, |_| true).unwrap().script, "BattleScript_ItemHealHP_RemoveItem");
        m.hp = 41;
        assert_eq!(normal(&mut m, &wiki, false, |_| 0, |_| true), None, "above half");
        assert!(dislikes(3, 1) && !dislikes(3, 0) && dislikes(28, 1) && !dislikes(29, 1), "nature = personality % 25 (28: Adamant, 29: Naughty)");
    }

    /// battle_util.c 2471-2482, 2661-2707: the stat berries act at HP max / param or below (4: a quarter) and below
    /// +6, handing the raise to their script; LANSAT sets FOCUS ENERGY once; STARF draws until a stat below +6.
    #[test]
    fn the_stat_berries() {
        let liechi = h("HOLD_EFFECT_ATTACK_UP", 4);
        let mut m = holder(1000);
        m.stats[0] = 100;
        m.hp = 25;
        let used = normal(&mut m, &liechi, false, |_| 0, |_| true).unwrap();
        assert_eq!((used.raise, used.script, m.stages[0]), (Some((0, 1)), "BattleScript_BerryStatRaiseEnd2", 6), "raised by its script");
        assert_eq!(normal(&mut m, &h("HOLD_EFFECT_SP_DEFENSE_UP", 4), false, |_| 0, |_| true).unwrap().raise, Some((4, 1)));
        m.hp = 26;
        assert_eq!(normal(&mut m, &liechi, false, |_| 0, |_| true), None, "above a quarter");
        m.hp = 25;
        m.stages[0] = 12;
        assert_eq!(normal(&mut m, &liechi, false, |_| 0, |_| true), None, "already +6");
        let lansat = h("HOLD_EFFECT_CRITICAL_UP", 4);
        assert!(normal(&mut m, &lansat, false, |_| 0, |_| true).is_some() && m.status2 & STATUS2_FOCUS_ENERGY != 0);
        assert_eq!(normal(&mut m, &lansat, false, |_| 0, |_| true), None, "once");
        let starf = h("HOLD_EFFECT_RANDOM_STAT_UP", 4);
        let mut draws = vec![0u16, 2].into_iter();
        let used = random_stat_up(&m, &starf, false, || draws.next().unwrap()).unwrap();
        assert_eq!(used.raise, Some((2, 2)), "ATK is +6: drawn again, SPEED +2");
        let mut drawn = 0;
        assert_eq!(random_stat_up(&m, &starf, true, || { drawn += 1; 0 }), None);
        assert_eq!(drawn, 0, "no draw when it does not act");
    }

    /// battle_util.c 2536-2550, 2974-2988: WHITE HERB puts every lowered stage back, at the end of the turn (End2) and
    /// after a move (Ret); raised stages stay; nothing lowered, nothing happens.
    #[test]
    fn white_herb_restores_lowered_stages() {
        let herb = h("HOLD_EFFECT_RESTORE_STATS", 0);
        let mut m = holder(1000);
        m.stages = [4, 8, 6, 6, 5, 6, 3];
        assert_eq!(normal(&mut m, &herb, true, |_| 0, |_| true).unwrap().script, "BattleScript_WhiteHerbEnd2");
        assert_eq!(m.stages, [6, 8, 6, 6, 6, 6, 6]);
        assert_eq!(normal(&mut m, &herb, false, |_| 0, |_| true), None);
        m.stages[1] = 2;
        assert_eq!(move_end(&mut m, &herb).unwrap().script, "BattleScript_WhiteHerbRet");
        assert_eq!(m.stages[1], 6);
    }

    /// Part 4 against the source: QUICK CLAW (20) below 0xFFFF*20/100 = 13107; BRIGHT POWDER (10) takes a tenth of the
    /// hit chance; the crit stages; KING'S ROCK draws only after its conditions; SHELL BELL (8) heals dealt/8.
    #[test]
    fn turn_order_accuracy_crits_and_after_a_hit() {
        let claw = h("HOLD_EFFECT_QUICK_CLAW", 20);
        assert!(quick_claw(Some(&claw), 13106) && !quick_claw(Some(&claw), 13107) && !quick_claw(None, 0));
        let powder = h("HOLD_EFFECT_EVASION_UP", 10);
        assert_eq!((evasion_up(Some(&powder), 95), evasion_up(None, 95)), (85, 95), "95*90/100 = 85");
        assert_eq!(crit_stages(Some(&h("HOLD_EFFECT_SCOPE_LENS", 0)), "PIDGEY"), 1);
        assert_eq!(crit_stages(Some(&h("HOLD_EFFECT_STICK", 0)), "FARFETCHD"), 2);
        assert_eq!(crit_stages(Some(&h("HOLD_EFFECT_STICK", 0)), "PIDGEY"), 0, "the kind's own item");
        assert_eq!(crit_stages(Some(&h("HOLD_EFFECT_LUCKY_PUNCH", 0)), "Chansey"), 2);
        let rock = h("HOLD_EFFECT_FLINCH", 10);
        assert!(kings_rock_draws(Some(&rock), 12, true, true) && !kings_rock_draws(Some(&rock), 12, false, true) && !kings_rock_draws(Some(&rock), 12, true, false));
        assert!(!kings_rock_draws(Some(&rock), 0, true, true), "F1: no draw when gBattleMoveDamage is 0");
        assert!(kings_rock(&rock, 9, true, 5) && !kings_rock(&rock, 10, true, 5) && !kings_rock(&rock, 0, false, 5) && !kings_rock(&rock, 0, true, 0));
        let bell = h("HOLD_EFFECT_SHELL_BELL", 8);
        assert_eq!(shell_bell(Some(&bell), 50, true, 50, false, 10, 40), Some(6));
        assert_eq!(shell_bell(Some(&bell), 50, true, 5, false, 10, 40), Some(1), "at least 1");
        assert_eq!(shell_bell(Some(&bell), 50, true, 50, false, 40, 40), None, "full HP");
        assert_eq!(shell_bell(Some(&bell), 50, true, 50, true, 10, 40), None, "hit itself");
        assert_eq!(shell_bell(Some(&bell), 50, true, 0xFFFF, false, 10, 40), None);
        assert_eq!(shell_bell(Some(&bell), 0, true, 50, false, 10, 40), None, "F1: gBattleMoveDamage 0");
    }

    /// battle_util.c 2620-2631: LEFTOVERS heals a sixteenth (at least 1) below full HP, not on a move's turn, no
    /// more than is missing, and keeps the item.
    #[test]
    fn leftovers_heals_a_sixteenth() {
        let left = h("HOLD_EFFECT_LEFTOVERS", 0);
        let mut m = holder(1000);
        m.stats[0] = 100;
        m.hp = 50;
        let used = normal(&mut m, &left, false, |_| 0, |_| true).unwrap();
        assert_eq!((used.healed, m.hp, used.script), (6, 56, "BattleScript_ItemHealHP_End2"));
        m.hp = 98;
        assert_eq!(normal(&mut m, &left, false, |_| 0, |_| true).unwrap().healed, 2, "no more than is missing");
        assert_eq!(normal(&mut m, &left, false, |_| 0, |_| true), None, "at full HP");
        m.hp = 50;
        assert_eq!(normal(&mut m, &left, true, |_| 0, |_| true), None, "not on a move's turn");
        m.stats[0] = 10;
        m.hp = 5;
        assert_eq!(normal(&mut m, &left, false, |_| 0, |_| true).unwrap().healed, 1, "at least 1");
    }

    /// battle_util.c 2558-2569: an HP berry acts at half HP or below, not on a move's turn, and heals its parameter
    /// but no more than is missing.
    #[test]
    fn an_hp_berry_heals_at_half_and_not_on_a_move_turn() {
        let sitrus = h("HOLD_EFFECT_RESTORE_HP", 30);
        let mut m = holder(1000);
        let max = m.stats[0];
        m.hp = max / 2 + 1;
        assert_eq!(normal(&mut m, &sitrus, false, |_| 0, |_| true), None, "above half");
        m.hp = max / 2;
        assert_eq!(normal(&mut m, &sitrus, true, |_| 0, |_| true), None, "a move's turn");
        let used = normal(&mut m, &sitrus, false, |_| 0, |_| true).unwrap();
        assert_eq!((used.script, used.healed, m.hp), ("BattleScript_ItemHealHP_RemoveItem", 30.min(max - max / 2), (max / 2 + 30).min(max)));
        let mut low = holder(1000);
        low.stats[0] = 20;
        low.hp = 10;
        assert_eq!(normal(&mut low, &sitrus, false, |_| 0, |_| true).unwrap().healed, 10, "no more than is missing");
        low.hp = 0;
        assert_eq!(normal(&mut low, &sitrus, false, |_| 0, |_| true), None, "a fainted holder");
    }

    /// battle_util.c 2570-2604, 2836-2838: LEPPA restores the first slot at 0 PP by 10, up to its maximum; the
    /// battle's PP changes only for a move that is its own (not TRANSFORM's or MIMIC's).
    #[test]
    fn a_pp_berry_restores_the_first_empty_slot() {
        let leppa = h("HOLD_EFFECT_RESTORE_PP", 10);
        let mut m = holder(1000);
        assert_eq!(normal(&mut m, &leppa, false, |_| 30, |_| true), None, "no slot at 0");
        m.pp = vec![0, 0];
        let used = normal(&mut m, &leppa, false, |_| 30, |_| true).unwrap();
        assert_eq!((used.pp, m.pp.clone()), (Some((0, 10)), vec![10, 0]), "the first slot only");
        m.pp = vec![5, 0];
        assert_eq!(normal(&mut m, &leppa, false, |_| 4, |_| true).unwrap().pp, Some((1, 4)), "up to the maximum");
        m.pp = vec![5, 0];
        assert_eq!(normal(&mut m, &leppa, false, |_| 30, |_| false).unwrap().pp, Some((1, 10)));
        assert_eq!(m.pp, vec![5, 0], "a copied move's battle PP stays");
        assert_eq!(normal(&mut m, &leppa, true, |_| 30, |_| true), None, "not on a move's turn");
    }

    /// battle_util.c 2725-2826 and 2861-2973: each cure takes its own problem only, sleep with its nightmare,
    /// poison with the toxic counter; End2 at the end of the turn, Ret after a move.
    #[test]
    fn each_cure_takes_its_own_problem() {
        let cases = [
            ("HOLD_EFFECT_CURE_PAR", STATUS1_PARALYSIS, 0, "BattleScript_BerryCurePrlzEnd2", "BattleScript_BerryCureParRet"),
            ("HOLD_EFFECT_CURE_PSN", STATUS1_TOXIC_POISON | (3 << 8), 0, "BattleScript_BerryCurePsnEnd2", "BattleScript_BerryCurePsnRet"),
            ("HOLD_EFFECT_CURE_BRN", STATUS1_BURN, 0, "BattleScript_BerryCureBrnEnd2", "BattleScript_BerryCureBrnRet"),
            ("HOLD_EFFECT_CURE_FRZ", STATUS1_FREEZE, 0, "BattleScript_BerryCureFrzEnd2", "BattleScript_BerryCureFrzRet"),
            ("HOLD_EFFECT_CURE_SLP", 3, STATUS2_NIGHTMARE, "BattleScript_BerryCureSlpEnd2", "BattleScript_BerryCureSlpRet"),
            ("HOLD_EFFECT_CURE_CONFUSION", 0, 2, "BattleScript_BerryCureConfusionEnd2", "BattleScript_BerryCureConfusionRet"),
            ("HOLD_EFFECT_CURE_ATTRACT", 0, 1 << 17, "BattleScript_BerryCureChosenStatusEnd2", "BattleScript_BerryCureChosenStatusRet"),
        ];
        for (effect, s1, s2, end2, ret) in cases {
            let berry = h(effect, 0);
            for at_end in [true, false] {
                let mut m = holder(1000);
                m.status = s1;
                m.status2 = s2;
                let used = if at_end { normal(&mut m, &berry, true, |_| 0, |_| true) } else { move_end(&mut m, &berry) };
                assert_eq!(used.map(|u| u.script), Some(if at_end { end2 } else { ret }), "{effect}");
                assert_eq!((m.status, m.status2), (0, 0), "{effect}: cured whole");
            }
            // Another problem is not its own.
            let mut other = holder(1000);
            other.status = if s1 == STATUS1_BURN { STATUS1_PARALYSIS } else { STATUS1_BURN };
            other.status2 = 0;
            if effect != "HOLD_EFFECT_CURE_BRN" || other.status != STATUS1_BURN {
                let before = other.status;
                assert_eq!(normal(&mut other, &berry, false, |_| 0, |_| true), None, "{effect} on another problem");
                assert_eq!(other.status, before);
            }
        }
        // The partial cures leave the rest: CURE_PAR on a paralysed, confused holder leaves the confusion.
        let mut m = holder(1000);
        m.status = STATUS1_PARALYSIS;
        m.status2 = 1;
        normal(&mut m, &h("HOLD_EFFECT_CURE_PAR", 0), false, |_| 0, |_| true).unwrap();
        assert_eq!((m.status, m.status2), (0, 1));
    }

    /// battle_util.c 2774-2815: LUM cures every problem and confusion; two problems say "normalized" at the end
    /// of the turn, one says "cured"; after a move the one-problem line always (2944-2973).
    #[test]
    fn lum_cures_everything_and_counts_for_its_line() {
        let lum = h("HOLD_EFFECT_CURE_STATUS", 0);
        let mut m = holder(1000);
        m.status = STATUS1_BURN;
        m.status2 = 2 | STATUS2_INFATUATION;
        let used = normal(&mut m, &lum, true, |_| 0, |_| true).unwrap();
        assert!(used.several, "burn and confusion");
        assert_eq!((m.status, m.status2), (0, STATUS2_INFATUATION), "attraction is not a status here");
        let mut one = holder(1000);
        one.status = 2;
        one.status2 = STATUS2_NIGHTMARE;
        let used = normal(&mut one, &lum, false, |_| 0, |_| true).unwrap();
        assert!(!used.several);
        assert_eq!(one.status2, 0, "sleep's nightmare goes with it");
        let mut after = holder(1000);
        after.status = STATUS1_POISON;
        after.status2 = 1;
        assert!(!move_end(&mut after, &lum).unwrap().several, "after a move: the one-problem line");
        assert_eq!(normal(&mut holder(1000), &lum, false, |_| 0, |_| true), None, "nothing to cure");
    }
}

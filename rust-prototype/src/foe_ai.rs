//! What a trainer does with a turn of a DOUBLE battle before it picks a move: switch a Pokemon out or use an item from its bag
//! (AI_TrySwitchOrUseItem and everything it calls, battle_ai_switch_items.c 358-402, 562-674), ported line by line, with FireRed's
//! draws of the generator in FireRed's order. OpponentHandleChooseAction runs it for every trainer battler that has no multi-turn move or
//! recharge to finish (battle_controller_opponent.c 1337-1342; battle_main.c 3109-3135), in a double and in a single battle alike; this
//! module is the double's. (A single battle's trainer keeps the design's cases of `Battle::foe_acts`, TA-10 and TA-13.)
//!
//! The party the trainer picks from is `Battle::party_order[1]`; the one in a place is read at its battler (`Battle::mons`), as the
//! party's HP is current in FireRed's gEnemyParty (`party_hp`). A target known by its types and ability is read through
//! `engine::ai_type_calc` (AI_TypeCalc), which sees `gBattleMons[].types`: a TRANSFORMed or CONVERTed battler's current ones, where
//! FireRed reads its species' own (a difference only for a battler whose types changed).

use crate::battle::{side_of, Battle, DoubleAction, FoeItem, Mon};
use crate::battle_data::BattleData;
use crate::engine::{ai_type_calc, double_foe_suitable, DOESNT_AFFECT_FOE, NOT_VERY_EFFECTIVE, SUPER_EFFECTIVE};

const SHADOW_TAG: u8 = 23;
const ARENA_TRAP: u8 = 71;
const MAGNET_PULL: u8 = 42;
const NATURAL_CURE: u8 = 30;
const FLASH_FIRE: u8 = 18;
const WATER_ABSORB: u8 = 11;
const VOLT_ABSORB: u8 = 10;
const TYPE_STEEL: u8 = 8;
const STATUS1_SLEEP: u32 = 7;
/// STATUS2_WRAPPED (bits 13-15) and STATUS2_ESCAPE_PREVENTION (bit 26).
const WRAPPED_OR_ESCAPE_PREVENTION: u32 = (0b111 << 13) | (1 << 26);
/// STATUS3_ROOTED (bit 10) and STATUS3_PERISH_SONG (bit 5).
const STATUS3_ROOTED: u32 = 1 << 10;
const STATUS3_PERISH_SONG: u32 = 1 << 5;

/// The party's HP as FireRed's gEnemyParty has it: a Pokemon in a place is its battler's.
fn party_hp(b: &Battle, side: usize, i: usize) -> u16 {
    match b.battlers().find(|&x| side_of(x) == side && b.party_active[x] == i) {
        Some(x) => b.mons[x].hp,
        None => b.party_order[side].get(i).map_or(0, |m| m.hp),
    }
}

/// The battler's second place of ShouldSwitch and its kin: the partner's, or its own when the partner's place is absent
/// (gAbsentBattlerFlags).
fn partner_or_self(b: &Battle, a: usize) -> usize {
    if b.absent[a ^ 2] { a } else { a ^ 2 }
}

/// The party Pokemon no choice may take: the ones in either place (`gBattlerPartyIndexes[battlerIn1]`, `[battlerIn2]`) and the ones either
/// has already picked (`monToSwitchIntoId + battlerIn1`, `+ battlerIn2`).
/// monToSwitchIntoId of a battler: the party place it chose to switch to this turn (the player's battlers are 0 and 2).
fn pick_of(b: &Battle, battler: usize) -> Option<usize> {
    if battler % 2 == 0 { b.player_picks[battler] } else { b.foe_picks[battler] }
}

fn left_out(b: &Battle, i: usize, in1: usize, in2: usize) -> bool {
    b.party_active[in1] == i || b.party_active[in2] == i || pick_of(b, in1) == Some(i) || pick_of(b, in2) == Some(i)
}

/// The Pokemon of the trainer's party that could be sent in (every loop of the file that starts with the same five tests).
fn able(b: &Battle, i: usize, in1: usize, in2: usize) -> bool {
    party_hp(b, 1, i) != 0 && !left_out(b, i, in1, in2)
}

fn moves_of(m: &Mon) -> Vec<String> {
    m.moves.iter().take(4).filter(|x| x.as_str() != "MOVE_NONE").cloned().collect()
}

/// What gLastLandedMoves holds for a battler.
enum Landed {
    /// MOVE_NONE.
    Nothing,
    /// 0xFFFF: an entry for a turn that did not count as a move.
    Unavailable,
    Move(String),
}

fn landed(b: &Battle, a: usize) -> Landed {
    match b.last_landed[a].as_deref() {
        None => Landed::Nothing,
        Some(crate::engine::MOVE_UNAVAILABLE) => Landed::Unavailable,
        Some(m) => Landed::Move(m.to_string()),
    }
}

/// gBattleMoves[gLastLandedMoves].power: MOVE_NONE's row has none; the move 0xFFFF has no row (read as none).
fn landed_power(all: &BattleData, l: &Landed) -> u32 {
    match l {
        Landed::Move(m) => all.moves.get(m).map_or(0, |m| m.power),
        _ => 0,
    }
}

/// ShouldSwitchIfPerishSong (battle_ai_switch_items.c 14-28).
fn should_switch_if_perish_song(b: &Battle, a: usize) -> bool {
    b.mons[a].status3 & STATUS3_PERISH_SONG != 0 && b.perish_timer[a] == 0
}

/// HasSuperEffectiveMoveAgainstOpponents (battle_ai_switch_items.c 189-228): any move of the battler super effective against the player's
/// left place or, in a double, its right one, each hit of the first chance (the draw `Random() % 10`, unless `no_rng`) one in ten gone.
fn has_super_effective(b: &mut Battle, all: &BattleData, a: usize, no_rng: bool) -> Result<bool, String> {
    let moves = moves_of(&b.mons[a]);
    for o in [0usize, 2] {
        if b.absent[o] {
            continue;
        }
        let (types, ability) = (b.mons[o].types, b.mons[o].ability);
        for mv in &moves {
            if ai_type_calc(all, mv, types, ability)? & SUPER_EFFECTIVE != 0 && (no_rng || b.rng.next() % 10 != 0) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// AreStatsRaised (battle_ai_switch_items.c 230-241): the raises over the neutral stage add up to more than three.
fn are_stats_raised(b: &Battle, a: usize) -> bool {
    b.mons[a].stages.iter().filter(|&&s| s > 6).map(|&s| u32::from(s) - 6).sum::<u32>() > 3
}

/// FindMonThatAbsorbsOpponentsMove (battle_ai_switch_items.c 71-139): the move that last landed on the battler is FIRE, WATER or ELECTRIC and
/// a Pokemon in the party has the ability that absorbs it (half the time, a draw for each such Pokemon).
fn find_mon_that_absorbs(b: &mut Battle, all: &BattleData, a: usize) -> Result<Option<usize>, String> {
    if (has_super_effective(b, all, a, true)? && b.rng.next() % 3 != 0) || matches!(landed(b, a), Landed::Nothing) {
        return Ok(None);
    }
    let last = landed(b, a);
    let Landed::Move(last) = last else { return Ok(None) }; // 0xFFFF
    let Some(row) = all.moves.get(&last).filter(|m| m.power != 0) else { return Ok(None) };
    let absorbing = match row.kind.as_str() {
        "TYPE_FIRE" => FLASH_FIRE,
        "TYPE_WATER" => WATER_ABSORB,
        "TYPE_ELECTRIC" => VOLT_ABSORB,
        _ => return Ok(None),
    };
    if b.mons[a].ability == absorbing {
        return Ok(None);
    }
    let (in1, in2) = (a, partner_or_self(b, a));
    for i in 0..b.party_order[1].len() {
        if !able(b, i, in1, in2) {
            continue;
        }
        if b.party_order[1][i].ability == absorbing && b.rng.next() & 1 != 0 {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

/// FindMonWithFlagsAndSuperEffective (battle_ai_switch_items.c 243-300): a Pokemon in the party that the move that last landed on the battler
/// would hit with `flags` (no effect, or not very effective), and that has a move super effective at who used it, one draw `Random() %
/// modulo` for each such move. FireRed leaves `battlerIn1` on that user for the rest of the loop (its own variable is overwritten at 286),
/// so the Pokemon the later ones are measured against are the PLAYER'S battler's party index and pick; kept as it is.
fn find_mon_with_flags(b: &mut Battle, all: &BattleData, a: usize, flags: u8, modulo: u16) -> Result<Option<usize>, String> {
    let last = landed(b, a);
    if matches!(last, Landed::Nothing) {
        return Ok(None);
    }
    let by = b.last_hit_by[a];
    let power = landed_power(all, &last);
    let Landed::Move(last) = last else { return Ok(None) };
    let Some(by) = by else { return Ok(None) };
    if power == 0 {
        return Ok(None);
    }
    let (mut in1, in2) = (a, partner_or_self(b, a));
    for i in 0..b.party_order[1].len() {
        if !able(b, i, in1, in2) {
            continue;
        }
        let (types, ability) = (b.party_order[1][i].types, b.party_order[1][i].ability);
        if ai_type_calc(all, &last, types, ability)? & flags != 0 {
            in1 = by;
            let (utypes, uability) = (b.mons[in1].types, b.mons[in1].ability);
            for mv in moves_of(&b.party_order[1][i]) {
                if ai_type_calc(all, &mv, utypes, uability)? & SUPER_EFFECTIVE != 0 && b.rng.next() % modulo == 0 {
                    return Ok(Some(i));
                }
            }
        }
    }
    Ok(None)
}

/// ShouldSwitchIfNaturalCure (battle_ai_switch_items.c 141-187). The answer is `Some(pick)` when it switches, `pick` None for PARTY_SIZE (the
/// most suitable one is chosen).
fn should_switch_if_natural_cure(b: &mut Battle, all: &BattleData, a: usize) -> Result<Option<Option<usize>>, String> {
    let m = &b.mons[a];
    if m.status & STATUS1_SLEEP == 0 || m.ability != NATURAL_CURE || m.hp < m.stats[0] / 2 {
        return Ok(None);
    }
    let last = landed(b, a);
    if matches!(last, Landed::Nothing | Landed::Unavailable) && b.rng.next() & 1 != 0 {
        return Ok(Some(None));
    } else if landed_power(all, &last) == 0 && b.rng.next() & 1 != 0 {
        return Ok(Some(None));
    }
    if let Some(i) = find_mon_with_flags(b, all, a, DOESNT_AFFECT_FOE, 1)? {
        return Ok(Some(Some(i)));
    }
    if let Some(i) = find_mon_with_flags(b, all, a, NOT_VERY_EFFECTIVE, 1)? {
        return Ok(Some(Some(i)));
    }
    if b.rng.next() & 1 != 0 {
        return Ok(Some(None));
    }
    Ok(None)
}

/// ShouldSwitch (battle_ai_switch_items.c 302-356): `Some(Some(slot))` to switch to that Pokemon, `Some(None)` to switch to the most suitable
/// one, `None` to stay.
fn should_switch(b: &mut Battle, all: &BattleData, a: usize) -> Result<Option<Option<usize>>, String> {
    let m = &b.mons[a];
    let on_other_side = |ability: u8| b.battlers().any(|x| side_of(x) != side_of(a) && b.mons[x].ability == ability);
    if m.status2 & WRAPPED_OR_ESCAPE_PREVENTION != 0 || m.status3 & STATUS3_ROOTED != 0 || on_other_side(SHADOW_TAG) || on_other_side(ARENA_TRAP) {
        return Ok(None);
    }
    if b.battlers().any(|x| b.mons[x].ability == MAGNET_PULL) && m.types.contains(&TYPE_STEEL) {
        return Ok(None);
    }
    let (in1, in2) = (a, partner_or_self(b, a));
    let available = (0..b.party_order[1].len()).filter(|&i| able(b, i, in1, in2)).count();
    if available == 0 {
        return Ok(None);
    }
    // ShouldSwitchIfPerishSong, ShouldSwitchIfWonderGuard (a double battle gives up at once), FindMonThatAbsorbsOpponentsMove,
    // ShouldSwitchIfNaturalCure, in that order.
    if should_switch_if_perish_song(b, a) {
        return Ok(Some(None));
    }
    if let Some(i) = find_mon_that_absorbs(b, all, a)? {
        return Ok(Some(Some(i)));
    }
    if let Some(pick) = should_switch_if_natural_cure(b, all, a)? {
        return Ok(Some(pick));
    }
    if has_super_effective(b, all, a, false)? || are_stats_raised(b, a) {
        return Ok(None);
    }
    if let Some(i) = find_mon_with_flags(b, all, a, DOESNT_AFFECT_FOE, 2)? {
        return Ok(Some(Some(i)));
    }
    if let Some(i) = find_mon_with_flags(b, all, a, NOT_VERY_EFFECTIVE, 3)? {
        return Ok(Some(Some(i)));
    }
    Ok(None)
}

/// The sort of item FireRed's GetAI_ItemType (battle_ai_switch_items.c 536-550) makes of one a trainer carries, read from the item's own
/// row of the effect table: FULL RESTORE (by its number), a healing item (HP amount, `ITEM4_HEAL_HP`), a cure (`ITEM3_STATUS_ALL`), an X item
/// or DIRE HIT, GUARD SPEC, or none of these.
pub(crate) enum Kind {
    FullRestore,
    HealHp(u16),
    CureCondition,
    XStat,
    GuardSpecs,
    NotRecognizable,
}

const ITEM0_X_ATTACK: u8 = 0x0F;
const ITEM0_DIRE_HIT: u8 = 0x30;
const ITEM1_X_SPEED: u8 = 0x0F;
const ITEM1_X_DEFEND: u8 = 0xF0;
const ITEM2_X_SPATK: u8 = 0x0F;
const ITEM2_X_ACCURACY: u8 = 0xF0;
const ITEM3_STATUS_ALL: u8 = 0x3F;
const ITEM3_GUARD_SPEC: u8 = 0x80;
const ITEM4_HEAL_HP: u8 = 0x04;

/// The item's row, a byte of it (a short row reads 0).
fn byte(row: &[u8], i: usize) -> u8 {
    row.get(i).copied().unwrap_or(0)
}

pub(crate) fn kind_of(item: &FoeItem, row: &[u8]) -> Kind {
    if item.full_restore {
        Kind::FullRestore
    } else if byte(row, 4) & ITEM4_HEAL_HP != 0 {
        // GetItemEffectParamOffset(item, 4, 4) (pokemon.c 4843-4950): the arguments start at 6, one for each of EV_HP and EV_ATK before HEAL_HP.
        let at = 6 + usize::from(byte(row, 4) & 1) + usize::from(byte(row, 4) >> 1 & 1);
        Kind::HealHp(u16::from(byte(row, at)))
    } else if byte(row, 3) & ITEM3_STATUS_ALL != 0 {
        Kind::CureCondition
    } else if byte(row, 0) & (ITEM0_DIRE_HIT | ITEM0_X_ATTACK) != 0 || byte(row, 1) != 0 || byte(row, 2) != 0 {
        Kind::XStat
    } else if byte(row, 3) & ITEM3_GUARD_SPEC != 0 {
        Kind::GuardSpecs
    } else {
        Kind::NotRecognizable
    }
}

/// The conditions a cure item is chosen for, as AI_itemFlags has them (battle_ai_switch_items.c 598-632): each condition the Pokemon has AND
/// the item cures (`cures` is the row's field 3): sleep 0x20, poison 0x10, burn 0x8, freeze 0x4, paralysis 0x2, confusion 0x1. An ANTIDOTE
/// on a sleeper gives none.
fn cure_flags(m: &Mon, cures: u8) -> u8 {
    let mut flags = 0;
    if cures & 0x20 != 0 && m.status & STATUS1_SLEEP != 0 {
        flags |= 0x20;
    }
    if cures & 0x10 != 0 && m.status & (8 | 128) != 0 {
        flags |= 0x10;
    }
    if cures & 0x8 != 0 && m.status & 16 != 0 {
        flags |= 0x8;
    }
    if cures & 0x4 != 0 && m.status & 32 != 0 {
        flags |= 0x4;
    }
    if cures & 0x2 != 0 && m.status & 64 != 0 {
        flags |= 0x2;
    }
    if cures & 0x1 != 0 && m.status2 & 7 != 0 {
        flags |= 0x1;
    }
    flags
}

/// The stat flags an X item is used for (battle_ai_switch_items.c 624-641): X ATTACK 0x1, X DEFEND 0x2, X SPEED 0x4, X SPECIAL 0x8, X ACCURACY
/// 0x20, DIRE HIT 0x80.
fn x_flags(row: &[u8]) -> u8 {
    let mut flags = 0;
    if byte(row, 0) & ITEM0_X_ATTACK != 0 {
        flags |= 0x1;
    }
    if byte(row, 1) & ITEM1_X_DEFEND != 0 {
        flags |= 0x2;
    }
    if byte(row, 1) & ITEM1_X_SPEED != 0 {
        flags |= 0x4;
    }
    if byte(row, 2) & ITEM2_X_SPATK != 0 {
        flags |= 0x8;
    }
    if byte(row, 2) & ITEM2_X_ACCURACY != 0 {
        flags |= 0x20;
    }
    if byte(row, 0) & ITEM0_DIRE_HIT != 0 {
        flags |= 0x80;
    }
    flags
}

/// ShouldUseItem (battle_ai_switch_items.c 562-674): walks the trainer's four item places, the first that fits the battler is taken out of
/// its place and chosen. A later place is only looked at while there are no more able Pokemon in the party than the items left would need
/// (`validMons > (itemsNo - i) + 1` skips it). An item with no row is passed over; one with a row the AI does not know ends the whole
/// walk (`return FALSE`). The item and the flags it was chosen for (the conditions a cure is for, the stats an X item raises).
fn should_use_item(b: &mut Battle, a: usize) -> Option<(FoeItem, u8)> {
    let valid = (0..b.party_order[1].len()).filter(|&i| party_hp(b, 1, i) != 0).count() as i32;
    for i in 0..4usize {
        if i != 0 && valid > (i32::from(b.foe_items_no) - i as i32) + 1 {
            continue;
        }
        let Some(item) = b.foe_item_slots[i].clone() else { continue };
        let Some(row) = item.row.clone() else { continue };
        let m = &b.mons[a];
        let (hp, max) = (m.hp, m.stats[0]);
        let mut flags = 0;
        let should = match kind_of(&item, &row) {
            Kind::FullRestore => hp < max / 4 && hp != 0,
            Kind::HealHp(param) => hp != 0 && (hp < max / 4 || max - hp > param),
            Kind::CureCondition => {
                flags = cure_flags(m, byte(&row, 3));
                flags != 0
            }
            Kind::XStat => {
                flags = 0;
                if b.first_turn[a] == 0 {
                    false
                } else {
                    flags = x_flags(&row);
                    true
                }
            }
            Kind::GuardSpecs => b.first_turn[a] != 0 && b.mist_turns[side_of(a)] == 0,
            Kind::NotRecognizable => return None,
        };
        if should {
            b.foe_item_slots[i] = None;
            return Some((item, flags));
        }
    }
    None
}

/// AI_TrySwitchOrUseItem for the trainer's battler `a` (1 or 3) of a double trainer battle (battle_ai_switch_items.c 358-402, with
/// OpponentHandleChoosePokemon's fallback, battle_controller_opponent.c 1412-1445): `Some(DoubleAction::Switch(slot))` to switch to a
/// party Pokemon (its choice is kept in `Battle::foe_picks` for the other place's choice to leave out), `Some(DoubleAction::TrainerItem)`
/// for an item, None when it goes on to choose a move. A wild Pokemon never does either.
pub fn try_switch_or_use_item(b: &mut Battle, all: &BattleData, a: usize) -> Result<Option<DoubleAction>, String> {
    if b.is_wild {
        return Ok(None);
    }
    if let Some(pick) = should_switch(b, all, a)? {
        let slot = match pick {
            Some(i) => i,
            None => {
                // GetMostSuitableMonToSwitchInto, then (nothing suited) the first Pokemon that is up and not taken.
                let picked: Vec<usize> = [1usize, 3].iter().filter_map(|&x| b.foe_picks[x]).collect();
                let best = double_foe_suitable(b, all, a, &picked)?;
                let first = (0..b.party_order[1].len()).find(|&i| able(b, i, 1, 3));
                best.or(first).ok_or_else(|| format!("battler {a} switches and has nobody to send in"))?
            }
        };
        b.foe_picks[a] = Some(slot);
        return Ok(Some(DoubleAction::Switch(slot)));
    }
    Ok(should_use_item(b, a).map(|(item, flags)| DoubleAction::TrainerItem { item, flags }))
}

/// PokemonUseItemEffects (pokemon.c 4056-4260) for a trainer's item on its battler `a`, read from the item's row field by field: infatuation,
/// DIRE HIT, the X stats, GUARD SPEC (the side's mist), the cures (sleep also takes the NIGHTMARE), then the HP (field 4: 0xFF all, 0xFE half).
/// The effect lands on the battler using the item (FireRed's gActiveBattler is the one the turn's last battle step left; this is the user).
pub(crate) fn use_item_effects(b: &mut Battle, a: usize, row: &[u8]) {
    const MAX_STAGE: u8 = 12;
    let m = &mut b.mons[a];
    if byte(row, 0) & 0x80 != 0 {
        m.status2 &= !(0xF << 16);
    }
    if byte(row, 0) & ITEM0_DIRE_HIT != 0 {
        m.status2 |= 1 << 20;
    }
    // (stage index, amount): ATK, DEF, SPEED, SPATK, ACC in Mon::stages' order (Attack, Defense, Speed, Sp. Attack, Sp. Defense, Accuracy, Evasion).
    for (stage, add) in [
        (0usize, byte(row, 0) & ITEM0_X_ATTACK),
        (1, (byte(row, 1) & ITEM1_X_DEFEND) >> 4),
        (2, byte(row, 1) & ITEM1_X_SPEED),
        (5, (byte(row, 2) & ITEM2_X_ACCURACY) >> 4),
        (3, byte(row, 2) & ITEM2_X_SPATK),
    ] {
        if add != 0 && m.stages[stage] < MAX_STAGE {
            m.stages[stage] = (m.stages[stage] + add).min(MAX_STAGE);
        }
    }
    if byte(row, 3) & ITEM3_GUARD_SPEC != 0 && b.mist_turns[side_of(a)] == 0 {
        b.mist_turns[side_of(a)] = 5;
    }
    let m = &mut b.mons[a];
    let cures = byte(row, 3);
    if cures & 0x20 != 0 && m.status & STATUS1_SLEEP != 0 {
        m.status &= !STATUS1_SLEEP;
        m.status2 &= !(1 << 27);
    }
    if cures & 0x10 != 0 {
        m.status &= !(8 | 128 | 0xF00);
    }
    if cures & 0x8 != 0 {
        m.status &= !16;
    }
    if cures & 0x4 != 0 {
        m.status &= !32;
    }
    if cures & 0x2 != 0 {
        m.status &= !64;
    }
    if cures & 0x1 != 0 {
        m.status2 &= !7;
    }
    if byte(row, 4) & ITEM4_HEAL_HP != 0 && m.hp != 0 {
        let at = 6 + usize::from(byte(row, 4) & 1) + usize::from(byte(row, 4) >> 1 & 1);
        let max = u32::from(m.stats[0]);
        let amount = match byte(row, at) {
            0xFF => max,
            0xFE => (max / 2).max(1),
            n => u32::from(n),
        };
        m.hp = (u32::from(m.hp) + amount).min(max) as u16;
    }
}

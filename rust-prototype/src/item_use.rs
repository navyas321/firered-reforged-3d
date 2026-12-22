//! Items used on a Pokemon, built whole from FireRed's item effect table (0.10.0 S-7, BL-2964 E2): PokemonUseItemEffects
//! (pokemon.c 4001-4600) and PokemonItemUseNoEffect, GetItemEffectType (party_menu.c 5327), the messages of
//! GetMedicineItemEffectMessage (party_menu.c 4339) and Battle_PrintStatBoosterEffectMessage (pokemon.c 4965).
//!
//! The table is imported (tools/import_core.py reads item_effects.h through the compiler; `Data::item_effects` holds the
//! bytes of its 63 rows), never typed here: this file reads a row's bytes as the original does, field 0 to field 5 and
//! then the arguments. An item has an effect if it has a row; every row is handled (`handled_rows` counts them in a test).
//!
//! One function does both the effect and the question "would it do anything" (the original has two functions that
//! mirror each other): `check` works on copies and says whether `apply` would change something. A Pokemon in a battle
//! is also a battler: its battle state goes in a `Battler`, which `apply` changes beside the party Pokemon as the
//! original changes gBattleMons beside the party's data.
//!
//! Where this differs from FireRed (listed on the pull request): the friendship +1 for a Pokemon met in the place the
//! player is in (no met place is kept), and a held ENIGMA BERRY (not in this game).
use crate::core::{Data, Pokemon};
use std::collections::HashMap;

/// include/constants/item_effects.h, field by field.
pub const ARG_START: usize = 6;
const ITEM0_X_ATTACK: u8 = 0x0F;
const ITEM0_DIRE_HIT: u8 = 0x30;
const ITEM0_SACRED_ASH: u8 = 0x40;
const ITEM0_INFATUATION: u8 = 0x80;
const ITEM1_X_SPEED: u8 = 0x0F;
const ITEM1_X_DEFEND: u8 = 0xF0;
const ITEM2_X_SPATK: u8 = 0x0F;
const ITEM2_X_ACCURACY: u8 = 0xF0;
const ITEM3_CONFUSION: u8 = 0x1;
const ITEM3_PARALYSIS: u8 = 0x2;
const ITEM3_FREEZE: u8 = 0x4;
const ITEM3_BURN: u8 = 0x8;
const ITEM3_POISON: u8 = 0x10;
const ITEM3_SLEEP: u8 = 0x20;
const ITEM3_LEVEL_UP: u8 = 0x40;
const ITEM3_GUARD_SPEC: u8 = 0x80;
const ITEM3_STATUS_ALL: u8 = 0x3F;
const ITEM4_EV_HP: u8 = 0x1;
const ITEM4_EV_ATK: u8 = 0x2;
const ITEM4_HEAL_HP: u8 = 0x4;
const ITEM4_HEAL_PP_ALL: u8 = 0x8;
const ITEM4_HEAL_PP_ONE: u8 = 0x10;
const ITEM4_PP_UP: u8 = 0x20;
const ITEM4_REVIVE: u8 = 0x40;
const ITEM4_EVO_STONE: u8 = 0x80;
const ITEM5_EV_DEF: u8 = 0x1;
const ITEM5_EV_SPEED: u8 = 0x2;
const ITEM5_EV_SPDEF: u8 = 0x4;
const ITEM5_EV_SPATK: u8 = 0x8;
const ITEM5_PP_MAX: u8 = 0x10;
const ITEM6_HEAL_HP_FULL: u8 = 0xFF;
const ITEM6_HEAL_HP_HALF: u8 = 0xFE;
const ITEM6_HEAL_HP_LVL_UP: u8 = 0xFD;
const MAX_TOTAL_EVS: u32 = 510;
const EV_ITEM_RAISE_LIMIT: u32 = 100;
const MAX_FRIENDSHIP: i32 = 255;
const MAX_LEVEL: u8 = 100;
pub const MAX_STAT_STAGE: u8 = 12;
/// STATUS1 bits (include/constants/battle.h).
const STATUS1_SLEEP: u32 = 7;
const STATUS1_POISON: u32 = 1 << 3;
const STATUS1_BURN: u32 = 1 << 4;
const STATUS1_FREEZE: u32 = 1 << 5;
const STATUS1_PARALYSIS: u32 = 1 << 6;
const STATUS1_TOXIC_POISON: u32 = 1 << 7;
const STATUS1_TOXIC_COUNTER: u32 = 0xF00;
const STATUS1_PSN_ANY: u32 = STATUS1_POISON | STATUS1_TOXIC_POISON;
/// STATUS2 bits.
const STATUS2_CONFUSION: u32 = 7;
const STATUS2_INFATUATION: u32 = 0xF << 16;
pub const STATUS2_FOCUS_ENERGY: u32 = 1 << 20;
const STATUS2_TRANSFORMED: u32 = 1 << 21;
const STATUS2_NIGHTMARE: u32 = 1 << 27;
/// The ev slot (FireRed's order: HP, ATTACK, DEFENSE, SPEED, SP. ATK, SP. DEF) of sGetMonDataEVConstants' entries,
/// which end with SP. DEF then SP. ATK (pokemon.c 1600-1608).
const EV_SLOT: [usize; 6] = [0, 1, 2, 3, 5, 4];

/// What GetItemEffectType says an item is (party_menu.c 5327; include/constants/item_effects.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    XItem,
    RaiseLevel,
    HealHp,
    CurePoison,
    CureSleep,
    CureBurn,
    CureFreeze,
    CureParalysis,
    CureConfusion,
    CureInfatuation,
    SacredAsh,
    CureAllStatus,
    AtkEv,
    HpEv,
    SpAtkEv,
    SpDefEv,
    SpeedEv,
    DefEv,
    EvoStone,
    PpUp,
    PpMax,
    HealPp,
    None,
}

/// The row of FireRed's table for an item, if it has one.
pub fn row(data: &Data, item: u16) -> Option<&[u8]> {
    data.item_effects.get(&item).map(Vec::as_slice)
}

/// GetItemEffectType (party_menu.c 5327-5390), line for line.
pub fn kind(row: &[u8]) -> Kind {
    let b = |i: usize| row.get(i).copied().unwrap_or(0);
    if b(0) & (ITEM0_DIRE_HIT | ITEM0_X_ATTACK) != 0 || b(1) != 0 || b(2) != 0 || b(3) & ITEM3_GUARD_SPEC != 0 {
        return Kind::XItem;
    } else if b(0) & ITEM0_SACRED_ASH != 0 {
        return Kind::SacredAsh;
    } else if b(3) & ITEM3_LEVEL_UP != 0 {
        return Kind::RaiseLevel;
    }
    let cure = b(3) & ITEM3_STATUS_ALL;
    if cure != 0 || b(0) >> 7 != 0 {
        return match cure {
            ITEM3_SLEEP => Kind::CureSleep,
            ITEM3_POISON => Kind::CurePoison,
            ITEM3_BURN => Kind::CureBurn,
            ITEM3_FREEZE => Kind::CureFreeze,
            ITEM3_PARALYSIS => Kind::CureParalysis,
            ITEM3_CONFUSION => Kind::CureConfusion,
            0 if b(0) >> 7 != 0 => Kind::CureInfatuation,
            _ => Kind::CureAllStatus,
        };
    }
    if b(4) & (ITEM4_REVIVE | ITEM4_HEAL_HP) != 0 {
        Kind::HealHp
    } else if b(4) & ITEM4_EV_ATK != 0 {
        Kind::AtkEv
    } else if b(4) & ITEM4_EV_HP != 0 {
        Kind::HpEv
    } else if b(5) & ITEM5_EV_SPATK != 0 {
        Kind::SpAtkEv
    } else if b(5) & ITEM5_EV_SPDEF != 0 {
        Kind::SpDefEv
    } else if b(5) & ITEM5_EV_SPEED != 0 {
        Kind::SpeedEv
    } else if b(5) & ITEM5_EV_DEF != 0 {
        Kind::DefEv
    } else if b(4) & ITEM4_EVO_STONE != 0 {
        Kind::EvoStone
    } else if b(4) & ITEM4_PP_UP != 0 {
        Kind::PpUp
    } else if b(5) & ITEM5_PP_MAX != 0 {
        Kind::PpMax
    } else if b(4) & (ITEM4_HEAL_PP_ALL | ITEM4_HEAL_PP_ONE) != 0 {
        Kind::HealPp
    } else {
        Kind::None
    }
}

/// A row's item restores HP (IsHPRecoveryItem, party_menu.c 4326).
pub fn heals_hp(row: &[u8]) -> bool {
    row.get(4).is_some_and(|b| b & ITEM4_HEAL_HP != 0)
}
/// The item asks which move (ITEM4_HEAL_PP_ONE, ITEM4_PP_UP, ITEM5_PP_MAX use a move slot).
pub fn asks_move(row: &[u8]) -> bool {
    row.get(4).is_some_and(|b| b & (ITEM4_HEAL_PP_ONE | ITEM4_PP_UP) != 0) || row.get(5).is_some_and(|b| b & ITEM5_PP_MAX != 0)
}
/// A flute (IsItemFlute, party_menu.c 4412): used without being used up.
pub fn is_flute(data: &Data, item: u16) -> bool {
    ["ITEM_BLUE_FLUTE", "ITEM_RED_FLUTE", "ITEM_YELLOW_FLUTE"].iter().any(|n| data.ids.get(*n) == Some(&item))
}

/// The battle state of a Pokemon that is in battle (a gBattleMons entry and its side's MIST): a copy the caller fills
/// from the battle and writes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Battler {
    pub hp: u16,
    pub status: u32,
    pub status2: u32,
    /// Attack, Defense, Speed, Sp. Attack, Sp. Defense, Accuracy, Evasion: 6 is no change (battle::Mon::stages).
    pub stages: [u8; 7],
    pub pp: [u8; 4],
    /// MOVE_IS_PERMANENT per slot (not TRANSFORMED, not a MIMICked slot): only those slots' PP follow the party's.
    pub permanent: [bool; 4],
    /// gSideTimers[].mistTimer of the Pokemon's side.
    pub mist_turns: u8,
    /// How many stages an X item's step counts for: 1 as FireRed's table has it, 2 under MODERN BATTLES (today's games
    /// and Let's Go raise an X item's stat by two stages).
    pub stage_factor: u8,
}
impl Battler {
    /// A battler from a battle's Pokemon.
    pub fn of(mon: &crate::battle::Mon, mist_turns: u8, modern: bool) -> Self {
        let mut pp = [0u8; 4];
        let mut permanent = [false; 4];
        for i in 0..4 {
            pp[i] = mon.pp.get(i).copied().unwrap_or(0);
            permanent[i] = mon.status2 & STATUS2_TRANSFORMED == 0 && mon.mimicked & (1 << i) == 0;
        }
        let stages = mon.stages;
        Self { hp: mon.hp, status: mon.status, status2: mon.status2, stages, pp, permanent, mist_turns, stage_factor: if modern { 2 } else { 1 } }
    }
    /// Writes the changes back to the battle's Pokemon.
    pub fn write_to(&self, mon: &mut crate::battle::Mon) {
        mon.hp = self.hp;
        mon.status = self.status;
        mon.status2 = self.status2;
        mon.stages = self.stages;
        for i in 0..mon.pp.len().min(4) {
            mon.pp[i] = self.pp[i];
        }
    }
}

/// What using the item did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// The original's return value TRUE: nothing happened (the line is "It won't have any effect.").
    pub no_effect: bool,
    /// An evolution stone that makes the kind evolve: the new kind (the evolution scene follows).
    pub evolve_into: Option<u16>,
    /// HP before the item, for "HP was restored by N point(s)".
    pub hp_before: u16,
    /// The level before, for a RARE CANDY's "elevated to Lv. N".
    pub level_before: u8,
    /// The kind's own level-up HP gain (gBattleScripting.levelUpHP) when a level was raised.
    pub level_up_hp: u16,
}

/// The kind a stone changes a Pokemon into, by FireRed's table (GetEvolutionTargetSpecies, EVO_MODE_ITEM_USE): the EVERSTONE
/// does not stop it for the check but does for the evolution (pokemon.c 5044-5046).
pub fn stone_target(data: &Data, species: u16, item: u16) -> Option<u16> {
    data.species.get(&species)?.evolutions.iter().find(|(method, param, _)| method == "EVO_ITEM" && *param == item).map(|(_, _, into)| *into)
}

/// The base number a National Pokedex entry has (the stone's target kinds past the Kanto 151 wait for the National
/// Pokedex: party_menu.c MonCanEvolve, 5318).
pub const KANTO_DEX_COUNT: u16 = 151;

/// Whether an evolution into `into` waits for the National POKéDEX (party_menu.c MonCanEvolve 5318; pokemon.c 5128): a kind past the
/// first 151, until the National POKéDEX is on. The one test of every way a kind evolves into a later game's kind (a stone, a
/// LINKING CORD, a level).
pub fn evolution_gated(data: &Data, into: u16, national_pokedex: bool) -> bool {
    !national_pokedex && data.species.get(&into).map_or(0, |s| s.dex) > KANTO_DEX_COUNT
}

/// GetEvolutionTargetSpecies(mon, EVO_MODE_TRADE) (pokemon.c 5114-5139), what the LINKING CORD does where a trade did: the kind a Pokémon
/// evolves into by a trade now, and whether its held item goes with it (EVO_TRADE_ITEM: only while it holds that item, which is taken).
/// An EVERSTONE holder never evolves (pokemon.c 5044-5045). The National POKéDEX gate is `evolution_gated`, asked by the caller.
pub fn trade_evolution(data: &Data, mon: &Pokemon) -> Option<(u16, bool)> {
    let holds = |effect: &str| data.items.get(&mon.held_item).and_then(|i| i.fields.get("holdEffect")).and_then(serde_json::Value::as_str) == Some(effect);
    if holds("HOLD_EFFECT_PREVENT_EVOLVE") {
        return None;
    }
    let mut found = None;
    for (method, param, into) in &data.species.get(&mon.species)?.evolutions {
        match method.as_str() {
            "EVO_TRADE" => found = Some((*into, false)),
            "EVO_TRADE_ITEM" if mon.held_item != 0 && *param == mon.held_item => found = Some((*into, true)),
            _ => {}
        }
    }
    found
}

/// CalculatePPWithBonus (pokemon.c 3898).
pub fn pp_with_bonus(data: &Data, mon: &Pokemon, slot: usize) -> u8 {
    let base = data.moves.get(&mon.moves[slot]).map_or(0, |m| m.pp);
    let ups = (mon.pp_bonuses >> (2 * slot)) & 3;
    base.wrapping_add((u32::from(base) * 20 * u32::from(ups) / 100) as u8)
}

fn ev_total(mon: &Pokemon) -> u32 {
    mon.evs.iter().map(|&e| u32::from(e)).sum()
}

/// One EV step (ITEM4_EV_HP, EV_ATK, ITEM5_EV_DEF ... SPATK: pokemon.c 4222-4256, 4411-4443). `Err(())` is the original's
/// `return TRUE` when the Pokemon already has the most EVs there are, which ends the whole item with no effect.
fn raise_ev(mon: &mut Pokemon, slot: usize, add: u8, no_effect: &mut bool, data: &Data) -> Result<(), ()> {
    let total = ev_total(mon);
    if total >= MAX_TOTAL_EVS {
        return Err(());
    }
    let have = u32::from(mon.evs[slot]);
    // FireRed's bottles stop at 100 (the item limit); under MODERN BATTLES' numbers they go on to the limit of a stat (STATS ST-5, ST-3: 252).
    let limit = if data.modern_numbers { u32::from(crate::judge::EV_LIMIT) } else { EV_ITEM_RAISE_LIMIT };
    if have < limit {
        let add = u32::from(add);
        let mut delta = if have + add > limit { limit - have } else { add };
        if total + delta > MAX_TOTAL_EVS {
            delta = MAX_TOTAL_EVS - total;
        }
        mon.evs[slot] = (have + delta) as u8;
        let _ = mon.recalculate(data);
        *no_effect = false;
    }
    Ok(())
}

/// One stat stage raised by an X item (pokemon.c 4040-4140): up to +6, and only while it is below it.
fn stage_up(bt: &mut Battler, index: usize, add: u8, no_effect: &mut bool) {
    if bt.stages[index] < MAX_STAT_STAGE {
        bt.stages[index] = (bt.stages[index] + add * bt.stage_factor).min(MAX_STAT_STAGE);
        *no_effect = false;
    }
}

/// HealStatusConditions (pokemon.c 4604): the bits cured in the Pokemon and in its battler; whether any was.
fn heal_status(mon: &mut Pokemon, mask: u32, battler: &mut Option<&mut Battler>, no_effect: &mut bool) -> bool {
    if mon.status & mask == 0 {
        return false;
    }
    mon.status &= !mask;
    if let Some(bt) = battler.as_deref_mut() {
        bt.status &= !mask;
    }
    *no_effect = false;
    true
}

/// PokemonUseItemEffects (pokemon.c 4001): the item's row applied to the Pokemon in `mon` (and to its battle state in
/// `battler`, when it is in battle). `slot` is the move chosen for a PP item. `side_of_battler` is whether the Pokemon is
/// the one battling (an X item or GUARD SPEC acts on the battler only). An item with no row does nothing (returns no
/// effect, the first test of the original).
pub fn apply(data: &Data, item: u16, mon: &mut Pokemon, slot: usize, mut battler: Option<&mut Battler>) -> Applied {
    let mut out = Applied { no_effect: true, hp_before: mon.hp, level_before: mon.level, ..Default::default() };
    // BR-9: an egg takes no item's effect (party_menu.c: GetMonData of an egg's species is SPECIES_EGG, "It won't have any effect.").
    if mon.is_egg {
        return out;
    }
    let Some(row) = row(data, item) else { return out };
    let b = |i: usize| row.get(i).copied().unwrap_or(0);
    let mut idx = ARG_START;
    let mut no_effect = true;
    // Field 0: infatuation, Dire Hit, X Attack. These read the battler of the menu (gBattleMons[gActiveBattler]):
    // outside a battle there is none and they do nothing.
    if b(0) & ITEM0_INFATUATION != 0 {
        if let Some(bt) = battler.as_deref_mut() {
            if bt.status2 & STATUS2_INFATUATION != 0 {
                bt.status2 &= !STATUS2_INFATUATION;
                no_effect = false;
            }
        }
    }
    if b(0) & ITEM0_DIRE_HIT != 0 {
        if let Some(bt) = battler.as_deref_mut() {
            if bt.status2 & STATUS2_FOCUS_ENERGY == 0 {
                bt.status2 |= STATUS2_FOCUS_ENERGY;
                no_effect = false;
            }
        }
    }
    if b(0) & ITEM0_X_ATTACK != 0 {
        if let Some(bt) = battler.as_deref_mut() {
            stage_up(bt, 0, b(0) & ITEM0_X_ATTACK, &mut no_effect);
        }
    }
    // Field 1: X Defend, X Speed. Field 2: X Accuracy, X Special.
    if b(1) & ITEM1_X_DEFEND != 0 {
        if let Some(bt) = battler.as_deref_mut() {
            stage_up(bt, 1, (b(1) & ITEM1_X_DEFEND) >> 4, &mut no_effect);
        }
    }
    if b(1) & ITEM1_X_SPEED != 0 {
        if let Some(bt) = battler.as_deref_mut() {
            stage_up(bt, 2, b(1) & ITEM1_X_SPEED, &mut no_effect);
        }
    }
    if b(2) & ITEM2_X_ACCURACY != 0 {
        if let Some(bt) = battler.as_deref_mut() {
            stage_up(bt, 5, (b(2) & ITEM2_X_ACCURACY) >> 4, &mut no_effect);
        }
    }
    if b(2) & ITEM2_X_SPATK != 0 {
        if let Some(bt) = battler.as_deref_mut() {
            stage_up(bt, 3, b(2) & ITEM2_X_SPATK, &mut no_effect);
        }
    }
    // Field 3: Guard Spec, Rare Candy, the cures.
    if b(3) & ITEM3_GUARD_SPEC != 0 {
        if let Some(bt) = battler.as_deref_mut() {
            if bt.mist_turns == 0 {
                bt.mist_turns = 5;
                no_effect = false;
            }
        }
    }
    if b(3) & ITEM3_LEVEL_UP != 0 && mon.level != MAX_LEVEL {
        if let Some(info) = data.species.get(&mon.species) {
            let old_max = mon.stats[0];
            mon.experience = data.experience[info.growth][usize::from(mon.level) + 1];
            let _ = mon.recalculate(data);
            out.level_up_hp = mon.stats[0].saturating_sub(old_max).max(1);
            no_effect = false;
        }
    }
    if b(3) & ITEM3_SLEEP != 0 && heal_status(mon, STATUS1_SLEEP, &mut battler, &mut no_effect) {
        if let Some(bt) = battler.as_deref_mut() {
            bt.status2 &= !STATUS2_NIGHTMARE;
        }
    }
    if b(3) & ITEM3_POISON != 0 {
        heal_status(mon, STATUS1_PSN_ANY | STATUS1_TOXIC_COUNTER, &mut battler, &mut no_effect);
    }
    if b(3) & ITEM3_BURN != 0 {
        heal_status(mon, STATUS1_BURN, &mut battler, &mut no_effect);
    }
    if b(3) & ITEM3_FREEZE != 0 {
        heal_status(mon, STATUS1_FREEZE, &mut battler, &mut no_effect);
    }
    if b(3) & ITEM3_PARALYSIS != 0 {
        heal_status(mon, STATUS1_PARALYSIS, &mut battler, &mut no_effect);
    }
    if b(3) & ITEM3_CONFUSION != 0 {
        if let Some(bt) = battler.as_deref_mut() {
            if bt.status2 & STATUS2_CONFUSION != 0 {
                bt.status2 &= !STATUS2_CONFUSION;
                no_effect = false;
            }
        }
    }
    // Field 4: PP Up first, then each bit in order (pokemon.c 4200-4380).
    let mut val = b(4);
    if val & ITEM4_PP_UP != 0 {
        val &= !ITEM4_PP_UP;
        let ups = (mon.pp_bonuses >> (2 * slot)) & 3;
        let before = pp_with_bonus(data, mon, slot);
        if ups < 3 && before > 4 {
            mon.pp_bonuses = mon.pp_bonuses.wrapping_add(1 << (2 * slot));
            let after = pp_with_bonus(data, mon, slot);
            mon.pp[slot] = mon.pp[slot].wrapping_add(after.wrapping_sub(before));
            no_effect = false;
        }
    }
    let mut i = 0;
    while val != 0 {
        if val & 1 != 0 {
            match i {
                0 | 1 => {
                    if raise_ev(mon, EV_SLOT[i], b(idx), &mut no_effect, data).is_err() {
                        return Applied { no_effect: true, ..out };
                    }
                    idx += 1;
                }
                2 => {
                    // ITEM4_HEAL_HP; the REVIVE bit (0x40) is bit 6, seen here as bit 2 of the shifted value.
                    let revive = val & (ITEM4_REVIVE >> 2) != 0;
                    if revive != (mon.hp == 0) {
                        // A revive on a Pokemon that is up, or a heal on one that fainted: this effect is skipped.
                        idx += 1;
                    } else {
                        let amount = b(idx);
                        idx += 1;
                        let max = mon.stats[0];
                        let mut hp = match amount {
                            ITEM6_HEAL_HP_FULL => max - mon.hp,
                            ITEM6_HEAL_HP_HALF => (max / 2).max(1),
                            ITEM6_HEAL_HP_LVL_UP => out.level_up_hp.max(1),
                            n => u16::from(n),
                        };
                        if max != mon.hp {
                            hp = (mon.hp + hp).min(max);
                            mon.hp = hp;
                            if let Some(bt) = battler.as_deref_mut() {
                                bt.hp = hp;
                            }
                            no_effect = false;
                        }
                        val &= !(ITEM4_REVIVE >> 2);
                    }
                }
                3 => {
                    // ITEM4_HEAL_PP: every move, or the one chosen when the ONE bit (0x10, bit 1 of the shifted value) is set.
                    let amount = u16::from(b(idx));
                    if val & (ITEM4_HEAL_PP_ONE >> 3) == 0 {
                        for s in 0..4 {
                            let full = pp_with_bonus(data, mon, s);
                            if mon.pp[s] != full {
                                let pp = (u16::from(mon.pp[s]) + amount).min(u16::from(full)) as u8;
                                mon.pp[s] = pp;
                                if let Some(bt) = battler.as_deref_mut() {
                                    if bt.permanent[s] {
                                        bt.pp[s] = pp;
                                    }
                                }
                                no_effect = false;
                            }
                        }
                        idx += 1;
                    } else {
                        let full = pp_with_bonus(data, mon, slot);
                        if mon.pp[slot] != full {
                            let pp = (u16::from(mon.pp[slot]) + amount).min(u16::from(full)) as u8;
                            idx += 1;
                            mon.pp[slot] = pp;
                            if let Some(bt) = battler.as_deref_mut() {
                                if bt.permanent[slot] {
                                    bt.pp[slot] = pp;
                                }
                            }
                            no_effect = false;
                        }
                    }
                }
                7 => {
                    if let Some(target) = stone_target(data, mon.species, item) {
                        out.evolve_into = Some(target);
                        out.no_effect = false;
                        return out;
                    }
                }
                _ => {}
            }
        }
        i += 1;
        val >>= 1;
    }
    // Field 5: Defense, Speed, Sp. Def, Sp. Atk EVs, PP Max, the friendship rows (pokemon.c 4400-4520).
    let mut val = b(5);
    let mut i = 0;
    let mut change = 0i8;
    while val != 0 {
        if val & 1 != 0 {
            match i {
                0..=3 => {
                    if raise_ev(mon, EV_SLOT[i + 2], b(idx), &mut no_effect, data).is_err() {
                        return Applied { no_effect: true, ..out };
                    }
                    idx += 1;
                }
                4 => {
                    let ups = (mon.pp_bonuses >> (2 * slot)) & 3;
                    if ups < 3 {
                        let before = pp_with_bonus(data, mon, slot);
                        mon.pp_bonuses = (mon.pp_bonuses & !(3 << (2 * slot))) + (3 << (2 * slot));
                        let after = pp_with_bonus(data, mon, slot);
                        mon.pp[slot] = mon.pp[slot].wrapping_add(after.wrapping_sub(before));
                        no_effect = false;
                    }
                }
                5..=7 => {
                    let friendship = mon.friendship;
                    let in_band = match i {
                        5 => friendship < 100,
                        6 => (100..200).contains(&friendship),
                        _ => friendship >= 200,
                    };
                    // UPDATE_FRIENDSHIP_FROM_ITEM: only once the item has done something (retVal is FALSE) and no
                    // friendship change has been made yet.
                    if in_band && !no_effect && change == 0 {
                        change = b(idx) as i8;
                        mon.add_friendship(data, i16::from(change));
                    }
                    idx += 1;
                }
                _ => {}
            }
        }
        i += 1;
        val >>= 1;
    }
    out.no_effect = no_effect;
    out
}

/// PokemonItemUseNoEffect: whether the item would do nothing, without doing it.
pub fn would_do_nothing(data: &Data, item: u16, mon: &Pokemon, slot: usize, battler: Option<&Battler>) -> bool {
    let mut copy = mon.clone();
    let mut bt = battler.cloned();
    apply(data, item, &mut copy, slot, bt.as_mut()).no_effect
}

/// FireRed's FLAG_SYS_WHITE_FLUTE_ACTIVE and FLAG_SYS_BLACK_FLUTE_ACTIVE (flags.h, SYS_FLAGS 0x800 + 3 and + 4): ClearTempFieldEventData
/// clears them at every map load, and the encounter rate reads them (encounter.rs RateModifiers).
pub const FLAG_SYS_WHITE_FLUTE_ACTIVE: u16 = 0x803;
pub const FLAG_SYS_BLACK_FLUTE_ACTIVE: u16 = 0x804;

/// The field uses FireRed's item_use.c gives to the items that need no screen of their own, each said in the BAG which stays open:
/// the BLACK FLUTE and the WHITE FLUTE (FieldUseFunc_BlackWhiteFlute, 582-603: one flag set and the other cleared, "{PLAYER} used the
/// {STR_VAR_2}. Wild POKeMON will be lured/repelled." and never used up), the POWDER JAR (FieldUseFunc_PowderJar, 348: "POWDER QTY: n"),
/// the ENIGMA BERRY (ItemUseOutOfBattle_EnigmaBerry, 833: without the e-Reader its effect type is none, so OakStopsYou's refusal).
/// None for any other item, the TEACHY TV among them: it opens its lessons (bag_screen.rs from the BAG, ride_field.rs from SELECT). `flute` is true when a flute's flag was set (the BAG plays the glass flute then).
pub fn use_rest(data: &Data, state: &mut crate::core::State, item: u16) -> Option<(String, bool)> {
    let player = state.player_name().to_string();
    let name = data.items.get(&item).and_then(|i| i.fields.get("english")).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let func = data.items.get(&item).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()).unwrap_or("NULL");
    let said = |key: &str| expand(word(data, key), "", &name).replace("{PLAYER}", &player);
    match func {
        "FieldUseFunc_BlackWhiteFlute" => {
            let white = data.ids.get("ITEM_WHITE_FLUTE") == Some(&item);
            let (set, clear, line) = if white {
                (FLAG_SYS_WHITE_FLUTE_ACTIVE, FLAG_SYS_BLACK_FLUTE_ACTIVE, "gText_UsedVar2WildLured")
            } else {
                (FLAG_SYS_BLACK_FLUTE_ACTIVE, FLAG_SYS_WHITE_FLUTE_ACTIVE, "gText_UsedVar2WildRepelled")
            };
            state.events.flag_set(set);
            state.events.flag_clear(clear);
            Some((said(line), true))
        }
        "FieldUseFunc_PowderJar" => Some((expand(word(data, "gText_PowderQty"), &state.berry_powder.to_string(), ""), false)),
        "ItemUseOutOfBattle_EnigmaBerry" => Some((format!("OAK: {player}! This isn't the time to use that!"), false)),
        _ => None,
    }
}

/// The POKe FLUTE itself (ITEM_POKE_FLUTE: fieldUseFunc FieldUseFunc_PokeFlute, battleUseFunc BattleUseFunc_PokeFlute).
pub fn is_poke_flute(data: &Data, item: u16) -> bool {
    data.ids.get("ITEM_POKE_FLUTE") == Some(&item)
}

/// FieldUseFunc_PokeFlute (item_use.c 359-385): every Pokemon of the team gets ITEM_AWAKENING's effect (a table-based item use, the
/// same one an AWAKENING makes), and the answer is whether any of them was woken (`wokeSomeoneUp`): "Played the POKe FLUTE.", the
/// fanfare and "The POKe FLUTE awakened sleeping POKeMON." when one was, else "Played the POKe FLUTE. Now, that's a catchy tune!".
/// The flute is a key item: it is never used up.
pub fn use_poke_flute(data: &Data, party: &mut [Pokemon]) -> bool {
    let Some(&awakening) = data.ids.get("ITEM_AWAKENING") else { return false };
    let mut woke = false;
    for (slot, mon) in party.iter_mut().enumerate() {
        if !apply(data, awakening, mon, slot, None).no_effect {
            woke = true;
        }
    }
    woke
}

/// The words of the table, raw (`Text::item_words`).
pub fn word<'a>(data: &'a Data, name: &str) -> &'a str {
    data.text.item_words.get(name).map_or("", String::as_str)
}

/// FireRed's string with its names put in: {STR_VAR_1}, {STR_VAR_2}; the line breaks become spaces and the wait for a
/// press is dropped (the screens wait for A themselves).
pub fn expand(text: &str, var1: &str, var2: &str) -> String {
    pages(text, var1, var2).join(" ")
}

/// The same, one string a page (FireRed's \p), each page's line breaks as spaces: the lines a message says one by one.
/// The pauses and the sound in the text are dropped; the ellipsis is the three dots the game's other lines use.
pub fn pages(text: &str, var1: &str, var2: &str) -> Vec<String> {
    let mut text = text.replace("{STR_VAR_1}", var1).replace("{STR_VAR_2}", var2).replace("{PAUSE_UNTIL_PRESS}", "").replace('\u{2025}', "...");
    // {PAUSE 0x0F}, {PLAY_SE SE_BALL_BOUNCE_1}: codes that only pace or sound the text.
    while let Some(start) = text.find("{PAUSE ").or_else(|| text.find("{PLAY_SE ")) {
        let Some(end) = text[start..].find('}') else { break };
        text.replace_range(start..start + end + 1, "");
    }
    text.split("\\p").map(|page| page.replace("\\n", " ").replace("\\l", " ").split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect()
}

/// What the screen says when the item was used and it was not an HP item (GetMedicineItemEffectMessage, party_menu.c 4339).
/// `name` is the Pokemon's name, `second` the move's name for a PP item.
pub fn medicine_line(data: &Data, kind: Kind, name: &str) -> String {
    let say = |w: &str| expand(word(data, w), name, "");
    let ev = |w: &str| expand(word(data, "gText_PkmnBaseVar2StatIncreased"), name, word(data, w));
    match kind {
        Kind::CurePoison => say("gText_PkmnCuredOfPoison"),
        Kind::CureSleep => say("gText_PkmnWokeUp2"),
        Kind::CureBurn => say("gText_PkmnBurnHealed"),
        Kind::CureFreeze => say("gText_PkmnThawedOut"),
        Kind::CureParalysis => say("gText_PkmnCuredOfParalysis"),
        Kind::CureConfusion => say("gText_PkmnSnappedOutOfConfusion"),
        Kind::CureInfatuation => say("gText_PkmnGotOverInfatuation"),
        Kind::CureAllStatus => say("gText_PkmnBecameHealthy"),
        Kind::HpEv => ev("gText_ItemEffect_HP"),
        Kind::AtkEv => ev("gText_ItemEffect_Attack"),
        Kind::DefEv => ev("gText_ItemEffect_Defense"),
        Kind::SpeedEv => ev("gText_ItemEffect_Speed"),
        Kind::SpAtkEv => ev("gText_ItemEffect_SpAtk"),
        Kind::SpDefEv => ev("gText_ItemEffect_SpDef"),
        Kind::PpUp | Kind::PpMax => say("gText_MovesPPIncreased"),
        Kind::HealPp => say("gText_PPWasRestored"),
        _ => expand(word(data, "gText_WontHaveEffect"), name, ""),
    }
}

/// "{name}'s HP was restored by N point(s)." (gText_PkmnHPRestoredByVar2).
pub fn hp_line(data: &Data, name: &str, points: u16) -> String {
    expand(word(data, "gText_PkmnHPRestoredByVar2"), name, &points.to_string())
}
/// "{name} was elevated to Lv. N." (gText_PkmnElevatedToLvVar2): FireRed's own line for a RARE CANDY.
pub fn level_line(data: &Data, name: &str, level: u8) -> String {
    expand(word(data, "gText_PkmnElevatedToLvVar2"), name, &level.to_string())
}
/// "It won't have any effect."
pub fn wont_have_effect(data: &Data) -> String {
    expand(word(data, "gText_WontHaveEffect"), "", "")
}

/// Battle_PrintStatBoosterEffectMessage (pokemon.c 4965-4997): the lines of an X item, DIRE HIT or GUARD SPEC. `stages` is how
/// many stages the stat rose (1, or 2 under MODERN BATTLES): the words follow it, "rose!" or "sharply rose!", from the engine.
pub fn stat_booster_lines(data: &Data, item: u16, name: &str, stages: i32) -> Vec<String> {
    let Some(row) = row(data, item) else { return Vec::new() };
    let stats = ["sText_Attack2", "sText_Attack2", "sText_Speed", "sText_Defense2", "sText_SpAtk2", "sText_Accuracy"];
    let rose = |n: usize| {
        let stat = word(data, stats[n]);
        let text = word(data, "gText_DefendersStatRose").replace("{B_DEF_NAME_WITH_PREFIX}", name).replace("{B_BUFF1}", stat).replace("{B_BUFF2}", &crate::engine::rose_words(stages));
        text.replace("\\n", "\n")
    };
    let mut lines = Vec::new();
    for field in 0..3 {
        let b = row.get(field).copied().unwrap_or(0);
        let (low, high) = match field {
            0 => (ITEM0_X_ATTACK, ITEM0_DIRE_HIT),
            1 => (ITEM1_X_SPEED, ITEM1_X_DEFEND),
            _ => (ITEM2_X_SPATK, ITEM2_X_ACCURACY),
        };
        if b & low != 0 {
            lines.push(rose(field * 2));
        }
        if b & high != 0 {
            if field != 0 {
                lines.push(rose(field * 2 + 1));
            } else {
                lines.push(word(data, "gBattleText_GetPumped").replace("{B_ATK_NAME_WITH_PREFIX}", name).replace("\\n", "\n"));
            }
        }
    }
    if row.get(3).is_some_and(|b| b & ITEM3_GUARD_SPEC != 0) {
        lines.push(word(data, "gBattleText_MistShroud").replace("{B_ATK_PREFIX2}", name).replace("\\n", "\n"));
    }
    lines
}

/// Whether an item can be used from the BAG on a Pokemon now (the fieldUseFunc of party items).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldUse {
    /// FieldUseFunc_Medicine, _Ether, _PpUp, _RareCandy, _EvoItem, _SacredAsh: the chooser, then the effect.
    Party,
    /// The TM CASE or the BERRY POUCH (a key item): its own list, the BAG's pocket 3 or 4.
    Pouch(usize),
    /// Not this family.
    Other,
}

/// What the BAG's USE does with an item out of battle, from the item's own fieldUseFunc.
pub fn field_use(data: &Data, item: u16) -> FieldUse {
    match data.items.get(&item).and_then(|i| i.fields.get("fieldUseFunc")).and_then(|v| v.as_str()) {
        Some("FieldUseFunc_Medicine" | "FieldUseFunc_Ether" | "FieldUseFunc_PpUp" | "FieldUseFunc_RareCandy" | "FieldUseFunc_EvoItem" | "FieldUseFunc_SacredAsh") => FieldUse::Party,
        Some("FieldUseFunc_TmCase") => FieldUse::Pouch(3),
        Some("FieldUseFunc_BerryPouch") => FieldUse::Pouch(4),
        // A TM or HM (the TM CASE's pocket) is taught to a Pokemon (ItemUseCB_TMHM).
        _ if data.tm_hm_move(item).is_some() => FieldUse::Party,
        // 0.25.0 (D-540): the METAL COAT is USED on MELTAN as a stone is.
        _ if used_for_evolution(data, item) => FieldUse::Party,
        _ => FieldUse::Other,
    }
}

/// 0.25.0 (D-540): an item FireRed only has a Pokemon hold, which a kind of this game evolves by when it is USED, as a stone is: the METAL COAT,
/// MELTAN's; and (PX-3) the PRISM SCALE, FEEBAS's (MILOTIC) (`stone_target` names the kind; any other kind is told it would have no effect).
pub fn used_for_evolution(data: &Data, item: u16) -> bool {
    data.ids.get("ITEM_METAL_COAT") == Some(&item) || data.ids.get(crate::added_items::PRISM_SCALE) == Some(&item)
}

/// The item's battleUseFunc, as imported.
pub fn battle_use(data: &Data, item: u16) -> &str {
    data.items.get(&item).and_then(|i| i.fields.get("battleUseFunc")).and_then(|v| v.as_str()).unwrap_or("NULL")
}

/// What the BAG does with an item in a battle (item_menu.c OpenContextMenu 1344-1365, Task_ItemMenuAction_BattleUse),
/// read from the item's own `battleUsage` and `battleUseFunc`, never from its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleBag {
    /// BattleUseFunc_Medicine, _Ether: the team chooser, then the effect (berries too).
    ToPokemon,
    /// BattleUseFunc_StatBooster: it acts on the Pokemon in battle at once.
    StatBooster,
    /// BattleUseFunc_PokeBallEtc: the throw.
    Ball,
    /// BattleUseFunc_BerryPouch ("Open"): the BERRY POUCH's list, the BAG's pocket 4.
    Pouch(usize),
    /// BattleUseFunc_PokeFlute (item_use.c 749-753): the BAG closes and the use is the turn (HandleAction_UseItem,
    /// battle_main.c 4165-4168: BattleScript_UsePokeFlute); it is a key item and is never used up.
    Flute,
    /// BattleUseFunc_PokeDoll (item_use.c 821-831): the POKe DOLL and the FLUFFY TAIL. In a wild battle the item is used up and the use
    /// is the turn: BattleScript_UseFluffyTail (battle_scripts_2.s 187-190, HandleAction_UseItem, battle_main.c 4161-4164) plays the
    /// flee sound and the battle ends as B_OUTCOME_RAN, with no abilities, speed or tries asked. In a trainer's battle it is
    /// "not the time" and nothing is used.
    Doll,
    /// A battle use FireRed has that the engine does not carry out yet (the ENIGMA BERRY): the BAG
    /// answers with FireRed's "not the time to use that" line, nothing is used.
    NotBuilt,
    /// No battle use (battleUsage 0: the TM CASE, a TM, a key item, a held item, most berries): FireRed's menu offers
    /// CANCEL only, after "{item} is selected."
    NoUse,
}

/// The one rule of the battle BAG: what choosing `item` does (see `BattleBag`).
pub fn battle_bag(data: &Data, item: u16) -> BattleBag {
    let usage = data.items.get(&item).and_then(|i| i.fields.get("battleUsage")).and_then(|v| v.as_u64()).unwrap_or(0);
    if usage == 0 {
        return BattleBag::NoUse;
    }
    match battle_use(data, item) {
        "BattleUseFunc_Medicine" | "BattleUseFunc_Ether" => BattleBag::ToPokemon,
        "BattleUseFunc_StatBooster" => BattleBag::StatBooster,
        "BattleUseFunc_PokeBallEtc" => BattleBag::Ball,
        "BattleUseFunc_BerryPouch" => BattleBag::Pouch(4),
        "BattleUseFunc_PokeFlute" => BattleBag::Flute,
        "BattleUseFunc_PokeDoll" => BattleBag::Doll,
        _ => BattleBag::NotBuilt,
    }
}

/// VAR_REPEL_STEP_COUNT (include/constants/vars.h): the steps a REPEL still works for. The field's step counts it down
/// (`Events::update_repel_counter`) and the encounter roll reads it (field_screen.rs).
pub const VAR_REPEL_STEP_COUNT: u16 = 0x4020;

/// What FieldUseFunc_Repel (item_use.c 550-571) did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepelUse {
    /// An earlier REPEL is still working: nothing is used up (gText_RepelEffectsLingered).
    Lingered,
    /// The item is used up and the count is its steps (the item's hold-effect parameter: 100, 200, 250).
    Used { steps: u16 },
}

/// FieldUseFunc_Repel / Task_UseRepel: with no REPEL working, the count is set to the item's steps and one of the item is used
/// up; with one working, nothing happens. None for an item that is not a REPEL (its fieldUseFunc says), or one the bag lacks.
pub fn use_repel(data: &Data, state: &mut crate::core::State, item: u16) -> Option<RepelUse> {
    let fields = &data.items.get(&item)?.fields;
    if fields.get("fieldUseFunc").and_then(|v| v.as_str()) != Some("FieldUseFunc_Repel") {
        return None;
    }
    if state.events.var_get(VAR_REPEL_STEP_COUNT).ok()? != 0 {
        return Some(RepelUse::Lingered);
    }
    let steps = u16::try_from(fields.get("holdEffectParam").and_then(|v| v.as_u64())?).ok()?;
    if !state.bag.remove(data, item, 1) {
        return None;
    }
    state.events.var_set(VAR_REPEL_STEP_COUNT, steps).ok()?;
    state.last_repel = item;
    Some(RepelUse::Used { steps })
}

/// REPEL AGAIN (the Modern rows): the own script that asks "use another?" when a REPEL wears off, for the kind used last, when the
/// rule is on and the bag holds one more of it. None: FireRed's script (it only says the effect wore off).
pub fn repel_again_script(data: &Data, state: &crate::core::State) -> Option<&'static str> {
    if !state.rules().repel_again() || state.last_repel == 0 || !state.bag.has(data, state.last_repel, 1) {
        return None;
    }
    [("ITEM_REPEL", "OwnScene_RepelAgain_Repel"), ("ITEM_SUPER_REPEL", "OwnScene_RepelAgain_Super"), ("ITEM_MAX_REPEL", "OwnScene_RepelAgain_Max")]
        .into_iter()
        .find(|(name, _)| data.ids.get(*name) == Some(&state.last_repel))
        .map(|(_, label)| label)
}

/// A count of what the table holds, by what each row does (for the tests): item id -> kind.
pub fn kinds(data: &Data) -> HashMap<u16, Kind> {
    data.item_effects.iter().map(|(item, row)| (*item, kind(row))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No item changes an egg, its cycles (its friendship) included: the vitamins, the berries and the rest all find "no effect" (party_menu.c, an egg's species).
    #[test]
    fn no_item_changes_an_eggs_cycles() {
        let d = Data::source();
        let mut rng = crate::core::Rng { state: 9, calls: 0 };
        let items: Vec<u16> = d.ids.iter().filter(|(k, _)| k.starts_with("ITEM_")).map(|(_, v)| *v).collect();
        assert!(items.len() > 300);
        for item in items {
            let mut egg = Pokemon::create(&d, &mut rng, d.ids["SPECIES_PIDGEY"], 5, 15, Some(0x2222), crate::core::OtId::Player, 1).unwrap();
            egg.is_egg = true;
            egg.set_friendship(7);
            let out = apply(&d, item, &mut egg, 0, None);
            assert!(out.no_effect && egg.friendship == 7, "item {item}");
        }
    }

    /// G-5: every stone and every kind FireRed's table lets it evolve (src/data/pokemon/evolution.h, its 21 EVO_ITEM
    /// rows over all 386 kinds), and no other: stone_target gives each, and nothing else gives a stone's evolution.
    #[test]
    fn every_stone_evolves_the_kinds_firered_s_table_names() {
        let d = Data::source();
        const TABLE: [(&str, &str, &str); 21] = [
            ("FIRE_STONE", "VULPIX", "NINETALES"),
            ("FIRE_STONE", "GROWLITHE", "ARCANINE"),
            ("FIRE_STONE", "EEVEE", "FLAREON"),
            ("WATER_STONE", "POLIWHIRL", "POLIWRATH"),
            ("WATER_STONE", "SHELLDER", "CLOYSTER"),
            ("WATER_STONE", "STARYU", "STARMIE"),
            ("WATER_STONE", "EEVEE", "VAPOREON"),
            ("WATER_STONE", "LOMBRE", "LUDICOLO"),
            ("THUNDER_STONE", "PIKACHU", "RAICHU"),
            ("THUNDER_STONE", "EEVEE", "JOLTEON"),
            ("LEAF_STONE", "GLOOM", "VILEPLUME"),
            ("LEAF_STONE", "WEEPINBELL", "VICTREEBEL"),
            ("LEAF_STONE", "EXEGGCUTE", "EXEGGUTOR"),
            ("LEAF_STONE", "NUZLEAF", "SHIFTRY"),
            ("MOON_STONE", "NIDORINA", "NIDOQUEEN"),
            ("MOON_STONE", "NIDORINO", "NIDOKING"),
            ("MOON_STONE", "CLEFAIRY", "CLEFABLE"),
            ("MOON_STONE", "JIGGLYPUFF", "WIGGLYTUFF"),
            ("MOON_STONE", "SKITTY", "DELCATTY"),
            ("SUN_STONE", "GLOOM", "BELLOSSOM"),
            ("SUN_STONE", "SUNKERN", "SUNFLORA"),
        ];
        let id = |name: String| d.ids[&name];
        for (stone, from, into) in TABLE {
            let got = stone_target(&d, id(format!("SPECIES_{from}")), id(format!("ITEM_{stone}")));
            assert_eq!(got, Some(id(format!("SPECIES_{into}"))), "{stone} on {from}");
        }
        // And no other: every kind with every stone gives an evolution only where the table names one.
        let stones = ["FIRE_STONE", "WATER_STONE", "THUNDER_STONE", "LEAF_STONE", "MOON_STONE", "SUN_STONE"];
        let mut found = 0;
        for &species in d.species.keys() {
            for stone in stones {
                if stone_target(&d, species, id(format!("ITEM_{stone}"))).is_some() {
                    found += 1;
                }
            }
        }
        assert_eq!(found, TABLE.len(), "only the table's 21");
    }

    fn mon(data: &Data, name: &str, level: u8) -> Pokemon {
        let mut rng = crate::core::Rng { state: 7, calls: 0 };
        let species = data.ids[name];
        Pokemon::create(data, &mut rng, species, level, 15, Some(0x1234_5678), crate::core::OtId::Player, 1).unwrap()
    }
    fn id(data: &Data, name: &str) -> u16 {
        data.ids[name]
    }

    /// FieldUseFunc_BlackWhiteFlute (item_use.c 582-603): the WHITE FLUTE sets its flag and clears the black one, the BLACK FLUTE the
    /// reverse, each with FireRed's line; the encounter rate follows the flag (more with white, less with black) and the flute is never
    /// used up. The POWDER JAR says the powder held; the ENIGMA BERRY gets OakStopsYou's refusal; TEACHY TV the one honest line.
    #[test]
    fn the_flutes_the_powder_jar_the_enigma_berry_and_teachy_tv_say_what_firered_says() {
        let data = Data::source();
        let mut state = crate::core::State::new(&data, 1, 2);
        let (white, black) = (id(&data, "ITEM_WHITE_FLUTE"), id(&data, "ITEM_BLACK_FLUTE"));
        let name = state.player_name().to_string();
        let rate = |s: &crate::core::State| crate::encounter::RateModifiers::from_party(&data, s).threshold(20, false);
        let plain = rate(&state);
        let (line, flute) = use_rest(&data, &mut state, white).unwrap();
        assert!(flute);
        assert_eq!(line, format!("{name} used the WHITE FLUTE. Wild POK\u{e9}MON will be lured."));
        assert!(state.events.flag_get(FLAG_SYS_WHITE_FLUTE_ACTIVE) && !state.events.flag_get(FLAG_SYS_BLACK_FLUTE_ACTIVE));
        assert_eq!(rate(&state), plain + plain / 2, "the white flute lures: a half more");
        let (line, _) = use_rest(&data, &mut state, black).unwrap();
        assert_eq!(line, format!("{name} used the BLACK FLUTE. Wild POK\u{e9}MON will be repelled."));
        assert!(state.events.flag_get(FLAG_SYS_BLACK_FLUTE_ACTIVE) && !state.events.flag_get(FLAG_SYS_WHITE_FLUTE_ACTIVE));
        assert_eq!(rate(&state), plain / 2, "the black flute repels: half");
        // The map load clears the effect (ClearTempFieldEventData).
        state.events.clear_temp();
        assert_eq!(rate(&state), plain);
        state.berry_powder = 1234;
        assert_eq!(use_rest(&data, &mut state, id(&data, "ITEM_POWDER_JAR")).unwrap().0, "POWDER QTY: 1234");
        assert_eq!(use_rest(&data, &mut state, id(&data, "ITEM_ENIGMA_BERRY")).unwrap().0, format!("OAK: {name}! This isn't the time to use that!"));
        assert!(use_rest(&data, &mut state, id(&data, "ITEM_TEACHY_TV")).is_none(), "the TEACHY TV says no line: the BAG and SELECT open its lessons");
        assert!(use_rest(&data, &mut state, id(&data, "ITEM_POTION")).is_none());
    }

    /// Every row of FireRed's table is read: the importer found 63 (item_effects.h lists 63 rows and the last, the
    /// ENIGMA BERRY's index, is NULL), each is an item, and each one's effect is one of those `apply` carries out. The
    /// count is checked against the header's own text, so an item the importer left out fails here.
    #[test]
    fn every_item_with_an_effect_in_the_table_is_handled() {
        let data = Data::source();
        let text = std::fs::read_to_string("reference/pokefirered/src/data/pokemon/item_effects.h");
        // The reference is read when it is there (the developer's PC); CI has the imported table only.
        if let Ok(text) = text {
            let rows = text.lines().filter(|l| l.contains("- ITEM_POTION]") && !l.contains("LAST_BERRY_INDEX")).count();
            assert_eq!(rows, data.item_effects.len());
        }
        assert_eq!(data.item_effects.len(), 63);
        let mut by_kind: HashMap<String, usize> = HashMap::new();
        for (item, row) in &data.item_effects {
            assert!(data.items.contains_key(item), "item {item} is not an item");
            let k = kind(row);
            // Each row either has a kind the screens say something for, or a field the effect code carries out (the
            // friendship rows and the X items are in the table too): nothing is a row without an effect.
            let acts = row[..ARG_START.min(row.len())].iter().any(|b| *b != 0);
            assert!(acts, "item {item}: a row with no effect bits");
            *by_kind.entry(format!("{k:?}")).or_default() += 1;
        }
        // POTION is the first row and the table runs to SITRUS BERRY.
        assert_eq!(kind(row(&data, id(&data, "ITEM_POTION")).unwrap()), Kind::HealHp);
        assert!(row(&data, id(&data, "ITEM_SITRUS_BERRY")).is_some());
        assert!(row(&data, id(&data, "ITEM_POKE_BALL")).is_none());
        // 63 rows: nothing in a kind that `kind` cannot name (None would be a row the messages do not know).
        assert_eq!(by_kind.get("None"), None, "{by_kind:?}");
    }

    /// Each row, used on a Pokemon it can help, does something; used on one it cannot, "no effect". Every one of the
    /// 63 is tried both ways, so no row is left out of `apply`.
    #[test]
    fn each_row_changes_what_it_should_and_nothing_else() {
        let data = Data::source();
        let mut tried = 0;
        for (&item, row) in &data.item_effects {
            let k = kind(row);
            let mut m = mon(&data, "SPECIES_CHARMELEON", 36);
            m.moves = [id(&data, "MOVE_EMBER"), id(&data, "MOVE_SCRATCH"), 0, 0];
            m.pp = [3, 2, 0, 0];
            m.hp = 5;
            m.status = STATUS1_SLEEP & 3 | STATUS1_POISON | STATUS1_BURN | STATUS1_FREEZE | STATUS1_PARALYSIS;
            let mut bt = Battler { hp: m.hp, status: m.status, status2: STATUS2_CONFUSION & 1 | STATUS2_INFATUATION, stages: [6; 7], pp: m.pp, permanent: [true; 4], mist_turns: 0, stage_factor: 1 };
            let before = m.clone();
            let out = apply(&data, item, &mut m, 0, Some(&mut bt));
            let changed = m.hp != before.hp || m.status != before.status || m.pp != before.pp || m.evs != before.evs || m.level != before.level
                || m.friendship != before.friendship || m.pp_bonuses != before.pp_bonuses || bt.stages != [6; 7] || bt.status2 != (STATUS2_CONFUSION & 1 | STATUS2_INFATUATION) || bt.mist_turns != 0;
            let evolves = out.evolve_into.is_some();
            // A stone does nothing to a CHARMELEON; REVIVE-family items need a fainted Pokemon.
            let revive = row[4] & ITEM4_REVIVE != 0 && row[3] & ITEM3_LEVEL_UP == 0;
            if !evolves && !revive && k != Kind::EvoStone {
                assert!(changed && !out.no_effect, "item {item} ({k:?}) did nothing to a hurt, ill, confused Pokemon");
            }
            if k == Kind::EvoStone {
                assert!(out.no_effect, "a stone does nothing to CHARMELEON");
            }
            tried += 1;
        }
        assert_eq!(tried, 63);
    }

    #[test]
    fn potion_heals_twenty_and_stops_at_full_hp() {
        let data = Data::source();
        let potion = id(&data, "ITEM_POTION");
        let mut m = mon(&data, "SPECIES_BULBASAUR", 10);
        let max = m.stats[0];
        m.hp = max - 5;
        let out = apply(&data, potion, &mut m, 0, None);
        assert!(!out.no_effect);
        assert_eq!(m.hp, max, "20 HP, but only 5 are missing");
        assert_eq!(out.hp_before, max - 5);
        // At full HP it does nothing, and so for a fainted Pokemon (POTION is not a revive).
        assert!(would_do_nothing(&data, potion, &m, 0, None));
        m.hp = 0;
        assert!(would_do_nothing(&data, potion, &m, 0, None));
        // A revive brings the fainted back to half, a MAX REVIVE to full; neither works on one that is up.
        let revive = id(&data, "ITEM_REVIVE");
        let mut a = m.clone();
        apply(&data, revive, &mut a, 0, None);
        assert_eq!(a.hp, (max / 2).max(1));
        let mut b = m.clone();
        apply(&data, id(&data, "ITEM_MAX_REVIVE"), &mut b, 0, None);
        assert_eq!(b.hp, max);
        assert!(would_do_nothing(&data, revive, &b, 0, None));
    }

    #[test]
    fn cures_only_what_they_cure_and_the_battler_follows() {
        let data = Data::source();
        let mut m = mon(&data, "SPECIES_PIKACHU", 12);
        m.status = STATUS1_POISON;
        let mut bt = Battler { hp: m.hp, status: STATUS1_POISON, status2: 0, stages: [6; 7], pp: m.pp, permanent: [true; 4], mist_turns: 0, stage_factor: 1 };
        // A BURN HEAL does not cure poison; the ANTIDOTE does, in the party and in the battle.
        assert!(apply(&data, id(&data, "ITEM_BURN_HEAL"), &mut m, 0, Some(&mut bt)).no_effect);
        assert!(!apply(&data, id(&data, "ITEM_ANTIDOTE"), &mut m, 0, Some(&mut bt)).no_effect);
        assert_eq!((m.status, bt.status), (0, 0));
        // A YELLOW FLUTE cures a confusion that only a battle has.
        bt.status2 = 2;
        assert!(would_do_nothing(&data, id(&data, "ITEM_YELLOW_FLUTE"), &m, 0, None));
        assert!(!apply(&data, id(&data, "ITEM_YELLOW_FLUTE"), &mut m, 0, Some(&mut bt)).no_effect);
        assert_eq!(bt.status2 & STATUS2_CONFUSION, 0);
        // FULL HEAL cures everything at once.
        m.status = STATUS1_BURN | STATUS1_PARALYSIS;
        assert!(!apply(&data, id(&data, "ITEM_FULL_HEAL"), &mut m, 0, None).no_effect);
        assert_eq!(m.status, 0);
    }

    #[test]
    fn pp_items_restore_up_and_max() {
        let data = Data::source();
        let mut m = mon(&data, "SPECIES_CHARMANDER", 10);
        m.moves = [id(&data, "MOVE_SCRATCH"), id(&data, "MOVE_EMBER"), 0, 0];
        m.pp = [20, 10, 0, 0];
        assert_eq!(pp_with_bonus(&data, &m, 0), 35);
        // ETHER (10 PP, one move) on the second: 10 of 25 PP to 20; MAX ETHER to full; ELIXIR all of them.
        apply(&data, id(&data, "ITEM_ETHER"), &mut m, 1, None);
        assert_eq!(m.pp[1], 20);
        apply(&data, id(&data, "ITEM_MAX_ETHER"), &mut m, 1, None);
        assert_eq!(m.pp[1], 25);
        apply(&data, id(&data, "ITEM_ELIXIR"), &mut m, 0, None);
        assert_eq!(m.pp[0], 30);
        // PP UP: one more fifth of the base PP, and the PP itself rises by that much; three at most, and PP MAX makes it three.
        assert!(!apply(&data, id(&data, "ITEM_PP_UP"), &mut m, 0, None).no_effect);
        assert_eq!((m.pp_bonuses & 3, pp_with_bonus(&data, &m, 0), m.pp[0]), (1, 42, 37));
        apply(&data, id(&data, "ITEM_PP_MAX"), &mut m, 0, None);
        assert_eq!(m.pp_bonuses & 3, 3);
        assert!(would_do_nothing(&data, id(&data, "ITEM_PP_UP"), &m, 0, None));
        // A move with 4 PP or less cannot take a PP UP (FIRE SPIN-like low-PP moves).
    }

    #[test]
    fn vitamins_stop_at_one_hundred_and_five_hundred_ten() {
        let data = Data::source();
        let protein = id(&data, "ITEM_PROTEIN");
        let mut m = mon(&data, "SPECIES_BULBASAUR", 50);
        m.evs = [0; 6];
        // 10 a bottle up to 100 (the item limit), then it does nothing.
        for n in 1..=10 {
            assert!(!apply(&data, protein, &mut m, 0, None).no_effect, "bottle {n}");
            assert_eq!(m.evs[1], 10 * n as u8);
        }
        assert!(would_do_nothing(&data, protein, &m, 0, None));
        // The whole Pokemon's limit: 510. A bottle that would pass it is cut short.
        m.evs = [100, 100, 100, 100, 100, 0];
        apply(&data, id(&data, "ITEM_ZINC"), &mut m, 0, None);
        assert_eq!(m.evs[5], 10);
        m.evs = [100, 100, 100, 100, 100, 5];
        assert_eq!(ev_total(&m), 505);
        apply(&data, id(&data, "ITEM_ZINC"), &mut m, 0, None);
        assert_eq!(m.evs[5], 10, "only 5 are left under 510");
        // ZINC raises SP. DEF (index 5), CALCIUM SP. ATK (4).
        m.evs = [0; 6];
        apply(&data, id(&data, "ITEM_CALCIUM"), &mut m, 0, None);
        assert_eq!(m.evs, [0, 0, 0, 0, 10, 0]);
    }

    /// ST-5, ST-3: under Modern's numbers a bottle goes on past 100 to 252 in a stat (and the stats change at once, ST-4: `recalculate`).
    #[test]
    fn vitamins_go_on_to_252_under_modern_numbers() {
        let mut data = Data::source();
        data.use_modern_numbers(true);
        let protein = id(&data, "ITEM_PROTEIN");
        let mut m = mon(&data, "SPECIES_BULBASAUR", 50);
        m.evs = [0, 245, 0, 0, 0, 0];
        assert!(!apply(&data, protein, &mut m, 0, None).no_effect);
        assert_eq!(m.evs[1], 252, "cut short at the limit");
        assert!(would_do_nothing(&data, protein, &m, 0, None));
        data.use_modern_numbers(false);
        m.evs = [0, 95, 0, 0, 0, 0];
        apply(&data, protein, &mut m, 0, None);
        assert_eq!(m.evs[1], 100, "FireRed's bottle stops at 100");
    }

    #[test]
    fn rare_candy_raises_one_level_and_the_hp_with_it() {
        let data = Data::source();
        let mut m = mon(&data, "SPECIES_BULBASAUR", 10);
        let (level, max) = (m.level, m.stats[0]);
        let out = apply(&data, id(&data, "ITEM_RARE_CANDY"), &mut m, 0, None);
        assert_eq!((m.level, out.level_before), (level + 1, level));
        assert!(m.stats[0] > max);
        assert_eq!(m.hp, m.stats[0], "a fainted-or-not Pokemon at full HP gets the level's HP");
        m.level = 100;
        m.experience = data.experience[data.species[&m.species].growth][100];
        assert!(would_do_nothing(&data, id(&data, "ITEM_RARE_CANDY"), &m, 0, None));
    }

    #[test]
    fn stones_evolve_only_who_they_evolve() {
        let data = Data::source();
        let m = mon(&data, "SPECIES_PIKACHU", 20);
        let out = apply(&data, id(&data, "ITEM_THUNDER_STONE"), &mut m.clone(), 0, None);
        assert_eq!(out.evolve_into, Some(id(&data, "SPECIES_RAICHU")));
        assert!(would_do_nothing(&data, id(&data, "ITEM_FIRE_STONE"), &m, 0, None));
    }

    #[test]
    fn x_items_dire_hit_and_guard_spec_work_on_the_battler() {
        let data = Data::source();
        let mut m = mon(&data, "SPECIES_PIDGEY", 5);
        let mut bt = Battler { hp: m.hp, status: 0, status2: 0, stages: [6; 7], pp: m.pp, permanent: [true; 4], mist_turns: 0, stage_factor: 1 };
        // Outside a battle they do nothing.
        assert!(would_do_nothing(&data, id(&data, "ITEM_X_ATTACK"), &m, 0, None));
        for (name, stage) in [("ITEM_X_ATTACK", 0), ("ITEM_X_DEFEND", 1), ("ITEM_X_SPEED", 2), ("ITEM_X_SPECIAL", 3), ("ITEM_X_ACCURACY", 5)] {
            apply(&data, id(&data, name), &mut m, 0, Some(&mut bt));
            assert_eq!(bt.stages[stage], 7, "{name}");
        }
        // Up to +6, then no effect.
        bt.stages[0] = 12;
        assert!(apply(&data, id(&data, "ITEM_X_ATTACK"), &mut m, 0, Some(&mut bt)).no_effect);
        apply(&data, id(&data, "ITEM_DIRE_HIT"), &mut m, 0, Some(&mut bt));
        assert_ne!(bt.status2 & STATUS2_FOCUS_ENERGY, 0);
        assert!(apply(&data, id(&data, "ITEM_DIRE_HIT"), &mut m, 0, Some(&mut bt)).no_effect);
        apply(&data, id(&data, "ITEM_GUARD_SPEC"), &mut m, 0, Some(&mut bt));
        assert_eq!(bt.mist_turns, 5);
        assert!(apply(&data, id(&data, "ITEM_GUARD_SPEC"), &mut m, 0, Some(&mut bt)).no_effect);
    }

    /// An X item raises its stat one stage under FireRed's rules (its table's step) and two under MODERN BATTLES (today's
    /// games and Let's Go); DIRE HIT and GUARD SPEC are not stages and are the same under both.
    #[test]
    fn x_items_raise_one_stage_under_firered_s_rules_and_two_under_modern_battles() {
        let data = Data::source();
        for (modern, steps) in [(false, 1u8), (true, 2u8)] {
            let mut m = mon(&data, "SPECIES_PIDGEY", 5);
            let mut bt = Battler { hp: m.hp, status: 0, status2: 0, stages: [6; 7], pp: m.pp, permanent: [true; 4], mist_turns: 0, stage_factor: if modern { 2 } else { 1 } };
            for (name, stage) in [("ITEM_X_ATTACK", 0), ("ITEM_X_DEFEND", 1), ("ITEM_X_SPEED", 2), ("ITEM_X_SPECIAL", 3), ("ITEM_X_ACCURACY", 5)] {
                apply(&data, id(&data, name), &mut m, 0, Some(&mut bt));
                assert_eq!(bt.stages[stage], 6 + steps, "{name}, modern {modern}");
            }
            // Never past +6.
            bt.stages[0] = 11;
            apply(&data, id(&data, "ITEM_X_ATTACK"), &mut m, 0, Some(&mut bt));
            assert_eq!(bt.stages[0], 12);
            apply(&data, id(&data, "ITEM_DIRE_HIT"), &mut m, 0, Some(&mut bt));
            apply(&data, id(&data, "ITEM_GUARD_SPEC"), &mut m, 0, Some(&mut bt));
            assert_eq!((bt.status2 & STATUS2_FOCUS_ENERGY != 0, bt.mist_turns), (true, 5));
        }
        // The line says the stages: one "rose!", two "sharply rose!", by the engine's own words.
        let x = id(&data, "ITEM_X_ATTACK");
        assert_eq!(stat_booster_lines(&data, x, "PIDGEY", 1), vec!["PIDGEY's ATTACK
rose!".to_string()]);
        assert_eq!(stat_booster_lines(&data, x, "PIDGEY", 2), vec!["PIDGEY's ATTACK
sharply rose!".to_string()]);
        // The battle's own Pokemon carries the rule: Battler::of(mon, mist, modern).
        let b = crate::battle::Battle::new(&crate::battle::Data::source(), 1);
        assert_eq!(Battler::of(&b.mons[0], 0, true).stage_factor, 2);
        assert_eq!(Battler::of(&b.mons[0], 0, false).stage_factor, 1);
    }

    #[test]
    fn friendship_changes_by_the_band() {
        let data = Data::source();
        let mut m = mon(&data, "SPECIES_PIDGEY", 5);
        m.hp = 1;
        // A POTION has no friendship row. ENERGY POWDER (-5, -5, -10) lowers it by the band the Pokemon is in, once it
        // has healed (the friendship row only runs after an effect, pokemon.c 3983).
        let powder = id(&data, "ITEM_ENERGY_POWDER");
        m.friendship = 50;
        apply(&data, powder, &mut m, 0, None);
        assert_eq!(m.friendship, 45);
        m.hp = 1;
        m.friendship = 150;
        apply(&data, powder, &mut m, 0, None);
        assert_eq!(m.friendship, 145);
        m.hp = 1;
        m.friendship = 250;
        apply(&data, powder, &mut m, 0, None);
        assert_eq!(m.friendship, 240);
        // A vitamin gives +5 below 100, +3 below 200, +2 after; an item that did nothing changes nothing.
        m.evs = [0; 6];
        m.friendship = 50;
        apply(&data, id(&data, "ITEM_PROTEIN"), &mut m, 0, None);
        assert_eq!(m.friendship, 55);
        m.hp = m.stats[0];
        apply(&data, powder, &mut m, 0, None);
        assert_eq!(m.friendship, 55, "full HP: no effect, no friendship change");
    }

    /// The battle BAG's rule, from the items table: FireRed's own battleUsage / battleUseFunc of one item of each kind.
    #[test]
    fn the_battle_bag_rule_follows_the_items_table() {
        let data = Data::source();
        let of = |n: &str| battle_bag(&data, id(&data, n));
        assert_eq!(of("ITEM_POTION"), BattleBag::ToPokemon);
        assert_eq!(of("ITEM_ORAN_BERRY"), BattleBag::ToPokemon);
        assert_eq!(of("ITEM_ETHER"), BattleBag::ToPokemon);
        assert_eq!(of("ITEM_X_ATTACK"), BattleBag::StatBooster);
        assert_eq!(of("ITEM_ULTRA_BALL"), BattleBag::Ball);
        assert_eq!(of("ITEM_BERRY_POUCH"), BattleBag::Pouch(4));
        // A battle use the engine does not carry out yet: the line, never a silent nothing.
        assert_eq!(of("ITEM_ENIGMA_BERRY"), BattleBag::NotBuilt);
        // The two dolls are carried out (Battle::use_escape_item).
        for n in ["ITEM_POKE_DOLL", "ITEM_FLUFFY_TAIL"] {
            assert_eq!(of(n), BattleBag::Doll, "{n}");
        }
        // The POKe FLUTE's battle use is carried out (Battle::use_poke_flute).
        assert_eq!(of("ITEM_POKE_FLUTE"), BattleBag::Flute);
        // No battle use in the table: the TM CASE, a TM, a key item, a berry that is only held.
        for n in ["ITEM_TM_CASE", "ITEM_TM01", "ITEM_BICYCLE", "ITEM_POMEG_BERRY", "ITEM_REPEL"] {
            assert_eq!(of(n), BattleBag::NoUse, "{n}");
        }
        // Every item of the table answers one way, and what answers ToPokemon has an effect row to apply.
        for (&item, _) in &data.items {
            if battle_bag(&data, item) == BattleBag::ToPokemon {
                assert!(row(&data, item).is_some(), "item {item} has a battle use for a Pokemon but no effect row");
            }
        }
    }

    /// FieldUseFunc_Repel (item_use.c 550-571): the three REPELs set their own steps (100, 200, 250) and are used up; while one
    /// works a second does nothing and is kept; the field's own step count then counts it down to the end; no other item answers.
    #[test]
    fn a_repel_sets_its_steps_is_used_up_and_a_second_lingers() {
        let d = Data::source();
        let mut state = crate::core::State::new(&d, 1, 2);
        for (name, steps) in [("ITEM_REPEL", 100), ("ITEM_SUPER_REPEL", 200), ("ITEM_MAX_REPEL", 250)] {
            let id = d.ids[name];
            assert!(state.bag.add(&d, &mut state.events, id, 2), "{name}");
            assert_eq!(use_repel(&d, &mut state, id), Some(RepelUse::Used { steps }), "{name}");
            assert_eq!(state.events.var_get(VAR_REPEL_STEP_COUNT), Ok(steps), "{name}");
            assert!(state.bag.has(&d, id, 1) && !state.bag.has(&d, id, 2), "{name}: one is used up");
            // A second while it works: FireRed's "lingered" line, the count and the item untouched.
            assert_eq!(use_repel(&d, &mut state, id), Some(RepelUse::Lingered), "{name}");
            assert_eq!(state.events.var_get(VAR_REPEL_STEP_COUNT), Ok(steps));
            assert!(state.bag.has(&d, id, 1) && !state.bag.has(&d, id, 2));
            // The field's step count (UpdateRepelCounter) runs it out; the last step asks for "REPEL's effect wore off".
            for _ in 1..steps {
                assert_eq!(state.events.update_repel_counter(false, false), Ok(false));
            }
            assert_eq!(state.events.update_repel_counter(false, false), Ok(true), "{name}: the last step");
            assert_eq!(state.events.var_get(VAR_REPEL_STEP_COUNT), Ok(0));
        }
        let potion = d.ids["ITEM_POTION"];
        assert!(state.bag.add(&d, &mut state.events, potion, 1));
        assert_eq!(use_repel(&d, &mut state, potion), None);
        assert!(state.bag.has(&d, potion, 1));
    }

    #[test]
    fn the_words_are_firered_s() {
        let data = Data::source();
        assert_eq!(wont_have_effect(&data), "It won't have any effect.");
        assert_eq!(hp_line(&data, "RED", 20), "RED's HP was restored by 20 point(s).");
        assert_eq!(level_line(&data, "RED", 11), "RED was elevated to Lv. 11.");
        assert_eq!(medicine_line(&data, Kind::CureAllStatus, "RED"), "RED became healthy.");
        assert_eq!(medicine_line(&data, Kind::HpEv, "RED"), "RED's base HP stat was raised.");
        assert_eq!(expand(word(&data, "gText_UseOnWhichPokemon"), "", ""), "Use on which POKéMON?");
    }
}

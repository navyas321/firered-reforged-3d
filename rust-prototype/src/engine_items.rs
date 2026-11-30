//! Held items in battle, built whole against the original (D-275; BL-3039 items). Pure functions, one per place
//! the original reads a hold effect; the engine calls them (engine.rs is the Workhorse's, one line per hook).
//!
//! Part 1, in the order of research/held-items-ranking.md (who holds them in FireRed):
//! - the 17 type boosts (FIGHTING_POWER = BLACK BELT first; CalculateBaseDamage, pokemon.c 2450-2461);
//! - ItemBattleEffects ITEMEFFECT_NORMAL (battle_util.c 2552-2843): RESTORE_HP, RESTORE_PP, CURE_PAR, CURE_PSN,
//!   CURE_BRN, CURE_FRZ, CURE_SLP, CURE_CONFUSION, CURE_STATUS, CURE_ATTRACT;
//! - ItemBattleEffects ITEMEFFECT_MOVE_END (battle_util.c 2847-2992): the same cures after every move.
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
}

impl Used {
    fn script(script: &'static str) -> Self {
        Used { script, healed: 0, pp: None, several: false }
    }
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
        _ => cure(mon, held, true),
    }
}

/// ItemBattleEffects(ITEMEFFECT_MOVE_END) for one battler (battle_util.c 2847-2992): the status cures after every
/// move (no HP or PP berry here). The same cures as at the end of the turn, with the Ret scripts.
pub fn move_end(mon: &mut Mon, held: &Held) -> Option<Used> {
    cure(mon, held, false)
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
        let mut m = Mon::create_at_level(&data, index, 30, [31; 6], [0; 6], 0);
        m.moves = vec!["MOVE_TACKLE".into(), "MOVE_TAIL_WHIP".into()];
        m.pp = vec![25, 30];
        m.hp = hp.min(m.stats[0]);
        m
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
        let all = crate::battle_data::BattleData::load(std::path::Path::new("data/battle_all.json")).unwrap();
        for e in BUILT {
            assert!(all.hold_effects.iter().any(|x| x == e), "{e}");
        }
        let mut sorted = BUILT.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), BUILT.len());
        assert_eq!(BUILT.len(), 27);
        assert!(built(None) && built(Some(&h("HOLD_EFFECT_FIGHTING_POWER", 10))));
        assert!(!built(Some(&h("HOLD_EFFECT_LEFTOVERS", 0))));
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

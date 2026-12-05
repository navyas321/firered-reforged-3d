//! The evolutions of kinds 152-386 that a level-up decides (0.21.0 pieces EVO-FRIENDSHIP and EVO-STATS-PERSONALITY; facts
//! FACTS-0.21.0-kinds-152-386.md section 8): friendship (EVO_FRIENDSHIP), friendship by day or night, the Tyrogue trio (ATK against DEF),
//! Wurmple by personality (SILCOON or CASCOON), Nincada (NINJASK, and SHEDINJA in the spare slot), and Feebas (BEAUTY).
//!
//! GetEvolutionTargetSpecies (pokemon.c 5028-5112, EVO_MODE_NORMAL) is the source of every rule below except the three this game decides
//! itself, each one place to swap:
//! - DAY AND NIGHT. FireRed has no clock (its day and night evolutions are commented out), so ESPEON and UMBREON are out of reach there. This
//!   game reads the hour of its own clock (0.20.0, design TIME-day-and-night.md): `hour` below is the ONE function that gives it. 0.20.0's
//!   clock is not on this line, so it is the same arithmetic it has in `Mode::Game` (a game day is 3600 play seconds, a new game starts at
//!   10:00: daynight.rs TD-2); when that file lands, `hour` calls its `hour()` and nothing else here changes. Day is 7:00 to 20:00
//!   (daynight.rs MORNING_AT and NIGHT_AT), night the rest.
//! - BEAUTY. FireRed reads the Pokemon's contest BEAUTY (condition 1); this game has no contests, Pokeblocks or Poffins, so the field never
//!   rises from 0. The rule picked (`beauty`): the field as it is, and a Pokemon at the top friendship (255), the care Pokeblocks stand for,
//!   counts as BEAUTY 170 (MILOTIC's bar). One function; a later piece with a real source replaces the second term.
//! - SHEDINJA. FireRed's CreateShedinja (evolution_scene.c 550-590) asks for a spare team slot only, and so it does under FireRed original's
//!   rules. Under MODERN BATTLES it is the later games' rule: the slot and one POKe BALL in the bag, which the new Pokemon takes
//!   (`spawn_shedinja`).
//!
//! Every evolution into a kind past the first 151 waits for the National POKeDEX (`item_use::evolution_gated`, asked by the caller).
use crate::core::{Data, FriendshipEvent, Pokemon, State};

/// The friendship an EVO_FRIENDSHIP evolution wants (pokemon.c 5058).
pub const FRIENDSHIP_NEEDED: u8 = 220;
/// MILOTIC's BEAUTY (evolution.h EVO_BEAUTY 170), and what the top friendship counts as (see `beauty`).
pub const BEAUTY_AT: u8 = 170;
/// daynight.rs MORNING_AT and NIGHT_AT, in hours.
pub const DAY_FROM: f32 = 7.;
pub const NIGHT_FROM: f32 = 20.;
/// daynight.rs NEW_GAME_AT (10:00) and the game's seconds per play second (a day in 3600: 24 to 1).
const NEW_GAME_AT: u64 = 10 * 3600;
const GAME_PER_PLAY: u64 = 24;

/// The hour of the game's clock now, 0 to 24. THE swap point for 0.20.0's clock.
pub fn hour(state: &State) -> f32 {
    ((NEW_GAME_AT + state.play_seconds * GAME_PER_PLAY) % 86_400) as f32 / 3600.
}

/// Whether `hour` is day (7:00 to 20:00); the rest is night.
pub fn is_day(hour: f32) -> bool {
    (DAY_FROM..NIGHT_FROM).contains(&hour)
}

/// The BEAUTY an evolution reads (see the module's note).
pub fn beauty(mon: &Pokemon) -> u8 {
    mon.conditions[1].max(if mon.friendship == u8::MAX { BEAUTY_AT } else { 0 })
}

/// GetEvolutionTargetSpecies for EVO_MODE_NORMAL, the methods a level-up decides: the kind `mon` evolves into now, if any. `hour` is the
/// clock's hour; None (FireRed's own: no clock) leaves out the two day-and-night methods. A kind holding an EVERSTONE never evolves.
/// As in the source, the last matching row wins. SHEDINJA's row is never a target (it is made beside NINJASK: `spawn_shedinja`).
pub fn target(data: &Data, mon: &Pokemon, hour: Option<f32>) -> Option<u16> {
    let everstone = data.items.get(&mon.held_item).and_then(|i| i.fields.get("holdEffect")).and_then(serde_json::Value::as_str) == Some("HOLD_EFFECT_PREVENT_EVOLVE");
    if everstone {
        return None;
    }
    let (level, friendship) = (u16::from(mon.level), mon.friendship);
    let (attack, defense) = (mon.stats[1], mon.stats[2]);
    // upperPersonality = personality >> 16 (pokemon.c 5033).
    let upper = (mon.personality >> 16) % 10;
    let mut found = None;
    for (method, param, into) in &data.species.get(&mon.species)?.evolutions {
        let hit = match method.as_str() {
            "EVO_FRIENDSHIP" => friendship >= FRIENDSHIP_NEEDED,
            "EVO_FRIENDSHIP_DAY" => hour.is_some_and(|h| is_day(h) && friendship >= FRIENDSHIP_NEEDED),
            "EVO_FRIENDSHIP_NIGHT" => hour.is_some_and(|h| !is_day(h) && friendship >= FRIENDSHIP_NEEDED),
            "EVO_LEVEL" | "EVO_LEVEL_NINJASK" => *param <= level,
            "EVO_LEVEL_ATK_GT_DEF" => *param <= level && attack > defense,
            "EVO_LEVEL_ATK_EQ_DEF" => *param <= level && attack == defense,
            "EVO_LEVEL_ATK_LT_DEF" => *param <= level && attack < defense,
            "EVO_LEVEL_SILCOON" => *param <= level && upper <= 4,
            "EVO_LEVEL_CASCOON" => *param <= level && upper > 4,
            "EVO_BEAUTY" => *param <= u16::from(beauty(mon)),
            _ => false,
        };
        if hit {
            found = Some(*into);
        }
    }
    found
}

/// CreateShedinja (evolution_scene.c 550-590), with the later games' ball under MODERN BATTLES: when `before` (a Nincada, as it was) has just evolved into NINJASK, a spare team
/// slot (FireRed original) and, under MODERN BATTLES, a POKe BALL in the bag as well make a SHEDINJA of the same Pokemon (its personality, level
/// and experience; no item, no status), the ball is used up (Modern only), and the POKeDEX sees and catches it. Returns whether one was made.
pub fn spawn_shedinja(data: &Data, state: &mut State, before: &Pokemon, evolved_into: u16, kind_name: impl Fn(u16) -> String) -> Result<bool, String> {
    let rows = &data.species.get(&before.species).ok_or("no such kind")?.evolutions;
    let (Some(ninjask), Some(shedinja)) = (
        rows.iter().find(|r| r.0 == "EVO_LEVEL_NINJASK").map(|r| r.2),
        rows.iter().find(|r| r.0 == "EVO_LEVEL_SHEDINJA").map(|r| r.2),
    ) else {
        return Ok(false);
    };
    let ball = data.id("ITEM_POKE_BALL")?;
    let ball_rule = state.rules().split;
    if evolved_into != ninjask || state.party.len() >= 6 || (ball_rule && !state.bag.has(data, ball, 1)) {
        return Ok(false);
    }
    if ball_rule {
        state.bag.remove(data, ball, 1);
    }
    let mut made = before.clone();
    made.held_item = 0;
    made.status = 0;
    made.nickname = None;
    made.evolve(data, shedinja, &mut state.pokedex, kind_name)?;
    // SHEDINJA's one HP, full.
    made.hp = made.stats[0];
    state.pokedex.set_caught(shedinja, made.personality)?;
    state.party.push(made);
    Ok(true)
}

/// The friendship a battle moved, from the team as it was before it (level and whether it stood) and the foe's level at the end: a level
/// gained is FRIENDSHIP_EVENT_GROW_LEVEL each (battle_script_commands.c 3314), a Pokemon that fainted is FAINT_LARGE when the foe was 30
/// levels or more above it and FAINT_SMALL otherwise (battle_util2.c AdjustFriendshipOnBattleFaint 78-107).
pub fn friendship_after_battle(data: &Data, party: &mut [Pokemon], before: &[(u8, bool)], foe_level: u8) {
    for (mon, &(level, stood)) in party.iter_mut().zip(before) {
        for _ in level..mon.level {
            mon.adjust_friendship(data, FriendshipEvent::GrowLevel);
        }
        if stood && mon.hp == 0 {
            let large = foe_level > level && foe_level - level > 29;
            mon.adjust_friendship(data, if large { FriendshipEvent::FaintLarge } else { FriendshipEvent::FaintSmall });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::OtId;

    fn mon(data: &Data, species: &str, level: u8) -> Pokemon {
        let mut rng = crate::core::Rng { state: 5, calls: 0 };
        Pokemon::create(data, &mut rng, data.ids[species], level, 15, Some(1), OtId::Player, 1).unwrap()
    }

    /// EVO_FRIENDSHIP: at 220 and above, not below, whatever the hour; an EVERSTONE stops it; the National POKeDEX gate is the caller's.
    #[test]
    fn friendship_evolves_at_220() {
        let data = Data::source();
        let mut golbat = mon(&data, "SPECIES_GOLBAT", 30);
        golbat.friendship = 219;
        assert_eq!(target(&data, &golbat, None), None);
        golbat.friendship = 220;
        assert_eq!(target(&data, &golbat, None), Some(data.ids["SPECIES_CROBAT"]));
        golbat.held_item = data.ids["ITEM_EVERSTONE"];
        assert_eq!(target(&data, &golbat, None), None);
        // Past the first 151: held back until the National POKeDEX.
        assert!(crate::item_use::evolution_gated(&data, data.ids["SPECIES_CROBAT"], false));
        assert!(!crate::item_use::evolution_gated(&data, data.ids["SPECIES_CROBAT"], true));
    }

    /// EVO_FRIENDSHIP_DAY and _NIGHT: ESPEON by day, UMBREON by night, both from 220; FireRed's own (no clock) gives neither.
    #[test]
    fn eevee_follows_the_hour() {
        let data = Data::source();
        let mut eevee = mon(&data, "SPECIES_EEVEE", 20);
        eevee.friendship = 220;
        let (espeon, umbreon) = (data.ids["SPECIES_ESPEON"], data.ids["SPECIES_UMBREON"]);
        assert_eq!(target(&data, &eevee, None), None, "no clock, no ESPEON or UMBREON");
        assert_eq!(target(&data, &eevee, Some(7.0)), Some(espeon));
        assert_eq!(target(&data, &eevee, Some(12.5)), Some(espeon));
        assert_eq!(target(&data, &eevee, Some(19.99)), Some(espeon));
        assert_eq!(target(&data, &eevee, Some(20.0)), Some(umbreon));
        assert_eq!(target(&data, &eevee, Some(3.0)), Some(umbreon));
        assert_eq!(target(&data, &eevee, Some(6.99)), Some(umbreon));
        eevee.friendship = 219;
        assert_eq!(target(&data, &eevee, Some(12.5)), None);
        // The clock stand-in: a new game starts at 10:00 and a game day is 3600 play seconds.
        let mut state = State::new(&data, 1, 1);
        assert!((hour(&state) - 10.).abs() < 1e-4);
        state.play_seconds = 600;
        assert!((hour(&state) - 14.).abs() < 1e-4);
        state.play_seconds = 3600 + 600;
        assert!((hour(&state) - 14.).abs() < 1e-4, "a day later, the same hour");
    }

    /// The Tyrogue trio: at level 20, HITMONLEE when ATK is above DEF, HITMONCHAN below, HITMONTOP equal; not before level 20.
    #[test]
    fn tyrogue_goes_by_attack_against_defense() {
        let data = Data::source();
        let mut t = mon(&data, "SPECIES_TYROGUE", 20);
        let (lee, chan, top) = (data.ids["SPECIES_HITMONLEE"], data.ids["SPECIES_HITMONCHAN"], data.ids["SPECIES_HITMONTOP"]);
        t.stats[1] = 30;
        t.stats[2] = 20;
        assert_eq!(target(&data, &t, None), Some(lee));
        t.stats[1] = 20;
        t.stats[2] = 30;
        assert_eq!(target(&data, &t, None), Some(chan));
        t.stats[1] = 25;
        t.stats[2] = 25;
        assert_eq!(target(&data, &t, None), Some(top));
        t.level = 19;
        assert_eq!(target(&data, &t, None), None);
    }

    /// WURMPLE: at level 7, SILCOON when the personality's upper half mod 10 is 0 to 4, CASCOON for 5 to 9; not at level 6.
    #[test]
    fn wurmple_goes_by_personality() {
        let data = Data::source();
        let mut w = mon(&data, "SPECIES_WURMPLE", 7);
        let (silcoon, cascoon) = (data.ids["SPECIES_SILCOON"], data.ids["SPECIES_CASCOON"]);
        for upper in 0u32..40 {
            w.personality = (upper << 16) | 0x1234;
            assert_eq!(target(&data, &w, None), Some(if upper % 10 <= 4 { silcoon } else { cascoon }), "upper {upper}");
        }
        w.level = 6;
        assert_eq!(target(&data, &w, None), None);
    }

    /// NINCADA at level 20 is NINJASK; SHEDINJA comes with it with a spare slot, and under Modern a POKe BALL, which it takes.
    #[test]
    fn nincada_makes_shedinja_with_a_slot_and_a_ball() {
        let data = Data::source();
        let (nincada, ninjask, shedinja) = (data.ids["SPECIES_NINCADA"], data.ids["SPECIES_NINJASK"], data.ids["SPECIES_SHEDINJA"]);
        let ball = data.ids["ITEM_POKE_BALL"];
        let mut n = mon(&data, "SPECIES_NINCADA", 19);
        assert_eq!(target(&data, &n, None), None);
        n.level = 20;
        assert_eq!(target(&data, &n, None), Some(ninjask), "SHEDINJA is never the target");
        let name = |k: u16| format!("K{k}");
        let mut state = State::new(&data, 1, 1);
        // FireRed original: the spare slot alone, and no ball is taken.
        let mut original = State::new(&data, 1, 1);
        original.rules = Some(crate::core::Rules::firered());
        original.party.push(n.clone());
        assert!(spawn_shedinja(&data, &mut original, &n, ninjask, name).unwrap(), "no ball asked for");
        assert_eq!((original.party.len(), original.party[1].species), (2, shedinja));
        while original.party.len() < 6 {
            original.party.push(n.clone());
        }
        assert!(!spawn_shedinja(&data, &mut original, &n, ninjask, name).unwrap(), "no spare slot");
        // Modern: the slot and a ball.
        state.party.push(n.clone());
        // No ball: no SHEDINJA.
        assert!(!spawn_shedinja(&data, &mut state, &n, ninjask, name).unwrap());
        assert!(state.bag.add(&data, &mut state.events, ball, 2));
        // The evolution is to NINJASK only.
        assert!(!spawn_shedinja(&data, &mut state, &n, data.ids["SPECIES_SILCOON"], name).unwrap());
        assert!(spawn_shedinja(&data, &mut state, &n, ninjask, name).unwrap());
        assert_eq!((state.party.len(), state.party[1].species, state.party[1].held_item, state.party[1].hp), (2, shedinja, 0, state.party[1].stats[0]));
        assert_eq!(state.party[1].personality, n.personality);
        assert!(state.bag.has(&data, ball, 1) && !state.bag.has(&data, ball, 2), "one ball taken");
        assert_eq!(state.party[0].species, nincada, "the Nincada itself is the caller's to evolve");
        // A full team: none.
        while state.party.len() < 6 {
            state.party.push(n.clone());
        }
        assert!(!spawn_shedinja(&data, &mut state, &n, ninjask, name).unwrap());
        assert!(state.bag.has(&data, ball, 1), "no ball taken");
    }

    /// FEEBAS: MILOTIC at BEAUTY 170. The rule picked: the contest BEAUTY field as FireRed reads it, and the top friendship counts as 170.
    #[test]
    fn feebas_goes_by_beauty() {
        let data = Data::source();
        let mut f = mon(&data, "SPECIES_FEEBAS", 20);
        let milotic = data.ids["SPECIES_MILOTIC"];
        assert_eq!(target(&data, &f, None), None, "BEAUTY 0");
        f.conditions[1] = 169;
        assert_eq!(target(&data, &f, None), None);
        f.conditions[1] = 170;
        assert_eq!(target(&data, &f, None), Some(milotic));
        f.conditions[1] = 0;
        f.friendship = 254;
        assert_eq!(target(&data, &f, None), None);
        f.friendship = 255;
        assert_eq!(target(&data, &f, None), Some(milotic));
        assert!(crate::item_use::evolution_gated(&data, milotic, false), "behind the National POKeDEX");
    }

    /// The friendship a battle moves: a level gained is GROW_LEVEL (+5, +3, +2 by band), a faint is -1, or -5 (-10 from 200) when the foe
    /// was 30 levels above.
    #[test]
    fn a_battle_raises_friendship_by_level_and_drops_it_by_fainting() {
        let data = Data::source();
        let mut party = vec![mon(&data, "SPECIES_PIDGEY", 10), mon(&data, "SPECIES_PIDGEY", 10), mon(&data, "SPECIES_PIDGEY", 10), mon(&data, "SPECIES_PIDGEY", 10)];
        for m in &mut party {
            m.friendship = 50;
            m.met_place = None;
            m.poke_ball = 0;
        }
        party[1].friendship = 150;
        party[0].level = 12;
        party[2].hp = 0;
        party[3].hp = 0;
        party[3].friendship = 210;
        let before = [(10, true), (10, true), (10, true), (10, true)];
        friendship_after_battle(&data, &mut party, &before, 45);
        assert_eq!(party[0].friendship, 60, "two levels at +5");
        assert_eq!(party[1].friendship, 150, "no change");
        assert_eq!(party[2].friendship, 45, "a 35-level gap: -5");
        assert_eq!(party[3].friendship, 200, "from 200: -10");
        let mut small = vec![mon(&data, "SPECIES_PIDGEY", 10)];
        small[0].friendship = 50;
        small[0].met_place = None;
        small[0].hp = 0;
        friendship_after_battle(&data, &mut small, &[(10, true)], 39);
        assert_eq!(small[0].friendship, 49, "a 29-level gap is small: -1");
    }

    /// TMHM-8: the eight kinds with no machine or tutor row are the decomp's own empty ones (TMHM_LEARNSET(0), tutor 0): no row is right, and
    /// no machine or tutor lets them learn anything. tools/import_core.py checks the source's zeros as it imports.
    #[test]
    fn the_eight_kinds_without_machine_rows_learn_nothing_by_machine() {
        let data = Data::source();
        for name in ["UNOWN", "WOBBUFFET", "SMEARGLE", "WURMPLE", "SILCOON", "CASCOON", "WYNAUT", "BELDUM"] {
            let id = data.ids[&format!("SPECIES_{name}")];
            assert!(!data.tmhm_learnsets.contains_key(&id) && !data.tutor_learnsets.contains_key(&id), "{name}");
            assert!((0..58).all(|tm| !data.can_learn_tmhm(id, tm)) && (0..15).all(|t| !data.can_learn_tutor(id, t)), "{name}");
        }
        // The rows that are there are for the rest (a kind with machines): SILCOON's neighbour BEAUTIFLY has them.
        assert!(data.tmhm_learnsets.contains_key(&data.ids["SPECIES_BEAUTIFLY"]));
    }

    /// The walking friendship (UpdateHappinessStepCounter): the 128th step gives each Pokemon an even chance of +1 to +3 by band; the other
    /// steps change nothing.
    #[test]
    fn every_128th_step_may_raise_friendship() {
        let data = Data::source();
        let mut state = State::new(&data, 1, 1);
        let mut m = mon(&data, "SPECIES_PIDGEY", 10);
        m.friendship = 50;
        m.met_place = None;
        m.poke_ball = 0;
        state.party.push(m);
        state.events.var_set(0x4021, 0).unwrap();
        for _ in 0..127 {
            state.happiness_step(&data).unwrap();
        }
        assert_eq!((state.events.var_get(0x4021).unwrap(), state.party[0].friendship), (127, 50));
        for _ in 0..64 {
            state.events.var_set(0x4021, 127).unwrap();
            state.happiness_step(&data).unwrap();
            assert_eq!(state.events.var_get(0x4021).unwrap(), 0);
        }
        let gained = state.party[0].friendship - 50;
        assert!(gained > 0 && gained <= 64, "{gained}: some of the 64 rolls, never more than one each");
    }
}

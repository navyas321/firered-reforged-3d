//! Breeding at Four Island's Day Care (0.22.0, design 0.22.0-breeding-tower-roamers.md part A, BR-1 to BR-10). FireRed's code is the
//! design: src/daycare.c (the compatibility score 1271-1331, TryProduceOrHatchEgg 1138-1183, ShouldEggHatch 1185-1190), the Day Care
//! man's and woman's scripts (data/maps/FourIsland, FourIsland_PokemonDayCare) and data/scripts/day_care.inc run by the script runner
//! as they are; this file is what their specials do.
//!
//! The Day Care keeps TWO Pokemon (`State::day_care`); Route 5's keeps one and never breeds (day_care.rs). An egg is a `Pokemon` with
//! `is_egg`, its remaining egg cycles in `friendship` (BR-2).
use crate::core::{BoxPokemon, Data, State};
use serde::Deserialize;
use std::collections::HashMap;

/// The tables breeding reads, imported from the pinned decompilation (tools/import_core.py): ONE egg-move table for both presets
/// (BR-4) and the colours the egg is painted with (BR-8).
#[derive(Deserialize, Default)]
pub struct Tables {
    /// gEggMoves (src/data/pokemon/egg_moves.h): every kind's egg moves, in the table's order (at most EGG_MOVES_ARRAY_COUNT, 10).
    #[serde(default)]
    pub egg_moves: HashMap<u16, Vec<u16>>,
    /// graphics/pokemon/egg/normal.pal: the 16 colours of the egg's sprite.
    #[serde(default)]
    pub egg_palette: Vec<[u8; 3]>,
}

/// constants/daycare.h: the compatibility scores, which are also the chance in a hundred an egg is made at each roll.
pub const PARENTS_INCOMPATIBLE: u8 = 0;
pub const PARENTS_LOW_COMPATIBILITY: u8 = 20;
pub const PARENTS_MED_COMPATIBILITY: u8 = 50;
pub const PARENTS_MAX_COMPATIBILITY: u8 = 70;
/// constants/daycare.h: what GetDaycareState answers.
pub const DAYCARE_NO_MONS: u16 = 0;
pub const DAYCARE_EGG_WAITING: u16 = 1;
pub const DAYCARE_ONE_MON: u16 = 2;
pub const DAYCARE_TWO_MONS: u16 = 3;
/// constants/daycare.h: an egg is made at level 5 and hatches at it; a male NIDORAN or VOLBEAT comes from a female-only line by this bit of
/// the waiting personality.
pub const EGG_HATCH_LEVEL: u8 = 5;
pub const EGG_GENDER_MALE: u16 = 0x8000;
/// constants/flags.h FLAG_PENDING_DAYCARE_EGG: an egg is waiting for the Day Care Man.
pub const FLAG_PENDING_DAYCARE_EGG: u16 = 0x266;
/// constants/pokemon.h: the egg groups the compatibility rules name.
const EGG_GROUP_DITTO: u8 = 13;
const EGG_GROUP_UNDISCOVERED: u8 = 15;

/// MON_MALE, MON_FEMALE and MON_GENDERLESS (constants/pokemon.h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    Male,
    Female,
    Genderless,
}

/// A kind's field of the imported species table, as a number ("{1, 7}" gives None: see `egg_groups`).
fn field_number(data: &Data, species: u16, form: u8, key: &str) -> Option<u32> {
    data.kind_row(species, form)?.fields.get(key)?.trim().parse().ok()
}

/// GetGenderFromSpeciesAndPersonality (pokemon.c): the kind's ratio is the u8 FireRed keeps (0 male only, 254 female only, 255
/// genderless, else female when it is above the personality's low byte).
pub fn gender_of(data: &Data, species: u16, form: u8, personality: u32) -> Gender {
    match field_number(data, species, form, "genderRatio").unwrap_or(255) {
        255 => Gender::Genderless,
        254 => Gender::Female,
        0 => Gender::Male,
        ratio if ratio > (personality & 0xFF) => Gender::Female,
        _ => Gender::Male,
    }
}

/// gSpeciesInfo[species].eggGroups (two groups, the second the first again for a kind with one).
pub fn egg_groups(data: &Data, species: u16, form: u8) -> [u8; 2] {
    let text = data.kind_row(species, form).and_then(|s| s.fields.get("eggGroups")).map_or("", String::as_str);
    let mut groups = text.trim_matches(['{', '}']).split(',').filter_map(|g| g.trim().parse().ok());
    let first = groups.next().unwrap_or(0);
    [first, groups.next().unwrap_or(first)]
}

/// GetDaycareCompatibilityScore (daycare.c 1271-1331) of two parents: 0, 20, 50 or 70. The trainer ID is the Pokemon's whole OT id (a
/// Pokemon the player caught has the player's, so most pairs of his own are "the same trainer").
pub fn compatibility(data: &Data, a: &BoxPokemon, b: &BoxPokemon) -> u8 {
    let groups = [egg_groups(data, a.species, a.form), egg_groups(data, b.species, b.form)];
    // An unbreedable egg group, and two Ditto, never.
    if groups[0][0] == EGG_GROUP_UNDISCOVERED || groups[1][0] == EGG_GROUP_UNDISCOVERED {
        return PARENTS_INCOMPATIBLE;
    }
    if groups[0][0] == EGG_GROUP_DITTO && groups[1][0] == EGG_GROUP_DITTO {
        return PARENTS_INCOMPATIBLE;
    }
    let same_trainer = a.ot_id == b.ot_id;
    // One of them Ditto.
    if groups[0][0] == EGG_GROUP_DITTO || groups[1][0] == EGG_GROUP_DITTO {
        return if same_trainer { PARENTS_LOW_COMPATIBILITY } else { PARENTS_MED_COMPATIBILITY };
    }
    let genders = [gender_of(data, a.species, a.form, a.personality), gender_of(data, b.species, b.form, b.personality)];
    if genders[0] == genders[1] || genders.contains(&Gender::Genderless) {
        return PARENTS_INCOMPATIBLE;
    }
    // EggGroupsOverlap: either group of one is either group of the other.
    if !groups[0].iter().any(|g| groups[1].contains(g)) {
        return PARENTS_INCOMPATIBLE;
    }
    match (a.species == b.species, same_trainer) {
        (true, true) => PARENTS_MED_COMPATIBILITY,
        (true, false) => PARENTS_MAX_COMPATIBILITY,
        (false, false) => PARENTS_MED_COMPATIBILITY,
        (false, true) => PARENTS_LOW_COMPATIBILITY,
    }
}

/// The score of the two Pokemon the Day Care keeps (GetDaycareCompatibilityScoreFromSave); 0 when it does not hold two.
pub fn day_care_score(data: &Data, state: &State) -> u8 {
    match &state.day_care.mons {
        [Some(a), Some(b)] => compatibility(data, &a.mon, &b.mon),
        _ => PARENTS_INCOMPATIBLE,
    }
}

/// How many Pokemon the Day Care keeps (CountPokemonInDaycare).
pub fn count_in_day_care(state: &State) -> u16 {
    state.day_care.mons.iter().flatten().count() as u16
}

/// GetDaycareState (daycare.c 1226): an egg waiting first, then how many it keeps (DAYCARE_ONE_MON or DAYCARE_TWO_MONS), else none.
pub fn day_care_state(state: &State) -> u16 {
    if state.day_care.offspring != 0 {
        return DAYCARE_EGG_WAITING;
    }
    match count_in_day_care(state) {
        0 => DAYCARE_NO_MONS,
        n => n + 1,
    }
}

/// TriggerPendingDaycareEgg (daycare.c 721): the egg waits as a number, `(Random() % 0xFFFE) + 1`, and FLAG_PENDING_DAYCARE_EGG is set.
fn trigger_pending_egg(state: &mut State) {
    state.day_care.offspring = state.rng.next16() % 0xFFFE + 1;
    state.events.flag_set(FLAG_PENDING_DAYCARE_EGG);
}

/// How many egg cycle ticks one step makes: one (a later commit's Modern row makes it two with a FLAME BODY or MAGMA ARMOR in the team).
fn cycle_ticks(_data: &Data, _state: &State) -> u8 {
    1
}

/// ShouldEggHatch's Day Care part (daycare.c 1185-1190 and TryProduceOrHatchEgg 1138-1183), run for every step the player walks where
/// FireRed reaches it (field_screen.rs): each Pokemon in the Day Care gains a step; with two in and no egg waiting, when the second
/// one's steps end in 0xFF (255 steps after it went in, then every 256) the egg is made with the compatibility score as its chance in
/// a hundred; the egg cycle counter (a u8 that counts every step, with nobody in the Day Care too) at 255 takes one cycle off every
/// egg of the team, and the first egg with none left hatches. Returns the team slot of the egg that hatches.
pub fn walk_step(data: &Data, state: &mut State) -> Option<usize> {
    for kept in state.day_care.mons.iter_mut().flatten() {
        kept.steps = kept.steps.wrapping_add(1);
    }
    let second_ready = state.day_care.mons[1].as_ref().is_some_and(|m| m.steps & 0xFF == 0xFF);
    if state.day_care.offspring == 0 && state.day_care.mons[0].is_some() && second_ready {
        let score = day_care_score(data, state);
        // `compatibility > (Random() * 100u) / USHRT_MAX`: the roll is drawn whatever the score.
        if u32::from(score) > u32::from(state.rng.next16()) * 100 / 0xFFFF {
            trigger_pending_egg(state);
        }
    }
    for _ in 0..cycle_ticks(data, state) {
        state.day_care.step_counter = state.day_care.step_counter.wrapping_add(1);
        if state.day_care.step_counter == 255 {
            for (slot, mon) in state.party.iter_mut().enumerate() {
                if !mon.is_egg {
                    continue;
                }
                if mon.friendship != 0 {
                    mon.friendship -= 1;
                } else {
                    return Some(slot);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{DayCareMon, OtId, Pokemon};

    fn mon(data: &Data, state: &mut State, kind: &str, low_byte: u32, ot: u32) -> BoxPokemon {
        let species = data.ids[&format!("SPECIES_{kind}")];
        Pokemon::create(data, &mut state.rng, species, 20, 31, Some(0x1234_0000 | low_byte), OtId::Preset(ot), state.trainer_id).unwrap().into()
    }
    const FEMALE: u32 = 0;
    const MALE: u32 = 255;

    /// BR-3: the score table of daycare.c 1271-1331, case by case (0, 20, 50, 70).
    #[test]
    fn the_compatibility_score_is_firereds() {
        let data = Data::source();
        let mut state = State::new(&data, 1, 2);
        let mut score = |a: (&str, u32, u32), b: (&str, u32, u32)| {
            let (x, y) = (mon(&data, &mut state, a.0, a.1, a.2), mon(&data, &mut state, b.0, b.1, b.2));
            let forward = compatibility(&data, &x, &y);
            assert_eq!(forward, compatibility(&data, &y, &x), "{} and {}: the order does not matter", a.0, b.0);
            forward
        };
        // Same kind, a female and a male: the same trainer 50, different trainers 70.
        assert_eq!(score(("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 7)), PARENTS_MED_COMPATIBILITY);
        assert_eq!(score(("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8)), PARENTS_MAX_COMPATIBILITY);
        // Different kinds of one egg group (the flying one): the same trainer 20, different trainers 50.
        assert_eq!(score(("PIDGEY", FEMALE, 7), ("SPEAROW", MALE, 7)), PARENTS_LOW_COMPATIBILITY);
        assert_eq!(score(("PIDGEY", FEMALE, 7), ("SPEAROW", MALE, 8)), PARENTS_MED_COMPATIBILITY);
        // Never: two of one gender, a genderless one, groups that share nothing.
        assert_eq!(score(("PIDGEY", FEMALE, 7), ("PIDGEY", FEMALE, 8)), PARENTS_INCOMPATIBLE);
        assert_eq!(score(("PIDGEY", MALE, 7), ("PIDGEY", MALE, 8)), PARENTS_INCOMPATIBLE);
        assert_eq!(score(("MAGNEMITE", MALE, 7), ("MAGNEMITE", FEMALE, 8)), PARENTS_INCOMPATIBLE);
        assert_eq!(score(("PIDGEY", FEMALE, 7), ("RATTATA", MALE, 8)), PARENTS_INCOMPATIBLE);
        // One female-only and one male-only kind of one group are a pair whatever the personality's byte (two kinds, two trainers: 50).
        assert_eq!(score(("NIDORAN_F", MALE, 7), ("NIDORAN_M", FEMALE, 8)), PARENTS_MED_COMPATIBILITY);
        // DITTO: with any other breedable kind 20 for the same trainer, 50 for another; two DITTO and the undiscovered group never.
        assert_eq!(score(("DITTO", MALE, 7), ("PIDGEY", FEMALE, 7)), PARENTS_LOW_COMPATIBILITY);
        assert_eq!(score(("DITTO", MALE, 7), ("PIDGEY", MALE, 8)), PARENTS_MED_COMPATIBILITY);
        assert_eq!(score(("DITTO", MALE, 7), ("DITTO", MALE, 8)), PARENTS_INCOMPATIBLE);
        assert_eq!(score(("DITTO", MALE, 7), ("MEWTWO", MALE, 8)), PARENTS_INCOMPATIBLE);
    }

    /// A Day Care with the two kept, as the woman's script leaves it.
    fn kept(data: &Data, state: &mut State, a: (&str, u32, u32), b: (&str, u32, u32)) {
        let (x, y) = (mon(data, state, a.0, a.1, a.2), mon(data, state, b.0, b.1, b.2));
        state.day_care.mons = [Some(DayCareMon { mon: x, steps: 0 }), Some(DayCareMon { mon: y, steps: 0 })];
    }

    /// BR-3: the roll comes when the second Pokemon's steps end in 0xFF (255 steps after it went in, then every 256), once, never
    /// before, and its chance in a hundred is the score; the egg waits as a number and its flag is set.
    #[test]
    fn the_egg_roll_is_at_the_second_pokemons_255th_step_with_the_score_as_its_chance() {
        let data = Data::source();
        let mut state = State::new(&data, 7, 2);
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        let before = state.rng.calls;
        for _ in 0..254 {
            assert_eq!(walk_step(&data, &mut state), None);
        }
        assert_eq!((state.rng.calls, state.day_care.offspring, state.day_care.mons[1].as_ref().unwrap().steps), (before, 0, 254), "no roll yet");
        // The 255th step rolls once.
        walk_step(&data, &mut state);
        assert_eq!(state.rng.calls - before, if state.day_care.offspring != 0 { 2 } else { 1 }, "one roll, and the personality's draw when it hits");
        // 400 first rolls over spread seeds: about 70 in 100 make an egg (a score of 70), a pair that never does not.
        let hits = |data: &Data, a: (&str, u32, u32), b: (&str, u32, u32)| {
            (0..400u32)
                .filter(|i| {
                    let mut s = State::new(data, 1, 2);
                    kept(data, &mut s, a, b);
                    s.rng.state = i.wrapping_mul(2_654_435_761).wrapping_add(12345);
                    s.day_care.mons[1].as_mut().unwrap().steps = 254;
                    walk_step(data, &mut s);
                    s.day_care.offspring != 0
                })
                .count()
        };
        let seventy = hits(&data, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        assert!((250..=310).contains(&seventy), "{seventy} of 400 at 70 in 100");
        let twenty = hits(&data, ("PIDGEY", FEMALE, 7), ("SPEAROW", MALE, 7));
        assert!((40..=120).contains(&twenty), "{twenty} of 400 at 20 in 100");
        assert_eq!(hits(&data, ("PIDGEY", FEMALE, 7), ("PIDGEY", FEMALE, 8)), 0, "a score of 0 never");
        // The waiting egg is a number from 1 up (never 0: that means none) and its flag is up; no new roll while it waits.
        let mut s = State::new(&data, 1, 2);
        kept(&data, &mut s, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        s.day_care.mons[1].as_mut().unwrap().steps = 254;
        s.rng.state = 4242;
        let mut tries = 0;
        while s.day_care.offspring == 0 {
            s.day_care.mons[1].as_mut().unwrap().steps = 254;
            walk_step(&data, &mut s);
            tries += 1;
            assert!(tries < 60);
        }
        assert!(s.day_care.offspring >= 1 && s.day_care.offspring <= 0xFFFE && s.events.flag_get(FLAG_PENDING_DAYCARE_EGG));
        assert_eq!(day_care_state(&s), DAYCARE_EGG_WAITING);
        let (calls, egg) = (s.rng.calls, s.day_care.offspring);
        s.day_care.mons[1].as_mut().unwrap().steps = 510;
        walk_step(&data, &mut s);
        assert_eq!((s.rng.calls, s.day_care.offspring), (calls, egg), "an egg is waiting: no roll");
        // One Pokemon alone never rolls; the state counts how many it keeps.
        let mut alone = State::new(&data, 1, 2);
        kept(&data, &mut alone, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        alone.day_care.mons[0] = None;
        alone.day_care.mons[1].as_mut().unwrap().steps = 254;
        walk_step(&data, &mut alone);
        assert_eq!((alone.day_care.offspring, day_care_state(&alone)), (0, DAYCARE_ONE_MON));
        assert_eq!(day_care_state(&State::new(&data, 1, 2)), DAYCARE_NO_MONS);
    }

    /// BR-3: the egg cycle counter counts every step, the Day Care empty too, and wraps as a u8; at 255 every egg of the team loses one
    /// cycle and the first with none left hatches (the eggs before it have lost theirs, those after it have not).
    #[test]
    fn the_egg_counter_runs_every_step_and_the_first_empty_egg_hatches() {
        let data = Data::source();
        let mut state = State::new(&data, 7, 2);
        let egg = |state: &mut State, cycles: u8| {
            let mut m: Pokemon = mon(&data, state, "PIDGEY", FEMALE, 7).into_pokemon(&data).unwrap();
            m.is_egg = true;
            m.friendship = cycles;
            state.party.push(m);
        };
        egg(&mut state, 3);
        egg(&mut state, 0);
        egg(&mut state, 5);
        let rattata = mon(&data, &mut state, "RATTATA", FEMALE, 7).into_pokemon(&data).unwrap();
        state.party.insert(0, rattata);
        // 254 steps go by with nothing: the counter reads 254 and no egg has changed.
        for _ in 0..254 {
            assert_eq!(walk_step(&data, &mut state), None);
        }
        assert_eq!(state.day_care.step_counter, 254);
        assert_eq!(state.party.iter().map(|m| m.friendship).collect::<Vec<_>>()[1..], [3, 0, 5]);
        // The 255th: the first egg loses one, the second (none left) hatches, the third is not reached; the Pokemon that is no egg is skipped.
        assert_eq!(walk_step(&data, &mut state), Some(2));
        assert_eq!(state.party.iter().map(|m| m.friendship).collect::<Vec<_>>()[1..], [2, 0, 5]);
        // The 256th wraps the counter to 0, and a cycle is 256 steps from then on.
        assert_eq!(walk_step(&data, &mut state), None);
        assert_eq!(state.day_care.step_counter, 0);
        for _ in 0..254 {
            walk_step(&data, &mut state);
        }
        assert_eq!(walk_step(&data, &mut state), Some(2), "255 on, the next cycle's end");
        assert_eq!(state.party[1].friendship, 1);
    }
}

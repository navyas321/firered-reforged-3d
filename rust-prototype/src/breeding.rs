//! Breeding at Four Island's Day Care (0.22.0, design 0.22.0-breeding-tower-roamers.md part A, BR-1 to BR-10). FireRed's code is the
//! design: src/daycare.c (the compatibility score 1271-1331, TryProduceOrHatchEgg 1138-1183, ShouldEggHatch 1185-1190), the Day Care
//! man's and woman's scripts (data/maps/FourIsland, FourIsland_PokemonDayCare) and data/scripts/day_care.inc run by the script runner
//! as they are; this file is what their specials do.
//!
//! The Day Care keeps TWO Pokemon (`State::day_care`); Route 5's keeps one and never breeds (day_care.rs). An egg is a `Pokemon` with
//! `is_egg`, its remaining egg cycles in `friendship` (BR-2).
use crate::core::{BoxPokemon, Data, DayCareMon, OtId, Pokemon, State};
use crate::day_care::{self, PARTY_SIZE};
use crate::learn;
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

/// constants/abilities.h: the two abilities that halve the steps an egg needs under EGG CYCLES (BR-6, F-44).
const ABILITY_MAGMA_ARMOR: u8 = 40;
const ABILITY_FLAME_BODY: u8 = 49;
/// constants/items.h ITEM_MASTER_BALL: an egg is never in one (the mother's ball is a POKe BALL instead).
const ITEM_MASTER_BALL: u16 = 1;
/// MON_DATA_ABILITY_NUM 2: the hidden ability (HA-15), which no Pokemon of the data has yet.
const HIDDEN_ABILITY: u8 = 2;

/// The ability a team Pokemon has, by FireRed's number: its kind's first or second; 0 for a hidden one (it is none of those).
fn ability_of(data: &Data, mon: &Pokemon) -> u8 {
    match data.kind_row(mon.species, mon.form) {
        Some(row) if mon.ability_num < HIDDEN_ABILITY => row.abilities[usize::from(mon.ability_num)],
        _ => 0,
    }
}

/// How many egg cycle ticks one step makes: one, FireRed's; two under EGG CYCLES (BR-6) with a team Pokemon that is no egg and has
/// FLAME BODY or MAGMA ARMOR, as the later games halve the steps.
fn cycle_ticks(data: &Data, state: &State) -> u8 {
    let fast = state.party.iter().any(|m| !m.is_egg && matches!(ability_of(data, m), ABILITY_MAGMA_ARMOR | ABILITY_FLAME_BODY));
    if state.rules().egg_cycles() && fast { 2 } else { 1 }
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
                    mon.set_friendship(mon.friendship - 1);
                } else {
                    return Some(slot);
                }
            }
        }
    }
    None
}

/// EVOS_PER_MON (pokemon.h): GetEggSpecies works backwards at most this many times.
const EVOS_PER_MON: usize = 5;
/// MAX_MON_MOVES.
const MAX_MON_MOVES: usize = 4;
/// INHERITED_IV_COUNT (daycare.c): the IVs a FireRed egg takes from its parents.
const INHERITED_IV_COUNT: usize = 3;

fn kind(data: &Data, name: &str) -> Result<u16, String> {
    data.ids.get(name).copied().ok_or_else(|| format!("{name} is not in the data"))
}

/// GetEggSpecies (daycare.c 647): the kind an egg of `species` is, found by working backwards through the evolution table up to five
/// times, each time to the FIRST kind (in the table's order, the kind number's) that evolves into the one reached.
pub fn egg_species(data: &Data, species: u16) -> u16 {
    let mut kinds: Vec<u16> = data.species.keys().copied().collect();
    kinds.sort_unstable();
    let mut species = species;
    for _ in 0..EVOS_PER_MON {
        let Some(&from) = kinds.iter().find(|&&j| data.species[&j].evolutions.iter().any(|e| e.2 == species)) else { break };
        species = from;
    }
    species
}

/// What DetermineEggSpeciesAndParentSlots (daycare.c 1023) works out: the egg's kind and form, and the Day Care slots of its mother
/// (`slots[0]`, the DITTO if there is one and the other is male) and its father (`slots[1]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parents {
    pub species: u16,
    pub form: u8,
    pub slots: [usize; 2],
}

pub fn determine_egg_species_and_parent_slots(data: &Data, day_care: &crate::core::DayCare) -> Result<Parents, String> {
    let [Some(first), Some(second)] = &day_care.mons else { return Err("The Day Care does not hold two Pokemon".into()) };
    let mons = [&first.mon, &second.mon];
    let ditto = kind(data, "SPECIES_DITTO")?;
    // Both are looked at, the later one deciding, as the C loop does.
    let mut slots = [0usize, 1];
    for i in 0..2 {
        if mons[i].species == ditto {
            slots = [i ^ 1, i];
        } else if gender_of(data, mons[i].species, mons[i].form, mons[i].personality) == Gender::Female {
            slots = [i, i ^ 1];
        }
    }
    let mut species = egg_species(data, mons[slots[0]].species);
    let form = mons[slots[0]].form;
    // A male egg of a female-only line: the waiting personality's 0x8000 bit (_TriggerPendingDaycareMaleEgg).
    if day_care.offspring & EGG_GENDER_MALE != 0 {
        if species == kind(data, "SPECIES_NIDORAN_F")? {
            species = kind(data, "SPECIES_NIDORAN_M")?;
        }
        if species == kind(data, "SPECIES_ILLUMISE")? {
            species = kind(data, "SPECIES_VOLBEAT")?;
        }
    }
    // DITTO is the mother when the other one is not female.
    if mons[slots[1]].species == ditto && gender_of(data, mons[slots[0]].species, mons[slots[0]].form, mons[slots[0]].personality) != Gender::Female {
        slots.swap(0, 1);
    }
    let form = if form != 0 && data.forms.has(species, form) { form } else { 0 };
    Ok(Parents { species, form, slots })
}

/// AlterEggSpeciesWithIncenseItem (daycare.c 989): a WYNAUT egg needs a LAX INCENSE and an AZURILL egg a SEA INCENSE held by one of the two
/// (slot 0 and slot 1 as FireRed names them), else the kind they come from.
fn alter_with_incense(data: &Data, species: u16, day_care: &crate::core::DayCare) -> Result<u16, String> {
    let held = |i: usize| day_care.mons[i].as_ref().map_or(0, |m| m.mon.held_item);
    let (mother, father) = (held(0), held(1));
    if species == kind(data, "SPECIES_WYNAUT")? {
        let lax = kind(data, "ITEM_LAX_INCENSE")?;
        if mother != lax && father != lax {
            return kind(data, "SPECIES_WOBBUFFET");
        }
    }
    if species == kind(data, "SPECIES_AZURILL")? {
        let sea = kind(data, "ITEM_SEA_INCENSE")?;
        if mother != sea && father != sea {
            return kind(data, "SPECIES_MARILL");
        }
    }
    Ok(species)
}

/// SetInitialEggData (daycare.c 1112): the Pokemon at level 5 with the waiting personality (its low half; the high half drawn now),
/// random IVs and the player as its trainer, the POKe BALL, the kind's egg cycles as its friendship, no place met, and no HP: an egg
/// (BR-2) that cannot battle.
fn set_initial_egg_data(data: &Data, state: &mut State, species: u16, form: u8) -> Result<Pokemon, String> {
    let personality = u32::from(state.day_care.offspring) | (u32::from(state.rng.next16()) << 16);
    let mut egg = Pokemon::create_form(data, &mut state.rng, species, form, EGG_HATCH_LEVEL, 32, Some(personality), OtId::Player, state.trainer_id)?;
    egg.poke_ball = kind(data, "ITEM_POKE_BALL")?;
    egg.set_friendship(field_number(data, species, form, "eggCycles").unwrap_or(20) as u8);
    egg.met_place = None;
    egg.is_egg = true;
    egg.hp = 0;
    Ok(egg)
}

/// CreateEgg (daycare.c 1087-1112) for `giveegg` (SV-9, sevii_story.rs): the Pokemon at level 5 with random IVs and personality, the
/// POKe BALL, the kind's egg cycles as its friendship and the player as its trainer, an egg that cannot battle (BR-2). `setHotSpringsLocation`
/// would name METLOC_SPECIAL_EGG (the hot springs), a place this game's map sections do not have, so no place is met, as the Day Care's eggs have none.
pub fn create_gift_egg(data: &Data, state: &mut State, species: u16) -> Result<Pokemon, String> {
    let mut egg = Pokemon::create(data, &mut state.rng, species, EGG_HATCH_LEVEL, 32, None, OtId::Player, state.trainer_id)?;
    egg.poke_ball = kind(data, "ITEM_POKE_BALL")?;
    egg.set_friendship(field_number(data, species, 0, "eggCycles").unwrap_or(20) as u8);
    egg.met_place = None;
    egg.is_egg = true;
    egg.hp = 0;
    Ok(egg)
}

/// RemoveIVIndexFromList (daycare.c 772), as the C code is written: the entry at the POSITION `selected` is marked and the rest are
/// shifted left, though what is passed is the chosen index's VALUE; once an earlier pick has shifted the list the two differ, and the
/// slots after the shifted ones keep their old values. FireRed's three inherited IVs are chosen this way.
fn remove_iv_index(ivs: &mut [u8; 6], selected: u8) {
    ivs[usize::from(selected)] = 0xFF;
    let temp = *ivs;
    let mut j = 0;
    for &v in &temp {
        if v != 0xFF {
            ivs[j] = v;
            j += 1;
        }
    }
}

/// InheritIVs (daycare.c 791): three stats picked as FireRed picks them, each taking the IV of a parent chosen by a coin (the Day
/// Care's slot 0 or 1, not the mother or father).
fn inherit_ivs(state: &mut State, egg: &mut Pokemon) {
    let mut available = [0u8, 1, 2, 3, 4, 5];
    let mut selected = [0u8; INHERITED_IV_COUNT];
    for (i, pick) in selected.iter_mut().enumerate() {
        *pick = available[usize::from(state.rng.next16()) % (6 - i)];
        remove_iv_index(&mut available, *pick);
    }
    let mut which = [0usize; INHERITED_IV_COUNT];
    for slot in &mut which {
        *slot = usize::from(state.rng.next16() % 2);
    }
    for (&stat, &parent) in selected.iter().zip(&which) {
        if let Some(parent) = &state.day_care.mons[parent] {
            egg.ivs[usize::from(stat)] = parent.mon.ivs[usize::from(stat)];
        }
    }
}

/// The personality's high half moved so that its nature (the personality modulo 25) is `nature`, the low half (gender, the ability's bit, the
/// NIDORAN bit) kept: 65536 is 11 modulo 25, and 16 is 11's inverse, so the high half's remainder is set to `(nature - low) * 16`.
fn force_nature(egg: &mut Pokemon, nature: u32) {
    let (high, low) = (egg.personality >> 16, egg.personality & 0xFFFF);
    let wanted = (nature + 25 - low % 25) % 25 * 16 % 25;
    let mut moved = high - high % 25 + wanted;
    if moved > 0xFFFF {
        moved -= 25;
    }
    egg.personality = moved << 16 | low;
}

/// EGG IVS (BR-6): five distinct stats, each taking the IV of a parent by a coin, as the later games' DESTINY KNOT does.
fn inherit_five_ivs(state: &mut State, egg: &mut Pokemon) {
    let mut left = vec![0usize, 1, 2, 3, 4, 5];
    for _ in 0..5 {
        let stat = left.remove(usize::from(state.rng.next16()) % left.len());
        let parent = usize::from(state.rng.next16() % 2);
        if let Some(parent) = &state.day_care.mons[parent] {
            egg.ivs[stat] = parent.mon.ivs[stat];
        }
    }
}

/// GiveMoveToMon, then DeleteFirstMoveAndGiveMoveToMon when the four places are taken; a move it knows is not given again.
fn give_egg_move(data: &Data, egg: &mut Pokemon, move_id: u16) -> Result<(), String> {
    if egg.moves.contains(&move_id) {
        return Ok(());
    }
    if learn::give_move(data, egg, move_id)?.is_none() {
        learn::give_move_replacing_first(data, egg, move_id)?;
    }
    Ok(())
}

/// BuildEggMoveset (daycare.c 912), in FireRed's order after the level-5 moves it was made with: (1) each move the father knows that is
/// one of the egg moves of the kind, in the father's order (and, under EGG MOVES FROM THE MOTHER, the mother's after them); (2) each move of his that a TM or HM it can learn teaches; (3) each move the
/// father and the mother both know that is on the kind's level-up list, in the father's order. A fifth move pushes the first out.
pub fn build_egg_moveset(data: &Data, egg: &mut Pokemon, father: &BoxPokemon, mother: &BoxPokemon, mother_moves: bool) -> Result<(), String> {
    let egg_moves: &[u16] = data.breeding.egg_moves.get(&egg.species).map(Vec::as_slice).unwrap_or(&[]);
    let level_up: Vec<u16> = data.level_up_moves_of(egg.species, egg.form).iter().map(|&[_, m]| m).filter(|&m| m != 0).collect();
    let father_moves: Vec<u16> = father.moves.iter().copied().take_while(|&m| m != 0).collect();
    for &m in &father_moves {
        if egg_moves.contains(&m) {
            give_egg_move(data, egg, m)?;
        }
    }
    // EGG MOVES FROM THE MOTHER (BR-6): the mother's egg moves pass too, after the father's.
    if mother_moves {
        for &m in mother.moves.iter().take_while(|&&m| m != 0) {
            if egg_moves.contains(&m) {
                give_egg_move(data, egg, m)?;
            }
        }
    }
    for &m in &father_moves {
        for (j, &tm_move) in data.tm_moves.iter().enumerate() {
            if m == tm_move && data.can_learn_tmhm(egg.species, j) {
                give_egg_move(data, egg, m)?;
            }
        }
    }
    let mut shared = Vec::with_capacity(MAX_MON_MOVES);
    for &m in &father_moves {
        for &mm in mother.moves.iter().filter(|&&x| x != 0) {
            if m == mm {
                shared.push(m);
            }
        }
    }
    for m in shared.into_iter().take(MAX_MON_MOVES) {
        if level_up.contains(&m) {
            give_egg_move(data, egg, m)?;
        }
    }
    Ok(())
}

/// _GiveEggFromDaycare (daycare.c 1074): the egg made from the two kept Pokemon and the waiting personality joins the team, and the waiting
/// egg and the step counter are cleared (RemoveEggFromDayCare). The caller has seen to the room in the team.
pub fn give_egg_from_day_care(data: &Data, state: &mut State) -> Result<(), String> {
    if state.party.len() >= PARTY_SIZE {
        return Err("No room in the team for the egg".into());
    }
    let parents = determine_egg_species_and_parent_slots(data, &state.day_care)?;
    let species = alter_with_incense(data, parents.species, &state.day_care)?;
    let rules = state.rules();
    let mut egg = set_initial_egg_data(data, state, species, parents.form)?;
    let kept = |slot: usize| state.day_care.mons[slot].as_ref().map(|m| m.mon.clone()).ok_or("The Day Care lost a Pokemon");
    let (father, mother) = (kept(parents.slots[1])?, kept(parents.slots[0])?);
    // EGG NATURE (BR-6): an EVERSTONE held by a parent passes its nature; two holders, a coin.
    if rules.egg_nature() {
        let everstone = kind(data, "ITEM_EVERSTONE")?;
        let holders: Vec<u32> = state.day_care.mons.iter().flatten().filter(|m| m.mon.held_item == everstone).map(|m| m.mon.personality % 25).collect();
        let nature = match holders.len() {
            0 => None,
            1 => Some(holders[0]),
            _ => Some(holders[usize::from(state.rng.next16() % 2)]),
        };
        if let Some(nature) = nature {
            force_nature(&mut egg, nature);
        }
    }
    // EGG IVS (BR-6): a DESTINY KNOT held by a parent passes five IVs instead of FireRed's three.
    let knot = data.ids.get("ITEM_DESTINY_KNOT").copied();
    if rules.egg_ivs() && knot.is_some_and(|k| state.day_care.mons.iter().flatten().any(|m| m.mon.held_item == k)) {
        inherit_five_ivs(state, &mut egg);
    } else {
        inherit_ivs(state, &mut egg);
    }
    build_egg_moveset(data, &mut egg, &father, &mother, rules.egg_mother_moves())?;
    // The parent a DITTO leaves out: with a DITTO as the "mother" the other parent stands for her in the rules below.
    let ditto = kind(data, "SPECIES_DITTO")?;
    let giver = if mother.species == ditto { &father } else { &mother };
    // EGG BALL (BR-6): the mother's ball; a MASTER BALL is a POKe BALL for an egg.
    if rules.egg_ball() && giver.poke_ball != ITEM_MASTER_BALL {
        egg.poke_ball = giver.poke_ball;
    }
    // EGG ABILITY (BR-6, HA-15): a hidden ability passes 60 times in 100 from her.
    if rules.egg_ability() && giver.ability_num == HIDDEN_ABILITY && state.rng.next16() % 100 < 60 {
        egg.ability_num = HIDDEN_ABILITY;
    }
    state.party.push(egg);
    remove_egg_from_day_care(state);
    Ok(())
}

/// RemoveEggFromDayCare (daycare.c 976): no egg waits and the egg cycles begin again.
pub fn remove_egg_from_day_care(state: &mut State) {
    state.day_care.offspring = 0;
    state.day_care.step_counter = 0;
}

/// StorePokemonInDaycare (daycare.c 425) for the first empty slot of Four Island's Day Care: the Pokemon of team slot `slot` goes in with
/// its PP restored and its steps at 0.
pub fn store(data: &Data, state: &mut State, slot: usize) -> Result<(), String> {
    let at = state.day_care.mons.iter().position(Option::is_none).ok_or("The Day Care is full")?;
    if state.party.get(slot).is_none() {
        return Err(format!("No Pokemon in slot {slot} to leave"));
    }
    let mail = crate::day_care::mail_to_keep(data, state, slot);
    let mut mon = state.party.get(slot).cloned().ok_or_else(|| format!("No Pokemon in slot {slot} to leave"))?;
    mon.restore_pp(data)?;
    state.party.remove(slot);
    state.day_care.mons[at] = Some(DayCareMon { mon: BoxPokemon::from(mon), steps: 0, mail });
    Ok(())
}

/// TakePokemonFromDaycare (daycare.c 546): the Pokemon of Day Care slot `slot` comes back as day_care::take brings Route 5's, and the
/// other one moves up into slot 0 when slot 0 is empty (ShiftDaycareSlots), its steps with it. Returns its kind.
pub fn take(data: &Data, state: &mut State, slot: usize, runnable: &dyn Fn(u16) -> bool) -> Result<u16, String> {
    if state.party.len() >= PARTY_SIZE {
        return Err("No room in the team for the Day Care's Pokemon".into());
    }
    let kept = state.day_care.mons.get_mut(slot).and_then(Option::take).ok_or_else(|| format!("Nothing is left in Day Care slot {slot}"))?;
    let species = day_care::bring_out(data, state, kept, runnable)?;
    if state.day_care.mons[0].is_none() {
        state.day_care.mons[0] = state.day_care.mons[1].take();
    }
    Ok(species)
}

/// The Day Care woman's words on how well the two get along (SetDaycareCompatibilityString, daycare.c 1338): the score's line, with the
/// text FireRed's strings.c has.
pub fn compatibility_line(data: &Data, state: &State) -> String {
    let name = match day_care_score(data, state) {
        PARENTS_MAX_COMPATIBILITY => "gDaycareText_GetAlongVeryWell",
        PARENTS_MED_COMPATIBILITY => "gDaycareText_GetAlong",
        PARENTS_LOW_COMPATIBILITY => "gDaycareText_DontLikeOther",
        _ => "gDaycareText_PlayOther",
    };
    data.text.item_words.get(name).cloned().unwrap_or_default()
}

/// The cycles an egg has left, as the summary words them (pokemon_summary_screen.c PrintEggState): FireRed's four lines by how many are left.
pub fn hatch_line(data: &Data, cycles: u8) -> String {
    let key = match cycles {
        0..=5 => "gText_PokeSum_EggHatch_AlmostReady",
        6..=10 => "gText_PokeSum_EggHatch_Soon",
        11..=40 => "gText_PokeSum_EggHatch_SomeTime",
        _ => "gText_PokeSum_EggHatch_LongTime",
    };
    data.text.item_words.get(key).cloned().unwrap_or_default()
}

/// Where the egg came from, as the summary says it (PrintEggMemo: gText_PokeSum_EggOrigin_DayCare for an egg from the Day Care).
pub fn origin_line(data: &Data) -> String {
    data.text.item_words.get("gText_PokeSum_EggOrigin_DayCare").cloned().unwrap_or_default()
}

/// The level menu's window (sDaycareLevelMenuWindowTemplate: tile 12, 1) and what it answers for EXIT and for B (DAYCARE_EXITED_LEVEL_MENU).
pub const LEVEL_MENU_AT: (u8, u8) = (12, 1);
pub const DAYCARE_EXITED_LEVEL_MENU: u16 = 2;

/// `special ShowDaycareLevelMenu` (daycare.c 1531): a row for each of the two Pokemon, its nickname with its gender sign on the left and
/// "Lv" and the level its steps would make it on the right (GetLevelAfterDaycareSteps), then EXIT; a row answers its place.
pub fn level_menu(data: &Data, state: &State) -> Result<crate::choice_list::ChoiceList, String> {
    use crate::choice_list::{ChoiceList, Row};
    let mut rows = Vec::with_capacity(3);
    for kept in &state.day_care.mons {
        rows.push(match kept {
            Some(kept) => {
                let b = &kept.mon;
                let sign = match gender_of(data, b.species, b.form, b.personality) {
                    Gender::Male => "\u{2642}",
                    Gender::Female => "\u{2640}",
                    Gender::Genderless => "",
                };
                let name = name_of(data, b);
                let level = day_care::level_from_exp(data, b.species, b.form, b.experience.saturating_add(kept.steps))?;
                // A name that already has the sign (NIDORAN) does not get a second.
                let left = if name.contains(sign) { name } else { format!("{name}{sign}") };
                Row { left, right: format!("Lv{level}") }
            }
            None => Row { left: String::new(), right: String::new() },
        });
    }
    let exit = data.text.item_words.get("gOtherText_Exit").cloned().unwrap_or_else(|| "EXIT".into());
    rows.push(Row { left: exit, right: String::new() });
    Ok(ChoiceList::from_rows(rows, 0, Some(DAYCARE_EXITED_LEVEL_MENU), LEVEL_MENU_AT))
}

fn name_of(data: &Data, b: &BoxPokemon) -> String {
    day_care::kept_name(data, b)
}

/// The specials the runner answers itself for Four Island's Day Care (field.rs `VM_SPECIALS`): what each puts in VAR_RESULT (None for a
/// `special` that answers nothing) and in the script's string buffers (gStringVar1 to 3). The room in the team, the chooser and the
/// level menu are the field's (field_screen.rs); the woman's compatibility line is the runner's (field.rs).
pub fn special(name: &str, data: &Data, state: &mut State, strings: &mut [String; 3]) -> Result<Option<u16>, String> {
    let slot = usize::from(state.events.var_get(0x8004)?);
    match name {
        // GetDaycareState (daycare.c 1226).
        "GetDaycareState" => Ok(Some(day_care_state(state))),
        // GetDaycarePokemonCount (daycare.c 1244).
        "GetDaycarePokemonCount" => Ok(Some(count_in_day_care(state))),
        // _GetDaycareMonNicknames (daycare.c 1200): the first one's nickname in gStringVar1 and its trainer's name in gStringVar3, the
        // second one's nickname in gStringVar2; a slot with nobody in it leaves its buffer as it was.
        "GetDaycareMonNicknames" => {
            if let Some(kept) = &state.day_care.mons[0] {
                strings[0] = name_of(data, &kept.mon);
                strings[2] = kept.mon.ot_name.clone().unwrap_or_else(|| state.player_name().to_string());
            }
            if let Some(kept) = &state.day_care.mons[1] {
                strings[1] = name_of(data, &kept.mon);
            }
            Ok(None)
        }
        // StoreSelectedPokemonInDaycare (daycare.c 455): the team slot the chooser left in VAR_0x8004.
        "StoreSelectedPokemonInDaycare" => store(data, state, slot).map(|()| None),
        // GetNumLevelsGainedFromDaycare (daycare.c 606): the levels of the Pokemon in slot VAR_0x8004, its nickname in gStringVar1 and the
        // number in gStringVar2; 0 for an empty slot.
        "GetNumLevelsGainedFromDaycare" => {
            let Some(kept) = state.day_care.mons.get(slot).and_then(Option::as_ref) else { return Ok(Some(0)) };
            let levels = day_care::levels_gained(data, kept)?;
            strings[0] = name_of(data, &kept.mon);
            strings[1] = levels.to_string();
            Ok(Some(u16::from(levels)))
        }
        // GetDaycareCost (daycare.c 594): the cost for the Pokemon in slot VAR_0x8004 in VAR_0x8005 and gStringVar2, its nickname in gStringVar1.
        "GetDaycareCost" => {
            let kept = state.day_care.mons.get(slot).and_then(Option::as_ref).ok_or_else(|| format!("Nothing is left in Day Care slot {slot}"))?;
            let price = day_care::cost(day_care::levels_gained(data, kept)?);
            strings[0] = name_of(data, &kept.mon);
            strings[1] = price.to_string();
            state.events.var_set(0x8005, price as u16)?;
            Ok(None)
        }
        // DaycareMonReceivedMail (daycare.c 1698): no Pokemon holds mail in this game.
        "DaycareMonReceivedMail" => Ok(Some(0)),
        // RejectEggFromDayCare (daycare.c 982).
        "RejectEggFromDayCare" => {
            remove_egg_from_day_care(state);
            Ok(None)
        }
        // GiveEggFromDaycare (daycare.c 1140).
        "GiveEggFromDaycare" => give_egg_from_day_care(data, state).map(|()| None),
        _ => Err(format!("{name} is not a Four Island Day Care special")),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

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
        state.day_care.mons = [Some(DayCareMon { mon: x, steps: 0, mail: None }), Some(DayCareMon { mon: y, steps: 0, mail: None })];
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

    fn species(data: &Data, name: &str) -> u16 {
        data.ids[&format!("SPECIES_{name}")]
    }
    fn mv(data: &Data, name: &str) -> u16 {
        data.ids[&format!("MOVE_{name}")]
    }

    /// BR-4: GetEggSpecies works backwards through the evolutions, up to five times, to the first kind that evolves into the one reached.
    #[test]
    fn the_egg_is_the_first_stage_of_the_line() {
        let data = Data::source();
        for (from, egg) in [
            ("RAICHU", "PICHU"),
            ("PIKACHU", "PICHU"),
            ("PIDGEOT", "PIDGEY"),
            ("VAPOREON", "EEVEE"),
            ("CROBAT", "ZUBAT"),
            ("BLISSEY", "CHANSEY"),
            ("TOGETIC", "TOGEPI"),
            ("HITMONTOP", "TYROGUE"),
            ("SNORLAX", "SNORLAX"),
            ("WOBBUFFET", "WYNAUT"),
            ("AZUMARILL", "AZURILL"),
        ] {
            assert_eq!(egg_species(&data, species(&data, from)), species(&data, egg), "{from}");
        }
    }

    /// BR-4: the mother and the father (DITTO is the mother unless the other one is female, which keeps the female as the mother), the
    /// NIDORAN and ILLUMISE lines' males by the waiting personality's 0x8000 bit, and the incense babies (WYNAUT and AZURILL only).
    #[test]
    fn the_parents_roles_the_male_lines_and_the_incense_babies_are_firereds() {
        let data = Data::source();
        let mut state = State::new(&data, 7, 2);
        let roles = |state: &State| determine_egg_species_and_parent_slots(&data, &state.day_care).unwrap();
        // A female in slot 1: she is the mother; in slot 0 likewise.
        kept(&data, &mut state, ("PIDGEY", MALE, 7), ("PIDGEY", FEMALE, 8));
        assert_eq!((roles(&state).slots, roles(&state).species), ([1, 0], species(&data, "PIDGEY")));
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        assert_eq!(roles(&state).slots, [0, 1]);
        // DITTO with a male: DITTO is the mother, the egg is the male's kind. With a female: she is the mother.
        kept(&data, &mut state, ("DITTO", MALE, 7), ("PIDGEY", MALE, 8));
        assert_eq!((roles(&state).slots, roles(&state).species), ([0, 1], species(&data, "PIDGEY")));
        kept(&data, &mut state, ("PIDGEY", MALE, 7), ("DITTO", MALE, 8));
        assert_eq!((roles(&state).slots, roles(&state).species), ([1, 0], species(&data, "PIDGEY")));
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("DITTO", MALE, 8));
        assert_eq!((roles(&state).slots, roles(&state).species), ([0, 1], species(&data, "PIDGEY")));
        // NIDORAN F's egg is a NIDORAN M with the male bit; ILLUMISE's a VOLBEAT.
        kept(&data, &mut state, ("NIDORAN_F", FEMALE, 7), ("NIDORAN_M", MALE, 8));
        state.day_care.offspring = 0x0123;
        assert_eq!(roles(&state).species, species(&data, "NIDORAN_F"));
        state.day_care.offspring = 0x8123;
        assert_eq!(roles(&state).species, species(&data, "NIDORAN_M"));
        kept(&data, &mut state, ("ILLUMISE", FEMALE, 7), ("VOLBEAT", MALE, 8));
        state.day_care.offspring = 0x0123;
        assert_eq!(roles(&state).species, species(&data, "ILLUMISE"));
        state.day_care.offspring = 0x8123;
        assert_eq!(roles(&state).species, species(&data, "VOLBEAT"));
        // The bit changes nothing for any other line.
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        assert_eq!(roles(&state).species, species(&data, "PIDGEY"));
        // MARILL's egg is an AZURILL only with a SEA INCENSE held by either; WOBBUFFET's a WYNAUT only with a LAX INCENSE.
        let sea = data.ids["ITEM_SEA_INCENSE"];
        let lax = data.ids["ITEM_LAX_INCENSE"];
        kept(&data, &mut state, ("MARILL", FEMALE, 7), ("MARILL", MALE, 8));
        let incense = |state: &State, item: u16| {
            let mut s = state.clone();
            s.day_care.mons[1].as_mut().unwrap().mon.held_item = item;
            let parents = determine_egg_species_and_parent_slots(&data, &s.day_care).unwrap();
            alter_with_incense(&data, parents.species, &s.day_care).unwrap()
        };
        assert_eq!(roles(&state).species, species(&data, "AZURILL"), "the line's first stage before the incense is asked");
        assert_eq!(incense(&state, 0), species(&data, "MARILL"));
        assert_eq!(incense(&state, lax), species(&data, "MARILL"), "the wrong incense");
        assert_eq!(incense(&state, sea), species(&data, "AZURILL"));
        kept(&data, &mut state, ("WOBBUFFET", FEMALE, 7), ("WOBBUFFET", MALE, 8));
        assert_eq!(incense(&state, 0), species(&data, "WOBBUFFET"));
        assert_eq!(incense(&state, lax), species(&data, "WYNAUT"));
        // A kind that is not an incense baby is never changed by one.
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        assert_eq!(incense(&state, sea), species(&data, "PIDGEY"));
    }

    /// BR-4: FireRed's RemoveIVIndexFromList marks the POSITION it is given, though the value of the chosen index is what it gets: once
    /// an earlier pick has shifted the list, a later pick can leave its own stat in the list (and so be picked again).
    #[test]
    fn the_inherited_iv_list_keeps_firereds_literal_quirk() {
        let mut list = [0u8, 1, 2, 3, 4, 5];
        remove_iv_index(&mut list, 2);
        assert_eq!(list, [0, 1, 3, 4, 5, 5]);
        remove_iv_index(&mut list, 3);
        assert_eq!(list, [0, 1, 3, 5, 5, 5], "position 3 (the value 4) went, not the value 3");
    }

    /// BR-4: the egg is made as SetInitialEggData makes it, takes up to three of its parents' IVs, joins the team and clears the waiting egg.
    #[test]
    fn the_egg_is_made_at_level_5_with_the_waiting_personality_and_some_parent_ivs() {
        let data = Data::source();
        let pidgey = species(&data, "PIDGEY");
        let mut most = 0;
        for seed in 0..120u32 {
            let mut state = State::new(&data, seed.wrapping_mul(7919) + 1, 2);
            kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
            for kept in state.day_care.mons.iter_mut().flatten() {
                kept.mon.ivs = [31; 6];
            }
            state.day_care.offspring = 0x1234;
            state.day_care.step_counter = 9;
            give_egg_from_day_care(&data, &mut state).unwrap();
            let egg = state.party.last().unwrap();
            assert_eq!((egg.species, egg.level, egg.is_egg, egg.hp), (pidgey, 5, true, 0));
            assert_eq!(egg.personality & 0xFFFF, 0x1234, "the waiting number is its personality's low half");
            assert_eq!((egg.ot_id, egg.poke_ball, egg.met_place.as_deref()), (state.trainer_id, data.ids["ITEM_POKE_BALL"], None));
            assert_eq!(u32::from(egg.friendship), field_number(&data, pidgey, 0, "eggCycles").unwrap(), "the kind's egg cycles");
            assert_eq!((state.day_care.offspring, state.day_care.step_counter), (0, 0), "no egg waits and the cycles begin again");
            let inherited = egg.ivs.iter().filter(|&&iv| iv == 31).count();
            assert!(inherited >= 1, "at least one stat is a parent's");
            most = most.max(inherited);
        }
        assert!(most >= 3, "three stats come from the parents when the picks are distinct: {most}");
        // No room in the team: refused, and the egg keeps waiting.
        let mut state = State::new(&data, 5, 2);
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        state.day_care.offspring = 0x1234;
        for _ in 0..6 {
            let m = mon(&data, &mut state, "RATTATA", FEMALE, 7).into_pokemon(&data).unwrap();
            state.party.push(m);
        }
        assert!(give_egg_from_day_care(&data, &mut state).is_err());
        assert_eq!(state.day_care.offspring, 0x1234);
    }

    /// BR-4: the egg's moves after the ones it is made with: the father's egg moves, then his TM and HM moves it can learn, then the
    /// moves both parents know that are on its level-up list; a fifth pushes the first out. The mother's own egg moves do not pass.
    #[test]
    fn the_egg_moveset_is_firereds_in_firereds_order() {
        let data = Data::source();
        let mut state = State::new(&data, 7, 2);
        let bulbasaur = species(&data, "BULBASAUR");
        let moves = |names: [&str; 4]| names.map(|n| if n.is_empty() { 0 } else { mv(&data, n) });
        let mut father = mon(&data, &mut state, "BULBASAUR", MALE, 7);
        let mut mother = mon(&data, &mut state, "BULBASAUR", FEMALE, 7);
        father.moves = moves(["CHARM", "TOXIC", "LEECH_SEED", "VINE_WHIP"]);
        mother.moves = moves(["LEECH_SEED", "VINE_WHIP", "SKULL_BASH", ""]);
        let mut egg = Pokemon::create(&data, &mut state.rng, bulbasaur, EGG_HATCH_LEVEL, 32, None, OtId::Player, state.trainer_id).unwrap();
        assert_eq!(egg.moves, moves(["TACKLE", "GROWL", "", ""]));
        build_egg_moveset(&data, &mut egg, &father, &mother, false).unwrap();
        // CHARM (egg move), TOXIC (TM06), then LEECH_SEED and VINE_WHIP (both know them, on the list), each of those pushing one out.
        assert_eq!(egg.moves, moves(["CHARM", "TOXIC", "LEECH_SEED", "VINE_WHIP"]));
        assert!(egg.pp.iter().all(|&pp| pp > 0));
        // The mother's egg move alone does not pass, and what the father knows that is none of the three kinds does not either.
        let mut egg = Pokemon::create(&data, &mut state.rng, bulbasaur, EGG_HATCH_LEVEL, 32, None, OtId::Player, state.trainer_id).unwrap();
        father.moves = moves(["SCRATCH", "", "", ""]);
        mother.moves = moves(["SKULL_BASH", "CHARM", "", ""]);
        build_egg_moveset(&data, &mut egg, &father, &mother, false).unwrap();
        assert_eq!(egg.moves, moves(["TACKLE", "GROWL", "", ""]));
        // Under EGG MOVES FROM THE MOTHER (BR-6) her egg move passes: SKULL_BASH and CHARM, in her order.
        let mut egg = Pokemon::create(&data, &mut state.rng, bulbasaur, EGG_HATCH_LEVEL, 32, None, OtId::Player, state.trainer_id).unwrap();
        build_egg_moveset(&data, &mut egg, &father, &mother, true).unwrap();
        assert_eq!(egg.moves, moves(["TACKLE", "GROWL", "SKULL_BASH", "CHARM"]));
    }

    /// BR-1: Four Island's Day Care keeps two: the first empty slot takes the Pokemon (PP restored, steps 0); taking the first back moves the
    /// second up with its steps; the woman's and the man's specials answer from them.
    #[test]
    fn two_go_in_the_first_empty_slots_and_the_second_moves_up_when_the_first_is_taken() {
        let data = Data::source();
        let mut state = State::new(&data, 7, 2);
        for kind in ["PIDGEY", "RATTATA", "SPEAROW"] {
            let m = mon(&data, &mut state, kind, FEMALE, 7).into_pokemon(&data).unwrap();
            state.party.push(m);
        }
        let mut strings: [String; 3] = Default::default();
        assert_eq!(special("GetDaycareState", &data, &mut state, &mut strings).unwrap(), Some(DAYCARE_NO_MONS));
        store(&data, &mut state, 0).unwrap();
        assert_eq!(special("GetDaycareState", &data, &mut state, &mut strings).unwrap(), Some(DAYCARE_ONE_MON));
        // The chooser leaves the team slot in VAR_0x8004.
        state.events.var_set(0x8004, 1).unwrap();
        special("StoreSelectedPokemonInDaycare", &data, &mut state, &mut strings).unwrap();
        assert_eq!(special("GetDaycareState", &data, &mut state, &mut strings).unwrap(), Some(DAYCARE_TWO_MONS));
        assert_eq!(state.party.len(), 1);
        assert!(store(&data, &mut state, 0).is_err(), "the Day Care is full");
        special("GetDaycareMonNicknames", &data, &mut state, &mut strings).unwrap();
        assert_eq!((strings[0].as_str(), strings[1].as_str()), ("PIDGEY", "SPEAROW"));
        assert_eq!(strings[2], state.player_name());
        // Steps are walked, then the first is taken: it comes back grown, the second is in slot 0 with its steps.
        for kept in state.day_care.mons.iter_mut().flatten() {
            kept.steps = 100;
        }
        state.day_care.mons[1].as_mut().unwrap().steps = 250;
        state.events.var_set(0x8004, 0).unwrap();
        special("GetDaycareCost", &data, &mut state, &mut strings).unwrap();
        let levels = day_care::levels_gained(&data, state.day_care.mons[0].as_ref().unwrap()).unwrap();
        assert_eq!(state.events.var_get(0x8005).unwrap(), day_care::cost(levels) as u16);
        let came = take(&data, &mut state, 0, &|_| true).unwrap();
        assert_eq!(came, species(&data, "PIDGEY"));
        assert_eq!(state.party.last().unwrap().species, came);
        assert!(state.day_care.mons[1].is_none());
        let moved = state.day_care.mons[0].as_ref().unwrap();
        assert_eq!((moved.mon.species, moved.steps), (species(&data, "SPEAROW"), 250));
        assert_eq!(special("GetDaycareState", &data, &mut state, &mut strings).unwrap(), Some(DAYCARE_ONE_MON));
        // Slot 1 taken with slot 0 still held: nothing shifts.
        store(&data, &mut state, 0).unwrap();
        take(&data, &mut state, 1, &|_| true).unwrap();
        assert!(state.day_care.mons[0].is_some() && state.day_care.mons[1].is_none());
        // The level menu: both rows and EXIT, answering 2 for EXIT and B.
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("SPEAROW", MALE, 8));
        let menu = level_menu(&data, &state).unwrap();
        assert_eq!(menu.rows.len(), 3);
        assert!(menu.rows[0].left.starts_with("PIDGEY") && menu.rows[1].left.starts_with("SPEAROW") && menu.rows[0].right.starts_with("Lv"));
    }

    /// The woman's words on how well they get along: the line of the pair's score.
    #[test]
    fn the_womans_line_is_the_scores() {
        let data = Data::source();
        let mut state = State::new(&data, 7, 2);
        let line = |state: &State| compatibility_line(&data, state);
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        assert_eq!(line(&state), data.text.item_words["gDaycareText_GetAlongVeryWell"]);
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 7));
        assert_eq!(line(&state), data.text.item_words["gDaycareText_GetAlong"]);
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("SPEAROW", MALE, 7));
        assert_eq!(line(&state), data.text.item_words["gDaycareText_DontLikeOther"]);
        kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("RATTATA", MALE, 7));
        assert_eq!(line(&state), data.text.item_words["gDaycareText_PlayOther"]);
    }

    /// Eggs of a PIDGEY pair made under `rules`, `count` times over spread seeds, after `setup` has changed the Day Care.
    fn eggs(data: &Data, rules: crate::core::Rules, count: u32, setup: impl Fn(&mut State)) -> Vec<(Pokemon, State)> {
        (0..count)
            .map(|seed| {
                let mut state = State::new(data, seed.wrapping_mul(2_654_435_761).wrapping_add(17), 2);
                state.rules = Some(rules);
                kept(data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
                state.day_care.offspring = 0x0777;
                setup(&mut state);
                give_egg_from_day_care(data, &mut state).unwrap();
                let egg = state.party.last().unwrap().clone();
                (egg, state)
            })
            .collect()
    }

    /// BR-6: forcing a nature sets the personality modulo 25 and keeps the low half (gender, the ability's bit, the NIDORAN bit).
    #[test]
    fn a_forced_nature_keeps_the_personalitys_low_half() {
        let data = Data::source();
        let mut state = State::new(&data, 3, 2);
        let mut egg: Pokemon = mon(&data, &mut state, "PIDGEY", FEMALE, 7).into_pokemon(&data).unwrap();
        for high in [0u32, 1, 24, 25, 12_345, 54_321, 65_510, 65_535] {
            for low in [0u32, 1, 0x00FF, 0x1234, 0xFFFF] {
                for nature in 0..25 {
                    egg.personality = high << 16 | low;
                    force_nature(&mut egg, nature);
                    assert_eq!((egg.personality % 25, egg.personality & 0xFFFF), (nature, low), "high {high}, low {low:#x}, nature {nature}");
                }
            }
        }
    }

    /// BR-5, BR-6: an EVERSTONE passes its holder's nature under EGG NATURE (one holder always, two a coin), and is only an item under
    /// FireRed's rules, where the nature is random.
    #[test]
    pub(crate) fn an_everstone_passes_its_nature_only_under_the_egg_nature_row() {
        use crate::core::Rules;
        let data = Data::source();
        let everstone = data.ids["ITEM_EVERSTONE"];
        let father_nature = (0x1234_0000u32 | MALE) % 25;
        let mother_nature = (0x1234_0000u32 | FEMALE) % 25;
        assert_ne!(father_nature, mother_nature, "the test's two parents have different natures");
        let father_holds = |s: &mut State| s.day_care.mons[1].as_mut().unwrap().mon.held_item = everstone;
        let natures = |rules: Rules, setup: &dyn Fn(&mut State)| eggs(&data, rules, 60, setup).iter().map(|(e, _)| e.personality % 25).collect::<Vec<_>>();
        assert!(natures(Rules::modern(), &father_holds).iter().all(|&n| n == father_nature), "one holder: always his nature");
        let both = natures(Rules::modern(), &|s| {
            father_holds(s);
            s.day_care.mons[0].as_mut().unwrap().mon.held_item = everstone;
        });
        assert!(both.iter().all(|&n| n == father_nature || n == mother_nature) && both.contains(&father_nature) && both.contains(&mother_nature), "two holders: a coin");
        let firered = natures(Rules::firered(), &father_holds);
        assert!(firered.iter().any(|&n| n != father_nature), "FireRed's rules: the egg's nature is random");
        let none = natures(Rules::modern(), &|_| {});
        assert!(none.iter().any(|&n| n != father_nature && n != mother_nature), "no holder: random");
        // The egg is still the waiting personality's low half, whatever the nature.
        assert!(eggs(&data, Rules::modern(), 20, father_holds).iter().all(|(e, _)| e.personality & 0xFFFF == 0x0777));
    }

    /// BR-6: a DESTINY KNOT passes five IVs under EGG IVS; FireRed's rules pass three whoever holds it.
    #[test]
    pub(crate) fn a_destiny_knot_passes_five_ivs_only_under_the_egg_ivs_row() {
        use crate::core::Rules;
        let mut data = Data::source();
        let knot = 60_000;
        data.ids.insert("ITEM_DESTINY_KNOT".into(), knot);
        let setup = |s: &mut State| {
            s.day_care.mons[0].as_mut().unwrap().mon.ivs = [31; 6];
            s.day_care.mons[1].as_mut().unwrap().mon.ivs = [0; 6];
            s.day_care.mons[0].as_mut().unwrap().mon.held_item = knot;
        };
        let parental = |rules: Rules| eggs(&data, rules, 80, setup).iter().map(|(e, _)| e.ivs.iter().filter(|&&iv| iv == 0 || iv == 31).count()).collect::<Vec<_>>();
        assert!(parental(Rules::modern()).iter().all(|&n| n >= 5), "five of the six come from a parent");
        assert!(parental(Rules::firered()).iter().any(|&n| n < 5), "FireRed's rules: three at most");
        assert!(eggs(&data, Rules::firered(), 80, setup).iter().all(|(e, _)| e.ivs.iter().filter(|&&iv| iv == 0 || iv == 31).count() >= 1));
    }

    /// BR-6: the mother's ball under EGG BALL (the other parent's when she is a DITTO; a MASTER BALL is a POKe BALL); always a POKe BALL under
    /// FireRed's rules.
    #[test]
    pub(crate) fn the_egg_is_in_the_mothers_ball_only_under_the_egg_ball_row() {
        use crate::core::Rules;
        let data = Data::source();
        let (poke, great, master) = (data.ids["ITEM_POKE_BALL"], data.ids["ITEM_GREAT_BALL"], data.ids["ITEM_MASTER_BALL"]);
        let balls = |rules: Rules, mother: u16, father: u16| {
            eggs(&data, rules, 1, |s| {
                s.day_care.mons[0].as_mut().unwrap().mon.poke_ball = mother;
                s.day_care.mons[1].as_mut().unwrap().mon.poke_ball = father;
            })[0]
                .0
                .poke_ball
        };
        assert_eq!(balls(Rules::modern(), great, poke), great);
        assert_eq!(balls(Rules::modern(), master, great), poke, "a MASTER BALL becomes a POKe BALL");
        assert_eq!(balls(Rules::firered(), great, great), poke, "FireRed: always a POKe BALL");
        // With a DITTO as the mother the other parent's ball is the egg's.
        let mut state = State::new(&data, 5, 2);
        state.rules = Some(Rules::modern());
        kept(&data, &mut state, ("DITTO", MALE, 7), ("PIDGEY", MALE, 8));
        state.day_care.offspring = 0x0777;
        state.day_care.mons[0].as_mut().unwrap().mon.poke_ball = great;
        state.day_care.mons[1].as_mut().unwrap().mon.poke_ball = data.ids["ITEM_ULTRA_BALL"];
        give_egg_from_day_care(&data, &mut state).unwrap();
        assert_eq!(state.party.last().unwrap().poke_ball, data.ids["ITEM_ULTRA_BALL"]);
    }

    /// BR-6: a FLAME BODY or MAGMA ARMOR in the team halves the steps an egg needs under EGG CYCLES (the counter ticks twice a step); an
    /// egg in the team with it does not count; FireRed's rules give no such help.
    #[test]
    pub(crate) fn a_flame_body_halves_the_egg_cycle_only_under_the_egg_cycles_row() {
        use crate::core::Rules;
        let data = Data::source();
        let run = |rules: Rules, steps: usize| {
            let mut state = State::new(&data, 7, 2);
            state.rules = Some(rules);
            let magmar = mon(&data, &mut state, "MAGMAR", FEMALE, 7).into_pokemon(&data).unwrap();
            state.party.push(magmar);
            let mut egg: Pokemon = mon(&data, &mut state, "PIDGEY", FEMALE, 7).into_pokemon(&data).unwrap();
            egg.is_egg = true;
            egg.friendship = 3;
            state.party.push(egg);
            for _ in 0..steps {
                walk_step(&data, &mut state);
            }
            state.party[1].friendship
        };
        assert_eq!((run(Rules::modern(), 127), run(Rules::modern(), 128), run(Rules::modern(), 255)), (3, 2, 2));
        assert_eq!((run(Rules::firered(), 128), run(Rules::firered(), 255)), (3, 2), "FireRed: 255 steps");
        // An egg that has the ability does not count, and no ability at all is a plain cycle.
        let mut state = State::new(&data, 7, 2);
        state.rules = Some(Rules::modern());
        let mut magmar_egg: Pokemon = mon(&data, &mut state, "MAGMAR", FEMALE, 7).into_pokemon(&data).unwrap();
        magmar_egg.is_egg = true;
        magmar_egg.friendship = 3;
        state.party.push(magmar_egg);
        for _ in 0..128 {
            walk_step(&data, &mut state);
        }
        assert_eq!(state.party[0].friendship, 3);
    }

    /// BR-6, the rules' EGG MOVES FROM THE MOTHER row: the egg's moves are made by `build_egg_moveset` with the row's own value for each preset; the mother's
    /// egg move (SKULL BASH, CHARM) passes only under Modern's.
    pub(crate) fn the_mothers_egg_moves_pass_only_under_the_egg_moves_from_the_mother_row() {
        use crate::core::Rules;
        let data = Data::source();
        let mut state = State::new(&data, 7, 2);
        let bulbasaur = species(&data, "BULBASAUR");
        let moves = |names: [&str; 4]| names.map(|n| if n.is_empty() { 0 } else { mv(&data, n) });
        let mut father = mon(&data, &mut state, "BULBASAUR", MALE, 7);
        let mut mother = mon(&data, &mut state, "BULBASAUR", FEMALE, 7);
        father.moves = moves(["SCRATCH", "", "", ""]);
        mother.moves = moves(["SKULL_BASH", "CHARM", "", ""]);
        for (rules, want) in [(Rules::firered(), ["TACKLE", "GROWL", "", ""]), (Rules::modern(), ["TACKLE", "GROWL", "SKULL_BASH", "CHARM"])] {
            let mut egg = Pokemon::create(&data, &mut state.rng, bulbasaur, EGG_HATCH_LEVEL, 32, None, OtId::Player, state.trainer_id).unwrap();
            build_egg_moveset(&data, &mut egg, &father, &mother, rules.egg_mother_moves()).unwrap();
            assert_eq!(egg.moves, moves(want), "egg_mother_moves {}", rules.egg_mother_moves());
        }
    }

    /// BR-6, the rules' EGG ABILITY row: a mother with a hidden ability passes it on 60 times in 100 under Modern's rules and never under FireRed's; with
    /// no hidden ability in the Day Care it is never passed under either.
    pub(crate) fn a_hidden_ability_passes_only_under_the_egg_ability_row() {
        use crate::core::Rules;
        let data = Data::source();
        let make = |rules: Rules, mother_hidden: bool| {
            eggs(&data, rules, 200, |s| {
                if mother_hidden {
                    s.day_care.mons[0].as_mut().unwrap().mon.ability_num = HIDDEN_ABILITY;
                }
            })
        };
        let firered = make(Rules::firered(), true);
        assert!(firered.iter().all(|(e, _)| e.ability_num != HIDDEN_ABILITY), "FireRed: never");
        let plain = make(Rules::modern(), false);
        assert!(plain.iter().all(|(e, _)| e.ability_num != HIDDEN_ABILITY), "no hidden ability in the Day Care: never");
        // Modern draws once more than FireRed's at the end of the egg (breeding.rs: `next16() % 100 < 60`), so the draw an egg's seed gave Modern is the next one of
        // FireRed's rng after the same egg: each of the 200 eggs holds the hidden ability exactly when that draw is under 60.
        for (i, ((modern, _), (_, fr_state))) in make(Rules::modern(), true).iter().zip(&firered).enumerate() {
            let mut rng = fr_state.rng.clone();
            let draw = rng.next16() % 100;
            assert_eq!(modern.ability_num == HIDDEN_ABILITY, draw < 60, "egg {i}: the draw was {draw}");
        }
    }

    /// BR-9: FireRed's four lines by cycles left (the egg summary's whole text: the lines are the egg's vigor).
    #[test]
    fn the_egg_s_state_is_worded_by_its_cycles() {
        let data = Data::source();
        let line = |n: u8| hatch_line(&data, n);
        assert_eq!(line(0), line(5));
        assert_eq!(line(6), line(10));
        assert_eq!(line(11), line(40));
        assert_eq!(line(41), line(255));
        let all = [line(5), line(10), line(40), line(41)];
        assert!(all.iter().all(|l| !l.is_empty()) && all.iter().collect::<std::collections::HashSet<_>>().len() == 4, "{all:?}");
        assert!(!origin_line(&data).is_empty());
    }

    /// Runs one of FireRed's own scripts through the script runner, as the field does for what it answers itself: every question is
    /// YES, `special EggHatch` makes the hatched Pokemon of the egg in VAR_0x8004's slot (hatch.rs, the scene aside), any other
    /// special answers 0. Returns how many texts the script showed.
    fn run_script(data: &Data, state: &mut State, label: &str) -> usize {
        use crate::field::{Data as Field, Host, Step, Vm};
        let field = Field::source();
        let mut vm = Vm::start(&field, label).unwrap_or_else(|e| panic!("{label}: {e}"));
        let mut texts = 0;
        for _ in 0..4096 {
            match vm.run(&field, data, state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                Step::End => return texts,
                Step::Host(Host::Message(_)) => texts += 1,
                Step::Host(Host::Choice(_)) => state.events.var_set(0x800D, 1).map(drop).unwrap(),
                Step::Host(Host::Special { name, destination }) if name == "EggHatch" => {
                    let slot = usize::from(state.events.var_get(0x8004).unwrap());
                    crate::hatch::hatch(data, state, slot).unwrap();
                    let _ = destination;
                }
                Step::Host(Host::Special { destination, .. }) => state.events.var_set(destination.unwrap_or(0x800D), 0).map(drop).unwrap(),
                _ => {}
            }
        }
        panic!("{label} did not end")
    }

    /// BR-10: the whole path, FireRed's own scripts and the steps walked. Two PIDGEY in, the steps walked until the egg is waiting, the
    /// man's script hands it over (the party grows by an egg, the flag and the waiting number go), the steps walked until it hatches, the
    /// hatch script makes the level 5 PIDGEY with its parents' IVs. Under each preset's rules.
    #[test]
    fn two_pokemon_in_an_egg_out_and_a_hatch_through_the_real_scripts() {
        use crate::core::Rules;
        let data = Data::source();
        for rules in [Rules::firered(), Rules::modern()] {
            let mut state = State::new(&data, 4242, 2);
            state.rules = Some(rules);
            kept(&data, &mut state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
            for kept in state.day_care.mons.iter_mut().flatten() {
                kept.mon.ivs = [31; 6];
            }
            let party = state.party.len();
            // Walk until the roll makes an egg (a compatible pair of one kind: 50 in a hundred at every 256th step).
            let mut steps = 0u32;
            while state.day_care.offspring == 0 {
                assert_eq!(walk_step(&data, &mut state), None);
                steps += 1;
                assert!(steps < 256 * 400, "no egg after {steps} steps");
            }
            assert!(state.events.flag_get(FLAG_PENDING_DAYCARE_EGG) && day_care_state(&state) == DAYCARE_EGG_WAITING);
            // The man hands it over.
            assert!(run_script(&data, &mut state, "FourIsland_EventScript_DaycareMan") > 0);
            assert_eq!(state.party.len(), party + 1);
            let egg = state.party.last().unwrap();
            assert!(egg.is_egg && egg.hp == 0 && egg.level == 5 && egg.species == data.ids["SPECIES_PIDGEY"] && egg.friendship > 0);
            assert_eq!((state.day_care.offspring, state.events.flag_get(FLAG_PENDING_DAYCARE_EGG)), (0, false));
            // The player walks the egg's cycles (255 steps each); on the last the hatch script starts.
            let slot = state.party.len() - 1;
            let mut hatching = None;
            for _ in 0..(255 * 260) {
                if let Some(s) = walk_step(&data, &mut state) {
                    hatching = Some(s);
                    break;
                }
            }
            assert_eq!(hatching, Some(slot), "the egg hatches");
            state.events.var_set(0x8004, slot as u16).unwrap();
            assert!(run_script(&data, &mut state, "EventScript_EggHatch") > 0);
            let mon = &state.party[slot];
            assert!(!mon.is_egg && mon.level == 5 && mon.friendship == 120 && mon.hp == mon.stats[0] && mon.hp > 0);
            assert!(mon.ivs.iter().filter(|&&iv| iv == 31).count() >= 3, "three IVs come from the parents: {:?}", mon.ivs);
            assert_eq!(state.hatched_eggs, 1);
            assert!(state.pokedex.caught(data.ids["SPECIES_PIDGEY"]));
        }
    }

    /// Runs one of FireRed's own scripts and gives back what it said, in order, and the object commands it gave (`setobjectxyperm` and the
    /// like): each question is answered from `answers` in turn (1 YES, 0 NO; YES when they run out), `special EggHatch` makes the hatched
    /// Pokemon as `run_script` does, any other special answers 0.
    fn play_script(data: &Data, state: &mut State, label: &str, answers: &[u16]) -> (Vec<String>, Vec<(String, Vec<u16>)>) {
        use crate::field::{Data as Field, Host, Step, Vm};
        let field = Field::source();
        let mut vm = Vm::start(&field, label).unwrap_or_else(|e| panic!("{label}: {e}"));
        let (mut said, mut objects, mut answered) = (Vec::new(), Vec::new(), 0);
        for _ in 0..4096 {
            match vm.run(&field, data, state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                Step::End => return (said, objects),
                Step::Host(Host::Message(at)) => said.push(field.text(at).unwrap().replace('\n', " ").trim_end_matches('$').to_string()),
                Step::Host(Host::Object { command, values, .. }) => objects.push((command, values)),
                Step::Host(Host::Choice(_)) => {
                    let yes = answers.get(answered).copied().unwrap_or(1);
                    answered += 1;
                    state.events.var_set(0x800D, yes).unwrap();
                }
                Step::Host(Host::Special { name, destination }) if name == "EggHatch" => {
                    let slot = usize::from(state.events.var_get(0x8004).unwrap());
                    crate::hatch::hatch(data, state, slot).unwrap();
                    let _ = destination;
                }
                Step::Host(Host::Special { destination, .. }) => state.events.var_set(destination.unwrap_or(0x800D), 0).map(drop).unwrap(),
                _ => {}
            }
        }
        panic!("{label} did not end")
    }

    /// An egg waits at the Day Care: the number and the flag, as the roll leaves them.
    fn egg_waits(data: &Data, state: &mut State) {
        kept(data, state, ("PIDGEY", FEMALE, 7), ("PIDGEY", MALE, 8));
        state.day_care.offspring = 1234;
        state.events.flag_set(FLAG_PENDING_DAYCARE_EGG);
    }

    /// The man's three ways out (FourIsland scripts.inc 70-115): YES takes the egg into a free place (his words, the fanfare, "Take good
    /// care of it"), YES with six in the team is "You have no room for it" and the egg stays waiting, and NO twice is "Well then, I'll keep
    /// it" and the egg goes (RejectEggFromDayCare, the flag).
    #[test]
    fn the_man_hands_the_egg_over_only_with_a_place_and_keeps_it_when_refused_twice() {
        let data = Data::source();
        let mut state = State::new(&data, 77, 2);
        egg_waits(&data, &mut state);
        let party = state.party.len();
        let (said, _) = play_script(&data, &mut state, "FourIsland_EventScript_DaycareMan", &[1]);
        assert!(said.first().is_some_and(|l| l.starts_with("Ah, it's you!")), "{said:?}");
        assert!(said.iter().any(|l| l.contains("Take good care")), "{said:?}");
        assert_eq!(state.party.len(), party + 1);
        assert!(state.party.last().unwrap().is_egg);
        assert_eq!((state.day_care.offspring, state.events.flag_get(FLAG_PENDING_DAYCARE_EGG)), (0, false));
        // Six in the team: no room, nothing taken, the egg still waits.
        let mut full = State::new(&data, 78, 2);
        egg_waits(&data, &mut full);
        while full.party.len() < 6 {
            let m: Pokemon = mon(&data, &mut full, "PIDGEY", FEMALE, 7).into_pokemon(&data).unwrap();
            full.party.push(m);
        }
        let (said, _) = play_script(&data, &mut full, "FourIsland_EventScript_DaycareMan", &[1]);
        assert!(said.iter().any(|l| l.starts_with("You have no room for it")), "{said:?}");
        assert_eq!(full.party.len(), 6);
        assert!(full.party.iter().all(|m| !m.is_egg));
        assert_ne!(full.day_care.offspring, 0);
        assert!(full.events.flag_get(FLAG_PENDING_DAYCARE_EGG));
        // NO, and NO again: he keeps it.
        let mut refused = State::new(&data, 79, 2);
        egg_waits(&data, &mut refused);
        let party = refused.party.len();
        let (said, _) = play_script(&data, &mut refused, "FourIsland_EventScript_DaycareMan", &[0, 0]);
        assert!(said.iter().any(|l| l.starts_with("Well then, I'll keep it")), "{said:?}");
        assert_eq!(refused.party.len(), party);
        assert_eq!((refused.day_care.offspring, refused.events.flag_get(FLAG_PENDING_DAYCARE_EGG)), (0, false));
    }

    /// The man steps out when an egg waits (FourIsland_EventScript_TrySetDayCareManPos: `setobjectxyperm` to 16, 14 only with the flag), and
    /// stays in his house's door otherwise.
    #[test]
    fn the_man_steps_out_only_when_an_egg_waits() {
        let data = Data::source();
        let mut state = State::new(&data, 80, 2);
        let (_, none) = play_script(&data, &mut state, "FourIsland_EventScript_TrySetDayCareManPos", &[]);
        assert!(none.iter().all(|(c, _)| !c.contains("setobjectxyperm")), "{none:?}");
        state.events.flag_set(FLAG_PENDING_DAYCARE_EGG);
        let (_, out) = play_script(&data, &mut state, "FourIsland_EventScript_TrySetDayCareManPos", &[]);
        let placed = out.iter().find(|(c, _)| c.contains("setobjectxyperm")).unwrap_or_else(|| panic!("{out:?}"));
        assert_eq!(placed.1, vec![16, 14], "{placed:?}");
    }

    /// The Water Labyrinth's man gives the TOGEPI egg (giveegg, the flag, his words); it is an egg of level 5 that hatches through the same
    /// hatch script as the Day Care's, into a TOGEPI of level 5 and 120 friendship that the Pokedex has as caught; and a full team gets no egg.
    #[test]
    fn the_togepi_egg_is_given_into_a_free_place_and_hatches_like_any_other() {
        let data = Data::source();
        let togepi = data.ids["SPECIES_TOGEPI"];
        let mut state = State::new(&data, 81, 2);
        let party = state.party.len();
        play_script(&data, &mut state, "FiveIsland_WaterLabyrinth_EventScript_TryGiveEgg", &[]);
        assert_eq!(state.party.len(), party + 1);
        let egg = state.party.last().unwrap();
        assert!(egg.is_egg && egg.species == togepi && egg.level == 5, "{egg:?}");
        // Walk its cycles; on the last the hatch script starts, and it hatches.
        let slot = state.party.len() - 1;
        let mut hatching = None;
        for _ in 0..(255 * 260) {
            if let Some(s) = walk_step(&data, &mut state) {
                hatching = Some(s);
                break;
            }
        }
        assert_eq!(hatching, Some(slot));
        state.events.var_set(0x8004, slot as u16).unwrap();
        let (said, _) = play_script(&data, &mut state, "EventScript_EggHatch", &[]);
        assert_eq!(said.first().map(String::as_str), Some("Huh?"), "{said:?}");
        let mon = &state.party[slot];
        assert!(!mon.is_egg && mon.species == togepi && mon.level == 5 && mon.friendship == 120 && mon.hp == mon.stats[0], "{mon:?}");
        assert!(state.pokedex.caught(togepi));
        // Six in the team: the man gives nothing.
        let mut full = State::new(&data, 82, 2);
        while full.party.len() < 6 {
            let m: Pokemon = self::mon(&data, &mut full, "PIDGEY", FEMALE, 7).into_pokemon(&data).unwrap();
            full.party.push(m);
        }
        let (said, _) = play_script(&data, &mut full, "FiveIsland_WaterLabyrinth_EventScript_TryGiveEgg", &[]);
        assert_eq!(full.party.len(), 6);
        assert!(full.party.iter().all(|m| !m.is_egg), "{said:?}");
    }
}

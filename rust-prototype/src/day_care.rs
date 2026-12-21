//! The Route 5 Day Care and the Move Deleter: FireRed's own services (0.17.0). FireRed's code is the design:
//! src/daycare.c (StorePokemonInDaycare 425, ApplyDaycareExperience 478, TakeSelectedPokemonFromDaycare 508, the level and cost
//! rules 551-594, the Route 5 specials 1563-1591, ShouldEggHatch's step 1185-1190), data/scripts/day_care.inc (the man's script)
//! and src/party_menu_specials.c (the Move Deleter's specials 44-107), run by the scripts as they are.
//!
//! ONE Pokemon is left at Route 5, and gains one point of experience for every step the player walks. Taking it back asks 100
//! plus 100 for every level it gained, and teaches the moves of the levels it passed as FireRed does (a fifth move pushes the
//! first one out, with no question). What is left out of FireRed's code, and why:
//! - eggs: FireRed's Day Care at Four Island makes and hatches them (breeding.rs); Route 5's never does, so its man's one Pokemon
//!   is all this file keeps. Every "is it an egg" question the scripts ask reads the Pokemon's `is_egg` (BR-2);
//! - mail: FireRed's daycare mon keeps the mail a Pokemon holds (`DaycareMon.mail`, mail.rs): it is left in the Day Care and given back.
use crate::core::{BoxPokemon, Data, DayCareMon, Pokemon, State};
use crate::learn;

/// MAX_LEVEL (global.h).
const MAX_LEVEL: u8 = 100;
/// PARTY_SIZE (global.h).
pub const PARTY_SIZE: usize = 6;
/// MAX_MON_MOVES (global.h): the Move Deleter's answer for "no move chosen" (`goto_if_eq VAR_0x8005, MAX_MON_MOVES`).
pub const MAX_MON_MOVES: u16 = 4;

/// GetLevelFromBoxMonExp (pokemon.c 2196): the level an experience total is, from the kind's growth table.
pub fn level_from_exp(data: &Data, species: u16, form: u8, exp: u32) -> Result<u8, String> {
    let info = data.kind_row(species, form).ok_or("Unsupported species")?;
    let table = &data.experience[info.growth];
    Ok((1..=usize::from(MAX_LEVEL)).take_while(|&n| table[n] <= exp).last().unwrap_or(0) as u8)
}

/// GetNumLevelsGainedFromSteps (daycare.c 560): the level its experience and the steps make, less the level it went in at.
pub fn levels_gained(data: &Data, kept: &DayCareMon) -> Result<u8, String> {
    let (mon, exp) = (&kept.mon, kept.mon.experience);
    let before = level_from_exp(data, mon.species, mon.form, exp)?;
    let after = level_from_exp(data, mon.species, mon.form, exp.saturating_add(kept.steps))?;
    Ok(after.saturating_sub(before))
}

/// GetDaycareCostForSelectedMon (daycare.c 578): 100, and 100 more for every level gained.
pub fn cost(levels: u8) -> u32 {
    100 + 100 * u32::from(levels)
}

/// ShouldEggHatch's first line (daycare.c 1187): every step the player walks adds one to the Route 5 Day Care Pokemon's steps.
pub fn walk_step(state: &mut State) {
    if let Some(kept) = &mut state.route5_day_care {
        kept.steps = kept.steps.saturating_add(1);
    }
}

fn mon_name(data: &Data, m: &Pokemon) -> String {
    m.nickname.clone().unwrap_or_else(|| data.species_label(m.species))
}

pub(crate) fn kept_name(data: &Data, b: &BoxPokemon) -> String {
    b.nickname.clone().unwrap_or_else(|| data.species_label(b.species))
}

/// StorePokemonInDaycare's mail (daycare.c 427-438): a Pokemon holding a MAIL leaves it in the Day Care's own slot (the message copied, then TakeMailFromMon:
/// the Pokemon holds nothing, the mail's slot is free); it comes back with the Pokemon (`bring_out`).
pub(crate) fn mail_to_keep(data: &Data, state: &mut State, slot: usize) -> Option<crate::mail::Mail> {
    if !crate::mail::mon_has_mail(data, state, slot) {
        return None;
    }
    let mail = crate::mail::at(state, usize::from(state.party[slot].mail?));
    crate::mail::take_mail_from_mon(data, state, slot);
    Some(mail)
}

/// StorePokemonInDaycare (daycare.c 425) for the Route 5 slot (PutMonInRoute5Daycare): the Pokemon of party slot `slot` leaves the
/// team (ZeroMonData, CompactPartySlots) with its PP restored (BoxMonRestorePP) and its steps at 0.
pub fn put(data: &Data, state: &mut State, slot: usize) -> Result<(), String> {
    if state.route5_day_care.is_some() {
        return Err("The Day Care keeps one Pokemon".into());
    }
    if state.party.get(slot).is_none() {
        return Err(format!("No Pokemon in slot {slot} to leave"));
    }
    let mail = mail_to_keep(data, state, slot);
    let mut mon = state.party.get(slot).cloned().ok_or_else(|| format!("No Pokemon in slot {slot} to leave"))?;
    mon.restore_pp(data)?;
    state.party.remove(slot);
    state.route5_day_care = Some(DayCareMon { mon: BoxPokemon::from(mon), steps: 0, mail });
    Ok(())
}

/// TryIncrementMonLevel (pokemon.c 5697): one level up when the experience is MORE than the next level's (FireRed's own `>`: a
/// Pokemon exactly on the next level's number is raised to it by CalculateMonStats at the end but learns nothing for it); the
/// experience stops at the last level's (SetMonExpWithMaxLevelCheck).
fn try_increment_level(table: &[u32], mon: &mut Pokemon) -> bool {
    if mon.level < MAX_LEVEL {
        let next = mon.level + 1;
        if mon.experience > table[usize::from(next)] {
            mon.level = next;
            if next == MAX_LEVEL {
                mon.experience = table[usize::from(MAX_LEVEL)];
            }
            return true;
        }
        false
    } else {
        mon.experience = table[usize::from(MAX_LEVEL)];
        false
    }
}

/// ApplyDaycareExperience (daycare.c 478): level by level, the moves the kind learns at each new level are given (a known move
/// is skipped; four moves already push the first out and the new one takes the last place), then the stats worked out again.
/// A move the battles cannot run yet is owed instead, as at any level-up (learn::level_up).
fn apply_experience(data: &Data, mon: &mut Pokemon, runnable: &dyn Fn(u16) -> bool) -> Result<(), String> {
    let growth = data.kind_row(mon.species, mon.form).ok_or("Unsupported species")?.growth;
    for _ in 0..MAX_LEVEL {
        if !try_increment_level(&data.experience[growth], mon) {
            break;
        }
        let level = u16::from(mon.level);
        let due: Vec<u16> = data.level_up_moves_of(mon.species, mon.form).iter().filter(|&&[l, m]| l == level && m != 0).map(|&[_, m]| m).collect();
        for m in due {
            if mon.moves.contains(&m) {
                continue;
            }
            if !runnable(m) {
                if !mon.owed_moves.iter().any(|&[o, _]| o == m) {
                    mon.owed_moves.push([m, level]);
                }
                continue;
            }
            if learn::give_move(data, mon, m)?.is_none() {
                learn::give_move_replacing_first(data, mon, m)?;
            }
        }
    }
    mon.recalculate(data)
}

/// TakeSelectedPokemonFromDaycare (daycare.c 508) for the Route 5 slot (TakePokemonFromRoute5Daycare): out as a Pokemon (stats from
/// its experience, full HP, no status: BoxMonToMon), given the steps as experience unless it is at the last level, taught what
/// it passed, and put last in the team. Returns its kind.
pub fn take(data: &Data, state: &mut State, runnable: &dyn Fn(u16) -> bool) -> Result<u16, String> {
    if state.party.len() >= PARTY_SIZE {
        return Err("No room in the team for the Day Care's Pokemon".into());
    }
    let kept = state.route5_day_care.take().ok_or("Nothing is left at the Day Care")?;
    bring_out(data, state, kept, runnable)
}

/// The rest of TakeSelectedPokemonFromDaycare (daycare.c 508), for either Day Care: the kept Pokemon out as a Pokemon, grown by its steps
/// and last in the team. Four Island's (breeding.rs) takes it from its own slot and shifts the other one up.
pub(crate) fn bring_out(data: &Data, state: &mut State, kept: DayCareMon, runnable: &dyn Fn(u16) -> bool) -> Result<u16, String> {
    let species = kept.mon.species;
    let mut mon = kept.mon.into_pokemon(data)?;
    if mon.level != MAX_LEVEL {
        mon.experience = mon.experience.saturating_add(kept.steps);
        apply_experience(data, &mut mon, runnable)?;
    }
    state.party.push(mon);
    // TakeSelectedPokemonFromDaycare (daycare.c 526): the mail it was left with is given back to it (GiveMailToMon2).
    if let Some(mail) = &kept.mail {
        let last = state.party.len() - 1;
        crate::mail::give_mail_to_mon2(data, state, last, mail);
    }
    Ok(species)
}

/// The specials the runner answers itself (field.rs, `VM_SPECIALS`): what each puts in VAR_RESULT (or the variable `specialvar` names; None for a `special` that answers
/// nothing), and the script's string buffers it fills (gStringVar1 to 3).
pub fn special(name: &str, data: &Data, state: &mut State, strings: &mut [String; 3]) -> Result<Option<u16>, String> {
    let slot = usize::from(state.events.var_get(0x8004)?);
    match name {
        // IsThereMonInRoute5Daycare (daycare.c 1575).
        "IsThereMonInRoute5Daycare" => Ok(Some(u16::from(state.route5_day_care.is_some()))),
        // CountPartyNonEggMons (pokemon_storage_system_menu.c 141): the party's Pokemon that are not eggs (BR-2).
        "CountPartyNonEggMons" => Ok(Some(state.party.iter().filter(|m| !m.is_egg).count() as u16)),
        // CountPartyAliveNonEggMonsExcept (pokemon_storage_system_menu.c 155) for slot VAR_0x8004.
        "CountPartyAliveNonEggMons_IgnoreVar0x8004Slot" => Ok(Some(state.party.iter().enumerate().filter(|(i, m)| *i != slot && m.hp > 0 && !m.is_egg).count() as u16)),
        // GetSelectedMonNicknameAndSpecies (daycare.c 1216): its nickname in gStringVar1, its kind the answer.
        "GetSelectedMonNicknameAndSpecies" => {
            let m = state.party.get(slot).ok_or_else(|| format!("No Pokemon in slot {slot}"))?;
            strings[0] = mon_name(data, m);
            Ok(Some(m.species))
        }
        "PutMonInRoute5Daycare" => put(data, state, slot).map(|()| None),
        // GetNumLevelsGainedForRoute5DaycareMon (daycare.c 1583, GetNumLevelsGainedForDaycareMon 570): the nickname in gStringVar1
        // and the levels in gStringVar2.
        "GetNumLevelsGainedForRoute5DaycareMon" => {
            let kept = state.route5_day_care.as_ref().ok_or("Nothing is left at the Day Care")?;
            let levels = levels_gained(data, kept)?;
            strings[0] = kept_name(data, &kept.mon);
            strings[1] = levels.to_string();
            Ok(Some(u16::from(levels)))
        }
        // GetCostToWithdrawRoute5DaycareMon (daycare.c 1569): the cost in VAR_0x8005 and gStringVar2, the nickname in gStringVar1.
        "GetCostToWithdrawRoute5DaycareMon" => {
            let kept = state.route5_day_care.as_ref().ok_or("Nothing is left at the Day Care")?;
            let price = cost(levels_gained(data, kept)?);
            strings[0] = kept_name(data, &kept.mon);
            strings[1] = price.to_string();
            state.events.var_set(0x8005, price as u16)?;
            Ok(None)
        }
        // IsEnoughForCostInVar0x8005, SubtractMoneyFromVar0x8005 (money.c 63-71).
        "IsEnoughForCostInVar0x8005" => Ok(Some(u16::from(state.money >= u32::from(state.events.var_get(0x8005)?)))),
        "SubtractMoneyFromVar0x8005" => {
            let price = u32::from(state.events.var_get(0x8005)?);
            state.remove_money(price);
            Ok(None)
        }
        // The Move Deleter (party_menu_specials.c 61-107; FuchsiaCity_House3's script). IsSelectedMonEgg (party_menu_specials.c 39): the
        // Pokemon of slot VAR_0x8004 is an egg (BR-2).
        "IsSelectedMonEgg" => Ok(Some(u16::from(state.party.get(slot).is_some_and(|m| m.is_egg)))),
        // GetNumMovesSelectedMonHas (party_menu_specials.c 53).
        "GetNumMovesSelectedMonHas" => {
            let m = state.party.get(slot).ok_or_else(|| format!("No Pokemon in slot {slot}"))?;
            Ok(Some(m.moves.iter().filter(|&&mv| mv != 0).count() as u16))
        }
        // BufferMoveDeleterNicknameAndMove (party_menu_specials.c 61): the nickname in gStringVar1, the move VAR_0x8005 names in gStringVar2.
        "BufferMoveDeleterNicknameAndMove" => {
            let at = usize::from(state.events.var_get(0x8005)?);
            let m = state.party.get(slot).ok_or_else(|| format!("No Pokemon in slot {slot}"))?;
            strings[0] = mon_name(data, m);
            strings[1] = learn::move_label_of(data, m.moves.get(at).copied().unwrap_or(0));
            Ok(None)
        }
        // MoveDeleterForgetMove (party_menu_specials.c 92): the move in slot VAR_0x8005 of the Pokemon VAR_0x8004 goes, its PP Up bits
        // are cleared and the later moves move up (`learn::forget`, the one rule of forgetting). Any move may go, an HM move too: no HM
        // is kept from it (under MODERN with No HMs an HM's move is a move like another). The script has refused a Pokemon with one move.
        "MoveDeleterForgetMove" => {
            let at = usize::from(state.events.var_get(0x8005)?);
            let m = state.party.get_mut(slot).ok_or_else(|| format!("No Pokemon in slot {slot}"))?;
            learn::forget(m, at).map(|_| None).map_err(|r| format!("The Move Deleter cannot take slot {at}: {r:?}"))
        }
        _ => Err(format!("{name} is not a Day Care or Move Deleter special")),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::OtId;

    fn species(data: &Data, kind: &str) -> u16 {
        data.ids[&format!("SPECIES_{kind}")]
    }

    fn state_with(data: &Data, kinds: &[(&str, u8)]) -> State {
        let mut state = State::new(data, 42, 1234);
        for (kind, level) in kinds {
            let m = Pokemon::create(data, &mut state.rng, species(data, kind), *level, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
            state.party.push(m);
        }
        state
    }

    /// The save keeps the Pokemon at the Day Care, its steps and what it will become: written to a file and read back (State::save, State::load),
    /// taking it out gives exactly what taking it out of the state that was never saved gives.
    #[test]
    fn a_pokemon_left_at_the_day_care_is_kept_by_the_save_and_comes_back_the_same() {
        let data = Data::source();
        let mut state = state_with(&data, &[("CHARMANDER", 5), ("PIDGEY", 5)]);
        state.party[0].nickname = Some("EMBER".into());
        put(&data, &mut state, 0).unwrap();
        for _ in 0..400 {
            walk_step(&mut state);
        }
        let dir = crate::TestPath::new(format!("fr3d-day-care-save-{}", crate::test_run_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("save.json");
        state.save(&path).unwrap();
        let mut loaded = State::load(&data, &path).unwrap();
        let kept = loaded.route5_day_care.as_ref().expect("the Day Care still has it after the save is read");
        assert_eq!((kept.steps, kept.mon.species, kept.mon.nickname.as_deref(), loaded.party.len()), (400, species(&data, "CHARMANDER"), Some("EMBER"), 1));
        assert_eq!(levels_gained(&data, kept).unwrap(), levels_gained(&data, state.route5_day_care.as_ref().unwrap()).unwrap());
        take(&data, &mut state, &|_| true).unwrap();
        take(&data, &mut loaded, &|_| true).unwrap();
        assert!(loaded.route5_day_care.is_none());
        assert_eq!(serde_json::to_value(&loaded.party).unwrap(), serde_json::to_value(&state.party).unwrap(), "the same Pokemon with the same growth");
        assert!(loaded.party[1].level > 5 && loaded.party[1].nickname.as_deref() == Some("EMBER"));
    }

    /// TakeSelectedPokemonFromDaycare (daycare.c 508): a full team is refused before anything is taken out (the Pokemon stays, with its steps);
    /// a Pokemon already at level 100 gains no experience from the steps; the experience of one that reaches level 100 stops at that level's.
    #[test]
    fn take_refuses_a_full_team_whole_and_stops_growth_at_level_100() {
        let data = Data::source();
        let mut state = state_with(&data, &[("CHARMANDER", 5), ("PIDGEY", 5)]);
        put(&data, &mut state, 0).unwrap();
        state.route5_day_care.as_mut().unwrap().steps = 77;
        let filler = state.party[0].clone();
        while state.party.len() < PARTY_SIZE {
            state.party.push(filler.clone());
        }
        assert!(take(&data, &mut state, &|_| true).is_err());
        let kept = state.route5_day_care.as_ref().expect("still with the man");
        assert_eq!((kept.steps, state.party.len()), (77, PARTY_SIZE));
        // Level 100: no experience added.
        state.party.pop();
        let top = Pokemon::create(&data, &mut state.rng, species(&data, "CHARMANDER"), 100, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
        let at_100 = top.experience;
        state.route5_day_care = Some(DayCareMon { mon: BoxPokemon::from(top), steps: 5000, mail: None });
        take(&data, &mut state, &|_| true).unwrap();
        let back = state.party.last().unwrap();
        assert_eq!((back.level, back.experience), (100, at_100));
        // Reaching level 100: the experience stops at level 100's number.
        state.party.pop();
        let near = Pokemon::create(&data, &mut state.rng, species(&data, "CHARMANDER"), 99, 31, Some(0), OtId::Player, state.trainer_id).unwrap();
        state.route5_day_care = Some(DayCareMon { mon: BoxPokemon::from(near), steps: 100_000_000, mail: None });
        take(&data, &mut state, &|_| true).unwrap();
        let back = state.party.last().unwrap();
        let growth = data.kind_row(back.species, back.form).unwrap().growth;
        assert_eq!((back.level, back.experience), (100, data.experience[growth][100]));
    }
}

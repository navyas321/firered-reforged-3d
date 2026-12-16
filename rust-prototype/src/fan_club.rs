//! The Pokemon Trainer Fan Club's four specials (src/trainer_fan_club.c), 0.19.0: which of the eight members are the player's fans,
//! how many, the member's name for the line that names him, and the fans lost with play time. FireRed keeps them in one variable,
//! VAR_FANCLUB_FAN_COUNTER (struct TrainerFanClub: the low byte is the timer in 7 bits and gotInitialFans in the top bit, the high byte
//! the fan flags, one bit a member) and VAR_FANCLUB_LOSE_FAN_TIMER (the play-time hour it was last settled at). The game has no link
//! battles, so the link records are empty and the names are the NPC ones (BufferFanClubTrainerName's `linkTrainerName[0] == EOS` branch).
use crate::core::State;

/// VAR_FANCLUB_FAN_COUNTER and VAR_FANCLUB_LOSE_FAN_TIMER (include/constants/vars.h 106-107).
pub const VAR_FAN_COUNTER: u16 = 0x4038;
pub const VAR_LOSE_FAN_TIMER: u16 = 0x4039;
/// NUM_TRAINER_FAN_CLUB_MEMBERS (constants/trainer_fan_club.h).
const MEMBERS: u8 = 8;
/// VAR_MAP_SCENE_SAFFRON_CITY_POKEMON_TRAINER_FAN_CLUB (vars.h 167): 0 before the game is cleared, 1 once the Club has its first fans, 2 once the
/// player has been in. (The script engine knows no variable by name, so the number is here, as every other variable's is.)
pub const VAR_MAP_SCENE_FAN_CLUB: u16 = 0x4073;
/// FLAG_HIDE_SAFFRON_FAN_CLUB_BLACK_BELT, _ROCKER, _WOMAN and _BEAUTY (flags.h 124-127): the four members the Club shows once it has fans.
const HIDE_FLAGS: [u16; 4] = [0x06C, 0x06D, 0x06E, 0x06F];
const VAR_0X8004: u16 = 0x8004;
const VAR_RESULT: u16 = 0x800D;

fn flags(state: &State) -> Result<u8, String> {
    Ok((state.events.var_get(VAR_FAN_COUNTER)? >> 8) as u8)
}

fn fans(flags: u8) -> u16 {
    (0..MEMBERS).filter(|i| flags >> i & 1 == 1).count() as u16
}

/// The play-time hours (gSaveBlock2Ptr->playTimeHours).
fn hours(state: &State) -> u16 {
    (state.play_seconds / 3600).min(u64::from(u16::MAX)) as u16
}

/// PlayerLoseRandomTrainerFan (trainer_fan_club.c 130-163): never the last fan; walks its member order and drops the first fan a coin
/// toss picks, else the last fan it met.
fn lose_random_fan(state: &mut State) -> Result<(), String> {
    const ORDER: [u8; 8] = [5, 6, 3, 7, 4, 1, 0, 2];
    let mut now = flags(state)?;
    if fans(now) == 1 {
        return Ok(());
    }
    let mut idx = 0;
    for (i, member) in ORDER.iter().enumerate() {
        if now >> member & 1 == 1 {
            idx = i;
            if state.rng.next16() % 2 == 1 {
                now ^= 1 << member;
                return set_flags(state, now);
            }
        }
    }
    if now >> ORDER[idx] & 1 == 1 {
        now ^= 1 << ORDER[idx];
    }
    set_flags(state, now)
}

fn set_flags(state: &mut State, now: u8) -> Result<(), String> {
    let low = state.events.var_get(VAR_FAN_COUNTER)? & 0xFF;
    state.events.var_set(VAR_FAN_COUNTER, low | u16::from(now) << 8).map(drop)
}

/// TryLoseFansFromPlayTime (trainer_fan_club.c 189-218): with fewer than five fans the timer is only settled to the hour; otherwise a fan
/// is lost for each 12 hours played since it, at most one for each member.
fn try_lose_fans(state: &mut State) -> Result<(), String> {
    let hours = hours(state);
    if hours >= 999 {
        return Ok(());
    }
    for lost in 0..=MEMBERS {
        if fans(flags(state)?) < 5 {
            return state.events.var_set(VAR_LOSE_FAN_TIMER, hours).map(drop);
        }
        if lost == MEMBERS {
            break;
        }
        let timer = state.events.var_get(VAR_LOSE_FAN_TIMER)?;
        if hours.wrapping_sub(timer) < 12 {
            break;
        }
        lose_random_fan(state)?;
        state.events.var_set(VAR_LOSE_FAN_TIMER, timer.wrapping_add(12))?;
    }
    Ok(())
}

/// UpdateTrainerFanClubGameClear (trainer_fan_club.c 59-70): the first time the game is cleared the Club gets its first fans: members 1 to 3
/// (SetInitialFansOfPlayer), gotInitialFans (the counter's top bit) and the play-time timer set to the hours played. True when this was the
/// first time (the caller then clears the four members' hiding flags and sets the Club's scene to 1).
pub fn first_fans(state: &mut State) -> Result<bool, String> {
    let counter = state.events.var_get(VAR_FAN_COUNTER)?;
    if counter & 0x80 != 0 {
        return Ok(false);
    }
    state.events.var_set(VAR_FAN_COUNTER, counter | 0x80 | 0b111 << 8)?;
    let hours = hours(state);
    state.events.var_set(VAR_LOSE_FAN_TIMER, hours)?;
    Ok(true)
}

/// sCounterIncrements (trainer_fan_club.c 75): what each of the four counters adds to the timer.
const COUNTER_INCREMENTS: [u16; 4] = [2, 1, 2, 1];

/// TryGainNewFanFromCounter (trainer_fan_club.c 77-92), for a Club that is open (its scene is 2): counter VAR_0x8004 adds its increment to the
/// 7-bit timer; at 20 a fan comes (the first member not yet a fan that a coin toss picks, else the last such) while fewer than three fans
/// are there, and the timer starts again; with three it stays at 20.
pub fn try_gain_new_fan(state: &mut State) -> Result<(), String> {
    const GAIN_ORDER: [u8; 8] = [1, 3, 5, 0, 7, 6, 4, 2];
    let which = state.events.var_get(VAR_0X8004)?;
    let add = COUNTER_INCREMENTS.get(usize::from(which)).copied().unwrap_or(1);
    let counter = state.events.var_get(VAR_FAN_COUNTER)?;
    let timer = counter & 0x7F;
    let set_timer = |state: &mut State, t: u16| -> Result<(), String> {
        let counter = state.events.var_get(VAR_FAN_COUNTER)?;
        state.events.var_set(VAR_FAN_COUNTER, (counter & !0x7F) | t).map(drop)
    };
    if timer + add < 20 {
        return set_timer(state, timer + add);
    }
    if fans(flags(state)?) >= 3 {
        return set_timer(state, 20);
    }
    let mut now = flags(state)?;
    let mut idx = 0;
    let mut gained = false;
    for (i, member) in GAIN_ORDER.iter().enumerate() {
        if now >> member & 1 == 0 {
            idx = i;
            if state.rng.next16() % 2 == 1 {
                now |= 1 << member;
                gained = true;
                break;
            }
        }
    }
    if !gained {
        now |= 1 << GAIN_ORDER[idx];
    }
    set_flags(state, now)?;
    set_timer(state, 0)
}

/// Script_UpdateTrainerFanClubGameClear (trainer_fan_club.c 54-70), as the Hall of Fame's script calls it: the two tickets of the event islands
/// (AL-4a, AL-4b) and, the first time the game is cleared, the Club's first fans, its four members shown and its scene 1.
pub fn game_clear(data: &crate::core::Data, state: &mut State) -> Result<(), String> {
    state.give_event_tickets(data);
    if first_fans(state)? {
        for flag in HIDE_FLAGS {
            state.events.flag_clear(flag);
        }
        state.events.var_set(VAR_MAP_SCENE_FAN_CLUB, 1)?;
    }
    Ok(())
}

/// Script_TryGainNewFanFromCounter (trainer_fan_club.c 344), called by each League room after its trainer is beaten with the room's counter in
/// VAR_0x8004: once the Club is open (its scene is 2) the counter counts toward a new fan (`try_gain_new_fan`); before that it does nothing.
pub fn try_gain_from_counter(state: &mut State) -> Result<(), String> {
    if state.events.var_get(VAR_MAP_SCENE_FAN_CLUB)? == 2 {
        try_gain_new_fan(state)?;
    }
    Ok(())
}

/// The fan club's specials the field answers. `strings[0]` is gStringVar1. None when `name` is another special.
pub fn special(name: &str, destination: Option<u16>, strings: &mut [String; 3], state: &mut State) -> Option<Result<(), String>> {
    let result = destination.unwrap_or(VAR_RESULT);
    match name {
        "Script_IsFanClubMemberFanOfPlayer" => Some((|| {
            let member = state.events.var_get(VAR_0X8004)?;
            let is = member < u16::from(MEMBERS) && flags(state)? >> member & 1 == 1;
            state.events.var_set(result, u16::from(is)).map(drop)
        })()),
        "Script_GetNumFansOfPlayerInTrainerFanClub" => Some((|| {
            let n = fans(flags(state)?);
            state.events.var_set(result, n).map(drop)
        })()),
        "Script_TryLoseFansFromPlayTime" => Some(try_lose_fans(state)),
        "Script_BufferFanClubTrainerName" => Some((|| {
            // Members 1, 5, 6, 7 have an NPC name (the rival, LT. SURGE, the rival, KOGA); the rest buffer the rival's too (the default arm).
            strings[0] = match state.events.var_get(VAR_0X8004)? {
                4 => "LT. SURGE".to_string(),
                6 => "KOGA".to_string(),
                _ => state.rival_name().to_string(),
            };
            Ok(())
        })()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four specials, as the Fan Club's own script asks them (SaffronCity_PokemonTrainerFanClub_EventScript_UpdateFanMemberPositions:
    /// settle the play time, then for each member ask whether he is a fan): three fans (the initial ones, members 1 to 3) are told apart
    /// from the five who are not, after 24 hours with five fans the club loses one (and the timer moves 24 hours on), and the names are FireRed's NPC ones.
    #[test]
    fn the_fan_club_counts_loses_and_names_fans_as_firered_does() {
        use crate::field::{Data as FieldData, Host, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let mut state = State::new(&core, 1, 2);
        state.events.var_set(VAR_FAN_COUNTER, 0b0000_0111 << 8).unwrap();
        let mut strings: [String; 3] = Default::default();
        let mut asked = Vec::new();
        let mut vm = Vm::start(&field, "SaffronCity_PokemonTrainerFanClub_EventScript_UpdateFanMemberPositions").unwrap();
        for _ in 0..4096 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::End => break,
                Step::Host(Host::Special { name, destination }) => {
                    special(&name, destination, &mut strings, &mut state).unwrap().unwrap();
                    if name == "Script_IsFanClubMemberFanOfPlayer" {
                        asked.push(state.events.var_get(destination.unwrap_or(VAR_RESULT)).unwrap());
                    }
                }
                _ => {}
            }
        }
        assert_eq!(asked, [1, 1, 1, 0, 0, 0, 0, 0], "members 1 to 3 are fans, the other five are not");
        let mut state = State::new(&core, 1, 2);
        state.events.var_set(VAR_FAN_COUNTER, 0b0001_1111 << 8).unwrap();
        state.events.var_set(VAR_LOSE_FAN_TIMER, 0).unwrap();
        state.play_seconds = 24 * 3600;
        special("Script_TryLoseFansFromPlayTime", None, &mut strings, &mut state).unwrap().unwrap();
        special("Script_GetNumFansOfPlayerInTrainerFanClub", None, &mut strings, &mut state).unwrap().unwrap();
        assert_eq!(state.events.var_get(VAR_RESULT).unwrap(), 4, "five fans, 24 hours: one lost, then fewer than five settle the timer");
        assert_eq!(state.events.var_get(VAR_LOSE_FAN_TIMER).unwrap(), 24);
        state.events.var_set(VAR_0X8004, 6).unwrap();
        special("Script_BufferFanClubTrainerName", None, &mut strings, &mut state).unwrap().unwrap();
        assert_eq!(strings[0], "KOGA");
    }

    /// BUG-9f3bc477: LANCE's after-battle script (PokemonLeague_LancesRoom_EventScript_DefeatedLance) ran into a special that read the Club's scene
    /// variable by NAME, which the script engine does not know, and stopped before FLAG_DEFEATED_LANCE: the Champion's door stayed shut. Run through
    /// to its end it sets the flag (0x4BB) and opens the door (FLAG_TEMP_4), with the Club closed (scene 0: the counter is not touched) and open
    /// (scene 2: counter 0 adds one to the timer); and clearing the game opens the Club (its four members shown, its scene 1, three fans).
    #[test]
    fn lance_s_after_battle_script_runs_to_the_end_and_opens_the_champion_s_door() {
        use crate::field::{Data as FieldData, Step, Vm};
        let (field, core) = (FieldData::source(), crate::core::Data::source());
        let run = |state: &mut State| {
            let mut vm = Vm::start(&field, "PokemonLeague_LancesRoom_EventScript_DefeatedLance").unwrap();
            for _ in 0..4096 {
                if matches!(vm.run(&field, &core, state, 64).unwrap(), Step::End) {
                    return;
                }
            }
            panic!("LANCE's script did not end");
        };
        let mut state = State::new(&core, 1, 2);
        state.events.var_set(VAR_FAN_COUNTER, 0b0000_0111 << 8 | 0x80 | 3).unwrap();
        run(&mut state);
        assert_eq!((state.events.flag_get(0x4BB), state.events.flag_get(0x04), state.events.var_get(VAR_FAN_COUNTER).unwrap() & 0x7F), (true, true, 3), "the Club is closed: the timer stays");
        let mut state = State::new(&core, 1, 2);
        state.events.var_set(VAR_FAN_COUNTER, 0b0000_0111 << 8 | 0x80 | 3).unwrap();
        state.events.var_set(VAR_MAP_SCENE_FAN_CLUB, 2).unwrap();
        run(&mut state);
        assert_eq!((state.events.flag_get(0x4BB), state.events.flag_get(0x04), state.events.var_get(VAR_FAN_COUNTER).unwrap() & 0x7F), (true, true, 5), "counter 0 adds its increment, 2");
        // clearing the game: the Club opens
        let mut state = State::new(&core, 1, 2);
        for flag in HIDE_FLAGS {
            state.events.flag_set(flag);
        }
        game_clear(&core, &mut state).unwrap();
        assert_eq!((HIDE_FLAGS.map(|f| state.events.flag_get(f)), state.events.var_get(VAR_MAP_SCENE_FAN_CLUB).unwrap(), fans(flags(&state).unwrap())), ([false; 4], 1, 3));
        game_clear(&core, &mut state).unwrap();
        assert_eq!(state.events.var_get(VAR_MAP_SCENE_FAN_CLUB).unwrap(), 1, "only the first clearing opens it");
    }

    /// BUG-9f3bc477's cause: a script special looked a variable up by NAME (`Data::id` of a VAR_MAP_SCENE name), and the real game data (data/core.json,
    /// `ids`) holds no variable or flag names, so it stopped with "Unsupported source ID". Every name the source looks up through `Data::id` must be in
    /// the real data: read here from the source files themselves, against `Data::source()` (the file the game reads, not a made one).
    #[test]
    fn every_name_the_source_looks_up_with_data_id_is_in_the_real_game_data() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let path = e.path();
                if path.is_dir() {
                    files(&path, out);
                } else if path.extension().is_some_and(|x| x == "rs") {
                    out.push(path);
                }
            }
        }
        let mut sources = Vec::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut sources);
        let core = crate::core::Data::source();
        let (mut looked, mut missing) = (0, Vec::new());
        for path in sources {
            let text = std::fs::read_to_string(&path).unwrap();
            for (at, _) in text.match_indices(".id(\"") {
                let rest = &text[at + 5..];
                let name = &rest[..rest.find('"').unwrap()];
                if (name.starts_with("VAR_") || name.starts_with("FLAG_")) && !name.contains('{') {
                    looked += 1;
                    if core.id(name).is_err() {
                        missing.push(format!("{name} ({})", path.display()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "looked up by name but not in data/core.json ({looked} lookups): {missing:?}");
    }
}

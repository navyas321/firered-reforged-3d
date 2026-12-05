//! POKeRUS (0.18.0, design 0.18.0-shiny-size-aura-judge-pokerus.md JE-4 to JE-7).
//!
//! FireRed's own code (pokemon.c 5606-5688): the byte `pokerus` of a Pokemon (include/pokemon.h 40-42) is real, and what reads it is
//! real: the low four bits mean "has it now" (CheckPartyPokerus), any non-zero byte "has had it" (CheckPartyHasHadPokerus),
//! MonGainEVs doubles the yield of a Pokemon that has had it (5529-5540), and the party menu and the Summary show its marks
//! (GetMonAilment, party_menu.c 1767; pokemon_summary_screen.c 4684-4742). But NOTHING sets the byte: RandomlyGivePartyPokerus,
//! UpdatePartyPokerusTime and PartySpreadPokerus are empty stubs ("stubbed from RS, but ... badly"), so under FireRed original the
//! virus never appears and this module's infection, spread and countdown never run (JE-4; it corrects ST-12, whose FireRed row
//! described Ruby and Sapphire).
//!
//! Under Modern (JE-5) the later games' rule runs, in the way Ruby, Sapphire and Emerald wrote it (the pokemon.c of pokeemerald:
//! RandomlyGivePartyPokerus, PartySpreadPokerus, UpdatePartyPokerusTime): after each battle 3 in 65,536 to one random team member
//! (never while a member has it now; never a member that had it), strain 1 to 15 in the high four bits, days 1 to 4 in the low
//! (strain mod 4 + 1); one roll of 1 in 3 after each battle spreads it from each member that has it now to its neighbours in the
//! team that never had it; the days count down by one at each game day while in the team (a Pokemon in the PC does not age);
//! when the days reach nothing the byte keeps its strain, so it stays "had it" and the doubling stays.
use crate::core::{Pokemon, Rng};

/// A game day, in seconds of play: TIME-day-and-night.md TD-2 (one day lasts about an hour of play). The game's clock of day and
/// night is not on this line yet, so the countdown follows the play clock the Trainer Card shows; it stands still in a menu only
/// as that clock does not (the card counts the menu too).
pub const GAME_DAY_SECONDS: u64 = 3600;

/// Whole game days passed between two readings of the play clock.
pub fn days_between(before: u64, after: u64) -> u64 {
    (after / GAME_DAY_SECONDS).saturating_sub(before / GAME_DAY_SECONDS)
}

/// CheckPartyPokerus: it has it now (the low four bits).
pub fn has_now(byte: u8) -> bool {
    byte & 0xF != 0
}
/// CheckPartyHasHadPokerus: it has had it, now or cured (any bit).
pub fn has_had(byte: u8) -> bool {
    byte != 0
}
/// The days left (the low four bits).
pub fn days_left(byte: u8) -> u8 {
    byte & 0xF
}
/// The strain (the high four bits).
pub fn strain(byte: u8) -> u8 {
    byte >> 4
}
/// A byte of a new infection of `strain` (1 to 15): its days are strain mod 4 + 1 (JE-5).
pub fn infection(strain: u8) -> u8 {
    let strain = strain.clamp(1, 15);
    (strain << 4) | (strain % 4 + 1)
}
/// What MonGainEVs multiplies the yield by for a Pokemon with this byte (pokemon.c 5529-5540: 2 once it has had it).
pub fn ev_multiplier(byte: u8) -> u16 {
    if has_had(byte) { 2 } else { 1 }
}

/// What the screens show of the byte (JE-6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    None,
    /// "PKRS" in the party menu and on the Summary (while it has it now and no worse ailment shows).
    Infected,
    /// The Summary's "pokerus_cured" icon: it has had it and has none now.
    Cured,
}
pub fn mark(byte: u8) -> Mark {
    if has_now(byte) {
        Mark::Infected
    } else if has_had(byte) {
        Mark::Cured
    } else {
        Mark::None
    }
}

/// GetMonAilment (party_menu.c 1755-1768): the one word a card shows: FNT at 0 HP, else the status ailment, else PKRS.
pub fn ailment(hp: u16, status: u32, byte: u8) -> Option<&'static str> {
    if hp == 0 {
        Some("FNT")
    } else if let Some(word) = crate::battle::status_label_of(status) {
        Some(word)
    } else if has_now(byte) {
        Some("PKRS")
    } else {
        None
    }
}

/// RandomlyGivePartyPokerus (the later games'): one roll of the global generator; 3 values of 65,536 infect. Not while a team member
/// has it now. The member is `Random() % size`; one that had it already is left alone. Returns the member infected.
pub fn random_infection(party: &mut [Pokemon], rng: &mut Rng) -> Option<usize> {
    let roll = rng.next16();
    if !matches!(roll, 0x4000 | 0x8000 | 0xC000) || party.is_empty() || party.iter().any(|m| has_now(m.pokerus)) {
        return None;
    }
    let who = usize::from(rng.next16()) % party.len();
    if has_had(party[who].pokerus) {
        return None;
    }
    let strain = (rng.next16() % 15) as u8 + 1;
    party[who].pokerus = infection(strain);
    Some(who)
}

/// PartySpreadPokerus (the later games', 1 in 3): after a battle one roll; when it comes up, each member that has it now gives it
/// (its own byte) to the neighbours in the team order that never had it. A member just given it does not pass it on in the same pass.
pub fn spread(party: &mut [Pokemon], rng: &mut Rng) {
    if rng.next16() % 3 != 0 {
        return;
    }
    let mut i = 0;
    while i < party.len() {
        let byte = party[i].pokerus;
        if has_now(byte) {
            if i > 0 && !has_had(party[i - 1].pokerus) {
                party[i - 1].pokerus = byte;
            }
            if i + 1 < party.len() && !has_had(party[i + 1].pokerus) {
                party[i + 1].pokerus = byte;
                // The one just given it is next in line: it waits for the next battle.
                i += 1;
            }
        }
        i += 1;
    }
}

/// ReturnFromBattleToOverworld (battle_main.c 3915-3921), as the later games run it: infection, then spread, after a battle that
/// was not a link battle.
pub fn after_battle(party: &mut [Pokemon], rng: &mut Rng) {
    random_infection(party, rng);
    spread(party, rng);
}

/// UpdatePartyPokerusTime: `days` game days pass for the team: the days left go down (to nothing at the least), the strain stays.
pub fn new_days(party: &mut [Pokemon], days: u64) {
    let days = days.min(15) as u8;
    if days == 0 {
        return;
    }
    for m in party {
        if has_now(m.pokerus) {
            m.pokerus = (m.pokerus & 0xF0) | days_left(m.pokerus).saturating_sub(days);
        }
    }
}

/// The nurse's warning (JE-6): a team member has it now.
pub fn team_infected(party: &[Pokemon]) -> bool {
    party.iter().any(|m| has_now(m.pokerus))
}
/// The nurse's line as a raw script text, ahead of FireRed's own (the Center's own: it is the later games' line).
pub const NURSE_LINE: &str = "Your POKéMON may be infected\\nwith POKéRUS.\\p";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_infection_has_its_strain_and_one_to_four_days() {
        for strain in 1..=15u8 {
            let b = infection(strain);
            assert_eq!((super::strain(b), days_left(b)), (strain, strain % 4 + 1));
            assert!(has_now(b) && has_had(b));
        }
    }

    #[test]
    fn the_marks_follow_the_byte() {
        assert_eq!([0, 0x21, 0x20, 0x10].map(mark), [Mark::None, Mark::Infected, Mark::Cured, Mark::Cured]);
        assert_eq!([0, 0x21, 0x20].map(ev_multiplier), [1, 2, 2]);
    }

    /// GetMonAilment's order: faint, status, then PKRS.
    #[test]
    fn the_card_shows_one_word_in_firereds_order() {
        assert_eq!(ailment(0, 0, 0x21), Some("FNT"));
        assert_eq!(ailment(5, 1 << 4, 0x21), Some("BRN"));
        assert_eq!(ailment(5, 0, 0x21), Some("PKRS"));
        assert_eq!(ailment(5, 0, 0x20), None, "a cured one shows no PKRS");
        assert_eq!(ailment(5, 0, 0), None);
    }

    /// A generator whose first draw is `first` (a state found by trying, the draw being a one-to-one step of the state).
    fn rng_drawing(first: impl Fn(u16) -> bool) -> Rng {
        let state = (0u32..).find(|s| first(Rng { state: *s, calls: 0 }.next16())).unwrap();
        Rng { state, calls: 0 }
    }

    fn team(n: usize) -> Vec<Pokemon> {
        let data = crate::core::Data::source();
        let mut rng = Rng { state: 5, calls: 0 };
        (0..n).map(|_| Pokemon::create(&data, &mut rng, data.ids["SPECIES_PIDGEY"], 10, 15, Some(1), crate::core::OtId::Player, 1).unwrap()).collect()
    }

    /// JE-5: 3 values of 65,536 infect one member (strain 1 to 15, days strain mod 4 + 1); never while a member has it now; never a
    /// member that had it; any other roll nothing.
    #[test]
    fn the_roll_infects_one_member() {
        let mut party = team(3);
        assert_eq!(random_infection(&mut party, &mut rng_drawing(|v| v != 0x4000 && v != 0x8000 && v != 0xC000)), None);
        assert!(party.iter().all(|m| m.pokerus == 0));
        let mut rng = rng_drawing(|v| v == 0x8000);
        let who = random_infection(&mut party, &mut rng).expect("infected");
        assert!(has_now(party[who].pokerus) && days_left(party[who].pokerus) == strain(party[who].pokerus) % 4 + 1);
        assert_eq!(party.iter().filter(|m| m.pokerus != 0).count(), 1);
        // A member has it now: no second one.
        assert_eq!(random_infection(&mut party, &mut rng_drawing(|v| v == 0x4000)), None);
        assert_eq!(party.iter().filter(|m| m.pokerus != 0).count(), 1);
        // One that had it (cured) is never chosen again.
        let mut cured = team(1);
        cured[0].pokerus = 0x30;
        assert_eq!(random_infection(&mut cured, &mut rng_drawing(|v| v == 0xC000)), None);
        assert_eq!(cured[0].pokerus, 0x30);
    }

    /// JE-5: one roll of 1 in 3; then each member that has it now gives it to its neighbours that never had it; one just given it does
    /// not pass it on in the same pass.
    #[test]
    fn it_spreads_to_the_neighbours_that_never_had_it() {
        let mut party = team(5);
        party[1].pokerus = 0x21;
        party[3].pokerus = 0x40; // had it, cured
        spread(&mut party, &mut rng_drawing(|v| v % 3 != 0));
        assert_eq!(party.map_bytes(), [0, 0x21, 0, 0x40, 0]);
        spread(&mut party, &mut rng_drawing(|v| v % 3 == 0));
        assert_eq!(party.map_bytes(), [0x21, 0x21, 0x21, 0x40, 0], "the cured one is left alone; the new one does not spread on");
    }

    /// JE-5: the days count down for the team; at none the strain stays, so it has had it for good and the doubling stays.
    #[test]
    fn the_days_count_down_and_the_strain_stays() {
        let mut party = team(2);
        party[0].pokerus = infection(7); // 7 mod 4 + 1 = 4 days
        new_days(&mut party, 3);
        assert_eq!((strain(party[0].pokerus), days_left(party[0].pokerus)), (7, 1));
        new_days(&mut party, 1);
        assert_eq!((mark(party[0].pokerus), ev_multiplier(party[0].pokerus), party[1].pokerus), (Mark::Cured, 2, 0));
        new_days(&mut party, 9);
        assert_eq!(party[0].pokerus, 0x70, "a cured one stays cured");
        assert!(!team_infected(&party));
    }

    /// JE-7: the byte is one byte of the save, absent when 0 (an older save, and FireRed's own Pokemon); it goes through the PC.
    #[test]
    fn the_byte_is_saved_and_kept_in_the_pc() {
        let data = crate::core::Data::source();
        let mut m = team(1).remove(0);
        assert!(!serde_json::to_string(&m).unwrap().contains("pokerus"));
        m.pokerus = 0x21;
        let text = serde_json::to_string(&m).unwrap();
        assert!(text.contains("\"pokerus\":33"));
        let back: Pokemon = serde_json::from_str(&text).unwrap();
        assert_eq!(back.pokerus, 0x21);
        let old: Pokemon = serde_json::from_str(&serde_json::to_string(&team(1)[0]).unwrap()).unwrap();
        assert_eq!(old.pokerus, 0);
        let boxed = crate::core::BoxPokemon::from(back);
        assert_eq!(boxed.into_pokemon(&data).unwrap().pokerus, 0x21);
    }

    trait Bytes {
        fn map_bytes(&self) -> Vec<u8>;
    }
    impl Bytes for Vec<Pokemon> {
        fn map_bytes(&self) -> Vec<u8> {
            self.iter().map(|m| m.pokerus).collect()
        }
    }

    #[test]
    fn days_pass_at_the_game_day() {
        assert_eq!(days_between(0, 3599), 0);
        assert_eq!(days_between(3599, 3601), 1);
        assert_eq!(days_between(100, 3600 * 4 + 5), 4);
        assert_eq!(days_between(5000, 100), 0);
    }
}

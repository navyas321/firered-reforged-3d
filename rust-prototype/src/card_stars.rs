//! The Trainer Card's stars, as FireRed's own card counts them (trainer_card.c TrainerCard_GenerateCardForLinkPlayer, the FRLG path
//! that builds the card shown in FireRed and LeafGreen; GetTrainerStarCount is the RSE card's, with its Battle Tower and paintings
//! stars, and does not run for this card). Four conditions, one star each:
//!   1. the HALL OF FAME entered (hofDebut time not zero),
//!   2. the Kanto POKeDEX complete (HasAllKantoMons: every kind but MEW),
//!   3. the National one (HasAllMons: every kind but MEW, LUGIA, HO-OH, CELEBI, JIRACHI, DEOXYS),
//!   4. 200 berries picked and 200 jumps in a row (the Dodrio and Pokemon Jump records of the Sevii minigames).
//! The game honours the first three. The fourth needs the BERRY PICKING and POKEMON JUMP minigames, which are not in the game: their
//! records stay 0, so that star is never given (and the card's link wins, Berry Crush points and Battle Tower, not stars in FireRed,
//! are not shown). The card shows them as a STARS row, one `*` each.
use crate::field::{has_all_kanto_mons, has_all_mons};

pub const BERRIES_NEEDED: u16 = 200;
pub const JUMPS_NEEDED: u16 = 200;
/// The most stars a card holds (the Kanto palettes run 0 to 4: blue, bronze, silver, gold).
pub const MAX_STARS: u8 = 4;

/// What the game knows of each condition.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Records {
    /// A team entered the HALL OF FAME.
    pub hall_of_fame: bool,
    pub berries_picked: u16,
    pub jumps_in_row: u16,
}

/// The card's star count: one for each condition that holds.
pub fn stars(records: Records, caught: impl Fn(u16) -> bool) -> u8 {
    u8::from(records.hall_of_fame)
        + u8::from(has_all_kanto_mons(&caught))
        + u8::from(has_all_mons(&caught))
        + u8::from(records.berries_picked >= BERRIES_NEEDED && records.jumps_in_row >= JUMPS_NEEDED)
}

/// The label and one mark per star the card shows (plain `*`: the card font has no star glyph).
pub fn row(count: u8) -> (String, String) {
    ("STARS".to_string(), "*".repeat(usize::from(count.min(MAX_STARS))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each condition gives its own star: none, the HALL OF FAME, Kanto (without MEW), National (without the six), the record.
    #[test]
    fn each_of_firereds_conditions_gives_one_star() {
        let none = |_: u16| false;
        let kanto = |n: u16| n <= 150;
        let national = |n: u16| ![151, 249, 250, 251, 385, 386].contains(&n);
        let fame = Records { hall_of_fame: true, ..Records::default() };
        assert_eq!(stars(Records::default(), none), 0);
        assert_eq!(stars(fame, none), 1);
        assert_eq!(stars(Records::default(), kanto), 1);
        assert_eq!(stars(fame, kanto), 2);
        assert_eq!(stars(Records::default(), national), 2, "the National dex holds the Kanto one");
        assert_eq!(stars(fame, national), 3);
        let minigames = Records { hall_of_fame: true, berries_picked: 200, jumps_in_row: 200 };
        assert_eq!(stars(minigames, national), 4);
        assert_eq!(stars(Records { berries_picked: 200, jumps_in_row: 199, ..fame }, national), 3, "both records count");
        assert_eq!(stars(Records { berries_picked: 199, jumps_in_row: 200, ..fame }, national), 3);
        assert_eq!(row(3), ("STARS".to_string(), "***".to_string()));
    }

    /// The card as the game gives it, from a save's own records (trainer_card.rs builds `Records` the same way): no star before the HALL OF FAME,
    /// one for entering it (`enter_hall_of_fame`, GAME_STAT_ENTERED_HOF), a second for the Kanto POKeDEX (150 kinds, MEW not needed);
    /// the National one is the third (the first test); the 200 berries and 200 jumps star is never given (their minigames are not in the game, `row` shows no star for 0).
    #[test]
    fn a_save_earns_its_stars_in_the_order_firered_counts_them() {
        let core = crate::core::Data::source();
        let mut state = crate::core::State::new(&core, 5, 9);
        let stars = |s: &crate::core::State| {
            stars(Records { hall_of_fame: s.hall_of_fame_entries() > 0, ..Default::default() }, |n| s.pokedex.caught_national(n))
        };
        assert_eq!(stars(&state), 0, "a new game");
        state.enter_hall_of_fame();
        assert_eq!(stars(&state), 1, "the HALL OF FAME");
        for species in 1..=150 {
            state.pokedex.set_caught(species, 1).unwrap();
        }
        assert_eq!(stars(&state), 2, "the Kanto POKeDEX without MEW");
        assert_eq!(row(0).1, "", "no stars, no marks");
    }
}

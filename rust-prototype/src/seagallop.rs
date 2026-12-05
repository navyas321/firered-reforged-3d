//! The SEAGALLOP ferry (seagallop.c, data/scripts/seagallop.inc): the answers of its specials and where each sailing lands. The scripts
//! are FireRed's own (`EventScript_SetSail`: a pause, a fade to black, `special DoSeagallopFerryScene`, `waitstate`); the ferry's scene
//! is the water scrolling for 140 frames under its sound, then the screen fades out and the player is set down at the destination.
//! The ferry's picture (the scrolling water and the boat with its wake) is a later piece: the screen is black for the crossing.
//!
//! The destinations the game has are Vermilion City, Cinnabar Island and the harbours of One, Two and Three Island; a sailing to another
//! place (the RAINBOW PASS's, NAVEL ROCK, BIRTH ISLAND) is never offered while their menus are closed (own_words.rs).

/// The origin and destination numbers (include/constants/seagallop.h): VAR_0x8004 and VAR_0x8006.
pub const VERMILION_CITY: u16 = 0;
pub const ONE_ISLAND: u16 = 1;
pub const TWO_ISLAND: u16 = 2;
pub const THREE_ISLAND: u16 = 3;
pub const FOUR_ISLAND: u16 = 4;
pub const FIVE_ISLAND: u16 = 5;
pub const SIX_ISLAND: u16 = 6;
pub const SEVEN_ISLAND: u16 = 7;
pub const CINNABAR_ISLAND: u16 = 8;
pub const NAVEL_ROCK: u16 = 9;
pub const BIRTH_ISLAND: u16 = 10;

/// The frames the ferry's water scrolls before the screen fades out (Task_Seagallop_1: `++task->data[1] == 140`).
pub const FERRY_FRAMES: u32 = 140;

/// "All aboard SEAGALLOP HI-SPEED ##": the boat's number (GetSeagallopNumber), by where it sails from and to.
pub fn number(origin: u16, destination: u16) -> u16 {
    let either = |n: u16| origin == n || destination == n;
    if either(CINNABAR_ISLAND) {
        return 1;
    }
    if either(VERMILION_CITY) {
        return 7;
    }
    if either(NAVEL_ROCK) {
        return 10;
    }
    if either(BIRTH_ISLAND) {
        return 12;
    }
    let among = |n: u16, set: &[u16]| set.contains(&n);
    if among(origin, &[ONE_ISLAND, TWO_ISLAND, THREE_ISLAND]) && among(destination, &[ONE_ISLAND, TWO_ISLAND, THREE_ISLAND]) {
        return 2;
    }
    if among(origin, &[FOUR_ISLAND, FIVE_ISLAND]) && among(destination, &[FOUR_ISLAND, FIVE_ISLAND]) {
        return 3;
    }
    if among(origin, &[SIX_ISLAND, SEVEN_ISLAND]) && among(destination, &[SIX_ISLAND, SEVEN_ISLAND]) {
        return 5;
    }
    6
}

/// The own script that sets the player down at a destination (own-scenes.json: a `warp` to sSeag's map and cell, by FireRed's own group
/// and number), none for a place the game does not have.
pub fn arrival_script(destination: u16) -> Option<&'static str> {
    match destination {
        VERMILION_CITY => Some("OwnScene_Seagallop_ToVermilion"),
        ONE_ISLAND => Some("OwnScene_Seagallop_ToOneIsland"),
        TWO_ISLAND => Some("OwnScene_Seagallop_ToTwoIsland"),
        THREE_ISLAND => Some("OwnScene_Seagallop_ToThreeIsland"),
        CINNABAR_ISLAND => Some("OwnScene_Seagallop_ToCinnabar"),
        _ => None,
    }
}

/// IsPlayerLeftOfVermilionSailor: the player stands in Vermilion City west of the pier (x under 24).
pub fn left_of_vermilion_sailor(map: &str, x: i32) -> bool {
    map == "vermilion" && x < 24
}

#[cfg(test)]
mod tests {
    use super::*;

    /// seagallop.c GetSeagallopNumber: Cinnabar's boat is 1, Vermilion's 7, the three islands' own 2.
    #[test]
    fn the_boats_are_numbered_as_firered_numbers_them() {
        assert_eq!(number(CINNABAR_ISLAND, ONE_ISLAND), 1);
        assert_eq!(number(ONE_ISLAND, CINNABAR_ISLAND), 1);
        assert_eq!(number(VERMILION_CITY, TWO_ISLAND), 7);
        assert_eq!(number(THREE_ISLAND, VERMILION_CITY), 7);
        assert_eq!(number(ONE_ISLAND, THREE_ISLAND), 2);
        assert_eq!(number(TWO_ISLAND, ONE_ISLAND), 2);
        assert_eq!(number(FOUR_ISLAND, FIVE_ISLAND), 3);
        assert_eq!(number(SIX_ISLAND, SEVEN_ISLAND), 5);
        assert_eq!(number(VERMILION_CITY, NAVEL_ROCK), 7, "Vermilion is checked before Navel Rock");
        assert_eq!(number(ONE_ISLAND, FIVE_ISLAND), 6);
    }

    /// The places the game has each have their arrival; the ones it does not have, none.
    #[test]
    fn the_places_the_game_has_have_their_arrival() {
        for n in [VERMILION_CITY, ONE_ISLAND, TWO_ISLAND, THREE_ISLAND, CINNABAR_ISLAND] {
            assert!(arrival_script(n).is_some(), "{n}");
        }
        for n in [FOUR_ISLAND, FIVE_ISLAND, SIX_ISLAND, SEVEN_ISLAND, NAVEL_ROCK, BIRTH_ISLAND, 11] {
            assert_eq!(arrival_script(n), None, "{n}");
        }
        assert!(left_of_vermilion_sailor("vermilion", 23) && !left_of_vermilion_sailor("vermilion", 24) && !left_of_vermilion_sailor("pallet", 3));
    }
}

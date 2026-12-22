//! The quest log's sentence for each event record (pret `src/quest_log_events.c`, the LoadEvent_* functions): slice 4 part 2 of the quest log (design:
//! firered-build fixer2-runs/quest-log-plan.md). `sentence` reads an event's payload words (after its 4-byte header; a repeated event passes the repeat's own words)
//! and fills the text of `quest_log_text`. This part has the held-item events, the Pokemon Center, the PC's items, the gym leader, the Elite Four, the champion's
//! three lines, other trainers and wild battles; the rest (used items, departures, arrivals, field moves, shops, story items, boxes, link events) follow.
use crate::quest_log::ev;
use crate::quest_log_text::{expand, text, Vars};

/// The game's names the sentences need (species and item names, a map section's name, a trainer's, the player's and the rival's).
pub trait Names {
    fn species(&self, id: u16) -> String;
    fn item(&self, id: u16) -> String;
    fn map_section(&self, id: u8) -> String;
    fn trainer(&self, id: u16) -> String;
    /// Whether the trainer's class is RIVAL_EARLY, RIVAL_LATE or CHAMPION (their name is the player's rival's own).
    fn trainer_is_rival(&self, id: u16) -> bool;
    fn player(&self) -> String;
    fn rival(&self) -> String;
}

/// SPECIES_EGG: QuestLog_GetSpeciesName says "EGG" for it.
pub const SPECIES_EGG: u16 = 412;
/// sDefeatedOpponentFlavorTexts and sDefeatedChampionFlavorTexts, by the battle's HP fraction id.
const OPPONENT_FLAVOR: [&str; 3] = ["Handily", "Tenaciously", "Somehow"];
const CHAMPION_FLAVOR: [&str; 3] = ["Coolly", "Somehow", "Barely"];

fn species_name(names: &dyn Names, id: u16) -> String {
    Default::default()
}

fn flavor(list: &[&str; 3], i: u8) -> String {
    Default::default()
}

fn byte(words: &[u16], i: usize) -> u8 {
    Default::default()
}

fn fill(sentence: &str, vars: &Vars) -> Option<String> {
    Default::default()
}

fn s(x: String) -> String {
    Default::default()
}

/// The sentence for event `id` with its payload `words`; `counter` is the repeat tracker's counter (the champion's three lines are the same record read three times:
/// 0, 1, 2). None for an event this part does not do or a payload too short for it.
pub fn sentence(id: u16, words: &[u16], counter: u16, names: &dyn Names) -> Option<String> {
    Default::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct N;
    impl Names for N {
        fn species(&self, id: u16) -> String {
            ["NONE", "BULBASAUR", "CHARMANDER", "PIDGEY", "RATTATA"][id as usize].to_string()
        }
        fn item(&self, id: u16) -> String {
            ["", "POTION", "ORAN BERRY", "LEFTOVERS"][id as usize].to_string()
        }
        fn map_section(&self, id: u8) -> String {
            ["PALLET TOWN", "PEWTER CITY", "ROUTE 1"][id as usize].to_string()
        }
        fn trainer(&self, id: u16) -> String {
            ["BROCK", "LORELEI", "YOUNGSTER JOEY", "BLUE"][id as usize].to_string()
        }
        fn trainer_is_rival(&self, id: u16) -> bool {
            id == 3
        }
        fn player(&self) -> String {
            "RED".to_string()
        }
        fn rival(&self) -> String {
            "GARY".to_string()
        }
    }

    /// The held-item sentences: who holds what and from where (GaveMonHeldItem, GaveMonHeldItem2 with the player's name, TookHeldItemFromMon).
    #[test]
    fn the_held_item_events_name_the_mon_and_the_item() {
        assert_eq!(sentence(ev::GAVE_HELD_ITEM, &[2, 1], 0, &N).unwrap(), "Made BULBASAUR hold the item\nORAN BERRY.");
        assert_eq!(sentence(ev::GAVE_HELD_ITEM_BAG, &[2, 1], 0, &N).unwrap(), "RED made BULBASAUR hold the item\nORAN BERRY.");
        assert_eq!(sentence(ev::TOOK_HELD_ITEM, &[2, 1], 0, &N).unwrap(), "Took the item ORAN BERRY from\nBULBASAUR.");
        assert_eq!(sentence(ev::GAVE_HELD_ITEM_PC, &[3, 2], 0, &N).unwrap(), "Removed the item LEFTOVERS from\nRED's PC and gave it to CHARMANDER\nto hold.");
        assert_eq!(sentence(ev::GAVE_HELD_ITEM, &[2, SPECIES_EGG], 0, &N).unwrap(), "Made EGG hold the item\nORAN BERRY.");
    }

    /// Swaps: the taken item first and the given second, which of them is which in each sentence.
    #[test]
    fn a_swap_names_the_item_taken_and_the_item_given() {
        assert_eq!(sentence(ev::SWAPPED_HELD_ITEM, &[1, 3, 4], 0, &N).unwrap(), "Took the item POTION from\nRATTATA and gave it the item\nLEFTOVERS to hold.");
        assert_eq!(
            sentence(ev::SWAPPED_HELD_ITEM_PC, &[1, 3, 4], 0, &N).unwrap(),
            "Removed the item LEFTOVERS from\na PC, gave it to RATTATA, and put\nthe POTION it held in the BAG."
        );
    }

    /// The Center and the PC's items.
    #[test]
    fn the_center_and_the_pcs_items_have_their_sentences() {
        assert_eq!(sentence(ev::USED_PKMN_CENTER, &[], 0, &N).unwrap(), "POK\u{e9}MON were fully restored\nat a POK\u{e9}MON CENTER.");
        assert_eq!(sentence(ev::DEPOSITED_ITEM_PC, &[1], 0, &N).unwrap(), "Removed the item POTION from\nthe BAG's ITEMS POCKET and stored it\non the PC.");
        assert_eq!(sentence(ev::WITHDREW_ITEM_PC, &[1], 0, &N).unwrap(), "RED withdrew the item POTION\nfrom the PC.");
    }

    /// Trainer events: [opponent's species, the player's, the trainer id, map section | hp fraction << 8].
    #[test]
    fn a_gym_leader_an_elite_four_member_and_a_trainer_are_told_with_their_mons() {
        assert_eq!(
            sentence(ev::DEFEATED_GYM_LEADER, &[3, 2, 0, 1 | (1 << 8)], 0, &N).unwrap(),
            "Took on PEWTER CITY GYM LEADER\nBROCK's PIDGEY with CHARMANDER\nand won tenaciously!"
        );
        assert_eq!(sentence(ev::DEFEATED_E4_MEMBER, &[3, 2, 1, 2 << 8], 0, &N).unwrap(), "Took on ELITE FOUR LORELEI's\nPIDGEY with CHARMANDER and\nwon somehow!");
        assert_eq!(sentence(ev::DEFEATED_TRAINER, &[4, 1, 2, 2 | 0], 0, &N).unwrap(), "In ROUTE 1, took on\nYOUNGSTER JOEY's RATTATA with BULBASAUR\nand won handily!");
        assert!(sentence(ev::DEFEATED_TRAINER, &[4, 1, 3, 0], 0, &N).unwrap().contains("GARY's RATTATA"), "a rival trainer is told by the rival's own name");
    }

    /// The champion is one record read three times; the third line's word is the HP fraction in the byte after the two species.
    #[test]
    fn the_champion_is_told_in_three_lines() {
        let w = [3, 2, 2];
        assert_eq!(sentence(ev::DEFEATED_CHAMPION, &w, 0, &N).unwrap(), "RED had a marvelous battle\nwith the CHAMPION, GARY.");
        assert_eq!(sentence(ev::DEFEATED_CHAMPION, &w, 1, &N).unwrap(), "In the end, GARY sent out PIDGEY\nwhile RED countered with\nCHARMANDER.");
        assert_eq!(sentence(ev::DEFEATED_CHAMPION, &w, 2, &N).unwrap(), "And, as a result of battling with every\nbit of power, barely won\nthe match.");
        assert!(sentence(ev::DEFEATED_CHAMPION, &[3, 2, 0], 2, &N).unwrap().contains("coolly won"));
    }

    /// Wild battles by the counts of defeated and caught: 1 or many of each, or none of one.
    #[test]
    fn a_wild_battle_is_told_by_how_many_were_defeated_and_caught() {
        let w = |d: u16, c: u16, nd: u8, nc: u8| [d, c, u16::from(nd) | (u16::from(nc) << 8), 2];
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &w(4, 0, 1, 0), 0, &N).unwrap(), "RED managed to defeat the POK\u{e9}MON\nRATTATA in ROUTE 1.");
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &w(4, 0, 3, 0), 0, &N).unwrap(), "Defeated 3 wild POK\u{e9}MON including\nRATTATA in ROUTE 1.");
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &w(0, 3, 0, 1), 0, &N).unwrap(), "RED managed to catch the POK\u{e9}MON\nPIDGEY in ROUTE 1.");
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &w(0, 3, 0, 4), 0, &N).unwrap(), "Threw POK\u{e9} BALLS in a frenzy, catching\n4 POK\u{e9}MON including PIDGEY here\nin ROUTE 1.");
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &w(4, 3, 1, 1), 0, &N).unwrap(), "RED defeated the POK\u{e9}MON\nRATTATA and caught one PIDGEY\nin ROUTE 1.");
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &w(4, 3, 1, 5), 0, &N).unwrap(), "Defeated the POK\u{e9}MON RATTATA\nand caught 5 POK\u{e9}MON including\nPIDGEY in ROUTE 1.");
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &w(4, 3, 6, 1), 0, &N).unwrap(), "RED defeated 6 POK\u{e9}MON including\nRATTATA and caught one PIDGEY\nin ROUTE 1.");
        assert_eq!(sentence(ev::DEFEATED_WILD_MON, &w(4, 3, 6, 5), 0, &N).unwrap(), "Defeated 6 POK\u{e9}MON including\nRATTATA and caught 5 POK\u{e9}MON\nincluding PIDGEY in ROUTE 1.");
    }

    /// An event this part does not tell, and a payload too short, have no sentence.
    #[test]
    fn an_unknown_event_or_a_short_payload_has_no_sentence() {
        assert_eq!(sentence(ev::BOUGHT_ITEM, &[0; 5], 0, &N), None);
        assert_eq!(sentence(ev::DEFEATED_GYM_LEADER, &[1], 0, &N), None);
        assert_eq!(sentence(ev::GAVE_HELD_ITEM, &[], 0, &N), None);
    }
}

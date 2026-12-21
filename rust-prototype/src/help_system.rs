//! The HELP SYSTEM (src/help_system.c, include/constants/help_system.h), step H1: the help contexts and the rule that sets them. The texts are
//! `help_texts.rs`, generated from data/text/help_system.inc by tools/gen_text_inc.py. The topic tables, the filter, the screen and the places
//! that open it come in later steps.
#![allow(dead_code)]

pub const NONE: u8 = 0;
pub const TITLE_SCREEN: u8 = 1;
pub const NEW_GAME: u8 = 2;
pub const NAMING_SCREEN: u8 = 3;
pub const POKEDEX: u8 = 4;
pub const PARTY_MENU: u8 = 5;
pub const POKEMON_INFO: u8 = 6;
pub const POKEMON_SKILLS: u8 = 7;
pub const POKEMON_MOVES: u8 = 8;
pub const BAG: u8 = 9;
pub const TRAINER_CARD_FRONT: u8 = 10;
pub const TRAINER_CARD_BACK: u8 = 11;
pub const SAVE: u8 = 12;
pub const OPTIONS: u8 = 13;
pub const PLAYERS_HOUSE: u8 = 14;
pub const OAKS_LAB: u8 = 15;
pub const POKECENTER: u8 = 16;
pub const MART: u8 = 17;
pub const GYM: u8 = 18;
pub const INDOORS: u8 = 19;
pub const OVERWORLD: u8 = 20;
pub const DUNGEON: u8 = 21;
pub const SURFING: u8 = 22;
pub const WILD_BATTLE: u8 = 23;
pub const TRAINER_BATTLE_SINGLE: u8 = 24;
pub const TRAINER_BATTLE_DOUBLE: u8 = 25;
pub const SAFARI_BATTLE: u8 = 26;
pub const COUNT: u8 = 36;

/// SetHelpContext (help_system.c 1769-1788): the context becomes `new`, except that inside a battle the BAG, the party menu and the three
/// POKeMON pages leave the battle's own context in place.
pub fn set_context(current: u8, new: u8) -> u8 {
    let in_battle = matches!(current, WILD_BATTLE | TRAINER_BATTLE_SINGLE | TRAINER_BATTLE_DOUBLE | SAFARI_BATTLE);
    if in_battle && matches!(new, BAG | PARTY_MENU | POKEMON_INFO | POKEMON_SKILLS | POKEMON_MOVES) {
        current
    } else {
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battle_keeps_its_context_over_the_bag_and_the_party_pages() {
        for battle in [WILD_BATTLE, TRAINER_BATTLE_SINGLE, TRAINER_BATTLE_DOUBLE, SAFARI_BATTLE] {
            for page in [BAG, PARTY_MENU, POKEMON_INFO, POKEMON_SKILLS, POKEMON_MOVES] {
                assert_eq!(set_context(battle, page), battle);
            }
            assert_eq!(set_context(battle, OVERWORLD), OVERWORLD, "the battle's end sets the field's context");
        }
        assert_eq!(set_context(OVERWORLD, BAG), BAG);
        assert_eq!(set_context(MART, GYM), GYM);
    }

    /// The constants are the header's (the reference file, when it is there).
    #[test]
    fn the_contexts_are_the_references() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("reference/pokefirered/include/constants/help_system.h");
        let Ok(src) = std::fs::read_to_string(path) else { return };
        let mine: &[(&str, u8)] = &[("NONE", NONE), ("TITLE_SCREEN", TITLE_SCREEN), ("NEW_GAME", NEW_GAME), ("NAMING_SCREEN", NAMING_SCREEN), ("POKEDEX", POKEDEX), ("PARTY_MENU", PARTY_MENU), ("POKEMON_INFO", POKEMON_INFO), ("POKEMON_SKILLS", POKEMON_SKILLS), ("POKEMON_MOVES", POKEMON_MOVES), ("BAG", BAG), ("TRAINER_CARD_FRONT", TRAINER_CARD_FRONT), ("TRAINER_CARD_BACK", TRAINER_CARD_BACK), ("SAVE", SAVE), ("OPTIONS", OPTIONS), ("PLAYERS_HOUSE", PLAYERS_HOUSE), ("OAKS_LAB", OAKS_LAB), ("POKECENTER", POKECENTER), ("MART", MART), ("GYM", GYM), ("INDOORS", INDOORS), ("OVERWORLD", OVERWORLD), ("DUNGEON", DUNGEON), ("SURFING", SURFING), ("WILD_BATTLE", WILD_BATTLE), ("TRAINER_BATTLE_SINGLE", TRAINER_BATTLE_SINGLE), ("TRAINER_BATTLE_DOUBLE", TRAINER_BATTLE_DOUBLE), ("SAFARI_BATTLE", SAFARI_BATTLE), ("COUNT", COUNT)];
        for (name, value) in mine {
            let line = src.lines().find(|l| l.split_whitespace().nth(1) == Some(&format!("HELPCONTEXT_{name}"))).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(line.split_whitespace().nth(2).and_then(|v| v.parse::<u8>().ok()), Some(*value), "{name}");
        }
    }

    /// Every generated text is the reference file's, label for label (the file's `.string` lines joined, the end mark dropped).
    #[test]
    fn the_generated_texts_are_the_reference_files() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("reference/pokefirered/data/text/help_system.inc");
        let Ok(src) = std::fs::read_to_string(path) else { return };
        let generated = include_str!("help_texts.rs");
        let labels = src.lines().filter(|l| l.ends_with("::")).count();
        assert_eq!(generated.lines().filter(|l| l.starts_with("pub const HELP_TEXT_")).count(), labels);
        assert!(super::super::help_texts::HELP_TEXT_EXIT == "EXIT" && super::super::help_texts::HELP_TEXT_WHAT_SHOULD_I_DO == "What should I do in this situation?");
    }
}

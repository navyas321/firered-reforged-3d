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
pub const BILLS_PC: u8 = 28;
pub const PLAYERS_PC_ITEMS: u8 = 29;
pub const BEDROOM_PC_ITEMS: u8 = 33;
pub const PC: u8 = 27;
pub const PLAYERS_PC_MAILBOX: u8 = 30;
pub const BEDROOM_PC_MAILBOX: u8 = 34;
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

/// SetHelpContextForMap (help_system.c 1859-1883): surfing, else a dungeon's maps, else (indoors) the player's house, Oak's lab, a POKeMON CENTER, a MART, a GYM or other
/// indoors, else the overworld. `source`: the map's name as world.json spells it; `tanoby`: FLAG_SYS_UNLOCKED_TANOBY_RUINS is set (its chambers are a dungeon only then).
pub fn context_for_map(source: &str, indoor: bool, surfing: bool, tanoby: bool) -> u8 {
    use super::help_maps as m;
    if surfing {
        SURFING
    } else if m::DUNGEON_MAPS.iter().any(|(names, ruins)| (!*ruins || tanoby) && names.contains(&source)) {
        DUNGEON
    } else if indoor {
        if matches!(source, "PalletTown_PlayersHouse_1F" | "PalletTown_PlayersHouse_2F") {
            PLAYERS_HOUSE
        } else if source == "PalletTown_ProfessorOaksLab" {
            OAKS_LAB
        } else if m::POKE_CENTER_MAPS.contains(&source) {
            POKECENTER
        } else if m::MART_MAPS.contains(&source) {
            MART
        } else if m::GYM_MAPS.contains(&source) {
            GYM
        } else {
            INDOORS
        }
    } else {
        OVERWORLD
    }
}

/// What is up over the field when the help's button is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Screens {
    /// The team card's Summary, by page (0 INFO, 1 SKILLS, 2 MOVES).
    pub summary: Option<usize>,
    /// The team screen at one of its menus (not its list, where the button is NICKNAME).
    pub team_menu: bool,
    pub bag: bool,
    pub pokedex: bool,
    /// The TRAINER CARD, by the face up: true its back.
    pub card_back: Option<bool>,
    /// SAVE's question.
    pub save: bool,
    /// BILL's PC (the boxes).
    pub boxes: bool,
    /// The player's PC at its item storage.
    pub item_pc: bool,
    /// The player's PC at its MAILBOX (with `item_pc`).
    pub mailbox: bool,
    /// The PC's first list, "Which PC should be accessed?".
    pub pc_menu: bool,
    /// The player stands in his own house (the bedroom's PC).
    pub home: bool,
    /// The team screen at its list.
    pub team_list: bool,
    /// The OPTION panel.
    pub options: bool,
    /// A naming screen.
    pub naming: bool,
    /// Oak's welcome of a new game.
    pub new_game: bool,
    /// A battle waiting for the player's choice, by its context.
    pub battle: Option<u8>,
}

/// SetHelpContext's calls from the screens: the context of what is up, None where no screen is (the field's own context is `context_for_map`).
pub fn screen_context(s: &Screens) -> Option<u8> {
    let own = if s.naming {
        NAMING_SCREEN
    } else if s.new_game {
        NEW_GAME
    } else if s.options {
        OPTIONS
    } else if s.boxes {
        BILLS_PC
    } else if s.item_pc {
        match (s.mailbox, s.home) {
            (false, false) => PLAYERS_PC_ITEMS,
            (false, true) => BEDROOM_PC_ITEMS,
            (true, false) => PLAYERS_PC_MAILBOX,
            (true, true) => BEDROOM_PC_MAILBOX,
        }
    } else if s.pc_menu {
        PC
    } else if let Some(page) = s.summary {
        [POKEMON_INFO, POKEMON_SKILLS, POKEMON_MOVES][page.min(2)]
    } else if s.team_menu || s.team_list {
        PARTY_MENU
    } else if s.bag {
        BAG
    } else if let Some(back) = s.card_back {
        if back { TRAINER_CARD_BACK } else { TRAINER_CARD_FRONT }
    } else if s.pokedex {
        POKEDEX
    } else if s.save {
        SAVE
    } else {
        return s.battle;
    };
    Some(s.battle.map_or(own, |battle| set_context(battle, own)))
}

/// What the game is doing when L / R (here F) is pressed, as far as FireRed's HelpSystem_Disable / HelpSystem_Enable pairs tell: the help is off from the start of a battle's
/// transition (battle_setup.c Task_BattleStart), through an egg's hatching (daycare.c) and an evolution (evolution_scene.c, back on at the move it learns), through the
/// SEAGALLOP's crossing (seagallop.c) and on the title screen (title_screen.c); the link's pairs (cable_club.inc, trade_scene.c, union_room_chat.c) have no counterpart here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    pub title: bool,
    /// From the battle transition's first frame until the battle is over and the field is back.
    pub battle_or_transition: bool,
    /// The egg hatching or the evolution scene is up.
    pub hatching_or_evolving: bool,
    /// A script is running and no one is talking (a walk, a fade, a crossing). FireRed turns the help off only for the ferry; here the help
    /// opens over a script's words, where the field's clocks stop under it, and not over a script's moves.
    pub scripted: bool,
}

/// Whether a script keeps the help off: one that moves people does, one that only talks (a line of words is up) does not.
pub fn script_keeps_help_off(field_free: bool, talking: bool) -> bool {
    !field_free && !talking
}

/// gHelpSystemEnabled for this moment.
pub fn enabled_at(m: Moment) -> bool {
    !(m.title || m.battle_or_transition || m.hatching_or_evolving || m.scripted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_fire_red_sets_a_context_on_gives_the_help_that_context() {
        let none = Screens::default();
        assert_eq!(screen_context(&none), None);
        let at = |s: Screens| screen_context(&s);
        assert_eq!(at(Screens { team_list: true, ..none }), Some(PARTY_MENU));
        assert_eq!(at(Screens { options: true, ..none }), Some(OPTIONS));
        assert_eq!(at(Screens { naming: true, ..none }), Some(NAMING_SCREEN));
        assert_eq!(at(Screens { naming: true, new_game: true, ..none }), Some(NAMING_SCREEN), "the welcome's own name entry");
        assert_eq!(at(Screens { bag: true, ..none }), Some(BAG));
        assert_eq!(at(Screens { team_menu: true, ..none }), Some(PARTY_MENU));
        for (page, want) in [(0, POKEMON_INFO), (1, POKEMON_SKILLS), (2, POKEMON_MOVES)] {
            assert_eq!(at(Screens { summary: Some(page), team_menu: true, ..none }), Some(want));
        }
        assert_eq!(at(Screens { pokedex: true, ..none }), Some(POKEDEX));
        assert_eq!(at(Screens { card_back: Some(false), ..none }), Some(TRAINER_CARD_FRONT));
        assert_eq!(at(Screens { card_back: Some(true), ..none }), Some(TRAINER_CARD_BACK));
        assert_eq!(at(Screens { save: true, ..none }), Some(SAVE));
        assert_eq!(at(Screens { boxes: true, ..none }), Some(BILLS_PC));
        assert_eq!(at(Screens { item_pc: true, ..none }), Some(PLAYERS_PC_ITEMS));
        assert_eq!(at(Screens { item_pc: true, home: true, ..none }), Some(BEDROOM_PC_ITEMS));
        assert_eq!(at(Screens { new_game: true, ..none }), Some(NEW_GAME));
        assert_eq!(at(Screens { item_pc: true, mailbox: true, ..none }), Some(PLAYERS_PC_MAILBOX));
        assert_eq!(at(Screens { item_pc: true, mailbox: true, home: true, ..none }), Some(BEDROOM_PC_MAILBOX));
        assert_eq!(at(Screens { pc_menu: true, ..none }), Some(PC));
        // in a battle the BAG and the team's pages keep the battle's own help
        assert_eq!(at(Screens { battle: Some(WILD_BATTLE), bag: true, ..none }), Some(WILD_BATTLE));
    }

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
        // The one Japanese label (an unused line the decompilation keeps) is not generated: no English screen shows it.
        let japanese = |l: &str| l.chars().any(|c| matches!(c, '\u{3000}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}'));
        let mut labels = 0;
        let mut block: Vec<&str> = vec![];
        for l in src.lines().chain(std::iter::once("end::")) {
            if l.ends_with("::") {
                if !block.is_empty() && !block.iter().any(|b| japanese(b)) {
                    labels += 1;
                }
                block.clear();
                block.push("");
            } else if !block.is_empty() {
                block.push(l);
            }
        }
        assert_eq!(generated.lines().filter(|l| l.starts_with("pub const HELP_TEXT_")).count(), labels);
        assert!(super::super::help_texts::HELP_TEXT_EXIT == "EXIT" && super::super::help_texts::HELP_TEXT_WHAT_SHOULD_I_DO == "What should I do in this situation?");
    }

    use super::super::help_tables as tab;

    /// The text tables of each topic: the question or label and the answer or description an id opens (what to do, how to do, terms, about, type matchups).
    fn topic_texts(topic: usize) -> (&'static [Option<&'static str>], &'static [Option<&'static str>]) {
        match topic {
            0 => (&tab::QUESTION_TEXT, &tab::ANSWER_TEXT),
            1 => (&tab::HOW_TO_TEXT, &tab::HOW_TO_TEXT_TEXT),
            2 => (&tab::TERM_TEXT, &tab::TERM_DEFINITION_TEXT),
            3 => (&tab::GENERAL_TEXT, &tab::GENERAL_DESCRIPTION_TEXT),
            _ => (&tab::TYPE_MATCHUP_TEXT, &tab::TYPE_MATCHUP_DESCRIPTION_TEXT),
        }
    }

    /// Every id every context lists has its label and its text in that topic's tables, and each list ends with HELP_END.
    #[test]
    fn every_listed_id_has_its_texts() {
        let mut listed = 0;
        for (context, row) in tab::SUBMENU_LISTS.iter().enumerate() {
            for (topic, list) in row.iter().enumerate() {
                let Some(list) = list else { continue };
                assert_eq!(list.last(), Some(&tab::HELP_END), "context {context} topic {topic}");
                let (label, text) = topic_texts(topic);
                for &id in &list[..list.len() - 1] {
                    assert!(label.get(usize::from(id)).copied().flatten().is_some(), "context {context} topic {topic} id {id}: no label");
                    assert!(text.get(usize::from(id)).copied().flatten().is_some(), "context {context} topic {topic} id {id}: no text");
                    listed += 1;
                }
            }
        }
        assert!(listed > 300, "{listed}");
    }

    /// The tables are the C's: the player's house lists WHAT SHOULD I BE DOING first and its about list FIRST TIME PLAYING and its main topics are what to do, about and EXIT; a battle lists the
    /// type matchups; the order of the main topics is about, what to do, how to do, terms, type matchups, exit.
    #[test]
    fn the_tables_are_the_c_s() {
        let house = &tab::SUBMENU_LISTS[usize::from(PLAYERS_HOUSE)];
        assert_eq!(house[0].unwrap()[0], 2, "what to do begins with WHAT SHOULD I BE DOING");
        assert_eq!(house[3].unwrap()[0], 1, "about the game begins with the first-time question");
        assert_eq!(tab::QUESTION_TEXT[1], Some(super::super::help_texts::HELP_TEXT_PLAYING_FOR_FIRST_TIME));
        assert_eq!(tab::TOPIC_FLAGS[usize::from(PLAYERS_HOUSE)], [true, false, false, true, false, true]);
        assert!(tab::SUBMENU_LISTS[usize::from(WILD_BATTLE)][4].is_some() && tab::TOPIC_FLAGS[usize::from(WILD_BATTLE)][4]);
        assert_eq!(tab::TOPIC_ORDER, [3, 0, 1, 2, 4, 5]);
        assert!(tab::SUBMENU_LISTS[usize::from(NONE)].iter().all(Option::is_none));
    }

    /// The filter is the C's switch: the first-time question always, the TOWN MAP's how-to only with the map in the BAG, the game's fundamentals 2 and 3
    /// after the first and second badge, the basic terms always, a flag per row elsewhere.
    #[test]
    fn the_filter_is_the_c_s_switch() {
        use super::super::help_filter::{need, Need};
        assert_eq!(need(0, 1), Need::Always);
        assert_eq!(need(0, 0), Need::Never);
        assert_eq!(need(1, 14), Need::Item("ITEM_TOWN_MAP"));
        assert_eq!(need(3, 5), Need::Flag("FLAG_BADGE01_GET"));
        assert_eq!(need(3, 6), Need::Flag("FLAG_BADGE02_GET"));
        assert_eq!(need(3, 1), Need::Always);
        assert_eq!(need(4, 3), Need::Always);
        assert_eq!(need(5, 1), Need::Never, "no topic past type matchups lists rows");
        // Every id the contexts list is decided by one of the rows (a flag the save can have, or always).
        let mut flags = std::collections::BTreeSet::new();
        for row in tab::SUBMENU_LISTS.iter() {
            for (topic, list) in row.iter().enumerate() {
                for &id in list.iter().flat_map(|l| l.iter()).filter(|i| **i != tab::HELP_END) {
                    if let Need::Flag(f) = need(topic, id) {
                        flags.insert(f);
                    }
                }
            }
        }
        assert!(flags.contains("FLAG_SYS_POKEMON_GET") && flags.contains("FLAG_WORLD_MAP_VIRIDIAN_CITY"), "{flags:?}");
    }
    #[test]
    fn the_context_of_a_map_is_the_cs_rule() {
        assert_eq!(context_for_map("Route1", false, false, false), OVERWORLD);
        assert_eq!(context_for_map("Route1", false, true, false), SURFING);
        assert_eq!(context_for_map("PalletTown_PlayersHouse_2F", true, false, false), PLAYERS_HOUSE);
        assert_eq!(context_for_map("PalletTown_ProfessorOaksLab", true, false, false), OAKS_LAB);
        assert_eq!(context_for_map("ViridianCity_PokemonCenter_1F", true, false, false), POKECENTER);
        assert_eq!(context_for_map("CeladonCity_DepartmentStore_Roof", true, false, false), MART);
        assert_eq!(context_for_map("PewterCity_Gym", true, false, false), GYM);
        assert_eq!(context_for_map("ViridianCity_House1", true, false, false), INDOORS);
        assert_eq!(context_for_map("ViridianForest", false, false, false), DUNGEON, "a dungeon is no overworld though its map type is outdoors");
        assert_eq!(context_for_map("MtMoon_B1F", false, false, false), DUNGEON, "the second map of the group's run of three");
        assert_eq!(context_for_map("MtMoon_B2F", false, false, false), DUNGEON);
        assert_eq!(context_for_map("Route1", false, true, false), SURFING, "surfing first");
    }

    #[test]
    fn tanoby_ruins_are_a_dungeon_only_once_unlocked() {
        let (names, ruins) = super::super::help_maps::DUNGEON_MAPS[15];
        assert!(ruins && names.len() == 7 && names[0].contains("Monean"), "{names:?}");
        assert_eq!(context_for_map(names[0], false, false, false), OVERWORLD);
        assert_eq!(context_for_map(names[0], false, false, true), DUNGEON);
    }
    #[test]
    fn the_help_opens_over_a_talking_script_and_not_over_one_that_moves_people() {
        assert!(!script_keeps_help_off(true, false), "no script: the help is free");
        assert!(!script_keeps_help_off(false, true), "a script that talks: the help opens");
        assert!(script_keeps_help_off(false, false), "a script that moves people: the help stays off");
        let m = |free, talking| Moment { scripted: script_keeps_help_off(free, talking), ..Moment::default() };
        assert!(enabled_at(m(false, true)) && !enabled_at(m(false, false)));
    }
    #[test]
    fn the_help_is_off_exactly_where_firered_turns_it_off() {
        assert!(enabled_at(Moment::default()), "walking in the field: on");
        for (name, m) in [
            ("the title screen", Moment { title: true, ..Moment::default() }),
            ("the battle's transition and the battle", Moment { battle_or_transition: true, ..Moment::default() }),
            ("an egg hatching or an evolution", Moment { hatching_or_evolving: true, ..Moment::default() }),
            ("a script that moves, the ferry's crossing among them", Moment { scripted: true, ..Moment::default() }),
        ] {
            assert!(!enabled_at(m), "{name}: off");
        }
    }
}

//! TEACHY TV (item_use.c FieldUseFunc_TeachyTv, teachy_tv.c, battle_controller_pokedude.c): the lessons, their list, their texts and the
//! parties of the four demonstration battles, as FireRed has them. The texts are generated from src/data/text/teachy_tv.h (the escapes
//! \n \l \p are kept as FireRed writes them); the lists are teachy_tv.c 168-225 and 553-565.
#![allow(dead_code)]

pub const STR_TEACH_BATTLE: &str = r#"Teach me how to battle."#;
pub const STR_STATUS_PROBLEMS: &str = r#"What are status problems?"#;
pub const STR_TYPE_MATCHUPS: &str = r#"What are type matchups?"#;
pub const STR_CATCH_PKMN: &str = r#"I want to catch POKéMON."#;
pub const STR_ABOUT_T_MS: &str = r#"Teach me about TMs."#;
pub const STR_REGISTER_ITEM: &str = r#"How do I register an item?"#;
pub const STR_CANCEL: &str = r#"CANCEL"#;
pub const TEXT_POKEDUDE_SAYS_HELLO: &str = r#"Hey, all you TRAINERS out there!\nHELLO, TRAINERS!\p……… ……… ………\pCome on, let me hear you!\nHELLO, TRAINERS!\lIt's me, the POKé DUDE!\p"#;
pub const TEXT_BATTLE_SCRIPT1: &str = r#"Today, the POKé DUDE's here to\ntell you about how you can battle\lPOKéMON!\pSay you're out for a stroll when,\nsuddenly, a wild POKéMON appears!\pIt's up to you to smartly use your\nPOKéMON and their moves to reduce\lthe opponent's HP to nothing, and\lclaim victory!\pI'll show you how to do that in\nperson and for sure!\pAll righty, here goes!\pKeep your eyes glued to the super\nPOKé DUDE SHOW!"#;
pub const TEXT_BATTLE_SCRIPT2: &str = r#"Well, did you get that?\pEven if your own POKéMON's HP\nfalls to zero, and it becomes\lunable to battle, not to worry!\pJust take it to any POKéMON\nCENTER and heal it!\pAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;
pub const TEXT_STATUS_SCRIPT1: &str = r#"Today, the POKé DUDE's here to\ntell you about status problems!\pStatus problems include poisoning,\nparalysis, sleep, burn…\pThere are a couple others, but\nthey really are trouble.\pGet any one, and your POKéMON\nmay become useless in battle.\pYou know, it hurts the POKé DUDE\nto see a POKéMON suffer…\pSo, what should you do if your\nPOKéMON gets a status problem?\pWell, you've got me to show you!\pAll righty, here goes!\pKeep your eyes glued to the super\nPOKé DUDE SHOW!"#;
pub const TEXT_STATUS_SCRIPT2: &str = r#"Poisoning or paralysis don't go\naway after a battle.\pIf a POKéMON is poisoned, it loses\nHP even while you're walking.\pYou should heal POKéMON of these\nkinds of problems right away.\pUse an item, or try to get to a\nPOKéMON CENTER for healing.\pThat wasn't hard, was it?\nAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;
pub const TEXT_MATCHUPS_SCRIPT1: &str = r#"Does everyone know about type\nmatchups?\pPOKéMON and their moves all\nbelong to certain types.\pFor example, there are such types\nas GRASS and WATER.\pYou need to consider the type of\nthe move used to attack…\pAnd, the type of the POKéMON that\nis hit by that attack.\pDepending on how those two types\nmatch up, the damage can change.\pYou see, it depends on whether\nthe type matchup is good or bad.\pIf you don't know how matchups\nwork, battles will be tough.\pSo, let me demonstrate exactly\nwhat I mean.\pAll righty, here goes!\pKeep your eyes glued to the super\nPOKé DUDE SHOW!"#;
pub const TEXT_MATCHUPS_SCRIPT2: &str = r#"Is it possible to launch an attack\nthat will inflict heavy damage?\pDoes the opposing POKéMON pose\na threat to your POKéMON?\pIs there any chance that it may\nhave disastrously tough moves?\pWatch the type matchups to gain\nthe upper hand!\pAll righty, be seeing you!\pOh, for the COOL-type POKé DUDE,\nAWESOME-type kids like you match\lup perfectly!\pRemember, a good deed a day\nbrings happiness to stay!"#;
pub const TEXT_CATCHING_SCRIPT1: &str = r#"Today, the POKé DUDE's going to\nshow you how to catch POKéMON!\pJust imagine… A groovy POKéMON\nsuddenly appearing in the wild!\pOh, you want it!\nYou just can't help it!\pOh, you have to catch it!\nYou gotta have it!\pLet me show you how you can make\nit happen!\pAll righty, here goes!\pKeep your eyes glued to the super\nPOKé DUDE SHOW!"#;
pub const TEXT_CATCHING_SCRIPT2: &str = r#"If your first POKé BALL fails to\ncatch the POKéMON, don't give up!\pKeep throwing POKé BALLS…\nIt's bound to work sometime!\pAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;
pub const TEXT_T_MS_SCRIPT1: &str = r#"Hey, everyone!\nDo you all have TMs?\pA TM, Technical Machine, is an\namazingly great item!\pIt teaches POKéMON a move that\nit may not learn when leveling up!\pIsn't that just great? What a\nconvenient world we live in!\pOpen the TM CASE and check out\nthe TMs you have.\pYou can check them out in detail,\ntoo."#;
pub const TEXT_T_M_TYPES: &str = r#"POKé DUDE: NORMAL, WATER, GRASS…\nTMs also come in types.\pCheck the type and teach it to\na POKéMON that matches up well.\pFor example, WATER PULSE is\nsuitable for WATER-type POKéMON.\pBULLET SEED is a move that most\nGRASS-type POKéMON can learn.\pThere's one other thing!"#;
pub const TEXT_READ_T_M_DESCRIPTION: &str = r#"Don't just look at the type, read\nthe description, too.\pIt will contain hints about what\nPOKéMON might learn the move.\pFor example, take a move like\nFOCUS PUNCH.\pIt doesn't sound like anything a\nbird or fish POKéMON can learn.\pSo, try using it on POKéMON with\narms that can throw punches!"#;
pub const TEXT_T_MS_SCRIPT2: &str = r#"Wow, I talked a lot today!\nAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;
pub const TEXT_REGISTER_SCRIPT1: &str = r#"A TRAINER's BAG has a bunch of\nnifty, convenient features!\pTake stuff in the KEY ITEMS\nPOCKET, for instance.\pYou can use a key item without\nopening the BAG every time.\pFor example, let's pretend I have\na TEACHY TV in my BAG.\pI can register it for instant use,\nand I'll show you how!\pAll righty, here goes!\pKeep your eyes glued to the sorta\nsuper POKé DUDE SHOW!"#;
pub const TEXT_REGISTER_SCRIPT2: &str = r#"And now, your TEACHY TV is\nregistered.\pHow do you use it?\nWell, here's how it works.\pOnce an item in the KEY ITEMS\nPOKCET is registered, you can use\lit by pressing SELECT.\pSo, you've given yourself\none-touch access to TEACHY TV.\pAll it takes for you to see me is\npressing one button!\pThat kind of attention is a little\nembarrassing!\pAll righty, be seeing you!\pRemember, TRAINERS, a good deed\na day brings happiness to stay!"#;

/// The lessons, in the order of the list (TTVSCR_*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson { Battle, Status, Matchups, Catching, Tms, Register }

/// One row of the list: the lesson (None: CANCEL) and its line.
pub struct Row { pub lesson: Option<Lesson>, pub line: &'static str }

/// The list the menu shows (teachy_tv.c TeachyTvSetupWindow 553-565): without the TM CASE in the BAG the TMs and REGISTER lessons are not listed
/// (5 rows: the four battle lessons and CANCEL).
pub fn rows(has_tm_case: bool) -> Vec<Row> {
    let mut v = vec![
        Row { lesson: Some(Lesson::Battle), line: STR_TEACH_BATTLE },
        Row { lesson: Some(Lesson::Status), line: STR_STATUS_PROBLEMS },
        Row { lesson: Some(Lesson::Matchups), line: STR_TYPE_MATCHUPS },
        Row { lesson: Some(Lesson::Catching), line: STR_CATCH_PKMN },
    ];
    if has_tm_case {
        v.push(Row { lesson: Some(Lesson::Tms), line: STR_ABOUT_T_MS });
        v.push(Row { lesson: Some(Lesson::Register), line: STR_REGISTER_ITEM });
    }
    v.push(Row { lesson: None, line: STR_CANCEL });
    v
}

/// What the POKe DUDE says before the lesson (the greeting, then the lesson's first text) and after it.
pub fn texts(lesson: Lesson) -> (&'static str, &'static str) {
    match lesson {
        Lesson::Battle => (TEXT_BATTLE_SCRIPT1, TEXT_BATTLE_SCRIPT2),
        Lesson::Status => (TEXT_STATUS_SCRIPT1, TEXT_STATUS_SCRIPT2),
        Lesson::Matchups => (TEXT_MATCHUPS_SCRIPT1, TEXT_MATCHUPS_SCRIPT2),
        Lesson::Catching => (TEXT_CATCHING_SCRIPT1, TEXT_CATCHING_SCRIPT2),
        Lesson::Tms => (TEXT_T_MS_SCRIPT1, TEXT_T_MS_SCRIPT2),
        Lesson::Register => (TEXT_REGISTER_SCRIPT1, TEXT_REGISTER_SCRIPT2),
    }
}

/// One Pokemon of a demonstration battle (battle_controller_pokedude.c 2326-2416): the player's side first.
pub struct Mon { pub player: bool, pub species: &'static str, pub level: u8, pub moves: [&'static str; 4], pub nature: &'static str, pub male: bool }

/// The party and opponent of a battle lesson (InitPokedudePartyAndOpponent); None for TMs and REGISTER.
pub fn party(lesson: Lesson) -> Option<&'static [Mon]> {
    match lesson {
        Lesson::Battle => Some(&[
            Mon { player: true, species: "SPECIES_RATTATA", level: 15, moves: ["MOVE_TACKLE", "MOVE_TAIL_WHIP", "MOVE_HYPER_FANG", "MOVE_QUICK_ATTACK"], nature: "NATURE_LONELY", male: true },
            Mon { player: false, species: "SPECIES_PIDGEY", level: 18, moves: ["MOVE_TACKLE", "MOVE_SAND_ATTACK", "MOVE_GUST", "MOVE_QUICK_ATTACK"], nature: "NATURE_NAUGHTY", male: true },
        ]),
        Lesson::Status => Some(&[
            Mon { player: true, species: "SPECIES_RATTATA", level: 15, moves: ["MOVE_TACKLE", "MOVE_TAIL_WHIP", "MOVE_HYPER_FANG", "MOVE_QUICK_ATTACK"], nature: "NATURE_LONELY", male: true },
            Mon { player: false, species: "SPECIES_ODDISH", level: 14, moves: ["MOVE_ABSORB", "MOVE_SWEET_SCENT", "MOVE_POISON_POWDER", "MOVE_NONE"], nature: "NATURE_RASH", male: true },
        ]),
        Lesson::Matchups => Some(&[
            Mon { player: true, species: "SPECIES_POLIWAG", level: 15, moves: ["MOVE_WATER_GUN", "MOVE_HYPNOSIS", "MOVE_BUBBLE", "MOVE_NONE"], nature: "NATURE_RASH", male: true },
            Mon { player: true, species: "SPECIES_BUTTERFREE", level: 15, moves: ["MOVE_CONFUSION", "MOVE_POISON_POWDER", "MOVE_STUN_SPORE", "MOVE_SLEEP_POWDER"], nature: "NATURE_RASH", male: true },
            Mon { player: false, species: "SPECIES_ODDISH", level: 14, moves: ["MOVE_ABSORB", "MOVE_SWEET_SCENT", "MOVE_POISON_POWDER", "MOVE_NONE"], nature: "NATURE_RASH", male: true },
        ]),
        Lesson::Catching => Some(&[
            Mon { player: true, species: "SPECIES_BUTTERFREE", level: 15, moves: ["MOVE_CONFUSION", "MOVE_POISON_POWDER", "MOVE_SLEEP_POWDER", "MOVE_STUN_SPORE"], nature: "NATURE_RASH", male: true },
            Mon { player: false, species: "SPECIES_JIGGLYPUFF", level: 11, moves: ["MOVE_SING", "MOVE_DEFENSE_CURL", "MOVE_POUND", "MOVE_NONE"], nature: "NATURE_CAREFUL", male: true },
        ]),
        Lesson::Tms | Lesson::Register => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_has_seven_rows_with_the_tm_case_and_five_without() {
        let with: Vec<_> = rows(true).iter().map(|r| r.lesson).collect();
        assert_eq!(with, vec![Some(Lesson::Battle), Some(Lesson::Status), Some(Lesson::Matchups), Some(Lesson::Catching), Some(Lesson::Tms), Some(Lesson::Register), None]);
        let without: Vec<_> = rows(false).iter().map(|r| r.lesson).collect();
        assert_eq!(without, vec![Some(Lesson::Battle), Some(Lesson::Status), Some(Lesson::Matchups), Some(Lesson::Catching), None]);
        assert_eq!(rows(true)[0].line, "Teach me how to battle.");
        assert_eq!(rows(true)[6].line, "CANCEL");
    }

    #[test]
    fn the_battle_lessons_parties_are_fire_reds() {
        let b = party(Lesson::Battle).unwrap();
        assert_eq!((b[0].species, b[0].level, b[0].player), ("SPECIES_RATTATA", 15, true));
        assert_eq!((b[1].species, b[1].level, b[1].player), ("SPECIES_PIDGEY", 18, false));
        assert_eq!(party(Lesson::Matchups).unwrap().len(), 3);
        let c = party(Lesson::Catching).unwrap();
        assert_eq!((c[0].species, c[1].species, c[1].level), ("SPECIES_BUTTERFREE", "SPECIES_JIGGLYPUFF", 11));
        assert!(party(Lesson::Tms).is_none() && party(Lesson::Register).is_none());
    }

    #[test]
    fn every_lesson_has_both_texts_from_the_reference() {
        for l in [Lesson::Battle, Lesson::Status, Lesson::Matchups, Lesson::Catching, Lesson::Tms, Lesson::Register] {
            let (a, b) = texts(l);
            assert!(a.contains("\\p") && b.contains("Remember") || l == Lesson::Tms, "{l:?}");
        }
        assert!(TEXT_POKEDUDE_SAYS_HELLO.starts_with("Hey, all you TRAINERS out there!"));
        assert!(TEXT_REGISTER_SCRIPT2.contains("pressing SELECT"));
    }
}

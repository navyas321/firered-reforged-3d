//! The rest of the quest log's sentences (pret `src/quest_log_events.c` LoadEvent_*): slice 4 part 3. Used items, departures, arrivals, field moves, shops, story
//! items and the PC-box events, read from an event's payload words the way `quest_log_sentences::sentence` reads the others.
//!
//! LEFT OUT ON PURPOSE: the link events (LINK_TRADED, LINK_BATTLED_*, the union room's, QL_EVENT_USED_UNION_ROOM and its chat). They need another player's game on a cable
//! or the air, which this game does not have, so no scene can record one and their sentences are never shown. (The owner's decision, 12-21, told by the coordinator.)
//! A save that holds one anyway has no sentence for it: `sentence_more` answers None and the recap skips it.
use crate::quest_log::ev;
use crate::quest_log_sentences::{Names, SPECIES_EGG};
use crate::quest_log_text::{expand, text, Vars};

/// An item's bag pocket as the used-item sentence tells them apart (ItemId_GetPocket).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pocket {
    Items,
    PokeBalls,
    Berries,
    KeyItems,
    TmCase,
}

/// What the sentences need beyond `Names`: the PC boxes' names, the bag pocket and the TM and HM facts of an item, and the town and badge facts of a map section.
pub trait NamesMore: Names {
    fn box_name(&self, id: u8) -> String;
    fn pocket(&self, item: u16) -> Pocket;
    fn is_escape_rope(&self, item: u16) -> bool;
    /// ITEM_HM01 and above.
    fn is_hm(&self, item: u16) -> bool;
    /// The move a TM or HM item teaches (ItemIdToBattleMoveId, then its name).
    fn tm_move(&self, item: u16) -> String;
    fn move_name(&self, id: u16) -> String;
    /// sGymCityMapSecs: the badge number 0..7 of the gym city this map section is, if it is one.
    fn gym_badge_of(&self, map_section: u8) -> Option<usize>;
    fn has_badge(&self, badge: usize) -> bool;
    /// MAPSEC_PALLET_TOWN (a Teleport there is "HOME").
    fn is_pallet_town(&self, map_section: u8) -> bool;
}

/// The name (without `gText_QuestLog_`) of each QL_LOCATION_* place and the way its departure is told (QL_DEPARTED_*).
const LOCATION_NAMES: [&str; 51] = [
    "Home", "OakResearchLab", "Gym", "PokemonLeagueGate", "PokemonLeagueGate", "ViridianForest", "ViridianForest", "PewterMuseumOfScience", "Gym", "MtMoon", "MtMoon",
    "Gym", "BikeShop", "BillsHouse", "DayCare", "UndergroundPath", "UndergroundPath", "PokemonFanClub", "Gym", "SSAnne", "DiglettsCave", "DiglettsCave", "RockTunnel",
    "RockTunnel", "PowerPlant", "PokemonTower", "VolunteerHouse", "NameRatersHouse", "UndergroundPath", "UndergroundPath", "CeladonDeptStore", "CeladonMansion",
    "RocketGameCorner", "Gym", "Restaurant", "RocketHideout", "SafariZone", "Gym", "WardensHome", "FightingDojo", "Gym", "SilphCo", "SeafoamIslands", "SeafoamIslands",
    "PokemonMansion", "Gym", "PokemonResearchLab", "VictoryRoad", "VictoryRoad", "PokemonLeague", "CeruleanCave",
];
const TOWN_BUILDING: u8 = 0;
const MUSEUM: u8 = 1;
const GAME_CORNER: u8 = 2;
const HOME: u8 = 3;
const OAKS_LAB: u8 = 4;
const GYM: u8 = 5;
const SAFARI_ZONE: u8 = 6;
const CAVE: u8 = 7;
const MISC_1: u8 = 8;
const MISC_2: u8 = 9;
const DEPARTED_KIND: [u8; 51] = [
    HOME, OAKS_LAB, GYM, MISC_1, MISC_1, CAVE, CAVE, MUSEUM, GYM, CAVE, CAVE, GYM, TOWN_BUILDING, TOWN_BUILDING, TOWN_BUILDING, MISC_1, MISC_1, TOWN_BUILDING, GYM, MISC_1,
    CAVE, CAVE, CAVE, CAVE, MISC_1, MISC_1, TOWN_BUILDING, TOWN_BUILDING, MISC_1, MISC_1, TOWN_BUILDING, TOWN_BUILDING, GAME_CORNER, GYM, TOWN_BUILDING, MISC_1, SAFARI_ZONE,
    GYM, TOWN_BUILDING, TOWN_BUILDING, GYM, MISC_2, CAVE, CAVE, MISC_2, GYM, TOWN_BUILDING, CAVE, CAVE, MISC_1, CAVE,
];
/// sDepartedLocationTexts, by the kind above.
const DEPARTED_TEXT: [&str; 10] = [
    "DepartedPlaceInTownForNextDestination",
    "LeftTownsLocationForNextDestination",
    "PlayedGamesAtGameCorner",
    "RestedAtHome",
    "LeftOaksLab",
    "GymWasFullOfToughTrainers",
    "HadGreatTimeInSafariZone",
    "ManagedToGetOutOfLocation",
    "DepartedTheLocationForNextDestination",
    "DepartedFromLocationToNextDestination",
];
/// sUsedFieldMoveTexts, by FIELD_MOVE_*.
const FIELD_MOVE_TEXT: [&str; 12] = [
    "UsedFlash", "UsedCut", "UsedFly", "UsedStrength", "UsedSurf", "UsedRockSmash", "UsedWaterfall", "UsedTeleportToLocation", "UsedDigInLocation", "UsedMilkDrink",
    "UsedSoftboiled", "UsedSweetScent",
];
const FIELD_MOVE_TELEPORT: u8 = 7;

fn byte(words: &[u16], i: usize) -> u8 {
    let w = words.get(i / 2).copied().unwrap_or(0);
    if i % 2 == 0 {
        w as u8
    } else {
        (w >> 8) as u8
    }
}

fn species<N: NamesMore + ?Sized>(names: &N, id: u16) -> String {
    if id == SPECIES_EGG {
        "EGG".to_string()
    } else {
        names.species(id)
    }
}

fn fill(sentence: &str, vars: &Vars) -> Option<String> {
    Some(expand(text(sentence)?, vars))
}

/// The sentence for event `id` with its payload `words`, for the events `quest_log_sentences::sentence` does not tell. None for a link event, an event not in this part,
/// a payload too short or a place or move number outside the tables.
pub fn sentence_more<N: NamesMore + ?Sized>(id: u16, words: &[u16], names: &N) -> Option<String> {
    let mut v = Vars { player: names.player(), ..Vars::default() };
    match id {
        ev::USED_ITEM => {
            let (item, mon, param) = (*words.first()?, *words.get(1)?, *words.get(2)?);
            match names.pocket(item) {
                Pocket::Items | Pocket::PokeBalls | Pocket::Berries => {
                    v.str_var[0] = names.item(item);
                    if names.is_escape_rope(item) {
                        v.str_var[1] = names.map_section(param as u8);
                        fill("UsedEscapeRope", &v)
                    } else if mon != 0xFFFF {
                        v.str_var[1] = species(names, mon);
                        fill("UsedItemOnMonAtThisLocation", &v)
                    } else {
                        fill("UsedTheItem", &v)
                    }
                }
                Pocket::KeyItems => {
                    v.str_var[0] = names.item(item);
                    fill("UsedTheKeyItem", &v)
                }
                Pocket::TmCase => {
                    v.str_var[0] = species(names, mon);
                    v.str_var[1] = names.tm_move(item);
                    let hm = names.is_hm(item);
                    if param != 0xFFFF {
                        v.str_var[2] = names.move_name(param);
                        fill(if hm { "MonReplacedMoveWithHM" } else { "MonReplacedMoveWithTM" }, &v)
                    } else {
                        fill(if hm { "MonLearnedMoveFromHM" } else { "MonLearnedMoveFromTM" }, &v)
                    }
                }
            }
        }
        ev::DEPARTED => {
            let (map, loc) = (byte(words, 0), byte(words, 1) as usize);
            let name = LOCATION_NAMES.get(loc)?;
            let kind = DEPARTED_KIND[loc];
            v.str_var[0] = names.map_section(map);
            v.str_var[1] = text(name)?.to_string();
            if kind == GYM {
                if let Some(badge) = names.gym_badge_of(map) {
                    return fill(if names.has_badge(badge) { "DepartedGym" } else { "GymWasFullOfToughTrainers" }, &v);
                }
            }
            fill(DEPARTED_TEXT[kind as usize], &v)
        }
        ev::USED_FIELD_MOVE => {
            let (mon, mv, map) = (*words.first()?, byte(words, 2), byte(words, 3));
            let sentence = FIELD_MOVE_TEXT.get(mv as usize)?;
            v.str_var[0] = species(names, mon);
            if map != 0xFF {
                v.str_var[1] = names.map_section(map);
            }
            if mv == FIELD_MOVE_TELEPORT {
                v.str_var[2] = if names.is_pallet_town(map) { text("Home")?.to_string() } else { "POK\u{e9}MON CENTER".to_string() };
            }
            fill(sentence, &v)
        }
        ev::BOUGHT_ITEM => {
            let (item, qty) = (*words.first()?, *words.get(1)?);
            let money = (u32::from(*words.get(2)?) << 16) + u32::from(*words.get(3)?);
            v.dynamic[0] = names.map_section(byte(words, 8));
            v.dynamic[1] = names.item(item);
            if qty < 2 {
                fill("BoughtItem", &v)
            } else {
                v.dynamic[2] = money.to_string();
                fill("BoughtItemsIncludingItem", &v)
            }
        }
        ev::SOLD_ITEM => {
            let (item, qty) = (*words.first()?, *words.get(1)?);
            let money = (u32::from(*words.get(2)?) << 16) + u32::from(*words.get(3)?);
            let (map, multiple) = (names.map_section(byte(words, 8)), byte(words, 9));
            if multiple == 0 {
                v.dynamic[0] = names.player();
                v.dynamic[1] = map;
                v.dynamic[2] = names.item(item);
                v.dynamic[3] = if qty == 1 { text("JustOne")?.to_string() } else { qty.to_string() };
                fill("SoldNumOfItem", &v)
            } else {
                v.dynamic[0] = map;
                v.dynamic[1] = names.item(item);
                v.dynamic[2] = money.to_string();
                fill("SoldItemsIncludingItem", &v)
            }
        }
        ev::OBTAINED_STORY_ITEM => {
            v.str_var[0] = names.map_section(byte(words, 2));
            v.str_var[1] = names.item(*words.first()?);
            fill("ObtainedItemInLocation", &v)
        }
        ev::ARRIVED => {
            v.str_var[0] = names.map_section(*words.first()? as u8);
            fill("ArrivedInLocation", &v)
        }
        ev::SWITCHED_MONS_BETWEEN_BOXES => {
            let (a, b) = (*words.first()?, *words.get(1)?);
            v.dynamic[0] = names.box_name(byte(words, 4));
            v.dynamic[1] = species(names, a);
            v.dynamic[2] = names.box_name(byte(words, 5));
            v.dynamic[3] = species(names, b);
            fill("SwitchedMonsBetweenBoxes", &v)
        }
        ev::SWITCHED_MONS_WITHIN_BOX => {
            v.dynamic[0] = names.box_name(byte(words, 4));
            v.dynamic[1] = species(names, *words.first()?);
            v.dynamic[2] = species(names, *words.get(1)?);
            fill("SwitchedMonsWithinBox", &v)
        }
        ev::SWITCHED_PARTY_MON_FOR_PC_MON => {
            v.dynamic[0] = names.box_name(byte(words, 4));
            v.dynamic[1] = species(names, *words.first()?);
            v.dynamic[2] = species(names, *words.get(1)?);
            fill("SwitchedPartyMonForPCMon", &v)
        }
        ev::MOVED_MON_BETWEEN_BOXES => {
            v.dynamic[0] = names.box_name(byte(words, 2));
            v.dynamic[1] = species(names, *words.first()?);
            v.dynamic[2] = names.box_name(byte(words, 3));
            fill("MovedMonToNewBox", &v)
        }
        ev::MOVED_MON_WITHIN_BOX | ev::WITHDREW_MON_PC => {
            v.dynamic[0] = names.box_name(byte(words, 2));
            v.dynamic[1] = species(names, *words.first()?);
            fill(if id == ev::MOVED_MON_WITHIN_BOX { "MovedMonWithinBox" } else { "WithdrewMonFromPC" }, &v)
        }
        ev::DEPOSITED_MON_PC => {
            v.dynamic[0] = species(names, *words.first()?);
            v.dynamic[1] = names.box_name(byte(words, 2));
            fill("DepositedMonInPC", &v)
        }
        ev::SWITCHED_MULTIPLE_MONS => {
            let (a, b) = (byte(words, 0), byte(words, 1));
            v.dynamic[0] = names.box_name(a);
            v.dynamic[1] = if a == b { text("ADifferentSpot")?.to_string() } else { names.box_name(b) };
            fill("SwitchedMultipleMons", &v)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct N;
    impl Names for N {
        fn species(&self, id: u16) -> String {
            ["NONE", "BULBASAUR", "CHARMANDER", "PIDGEY"][id as usize].to_string()
        }
        fn item(&self, id: u16) -> String {
            ["", "POTION", "ESCAPE ROPE", "BICYCLE", "TM01", "HM01", "POKE BALL"][id as usize].to_string()
        }
        fn map_section(&self, id: u8) -> String {
            ["PALLET TOWN", "PEWTER CITY", "ROUTE 1", "VIRIDIAN CITY"][id as usize % 4].to_string()
        }
        fn trainer(&self, _: u16) -> String {
            String::new()
        }
        fn trainer_is_rival(&self, _: u16) -> bool {
            false
        }
        fn player(&self) -> String {
            "RED".to_string()
        }
        fn rival(&self) -> String {
            "GARY".to_string()
        }
    }
    impl NamesMore for N {
        fn box_name(&self, id: u8) -> String {
            crate::core::PokemonStorage::default().name(id as usize).to_string()
        }
        fn pocket(&self, item: u16) -> Pocket {
            match item {
                3 => Pocket::KeyItems,
                4 | 5 => Pocket::TmCase,
                6 => Pocket::PokeBalls,
                _ => Pocket::Items,
            }
        }
        fn is_escape_rope(&self, item: u16) -> bool {
            item == 2
        }
        fn is_hm(&self, item: u16) -> bool {
            item == 5
        }
        fn tm_move(&self, item: u16) -> String {
            if item == 5 { "CUT" } else { "FOCUS PUNCH" }.to_string()
        }
        fn move_name(&self, id: u16) -> String {
            ["", "TACKLE", "GROWL"][id as usize].to_string()
        }
        fn gym_badge_of(&self, map: u8) -> Option<usize> {
            (map == 1).then_some(0)
        }
        fn has_badge(&self, badge: usize) -> bool {
            badge == 0 && self.got_boulder_badge()
        }
        fn is_pallet_town(&self, map: u8) -> bool {
            map == 0
        }
    }
    impl N {
        fn got_boulder_badge(&self) -> bool {
            true
        }
    }

    /// Items: by pocket (an ordinary item, on a mon, the escape rope with where it was used, a key item, a TM or HM that learns or replaces a move).
    #[test]
    fn a_used_item_is_told_by_its_pocket() {
        let u = |w: &[u16]| sentence_more(ev::USED_ITEM, w, &N).unwrap();
        assert_eq!(u(&[1, 0xFFFF, 0]), "RED used the\nPOTION.");
        assert_eq!(u(&[6, 0xFFFF, 0]), "RED used the\nPOKE BALL.");
        assert_eq!(u(&[1, 2, 0]), "Used the item POTION on CHARMANDER\nat this location.");
        assert_eq!(u(&[2, 0xFFFF, 1]), "RED used an ESCAPE ROPE to get\nout from PEWTER CITY.");
        assert_eq!(u(&[3, 0xFFFF, 0]), "Used the item BICYCLE, which was\nin the KEY ITEMS POCKET.");
        assert_eq!(u(&[4, 1, 0xFFFF]), "BULBASAUR learned the move\nFOCUS PUNCH from a TM.");
        assert_eq!(u(&[4, 1, 2]), "BULBASAUR learned the move\nFOCUS PUNCH from a TM and forgot\nthe move GROWL.");
        assert_eq!(u(&[5, 1, 0xFFFF]), "BULBASAUR securely learned the move\nCUT using an HM.");
        assert_eq!(u(&[5, 1, 1]), "BULBASAUR securely learned the move\nCUT using an HM and forgot\nthe move TACKLE.");
    }

    /// Every event a player's own game records is told: only the link events have no sentence (the link features are left out). The party order switch had none.
    #[test]
    fn every_event_the_log_records_has_its_sentence() {
        for id in ev::SWITCHED_PARTY_ORDER..=ev::ARRIVED {
            if (ev::LINK_TRADED..=ev::LINK_BATTLED_UNION).contains(&id) || id == ev::SCENE_END || id == ev::WAIT {
                continue;
            }
            let words = vec![0u16; (crate::quest_log::cmd_size(id).unwrap() - crate::quest_log::CMD_HEADER_SIZE) / 2];
            let told = crate::quest_log_sentences::sentence(id, &words, 0, &N).or_else(|| sentence_more(id, &words, &N));
            assert!(told.is_some(), "event {id} has no sentence");
        }
        assert_eq!(crate::quest_log_sentences::sentence(ev::SWITCHED_PARTY_ORDER, &[1, 2], 0, &N).unwrap(), "RED switched the POKéMON\nBULBASAUR with CHARMANDER.");
    }

    /// Departures: each place's name and the way its kind is told; a gym tells whether the badge is won.
    #[test]
    fn a_departure_is_told_by_the_kind_of_place() {
        let d = |map: u8, loc: u8| sentence_more(ev::DEPARTED, &[u16::from(map) | (u16::from(loc) << 8)], &N);
        assert_eq!(d(0, 0).unwrap(), "RED rested comfortably at home.");
        assert_eq!(d(0, 1).unwrap(), "RED left PROF. OAK's POK\u{e9}MON\nRESEARCH LAB.");
        assert_eq!(d(0, 14).unwrap(), "Departed DAY CARE\nin PALLET TOWN for the next\ndestination.");
        assert_eq!(d(1, 7).unwrap(), "RED left PEWTER CITY's\nPEWTER MUSEUM OF SCIENCE for the next\ndestination.");
        assert_eq!(d(2, 9).unwrap(), "Managed to get out of MT. MOON\nafter wandering about.");
        assert_eq!(d(1, 8).unwrap(), "Departed the GYM in PEWTER CITY.", "a gym city whose badge is won");
        assert_eq!(d(3, 2).unwrap(), "The GYM in VIRIDIAN CITY was full of\ntough TRAINERS\u{2026}\nPreparations had to be made.", "a gym that is not a badge city");
        assert_eq!(d(0, 36).unwrap(), "RED had a great time with POK\u{e9}MON\nin the SAFARI ZONE.");
        assert_eq!(d(0, 32).unwrap(), "Played a lot of games at the ROCKET\nGAME CORNER in PALLET TOWN.");
        assert_eq!(d(0, 41).unwrap(), "RED departed from\nSILPH CO. and made way\nto the next destination.");
        assert_eq!(d(0, 3).unwrap(), "Departed from the POK\u{e9}MON LEAGUE GATE\nfor the next destination.");
        assert_eq!(d(0, 51), None, "no such place");
    }

    /// Field moves: the mon, the place when there is one, and a Teleport's destination (home from Pallet Town, a Center from anywhere else).
    #[test]
    fn a_field_move_is_told_with_its_mon_and_place() {
        let m = |mv: u8, map: u8| sentence_more(ev::USED_FIELD_MOVE, &[1, u16::from(mv) | (u16::from(map) << 8)], &N);
        assert_eq!(m(1, 0xFF).unwrap(), "BULBASAUR used the Hidden Move\nCUT here.");
        assert_eq!(m(2, 1).unwrap(), "BULBASAUR used the Hidden Move\nFLY and flew to PEWTER CITY.");
        assert_eq!(m(8, 2).unwrap(), "BULBASAUR used DIG to escape from\nROUTE 1.");
        assert_eq!(m(7, 0).unwrap(), "BULBASAUR used TELEPORT, transporting\nthe party to PALLET TOWN's\nHOME.");
        assert_eq!(m(7, 1).unwrap(), "BULBASAUR used TELEPORT, transporting\nthe party to PEWTER CITY's\nPOK\u{e9}MON CENTER.");
        assert_eq!(m(10, 0xFF).unwrap(), "BULBASAUR shared its HP using the move\nSOFTBOILED.");
        assert_eq!(m(12, 0), None);
    }

    /// Shops: one thing bought, many bought (the money), sold one kind, sold many (the money).
    #[test]
    fn a_shop_visit_is_told_by_how_much_changed_hands() {
        let shop = |id: u16, item: u16, qty: u16, money: u32, map: u8, multi: u8| sentence_more(id, &[item, qty, (money >> 16) as u16, money as u16, u16::from(map) | (u16::from(multi) << 8)], &N);
        assert_eq!(shop(ev::BOUGHT_ITEM, 1, 1, 200, 1, 1).unwrap(), "Went to the POK\u{e9}MON MART in\nPEWTER CITY and bought one \nPOTION.");
        assert_eq!(shop(ev::BOUGHT_ITEM, 1, 5, 70_000, 1, 1).unwrap(), "Went to the POK\u{e9}MON MART in\nPEWTER CITY and spent \u{a5}70000 for\nitems including POTION(s).");
        assert_eq!(shop(ev::SOLD_ITEM, 1, 1, 0, 1, 0).unwrap(), "RED went to the POK\u{e9}MON MART in\nPEWTER CITY and sold just one of\nthe item POTION.");
        assert_eq!(shop(ev::SOLD_ITEM, 1, 12, 0, 1, 0).unwrap(), "RED went to the POK\u{e9}MON MART in\nPEWTER CITY and sold 12 of\nthe item POTION.");
        assert_eq!(shop(ev::SOLD_ITEM, 1, 12, 1234, 1, 1).unwrap(), "Sold items including POTION at\nthe POK\u{e9}MON MART in PEWTER CITY,\nworth \u{a5}1234.");
    }

    /// A story item and an arrival.
    #[test]
    fn a_story_item_and_an_arrival_name_their_place() {
        assert_eq!(sentence_more(ev::OBTAINED_STORY_ITEM, &[3, 2 << 0], &N).unwrap(), "Here in ROUTE 1, RED\nobtained the item BICYCLE.");
        assert_eq!(sentence_more(ev::ARRIVED, &[3], &N).unwrap(), "Arrived in VIRIDIAN CITY.");
    }

    /// The PC's boxes: moves between boxes and within one, withdrawing, depositing and the group move.
    #[test]
    fn the_pc_box_events_name_the_mons_and_the_boxes() {
        let b = |id: u16, w: &[u16]| sentence_more(id, w, &N).unwrap();
        assert_eq!(b(ev::SWITCHED_MONS_BETWEEN_BOXES, &[1, 2, 0 | (3 << 8)]), "After consideration, switched\nBULBASAUR in BOX1 with\nCHARMANDER in BOX4.");
        assert_eq!(b(ev::SWITCHED_MONS_WITHIN_BOX, &[1, 2, 4]), "Switched around BULBASAUR and\nCHARMANDER in BOX5.");
        assert_eq!(b(ev::SWITCHED_PARTY_MON_FOR_PC_MON, &[1, 2, 6]), "Switched BULBASAUR in BOX7\nwith CHARMANDER in the party.");
        assert_eq!(b(ev::MOVED_MON_BETWEEN_BOXES, &[3, 1 | (2 << 8)]), "After deep thought, switched\nPIDGEY in BOX \u{201c}BOX2\u{201d} to\nthe BOX \u{201c}BOX3.\u{201d}");
        assert_eq!(b(ev::MOVED_MON_WITHIN_BOX, &[3, 1]), "Moved PIDGEY in BOX2.");
        assert_eq!(b(ev::WITHDREW_MON_PC, &[3, 1]), "Added PIDGEY in BOX2\nto the party.");
        assert_eq!(b(ev::DEPOSITED_MON_PC, &[3, 1]), "Moved PIDGEY from the party\nto BOX2.");
        assert_eq!(b(ev::SWITCHED_MULTIPLE_MONS, &[1 | (2 << 8)]), "Moved a group of POK\u{e9}MON in\nBOX2 to BOX3.");
        assert_eq!(b(ev::SWITCHED_MULTIPLE_MONS, &[1 | (1 << 8)]), "Moved a group of POK\u{e9}MON in\nBOX2 to a different spot.");
    }

    /// Link events have no sentence (left out on purpose), nor do events the other part tells, nor short payloads.
    #[test]
    fn link_events_and_others_have_no_sentence_here() {
        for id in [ev::LINK_TRADED, ev::LINK_BATTLED_SINGLE, ev::LINK_BATTLED_DOUBLE, ev::LINK_BATTLED_MULTI, ev::USED_UNION_ROOM, ev::USED_UNION_ROOM_CHAT, ev::LINK_TRADED_UNION, ev::LINK_BATTLED_UNION, ev::DEFEATED_WILD_MON, ev::GAVE_HELD_ITEM] {
            assert_eq!(sentence_more(id, &[1; 14], &N), None, "{id}");
        }
        assert_eq!(sentence_more(ev::USED_ITEM, &[1], &N), None);
        assert_eq!(sentence_more(ev::BOUGHT_ITEM, &[1, 2], &N), None);
    }
}

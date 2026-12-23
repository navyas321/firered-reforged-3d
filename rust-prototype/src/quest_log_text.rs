//! The quest log's sentences (pret `src/data/text/quest_log.h`, 125 strings, copied as they are: line breaks as \n, the placeholders {PLAYER}, {STR_VAR_1..3} and
//! {DYNAMIC 0xNN} left in). Slice 4 of the quest log (design: firered-build fixer2-runs/quest-log-plan.md): `expand` fills the placeholders the way
//! StringExpandPlaceholders / DynamicPlaceholderTextUtil do, and `text` finds a sentence by the name pret gives it (without `gText_QuestLog_`).

/// Every sentence: (pret's name without the prefix, its text).
pub const TEXTS: [(&str, &str); 125] = [
    ("PreviouslyOnYourQuest", "Previously on your quest…"),
    ("SwitchMon1WithMon2", "{PLAYER} switched the POKéMON\n{STR_VAR_1} with {STR_VAR_2}."),
    ("SwappedHeldItemsOnMon", "Took the item {STR_VAR_2} from\n{STR_VAR_1} and gave it the item\n{STR_VAR_3} to hold."),
    ("TookHeldItemFromMon", "Took the item {STR_VAR_2} from\n{STR_VAR_1}."),
    ("UsedItemOnMonAtThisLocation", "Used the item {STR_VAR_1} on {STR_VAR_2}\nat this location."),
    ("UsedTheItem", "{PLAYER} used the\n{STR_VAR_1}."),
    ("UsedTheKeyItem", "Used the item {STR_VAR_1}, which was\nin the KEY ITEMS POCKET."),
    ("MonLearnedMoveFromTM", "{STR_VAR_1} learned the move\n{STR_VAR_2} from a TM."),
    ("MonReplacedMoveWithTM", "{STR_VAR_1} learned the move\n{STR_VAR_2} from a TM and forgot\nthe move {STR_VAR_3}."),
    ("MonsWereFullyRestoredAtCenter", "POKéMON were fully restored\nat a POKéMON CENTER."),
    ("PlayerBattledChampionRival", "{DYNAMIC 0x00} had a marvelous battle\nwith the CHAMPION, {DYNAMIC 0x01}."),
    ("PlayerSentOutMon1RivalSentOutMon2", "In the end, {DYNAMIC 0x00} sent out {DYNAMIC 0x01}\nwhile {DYNAMIC 0x02} countered with\n{DYNAMIC 0x03}."),
    ("WonTheMatchAsAResult", "And, as a result of battling with every\nbit of power, {DYNAMIC 0x00} won\nthe match."),
    ("StoredItemInPC", "Removed the item {STR_VAR_1} from\nthe BAG's ITEMS POCKET and stored it\non the PC."),
    ("WithdrewItemFromPC", "{PLAYER} withdrew the item {STR_VAR_1}\nfrom the PC."),
    ("TradedMon1ForPersonsMon2", "Traded {STR_VAR_3} in exchange for\n{STR_VAR_1}'s {STR_VAR_2}."),
    ("SingleBattleWithPersonResultedInOutcome", "Took on {DYNAMIC 0x00} in a SINGLE BATTLE.\nIt was a hotly contested match that\nresulted in a {DYNAMIC 0x01}."),
    ("DoubleBattleWithPersonResultedInOutcome", "Took on {DYNAMIC 0x00} in a DOUBLE BATTLE.\nIt was an extended match that resulted\nin a {DYNAMIC 0x01}."),
    ("MultiBattleWithPeopleResultedInOutcome", "{DYNAMIC 0x00} and {DYNAMIC 0x01} took on\n{DYNAMIC 0x02} and {DYNAMIC 0x03} in a\nMULTI BATTLE and got a {DYNAMIC 0x04}."),
    ("Win", "win"),
    ("Loss", "loss"),
    ("MingledInUnionRoom", "Mingled with other TRAINERS in\nthe UNION ROOM."),
    ("DepartedPlaceInTownForNextDestination", "Departed {STR_VAR_2}\nin {STR_VAR_1} for the next\ndestination."),
    ("SwitchedMonsBetweenBoxes", "After consideration, switched\n{DYNAMIC 0x01} in {DYNAMIC 0x00} with\n{DYNAMIC 0x03} in {DYNAMIC 0x02}."),
    ("MovedMonToNewBox", "After deep thought, switched\n{DYNAMIC 0x01} in BOX “{DYNAMIC 0x00}” to\nthe BOX “{DYNAMIC 0x02}.”"),
    ("SwitchedMonsWithinBox", "Switched around {DYNAMIC 0x01} and\n{DYNAMIC 0x02} in {DYNAMIC 0x00}."),
    ("MovedMonWithinBox", "Moved {DYNAMIC 0x01} in {DYNAMIC 0x00}."),
    ("SwitchedPartyMonForPCMon", "Switched {DYNAMIC 0x01} in {DYNAMIC 0x00}\nwith {DYNAMIC 0x02} in the party."),
    ("WithdrewMonFromPC", "Added {DYNAMIC 0x01} in {DYNAMIC 0x00}\nto the party."),
    ("DepositedMonInPC", "Moved {DYNAMIC 0x00} from the party\nto {DYNAMIC 0x01}."),
    ("SwitchedMultipleMons", "Moved a group of POKéMON in\n{DYNAMIC 0x00} to {DYNAMIC 0x01}."),
    ("ADifferentSpot", "a different spot"),
    ("GaveMonHeldItemFromPC", "Removed the item {STR_VAR_1} from\n{PLAYER}'s PC and gave it to {STR_VAR_2}\nto hold."),
    ("SwappedHeldItemFromPC", "Removed the item {STR_VAR_1} from\na PC, gave it to {STR_VAR_2}, and put\nthe {STR_VAR_3} it held in the BAG."),
    ("ChattedWithManyTrainers", "Chatted with many TRAINERS."),
    ("Handily", "handily"),
    ("Tenaciously", "tenaciously"),
    ("Somehow", "somehow"),
    ("TradedMon1ForTrainersMon2", "Met and traded with {STR_VAR_1}.\nObtained the TRAINER's {STR_VAR_2} in\nexchange for {STR_VAR_3}."),
    ("BattledTrainerEndedInOutcome", "Met and battled {STR_VAR_1}.\nThe match ended in a {STR_VAR_2}."),
    ("BoughtItem", "Went to the POKéMON MART in\n{DYNAMIC 0x00} and bought one \n{DYNAMIC 0x01}."),
    ("BoughtItemsIncludingItem", "Went to the POKéMON MART in\n{DYNAMIC 0x00} and spent ¥{DYNAMIC 0x02} for\nitems including {DYNAMIC 0x01}(s)."),
    ("SoldNumOfItem", "{DYNAMIC 0x00} went to the POKéMON MART in\n{DYNAMIC 0x01} and sold {DYNAMIC 0x03} of\nthe item {DYNAMIC 0x02}."),
    ("SoldItemsIncludingItem", "Sold items including {DYNAMIC 0x01} at\nthe POKéMON MART in {DYNAMIC 0x00},\nworth ¥{DYNAMIC 0x02}."),
    ("JustOne", "just one"),
    ("Num", "{DYNAMIC 0x04}"),
    ("UsedSoftboiled", "{STR_VAR_1} shared its HP using the move\nSOFTBOILED."),
    ("UsedMilkDrink", "{STR_VAR_1} shared its HP using the move\nMILK DRINK."),
    ("MonLearnedMoveFromHM", "{STR_VAR_1} securely learned the move\n{STR_VAR_2} using an HM."),
    ("MonReplacedMoveWithHM", "{STR_VAR_1} securely learned the move\n{STR_VAR_2} using an HM and forgot\nthe move {STR_VAR_3}."),
    ("DefeatedWildMon", "{DYNAMIC 0x05} managed to defeat the POKéMON\n{DYNAMIC 0x01} in {DYNAMIC 0x00}."),
    ("DefeatedWildMons", "Defeated {DYNAMIC 0x02} wild POKéMON including\n{DYNAMIC 0x01} in {DYNAMIC 0x00}."),
    ("CaughtWildMon", "{DYNAMIC 0x05} managed to catch the POKéMON\n{DYNAMIC 0x03} in {DYNAMIC 0x00}."),
    ("CaughtWildMons", "Threw POKé BALLS in a frenzy, catching\n{DYNAMIC 0x04} POKéMON including {DYNAMIC 0x03} here\nin {DYNAMIC 0x00}."),
    ("DefeatedWildMonAndCaughtWildMon", "{DYNAMIC 0x05} defeated the POKéMON\n{DYNAMIC 0x01} and caught one {DYNAMIC 0x03}\nin {DYNAMIC 0x00}."),
    ("DefeatedWildMonAndCaughtWildMons", "Defeated the POKéMON {DYNAMIC 0x01}\nand caught {DYNAMIC 0x04} POKéMON including\n{DYNAMIC 0x03} in {DYNAMIC 0x00}."),
    ("DefeatedWildMonsAndCaughtWildMon", "{DYNAMIC 0x05} defeated {DYNAMIC 0x02} POKéMON including\n{DYNAMIC 0x01} and caught one {DYNAMIC 0x03}\nin {DYNAMIC 0x00}."),
    ("DefeatedWildMonsAndCaughtWildMons", "Defeated {DYNAMIC 0x02} POKéMON including\n{DYNAMIC 0x01} and caught {DYNAMIC 0x04} POKéMON\nincluding {DYNAMIC 0x03} in {DYNAMIC 0x00}."),
    ("GaveMonHeldItem", "Made {STR_VAR_1} hold the item\n{STR_VAR_2}."),
    ("GaveMonHeldItem2", "{PLAYER} made {STR_VAR_1} hold the item\n{STR_VAR_2}."),
    ("UsedCut", "{STR_VAR_1} used the Hidden Move\nCUT here."),
    ("UsedFly", "{STR_VAR_1} used the Hidden Move\nFLY and flew to {STR_VAR_2}."),
    ("UsedSurf", "{STR_VAR_1} used the Hidden Move\nSURF and rode the waves."),
    ("UsedStrength", "{STR_VAR_1} used the Hidden Move\nSTRENGTH here."),
    ("UsedFlash", "{STR_VAR_1} used the Hidden Move\nFLASH and illuminated a pitch-black\ncave."),
    ("UsedRockSmash", "{STR_VAR_1} used the Hidden Move\nROCK SMASH here."),
    ("UsedWaterfall", "{STR_VAR_1} used the Hidden Move\nWATERFALL to scale a raging torrent."),
    // (the decompilation keeps this one in Japanese, never shown: FireRed has no Dive. Its field script's English line, data/scripts/field_moves.inc Text_MonUsedDive.)
    ("UsedDive", "{STR_VAR_1} used DIVE."),
    ("UsedDigInLocation", "{STR_VAR_1} used DIG to escape from\n{STR_VAR_2}."),
    ("UsedSweetScent", "{STR_VAR_1} used SWEET SCENT to attract\nwild POKéMON."),
    ("UsedTeleportToLocation", "{STR_VAR_1} used TELEPORT, transporting\nthe party to {STR_VAR_2}'s\n{STR_VAR_3}."),
    ("LeftTownsLocationForNextDestination", "{PLAYER} left {STR_VAR_1}'s\n{STR_VAR_2} for the next\ndestination."),
    ("PlayedGamesAtGameCorner", "Played a lot of games at the ROCKET\nGAME CORNER in {STR_VAR_1}."),
    ("RestedAtHome", "{PLAYER} rested comfortably at home."),
    ("LeftOaksLab", "{PLAYER} left PROF. OAK's POKéMON\nRESEARCH LAB."),
    ("GymWasFullOfToughTrainers", "The GYM in {STR_VAR_1} was full of\ntough TRAINERS…\nPreparations had to be made."),
    ("DepartedGym", "Departed the GYM in {STR_VAR_1}."),
    ("HadGreatTimeInSafariZone", "{PLAYER} had a great time with POKéMON\nin the SAFARI ZONE."),
    ("ManagedToGetOutOfLocation", "Managed to get out of {STR_VAR_2}\nafter wandering about."),
    ("TookOnGymLeadersMonWithMonAndWon", "Took on {DYNAMIC 0x00} GYM LEADER\n{DYNAMIC 0x01}'s {DYNAMIC 0x02} with {DYNAMIC 0x03}\nand won {DYNAMIC 0x04}!"),
    ("TookOnEliteFoursMonWithMonAndWon", "Took on ELITE FOUR {DYNAMIC 0x00}'s\n{DYNAMIC 0x01} with {DYNAMIC 0x02} and\nwon {DYNAMIC 0x03}!"),
    ("TookOnTrainersMonWithMonAndWon", "In {DYNAMIC 0x00}, took on\n{DYNAMIC 0x01}'s {DYNAMIC 0x02} with {DYNAMIC 0x03}\nand won {DYNAMIC 0x04}!"),
    ("Coolly", "coolly"),
    ("Barely", "barely"),
    ("UsedEscapeRope", "{PLAYER} used an ESCAPE ROPE to get\nout from {STR_VAR_2}."),
    ("Draw", "draw"),
    ("DepartedTheLocationForNextDestination", "Departed from the {STR_VAR_2}\nfor the next destination."),
    ("DepartedFromLocationToNextDestination", "{PLAYER} departed from\n{STR_VAR_2} and made way\nto the next destination."),
    ("ObtainedItemInLocation", "Here in {STR_VAR_1}, {PLAYER}\nobtained the item {STR_VAR_2}."),
    ("ArrivedInLocation", "Arrived in {STR_VAR_1}."),
    ("SavedGameAtLocation", "And {PLAYER} saved the game at this\nlocation: {STR_VAR_1}."),
    ("Home", "HOME"),
    ("OakResearchLab", "OAK RESEARCH LAB"),
    ("Gym", "GYM"),
    ("PokemonLeagueGate", "POKéMON LEAGUE GATE"),
    ("ViridianForest", "VIRIDIAN FOREST"),
    ("PewterMuseumOfScience", "PEWTER MUSEUM OF SCIENCE"),
    ("MtMoon", "MT. MOON"),
    ("BikeShop", "BIKE SHOP"),
    ("BillsHouse", "BILL'S HOUSE"),
    ("DayCare", "DAY CARE"),
    ("UndergroundPath", "UNDERGROUND PATH"),
    ("PokemonFanClub", "POKéMON FAN CLUB"),
    ("SSAnne", "S.S. ANNE"),
    ("DiglettsCave", "DIGLETT'S CAVE"),
    ("RockTunnel", "ROCK TUNNEL"),
    ("PowerPlant", "POWER PLANT"),
    ("PokemonTower", "POKéMON TOWER"),
    ("VolunteerHouse", "VOLUNTEER HOUSE"),
    ("NameRatersHouse", "NAME RATER'S HOUSE"),
    ("CeladonDeptStore", "CELADON DEPT. STORE"),
    ("CeladonMansion", "CELADON MANSION"),
    ("RocketGameCorner", "ROCKET GAME CORNER"),
    ("Restaurant", "RESTAURANT"),
    ("RocketHideout", "ROCKET HIDEOUT"),
    ("SafariZone", "SAFARI ZONE"),
    ("WardensHome", "WARDEN'S HOME"),
    ("FightingDojo", "FIGHTING DOJO"),
    ("SilphCo", "SILPH CO."),
    ("SeafoamIslands", "SEAFOAM ISLANDS"),
    ("PokemonMansion", "POKéMON MANSION"),
    ("PokemonResearchLab", "POKéMON RESEARCH LAB"),
    ("VictoryRoad", "VICTORY ROAD"),
    ("PokemonLeague", "POKéMON LEAGUE"),
    ("CeruleanCave", "CERULEAN CAVE"),
];

/// A sentence by its name.
pub fn text(name: &str) -> Option<&'static str> {
    TEXTS.iter().find(|t| t.0 == name).map(|t| t.1)
}

/// The values a sentence's placeholders take: the player's name, STR_VAR_1 to 3 and the dynamic placeholders 0x00 to 0x05.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vars {
    pub player: String,
    pub str_var: [String; 3],
    pub dynamic: [String; 6],
}

/// Fills {PLAYER}, {STR_VAR_1}..{STR_VAR_3} and {DYNAMIC 0x00}..{DYNAMIC 0x05} from `vars`; any other brace group is left as it stands.
pub fn expand(template: &str, vars: &Vars) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open..];
        let Some(close) = after.find('}') else {
            out.push_str(after);
            return out;
        };
        let name = &after[1..close];
        let value = match name {
            "PLAYER" => Some(vars.player.as_str()),
            _ => match (name.strip_prefix("STR_VAR_"), name.strip_prefix("DYNAMIC 0x")) {
                (Some(n), _) => n.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|i| vars.str_var.get(i)).map(String::as_str),
                (_, Some(n)) => usize::from_str_radix(n, 16).ok().and_then(|i| vars.dynamic.get(i)).map(String::as_str),
                _ => None,
            },
        };
        match value {
            Some(v) => out.push_str(v),
            None => out.push_str(&after[..=close]),
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// How many characters a sentence is for its on-screen time: its length without the line breaks (GetQuestLogTextDisplayDuration), the placeholders expanded.
pub fn visible_chars(text: &str) -> usize {
    text.chars().filter(|c| *c != '\n').count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table is pret's whole file: 125 sentences, the first the header every scene shows, each name once.
    #[test]
    fn the_table_is_the_whole_file_with_each_name_once() {
        assert_eq!(TEXTS.len(), 125);
        // "UsedDive" alone is not the file's own words (FireRed's are Japanese): it is unused, no player of FireRed can DIVE.
        assert_eq!(TEXTS[0], ("PreviouslyOnYourQuest", "Previously on your quest\u{2026}"));
        let mut names: Vec<_> = TEXTS.iter().map(|t| t.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), TEXTS.len());
    }

    /// A sentence is found by pret's name; an unknown name has none.
    #[test]
    fn a_sentence_is_found_by_its_name() {
        assert_eq!(text("MonsWereFullyRestoredAtCenter"), Some("POK\u{e9}MON were fully restored\nat a POK\u{e9}MON CENTER."));
        assert_eq!(text("Win"), Some("win"));
        assert_eq!(text("NoSuchSentence"), None);
    }

    fn vars() -> Vars {
        let s = |x: &str| x.to_string();
        Vars { player: s("RED"), str_var: [s("POTION"), s("PIKACHU"), s("FLASH")], dynamic: [s("PALLET TOWN"), s("RATTATA"), s("3"), s("PIDGEY"), s("2"), s("RED")] }
    }

    /// The placeholders become the player's name, the three string variables and the six dynamic ones.
    #[test]
    fn the_placeholders_are_filled_from_the_variables() {
        let v = vars();
        assert_eq!(expand(text("UsedTheItem").unwrap(), &v), "RED used the\nPOTION.");
        assert_eq!(expand(text("UsedItemOnMonAtThisLocation").unwrap(), &v), "Used the item POTION on PIKACHU\nat this location.");
        assert_eq!(expand(text("DefeatedWildMons").unwrap(), &v), "Defeated 3 wild POK\u{e9}MON including\nRATTATA in PALLET TOWN.");
        assert_eq!(expand(text("CaughtWildMons").unwrap(), &v), "Threw POK\u{e9} BALLS in a frenzy, catching\n2 POK\u{e9}MON including PIDGEY here\nin PALLET TOWN.");
        assert_eq!(expand("{DYNAMIC 0x05} won {UNKNOWN} {STR_VAR_9}", &v), "RED won {UNKNOWN} {STR_VAR_9}");
    }

    /// Every sentence that the table has expands with no placeholder left, when all the variables are set.
    #[test]
    fn no_sentence_keeps_a_placeholder_once_the_variables_are_set() {
        let v = vars();
        for (name, t) in TEXTS {
            let e = expand(t, &v);
            assert!(!e.contains('{') && !e.contains('}'), "{name}: {e}");
        }
    }

    /// GetQuestLogTextDisplayDuration counts what shows: the line breaks are not counted.
    #[test]
    fn the_on_screen_length_leaves_out_the_line_breaks() {
        assert_eq!(visible_chars("ab\ncd\n"), 4);
        assert_eq!(visible_chars(""), 0);
        assert_eq!(visible_chars(&expand(text("UsedTheItem").unwrap(), &vars())), 19);
    }
}

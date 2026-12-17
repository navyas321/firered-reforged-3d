//! The Cable Club's questions to the game and the Joyful Game Corner's boards, answered as FireRed answers them with no link to use: no
//! partner is ever found (the link tries end as LINKUP_FAILED, so each attendant says its own "Please do visit again."), the minigames
//! ask only what is in the team and the bag, and the record boards show a game that has never been played (every record 0).

/// include/constants/cable_club.h LINKUP_FAILED: what TryBattleLinkup, TryTradeLinkup, TryBecomeLinkLeader and TryJoinLinkGroup leave in
/// VAR_RESULT when the search ends with no partner (the player pressed B, or none answered).
pub const LINKUP_FAILED: u16 = 5;

/// pokemon_jump.c sPokeJumpMons: the species POKéMON JUMP lets in.
pub const POKEMON_JUMP_SPECIES: [&str; 100] = [
    "SPECIES_BULBASAUR",
    "SPECIES_CHARMANDER",
    "SPECIES_SQUIRTLE",
    "SPECIES_CATERPIE",
    "SPECIES_METAPOD",
    "SPECIES_WEEDLE",
    "SPECIES_KAKUNA",
    "SPECIES_RATTATA",
    "SPECIES_RATICATE",
    "SPECIES_PIKACHU",
    "SPECIES_SANDSHREW",
    "SPECIES_NIDORAN_F",
    "SPECIES_NIDORAN_M",
    "SPECIES_CLEFAIRY",
    "SPECIES_VULPIX",
    "SPECIES_JIGGLYPUFF",
    "SPECIES_ODDISH",
    "SPECIES_PARAS",
    "SPECIES_MEOWTH",
    "SPECIES_PSYDUCK",
    "SPECIES_MANKEY",
    "SPECIES_GROWLITHE",
    "SPECIES_POLIWAG",
    "SPECIES_BELLSPROUT",
    "SPECIES_SHELLDER",
    "SPECIES_KRABBY",
    "SPECIES_EXEGGCUTE",
    "SPECIES_CUBONE",
    "SPECIES_DITTO",
    "SPECIES_EEVEE",
    "SPECIES_OMANYTE",
    "SPECIES_KABUTO",
    "SPECIES_CHIKORITA",
    "SPECIES_CYNDAQUIL",
    "SPECIES_TOTODILE",
    "SPECIES_SPINARAK",
    "SPECIES_PICHU",
    "SPECIES_CLEFFA",
    "SPECIES_IGGLYBUFF",
    "SPECIES_TOGEPI",
    "SPECIES_MAREEP",
    "SPECIES_BELLOSSOM",
    "SPECIES_MARILL",
    "SPECIES_SUNKERN",
    "SPECIES_WOOPER",
    "SPECIES_PINECO",
    "SPECIES_SNUBBULL",
    "SPECIES_SHUCKLE",
    "SPECIES_TEDDIURSA",
    "SPECIES_SLUGMA",
    "SPECIES_SWINUB",
    "SPECIES_HOUNDOUR",
    "SPECIES_PHANPY",
    "SPECIES_PORYGON2",
    "SPECIES_TYROGUE",
    "SPECIES_SMOOCHUM",
    "SPECIES_ELEKID",
    "SPECIES_MAGBY",
    "SPECIES_LARVITAR",
    "SPECIES_TREECKO",
    "SPECIES_TORCHIC",
    "SPECIES_MUDKIP",
    "SPECIES_MARSHTOMP",
    "SPECIES_POOCHYENA",
    "SPECIES_ZIGZAGOON",
    "SPECIES_LINOONE",
    "SPECIES_WURMPLE",
    "SPECIES_SILCOON",
    "SPECIES_CASCOON",
    "SPECIES_LOTAD",
    "SPECIES_SEEDOT",
    "SPECIES_RALTS",
    "SPECIES_KIRLIA",
    "SPECIES_SURSKIT",
    "SPECIES_SHROOMISH",
    "SPECIES_NINCADA",
    "SPECIES_WHISMUR",
    "SPECIES_AZURILL",
    "SPECIES_SKITTY",
    "SPECIES_SABLEYE",
    "SPECIES_MAWILE",
    "SPECIES_ARON",
    "SPECIES_MEDITITE",
    "SPECIES_ELECTRIKE",
    "SPECIES_PLUSLE",
    "SPECIES_MINUN",
    "SPECIES_VOLBEAT",
    "SPECIES_ILLUMISE",
    "SPECIES_ROSELIA",
    "SPECIES_GULPIN",
    "SPECIES_NUMEL",
    "SPECIES_TORKOAL",
    "SPECIES_SPOINK",
    "SPECIES_TRAPINCH",
    "SPECIES_CACNEA",
    "SPECIES_ANORITH",
    "SPECIES_WYNAUT",
    "SPECIES_SNORUNT",
    "SPECIES_CLAMPERL",
    "SPECIES_BAGON",
];

/// IsPokemonJumpSpeciesInParty: some Pokémon of the team (an egg is not one, its species being SPECIES_EGG) is one POKéMON JUMP lets in.
pub fn pokemon_jump_species_in_party(data: &crate::core::Data, party: &[crate::core::Pokemon]) -> bool {
    party.iter().any(|m| !m.is_egg && POKEMON_JUMP_SPECIES.iter().any(|n| data.ids.get(*n) == Some(&m.species)))
}

/// IsDodrioInParty (dodrio_berry_picking.c 2911): a DODRIO (not an egg) is in the team.
pub fn dodrio_in_party(data: &crate::core::Data, party: &[crate::core::Pokemon]) -> bool {
    party.iter().any(|m| !m.is_egg && data.ids.get("SPECIES_DODRIO") == Some(&m.species))
}

/// HasAtLeastOneBerry (item.c 142): the BERRY POUCH is in the bag and so is at least one of the berries, CHERI to ENIGMA.
pub fn has_at_least_one_berry(data: &crate::core::Data, bag: &crate::core::Bag) -> bool {
    let (Some(&pouch), Some(&first), Some(&last)) = (data.ids.get("ITEM_BERRY_POUCH"), data.ids.get("ITEM_CHERI_BERRY"), data.ids.get("ITEM_ENIGMA_BERRY")) else {
        return false;
    };
    bag.has(data, pouch, 1) && (first..=last).any(|berry| bag.has(data, berry, 1))
}

/// ShowPokemonJumpRecords (pokemon_jump.c 4547) of a game never played: the three records of the save, all 0.
pub fn pokemon_jump_records() -> String {
    "POKéMON JUMP RECORDS\nJumps in a row: 0\nBest score: 0\nEXCELLENTS in a row: 0".to_string()
}

/// ShowBattleRecords with VAR_0x8004 0 (battle_records.c 541-555, PrintBattleRecords) of a game that never linked: "{PLAYER}'s BATTLE RESULTS", the
/// total record (gString_BattleRecords_TotalRecord, each count in a 4-wide field: W:0    L:0    D:0   ), the column heads, and the five opponent
/// rows (LINK_B_RECORDS_COUNT) of an empty record: seven dashes, then four dashes under each column (PrintOpponentBattleRecord).
pub fn battle_records(player: &str) -> String {
    let mut text = format!("{player}'s BATTLE RESULTS\nTOTAL RECORD W:0    L:0    D:0   \nWIN   LOSE   DRAW");
    for _ in 0..5 {
        text.push_str("\n-------   ----   ----   ----");
    }
    text
}

/// ShowDodrioBerryPickingRecords (dodrio_berry_picking.c 2996) of a game never played.
pub fn dodrio_records() -> String {
    "DODRIO BERRY-PICKING RECORDS\nBERRIES picked: 0\nBest score: 0\nBERRIES picked in a row with\nfive players: 0".to_string()
}

/// ShowBerryCrushRankings (berry_crush.c 3095) of a game never played: the pressing speed of 2 to 5 players, all 0.00 Times/sec.
pub fn berry_crush_rankings() -> String {
    let mut text = String::from("BERRY CRUSH\nPressing-Speed Rankings");
    for players in 2..=5 {
        text.push_str(&format!("\n{players} PLAYERS   0.00 Times/sec."));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Cable Club's board of a game that never linked (battle_records.c PrintBattleRecords): the player's name in the title, W / L / D of 0,
    /// the column heads and five empty opponent rows.
    #[test]
    fn the_cable_club_board_of_a_game_that_never_linked_has_no_records() {
        let board = battle_records("RED");
        let lines: Vec<&str> = board.lines().collect();
        assert_eq!(lines[0], "RED's BATTLE RESULTS");
        assert!(lines[1].starts_with("TOTAL RECORD W:0 ") && lines[1].contains("L:0 ") && lines[1].contains("D:0"));
        assert!(lines[2].starts_with("WIN") && lines[2].contains("LOSE") && lines[2].contains("DRAW"));
        assert_eq!(lines.len(), 3 + 5, "five opponent rows");
        assert!(lines[3..].iter().all(|l| l.starts_with("-------") && l.matches("----").count() == 4));
    }

    /// The boards of a game never played say 0 for every record, in FireRed's words.
    #[test]
    fn the_boards_show_records_of_a_game_never_played() {
        assert!(pokemon_jump_records().starts_with("POKéMON JUMP RECORDS") && pokemon_jump_records().matches(": 0").count() == 3);
        assert!(dodrio_records().contains("BERRIES picked in a row with") && dodrio_records().matches(": 0").count() == 3);
        assert_eq!(berry_crush_rankings().matches("0.00 Times/sec.").count(), 4);
    }
}

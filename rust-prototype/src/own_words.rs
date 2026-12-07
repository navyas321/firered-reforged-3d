//! The game's own words (0.10.1, design WORDS-the-games-own-lines.md, OW-1 to OW-3): ONE table, `own-words.json`, of the FireRed
//! text labels this game says differently, with the game's line and why. The field shows the table's line in place of FireRed's
//! for that label (field::Data::own_line); nothing else changes a FireRed line and no text is changed in code. A line is written as
//! FireRed writes a text (`\n`, `\p`, `{PLAYER}`), and may carry a mark `{BUTTON:RUN}`, `{BUTTON:MENU}` (any action of the field's prompt bar)
//! that the field fills in with the real button of the device in use, by the bar's own names (OW-3).
use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
pub struct Row {
    /// FireRed's text label.
    pub label: String,
    /// The game's line, in FireRed's own writing.
    pub line: String,
    /// Why the game says it differently.
    pub why: String,
}

pub fn table() -> Vec<Row> {
    serde_json::from_str(include_str!("../own-words.json")).expect("the own-words table")
}

/// A line with its `{BUTTON:X}` marks filled in by `button` (the device's name for X). A mark `button` does not know is an error:
/// no line is ever shown with a brace in it.
pub fn fill(line: &str, button: &dyn Fn(&str) -> Option<String>) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("{BUTTON:") {
        out.push_str(&rest[..at]);
        let after = &rest[at + "{BUTTON:".len()..];
        let end = after.find('}').ok_or("An unclosed {BUTTON:} mark")?;
        let name = &after[..end];
        out.push_str(&button(name).ok_or_else(|| format!("No button named {name}"))?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// What a place that is reachable in the built world but not built yet says (owner's decision 2026-12-04, review row 9): a
/// script that meets one of these original commands or specials ends with this one plain line, as the slot machines said
/// "out of order" until they came. FireRed has no closed line of its own for any of them (its link rooms and its ferry just
/// work), so the one shared line serves. tools/test_script_coverage.py checks that every name of its
/// NOT_YET list (but the pieces other open work builds now) is on this list.
pub const CLOSED_FOR_NOW_LINE: &str = "Sorry, this is closed for now.";
pub const CLOSED_FOR_NOW: [&str; 39] = [
    "messageautoscroll",
    "setwarp",
    "CloseLink",
    "DoCableClubWarp",
    "DoesPartyHaveEnigmaBerry",
    "Field_AskSaveTheGame",
    "LoadPlayerBag",
    "SavePlayerParty",
    "SetCableClubWarp",
    "TryBattleLinkup",
    "TryTradeLinkup",
    "ShowBerryCrushRankings",
    "HasAtLeastOneBerry",
    "IsBadEggInParty",
    "IsWirelessAdapterConnected",
    "RunUnionRoom",
    "Script_ResetUnionRoomTrade",
    "TryBecomeLinkLeader",
    "TryJoinLinkGroup",
    "warpspinenter",
    "trywondercardscript",
    "ShowEasyChatScreen",
    "ShowEasyChatMessage",
    "DoSeagallopFerryScene",
    "ChooseMonForWirelessMinigame",
    "IsDodrioInParty",
    "IsPokemonJumpSpeciesInParty",
    "ShowDodrioBerryPickingRecords",
    "ShowPokemonJumpRecords",
    "braillemessage",
    "getbraillestringwidth",
    "BrailleCursorToggle",
    // The e-Reader trainer house of Seven Island (SevenIsland_House_Room1): its trainers come from e-Reader cards, which need the e-Reader link.
    "ValidateEReaderTrainer",
    "SetEReaderTrainerGfxId",
    "BufferEReaderTrainerName",
    "BufferEReaderTrainerGreeting",
    "StartSpecialBattle",
    "ChooseHalfPartyForBattle",
    "ReducePlayerPartyToThree",
];

/// The closed line for the error a script ended with ("Unported original command X", "Unported original special: X"), when X
/// is one of the places that are closed for now.
pub fn closed_line(error: &str) -> Option<&'static str> {
    let name = error.strip_prefix("Unported original command ").or_else(|| error.strip_prefix("Unported original special: "))?;
    CLOSED_FOR_NOW.contains(&name.trim()).then_some(CLOSED_FOR_NOW_LINE)
}

#[cfg(test)]
mod closed_tests {
    use super::*;
    /// Every place on the closed list answers with the one line, whether its name is a command or a special; any other
    /// name (the story's own gap) does not.
    #[test]
    fn every_closed_place_answers_with_the_closed_line() {
        for n in CLOSED_FOR_NOW {
            assert_eq!(closed_line(&format!("Unported original command {n}")), Some(CLOSED_FOR_NOW_LINE), "{n}");
            assert_eq!(closed_line(&format!("Unported original special: {n}")), Some(CLOSED_FOR_NOW_LINE), "{n}");
        }
        assert_eq!(closed_line("Unported original command signmsg"), None);
        assert_eq!(closed_line("Unported original special: NoSuchThing"), None);
        assert_eq!(closed_line("Missing original script X"), None);
    }
}

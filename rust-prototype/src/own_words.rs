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
/// CLOSED_FOR_NOW_GROUPS (each closed thing with the decision that left it out) is on this list, and the list holds nothing else.
pub const CLOSED_FOR_NOW_LINE: &str = "Sorry, this is closed for now.";
pub const CLOSED_FOR_NOW: [&str; 3] = [
    "ShowEasyChatScreen",
    "ShowEasyChatMessage",
    "BrailleCursorToggle",
];

/// The closed line for the error a script ended with ("Unported original command X", "Unported original special: X"), when X
/// is one of the places that are closed for now.
pub fn closed_line(error: &str) -> Option<&'static str> {
    let name = error.strip_prefix("Unported original command ").or_else(|| error.strip_prefix("Unported original special: "))?;
    CLOSED_FOR_NOW.contains(&name.trim()).then_some(CLOSED_FOR_NOW_LINE)
}

/// Whether a script's end is the fallback of a thing FireRed has that the game neither builds nor lists as closed: "Unported original command X"
/// or "Unported original special: X" with X not on `CLOSED_FOR_NOW`, or "Unported original movement action X" (actors.rs; no movement action
/// is closed). tools/test_script_coverage.py proves no script reachable from any map ends so; a smoke run that does reach one stops with a
/// panic (`field_screen::end_early`), so no result file is written and the smoke fails.
pub fn unported_fault(error: &str) -> bool {
    error.starts_with("Unported original movement action ")
        || ((error.starts_with("Unported original command ") || error.starts_with("Unported original special: ")) && closed_line(error).is_none())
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
        assert!(unported_fault("Unported original command signmsg") && unported_fault("Unported original special: NoSuchThing"));
        assert!(!unported_fault("Unported original special: BrailleCursorToggle") && !unported_fault("Missing original script X"));
    }
}

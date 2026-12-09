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

/// Whether a script's end is the fallback of a thing FireRed has that the game does not build: "Unported original command X",
/// "Unported original special: X" or "Unported original movement action X" (actors.rs). Nothing is closed for now (the braille signs were
/// the last), so each is a fault. tools/test_script_coverage.py proves no script reachable from any map ends so; a smoke run that does
/// reach one stops with a panic (`field_screen::end_early`), so no result file is written and the smoke fails.
pub fn unported_fault(error: &str) -> bool {
    ["Unported original movement action ", "Unported original command ", "Unported original special: "].iter().any(|p| error.starts_with(p))
}

#[cfg(test)]
mod fault_tests {
    use super::*;
    /// Any unported command, special or movement action is a fault (no name is closed any more); other ends are not.
    #[test]
    fn every_unported_original_thing_is_a_fault() {
        assert!(unported_fault("Unported original command signmsg") && unported_fault("Unported original special: NoSuchThing"));
        assert!(unported_fault("Unported original special: BrailleCursorToggle") && unported_fault("Unported original movement action walk_odd"));
        assert!(!unported_fault("Missing original script X"));
    }
}

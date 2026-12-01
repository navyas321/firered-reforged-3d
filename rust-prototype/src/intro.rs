//! Oak's welcome (0.10.0 S-3, Y-4 to Y-6): FireRed's texts and preset names, from the decompilation by
//! `tools/import_intro.py` (data/intro.json). Nothing here is typed in by hand: the lines, the name lists and how many
//! are shown are FireRed's (oak_speech.c, data/text/new_game_intro.inc).
use serde::Deserialize;
use std::collections::BTreeMap;

/// The boy's, the girl's and the rival's preset names, each list in FireRed's order.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Names {
    pub boy: Vec<String>,
    pub girl: Vec<String>,
    pub rival: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Intro {
    pub names: Names,
    /// How many presets the name menu shows under NEW NAME (PrintNameChoiceOptions: the rival list's length, 4).
    pub shown: usize,
    /// "NEW NAME" (gOtherText_NewName).
    pub new_name: String,
    /// The few words of strings.c the welcome shows, by label (gText_Boy, gText_Girl, gText_Yes, gText_No,
    /// gText_YourName, gText_RivalsName).
    pub words: BTreeMap<String, String>,
    /// Where a Story game begins: the player's room, upstairs at home.
    pub start: Start,
    /// Each text by its label, as the source writes it ("\n", "\p", "{PLAYER}", the closing "$").
    pub texts: BTreeMap<String, String>,
}

/// Where a new game begins (new_game.c WarpToPlayersRoom): the map by its decomp name, and the cell.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Start {
    pub source: String,
    pub x: i32,
    pub y: i32,
}

/// Whose name is being chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Boy,
    Girl,
    Rival,
}

/// The longest name FireRed takes (PLAYER_NAME_LENGTH).
pub const NAME_LENGTH: usize = 7;

impl Intro {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }
    /// The start's map (by world.json's own id) and cell; None when the world has no such map.
    pub fn start_in(&self, world: &crate::World) -> Option<(String, crate::Cell)> {
        let m = world.maps.iter().find(|m| m.source == self.start.source)?;
        Some((m.id.clone(), crate::Cell(self.start.x, self.start.y)))
    }
    /// A word of strings.c by its label; the label itself when the import does not hold it (the tests check
    /// every one the welcome uses is there).
    pub fn word<'a>(&'a self, label: &'a str) -> &'a str {
        self.words.get(label).map_or(label, String::as_str)
    }
    fn list(&self, who: Who) -> &[String] {
        match who {
            Who::Boy => &self.names.boy,
            Who::Girl => &self.names.girl,
            Who::Rival => &self.names.rival,
        }
    }
    /// The name menu (PrintNameChoiceOptions): NEW NAME, then the first `shown` names of the list.
    pub fn menu(&self, who: Who) -> Vec<String> {
        std::iter::once(self.new_name.clone()).chain(self.list(who).iter().take(self.shown).cloned()).collect()
    }
    /// GetDefaultName: a NEW NAME left empty. The player gets a name of the whole list by `draw` (FireRed's
    /// Random() % the list's length); the rival gets the preset that was highlighted (`highlighted`, 0 the first).
    pub fn default_name(&self, who: Who, draw: u16, highlighted: usize) -> String {
        let list = self.list(who);
        match who {
            Who::Rival => list.get(highlighted).or(list.first()).cloned().unwrap_or_default(),
            _ => list.get(usize::from(draw) % list.len().max(1)).cloned().unwrap_or_default(),
        }
    }
    /// A text's pages with the names filled in: "\p" between pages, "\n" and "\l" as line breaks, the closing "$"
    /// dropped. Err for a label the import does not hold.
    pub fn pages(&self, label: &str, player: &str, rival: &str) -> Result<Vec<String>, String> {
        let raw = self.texts.get(label).ok_or_else(|| format!("intro.json has no text {label}"))?;
        let text = raw.trim_end_matches('$').replace("{PLAYER}", player).replace("{RIVAL}", rival);
        Ok(text
            .split("\\p")
            .filter(|p| !p.is_empty())
            .flat_map(|p| scroll_pages(&p.replace("\\n", "\n").replace("\\l", "\n")))
            .collect())
    }
}

/// FireRed's text box shows two lines: a longer text scrolls on at A, two lines at a time (Y-16). One page of at most two
/// lines for each two lines of `page`, empty ones dropped; a page of one or two lines is itself.
pub fn scroll_pages(page: &str) -> Vec<String> {
    let lines: Vec<&str> = page.split('\n').collect();
    lines.chunks(2).map(|c| c.join("\n")).filter(|p| !p.trim().is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn intro() -> Intro {
        Intro::load(std::path::Path::new("data/intro.json")).unwrap()
    }

    /// The name menu is NEW NAME and the first four of each list (PrintNameChoiceOptions), FireRed's own names.
    #[test]
    fn the_name_menus_are_firered_s() {
        let i = intro();
        assert_eq!(i.menu(Who::Boy), ["NEW NAME", "RED", "FIRE", "ASH", "KENE"]);
        assert_eq!(i.menu(Who::Girl), ["NEW NAME", "RED", "FIRE", "OMI", "JODI"]);
        assert_eq!(i.menu(Who::Rival), ["NEW NAME", "GREEN", "GARY", "KAZ", "TORU"]);
        assert_eq!((i.names.boy.len(), i.names.girl.len()), (19, 19));
        let words: Vec<&str> = ["gText_Boy", "gText_Girl", "gText_Yes", "gText_No", "gText_YourName", "gText_RivalsName"].map(|l| i.word(l)).to_vec();
        assert_eq!(words, ["BOY", "GIRL", "YES", "NO", "YOUR NAME?", "RIVAL's NAME?"]);
        assert!(i.names.boy.iter().chain(&i.names.girl).chain(&i.names.rival).all(|n| n.chars().count() <= NAME_LENGTH));
    }

    /// GetDefaultName: the player's from the whole list by the draw, the rival's the highlighted one.
    #[test]
    fn an_empty_new_name_takes_firered_s_default() {
        let i = intro();
        assert_eq!(i.default_name(Who::Boy, 0, 3), "RED");
        assert_eq!(i.default_name(Who::Boy, 19 + 5, 0), i.names.boy[5]);
        assert_eq!(i.default_name(Who::Rival, 999, 2), "KAZ");
    }

    /// A new game begins in the player's room, 2F at (6, 6) (new_game.c 82-86), a cell that can be stood on.
    #[test]
    fn a_new_game_begins_in_the_player_s_room() {
        let world = crate::World::load(std::path::Path::new("data/world.json")).unwrap();
        let (map, cell) = intro().start_in(&world).expect("the room is in the world");
        assert_eq!((map.as_str(), cell), ("bedroom", crate::Cell(6, 6)));
        assert!(world.map(&map).walkable(cell));
    }

    /// Oak's lines with the names filled in, page by page.
    #[test]
    fn oak_s_lines_say_the_names() {
        let i = intro();
        assert_eq!(i.pages("gOakSpeech_Text_LetsGo", "FIRE", "GARY").unwrap()[0], "FIRE!");
        assert_eq!(i.pages("gOakSpeech_Text_ConfirmRivalName", "FIRE", "GARY").unwrap(), ["…Er, was it GARY?"]);
        assert_eq!(i.pages("gOakSpeech_Text_WelcomeToTheWorld", "RED", "BLUE").unwrap().len(), 4);
        assert!(i.pages("gOakSpeech_Text_Nothing", "RED", "BLUE").is_err());
    }

    /// A longer text scrolls on two lines at a time; a page of one or two lines is itself; nothing is lost or reordered.
    #[test]
    fn a_text_scrolls_on_two_lines_at_a_time() {
        assert_eq!(scroll_pages("a"), ["a"]);
        assert_eq!(scroll_pages("a\nb"), ["a\nb"]);
        assert_eq!(scroll_pages("a\nb\nc"), ["a\nb", "c"]);
        assert_eq!(scroll_pages("a\nb\nc\nd\ne"), ["a\nb", "c\nd", "e"]);
        assert!(scroll_pages("").is_empty() && scroll_pages("\n").is_empty());
        // Every text of the welcome comes out as pages of at most two lines, its words in order.
        let i = intro();
        for (label, raw) in &i.texts {
            let Ok(pages) = i.pages(label, "RED", "BLUE") else { continue };
            assert!(pages.iter().all(|p| p.split('\n').count() <= 2), "{label}");
            let words = |t: &str| t.split_whitespace().map(str::to_string).collect::<Vec<_>>();
            let whole = raw.trim_end_matches('$').replace("{PLAYER}", "RED").replace("{RIVAL}", "BLUE").replace("\\p", " ").replace("\\n", " ").replace("\\l", " ");
            assert_eq!(words(&pages.join(" ")), words(&whole), "{label}");
        }
    }
}

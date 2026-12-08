//! The Easy Chat word table and the Trainer Tower's speech layout (0.22.0 TT-3), read by `tools/import_easy_chat.py` into
//! data/easy_chat.json from FireRed's `easy_chat.h`, its word groups, the species and move names, and the normal font's glyph widths.
//!
//! A Tower trainer's speech is six Easy Chat words. `TT_ConvertEasyChatMessageToString` lays them out in 3 columns by 2 rows, and if
//! the widest line is over 196 pixels in FireRed's normal font, in 2 columns by 3 rows with the third line break turned into a page
//! break (`\l`). `speech` does exactly that and returns text the way the field scripts write it: `\n` for a new line, `\l` for a new
//! page. The font width table is FireRed's (the game draws its own font, but the layout rule is decided by the original's widths).
use serde::Deserialize;
use std::collections::BTreeMap;

/// The widest a 3x2 speech may be before it is laid out 2x3, in pixels.
pub const MAX_WIDTH: u32 = 196;

#[derive(Clone, Debug, Deserialize)]
pub struct EasyChat {
    /// What FireRed shows for a word that is not in its group.
    pub unknown: String,
    /// A word's name (`EC_WORD_GOTCHA`, `EC_MOVE2(THIEF)`) to its text.
    pub words: BTreeMap<String, String>,
    /// A character to its width in FireRed's normal font.
    pub widths: BTreeMap<char, u32>,
}

impl EasyChat {
    /// The table as the importer made it (data/easy_chat.json).
    pub fn source() -> Self {
        serde_json::from_str(&crate::made(include_str!(concat!(env!("FR3D_DATA_DIR"), "/easy_chat.json")))).expect("Original Easy Chat words")
    }

    /// The text of one word: "" for none (`0xFFFF`), the unknown text for a name the table does not have.
    pub fn word(&self, word: &crate::tower_sets::Word) -> &str {
        use crate::tower_sets::Word;
        match word {
            Word::Number(_) => "",
            Word::Name(name) => self.words.get(name).map_or(self.unknown.as_str(), String::as_str),
        }
    }

    /// FireRed's `GetStringWidth(FONT_NORMAL, ..)` of the widest line (a newline starts a new line).
    pub fn width(&self, text: &str) -> u32 {
        text.split('\n').map(|line| line.chars().map(|c| self.widths.get(&c).copied().unwrap_or(0)).sum()).max().unwrap_or(0)
    }

    /// `ConvertEasyChatWordsToString`: `rows` lines of `columns` words, a space after each word but the last of a row (and none after an
    /// empty word), lines joined by a real newline.
    fn convert(&self, words: &[crate::tower_sets::Word], columns: usize, rows: usize) -> String {
        let mut lines = Vec::new();
        for r in 0..rows {
            let mut line = String::new();
            for c in 0..columns {
                let w = words.get(r * columns + c);
                let text = w.map_or("", |w| self.word(w));
                line.push_str(text);
                if c + 1 < columns && w.is_some_and(|w| !w.is_empty()) {
                    line.push(' ');
                }
            }
            lines.push(line);
        }
        lines.join("\n")
    }

    /// A speech (`TT_ConvertEasyChatMessageToString`) in the field text's form (`\n`, `\l`).
    pub fn speech(&self, words: &[crate::tower_sets::Word]) -> String {
        let wide = self.convert(words, 3, 2);
        if self.width(&wide) <= MAX_WIDTH {
            return wide.replace('\n', "\\n");
        }
        let tall = self.convert(words, 2, 3);
        let mut lines: Vec<&str> = tall.split('\n').collect();
        let last = lines.split_off(2);
        // Line 1 and 2 are kept; the break after line 2 is a page break, line 3 follows on the next page.
        format!("{}\\l{}", lines.join("\\n"), last.join("\\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tower_sets::{Sets, Word};

    /// Every word of every shipped speech is in the table; FireRed's "???" is never needed and no glyph is missing.
    #[test]
    fn every_shipped_speech_reads() {
        let (ec, sets) = (EasyChat::source(), Sets::source());
        let mut speeches = 0;
        for floor in sets.floors.values() {
            for t in floor.trainers.iter().flatten() {
                for speech in [&t.speech_before, &t.speech_win, &t.speech_lose, &t.speech_after] {
                    assert_eq!(speech.len(), 6, "{}", t.name);
                    for w in speech.iter().filter(|w| !w.is_empty()) {
                        let Word::Name(name) = w else { panic!("{name:?}", name = w) };
                        let text = ec.words.get(name).unwrap_or_else(|| panic!("{}: {name} is not an Easy Chat word", t.name));
                        assert!(text.chars().all(|c| ec.widths.contains_key(&c)), "{name}: {text}");
                    }
                    speeches += 1;
                }
            }
        }
        assert_eq!(speeches, 240);
    }

    fn named(words: &[&str]) -> Vec<Word> {
        words.iter().map(|w| Word::Name((*w).to_string())).collect()
    }

    /// A short speech is 3 columns by 2 rows; a wide one is 2 by 3 with a page break after its second line.
    #[test]
    fn a_wide_speech_is_laid_out_two_by_three() {
        let ec = EasyChat::source();
        let short = named(&["EC_WORD_YES", "EC_WORD_YES", "EC_WORD_YES", "EC_WORD_YES", "EC_WORD_YES", "EC_WORD_YES"]);
        assert_eq!(ec.speech(&short), "YES YES YES\\nYES YES YES");
        let long = named(&["EC_WORD_ENCYCLOPEDIA"; 6]);
        assert!(ec.width(&ec.convert(&long, 3, 2)) > MAX_WIDTH);
        assert_eq!(ec.speech(&long), "ENCYCLOPEDIA ENCYCLOPEDIA\\nENCYCLOPEDIA ENCYCLOPEDIA\\lENCYCLOPEDIA ENCYCLOPEDIA");
    }

    /// An empty word leaves no stray space.
    #[test]
    fn an_empty_word_adds_no_space() {
        let ec = EasyChat::source();
        let mut words = named(&["EC_WORD_YES", "EC_WORD_YES", "EC_WORD_YES", "EC_WORD_YES", "EC_WORD_YES", "EC_WORD_YES"]);
        words[1] = Word::Number(0xFFFF);
        assert_eq!(ec.speech(&words), "YES YES\\nYES YES YES");
    }
}

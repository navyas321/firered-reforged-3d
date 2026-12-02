//! The name entry (BL-2917 nicknames; design BL-2861 section 16; menu look BL-2961 "Text entry"): FireRed's
//! naming screen (naming_screen.c sKeyboardChars) as a grid of keys in three pages, upper case, lower case
//! and symbols, with FireRed's PAGE, BACK and OK on the right. With a controller the D-pad moves, A types
//! the highlighted key (or presses PAGE, BACK or OK), B deletes the last character, Y or View changes the
//! page and Menu finishes. On a keyboard you type; Backspace deletes, Enter finishes, Esc leaves the name as
//! it was. Only the characters of FireRed's three pages can be typed. The length is a parameter: 10 for a
//! Pokemon (POKEMON_NAME_LENGTH), 7 for people (PLAYER_NAME_LENGTH, design BL-2872). This file is the logic;
//! ui_parts::text_entry draws it.

use firered_native_prototype::list_move::{Dir, Shape, Wrap};

/// FireRed's three pages, in the order PAGE steps through them from the first one shown (upper case).
pub const PAGES: [[&str; 4]; 3] = [
    ["ABCDEF .", "GHIJKL ,", "MNOPQRS", "TUVWXYZ"],
    ["abcdef .", "ghijkl ,", "mnopqrs", "tuvwxyz"],
    ["01234", "56789", "!?\u{2642}\u{2640}/-", "\u{2026}\u{201C}\u{201D}\u{2018}'"],
];
/// FireRed's names for the three pages, shown on the PAGE key.
pub const PAGE_NAMES: [&str; 3] = ["UPPER", "lower", "OTHERS"];
/// The longest a Pokemon's nickname and a person's name may be (FireRed's limits).
pub const POKEMON_NAME_MAX: usize = 10;
#[allow(dead_code)]
pub const PERSON_NAME_MAX: usize = 7;

/// The keys of the right-hand column, top to bottom over the four rows (OK takes the lower two, as in FireRed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Page,
    Back,
    Ok,
}
const BUTTONS: [Button; 4] = [Button::Page, Button::Back, Button::Ok, Button::Ok];

/// One press on the open entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    /// A: the highlighted key.
    Choose,
    /// B or Backspace: delete the last character.
    Delete,
    /// Y or View: the next page.
    Page,
    /// Menu or Enter: finished.
    Finish,
    /// Esc: leave, keeping the name as it was.
    Cancel,
    /// A character typed on the keyboard.
    Type(char),
}

/// What a press ended with.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Still entering.
    Open,
    /// Finished: the name typed, or None when it was left empty (the kind's own name comes back).
    Done(Option<String>),
    /// Left with Esc: nothing changes.
    Cancelled,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub text: Vec<char>,
    pub max: usize,
    pub page: usize,
    pub row: usize,
    /// 0 to the page's columns - 1 for a key; the page's column count for the right-hand buttons.
    pub col: usize,
}

/// Whether FireRed's naming screen can type this character (on any page).
pub fn typable(c: char) -> bool {
    PAGES.iter().flatten().any(|row| row.contains(c))
}

fn columns(page: usize) -> usize {
    PAGES[page].iter().map(|r| r.chars().count()).max().unwrap_or(1)
}

impl Entry {
    /// Opens on the upper-case page with `current` filled in (cut to `max` and to typable characters).
    pub fn new(current: &str, max: usize) -> Self {
        let text = current.chars().filter(|c| typable(*c)).take(max).collect();
        Self { text, max, page: 0, row: 0, col: 0 }
    }
    pub fn name(&self) -> String {
        self.text.iter().collect()
    }
    /// The highlighted key: Ok(character) or Err(button). A short row's empty places are never highlighted.
    pub fn highlighted(&self) -> Result<char, Button> {
        if self.col >= columns(self.page) {
            return Err(BUTTONS[self.row]);
        }
        PAGES[self.page][self.row].chars().nth(self.col).ok_or(BUTTONS[self.row])
    }
    fn row_len(&self, row: usize) -> usize {
        PAGES[self.page][row].chars().count()
    }
    /// Keeps the cursor on a real key after a row or page change: past a short row's end goes to the buttons.
    fn settle(&mut self) {
        let cols = columns(self.page);
        if self.col > cols || (self.col < cols && self.col >= self.row_len(self.row)) {
            self.col = cols;
        }
    }
    fn push(&mut self, c: char) {
        if self.text.len() < self.max && typable(c) {
            self.text.push(c);
        }
        // Full: FireRed moves the cursor to OK.
        if self.text.len() == self.max {
            self.col = columns(self.page);
            self.row = 2;
        }
    }
    fn done(&self) -> Outcome {
        let name = self.name();
        let name = name.trim();
        Outcome::Done(if name.is_empty() { None } else { Some(name.to_string()) })
    }
    pub fn press(&mut self, p: Press) -> Outcome {
        let cols = columns(self.page);
        match p {
            // The keyboard is a grid of four rows (up and down wrap) whose columns, with the buttons after a row's last key, wrap
            // round a row (list_move.rs).
            Press::Up | Press::Down => {
                self.row = Shape::Column.step(self.row, 4, if p == Press::Up { Dir::Up } else { Dir::Down }, Wrap::Wraps);
                self.settle();
            }
            Press::Left | Press::Right => {
                let keys = self.row_len(self.row);
                let at = if self.col >= cols { keys } else { self.col };
                let to = Shape::Row.step(at, keys + 1, if p == Press::Left { Dir::Left } else { Dir::Right }, Wrap::Wraps);
                self.col = if to == keys { cols } else { to };
            }
            Press::Choose => match self.highlighted() {
                Ok(c) => self.push(c),
                Err(Button::Page) => return self.press(Press::Page),
                Err(Button::Back) => {
                    self.text.pop();
                }
                Err(Button::Ok) => return self.done(),
            },
            Press::Delete => {
                self.text.pop();
            }
            Press::Page => {
                let on_buttons = self.col >= cols;
                self.page = (self.page + 1) % PAGES.len();
                if on_buttons {
                    self.col = columns(self.page);
                }
                self.settle();
            }
            Press::Finish => return self.done(),
            Press::Cancel => return Outcome::Cancelled,
            Press::Type(c) => self.push(c),
        }
        Outcome::Open
    }
}

#[cfg(test)]
mod tests {
use super::*;

    #[test]
    fn typing_keys_and_the_limit() {
        let mut e = Entry::new("", POKEMON_NAME_MAX);
        // A on the first key types A; right then A types B.
        assert_eq!(e.press(Press::Choose), Outcome::Open);
        e.press(Press::Right);
        e.press(Press::Choose);
        assert_eq!(e.name(), "AB");
        // Keyboard typing: only FireRed's characters, never past the limit; full moves the cursor to OK.
        for c in "cd~#EFGHIJKL".chars() {
            e.press(Press::Type(c));
        }
        assert_eq!(e.name(), "ABcdEFGHIJ");
        assert_eq!(e.highlighted(), Err(Button::Ok));
        assert_eq!(e.press(Press::Choose), Outcome::Done(Some("ABcdEFGHIJ".into())));
        // A person's name stops at 7.
        let mut p = Entry::new("", PERSON_NAME_MAX);
        for c in "ABCDEFGHIJ".chars() {
            p.press(Press::Type(c));
        }
        assert_eq!(p.name(), "ABCDEFG");
    }

    #[test]
    fn delete_page_finish_cancel_and_empty() {
        let mut e = Entry::new("SKY", POKEMON_NAME_MAX);
        e.press(Press::Delete);
        assert_eq!(e.name(), "SK");
        // B on an empty name does nothing; an empty name gives the kind's own name back.
        let mut empty = Entry::new("", POKEMON_NAME_MAX);
        empty.press(Press::Delete);
        assert_eq!(empty.press(Press::Finish), Outcome::Done(None));
        assert_eq!(Entry::new("  ", POKEMON_NAME_MAX).press(Press::Finish), Outcome::Done(None));
        // Esc leaves; the page steps upper, lower, others and back.
        assert_eq!(e.press(Press::Cancel), Outcome::Cancelled);
        let mut pg = Entry::new("", POKEMON_NAME_MAX);
        pg.press(Press::Page);
        assert_eq!(pg.highlighted(), Ok('a'));
        pg.press(Press::Page);
        assert_eq!(pg.highlighted(), Ok('0'));
        pg.press(Press::Page);
        assert_eq!(pg.highlighted(), Ok('A'));
        // Opening keeps only what can be typed, cut to the limit.
        assert_eq!(Entry::new("PIKACHU#12345", POKEMON_NAME_MAX).name(), "PIKACHU123");
    }

    #[test]
    fn the_cursor_reaches_every_key_and_button_and_wraps() {
        for page in 0..PAGES.len() {
            let mut e = Entry::new("", POKEMON_NAME_MAX);
            e.page = page;
            let mut seen = std::collections::HashSet::new();
            for _ in 0..4 {
                for _ in 0..=columns(page) {
                    seen.insert(format!("{:?}", e.highlighted()));
                    e.press(Press::Right);
                }
                e.press(Press::Down);
            }
            // Every key of the page and the three buttons.
            for c in PAGES[page].iter().flat_map(|r| r.chars()) {
                assert!(seen.contains(&format!("{:?}", Ok::<char, Button>(c))), "page {page}: {c:?} never highlighted");
            }
            for b in ["Err(Page)", "Err(Back)", "Err(Ok)"] {
                assert!(seen.contains(b), "page {page}: {b} never highlighted");
            }
        }
        // Left from the first key goes to the buttons; right from the buttons comes back to the first key.
        let mut e = Entry::new("", POKEMON_NAME_MAX);
        e.press(Press::Left);
        assert_eq!(e.highlighted(), Err(Button::Page));
        e.press(Press::Right);
        assert_eq!(e.highlighted(), Ok('A'));
        // Down past a short row's end lands on the buttons, not on an empty place.
        let mut e = Entry::new("", POKEMON_NAME_MAX);
        for _ in 0..7 {
            e.press(Press::Right);
        }
        assert_eq!(e.highlighted(), Ok('.'));
        e.press(Press::Down);
        assert_eq!(e.highlighted(), Ok(','));
        e.press(Press::Down);
        assert_eq!(e.highlighted(), Err(Button::Ok));
    }
}

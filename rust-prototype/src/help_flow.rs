//! The HELP SYSTEM's screens as a plain state machine (help_system.c: the welcome, the main topics, a topic's submenu, the answer page, B steps back one level),
//! step H4. It draws nothing: `Flow` holds where the player is and the rows shown; the screen reads it. The rows are the C's: the main topics a context lists
//! (`TOPIC_FLAGS`, in `TOPIC_ORDER`), a topic's list for the context (`SUBMENU_LISTS`) kept by the filter (`help_filter`), the basic terms after the first gym's badge,
//! then CANCEL (EXIT on the main list).
#![allow(dead_code)]

use super::help_filter::{need, Need};
use super::help_tables as tab;
use super::help_texts as text;

pub const TOPIC_EXIT: usize = 5;
pub const TOPIC_TERMS: usize = 2;

/// What the save tells the help system (flags and items by their C names, any hidden-move machine held).
pub trait Know {
    fn flag(&self, name: &str) -> bool;
    fn item(&self, name: &str) -> bool;
    fn any_hm(&self) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level { Welcome, Main, Submenu, Answer }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key { Up, Down, A, B }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step { Stay, Closed }

/// One row: the submenu id (None for the CANCEL / EXIT row, the C's -2) and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row { pub id: Option<u8>, pub label: &'static str }

/// The main topics a context lists, in the C's order, EXIT last: (topic, words).
pub fn main_rows(context: u8) -> Vec<(usize, &'static str)> {
    let flags = tab::TOPIC_FLAGS.get(context as usize).copied().unwrap_or([false; 6]);
    tab::TOPIC_ORDER.iter().map(|&t| t as usize).filter(|&t| flags[t]).map(|t| (t, tab::TOPIC_TEXT[t].unwrap_or(""))).collect()
}

fn label_of(topic: usize, id: u8) -> &'static str {
    let table: &[Option<&'static str>] = match topic {
        0 => &tab::QUESTION_TEXT,
        1 => &tab::HOW_TO_TEXT,
        2 => &tab::TERM_TEXT,
        3 => &tab::GENERAL_TEXT,
        _ => &tab::TYPE_MATCHUP_TEXT,
    };
    table.get(id as usize).copied().flatten().unwrap_or("")
}

/// IsHelpSystemSubmenuEnabled for one row.
pub fn enabled(k: &dyn Know, topic: usize, id: u8) -> bool {
    match need(topic, id) {
        Need::Always => true,
        Need::Never => false,
        Need::Flag(f) => k.flag(f),
        Need::Item(i) => k.item(i),
        Need::AnyHm => k.any_hm(),
    }
}

/// A topic's submenu for a context: the C's list kept by the filter, the basic terms (terms only, after the first badge), then CANCEL.
pub fn sub_rows(context: u8, topic: usize, k: &dyn Know) -> Vec<Row> {
    let mut out = Vec::new();
    if topic < 5 {
        if let Some(Some(list)) = tab::SUBMENU_LISTS.get(context as usize).map(|r| r[topic]) {
            for &id in list.iter().take_while(|&&i| i != tab::HELP_END) {
                if enabled(k, topic, id) {
                    out.push(Row { id: Some(id), label: label_of(topic, id) });
                }
            }
        }
        if topic == TOPIC_TERMS && k.flag("FLAG_DEFEATED_BROCK") {
            for &id in tab::LIST_TERMS_BASIC.iter().take_while(|&&i| i != tab::HELP_END) {
                out.push(Row { id: Some(id), label: label_of(topic, id) });
            }
        }
    }
    out.push(Row { id: None, label: text::HELP_TEXT_CANCEL });
    out
}

/// The pages of an answer: FireRed's text is cut at `\p` into pages, `\n` and `\l` are line breaks, and a `{NAME}` is the button or sign it names (strings of the help text).
pub fn pages(text: &str) -> Vec<String> {
    let plain = |page: &str| {
        let mut out = String::new();
        let mut rest = page;
        while let Some(i) = rest.find('{') {
            out.push_str(&rest[..i]);
            let Some(j) = rest[i..].find('}') else { break };
            out.push_str(match &rest[i + 1..i + j] {
                "PLUS" => "+", "CIRCLE_1" => "1)", "CIRCLE_2" => "2)", "CIRCLE_3" => "3)", "CIRCLE_4" => "4)", "CIRCLE_5" => "5)", "CIRCLE_6" => "6)",
                "A_BUTTON" => "A", "B_BUTTON" => "B", "L_BUTTON" => "L", "R_BUTTON" => "R", "START_BUTTON" => "START", "SELECT_BUTTON" => "SELECT",
                "DPAD_UPDOWN" => "up/down", "DPAD_LEFTRIGHT" => "left/right", "DPAD_NONE" => "the + Control Pad", _ => "",
            });
            rest = &rest[i + j + 1..];
        }
        out.push_str(rest);
        out.replace("\\n", "\n").replace("\\l", "\n")
    };
    text.split("\\p").map(plain).collect()
}

/// The answer's text for a row of a topic (the page the A button opens).
pub fn answer_of(topic: usize, id: u8) -> &'static str {
    let table: &[Option<&'static str>] = match topic {
        0 => &tab::ANSWER_TEXT,
        1 => &tab::HOW_TO_TEXT_TEXT,
        2 => &tab::TERM_DEFINITION_TEXT,
        3 => &tab::GENERAL_DESCRIPTION_TEXT,
        _ => &tab::TYPE_MATCHUP_DESCRIPTION_TEXT,
    };
    table.get(id as usize).copied().flatten().unwrap_or("")
}

/// Where the player is. Opens on the welcome the first time (`first`), else on the main list.
#[derive(Clone, Debug)]
pub struct Flow {
    pub context: u8,
    pub level: Level,
    pub topic: usize,
    pub main_cursor: usize,
    pub sub_cursor: usize,
    pub answer: Option<(usize, u8)>,
    pub page: usize,
    main: Vec<(usize, &'static str)>,
    sub: Vec<Row>,
}

impl Flow {
    pub fn open(context: u8, first: bool) -> Flow {
        let main = main_rows(context);
        Flow { context, level: if first { Level::Welcome } else { Level::Main }, topic: 0, main_cursor: 0, sub_cursor: 0, answer: None, page: 0, main, sub: Vec::new() }
    }

    pub fn main(&self) -> &[(usize, &'static str)] { &self.main }
    pub fn sub(&self) -> &[Row] { &self.sub }

    /// One press. The welcome goes to the main list on A or B; B in the main list closes; EXIT and CANCEL do what B does.
    pub fn press(&mut self, key: Key, k: &dyn Know) -> Step {
        match self.level {
            Level::Welcome => {
                if matches!(key, Key::A | Key::B) { self.level = Level::Main; }
            }
            Level::Main => match key {
                Key::Up => self.main_cursor = self.main_cursor.checked_sub(1).unwrap_or(self.main.len() - 1),
                Key::Down => self.main_cursor = (self.main_cursor + 1) % self.main.len(),
                Key::B => return Step::Closed,
                Key::A => {
                    let (topic, _) = self.main[self.main_cursor];
                    if topic == TOPIC_EXIT { return Step::Closed; }
                    self.topic = topic;
                    self.sub = sub_rows(self.context, topic, k);
                    self.sub_cursor = 0;
                    self.level = Level::Submenu;
                }
            },
            Level::Submenu => match key {
                Key::Up => self.sub_cursor = self.sub_cursor.checked_sub(1).unwrap_or(self.sub.len() - 1),
                Key::Down => self.sub_cursor = (self.sub_cursor + 1) % self.sub.len(),
                Key::B => self.level = Level::Main,
                Key::A => match self.sub[self.sub_cursor].id {
                    None => self.level = Level::Main,
                    Some(id) => { self.answer = Some((self.topic, id)); self.page = 0; self.level = Level::Answer; }
                },
            },
            Level::Answer => {
                // A turns the page; on the last page A, and B at any time, go back to the submenu.
                let more = self.answer.is_some_and(|(t, id)| self.page + 1 < pages(answer_of(t, id)).len());
                if key == Key::A && more {
                    self.page += 1;
                } else if matches!(key, Key::A | Key::B) {
                    self.answer = None;
                    self.level = Level::Submenu;
                }
            }
        }
        Step::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Save { flags: &'static [&'static str], hm: bool }
    impl Know for Save {
        fn flag(&self, n: &str) -> bool { self.flags.contains(&n) }
        fn item(&self, _: &str) -> bool { false }
        fn any_hm(&self) -> bool { self.hm }
    }
    const NEW: Save = Save { flags: &[], hm: false };

    #[test]
    fn the_main_list_is_what_the_context_lists_in_the_cs_order_with_exit_last() {
        let words = |c| main_rows(c).iter().map(|&(t, _)| t).collect::<Vec<_>>();
        assert_eq!(words(crate::help_system::OVERWORLD), vec![0, 1, 2, TOPIC_EXIT]);       // what to do, how to do, terms, exit (no about, no type list)
        assert_eq!(words(crate::help_system::GYM), vec![0, 1, 2, 4, TOPIC_EXIT]);
        assert_eq!(words(crate::help_system::TITLE_SCREEN), vec![3, TOPIC_EXIT]);
        assert_eq!(words(crate::help_system::NONE), vec![TOPIC_EXIT]);
    }

    #[test]
    fn a_submenu_lists_only_what_the_save_allows_then_cancel() {
        let rows = sub_rows(crate::help_system::PLAYERS_HOUSE, 0, &NEW);
        assert!(rows.iter().all(|r| r.id.map_or(true, |i| enabled(&NEW, 0, i))));
        assert_eq!(rows.last().unwrap(), &Row { id: None, label: "CANCEL" });
    }

    #[test]
    fn the_basic_terms_come_only_after_the_first_badge_and_only_under_terms() {
        let ctx = crate::help_system::OVERWORLD;
        let before = sub_rows(ctx, TOPIC_TERMS, &NEW).len();
        let after = sub_rows(ctx, TOPIC_TERMS, &Save { flags: &["FLAG_DEFEATED_BROCK"], hm: false }).len();
        assert_eq!(after, before + tab::LIST_TERMS_BASIC.iter().filter(|&&i| i != tab::HELP_END).count());
        assert_eq!(sub_rows(ctx, 0, &Save { flags: &["FLAG_DEFEATED_BROCK"], hm: false }).len(), sub_rows(ctx, 0, &NEW).len());
    }

    #[test]
    fn b_steps_back_one_level_and_b_in_the_main_list_closes() {
        let mut f = Flow::open(crate::help_system::OVERWORLD, true);
        assert_eq!(f.level, Level::Welcome);
        f.press(Key::A, &NEW);
        assert_eq!(f.level, Level::Main);
        f.press(Key::A, &NEW);                         // WHAT SHOULD I DO
        assert_eq!(f.level, Level::Submenu);
        f.press(Key::A, &NEW);                         // the first row's answer
        assert_eq!(f.level, Level::Answer);
        assert!(f.answer.is_some());
        assert_eq!(f.press(Key::B, &NEW), Step::Stay);
        assert_eq!(f.level, Level::Submenu);
        f.press(Key::B, &NEW);
        assert_eq!(f.level, Level::Main);
        assert_eq!(f.press(Key::B, &NEW), Step::Closed);
    }

    #[test]
    fn exit_closes_and_cancel_goes_back_and_the_cursor_wraps() {
        let mut f = Flow::open(crate::help_system::TITLE_SCREEN, false);
        assert_eq!(f.main().len(), 2);
        f.press(Key::Up, &NEW);                        // wraps to EXIT
        assert_eq!(f.press(Key::A, &NEW), Step::Closed);
        let mut g = Flow::open(crate::help_system::TITLE_SCREEN, false);
        g.press(Key::A, &NEW);                         // ABOUT THIS GAME
        g.press(Key::Up, &NEW);                        // wraps to CANCEL
        g.press(Key::A, &NEW);
        assert_eq!(g.level, Level::Main);
    }

    #[test]
    fn an_answer_is_cut_at_p_and_its_line_breaks_and_signs_are_made_plain() {
        assert_eq!(pages("One\\nTwo\\lThree\\pFour {A_BUTTON}{PLUS}"), vec!["One\nTwo\nThree".to_string(), "Four A+".to_string()]);
        // every answer of every context has at least one page of words
        for ctx in 0..crate::help_system::COUNT {
            for topic in 0..5 {
                for r in sub_rows(ctx, topic, &NEW).iter().filter_map(|r| r.id) {
                    assert!(!pages(answer_of(topic, r)).is_empty());
                }
            }
        }
    }

    #[test]
    fn a_is_the_next_page_and_the_last_pages_a_goes_back() {
        let mut f = Flow::open(crate::help_system::OVERWORLD, false);
        f.press(Key::A, &NEW);
        f.press(Key::A, &NEW);
        let (t, id) = f.answer.unwrap();
        let n = pages(answer_of(t, id)).len();
        for _ in 1..n { f.press(Key::A, &NEW); assert_eq!(f.level, Level::Answer); }
        f.press(Key::A, &NEW);
        assert_eq!(f.level, Level::Submenu);
    }
}

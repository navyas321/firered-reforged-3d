//! Oak's welcome (0.10.0 S-3, Y-4 to Y-7): what a NEW GAME shows before the bedroom, as FireRed's oak_speech.c runs
//! it, step by step. This file is the logic (which line is up, which question is asked, what a press does); the
//! screen draws it. The texts and preset names are FireRed's, imported (firered_native_prototype::intro).
//!
//! The order: one controls page (Y-4, it follows the device in use; drawn by the screen), FireRed's three adventure
//! pages (gPikachuIntro_Text_Page1-3; B goes back a page), Oak's lines (WelcomeToTheWorld to
//! TellMeALittleAboutYourself), BOY or GIRL when both models exist (Y-7, else a boy), then the names as the C does
//! them (oak_speech.c 1351-1566):
//! - the player: "Let's begin with your name. What is it?", straight to the name entry (no preset menu); an empty
//!   name takes a random name of the whole list (GetDefaultName); "Right… So your name is {PLAYER}." YES or NO;
//!   NO (or B) opens the name entry again;
//! - the rival: "This is my grandson. ...", then NEW NAME and four presets (B does nothing); NEW NAME opens the
//!   entry (empty: the first preset); "…Er, was it {RIVAL}?" YES or NO; NO (or B) asks again ("Your rival's name,
//!   what was it now?");
//! then RememberRivalsName and LetsGo, and the welcome is done (the shrink into the bedroom is the screen's).
use super::name_entry::{self, Entry, Outcome};
use firered_native_prototype::intro::{Intro, NAME_LENGTH, Who};
use std::collections::VecDeque;

/// A press on the welcome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// A: the next page, or the highlighted answer.
    A,
    /// B: back a page on the adventure pages; NO on a YES / NO question; nothing on the rival's menu.
    B,
    Up,
    Down,
    /// A press on the open name entry.
    Name(name_entry::Press),
}

/// The question that is up with the line, if any.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// BOY or GIRL (gText_Boy, gText_Girl).
    Gender,
    /// YES or NO.
    YesNo,
    /// NEW NAME and the rival's presets.
    RivalMenu(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Controls,
    Adventure(usize),
    Oak,
    Gender,
    YourName,
    TypingPlayer,
    ConfirmPlayer,
    WhatWasHisName,
    RivalMenu,
    TypingRival,
    ConfirmRival,
    Closing,
    Done,
}

const ADVENTURE: [&str; 3] = ["gPikachuIntro_Text_Page1", "gPikachuIntro_Text_Page2", "gPikachuIntro_Text_Page3"];
const OAK: [&str; 5] = [
    "gOakSpeech_Text_WelcomeToTheWorld",
    "gOakSpeech_Text_ThisWorld",
    "gOakSpeech_Text_IsInhabitedFarAndWide",
    "gOakSpeech_Text_IStudyPokemon",
    "gOakSpeech_Text_TellMeALittleAboutYourself",
];

pub struct Welcome {
    intro: Intro,
    stage: Stage,
    /// The line up now, and the pages still to come before the next step.
    pub line: String,
    queue: VecDeque<String>,
    /// The highlighted answer of the question up (0 the first).
    pub cursor: usize,
    /// The open name entry, when a name is being typed.
    pub entry: Option<Entry>,
    pub gender: Who,
    pub player: String,
    pub rival: String,
    /// Both player models exist (Y-7): BOY or GIRL is asked.
    two_models: bool,
    /// FireRed's Random() for an empty player name (GetDefaultName), drawn by the caller.
    draw: u16,
}

impl Welcome {
    pub fn new(intro: Intro, two_models: bool, draw: u16) -> Self {
        Self {
            intro,
            stage: Stage::Controls,
            line: String::new(),
            queue: VecDeque::new(),
            cursor: 0,
            entry: None,
            gender: Who::Boy,
            player: String::new(),
            rival: String::new(),
            two_models,
            draw,
        }
    }
    /// The controls page is up (Y-4): the screen draws it for the device in use.
    pub fn on_controls(&self) -> bool {
        self.stage == Stage::Controls
    }
    pub fn done(&self) -> bool {
        self.stage == Stage::Done
    }
    /// The question up now with the line.
    pub fn asking(&self) -> Option<Ask> {
        match self.stage {
            Stage::Gender if self.queue.is_empty() => Some(Ask::Gender),
            Stage::ConfirmPlayer | Stage::ConfirmRival if self.queue.is_empty() => Some(Ask::YesNo),
            Stage::RivalMenu if self.queue.is_empty() => Some(Ask::RivalMenu(self.intro.menu(Who::Rival))),
            _ => None,
        }
    }
    fn say(&mut self, labels: &[&str]) -> Result<(), String> {
        let (player, rival) = (self.player.clone(), self.rival.clone());
        let mut pages = Vec::new();
        for label in labels {
            pages.extend(self.intro.pages(label, &player, &rival)?);
        }
        self.queue = pages.into();
        self.line = self.queue.pop_front().unwrap_or_default();
        Ok(())
    }
    fn go(&mut self, stage: Stage) -> Result<(), String> {
        self.stage = stage;
        self.cursor = 0;
        match stage {
            Stage::Adventure(n) => self.say(&[ADVENTURE[n]])?,
            Stage::Oak => self.say(&OAK)?,
            Stage::Gender => self.say(&["gOakSpeech_Text_AskPlayerGender"])?,
            Stage::YourName => self.say(&["gOakSpeech_Text_YourNameWhatIsIt"])?,
            Stage::TypingPlayer | Stage::TypingRival => self.entry = Some(Entry::new("", NAME_LENGTH)),
            Stage::ConfirmPlayer => self.say(&["gOakSpeech_Text_SoYourNameIsPlayer"])?,
            Stage::WhatWasHisName => self.say(&["gOakSpeech_Text_WhatWasHisName"])?,
            Stage::ConfirmRival => self.say(&["gOakSpeech_Text_ConfirmRivalName"])?,
            Stage::Closing => self.say(&["gOakSpeech_Text_RememberRivalsName", "gOakSpeech_Text_LetsGo"])?,
            Stage::Controls | Stage::RivalMenu | Stage::Done => {}
        }
        Ok(())
    }
    /// The step after one whose lines are all read.
    fn next(&mut self) -> Result<(), String> {
        let next = match self.stage {
            Stage::Controls => Stage::Adventure(0),
            Stage::Adventure(n) if n + 1 < ADVENTURE.len() => Stage::Adventure(n + 1),
            Stage::Adventure(_) if self.two_models => Stage::Oak,
            Stage::Adventure(_) => Stage::Oak,
            Stage::Oak if self.two_models => Stage::Gender,
            Stage::Oak => Stage::YourName,
            Stage::YourName => Stage::TypingPlayer,
            Stage::WhatWasHisName => Stage::RivalMenu,
            Stage::Closing => Stage::Done,
            other => other,
        };
        self.go(next)
    }
    pub fn press(&mut self, key: Key) -> Result<(), String> {
        // The name entry takes the presses while it is open.
        if let Some(entry) = self.entry.as_mut() {
            let Key::Name(p) = key else { return Ok(()) };
            match entry.press(p) {
                Outcome::Open | Outcome::Cancelled => return Ok(()),
                Outcome::Done(name) => {
                    self.entry = None;
                    if self.stage == Stage::TypingPlayer {
                        self.player = name.unwrap_or_else(|| self.intro.default_name(self.gender, self.draw, 0));
                        return self.go(Stage::ConfirmPlayer);
                    }
                    self.rival = name.unwrap_or_else(|| self.intro.default_name(Who::Rival, 0, 0));
                    return self.go(Stage::ConfirmRival);
                }
            }
        }
        if let Some(ask) = self.asking() {
            let count = match &ask {
                Ask::Gender | Ask::YesNo => 2,
                Ask::RivalMenu(items) => items.len(),
            };
            match key {
                Key::Up => self.cursor = self.cursor.saturating_sub(1),
                Key::Down => self.cursor = (self.cursor + 1).min(count - 1),
                Key::A => return self.answer(self.cursor),
                Key::B if ask == Ask::YesNo => return self.answer(1),
                _ => {}
            }
            return Ok(());
        }
        match key {
            Key::A => match self.queue.pop_front() {
                Some(page) => self.line = page,
                None => self.next()?,
            },
            Key::B => {
                if let Stage::Adventure(n) = self.stage {
                    if n > 0 {
                        self.go(Stage::Adventure(n - 1))?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn answer(&mut self, choice: usize) -> Result<(), String> {
        match self.stage {
            Stage::Gender => {
                self.gender = if choice == 0 { Who::Boy } else { Who::Girl };
                self.go(Stage::YourName)
            }
            Stage::ConfirmPlayer if choice == 0 => self.go(Stage::WhatWasHisName),
            Stage::ConfirmPlayer => self.go(Stage::TypingPlayer),
            Stage::RivalMenu if choice == 0 => self.go(Stage::TypingRival),
            Stage::RivalMenu => {
                self.rival = self.intro.default_name(Who::Rival, 0, choice - 1);
                self.go(Stage::ConfirmRival)
            }
            Stage::ConfirmRival if choice == 0 => self.go(Stage::Closing),
            Stage::ConfirmRival => {
                // RepeatNameQuestion: the menu again, with "Your rival's name, what was it now?".
                self.go(Stage::RivalMenu)?;
                self.line = self.intro.pages("gOakSpeech_Text_YourRivalsNameWhatWasIt", &self.player, &self.rival)?.concat();
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::name_entry::Press;

    fn welcome(two_models: bool) -> Welcome {
        Welcome::new(Intro::load(std::path::Path::new("data/intro.json")).unwrap(), two_models, 2)
    }
    /// A until the step changes into a question or the name entry.
    fn read_on(w: &mut Welcome) {
        for _ in 0..64 {
            if w.asking().is_some() || w.entry.is_some() || w.done() {
                return;
            }
            w.press(Key::A).unwrap();
        }
        panic!("never stopped at a question: {}", w.line);
    }
    fn type_name(w: &mut Welcome, name: &str) {
        for c in name.chars() {
            w.press(Key::Name(Press::Type(c))).unwrap();
        }
        w.press(Key::Name(Press::Finish)).unwrap();
    }

    /// The whole welcome as FireRed runs it, one model (no BOY or GIRL): the controls page, three adventure pages
    /// (B back a page), Oak's lines, the player's name typed and confirmed, a rival preset confirmed, the closing.
    #[test]
    fn the_welcome_runs_as_firered_s() {
        let mut w = welcome(false);
        assert!(w.on_controls());
        w.press(Key::A).unwrap();
        assert!(w.line.starts_with("In the world which you are about to"), "{}", w.line);
        w.press(Key::A).unwrap();
        w.press(Key::B).unwrap();
        assert!(w.line.starts_with("In the world"), "B goes back a page");
        read_on(&mut w);
        assert!(w.entry.is_some(), "straight to the name entry: {}", w.line);
        assert_eq!(w.gender, Who::Boy);
        type_name(&mut w, "FIRE");
        assert_eq!((w.player.as_str(), w.asking()), ("FIRE", Some(Ask::YesNo)), "a one-page line: YES / NO with it");
        assert!(w.line.contains("So your name is FIRE."), "{}", w.line);
        read_on(&mut w);
        assert_eq!(w.asking(), Some(Ask::YesNo));
        w.press(Key::A).unwrap();
        read_on(&mut w);
        assert_eq!(w.asking(), Some(Ask::RivalMenu(vec!["NEW NAME".into(), "GREEN".into(), "GARY".into(), "KAZ".into(), "TORU".into()])));
        w.press(Key::B).unwrap();
        assert!(w.asking().is_some(), "B does nothing on the rival's menu");
        w.press(Key::Down).unwrap();
        w.press(Key::Down).unwrap();
        w.press(Key::A).unwrap();
        assert_eq!(w.rival, "GARY");
        assert!(w.line.contains("was it GARY?"), "{}", w.line);
        read_on(&mut w);
        w.press(Key::A).unwrap();
        assert!(w.line.contains("His name is GARY!"), "{}", w.line);
        read_on(&mut w);
        assert!(w.done());
    }

    /// NO on the player's name opens the entry again; an empty name is a random one of the whole list; NO on the
    /// rival's asks again; NEW NAME left empty is the first preset; BOY or GIRL when both models exist.
    #[test]
    fn no_and_empty_names_follow_firered() {
        let mut w = welcome(true);
        read_on(&mut w);
        assert_eq!(w.asking(), Some(Ask::Gender));
        w.press(Key::Down).unwrap();
        w.press(Key::A).unwrap();
        assert_eq!(w.gender, Who::Girl);
        read_on(&mut w);
        type_name(&mut w, "");
        assert_eq!(w.player, w.intro.names.girl[2], "the draw (2) over the whole girl's list");
        read_on(&mut w);
        w.press(Key::B).unwrap();
        assert!(w.entry.is_some(), "NO: the name entry again");
        type_name(&mut w, "LEAF");
        read_on(&mut w);
        w.press(Key::A).unwrap();
        read_on(&mut w);
        w.press(Key::A).unwrap();
        assert!(w.entry.is_some(), "NEW NAME");
        type_name(&mut w, "");
        assert_eq!(w.rival, "GREEN");
        read_on(&mut w);
        w.press(Key::Down).unwrap();
        w.press(Key::A).unwrap();
        assert!(matches!(w.asking(), Some(Ask::RivalMenu(_))) && w.line.starts_with("Your rival's name"), "{}", w.line);
    }
}

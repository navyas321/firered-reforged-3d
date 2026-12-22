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
use firered_native_prototype::controls_guide;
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

/// Who FireRed shows beside the lines (its trainer pictures: OAK_PIC, the player's, RIVAL_PIC).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Oak,
    Player,
    Rival,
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
    /// The controls guide's page (controls_guide.rs): FireRed's three, then this game's two.
    Guide(usize),
    Adventure(usize),
    /// The exit jingle between the adventure pages and OAK (oak_speech.c PIKACHU_INTRO_EXIT, MUS_NEW_GAME_EXIT).
    Exit,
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
    /// The player's picture shrinks away (oak_speech.c Task_OakSpeech_SetUpExitAnimation, ShrinkPlayerPic, FadePlayerPicToBlack) before the game begins.
    Shrink,
    Done,
}

/// How long the exit holds before OAK (oak_speech.c Task_PikachuIntro_*): the page fades for 24 frames, the screen fades to black
/// in 16 steps of 2 frames (32), and OAK's scene waits 80 more: 136 sixtieths of a second, longer than the 2.01 s exit jingle, which
/// is heard whole.
pub const EXIT_FRAMES: u32 = 24 + 32 + 80;

const ADVENTURE: [&str; 3] = ["gPikachuIntro_Text_Page1", "gPikachuIntro_Text_Page2", "gPikachuIntro_Text_Page3"];
const OAK: [&str; 5] = [
    "gOakSpeech_Text_WelcomeToTheWorld",
    "gOakSpeech_Text_ThisWorld",
    "gOakSpeech_Text_IsInhabitedFarAndWide",
    "gOakSpeech_Text_IStudyPokemon",
    "gOakSpeech_Text_TellMeALittleAboutYourself",
];

/// The wait before the shrink begins (Task_OakSpeech_LetsGo: tTimer = 30 after the text), the shrink's steps (every 20 frames the scale delta falls 32 from 256 until it is
/// 96: five steps), SE_WARP_IN on the shrink timer's 40th frame, and the fade to black that follows (tPlayerPicFadeOutTimer = 36).
pub const SHRINK_WAIT: u32 = 30;
pub const SHRINK_STEP: u32 = 20;
pub const SHRINK_STEPS: u32 = 5;
pub const SHRINK_WARP_AT: u32 = 40;
pub const SHRINK_FADE: u32 = 36;

pub struct Welcome {
    intro: Intro,
    stage: Stage,
    /// The line up now, and the pages still to come before the next step.
    pub line: String,
    queue: VecDeque<(&'static str, String)>,
    /// The text the line up is a page of (its label).
    said: &'static str,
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
    /// Only the controls guide, opened again from OPTION: it ends after its last page, and names nobody.
    pub guide_only: bool,
    exit_left: u32,
    /// NIDORAN F's cry is due (oak_speech.c Task_OakSpeech_IntroducePokemon: `PlayCry_Normal(INTRO_SPECIES, 0)` as "is inhabited far and wide" is printed): the screen takes it.
    cry_due: bool,
    /// Frames since the closing line was read (the shrink's clock).
    shrink: u32,
    /// SE_WARP_IN is due now (once).
    warp_due: bool,
}

impl Welcome {
    pub fn new(intro: Intro, two_models: bool, draw: u16) -> Self {
        Self {
            intro,
            stage: Stage::Guide(0),
            line: String::new(),
            queue: VecDeque::new(),
            said: "",
            cursor: 0,
            entry: None,
            gender: Who::Boy,
            player: String::new(),
            rival: String::new(),
            two_models,
            draw,
            guide_only: false,
            exit_left: 0,
            cry_due: false,
            shrink: 0,
            warp_due: false,
        }
    }
    /// The controls guide alone (OPTION's HELP): its pages, A on the last or B on the first closes it.
    pub fn guide(intro: Intro) -> Self {
        Self { guide_only: true, ..Self::new(intro, false, 0) }
    }
    /// The guide's page up now (0 to 4), while the controls guide is.
    pub fn guide_page(&self) -> Option<usize> {
        match self.stage {
            Stage::Guide(n) => Some(n),
            _ => None,
        }
    }
    /// The adventure page up now (0 to 2), while the adventure pages are.
    pub fn adventure_page(&self) -> Option<usize> {
        match self.stage {
            Stage::Adventure(n) => Some(n),
            _ => None,
        }
    }
    /// The exit jingle is playing.
    pub fn exiting(&self) -> bool {
        self.stage == Stage::Exit
    }
    /// The adventure pages' PIKACHU is up (oak_speech.c: the PIKACHU pages show it in place of a person).
    pub fn pikachu_shown(&self) -> bool {
        matches!(self.stage, Stage::Adventure(_))
    }
    /// The song of this step, by its file's name (FireRed's: the controls guide MUS_NEW_GAME_INSTRUCT, the adventure pages
    /// MUS_NEW_GAME_INTRO, the exit MUS_NEW_GAME_EXIT, then OAK's MUS_ROUTE24).
    pub fn theme(&self) -> &'static str {
        match self.stage {
            Stage::Guide(_) => "new_game_instruct",
            Stage::Adventure(_) => "new_game_intro",
            Stage::Exit => "new_game_exit",
            _ => "song-292",
        }
    }
    /// Time passes (sixtieths of a second): the exit jingle plays its length and OAK comes.
    pub fn tick(&mut self, frames: u32) -> Result<(), String> {
        if self.stage == Stage::Shrink {
            let before = self.shrink;
            self.shrink += frames;
            let warp = SHRINK_WAIT + SHRINK_WARP_AT;
            if before < warp && self.shrink >= warp {
                self.warp_due = true;
            }
            if self.shrink >= SHRINK_WAIT + SHRINK_STEP * SHRINK_STEPS + SHRINK_FADE {
                return self.go(Stage::Done);
            }
        }
        if self.stage == Stage::Exit {
            self.exit_left = self.exit_left.saturating_sub(frames);
            if self.exit_left == 0 {
                return self.next();
            }
        }
        Ok(())
    }
    /// The controls page is up (Y-4): the screen draws it for the device in use.
    pub fn on_controls(&self) -> bool {
        matches!(self.stage, Stage::Guide(_))
    }
    pub fn done(&self) -> bool {
        self.stage == Stage::Done
    }
    /// FireRed's texts and words (the screen's controls page and answers).
    pub fn intro(&self) -> &Intro {
        &self.intro
    }
    /// The naming screen's title while a name is typed (gText_YourName, gText_RivalsName).
    pub fn entry_title(&self) -> Option<&str> {
        match self.stage {
            Stage::TypingPlayer => Some(self.intro.word("gText_YourName")),
            Stage::TypingRival => Some(self.intro.word("gText_RivalsName")),
            _ => None,
        }
    }
    /// The answers of the question up, in FireRed's words (BOY / GIRL, YES / NO, the rival's menu).
    pub fn answers(&self) -> Vec<String> {
        match self.asking() {
            Some(Ask::Gender) => vec![self.intro.word("gText_Boy").into(), self.intro.word("gText_Girl").into()],
            Some(Ask::YesNo) => vec![self.intro.word("gText_Yes").into(), self.intro.word("gText_No").into()],
            Some(Ask::RivalMenu(items)) => items,
            None => vec![],
        }
    }
    /// Who stands on the stage, as FireRed's LoadTrainerPic calls change it (oak_speech.c 1114, 1343, 1551, 1582):
    /// OAK from his first line through BOY or GIRL; the player from "your name" to its YES; the rival from "what was
    /// his name" through RememberRivalsName; the player again for LetsGo. Nobody on the controls and adventure pages.
    pub fn figure(&self) -> Option<Figure> {
        match self.stage {
            Stage::Guide(_) | Stage::Adventure(_) | Stage::Exit | Stage::Done => None,
            Stage::Oak | Stage::Gender => Some(Figure::Oak),
            Stage::YourName | Stage::TypingPlayer | Stage::ConfirmPlayer => Some(Figure::Player),
            Stage::WhatWasHisName | Stage::RivalMenu | Stage::TypingRival | Stage::ConfirmRival => Some(Figure::Rival),
            Stage::Closing | Stage::Shrink if self.said == "gOakSpeech_Text_LetsGo" => Some(Figure::Player),
            Stage::Closing | Stage::Shrink => Some(Figure::Rival),
        }
    }
    /// NIDORAN F is out of its ball: from IsInhabitedFarAndWide to the end of IStudyPokemon (FireRed releases it
    /// after ThisWorld and returns it after IStudyPokemon, oak_speech.c 1155-1222).
    pub fn nidoran_shown(&self) -> bool {
        matches!(self.said, "gOakSpeech_Text_IsInhabitedFarAndWide" | "gOakSpeech_Text_IStudyPokemon")
    }
    /// The highlighted answer as a click would choose it (the screen's mouse): `i` of the answers.
    pub fn choose(&mut self, i: usize) -> Result<(), String> {
        if self.asking().is_none() || i >= self.answers().len() {
            return Ok(());
        }
        self.cursor = i;
        self.answer(i)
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
    fn say(&mut self, labels: &[&'static str]) -> Result<(), String> {
        let (player, rival) = (self.player.clone(), self.rival.clone());
        let mut pages = Vec::new();
        for label in labels {
            pages.extend(self.intro.pages(label, &player, &rival)?.into_iter().map(|p| (*label, p)));
        }
        self.queue = pages.into();
        self.turn_page();
        Ok(())
    }
    fn turn_page(&mut self) {
        let (said, line) = self.queue.pop_front().unwrap_or_default();
        (self.said, self.line) = (said, line);
        if said == "gOakSpeech_Text_IsInhabitedFarAndWide" {
            self.cry_due = true;
        }
    }
    /// The player's picture's scale (across, down) while it shrinks (SetBgAffine with Q_8_8_inv of the scale delta less 8 across and 16 down, the delta 256 less 32 at
    /// each step); None before and after.
    pub fn shrink_scale(&self) -> Option<(f32, f32)> {
        if self.stage != Stage::Shrink || self.shrink < SHRINK_WAIT {
            return None;
        }
        let steps = ((self.shrink - SHRINK_WAIT) / SHRINK_STEP).min(SHRINK_STEPS) as f32;
        if steps == 0. {
            return None;
        }
        let (old, now) = (256. - 32. * (steps - 1.), 256. - 32. * steps);
        Some(((old - 8.) / 256., (now - 16.) / 256.))
    }
    /// Whether SE_WARP_IN is due now (once, 40 frames into the shrink).
    pub fn take_warp(&mut self) -> bool {
        std::mem::take(&mut self.warp_due)
    }
    /// Whether NIDORAN F's cry is due now (once, as its page is printed).
    pub fn take_cry(&mut self) -> bool {
        std::mem::take(&mut self.cry_due)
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
            Stage::Exit => self.exit_left = EXIT_FRAMES,
            Stage::Shrink => self.shrink = 0,
            Stage::Guide(_) | Stage::RivalMenu | Stage::Done => {}
        }
        Ok(())
    }
    /// The step after one whose lines are all read.
    fn next(&mut self) -> Result<(), String> {
        let next = match self.stage {
            Stage::Guide(n) if n + 1 < controls_guide::PAGES.len() => Stage::Guide(n + 1),
            Stage::Guide(_) if self.guide_only => Stage::Done,
            Stage::Guide(_) => Stage::Adventure(0),
            Stage::Adventure(n) if n + 1 < ADVENTURE.len() => Stage::Adventure(n + 1),
            Stage::Adventure(_) => Stage::Exit,
            Stage::Exit => Stage::Oak,
            Stage::Oak if self.two_models => Stage::Gender,
            Stage::Oak => Stage::YourName,
            Stage::YourName => Stage::TypingPlayer,
            Stage::WhatWasHisName => Stage::RivalMenu,
            Stage::Closing => Stage::Shrink,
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
        if matches!(self.stage, Stage::Exit | Stage::Shrink) {
            return Ok(());
        }
        match key {
            Key::A if self.queue.is_empty() => self.next()?,
            Key::A => self.turn_page(),
            Key::B => match self.stage {
                Stage::Adventure(n) if n > 0 => self.go(Stage::Adventure(n - 1))?,
                Stage::Guide(n) if n > 0 => self.go(Stage::Guide(n - 1))?,
                // FireRed's first page has no BACK; the guide read again from OPTION closes on it.
                Stage::Guide(_) if self.guide_only => self.go(Stage::Done)?,
                _ => {}
            },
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
        Welcome::new(Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap(), two_models, 2)
    }
    /// A until the step changes into a question or the name entry.
    fn read_on(w: &mut Welcome) {
        for _ in 0..64 {
            if w.asking().is_some() || w.entry.is_some() || w.done() {
                return;
            }
            w.tick(EXIT_FRAMES).unwrap();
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

    /// oak_speech.c Task_OakSpeech_IntroducePokemon: NIDORAN F cries as "is inhabited far and wide" is printed, once, and at no other line.
    #[test]
    fn nidoran_f_cries_as_its_page_is_printed_once() {
        let mut w = welcome(false);
        let mut cries = Vec::new();
        for _ in 0..64 {
            if w.asking().is_some() || w.entry.is_some() || w.done() {
                break;
            }
            w.tick(EXIT_FRAMES).unwrap();
            if w.take_cry() {
                cries.push(w.said);
            }
            w.press(Key::A).unwrap();
        }
        assert_eq!(cries, ["gOakSpeech_Text_IsInhabitedFarAndWide"]);
        assert!(!w.take_cry(), "taken once");
    }

    /// The whole welcome as FireRed runs it, one model (no BOY or GIRL): the controls page, three adventure pages
    /// (B back a page), Oak's lines, the player's name typed and confirmed, a rival preset confirmed, the closing.
    #[test]
    fn the_welcome_runs_as_firered_s() {
        let mut w = welcome(false);
        assert!(w.on_controls());
        // The controls guide's five pages (A next, B back), then the adventure pages with PIKACHU.
        assert_eq!(w.theme(), "new_game_instruct");
        w.press(Key::A).unwrap();
        w.press(Key::B).unwrap();
        assert_eq!(w.guide_page(), Some(0), "B goes back a page of the guide");
        while w.on_controls() {
            w.press(Key::A).unwrap();
        }
        assert!(w.line.starts_with("In the world which you are about to"), "{}", w.line);
        assert!(w.pikachu_shown() && w.figure().is_none() && w.theme() == "new_game_intro");
        // The adventure pages scroll two lines at a time (Y-16): on to the second page, B back to the first.
        while !w.line.starts_with("New paths") {
            w.press(Key::A).unwrap();
        }
        w.press(Key::B).unwrap();
        assert!(w.line.starts_with("In the world"), "B goes back a page");
        // The third page's A: the exit jingle plays for its length, then OAK's song and OAK.
        while w.pikachu_shown() {
            w.press(Key::A).unwrap();
        }
        assert_eq!((w.theme(), w.figure()), ("new_game_exit", None));
        w.press(Key::A).unwrap();
        assert_eq!(w.theme(), "new_game_exit", "A does not hurry the jingle");
        w.tick(EXIT_FRAMES - 1).unwrap();
        assert_eq!(w.theme(), "new_game_exit");
        w.tick(1).unwrap();
        assert_eq!((w.theme(), w.figure()), ("song-292", Some(Figure::Oak)));
        let mut seen = Vec::new();
        while w.entry.is_none() {
            seen.push((w.figure() == Some(Figure::Oak), w.nidoran_shown()));
            w.press(Key::A).unwrap();
        }
        assert!(seen.contains(&(true, true)) && seen.contains(&(true, false)), "Oak, then NIDORAN F out and back");
        assert!(!seen.iter().any(|&(oak, nido)| nido && !oak));
        assert_eq!(w.gender, Who::Boy);
        type_name(&mut w, "FIRE");
        assert_eq!((w.player.as_str(), w.asking()), ("FIRE", Some(Ask::YesNo)), "a one-page line: YES / NO with it");
        assert_eq!(w.figure(), Some(Figure::Player));
        assert!(w.line.contains("So your name is FIRE."), "{}", w.line);
        read_on(&mut w);
        assert_eq!(w.asking(), Some(Ask::YesNo));
        w.press(Key::A).unwrap();
        read_on(&mut w);
        assert_eq!(w.asking(), Some(Ask::RivalMenu(vec!["NEW NAME".into(), "GREEN".into(), "GARY".into(), "KAZ".into(), "TORU".into()])));
        w.press(Key::B).unwrap();
        assert!(w.asking().is_some(), "B does nothing on the rival's menu");
        assert_eq!(w.figure(), Some(Figure::Rival));
        w.press(Key::Down).unwrap();
        w.press(Key::Down).unwrap();
        w.press(Key::A).unwrap();
        assert_eq!(w.rival, "GARY");
        assert!(w.line.contains("was it GARY?"), "{}", w.line);
        read_on(&mut w);
        w.press(Key::A).unwrap();
        assert!(w.line.contains("His name is GARY!"), "{}", w.line);
        assert_eq!(w.figure(), Some(Figure::Rival), "RememberRivalsName with the rival");
        while !w.done() && !w.line.starts_with("FIRE!") {
            w.press(Key::A).unwrap();
        }
        assert_eq!(w.figure(), Some(Figure::Player), "LetsGo with the player");
        read_on(&mut w);
        assert!(w.done());
        assert!(w.take_warp() && !w.take_warp(), "SE_WARP_IN once, as the player's picture shrinks");
    }

    /// oak_speech.c Task_OakSpeech_ShrinkPlayerPic: after the 30 frames' wait the picture shrinks a step every 20 frames (five steps, the scale delta 256 down to 96),
    /// SE_WARP_IN plays on the 40th frame of the shrink, and the fade to black (36 frames) ends it.
    #[test]
    fn the_players_picture_shrinks_with_the_warp_sound_at_its_frame() {
        let mut w = welcome(false);
        w.go(Stage::Closing).unwrap();
        while w.stage == Stage::Closing {
            w.press(Key::A).unwrap();
        }
        assert_eq!(w.stage, Stage::Shrink);
        assert_eq!(w.figure(), Some(Figure::Player));
        let (mut sounds, mut scales) = (Vec::new(), Vec::new());
        for frame in 1..=SHRINK_WAIT + SHRINK_STEP * SHRINK_STEPS + SHRINK_FADE {
            w.tick(1).unwrap();
            if w.take_warp() {
                sounds.push(frame);
            }
            if let Some(s) = w.shrink_scale() {
                if scales.last() != Some(&s) {
                    scales.push(s);
                }
            }
        }
        assert_eq!(sounds, [SHRINK_WAIT + SHRINK_WARP_AT], "once, on the 40th frame of the shrink");
        assert_eq!(scales.len(), 5, "five steps");
        assert!((scales[0].0 - 248. / 256.).abs() < 1e-6 && (scales[0].1 - 208. / 256.).abs() < 1e-6);
        assert!((scales[4].0 - 120. / 256.).abs() < 1e-6 && (scales[4].1 - 80. / 256.).abs() < 1e-6, "{:?}", scales[4]);
        assert!(w.done());
    }

    /// The guide read again from OPTION: its five pages, A on the last or B on the first closes it, and it names nobody.
    #[test]
    fn the_guide_alone_closes_on_its_last_page_or_b_on_its_first() {
        let intro = Intro::load(&firered_native_prototype::game_data("intro.json")).unwrap();
        let mut w = Welcome::guide(intro.clone());
        for page in 0..controls_guide::PAGES.len() {
            assert_eq!(w.guide_page(), Some(page));
            w.press(Key::A).unwrap();
        }
        assert!(w.done() && w.player.is_empty());
        let mut w = Welcome::guide(intro);
        w.press(Key::B).unwrap();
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

//! The Easy Chat screen (0.17.x, closed-for-now-gone): `special ShowEasyChatScreen`, as FireRed's easy_chat_2.c has it, for the two phrases the
//! story asks of the player: the PROFILE the Mystery Event Club's woman in the Pewter Center wants (four words, kept in the save), and the
//! QUESTIONNAIRE of the Viridian Mart (four words, kept nowhere). The player fills the four places (2 columns by 2 rows) with a word each:
//! A on a place opens the groups, A on a group its words, A on a word puts it in the place; the footer is DELETE ALL, CANCEL and OK. OK
//! asks "(the phrase) is as shown. Okay?", CANCEL "Quit editing?", DELETE ALL its own question. FireRed draws a keyboard of word boxes; here
//! each step is one of the field's own lists (choice_list.rs, as the PC's item storage uses them, item_pc.rs) with FireRed's words, so the
//! screen is read and driven like every other list of the game.
//!
//! What it leaves for the script (easy_chat_2.c 683-710, 187-197): VAR_RESULT is 0 after CANCEL and, after OK, whether the phrase changed;
//! VAR_0x8004 is 0 when the four words are the story's passphrase ("MYSTERY EVENT IS EXCITING" for the profile, "LINK TOGETHER WITH ALL"
//! for the questionnaire, whichever way the screen was left) and 1 when they are not; the profile's flag is set.
//!
//! The groups offered are FireRed's (easy_chat.c PopulateECGroups): POKéMON once any is seen, the sixteen word groups from TRAINER to
//! ADJECTIVES, EVENTS and both MOVE groups once the game is cleared, POKéMON2 with the National POKeDEX. A POKéMON word is listed only if
//! its Pokemon has been seen. Where it differs from FireRed, said plainly: the screen has no ALPHABETICAL mode (the groups only), and the
//! "enter a phrase" line for an empty phrase is the game's own English (FireRed's is a Japanese leftover).
use crate::choice_list::Row;
use crate::core::{Data, State};
use crate::easy_chat::{EasyChat, EMPTY};
use crate::item_pc::Listing;

/// include/constants/easy_chat.h EASY_CHAT_TYPE_*.
pub const TYPE_PROFILE: u16 = 0;
pub const TYPE_QUESTIONNAIRE: u16 = 14;

/// Rows of a word list shown at once.
pub const SHOWN: usize = 7;

/// include/constants/flags.h FLAG_SYS_SET_TRAINER_CARD_PROFILE (SYS_FLAGS + 0x2D), FLAG_SYS_GAME_CLEAR (+ 0x2C), FLAG_SYS_NATIONAL_DEX (+ 0x40).
pub const FLAG_PROFILE_SET: u16 = 0x82d;
const FLAG_GAME_CLEAR: u16 = 0x82c;
const FLAG_NATIONAL_DEX: u16 = 0x840;

const EMPTY_PLACE: &str = "----------";
/// easy_chat.c sEasyChatGroups numbers.
const GROUP_POKEMON_2: u16 = 0;
const GROUP_POKEMON: u16 = 0x15;
const FIRST_PLAIN: u16 = 1;
const LAST_ALWAYS: u16 = 0x10;
const GROUP_EVENTS: u16 = 0x11;
const GROUP_MOVE_1: u16 = 0x12;
const GROUP_MOVE_2: u16 = 0x13;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The four places and the footer: the cursor's row (the places, then DELETE ALL, CANCEL, OK).
    Fields(usize),
    /// The groups, the cursor's row, for the place `slot`.
    Groups { slot: usize, cursor: usize },
    /// The words of one group, the cursor's row, for the place `slot`.
    Words { slot: usize, group: u16, cursor: usize },
    /// OK: "(the phrase) is as shown. Okay?"
    Confirm,
    /// CANCEL or B: "Quit editing?"
    Quit,
    /// DELETE ALL.
    DeleteAll,
    /// A line to read, then the places again.
    Message(String),
    /// The screen is left.
    Done,
}

#[derive(Clone, Debug)]
pub struct Flow {
    pub kind: u16,
    pub table: EasyChat,
    /// The words in the places (EMPTY for none) and the words the screen opened with.
    pub words: Vec<u16>,
    pub opened_with: Vec<u16>,
    pub phase: Phase,
    /// The numbers of the groups offered, in the order the screen lists them.
    pub groups: Vec<u16>,
    /// The words that make the story's passphrase for this screen.
    passphrase: Vec<u16>,
    /// What the screen leaves in VAR_RESULT, and whether the words were committed (OK answered YES).
    pub result: u16,
    pub committed: bool,
}

/// The default profile words (easy_chat.c sDefaultProfileWords): I AM A POKéMON FRIEND.
pub fn default_profile(table: &EasyChat) -> Vec<u16> {
    ["EC_WORD_I_AM", "EC_WORD_A", "EC_WORD_POKEMON", "EC_WORD_FRIEND"].iter().map(|n| table.value(n)).collect()
}

impl Flow {
    /// The screen for `kind` (the script's VAR_0x8004): the profile starts with the words the save holds, the questionnaire empty.
    pub fn new(kind: u16, data: &Data, state: &State) -> Option<Self> {
        let table = EasyChat::source();
        let (words, passphrase) = match kind {
            TYPE_PROFILE => {
                let saved = if state.easy_chat_profile.len() == 4 { state.easy_chat_profile.clone() } else { default_profile(&table) };
                (saved, ["EC_WORD_MYSTERY", "EC_WORD_EVENT", "EC_WORD_IS", "EC_WORD_EXCITING"].iter().map(|n| table.value(n)).collect())
            }
            TYPE_QUESTIONNAIRE => (vec![EMPTY; 4], ["EC_WORD_LINK", "EC_WORD_TOGETHER", "EC_WORD_WITH", "EC_WORD_ALL"].iter().map(|n| table.value(n)).collect()),
            _ => return None,
        };
        let mut flow = Self { kind, table, opened_with: words.clone(), words, phase: Phase::Fields(0), groups: Vec::new(), passphrase, result: 0, committed: false };
        flow.groups = flow.offered(data, state);
        // A questionnaire with nothing in it goes straight to the first place's groups (easy_chat_2.c 749: IsEcWordBufferUninitialized).
        if flow.words.iter().all(|w| *w == EMPTY) {
            flow.phase = Phase::Groups { slot: 0, cursor: 0 };
        }
        Some(flow)
    }

    pub fn done(&self) -> bool {
        self.phase == Phase::Done
    }

    fn seen(&self, data: &Data, state: &State, mon: &Option<String>) -> bool {
        mon.as_ref().and_then(|m| data.ids.get(m)).is_some_and(|id| state.pokedex.seen(*id))
    }

    /// The groups the screen offers (easy_chat.c PopulateECGroups).
    fn offered(&self, data: &Data, state: &State) -> Vec<u16> {
        let mut groups = Vec::new();
        let any_seen = self.table.groups.get(&GROUP_POKEMON.to_string()).is_some_and(|g| g.words.iter().any(|w| self.seen(data, state, &w.mon)));
        if any_seen {
            groups.push(GROUP_POKEMON);
        }
        groups.extend(FIRST_PLAIN..=LAST_ALWAYS);
        if state.events.flag_get(FLAG_GAME_CLEAR) {
            groups.extend([GROUP_EVENTS, GROUP_MOVE_1, GROUP_MOVE_2]);
        }
        if state.events.flag_get(FLAG_NATIONAL_DEX) {
            groups.push(GROUP_POKEMON_2);
        }
        groups
    }

    /// The words of a group as the screen lists them (easy_chat.c UnlockedECMonOrMove): a POKéMON must have been seen (POKéMON2 only for
    /// DEOXYS), a word of any other group is listed.
    pub fn listed(&self, group: u16, data: &Data, state: &State) -> Vec<(u16, String)> {
        let Some(g) = self.table.groups.get(&group.to_string()) else { return Vec::new() };
        g.words
            .iter()
            .filter(|w| match group {
                GROUP_POKEMON => self.seen(data, state, &w.mon),
                GROUP_POKEMON_2 => w.mon.as_deref() != Some("SPECIES_DEOXYS") || self.seen(data, state, &w.mon),
                _ => true,
            })
            .map(|w| (w.value, w.text.clone()))
            .collect()
    }

    fn instructions(&self) -> String {
        match self.kind {
            TYPE_PROFILE => "Combine four words or phrases\nand make your profile.".into(),
            _ => "Combine four words or phrases\nand fill out the questionnaire.".into(),
        }
    }

    fn phrase(&self) -> String {
        self.table.phrase(&self.words, 2, 2)
    }

    /// What the player is shown now.
    pub fn out(&self, data: &Data, state: &State) -> Out {
        let row = |s: &str| Row { left: s.to_string(), right: String::new() };
        let yes_no = |line: String| Out::List(Listing { rows: vec![row("YES"), row("NO")], start: 0, scrolls: false, back: Some(1), lines: vec![line] });
        match &self.phase {
            Phase::Fields(cursor) => {
                let mut rows: Vec<Row> = self.words.iter().map(|w| row(&if *w == EMPTY { EMPTY_PLACE.to_string() } else { self.table.text_of(*w) })).collect();
                rows.extend([row("DELETE ALL"), row("CANCEL"), row("OK")]);
                let cancel = self.words.len() as u16 + 1;
                Out::List(Listing { rows, start: *cursor, scrolls: false, back: Some(cancel), lines: vec![self.instructions()] })
            }
            Phase::Groups { cursor, .. } => {
                let mut rows: Vec<Row> = self.groups.iter().map(|g| row(self.table.groups.get(&g.to_string()).map_or("", |g| g.name.as_str()))).collect();
                rows.push(row("CANCEL"));
                let back = rows.len() as u16 - 1;
                Out::List(Listing { rows, start: *cursor, scrolls: true, back: Some(back), lines: vec![self.instructions()] })
            }
            Phase::Words { group, cursor, .. } => {
                let mut rows: Vec<Row> = self.listed(*group, data, state).into_iter().map(|(_, text)| row(&text)).collect();
                rows.push(row("CANCEL"));
                let back = rows.len() as u16 - 1;
                let name = self.table.groups.get(&group.to_string()).map_or("", |g| g.name.as_str());
                Out::List(Listing { rows, start: *cursor, scrolls: true, back: Some(back), lines: vec![name.to_string()] })
            }
            Phase::Confirm => {
                let (first, second) = match self.kind {
                    TYPE_PROFILE => ("Your profile", "is as shown. Okay?"),
                    _ => ("The answer", "is as shown. Okay?"),
                };
                yes_no(format!("{first}\n{}\n{second}", self.phrase()))
            }
            Phase::Quit => yes_no("Quit editing?".into()),
            Phase::DeleteAll => yes_no("Delete all the words?".into()),
            Phase::Message(line) => Out::Message(line.clone()),
            Phase::Done => Out::Done,
        }
    }

    /// A list was answered with its row (or what B answers).
    pub fn answer(&mut self, value: u16, data: &Data, state: &mut State) {
        let row = usize::from(value);
        let places = self.words.len();
        match self.phase.clone() {
            Phase::Fields(_) => {
                self.phase = if row < places {
                    Phase::Groups { slot: row, cursor: 0 }
                } else if row == places {
                    Phase::DeleteAll
                } else if row == places + 1 {
                    Phase::Quit
                } else if self.words.iter().all(|w| *w == EMPTY) {
                    Phase::Message("Please enter a word or phrase.".into())
                } else {
                    Phase::Confirm
                };
            }
            Phase::Groups { slot, .. } => {
                self.phase = match self.groups.get(row) {
                    Some(group) => Phase::Words { slot, group: *group, cursor: 0 },
                    None => Phase::Fields(slot),
                };
            }
            Phase::Words { slot, group, .. } => {
                let words = self.listed(group, data, state);
                match words.get(row) {
                    Some((value, _)) => {
                        self.words[slot] = *value;
                        self.phase = Phase::Fields(slot);
                    }
                    None => {
                        let at = self.groups.iter().position(|g| *g == group).unwrap_or(0);
                        self.phase = Phase::Groups { slot, cursor: at };
                    }
                }
            }
            Phase::Confirm => {
                if row == 0 {
                    // OK: the phrase is kept (the profile in the save); the answer is whether it changed.
                    self.result = u16::from(self.words != self.opened_with);
                    self.committed = true;
                    if self.kind == TYPE_PROFILE {
                        state.easy_chat_profile = self.words.clone();
                    }
                    self.phase = Phase::Done;
                } else {
                    self.phase = Phase::Fields(places + 2);
                }
            }
            Phase::Quit => {
                if row == 0 {
                    self.result = 0;
                    self.phase = Phase::Done;
                } else {
                    self.phase = Phase::Fields(places + 1);
                }
            }
            Phase::DeleteAll => {
                if row == 0 {
                    self.words = vec![EMPTY; places];
                }
                self.phase = Phase::Fields(0);
            }
            _ => {}
        }
    }

    /// A read line is done with.
    pub fn ack(&mut self) {
        if let Phase::Message(_) = self.phase {
            self.phase = Phase::Fields(self.words.len() + 2);
        }
    }

    /// CompareProfileResponseWithPassphrase, CompareQuestionnaireResponseWithPassphrase: 0 when the places hold the story's words, else 1.
    pub fn passphrase_answer(&self) -> u16 {
        u16::from(self.words != self.passphrase)
    }
}

/// What the player is shown now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    List(Listing),
    Message(String),
    Done,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(kind: u16) -> (Flow, Data, State) {
        let data = Data::source();
        let state = State::new(&data, 1, 1);
        (Flow::new(kind, &data, &state).unwrap(), data, state)
    }

    /// The groups offered follow FireRed's rules: with nothing seen and the game not cleared, the sixteen word groups TRAINER to ADJECTIVES
    /// (no POKéMON); a seen Pokemon adds POKéMON and lists only it; clearing the game adds EVENTS and the two MOVE groups; the National
    /// POKeDEX adds POKéMON2.
    #[test]
    fn the_groups_offered_follow_what_the_player_has_done() {
        let (mut f, data, mut state) = flow(TYPE_PROFILE);
        assert_eq!(f.groups, (1..=0x10).collect::<Vec<u16>>());
        let abra = data.ids["SPECIES_ABRA"];
        state.pokedex.set_seen(abra, 0).unwrap();
        state.events.flag_set(FLAG_GAME_CLEAR);
        state.events.flag_set(FLAG_NATIONAL_DEX);
        f.groups = f.offered(&data, &state);
        assert_eq!(f.groups.first(), Some(&GROUP_POKEMON));
        assert_eq!(&f.groups[f.groups.len() - 4..], [GROUP_EVENTS, GROUP_MOVE_1, GROUP_MOVE_2, GROUP_POKEMON_2]);
        assert_eq!(f.listed(GROUP_POKEMON, &data, &state), vec![(f.table.groups["21"].words[0].value, "ABRA".to_string())]);
    }

    /// The profile starts as FireRed's default words, a place is filled through its group and its word, OK and YES keep it in the save
    /// (and answer that it changed), the passphrase is told from any other phrase, and CANCEL with YES keeps nothing.
    #[test]
    fn a_profile_is_made_through_the_groups_and_kept_on_ok() {
        let (mut f, data, mut state) = flow(TYPE_PROFILE);
        assert_eq!(f.phrase(), "I AM A\nPOKéMON FRIEND");
        // The first place, the group MISC. is row 14 (TRAINER is 0), its first word.
        f.answer(0, &data, &mut state);
        let at = f.groups.iter().position(|g| *g == 0xf).unwrap() as u16;
        f.answer(at, &data, &mut state);
        assert!(matches!(f.phase, Phase::Words { slot: 0, group: 0xf, .. }));
        f.answer(0, &data, &mut state);
        assert_eq!(f.phase, Phase::Fields(0));
        assert_eq!(f.words[0], f.table.groups["15"].words[0].value);
        // OK, YES.
        f.answer(6, &data, &mut state);
        assert_eq!(f.phase, Phase::Confirm);
        f.answer(0, &data, &mut state);
        assert!(f.done() && f.committed && f.result == 1 && f.passphrase_answer() == 1);
        assert_eq!(state.easy_chat_profile, f.words);
        // CANCEL, YES on a fresh screen: nothing changes and the answer is 0.
        let (mut g, data, mut state) = flow(TYPE_PROFILE);
        g.answer(5, &data, &mut state);
        assert_eq!(g.phase, Phase::Quit);
        g.answer(0, &data, &mut state);
        assert!(g.done() && !g.committed && g.result == 0 && state.easy_chat_profile.is_empty());
    }

    /// The passphrase is the story's four words, however the screen was left.
    #[test]
    fn the_passphrase_is_told_from_other_phrases() {
        let (mut f, _, _) = flow(TYPE_PROFILE);
        assert_eq!(f.passphrase_answer(), 1);
        f.words = ["EC_WORD_MYSTERY", "EC_WORD_EVENT", "EC_WORD_IS", "EC_WORD_EXCITING"].iter().map(|n| f.table.value(n)).collect();
        assert_eq!(f.passphrase_answer(), 0);
        assert_eq!(f.phrase(), "MYSTERY EVENT\nIS EXCITING");
    }
}

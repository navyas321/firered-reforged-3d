//! The FAME CHECKER (0.17.0): the key item that remembers what the player has heard and seen about sixteen famous people, from
//! FireRed's own code (src/fame_checker.c) and scripts. Rules only; the screens are fame_screen.rs.
//!
//! - What FireRed keeps per person (`struct FameCheckerSaveData`): a pick state (not drawn, a silhouette, coloured) and six flags,
//!   one per fact (`Entry`). The save holds sixteen of them (`FameChecker`).
//! - The two specials every unlocking script calls through the `famechecker` macro (asm/macros/event.inc): VAR_0x8004 the person,
//!   VAR_0x8005 the fact or the pick state. `set_flavor` is SetFlavorTextFlagFromSpecialVars, `update_pick` UpdatePickStateFromSpecialVar8005.
//! - The list (FC_PopulateListMenu) holds every person whose pick state is not "not drawn", in FireRed's order, with GIOVANNI at the
//!   place of LORELEI once the gym leader has been fought (AdjustGiovanniIndexIfBeatenInGym).
//! - A save from before this version has none (`State::fame_checker` is None). `catch_up` gives it what the story flags it holds say
//!   it should have: each script that unlocks an entry is a `Site` with its witnesses (the flags that are set once the script has run,
//!   tools/import_fame.py); a witnessed site is run through the same two functions the script's specials use. A script that sets
//!   nothing (a sign, a person's talk) has no witness: nothing says it was read, so it is not guessed.
//! The data (people, texts, sites) is imported (core.json "fame"), never typed here.
use crate::core::{Data, Events, State};
use serde::{Deserialize, Serialize};

pub const PERSONS: usize = 16;
pub const FACTS: usize = 6;
/// FCPICKSTATE_NO_DRAW, _SILHOUETTE and _COLORED (include/constants/fame_checker.h).
pub const NO_DRAW: u8 = 0;
pub const SILHOUETTE: u8 = 1;
pub const COLORED: u8 = 2;
/// FAMECHECKER_OAK, whom ResetFameChecker colours at the start of a game.
pub const OAK: usize = 0;

/// One fact of a person: the words (what FireRed's panel says), where it was found and who said it.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Fact {
    pub text: String,
    pub place: String,
    pub who: String,
    pub graphic: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Person {
    pub key: String,
    /// The list's name (the trainer's name, or OAK, DAISY, BILL, FUJI).
    pub name: String,
    /// The trainer number when the person is a trainer (sTrainerIdxs).
    pub trainer: Option<u16>,
    /// The trainer picture FireRed has for the person (sFameCheckerTrainerPicIdxs), and, for the four people drawn from a sprite
    /// of their own, the object picture of the same person.
    pub pic: String,
    pub graphic: Option<String>,
    /// gFameCheckerPersonName_x and gFameCheckerPersonQuote_x: what the box says of a person who has been met, and (every fact
    /// found) the letter.
    pub heading: String,
    pub quote: String,
    pub facts: Vec<Fact>,
}

/// A script that unlocks an entry: a fact (`index`), or the person's being met (`index` None); the flags that are set once it has run.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Site {
    pub label: String,
    pub person: usize,
    pub index: Option<usize>,
    pub witness: Vec<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct FameData {
    pub persons: Vec<Person>,
    pub sites: Vec<Site>,
    /// The list place GIOVANNI takes when his gym has been fought, and the flag that says it (the trainer's flag).
    pub giovanni_slot: usize,
    pub giovanni_fought: u16,
    /// gFameCheckerText_Cancel and gFameCheckerText_FameCheckerWillBeClosed.
    pub cancel: String,
    pub closed: String,
}

/// FireRed's `struct FameCheckerSaveData`: the pick state and the six fact flags of a person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub pick: u8,
    /// Bit `i`: fact `i` is unlocked.
    pub flavor: u8,
}

impl Entry {
    pub fn unlocked(&self, fact: usize) -> bool {
        fact < FACTS && self.flavor & (1 << fact) != 0
    }
    pub fn count(&self) -> usize {
        (0..FACTS).filter(|i| self.unlocked(*i)).count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FameChecker {
    pub persons: [Entry; PERSONS],
}

impl Default for FameChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl FameChecker {
    /// ResetFameChecker (fame_checker.c 1140): every person not drawn, no fact; OAK coloured.
    pub fn new() -> Self {
        let mut persons = [Entry::default(); PERSONS];
        persons[OAK].pick = COLORED;
        Self { persons }
    }

    /// SetFlavorTextFlagFromSpecialVars (fame_checker.c 1222): fact `fact` of person `who` is unlocked (a number out of range does
    /// nothing), and the person is at least a silhouette. Returns whether anything was unlocked; the script's VAR_0x8005 is left
    /// as FireRed leaves it, FCPICKSTATE_SILHOUETTE (the caller sets it).
    pub fn set_flavor(&mut self, who: u16, fact: u16) -> bool {
        if usize::from(who) >= PERSONS || usize::from(fact) >= FACTS {
            return false;
        }
        self.persons[usize::from(who)].flavor |= 1 << fact;
        self.update_pick(who, u16::from(SILHOUETTE));
        true
    }

    /// UpdatePickStateFromSpecialVar8005 (fame_checker.c 1232): a state of 0 to 2 for a person; NO_DRAW changes nothing, and a
    /// silhouette never takes the place of colour.
    pub fn update_pick(&mut self, who: u16, state: u16) {
        if usize::from(who) >= PERSONS || state >= 3 || state == u16::from(NO_DRAW) {
            return;
        }
        let entry = &mut self.persons[usize::from(who)];
        if state == u16::from(SILHOUETTE) && entry.pick == COLORED {
            return;
        }
        entry.pick = state as u8;
    }

    /// The people the list shows, in its order (FC_PopulateListMenu): each person who is not "not drawn", by FireRed's index, with
    /// GIOVANNI at LORELEI's place once the gym leader has been fought and those after him one place up.
    pub fn list(&self, data: &FameData, giovanni_fought: bool) -> Vec<usize> {
        (0..PERSONS)
            .map(|i| match (giovanni_fought, i) {
                (true, i) if i == data.giovanni_slot => PERSONS - 1,
                (true, i) if i > data.giovanni_slot => i - 1,
                (_, i) => i,
            })
            .filter(|p| self.persons[*p].pick != NO_DRAW)
            .collect()
    }

    /// Every fact of the person has been found (HasUnlockedAllFlavorTextsForCurrentPerson).
    pub fn complete(&self, who: usize) -> bool {
        self.persons.get(who).is_some_and(|e| e.count() == FACTS)
    }

    /// What an old save should hold, from the flags it has (see the module's words): every site whose witness flag is set is run
    /// through the same rule the script's own special runs.
    pub fn catch_up(&mut self, data: &FameData, events: &Events) {
        for site in &data.sites {
            if !site.witness.iter().any(|f| events.flag_get(*f)) {
                continue;
            }
            match site.index {
                None => self.update_pick(site.person as u16, u16::from(COLORED)),
                Some(i) => {
                    self.set_flavor(site.person as u16, i as u16);
                }
            }
        }
    }
}

/// A save with no FAME CHECKER (made before it was built): it gets the new game's, then what its flags say (`catch_up`). A save that
/// has one is left alone. Run once as a save is read.
pub fn catch_up_save(data: &Data, state: &mut State) {
    if state.fame_checker.is_some() {
        return;
    }
    let mut fame = FameChecker::new();
    fame.catch_up(&data.fame, &state.events);
    state.fame_checker = Some(fame);
}

/// What a text of the FAME CHECKER says, ready to draw: its heading (the blue line: the question, or From / To) and the pages that
/// follow it (a `\p` ends a page).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub heading: String,
    pub pages: Vec<String>,
}

/// A text as the source writes it, made ready: {PLAYER} and {RIVAL} filled in, the colour, shadow and font codes dropped (the
/// screen has its own colours), `\n` and `\l` line breaks (a break in the heading stays a line; in a page it is a space, the box is
/// wider than FireRed's), the first `\p` page the heading.
pub fn words(raw: &str, player: &str, rival: &str) -> Words {
    let mut text = raw.replace("{PLAYER}", player).replace("{RIVAL}", rival);
    while let Some(start) = text.find('{') {
        let Some(end) = text[start..].find('}') else { break };
        text.replace_range(start..start + end + 1, "");
    }
    let mut parts = text.split("\\p");
    let heading = parts.next().unwrap_or_default().replace("\\n", "\n").replace("\\l", "\n");
    let pages = parts.map(|p| p.replace("\\n", " ").replace("\\l", " ")).collect();
    Words { heading, pages }
}

/// One row of the list of people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// FireRed's person number (FAMECHECKER_x).
    pub person: usize,
    pub name: String,
    /// Met in person (coloured): the picture is the person's own, not a silhouette.
    pub met: bool,
    /// Facts found of the six.
    pub found: usize,
}

/// The list of people as the screen shows it (CANCEL, the last row of FireRed's list, is the screen's own).
pub fn rows(data: &FameData, fame: &FameChecker, giovanni_fought: bool) -> Vec<Row> {
    fame.list(data, giovanni_fought)
        .into_iter()
        .filter_map(|p| {
            let person = data.persons.get(p)?;
            let e = fame.persons[p];
            Some(Row { person: p, name: person.name.clone(), met: e.pick == COLORED, found: e.count() })
        })
        .collect()
}

/// One of the six places of a person's page: a fact found, or a question mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub found: bool,
    /// The place and the person who said it (UpdateIconDescriptionBox) and the words; empty for a question mark.
    pub place: String,
    pub who: String,
    pub words: Words,
}

/// A person's six places, in FireRed's order.
pub fn slots(data: &FameData, fame: &FameChecker, person: usize, player: &str, rival: &str) -> Vec<Slot> {
    let (Some(p), Some(e)) = (data.persons.get(person), fame.persons.get(person)) else { return Vec::new() };
    (0..FACTS)
        .map(|i| match p.facts.get(i).filter(|_| e.unlocked(i)) {
            Some(f) => Slot { found: true, place: f.place.clone(), who: f.who.clone(), words: words(&f.text, player, rival) },
            None => Slot { found: false, place: String::new(), who: String::new(), words: Words::default() },
        })
        .collect()
}

/// What the box says of a person who has been met (GetPickModeText): nothing for one only seen; the letter (the quote) once all six
/// facts are found, else the name's line.
pub fn pick_words(data: &FameData, fame: &FameChecker, person: usize, player: &str, rival: &str) -> Option<Words> {
    let p = data.persons.get(person)?;
    if fame.persons.get(person)?.pick != COLORED {
        return None;
    }
    Some(words(if fame.complete(person) { &p.quote } else { &p.heading }, player, rival))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Data {
        Data::source()
    }

    /// fame_checker.c 1140-1150 and the list rule, from FireRed's own: a new game lists OAK only.
    #[test]
    fn a_new_game_lists_oak_alone_and_a_silhouette_never_takes_colour() {
        let d = data();
        let mut f = FameChecker::new();
        assert_eq!(rows(&d.fame, &f, false).iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["OAK"]);
        // SetFlavorTextFlagFromSpecialVars: a fact of BROCK makes him a silhouette; OAK stays coloured.
        assert!(f.set_flavor(2, 0) && f.set_flavor(0, 1));
        assert_eq!((f.persons[2].pick, f.persons[0].pick), (SILHOUETTE, COLORED));
        // Out of range does nothing (the C's `< NUM_FAMECHECKER_PERSONS && < 6`).
        assert!(!f.set_flavor(16, 0) && !f.set_flavor(1, 6));
        f.update_pick(2, 0);
        assert_eq!(f.persons[2].pick, SILHOUETTE, "NO_DRAW changes nothing");
        f.update_pick(2, 2);
        assert_eq!(f.persons[2].pick, COLORED);
    }

    /// AdjustGiovanniIndexIfBeatenInGym: GIOVANNI takes the 10th place once fought; the 16 people are 16 places either way.
    #[test]
    fn giovanni_takes_loreleis_place_once_his_gym_is_fought() {
        let d = data();
        let mut f = FameChecker::new();
        f.persons = [Entry { pick: COLORED, flavor: 0 }; PERSONS];
        let before = f.list(&d.fame, false);
        let after = f.list(&d.fame, true);
        assert_eq!(before, (0..16).collect::<Vec<_>>());
        assert_eq!(after[9], 15, "GIOVANNI at LORELEI's place");
        assert_eq!(after[10], 9, "LORELEI one place down");
        let mut sorted = after.clone();
        sorted.sort();
        assert_eq!(sorted, before, "nobody is lost or doubled");
    }

    /// The words: FireRed's codes made ready ({RIVAL} filled in, colours dropped, the first page the heading).
    #[test]
    fn words_are_made_ready() {
        let w = words("{COLOR BLUE}{SHADOW LIGHT_BLUE}Family and friends?\\p{COLOR DARK_GRAY}{SHADOW LIGHT_GRAY}PROF. OAK reportedly lives with his\\ngrandchildren, DAISY and {RIVAL}.", "RED", "BLUE");
        assert_eq!(w.heading, "Family and friends?");
        assert_eq!(w.pages, ["PROF. OAK reportedly lives with his grandchildren, DAISY and BLUE."]);
        assert_eq!(words("{COLOR BLUE}From: PROF. OAK\\nTo: {PLAYER}\\pHello", "RED", "BLUE").heading, "From: PROF. OAK\nTo: RED");
    }

    /// An old save: the flags it holds give back what the scripts it has passed would have unlocked, and nothing a flag does not say.
    /// FireRed's own lines: the dex scene (PalletTown_ProfessorOaksLab_EventScript_ReceiveDexScene) unlocks OAK 1 and sets
    /// FLAG_SYS_POKEDEX_GET; BROCK's gym: DefeatedBrock unlocks BROCK 1 and sets FLAG_DEFEATED_BROCK; the sign of the gym (BROCK 0) sets nothing.
    #[test]
    fn an_old_save_gets_what_its_flags_say() {
        let d = data();
        let mut state = State::new(&d, 1, 1);
        state.fame_checker = None;
        // FLAG_SYS_POKEDEX_GET, FLAG_DEFEATED_BROCK and BROCK's trainer flag (the gym script's own fight).
        for flag in [0x829, 0x4B0, 0x500 + 414] {
            state.events.flag_set(flag);
        }
        catch_up_save(&d, &mut state);
        let f = state.fame_checker.clone().unwrap();
        assert!(f.persons[OAK].unlocked(1) && f.persons[2].unlocked(1));
        assert_eq!(f.persons[2].pick, COLORED, "the gym script that unlocks the fact also ran the fight that met him");
        assert!(!f.persons[2].unlocked(0), "the sign is not guessed");
        assert_eq!(f.persons[3], Entry::default(), "MISTY is not met");
        // A save that has one is left alone.
        let mut kept = state.clone();
        kept.fame_checker.as_mut().unwrap().persons[5].flavor = 1;
        catch_up_save(&d, &mut kept);
        assert!(kept.fame_checker.unwrap().persons[5].unlocked(0));
    }

    /// The imported data holds all of FireRed's sixteen people with six facts each, and every site names a real person and fact.
    #[test]
    fn the_imported_people_are_whole() {
        let d = data();
        assert_eq!(d.fame.persons.len(), PERSONS);
        for p in &d.fame.persons {
            assert_eq!(p.facts.len(), FACTS, "{}", p.key);
            assert!(!p.name.is_empty() && !p.heading.is_empty() && !p.quote.is_empty(), "{}", p.key);
            assert!(p.facts.iter().all(|f| !f.text.is_empty() && !f.place.is_empty() && !f.who.is_empty()), "{}", p.key);
        }
        assert!(d.fame.sites.iter().all(|s| s.person < PERSONS && s.index.map_or(true, |i| i < FACTS)));
        // The list of the whole game is FireRed's: OAK, DAISY, the eight leaders, the four ... in FAMECHECKER order.
        assert_eq!(d.fame.persons.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["OAK", "DAISY", "BROCK", "MISTY", "LT. SURGE", "ERIKA", "KOGA", "SABRINA", "BLAINE", "LORELEI", "BRUNO", "AGATHA", "LANCE", "BILL", "FUJI", "GIOVANNI"]);
    }
}

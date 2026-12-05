//! The Master Trainers (0.25.0, design 0.25.0-master-trainers.md MT-1..MT-10): one trainer of each of the 145 battle kinds Let's Go has,
//! Modern only, after the Hall of Fame. Each is a one-on-one duel: the player brings a Pokemon of the trainer's kind, no bag, no held item
//! (a Mega Stone excepted, MT-4). A win gives the title "<KIND> MASTER"; all 153 won give GRAND MASTER (MT-7).
//!
//! The numbers (kind, level 65-80, moves, class, the cell each stands on) are `master-trainers.json`, read from the pinned Let's Go data by
//! tools/letsgo/import_letsgo_masters.py and placed by tools/place_masters.py: numbers only, no names and no text. A trainer's place on a map
//! stretch 8 has not brought (Route 23, Victory Road) is `pending`: its row stays here, with no cell, until that map lands.
//!
//! The battle trainer of a kind is number `TRAINER_BASE + kind` (1000 and up), past FireRed's 743, so no trainer flag is ever read or set
//! for it: a master is beaten by the `Book` below, once per day (MT-9), and a loss may be retried at once.
use crate::core::{Data, Pokemon, State, Trainer};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The trainer number of kind `n` (1000 + n): FireRed's own end at 743.
pub const TRAINER_BASE: u16 = 1000;
/// The battle mode of the duel (past FireRed's 0-6 and the 10-series the field uses).
pub const DUEL_MODE: u8 = 20;
/// The lowest level of the show-me Pokemon (MT-5).
pub const SHOW_ME_LEVEL: u8 = 70;
/// How many titles make the GRAND MASTER: the 145 battlers and the 8 show-me trainers.
pub const ALL: usize = 153;
/// `Book::shown` when the GRAND MASTER is the title on the card.
pub const GRAND: u16 = 0xFFFF;

#[derive(Clone, Debug, Deserialize)]
pub struct Battler {
    pub kind: u16,
    pub species: String,
    pub class: String,
    pub pic: String,
    pub level: u8,
    pub moves: Vec<String>,
    pub place: String,
    pub map: String,
    #[serde(default)]
    pub pending: bool,
    #[serde(default)]
    pub at: Option<[i32; 2]>,
    #[serde(default)]
    pub facing: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ShowMe {
    pub kind: u16,
    pub species: String,
    #[serde(default)]
    pub class: String,
    #[serde(default)]
    pub pic: String,
    pub place: String,
    pub map: String,
    #[serde(default)]
    pub pending: bool,
    #[serde(default)]
    pub at: Option<[i32; 2]>,
    #[serde(default)]
    pub facing: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Master {
    pub battlers: Vec<Battler>,
    pub show_me: Vec<ShowMe>,
}

/// The shipped numbers.
pub fn master() -> Master {
    serde_json::from_str(include_str!("../master-trainers.json")).expect("master-trainers.json")
}

/// "SPECIES_MR_MIME" -> "MR. MIME": the kind's name as the titles and lines say it.
pub fn kind_label(species: &str) -> String {
    let s = species.trim_start_matches("SPECIES_");
    match s {
        "NIDORAN_F" => "NIDORAN F".into(),
        "NIDORAN_M" => "NIDORAN M".into(),
        "MR_MIME" => "MR. MIME".into(),
        "FARFETCHD" => "FARFETCH'D".into(),
        _ => s.replace('_', " "),
    }
}

/// The trainer number of kind `kind`.
pub fn trainer_number(kind: u16) -> u16 {
    TRAINER_BASE + kind
}

/// The trainer key of kind `kind`, as `Data.trainers` holds it.
pub fn trainer_key(kind: u16) -> String {
    format!("TRAINER_MASTER_{kind:03}")
}

/// The kind of a trainer number made by `trainer_number`, if it is one.
pub fn kind_of_trainer(number: u16) -> Option<u16> {
    (number > TRAINER_BASE && number < TRAINER_BASE + 1000).then(|| number - TRAINER_BASE)
}

/// Puts the 145 battle trainers into the tables (called by `Data::source`, after the moves and kinds they name are in).
pub fn add_to(data: &mut Data) -> Result<(), String> {
    for b in master().battlers {
        let species = data.id(&b.species)?;
        let mut moves = Vec::new();
        for m in &b.moves {
            moves.push(data.id(m)?);
        }
        if moves.is_empty() || moves.len() > 4 {
            return Err(format!("{}: {} moves", b.species, moves.len()));
        }
        data.trainers.insert(
            trainer_key(b.kind),
            Trainer {
                key: trainer_key(b.kind),
                pic: b.pic.clone(),
                cls: format!("{} MASTER", kind_label(&b.species)),
                name: "MASTER".into(),
                double: false,
                female: false,
                money: 0,
                encounter: String::new(),
                party: vec![(species, b.level, 255, 0, moves)],
            },
        );
    }
    Ok(())
}

/// What the player has won: the day each kind was last beaten (MT-9), the title shown on the Trainer Card (MT-7) and the order they came.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Book {
    /// Kind (show-me kinds count as their own, the same number) to the day of the last win.
    #[serde(default)]
    pub won: BTreeMap<u16, u64>,
    /// The kind whose title the Trainer Card shows (0: none picked, the newest is shown), or `GRAND`.
    #[serde(default)]
    pub shown: u16,
    /// The kind won last.
    #[serde(default)]
    pub newest: u16,
}

impl Book {
    pub fn is_empty(&self) -> bool {
        self.won.is_empty() && self.shown == 0 && self.newest == 0
    }
    pub fn count(&self) -> usize {
        self.won.len()
    }
    pub fn grand(&self) -> bool {
        self.count() >= ALL
    }
    /// A win of `kind` on `day`.
    pub fn win(&mut self, kind: u16, day: u64) {
        self.won.insert(kind, day);
        self.newest = kind;
    }
    /// The titles the woman of the Celadon Condominiums can show, in kind order, the GRAND MASTER last.
    pub fn titles(&self) -> Vec<u16> {
        let mut v: Vec<u16> = self.won.keys().copied().collect();
        if self.grand() {
            v.push(GRAND);
        }
        v
    }
    /// The title on the card: the picked one, else the GRAND MASTER if all are won, else the newest, else none.
    pub fn shown_title(&self, labels: &dyn Fn(u16) -> Option<String>) -> Option<String> {
        let pick = if self.shown == GRAND && self.grand() {
            GRAND
        } else if self.shown != 0 && self.won.contains_key(&self.shown) {
            self.shown
        } else if self.grand() {
            GRAND
        } else {
            self.newest
        };
        if pick == GRAND {
            return Some("GRAND MASTER".into());
        }
        if pick == 0 {
            return None;
        }
        labels(pick).map(|k| format!("{k} MASTER"))
    }
    /// The next title after `from` in `titles()`, wrapping (the woman's "another?" loop). 0 starts the list.
    pub fn next_title(&self, from: u16) -> u16 {
        let t = self.titles();
        match t.iter().position(|k| *k == from) {
            Some(i) => t[(i + 1) % t.len()],
            None => t.first().copied().unwrap_or(0),
        }
    }
}

/// The kind of a species number: FireRed's 1-151 are the National numbers, so the kind is the species itself; MELTAN and MELMETAL keep
/// their own numbers (440, 441). Every other species has no master.
pub fn kind_of_species(species: u16) -> Option<u16> {
    match species {
        1..=151 | 440 | 441 => Some(species),
        _ => None,
    }
}

/// The day number: whole days of real time since the epoch. A test gives the day itself.
pub fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0)
}

/// How a duel with the master of `kind` may begin (MT-4, MT-9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The first Pokemon of the kind is at this party place.
    Ready(usize),
    /// The row is off (FireRed's own rules, or an old save that follows them).
    Off,
    /// The team holds no Pokemon at all.
    NoPokemon,
    /// The team holds none of the kind.
    WrongKind,
    /// Beaten today already.
    Waiting,
}

impl Verdict {
    /// The number the script reads (VAR_RESULT of `MasterDuelCheck`).
    pub fn code(self) -> u16 {
        match self {
            Verdict::Ready(_) => 0,
            Verdict::WrongKind => 1,
            Verdict::NoPokemon => 2,
            Verdict::Waiting => 3,
            Verdict::Off => 4,
        }
    }
}

/// MT-4: the verdict for a duel with the master of `kind` on `day`. The player's Pokemon is the first of the team that is of the kind and
/// can fight (any form of the kind: the species number is the kind's, a form shares it).
pub fn verdict(state: &State, kind: u16, day: u64) -> Verdict {
    if !state.rules().master_trainers() {
        return Verdict::Off;
    }
    if state.party.is_empty() {
        return Verdict::NoPokemon;
    }
    if state.masters.won.get(&kind) == Some(&day) {
        return Verdict::Waiting;
    }
    match first_of_kind(&state.party, kind) {
        Some(i) => Verdict::Ready(i),
        None => Verdict::WrongKind,
    }
}

/// The first Pokemon of `kind` that can fight, else the first of the kind at all (the duel heals it).
pub fn first_of_kind(party: &[Pokemon], kind: u16) -> Option<usize> {
    party.iter().position(|p| p.species == kind && p.hp > 0).or_else(|| party.iter().position(|p| p.species == kind))
}

/// MT-5: whether the player's team holds a Pokemon of `kind` at level 70 or above (a show-me trainer's bar).
pub fn show_me_bar(state: &State, kind: u16) -> bool {
    state.party.iter().any(|p| p.species == kind && p.level >= SHOW_ME_LEVEL)
}

/// A win of the master of `kind`: the Book takes it. Returns true when it is the one that makes the GRAND MASTER.
pub fn record_win(state: &mut State, kind: u16, day: u64) -> bool {
    let before = state.masters.grand();
    state.masters.win(kind, day);
    !before && state.masters.grand()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_145_battlers_and_8_show_me() {
        let m = master();
        assert_eq!(m.battlers.len(), 145);
        assert_eq!(m.show_me.len(), 8);
        assert_eq!(m.battlers.len() + m.show_me.len(), ALL);
        for b in &m.battlers {
            assert!((65..=80).contains(&b.level), "{}: level {}", b.species, b.level);
            assert!((1..=4).contains(&b.moves.len()), "{}: moves", b.species);
            assert!(b.pending || b.at.is_some(), "{}: no cell and not pending", b.species);
        }
        let mut kinds: Vec<u16> = m.battlers.iter().map(|b| b.kind).collect();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), 145, "a kind twice");
    }

    #[test]
    fn the_trainers_hold_one_pokemon_each_and_no_item() {
        let data = Data::source();
        for b in master().battlers {
            let t = data.trainers.get(&trainer_key(b.kind)).expect("a trainer per battler");
            assert_eq!(t.party.len(), 1);
            let (species, level, _, item, moves) = &t.party[0];
            assert_eq!(*item, 0, "{}: a held item", b.species);
            assert_eq!(*level, b.level);
            assert_eq!(*species, data.id(&b.species).unwrap());
            assert_eq!(kind_of_species(*species), Some(b.kind));
            assert!(moves.iter().all(|m| data.moves.contains_key(m)), "{}: a move with no data", b.species);
        }
    }

    #[test]
    fn the_titles_and_the_grand_master() {
        let label = |k: u16| Some(format!("K{k}"));
        let mut b = Book::default();
        assert_eq!(b.shown_title(&label), None);
        b.win(25, 7);
        assert_eq!(b.shown_title(&label).as_deref(), Some("K25 MASTER"));
        b.win(3, 7);
        b.shown = 25;
        assert_eq!(b.shown_title(&label).as_deref(), Some("K25 MASTER"));
        assert_eq!(b.next_title(0), 3);
        assert_eq!(b.next_title(3), 25);
        assert_eq!(b.next_title(25), 3);
        for k in 1..=153u16 {
            b.win(k, 7);
        }
        assert!(b.grand());
        assert_eq!(b.titles().last(), Some(&GRAND));
        b.shown = 0;
        assert_eq!(b.shown_title(&label).as_deref(), Some("GRAND MASTER"));
    }

    #[test]
    fn a_kind_is_the_species_number() {
        assert_eq!(kind_of_species(25), Some(25));
        assert_eq!(kind_of_species(151), Some(151));
        assert_eq!(kind_of_species(152), None);
        assert_eq!(kind_of_species(crate::added_species::MELTAN), Some(440));
        assert_eq!(kind_of_trainer(trainer_number(25)), Some(25));
        assert_eq!(kind_of_trainer(743), None);
    }
}

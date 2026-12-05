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
        let label = data.species_label(species);
        let mut moves = Vec::new();
        for m in &b.moves {
            moves.push(data.id(m)?);
        }
        if moves.is_empty() || moves.len() > 4 {
            return Err(format!("{}: {} moves", b.species, moves.len()));
        }
        // Data.trainers is keyed by the trainer's number as a string (Data::trainer).
        data.trainers.insert(
            trainer_number(b.kind).to_string(),
            Trainer {
                key: trainer_key(b.kind),
                pic: b.pic.clone(),
                // The battle says "<KIND> MASTER" (Trainer::label: class, then name).
                cls: label,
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

/// MT-4: the Pokemon the player brings to a duel with the master of `kind`: a healed copy of the first of the kind, its held item gone (it has no
/// effect in a duel) unless it is a Mega Stone. The real team is not touched.
pub fn duel_copy(state: &State, data: &Data, kind: u16) -> Result<Pokemon, String> {
    let slot = first_of_kind(&state.party, kind).ok_or("A duel needs a Pokemon of the master's kind")?;
    let mut mon = state.party[slot].clone();
    let key = data.ids.iter().find(|(k, v)| **v == mon.held_item && k.starts_with("ITEM_")).map(|(k, _)| k.as_str());
    if mon.held_item != 0 && !key.is_some_and(crate::mega::is_stone) {
        mon.held_item = 0;
    }
    let mut healed = state.clone();
    healed.party = vec![mon];
    healed.heal_party(data)?;
    healed.party.pop().ok_or_else(|| "no Pokemon after healing".to_string())
}

/// MT-7: the title the Trainer Card shows ("<KIND> MASTER", "GRAND MASTER"), None with no title or the rule off.
pub fn card_title(state: &State, data: &Data) -> Option<String> {
    if !state.rules().master_trainers() {
        return None;
    }
    state.masters.shown_title(&|k| Some(data.species_label(k)))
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
            let t = data.trainer(trainer_number(b.kind)).expect("a trainer per battler");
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

    fn made(core: &Data, state: &mut State, species: &str, level: u8, item: Option<&str>) {
        let mut mon = Pokemon::create(core, &mut state.rng, core.id(species).unwrap(), level, 32, None, crate::core::OtId::Player, state.trainer_id).unwrap();
        mon.held_item = item.map_or(0, |i| core.id(i).unwrap());
        state.party.push(mon);
    }

    /// MT-4, MT-9: a team with no Pokemon of the kind is refused, one with it is ready, a win keeps the master away until the next day, and
    /// FireRed's own rules (and an old save that follows them) have no duel at all.
    #[test]
    fn a_duel_wants_the_kind_and_a_win_waits_for_the_next_day() {
        let core = Data::source();
        let mut state = State::new(&core, 7, 1234);
        assert_eq!(verdict(&state, 25, 10), Verdict::NoPokemon);
        made(&core, &mut state, "SPECIES_PIDGEY", 30, None);
        assert_eq!(verdict(&state, 25, 10), Verdict::WrongKind);
        made(&core, &mut state, "SPECIES_PIKACHU", 30, None);
        assert_eq!(verdict(&state, 25, 10), Verdict::Ready(1));
        record_win(&mut state, 25, 10);
        assert_eq!(verdict(&state, 25, 10), Verdict::Waiting);
        assert_eq!(verdict(&state, 25, 11), Verdict::Ready(1), "a new day");
        assert_eq!(verdict(&state, 16, 10), Verdict::Ready(0), "another master is not waiting");
        state.rules = Some(crate::core::Rules::firered());
        assert_eq!(verdict(&state, 16, 11), Verdict::Off);
    }

    /// MT-4: the copy that fights holds no item (a Mega Stone excepted), is healed, and the real team is as it was.
    #[test]
    fn the_duels_pokemon_holds_no_item_but_a_mega_stone() {
        let core = Data::source();
        let mut state = State::new(&core, 7, 1234);
        made(&core, &mut state, "SPECIES_PIKACHU", 30, Some("ITEM_ORAN_BERRY"));
        made(&core, &mut state, "SPECIES_VENUSAUR", 50, Some("ITEM_VENUSAURITE"));
        state.party[0].hp = 1;
        let before = state.party.clone();
        let pika = duel_copy(&state, &core, 25).unwrap();
        assert_eq!((pika.held_item, pika.hp), (0, pika.stats[0]));
        let venu = duel_copy(&state, &core, 3).unwrap();
        assert_eq!(venu.held_item, core.id("ITEM_VENUSAURITE").unwrap());
        assert!(duel_copy(&state, &core, 4).is_err());
        assert_eq!(state.party.iter().map(|p| (p.held_item, p.hp)).collect::<Vec<_>>(), before.iter().map(|p| (p.held_item, p.hp)).collect::<Vec<_>>());
    }

    /// MT-4: a save made in the middle of a duel (the team swapped for the copy) holds the real team too, and loading it gives the team back.
    #[test]
    fn a_save_made_in_a_duel_gives_the_team_back() {
        let core = Data::source();
        let mut state = State::new(&core, 7, 1234);
        made(&core, &mut state, "SPECIES_PIDGEY", 30, Some("ITEM_ORAN_BERRY"));
        made(&core, &mut state, "SPECIES_PIKACHU", 30, None);
        let team: Vec<(u16, u8)> = state.party.iter().map(|p| (p.species, p.level)).collect();
        let copy = duel_copy(&state, &core, 25).unwrap();
        state.duel_team = Some(std::mem::replace(&mut state.party, vec![copy]));
        assert_eq!(state.party.len(), 1);
        let saved = serde_json::to_string(&state).unwrap();
        let mut loaded: State = serde_json::from_str(&saved).unwrap();
        loaded.restore_duel_team();
        assert_eq!(loaded.party.iter().map(|p| (p.species, p.level)).collect::<Vec<_>>(), team);
        assert!(loaded.duel_team.is_none());
        // A save made outside a duel carries no such field.
        assert!(!serde_json::to_string(&loaded).unwrap().contains("duel_team"));
    }

    /// MT-1, MT-2: the Master Trainers are there after the Hall of Fame and only under a rule that has them: Modern's, not FireRed original's.
    #[test]
    fn the_masters_stand_after_the_hall_of_fame_and_only_in_modern() {
        let core = Data::source();
        let people = &crate::own_scenes::file().people;
        let master = people.iter().find(|p| p.id == "MASTER_001").expect("the BULBASAUR master");
        let conditions = crate::own_scenes::conditions(master).unwrap();
        let here = |state: &State| conditions.iter().all(|c| c.holds(state));
        let mut state = State::new(&core, 7, 1234);
        assert!(!here(&state), "before the Hall of Fame");
        state.events.flag_set(0x82C);
        assert!(here(&state), "Modern, after the Hall of Fame");
        state.rules = Some(crate::core::Rules::firered());
        assert!(!here(&state), "FireRed original has none");
        assert_eq!(people.iter().filter(|p| p.id.starts_with("MASTER_") || p.id.starts_with("SHOWME_")).count(), 138 + 7 + 1, "the placed ones and the title woman");
    }

    /// Runs `script` as the field's runner does until it asks the host for a choice or a battle; the messages said on the way are returned
    /// by their address, and a choice is answered with `answer`.
    fn run(field: &crate::field::Data, core: &Data, state: &mut State, script: &str, answer: u16) -> (Vec<u32>, Option<(u8, u16)>) {
        use crate::field::{Host, Step, Vm};
        let mut vm = Vm::start(field, script).unwrap();
        let mut said = Vec::new();
        for _ in 0..200 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::Host(Host::Message(a)) => said.push(a),
                Step::Host(Host::Choice(_)) => state.events.var_set(0x800d, answer).unwrap(),
                Step::Host(Host::TrainerBattle { mode, trainer, .. }) => return (said, Some((mode, trainer))),
                Step::End => break,
                _ => {}
            }
        }
        (said, None)
    }

    /// MT-4: through the real path (the person's own script, the check, the question, the battle command): a team with no Pokemon of the kind
    /// is told so and no battle starts; a team with it, answering YES, reaches the duel of that kind's master (mode 20, trainer 1000 + kind).
    #[test]
    fn the_duel_through_the_script_refuses_a_wrong_kind_and_starts_for_the_right_one() {
        let (field, core) = (crate::field::Data::source(), Data::source());
        let mut state = State::new(&core, 7, 1234);
        made(&core, &mut state, "SPECIES_PIDGEY", 60, Some("ITEM_ORAN_BERRY"));
        let (said, fight) = run(&field, &core, &mut state, "OwnScene_Master_025", 1);
        assert_eq!(fight, None, "a PIDGEY is not a PIKACHU");
        assert_eq!(said.last(), Some(&field.label("OwnScene_Text_MasterWrongKind").unwrap()));
        made(&core, &mut state, "SPECIES_PIKACHU", 60, None);
        let (_, fight) = run(&field, &core, &mut state, "OwnScene_Master_025", 1);
        assert_eq!(fight, Some((DUEL_MODE, trainer_number(25))));
        let (said, fight) = run(&field, &core, &mut state, "OwnScene_Master_025", 0);
        assert_eq!(fight, None, "NO is no duel");
        assert_eq!(said.last(), Some(&field.label("OwnScene_Text_MasterDeclined").unwrap()));
    }

    /// MT-5: a show-me trainer wants a Pokemon of its kind at level 70 or above; level 69 is not enough, 70 gives the title, once.
    #[test]
    fn the_show_me_bar_is_level_70() {
        let (field, core) = (crate::field::Data::source(), Data::source());
        let mut state = State::new(&core, 7, 1234);
        made(&core, &mut state, "SPECIES_ARTICUNO", 69, None);
        let (said, _) = run(&field, &core, &mut state, "OwnScene_ShowMe_144", 1);
        assert_eq!((said.last(), state.masters.won.len()), (Some(&field.label("OwnScene_Text_ShowMeNo").unwrap()), 0));
        state.party[0].level = 70;
        let (said, _) = run(&field, &core, &mut state, "OwnScene_ShowMe_144", 1);
        assert_eq!((said.last(), state.masters.won.contains_key(&144)), (Some(&field.label("OwnScene_Text_ShowMeYes").unwrap()), true));
        let (said, _) = run(&field, &core, &mut state, "OwnScene_ShowMe_144", 1);
        assert_eq!(said.last(), Some(&field.label("OwnScene_Text_ShowMeAlready").unwrap()));
    }

    /// MT-7: a win gives the title, the Trainer Card shows it, the woman's pick changes it, and all 153 give the GRAND MASTER.
    #[test]
    fn a_win_gives_a_title_the_card_shows_and_all_of_them_make_the_grand_master() {
        let (field, core) = (crate::field::Data::source(), Data::source());
        let mut state = State::new(&core, 7, 1234);
        assert_eq!(card_title(&state, &core), None);
        record_win(&mut state, 25, 3);
        assert_eq!(card_title(&state, &core).as_deref(), Some("PIKACHU MASTER"));
        record_win(&mut state, 1, 3);
        assert_eq!(card_title(&state, &core).as_deref(), Some("BULBASAUR MASTER"), "the newest");
        // The woman offers the title after the shown one, and the card follows what she was told YES to.
        state.masters.shown = 1;
        let (said, _) = run(&field, &core, &mut state, "OwnScene_Title_Woman", 1);
        assert_eq!(said.last(), Some(&field.label("OwnScene_Text_TitleDone").unwrap()));
        assert_eq!(card_title(&state, &core).as_deref(), Some("PIKACHU MASTER"));
        for kind in master().battlers.iter().map(|b| b.kind).chain(master().show_me.iter().map(|m| m.kind)) {
            record_win(&mut state, kind, 3);
        }
        assert!(state.masters.grand());
        state.masters.shown = 0;
        assert_eq!(card_title(&state, &core).as_deref(), Some("GRAND MASTER"));
        state.rules = Some(crate::core::Rules::firered());
        assert_eq!(card_title(&state, &core), None, "FireRed original shows none");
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

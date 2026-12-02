//! The player's PC (0.12.0, B-17, part 2): the item storage of the bedroom's PC and of a Center's {PLAYER}'s PC, as FireRed has it
//! (src/player_pc.c, item_pc.c, item_menu.c 1955-2020): the top menu (ITEM STORAGE, MAILBOX, TURN OFF), the storage menu (WITHDRAW
//! ITEM, DEPOSIT ITEM, CANCEL, each with its description), the list of what the PC holds (WITHDRAW, CANCEL; the quantity asked
//! when there is more than one: "Withdraw how many POTION(s)?", up and down by one round, right and left by ten) and the BAG's
//! list to deposit from (the same asks). The rules are this file; boxes_screen.rs draws and presses it. The store is `State::pc_items`
//! (30 slots, in the save). The mailbox answers "There's no MAIL here.": the game has no mail.
//!
//! Where it differs from FireRed, said plainly: the list has no GIVE (an item from the PC to a Pokemon: the BAG does that), and
//! nothing is tossed (FireRed's PC has no TOSS; the BAG's own toss is the BAG's).
use crate::core::{Data, State, Slot};
use crate::shops::item_name;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
}

/// What a read line goes on to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Top,
    Storage(usize),
    Withdraw(usize),
    Deposit(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Withdraw,
    Deposit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Top(usize),
    Message(String, Next),
    Storage(usize),
    /// The PC's list, the cursor's row (the last row is CANCEL).
    Withdraw(usize),
    /// An item picked in the PC's list: WITHDRAW or CANCEL.
    WithdrawMenu { from: usize, at: usize },
    /// The quantity asked: the way, the list row it came from, the item, the amount and the most there is.
    Ask { way: Way, from: usize, item: u16, n: u16, max: u16 },
    /// The BAG's list, the cursor's row (the last row is CANCEL).
    Deposit(usize),
    /// TURN OFF (or B on the top menu): the screen is left.
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    /// The bedroom's PC (its TURN OFF runs the bedroom's own shut-down script) or {PLAYER}'s PC in a Center.
    pub bedroom: bool,
    pub phase: Phase,
}

/// What a screen shows of the flow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub heading: String,
    pub rows: Vec<String>,
    pub cursor: usize,
    /// The rows are an item list (a name at the left, its count at the right: `rows` hold "NAME\u{1}×N").
    pub line: String,
    /// The quantity box: its question and the amount.
    pub ask: Option<(String, u16)>,
    /// The first row shown of a long list.
    pub top: usize,
    /// An item picked in the list: WITHDRAW / CANCEL beside it, and the one the cursor is on.
    pub submenu: Vec<String>,
    pub sub_cursor: usize,
}

/// Rows shown at once of an item list.
pub const SHOWN: usize = 7;

const DESCRIPTIONS: [&str; 3] = ["Take out items from the PC.", "Store items in the PC.", "Go back to the\nprevious menu."];

impl Flow {
    pub fn new(bedroom: bool) -> Self {
        Self { bedroom, phase: Phase::Top(0) }
    }
    pub fn done(&self) -> bool {
        self.phase == Phase::Done
    }

    /// The PC's items in their order (the list FireRed builds from pcItems), and the BAG's to deposit from: the ITEMS, KEY ITEMS and
    /// POKe BALLS pockets (the pocket switch of the PC's BAG, item_menu.c 327).
    fn pc_list(state: &State) -> Vec<Slot> {
        state.pc_items.iter().filter(|s| s.item != 0).cloned().collect()
    }
    fn bag_list(state: &State) -> Vec<Slot> {
        state.bag.pockets.iter().take(3).flatten().filter(|s| s.item != 0 && s.quantity > 0).cloned().collect()
    }

    pub fn view(&self, data: &Data, state: &State) -> View {
        let names = |slots: &[Slot]| -> Vec<String> {
            slots.iter().map(|s| format!("{}\u{1}\u{d7}{}", item_name(data, s.item), s.quantity)).chain(std::iter::once("CANCEL".to_string())).collect()
        };
        let windowed = |mut v: View| {
            v.top = v.cursor.saturating_sub(SHOWN - 1).min(v.rows.len().saturating_sub(SHOWN));
            v
        };
        let plain = |heading: &str, rows: &[&str], cursor: usize, line: &str| View {
            heading: heading.into(),
            rows: rows.iter().map(|r| r.to_string()).collect(),
            cursor,
            line: line.into(),
            ..View::default()
        };
        let top = ["ITEM STORAGE", "MAILBOX", "TURN OFF"];
        match &self.phase {
            Phase::Top(c) => plain("PC", &top, *c, "What would you like to do?"),
            Phase::Message(line, _) => View { heading: "PC".into(), line: line.clone(), ..View::default() },
            Phase::Storage(c) => plain("ITEM STORAGE", &["WITHDRAW ITEM", "DEPOSIT ITEM", "CANCEL"], *c, DESCRIPTIONS[*c.min(&2)]),
            Phase::Withdraw(c) => windowed(View { heading: "WITHDRAW ITEM".into(), rows: names(&Self::pc_list(state)), cursor: *c, line: "WITHDRAW\nITEM".into(), ..View::default() }),
            Phase::WithdrawMenu { from, at } => {
                let list = Self::pc_list(state);
                let name = list.get(*from).map_or(String::new(), |s| item_name(data, s.item));
                let mut v = windowed(View { heading: "WITHDRAW ITEM".into(), rows: names(&list), cursor: *from, line: format!("{name} is\nselected."), ..View::default() });
                v.submenu = vec!["WITHDRAW".into(), "CANCEL".into()];
                v.sub_cursor = *at;
                v
            }
            Phase::Ask { way, from, item, n, .. } => {
                let (list, heading) = match way {
                    Way::Withdraw => (Self::pc_list(state), "WITHDRAW ITEM"),
                    Way::Deposit => (Self::bag_list(state), "DEPOSIT ITEM"),
                };
                let name = item_name(data, *item);
                let question = match way {
                    Way::Withdraw => format!("Withdraw how many\n{name}(s)?"),
                    Way::Deposit => format!("Deposit how many\n{name}(s)?"),
                };
                let mut v = windowed(View { heading: heading.into(), rows: names(&list), cursor: *from, line: question.clone(), ..View::default() });
                v.ask = Some((question, *n));
                v
            }
            Phase::Deposit(c) => windowed(View { heading: "DEPOSIT ITEM".into(), rows: names(&Self::bag_list(state)), cursor: *c, line: "Choose an item to store.".into(), ..View::default() }),
            Phase::Done => View::default(),
        }
    }

    /// One press. The BAG and the PC's items change in `state` as the lines say.
    pub fn press(&mut self, press: Press, data: &Data, state: &mut State) {
        let step = |c: usize, up: bool, len: usize| if up { c.saturating_sub(1) } else { (c + 1).min(len.saturating_sub(1)) };
        match self.phase.clone() {
            Phase::Top(c) => match press {
                Press::Up | Press::Down => self.phase = Phase::Top(step(c, press == Press::Up, 3)),
                Press::A => {
                    self.phase = match c {
                        0 => Phase::Storage(0),
                        1 => Phase::Message("There's no MAIL here.".into(), Next::Top),
                        _ => Phase::Done,
                    }
                }
                Press::B => self.phase = Phase::Done,
                _ => {}
            },
            Phase::Message(_, next) => {
                if matches!(press, Press::A | Press::B) {
                    self.phase = match next {
                        Next::Top => Phase::Top(0),
                        Next::Storage(c) => Phase::Storage(c),
                        Next::Withdraw(c) => Phase::Withdraw(c.min(Self::pc_list(state).len())),
                        Next::Deposit(c) => Phase::Deposit(c.min(Self::bag_list(state).len())),
                    };
                }
            }
            Phase::Storage(c) => match press {
                Press::Up | Press::Down => self.phase = Phase::Storage(step(c, press == Press::Up, 3)),
                Press::A => {
                    self.phase = match c {
                        0 if state.pc_count() == 0 => Phase::Message("There are no items.".into(), Next::Storage(0)),
                        0 => Phase::Withdraw(0),
                        1 => Phase::Deposit(0),
                        _ => Phase::Top(0),
                    }
                }
                Press::B => self.phase = Phase::Top(0),
                _ => {}
            },
            Phase::Withdraw(c) => {
                let list = Self::pc_list(state);
                match press {
                    Press::Up | Press::Down => self.phase = Phase::Withdraw(step(c, press == Press::Up, list.len() + 1)),
                    Press::A if c < list.len() => self.phase = Phase::WithdrawMenu { from: c, at: 0 },
                    Press::A | Press::B => self.phase = Phase::Storage(0),
                    _ => {}
                }
            }
            Phase::WithdrawMenu { from, at } => match press {
                Press::Up | Press::Down => self.phase = Phase::WithdrawMenu { from, at: step(at, press == Press::Up, 2) },
                Press::A if at == 0 => {
                    let Some(slot) = Self::pc_list(state).get(from).cloned() else { return };
                    if slot.quantity == 1 {
                        self.transfer(Way::Withdraw, from, slot.item, 1, data, state);
                    } else {
                        self.phase = Phase::Ask { way: Way::Withdraw, from, item: slot.item, n: 1, max: slot.quantity };
                    }
                }
                Press::A | Press::B => self.phase = Phase::Withdraw(from),
                _ => {}
            },
            Phase::Deposit(c) => {
                let list = Self::bag_list(state);
                match press {
                    Press::Up | Press::Down => self.phase = Phase::Deposit(step(c, press == Press::Up, list.len() + 1)),
                    Press::A if c < list.len() => {
                        let slot = list[c].clone();
                        if slot.quantity == 1 {
                            self.transfer(Way::Deposit, c, slot.item, 1, data, state);
                        } else {
                            self.phase = Phase::Ask { way: Way::Deposit, from: c, item: slot.item, n: 1, max: slot.quantity };
                        }
                    }
                    Press::A | Press::B => self.phase = Phase::Storage(1),
                    _ => {}
                }
            }
            Phase::Ask { way, from, item, n, max } => {
                // AdjustQuantityAccordingToDPadInput (menu_helpers.c 169-240).
                let n = match press {
                    Press::Up => if n + 1 > max { 1 } else { n + 1 },
                    Press::Down => if n <= 1 { max } else { n - 1 },
                    Press::Right => (n + 10).min(max),
                    Press::Left => if n <= 10 { 1 } else { n - 10 },
                    Press::A => return self.transfer(way, from, item, n, data, state),
                    Press::B => {
                        self.phase = match way {
                            Way::Withdraw => Phase::WithdrawMenu { from, at: 0 },
                            Way::Deposit => Phase::Deposit(from),
                        };
                        return;
                    }
                };
                self.phase = Phase::Ask { way, from, item, n, max };
            }
            Phase::Done => {}
        }
    }

    /// The quantity is chosen: the item goes between the BAG and the PC, or a line says why not (Task_TryDoItemDeposit, item_pc.c
    /// ItemPc_DoWithdraw), and the list comes back after it is read.
    fn transfer(&mut self, way: Way, from: usize, item: u16, n: u16, data: &Data, state: &mut State) {
        let name = item_name(data, item);
        self.phase = match way {
            Way::Withdraw => {
                if state.bag.has_space(data, item, n) {
                    let State { bag, events, .. } = state;
                    bag.add(data, events, item, n);
                    state.pc_remove(item, n);
                    state.pc_compact();
                    Phase::Message(format!("Withdrew {n}\n{name}(s)."), Next::Withdraw(from))
                } else {
                    Phase::Message("There is no more\nroom in the BAG.".into(), Next::Withdraw(from))
                }
            }
            Way::Deposit => {
                if state.pc_add(item, n) {
                    state.bag.remove(data, item, n);
                    Phase::Message(format!("Deposited {n}\n{name}(s)."), Next::Deposit(from))
                } else {
                    Phase::Message("There's no room to\nstore items.".into(), Next::Deposit(from))
                }
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Data as CoreData, State};
    use crate::field::{Data as Field, Host, Step, Vm};
    use Press::{A, B, Down, Up};

    fn potions(state: &State, data: &CoreData) -> (u16, u16) {
        let id = data.ids["ITEM_POTION"];
        let held = |slots: &[Slot]| slots.iter().filter(|s| s.item == id).map(|s| s.quantity).sum::<u16>();
        (held(&state.bag.pockets[0]), held(&state.pc_items))
    }

    /// The quantity prompt and the PC's lists, FireRed's way: from the BAG, two of five POTIONs are deposited (up once, A); the lines
    /// are FireRed's; with the PC full or the BAG full a line says so and nothing moves.
    #[test]
    fn two_of_five_are_deposited_with_the_count_prompt_and_a_full_store_refuses() {
        let data = CoreData::source();
        assert_eq!(ITEM_POTION_ID_CHECK, data.ids["ITEM_POTION"], "the starting POTION is ITEM_POTION");
        let mut state = State::new(&data, 42, 1234);
        state.pc_items = vec![Slot::default(); crate::core::PC_ITEMS_COUNT];
        let State { bag, events, .. } = &mut state;
        assert!(bag.add(&data, events, data.ids["ITEM_POTION"], 5));
        let mut flow = Flow::new(true);
        for p in [A, Down, A] {
            flow.press(p, &data, &mut state);
        }
        assert_eq!(flow.phase, Phase::Deposit(0));
        flow.press(A, &data, &mut state);
        assert!(matches!(flow.phase, Phase::Ask { n: 1, max: 5, way: Way::Deposit, .. }), "{:?}", flow.phase);
        assert_eq!(flow.view(&data, &state).ask.map(|a| a.0), Some("Deposit how many\nPOTION(s)?".to_string()));
        flow.press(Up, &data, &mut state);
        flow.press(A, &data, &mut state);
        assert_eq!(flow.phase, Phase::Message("Deposited 2\nPOTION(s).".into(), Next::Deposit(0)));
        assert_eq!(potions(&state, &data), (3, 2));
        // The ask wraps: down from 1 is the most, up from the most is 1; ten at a time, clamped.
        let mut ask = Flow { bedroom: true, phase: Phase::Ask { way: Way::Deposit, from: 0, item: data.ids["ITEM_POTION"], n: 1, max: 25 } };
        for (p, n) in [(Down, 25), (Up, 1), (Press::Right, 11), (Press::Right, 21), (Press::Right, 25), (Press::Left, 15)] {
            ask.press(p, &data, &mut state);
            assert!(matches!(ask.phase, Phase::Ask { n: m, .. } if m == n), "{p:?} -> {n}: {:?}", ask.phase);
        }
        // A full PC refuses (FireRed's line), the BAG is unchanged.
        let mut full = state.clone();
        for (i, s) in full.pc_items.iter_mut().enumerate() {
            *s = Slot { item: 20 + i as u16, quantity: 1 };
        }
        let mut flow = Flow { bedroom: true, phase: Phase::Deposit(0) };
        flow.press(A, &data, &mut full);
        flow.press(A, &data, &mut full);
        assert_eq!(flow.phase, Phase::Message("There's no room to\nstore items.".into(), Next::Deposit(0)));
        assert_eq!(potions(&full, &data).0, 3);
        // A full BAG refuses a withdrawal.
        let mut crowded = State::new(&data, 42, 1234);
        let fillers: Vec<u16> = data.items.keys().copied().filter(|&i| i != 0 && data.pocket(i) == Some(0) && i != data.ids["ITEM_POTION"]).take(crowded.bag.pockets[0].len()).collect();
        for (slot, item) in crowded.bag.pockets[0].iter_mut().zip(fillers) {
            *slot = Slot { item, quantity: 1 };
        }
        let mut flow = Flow { bedroom: true, phase: Phase::WithdrawMenu { from: 0, at: 0 } };
        flow.press(A, &data, &mut crowded);
        assert_eq!(flow.phase, Phase::Message("There is no more\nroom in the BAG.".into(), Next::Withdraw(0)));
        assert_eq!(crowded.pc_count(), 1, "the POTION stays in the PC");
    }
    const ITEM_POTION_ID_CHECK: u16 = crate::core::ITEM_POTION_ID;

    /// A on the bedroom's PC, through the real path: FireRed's script runs (the screen on, "booted up the PC", BedroomPC), the
    /// storage's WITHDRAW takes the POTION it starts with: it is in the BAG and gone from the PC; TURN OFF runs the bedroom's own
    /// shut-down script. Then the game is saved and loaded: the BAG keeps it, the PC stays empty; and a save from before the storage
    /// worked (no list in it) loads with the POTION in the PC, as a new game has it.
    #[test]
    fn the_bedroom_pc_gives_its_potion_and_the_game_saves_it() {
        let (field, data) = (Field::source(), CoreData::source());
        let mut state = State::new(&data, 42, 1234);
        assert_eq!(potions(&state, &data), (0, 1), "a new game's PC holds one POTION");
        let mut vm = Vm::start(&field, "PalletTown_PlayersHouse_2F_EventScript_PC").unwrap();
        let mut flow = None;
        let mut log = Vec::new();
        let mut presses = vec![A, A, A, A, A, B, B, B].into_iter();
        'script: loop {
            match vm.run(&field, &data, &mut state, 64).unwrap() {
                Step::End => break,
                Step::Budget => {}
                Step::Host(Host::Special { name, destination }) => {
                    log.push(name.clone());
                    match name.as_str() {
                        "BedroomPC" => {
                            // The screen: every press of the player, until it is left by TURN OFF (B).
                            let mut f = Flow::new(true);
                            while !f.done() {
                                f.press(presses.next().expect("a press"), &data, &mut state);
                            }
                            flow = Some(f);
                            // The bedroom's own shut-down script takes over (player_pc.c Task_PlayerPcTurnOff).
                            vm = Vm::start(&field, "EventScript_PalletTown_PlayersHouse_2F_ShutDownPC").unwrap();
                            continue 'script;
                        }
                        _ => {
                            if let Some(d) = destination {
                                state.events.var_set(d, 0).unwrap();
                            }
                        }
                    }
                }
                Step::Host(_) => {}
            }
        }
        assert!(flow.is_some_and(|f| f.done()));
        assert!(log.contains(&"AnimatePcTurnOn".to_string()) && log.contains(&"AnimatePcTurnOff".to_string()), "{log:?}");
        assert_eq!(potions(&state, &data), (1, 0), "in the BAG, gone from the PC");
        let saved = serde_json::to_string(&state).unwrap();
        let loaded: State = serde_json::from_str(&saved).unwrap();
        assert_eq!(potions(&loaded, &data), (1, 0), "saved and loaded");
        let mut old: serde_json::Value = serde_json::from_str(&saved).unwrap();
        old.as_object_mut().unwrap().remove("pc_items");
        let old: State = serde_json::from_value(old).unwrap();
        assert_eq!(potions(&old, &data).1, 1, "a save from before the storage worked starts with the POTION in the PC");
    }

    /// The top menu and the storage menu as FireRed has them: the mailbox answers with no mail and comes back to the menu; with nothing
    /// in the PC, WITHDRAW says so and stays; B on the top menu is TURN OFF.
    #[test]
    fn the_menus_answer_as_firered_does() {
        let data = CoreData::source();
        let mut state = State::new(&data, 42, 1234);
        state.pc_items = vec![Slot::default(); crate::core::PC_ITEMS_COUNT];
        let mut f = Flow::new(false);
        f.press(Down, &data, &mut state);
        f.press(A, &data, &mut state);
        assert_eq!(f.phase, Phase::Message("There's no MAIL here.".into(), Next::Top));
        f.press(A, &data, &mut state);
        assert_eq!(f.phase, Phase::Top(0));
        f.press(A, &data, &mut state);
        assert_eq!(f.view(&data, &state).line, "Take out items from the PC.");
        f.press(A, &data, &mut state);
        assert_eq!(f.phase, Phase::Message("There are no items.".into(), Next::Storage(0)));
        f.press(B, &data, &mut state);
        assert_eq!(f.phase, Phase::Storage(0));
        f.press(B, &data, &mut state);
        f.press(B, &data, &mut state);
        assert!(f.done(), "B on the top menu turns it off");
    }
}

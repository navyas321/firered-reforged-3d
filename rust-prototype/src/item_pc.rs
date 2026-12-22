//! The player's PC (0.12.0, B-17, part 2): the item storage of the bedroom's PC and of a Center's {PLAYER}'s PC, as FireRed has it
//! (src/player_pc.c, item_pc.c, item_menu.c 1955-2020): the top menu (ITEM STORAGE, MAILBOX, TURN OFF), the storage menu (WITHDRAW
//! ITEM, DEPOSIT ITEM, CANCEL, each with its description), the list of what the PC holds (an item picked: WITHDRAW or CANCEL; the
//! quantity asked when there is more than one: "Withdraw how many POTION(s)?", up and down by one round, right and left by ten) and
//! the BAG's ITEMS list to deposit from (the same ask). The rules are this file; every list it asks is the field's own list part
//! (choice_list.rs, drawn and read by choice_screen.rs: the arrows, a held key's repeat, the mouse), its lines are the field's text
//! box, and the quantity is the text box too. The store is `State::pc_items` (30 slots, in the save). The MAILBOX lists the mails the PC
//! holds (`State::mails` 6 to 15, mail.rs; player_pc.c 227-253, 453-720): an empty one answers "There's no MAIL here.", a mail picked asks
//! "What would you like to do with X's MAIL?" with READ, MOVE TO BAG, GIVE and EXIT. READ and GIVE leave the PC for the mail's card and the
//! POKéMON screen, which the screen that hosts this asks (`Out::ReadMail`, `Out::GiveMail`) and answers (`read_done`, `give_done`).
//!
//! What the deposit lists: FireRed opens the BAG at OPEN_BAG_ITEMS with `pocketSwitchMode = 1` (item_menu.c 327-328), which takes
//! pocket switching away (775 draws no arrows, 1127 reads no L, R or left and right): only the ITEMS pocket is there to deposit from.
//!
//! Where it differs from FireRed, said plainly: the PC's list has no GIVE (an item to a Pokemon: it comes with the held items) and
//! nothing is tossed (FireRed's PC has no TOSS; the BAG's own toss is the BAG's).
use crate::choice_list::Row;
use crate::core::{Data, Slot, State};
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
    /// Back to the mailbox's list at that row.
    Mailbox(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Withdraw,
    Deposit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Top,
    Message(String, Next),
    Storage(usize),
    /// The PC's list, the cursor's row (the last row is CANCEL).
    Withdraw(usize),
    /// An item picked in the PC's list: WITHDRAW or CANCEL.
    WithdrawMenu { from: usize },
    /// The quantity asked: the way, the list row it came from, the item, the amount and the most there is.
    Ask { way: Way, from: usize, item: u16, n: u16, max: u16 },
    /// The BAG's ITEMS list, the cursor's row (the last row is CANCEL).
    Deposit(usize),
    /// The MAILBOX's list, the cursor's row (the last row is CANCEL).
    Mailbox(usize),
    /// The mailbox's mail at that row was picked: READ, MOVE TO BAG, GIVE, EXIT.
    MailMenu(usize),
    /// MOVE TO BAG: "The message will be lost. Is that okay?" YES or NO.
    MailMove(usize),
    /// READ: the mail's card is up (the host reads it and answers `read_done`).
    MailRead(usize),
    /// GIVE: the POKéMON screen is up to choose who gets it (the host answers `give_done`).
    MailGive(usize),
    /// TURN OFF (or B on the top menu): the screen is left.
    Done,
}

impl Phase {
    /// What this phase says is printed at once (speed 0 in pret/pokefirered 037335f4 src/item_pc.c: the quantity question 960, a list row's description
    /// 537, "X is selected." 846, the WITHDRAW header 580, and the "Withdrew X" and "no more room in the BAG" lines 904, 910); the top menu's own line and
    /// the deposit lines are typed at TEXT SPEED.
    pub fn prints_at_once(&self) -> bool {
        matches!(self, Phase::Ask { .. } | Phase::Storage(_) | Phase::Withdraw(_) | Phase::WithdrawMenu { .. } | Phase::Deposit(_)) || self.is_withdraw_line()
    }
    /// The "Withdrew X" and "no more room in the BAG" lines (item_pc.c 904, 910).
    fn is_withdraw_line(&self) -> bool {
        matches!(self, Phase::Message(_, Next::Withdraw(_)))
    }
    /// The amount the quantity box shows (its own window, item_pc.c 964 and, on each arrow, 973), while the quantity is asked.
    pub fn amount(&self) -> Option<u16> {
        match self {
            Phase::Ask { n, .. } => Some(*n),
            _ => None,
        }
    }
}

/// The quantity box's amount as the text box shows it after the question (gText_TimesStrVar1), three digits as item_pc.c 961, 972 and
/// item_menu.c 1316, 1979 print it.
pub fn amount_text(n: u16) -> String {
    format!("  \u{d7}{n:03}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    /// The bedroom's PC (its TURN OFF runs the bedroom's own shut-down script) or {PLAYER}'s PC in a Center.
    pub bedroom: bool,
    pub phase: Phase,
}

/// A list the field asks: its rows (a name, and at the right the count of an item list), where the cursor starts, whether it scrolls
/// (an item list does, with arrows at its ends), what B answers, and the line the text box shows under it, one for each row where
/// FireRed describes the row under the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub rows: Vec<Row>,
    pub start: usize,
    pub scrolls: bool,
    pub back: Option<u16>,
    pub lines: Vec<String>,
}

/// What the player is shown now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    List(Listing),
    Message(String),
    /// The quantity box: its question and the amount (the text box says both).
    Ask { question: String, n: u16 },
    /// The mail in this slot of `State::mails` is read on its card (ReadMail, mail.c): the host shows it and answers `read_done`.
    ReadMail(usize),
    /// The POKéMON screen chooses who is given the mail in this slot (ChooseMonToGiveMailFromMailbox): the host answers `give_done`.
    GiveMail(usize),
    Done,
}

/// Rows of an item list shown at once.
pub const SHOWN: usize = 7;

const DESCRIPTIONS: [&str; 3] = ["Take out items from the PC.", "Store items in the PC.", "Go back to the\nprevious menu."];

impl Flow {
    pub fn new(bedroom: bool) -> Self {
        Self { bedroom, phase: Phase::Top }
    }
    pub fn done(&self) -> bool {
        self.phase == Phase::Done
    }
    /// The quantity box's text: the question and the amount, three digits as item_pc.c 961 prints it.
    pub fn ask_text(question: &str, n: u16) -> String {
        format!("{question}{}", amount_text(n))
    }

    /// The PC's items in their order (the list FireRed builds from pcItems), and the BAG's to deposit from: its ITEMS pocket alone.
    /// Both are built from the slots that hold a count (`Slot::holds`).
    pub fn pc_list(state: &State) -> Vec<Slot> {
        state.pc_items.iter().filter(|s| s.holds()).cloned().collect()
    }
    pub fn bag_list(state: &State) -> Vec<Slot> {
        state.bag.pockets.first().map_or(Vec::new(), |items| items.iter().filter(|s| s.holds()).cloned().collect())
    }

    pub fn out(&self, data: &Data, state: &State) -> Out {
        let row = |s: &str| Row { left: s.to_string(), right: String::new() };
        let menu = |rows: &[&str], start: usize, back: usize, lines: Vec<String>| {
            Out::List(Listing { rows: rows.iter().map(|r| row(r)).collect(), start, scrolls: false, back: Some(back as u16), lines })
        };
        let items = |slots: &[Slot], start: usize, line: &str| {
            let mut rows: Vec<Row> = slots.iter().map(|s| Row { left: item_name(data, s.item), right: format!("\u{d7}{}", s.quantity) }).collect();
            rows.push(row("CANCEL"));
            let back = rows.len() as u16 - 1;
            Out::List(Listing { rows, start, scrolls: true, back: Some(back), lines: vec![line.to_string()] })
        };
        match &self.phase {
            Phase::Top => menu(&["ITEM STORAGE", "MAILBOX", "TURN OFF"], 0, 2, vec!["What would you like to do?".into()]),
            Phase::Message(line, _) => Out::Message(line.clone()),
            Phase::Storage(c) => menu(&["WITHDRAW ITEM", "DEPOSIT ITEM", "CANCEL"], *c, 2, DESCRIPTIONS.iter().map(|d| d.to_string()).collect()),
            Phase::Withdraw(c) => items(&Self::pc_list(state), *c, "WITHDRAW\nITEM"),
            Phase::WithdrawMenu { from } => {
                let name = Self::pc_list(state).get(*from).map_or(String::new(), |s| item_name(data, s.item));
                menu(&["WITHDRAW", "CANCEL"], 0, 1, vec![format!("{name} is\nselected.")])
            }
            Phase::Ask { way, item, n, .. } => {
                let name = item_name(data, *item);
                let question = match way {
                    Way::Withdraw => format!("Withdraw how many\n{name}(s)?"),
                    Way::Deposit => format!("Deposit how many\n{name}(s)?"),
                };
                Out::Ask { question, n: *n }
            }
            Phase::Deposit(c) => items(&Self::bag_list(state), *c, "Choose an item to store."),
            Phase::Mailbox(c) => {
                // The list prints each mail's writer (MailboxPC ItemPrintFunc), and ends with CANCEL.
                let mut rows: Vec<Row> = Self::pc_mails(state).iter().map(|slot| Row { left: crate::mail::at(state, *slot).player_name, right: String::new() }).collect();
                rows.push(row("CANCEL"));
                let back = rows.len() as u16 - 1;
                Out::List(Listing { rows, start: *c, scrolls: true, back: Some(back), lines: vec![String::new()] })
            }
            Phase::MailMenu(i) => {
                let name = Self::pc_mails(state).get(*i).map_or(String::new(), |slot| crate::mail::at(state, *slot).player_name);
                menu(&["READ", "MOVE TO BAG", "GIVE", "EXIT"], 0, 3, vec![crate::mail::what_to_do_line(&name)])
            }
            Phase::MailMove(_) => menu(&["YES", "NO"], 0, 1, vec![crate::mail::MESSAGE_WILL_BE_LOST_LINE.into()]),
            Phase::MailRead(i) => Self::pc_mails(state).get(*i).map_or(Out::Done, |slot| Out::ReadMail(*slot)),
            Phase::MailGive(i) => Self::pc_mails(state).get(*i).map_or(Out::Done, |slot| Out::GiveMail(*slot)),
            Phase::Done => Out::Done,
        }
    }

    /// The slots of the MAILBOX that hold a mail, in order (the list; PCMailCompaction keeps them together at the front).
    pub fn pc_mails(state: &State) -> Vec<usize> {
        (crate::mail::PARTY_SIZE..crate::mail::COUNT).filter(|i| crate::mail::at(state, *i).item_id != 0).collect()
    }

    /// READ is over (the card was closed): the mailbox's list is back at that mail.
    pub fn read_done(&mut self) {
        if let Phase::MailRead(i) = self.phase {
            self.phase = Phase::Mailbox(i);
        }
    }

    /// GIVE is over (CB2_ReturnToMailboxPc_UpdateScrollVariables): the mails are counted again and compacted; when one went to a Pokemon the
    /// cursor moves up a row (if it is not at the top).
    pub fn give_done(&mut self, state: &mut State) {
        if let Phase::MailGive(i) = self.phase {
            let before = Self::pc_mails(state).len();
            crate::mail::pc_mail_compaction(state);
            let after = Self::pc_mails(state).len();
            self.phase = Phase::Mailbox(if after != before { i.saturating_sub(1) } else { i }.min(after));
        }
    }

    /// A list was answered with its row (or what B answers).
    pub fn answer(&mut self, value: u16, data: &Data, state: &mut State) {
        let row = usize::from(value);
        match self.phase.clone() {
            Phase::Top => {
                self.phase = match row {
                    0 => Phase::Storage(0),
                    1 if crate::mail::count_pc_mail(state) == 0 => Phase::Message(crate::mail::NO_MAIL_LINE.into(), Next::Top),
                    1 => {
                        crate::mail::pc_mail_compaction(state);
                        Phase::Mailbox(0)
                    }
                    _ => Phase::Done,
                }
            }
            Phase::Storage(_) => {
                self.phase = match row {
                    0 if state.pc_count() == 0 => Phase::Message("There are no items.".into(), Next::Storage(0)),
                    0 => Phase::Withdraw(0),
                    1 => Phase::Deposit(0),
                    _ => Phase::Top,
                }
            }
            Phase::Withdraw(_) => {
                let len = Self::pc_list(state).len();
                self.phase = if row < len { Phase::WithdrawMenu { from: row } } else { Phase::Storage(0) };
            }
            Phase::WithdrawMenu { from } => {
                if row != 0 {
                    self.phase = Phase::Withdraw(from);
                    return;
                }
                let Some(slot) = Self::pc_list(state).get(from).cloned() else { return };
                if slot.quantity == 1 {
                    self.transfer(Way::Withdraw, from, slot.item, 1, data, state);
                } else {
                    self.phase = Phase::Ask { way: Way::Withdraw, from, item: slot.item, n: 1, max: slot.quantity };
                }
            }
            Phase::Deposit(_) => {
                let list = Self::bag_list(state);
                if row >= list.len() {
                    self.phase = Phase::Storage(1);
                    return;
                }
                let slot = list[row].clone();
                if slot.quantity == 1 {
                    self.transfer(Way::Deposit, row, slot.item, 1, data, state);
                } else {
                    self.phase = Phase::Ask { way: Way::Deposit, from: row, item: slot.item, n: 1, max: slot.quantity };
                }
            }
            Phase::Mailbox(_) => {
                let len = Self::pc_mails(state).len();
                self.phase = if row < len { Phase::MailMenu(row) } else { Phase::Top };
            }
            Phase::MailMenu(i) => {
                self.phase = match row {
                    0 => Phase::MailRead(i),
                    1 => Phase::MailMove(i),
                    // Task_PlayerPcGiveMailToMon: no Pokemon, no one to give it to.
                    2 if state.party.is_empty() => Phase::Message("There is no\nPOK\u{e9}MON.".into(), Next::Mailbox(i)),
                    2 => Phase::MailGive(i),
                    _ => Phase::Mailbox(i),
                };
            }
            Phase::MailMove(i) => {
                if row != 0 {
                    self.phase = Phase::Mailbox(i);
                    return;
                }
                // Task_TryPutMailInBag_DestroyMsgIfSuccessful: the item goes into the BAG and the message is erased.
                let Some(slot) = Self::pc_mails(state).get(i).copied() else { return };
                let item = crate::mail::at(state, slot).item_id;
                let added = {
                    let State { bag, events, .. } = &mut *state;
                    bag.add(data, events, item, 1)
                };
                if !added {
                    self.phase = Phase::Message(crate::mail::BAG_FULL_LINE.into(), Next::Mailbox(i));
                    return;
                }
                crate::mail::clear(state, slot);
                crate::mail::pc_mail_compaction(state);
                let left = Self::pc_mails(state).len();
                self.phase = Phase::Message(crate::mail::RETURNED_TO_BAG_LINE.into(), Next::Mailbox(i.saturating_sub(1).min(left)));
            }
            _ => {}
        }
    }

    /// A read line is done with.
    pub fn ack(&mut self, state: &State) {
        if let Phase::Message(_, next) = self.phase.clone() {
            self.phase = match next {
                Next::Top => Phase::Top,
                Next::Storage(c) => Phase::Storage(c),
                Next::Withdraw(c) => Phase::Withdraw(c.min(Self::pc_list(state).len())),
                Next::Deposit(c) => Phase::Deposit(c.min(Self::bag_list(state).len())),
                Next::Mailbox(c) => Phase::Mailbox(c.min(Self::pc_mails(state).len())),
            };
        }
    }

    /// A press while the quantity is asked: AdjustQuantityAccordingToDPadInput (menu_helpers.c 169-240); A takes it, B goes back.
    pub fn ask_press(&mut self, press: Press, data: &Data, state: &mut State) {
        let Phase::Ask { way, from, item, n, max } = self.phase.clone() else { return };
        let n = match press {
            Press::Up => if n + 1 > max { 1 } else { n + 1 },
            Press::Down => if n <= 1 { max } else { n - 1 },
            Press::Right => (n + 10).min(max),
            Press::Left => if n <= 10 { 1 } else { n - 10 },
            Press::A => return self.transfer(way, from, item, n, data, state),
            Press::B => {
                self.phase = match way {
                    Way::Withdraw => Phase::WithdrawMenu { from },
                    Way::Deposit => Phase::Deposit(from),
                };
                return;
            }
        };
        self.phase = Phase::Ask { way, from, item, n, max };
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
                    let (id, words) = crate::quest_log_uses::pc_item(false, item);
                    state.quest_events.push((id, words.to_vec()));
                    Phase::Message(format!("Withdrew {n}\n{name}(s)."), Next::Withdraw(from))
                } else {
                    Phase::Message("There is no more\nroom in the BAG.".into(), Next::Withdraw(from))
                }
            }
            Way::Deposit => {
                if state.pc_add(item, n) {
                    state.bag.remove(data, item, n);
                    let (id, words) = crate::quest_log_uses::pc_item(true, item);
                    state.quest_events.push((id, words.to_vec()));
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
    use Press::{Down, Up};

    fn potions(state: &State, data: &CoreData) -> (u16, u16) {
        let id = data.ids["ITEM_POTION"];
        let held = |slots: &[Slot]| slots.iter().filter(|s| s.item == id).map(|s| s.quantity).sum::<u16>();
        (held(&state.bag.pockets[0]), held(&state.pc_items))
    }
    fn answer(flow: &mut Flow, row: u16, data: &CoreData, state: &mut State) {
        flow.answer(row, data, state);
    }

    /// What goes between the BAG and the PC is told to the quest log: the item stored, the item withdrawn.
    #[test]
    fn what_is_stored_and_withdrawn_is_queued_for_the_quest_log() {
        let data = CoreData::source();
        let mut state = State::new(&data, 42, 1234);
        state.pc_items = vec![Slot::default(); crate::core::PC_ITEMS_COUNT];
        let potion = data.ids["ITEM_POTION"];
        let State { bag, events, .. } = &mut state;
        assert!(bag.add(&data, events, potion, 5));
        let mut flow = Flow::new(true);
        flow.transfer(Way::Deposit, 0, potion, 2, &data, &mut state);
        flow.transfer(Way::Withdraw, 0, potion, 1, &data, &mut state);
        use crate::quest_log::ev::{DEPOSITED_ITEM_PC, WITHDREW_ITEM_PC};
        assert_eq!(state.quest_events, vec![(DEPOSITED_ITEM_PC, vec![potion]), (WITHDREW_ITEM_PC, vec![potion])]);
    }

    /// The quantity question is printed at once (item_pc.c 960; the deposit's is item_menu.c 1314) and its amount is apart (item_pc.c 964, 973; item_menu.c 1318): the phases that print at once, and what each
    /// shows of the amount.
    #[test]
    fn the_quantity_question_is_printed_at_once_and_its_amount_is_apart() {
        let data = CoreData::source();
        let mut state = State::new(&data, 42, 1234);
        state.pc_items = vec![Slot::default(); crate::core::PC_ITEMS_COUNT];
        let State { bag, events, .. } = &mut state;
        assert!(bag.add(&data, events, data.ids["ITEM_POTION"], 5));
        let mut flow = Flow::new(true);
        for row in [0, 1, 0] {
            answer(&mut flow, row, &data, &mut state);
        }
        assert!(matches!(flow.phase, Phase::Ask { n: 1, way: Way::Deposit, .. }), "{:?}", flow.phase);
        let Out::Ask { question, n } = flow.out(&data, &state) else { panic!("the quantity is asked") };
        assert_eq!(format!("{question}{}", amount_text(n)), "Deposit how many\nPOTION(s)?  \u{d7}001");
        assert_eq!((flow.phase.amount(), flow.phase.prints_at_once()), (Some(1), true));
        flow.ask_press(Up, &data, &mut state);
        assert_eq!(flow.phase.amount(), Some(2), "an arrow changes the amount alone");
        // Every phase, as the game prints it: only the quantity question, the lists' lines and the withdraw lines are at once.
        let at = |phase: Phase| (phase.prints_at_once(), phase.amount());
        assert_eq!(at(Phase::Top), (false, None));
        assert_eq!(at(Phase::Message("x".into(), Next::Deposit(0))), (false, None));
        assert_eq!(at(Phase::Message("x".into(), Next::Withdraw(0))), (true, None));
        assert_eq!(at(Phase::Storage(0)), (true, None));
        assert_eq!(at(Phase::Withdraw(0)), (true, None));
        assert_eq!(at(Phase::WithdrawMenu { from: 0 }), (true, None));
        assert_eq!(at(Phase::Ask { way: Way::Withdraw, from: 0, item: 1, n: 7, max: 9 }), (true, Some(7)));
        assert_eq!(at(Phase::Deposit(0)), (true, None));
        assert_eq!(at(Phase::Done), (false, None));
    }

    /// The quantity prompt and the PC's lists, FireRed's way: from the BAG, two of five POTIONs are deposited (up once, A); the lines
    /// are FireRed's; with the PC full or the BAG full a line says so and nothing moves; and only the ITEMS pocket is offered.
    #[test]
    fn two_of_five_are_deposited_with_the_count_prompt_and_a_full_store_refuses() {
        let data = CoreData::source();
        assert_eq!(crate::core::ITEM_POTION_ID, data.ids["ITEM_POTION"], "the starting POTION is ITEM_POTION");
        let mut state = State::new(&data, 42, 1234);
        state.pc_items = vec![Slot::default(); crate::core::PC_ITEMS_COUNT];
        let State { bag, events, .. } = &mut state;
        assert!(bag.add(&data, events, data.ids["ITEM_POTION"], 5));
        // A key item and a ball are in the BAG too: the deposit list shows neither (pocket switching is off in FireRed's PC).
        assert!(bag.add(&data, events, data.ids["ITEM_POKE_BALL"], 3));
        assert!(bag.add(&data, events, data.ids["ITEM_BICYCLE"], 1));
        assert_eq!(Flow::bag_list(&state).len(), 1, "only the ITEMS pocket");
        let mut flow = Flow::new(true);
        for row in [0, 1] {
            answer(&mut flow, row, &data, &mut state);
        }
        assert_eq!(flow.phase, Phase::Deposit(0));
        answer(&mut flow, 0, &data, &mut state);
        assert!(matches!(flow.phase, Phase::Ask { n: 1, max: 5, way: Way::Deposit, .. }), "{:?}", flow.phase);
        assert!(matches!(flow.out(&data, &state), Out::Ask { ref question, n: 1 } if question == "Deposit how many\nPOTION(s)?"));
        flow.ask_press(Up, &data, &mut state);
        flow.ask_press(Press::A, &data, &mut state);
        assert_eq!(flow.phase, Phase::Message("Deposited 2\nPOTION(s).".into(), Next::Deposit(0)));
        assert_eq!(potions(&state, &data), (3, 2));
        // The ask wraps: down from 1 is the most, up from the most is 1; ten at a time, clamped.
        let mut ask = Flow { bedroom: true, phase: Phase::Ask { way: Way::Deposit, from: 0, item: data.ids["ITEM_POTION"], n: 1, max: 25 } };
        for (p, n) in [(Down, 25), (Up, 1), (Press::Right, 11), (Press::Right, 21), (Press::Right, 25), (Press::Left, 15)] {
            ask.ask_press(p, &data, &mut state);
            assert!(matches!(ask.phase, Phase::Ask { n: m, .. } if m == n), "{p:?} -> {n}: {:?}", ask.phase);
        }
        // A full PC refuses (FireRed's line), the BAG is unchanged.
        let mut full = state.clone();
        for (i, s) in full.pc_items.iter_mut().enumerate() {
            *s = Slot { item: 20 + i as u16, quantity: 1 };
        }
        let mut flow = Flow { bedroom: true, phase: Phase::Deposit(0) };
        answer(&mut flow, 0, &data, &mut full);
        flow.ask_press(Press::A, &data, &mut full);
        assert_eq!(flow.phase, Phase::Message("There's no room to\nstore items.".into(), Next::Deposit(0)));
        assert_eq!(potions(&full, &data).0, 3);
        // A full BAG refuses a withdrawal.
        let mut crowded = State::new(&data, 42, 1234);
        let fillers: Vec<u16> = data.items.keys().copied().filter(|&i| i != 0 && data.pocket(i) == Some(0) && i != data.ids["ITEM_POTION"]).take(crowded.bag.pockets[0].len()).collect();
        for (slot, item) in crowded.bag.pockets[0].iter_mut().zip(fillers) {
            *slot = Slot { item, quantity: 1 };
        }
        let mut flow = Flow { bedroom: true, phase: Phase::WithdrawMenu { from: 0 } };
        answer(&mut flow, 0, &data, &mut crowded);
        assert_eq!(flow.phase, Phase::Message("There is no more\nroom in the BAG.".into(), Next::Withdraw(0)));
        assert_eq!(crowded.pc_count(), 1, "the POTION stays in the PC");
        assert!(flow.phase.prints_at_once(), "the no-room line is printed at once (item_pc.c 910)");
        // A withdrawal that works (the one POTION a new game's PC holds, taken at once): the 'Withdrew' line is printed at once too (904).
        let mut fresh = State::new(&data, 42, 1234);
        let mut flow = Flow { bedroom: true, phase: Phase::WithdrawMenu { from: 0 } };
        answer(&mut flow, 0, &data, &mut fresh);
        assert!(matches!(flow.phase, Phase::Message(ref t, Next::Withdraw(_)) if t.starts_with("Withdrew")), "{:?}", flow.phase);
        assert!(flow.phase.prints_at_once(), "the Withdrew line is printed at once (item_pc.c 904)");
    }

    /// The rules through FireRed's own script, headless: A on the bedroom's PC runs the script, the storage's WITHDRAW takes the
    /// POTION the PC starts with (in the BAG, gone from the PC), TURN OFF runs the bedroom's shut-down script. Then saved and loaded,
    /// and a save from before the storage worked (no list in it) loads with the POTION in the PC. (The proof from the player's keys,
    /// in the running game, is pc_smoke.rs.)
    #[test]
    fn the_bedroom_pc_gives_its_potion_and_the_game_saves_it() {
        let (field, data) = (Field::source(), CoreData::source());
        let mut state = State::new(&data, 42, 1234);
        assert_eq!(potions(&state, &data), (0, 1), "a new game's PC holds one POTION");
        let mut vm = Vm::start(&field, "PalletTown_PlayersHouse_2F_EventScript_PC").unwrap();
        let mut log = Vec::new();
        'script: loop {
            match vm.run(&field, &data, &mut state, 64).unwrap() {
                Step::End => break,
                Step::Budget => {}
                Step::Host(Host::Special { name, destination }) => {
                    log.push(name.clone());
                    if name == "BedroomPC" {
                        let mut f = Flow::new(true);
                        // ITEM STORAGE, WITHDRAW ITEM, the POTION, WITHDRAW (one: at once), the line read, CANCEL, CANCEL, TURN OFF.
                        for (i, step) in [Some(0), Some(0), Some(0), Some(0), None, Some(1), Some(2), Some(2)].into_iter().enumerate() {
                            match step {
                                Some(row) => f.answer(row, &data, &mut state),
                                None => f.ack(&state),
                            }
                            let _ = i;
                        }
                        assert!(f.done());
                        vm = Vm::start(&field, "EventScript_PalletTown_PlayersHouse_2F_ShutDownPC").unwrap();
                        continue 'script;
                    }
                    if let Some(d) = destination {
                        state.events.var_set(d, 0).unwrap();
                    }
                }
                Step::Host(_) => {}
            }
        }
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

    /// The item lists scroll as FireRed's list menus do (the field's list part): the cursor starts where it was, never goes round.
    #[test]
    fn an_item_list_scrolls_and_starts_on_its_row() {
        use crate::choice_list::{ChoiceList, Outcome, Press as P};
        let rows: Vec<Row> = (0..10).map(|i| Row { left: format!("ITEM{i}"), right: format!("x{i}") }).collect();
        let mut list = ChoiceList::scrolling(rows, 9, Some(9), SHOWN, (7, 1));
        assert_eq!((list.cursor(), list.window()), (9, (3, 7)), "row 9 is the last of seven shown");
        assert_eq!(list.arrows(), (true, false));
        assert_eq!(list.press(P::Down, false), Outcome::Nothing);
        assert_eq!(list.cursor(), 9, "it never goes round");
        list.press(P::Up, false);
        assert_eq!(list.cursor(), 8);
        assert_eq!(list.press(P::Confirm, false), Outcome::Answer { value: 8, closes: true });
        assert_eq!(ChoiceList::scrolling(vec![Row::default(); 3], 0, None, SHOWN, (7, 1)).window(), (0, 3), "a short list shows all its rows");
    }

    /// The top menu and the storage menu as FireRed has them: the mailbox answers with no mail and comes back to the menu; with nothing
    /// in the PC, WITHDRAW says so and stays; B (CANCEL's row) goes back; a slot with no count is not a row.
    #[test]
    fn the_menus_answer_as_firered_does() {
        let data = CoreData::source();
        let mut state = State::new(&data, 42, 1234);
        state.pc_items = vec![Slot::default(); crate::core::PC_ITEMS_COUNT];
        state.pc_items[3] = Slot { item: data.ids["ITEM_POTION"], quantity: 0 };
        assert_eq!(state.pc_count(), 0, "an item with no count is not held");
        let mut f = Flow::new(false);
        answer(&mut f, 1, &data, &mut state);
        assert_eq!(f.phase, Phase::Message("There's no MAIL here.".into(), Next::Top));
        f.ack(&state);
        assert_eq!(f.phase, Phase::Top);
        answer(&mut f, 0, &data, &mut state);
        let Out::List(l) = f.out(&data, &state) else { panic!("a list") };
        assert_eq!(l.lines[0], "Take out items from the PC.");
        answer(&mut f, 0, &data, &mut state);
        assert_eq!(f.phase, Phase::Message("There are no items.".into(), Next::Storage(0)));
        f.ack(&state);
        answer(&mut f, 2, &data, &mut state);
        assert_eq!(f.phase, Phase::Top);
        answer(&mut f, 2, &data, &mut state);
        assert!(f.done(), "TURN OFF (and B) ends it");
    }

    /// item_pc.c prints 'Withdrew' and 'no more room in the BAG' at speed 0 (904, 910): `instant`; the deposit lines and the rest go at
    /// TEXT SPEED. The quantity box prints three digits (961).
    #[test]
    fn the_withdraw_lines_print_at_once_and_the_amount_has_three_digits() {
        let mut flow = Flow { bedroom: true, phase: Phase::Message("Withdrew 2\nPOTION(s).".into(), Next::Withdraw(0)) };
        assert!(flow.phase.prints_at_once());
        flow.phase = Phase::Message("There is no more\nroom in the BAG.".into(), Next::Withdraw(0));
        assert!(flow.phase.prints_at_once());
        flow.phase = Phase::Message("Deposited 2\nPOTION(s).".into(), Next::Deposit(0));
        assert!(!flow.phase.prints_at_once(), "the deposit line goes at TEXT SPEED");
        flow.phase = Phase::Message("There's no MAIL here.".into(), Next::Top);
        assert!(!flow.phase.prints_at_once());
        assert_eq!(Flow::ask_text("Withdraw how many\nPOTION(s)?", 7), "Withdraw how many\nPOTION(s)?  \u{d7}007");
        assert_eq!(Flow::ask_text("Q", 123), "Q  \u{d7}123");
    }

    /// The MAILBOX (player_pc.c 227-253, 453-720): no mail says so; a list of the writers' names with CANCEL; a mail picked asks what to do
    /// with it (READ, MOVE TO BAG, GIVE, EXIT); MOVE TO BAG asks, then puts the item in the BAG and erases the message; READ and GIVE are the
    /// host's to do and come back to the list.
    #[test]
    fn the_mailbox_lists_reads_gives_and_returns_mail_to_the_bag() {
        let data = CoreData::source();
        let mut state = State::new(&data, 42, 1234);
        state.player_name = Some("RED".into());
        let mut rng = crate::core::Rng { state: 9, calls: 0 };
        state.party = vec![crate::core::Pokemon::create(&data, &mut rng, data.ids["SPECIES_CHARMANDER"], 8, 15, Some(0x2222), crate::core::OtId::Player, 1).unwrap()];
        let mut flow = Flow::new(true);
        answer(&mut flow, 1, &data, &mut state);
        assert_eq!(flow.phase, Phase::Message("There's no MAIL here.".into(), Next::Top));
        flow.ack(&state);
        // two mails in the MAILBOX, the first from "BLUE"
        let item = data.ids["ITEM_RETRO_MAIL"];
        for (n, name) in ["BLUE", "GARY"].iter().enumerate() {
            crate::mail::give_mail_to_mon(&data, &mut state, 0, item).unwrap();
            state.mails[0].player_name = (*name).into();
            state.mails[0].words[0] = n as u16;
            crate::mail::take_mail_from_mon2(&mut state, 0).unwrap();
        }
        answer(&mut flow, 1, &data, &mut state);
        assert_eq!(flow.phase, Phase::Mailbox(0));
        let Out::List(l) = flow.out(&data, &state) else { panic!("a list") };
        assert_eq!(l.rows.iter().map(|r| r.left.as_str()).collect::<Vec<_>>(), ["BLUE", "GARY", "CANCEL"]);
        // GARY: the question and the four rows
        answer(&mut flow, 1, &data, &mut state);
        let Out::List(l) = flow.out(&data, &state) else { panic!("a list") };
        assert_eq!((l.rows.iter().map(|r| r.left.as_str()).collect::<Vec<_>>(), l.lines[0].as_str()), (vec!["READ", "MOVE TO BAG", "GIVE", "EXIT"], "What would you like to do with\nGARY's MAIL?"));
        // READ: the host shows the card of mailbox slot 7, then the list is back
        answer(&mut flow, 0, &data, &mut state);
        assert!(matches!(flow.out(&data, &state), Out::ReadMail(7)));
        flow.read_done();
        assert_eq!(flow.phase, Phase::Mailbox(1));
        // EXIT goes back to the list; GIVE with the party goes to the host and back with the mail still there when nobody got it
        answer(&mut flow, 1, &data, &mut state);
        answer(&mut flow, 3, &data, &mut state);
        assert_eq!(flow.phase, Phase::Mailbox(1));
        answer(&mut flow, 1, &data, &mut state);
        answer(&mut flow, 2, &data, &mut state);
        assert!(matches!(flow.out(&data, &state), Out::GiveMail(7)));
        flow.give_done(&mut state);
        assert_eq!(flow.phase, Phase::Mailbox(1));
        // MOVE TO BAG: NO keeps it; YES erases the message and the item is in the BAG
        answer(&mut flow, 1, &data, &mut state);
        answer(&mut flow, 1, &data, &mut state);
        assert_eq!(flow.phase, Phase::MailMove(1));
        answer(&mut flow, 1, &data, &mut state);
        assert_eq!((flow.phase.clone(), crate::mail::count_pc_mail(&state)), (Phase::Mailbox(1), 2));
        answer(&mut flow, 1, &data, &mut state);
        answer(&mut flow, 1, &data, &mut state);
        answer(&mut flow, 0, &data, &mut state);
        assert_eq!(flow.phase, Phase::Message(crate::mail::RETURNED_TO_BAG_LINE.into(), Next::Mailbox(0)));
        assert_eq!((state.bag.has(&data, item, 1), crate::mail::count_pc_mail(&state), crate::mail::at(&state, 7).item_id), (true, 1, 0));
        flow.ack(&state);
        assert_eq!(flow.phase, Phase::Mailbox(0));
        let Out::List(l) = flow.out(&data, &state) else { panic!("a list") };
        assert_eq!(l.rows.iter().map(|r| r.left.as_str()).collect::<Vec<_>>(), ["BLUE", "CANCEL"]);
        // CANCEL goes back to the PC's top menu
        answer(&mut flow, 1, &data, &mut state);
        assert_eq!(flow.phase, Phase::Top);
    }
}

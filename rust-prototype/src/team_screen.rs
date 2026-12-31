//! The POKéMON screen (menu look step L3, BL-2978; designs BL-2961 section 5 and BL-2871 5.1; team design
//! BL-2861 4.3, 15 and 16; decisions D-40, D-13). The six cards on the left, the highlighted Pokemon's panel
//! on the right with SUMMARY and ITEM. A on a card opens those actions; SELECT picks the
//! card up and A on another swaps the two (the order decides who fights first, D-39). Summary shows three
//! pages (Info, Skills, Moves): LB and RB (Q and E) and left and right turn them, up and down step to the team's
//! previous and next Pokemon (on Moves, to the other moves); A on Moves, with MOVE MEMORY on, opens REMEMBER A MOVE,
//! FORGET A MOVE and CANCEL (0.10.5, D-454). On the other screens LB and RB (Q and E) step to the next Pokemon. NICKNAME has its own button (RT, F on the keyboard) on the list and opens the name entry (name_entry.rs). From the start menu's POKéMON;
//! X on a controller or T on the keyboard opens it straight into party order, where A picks a card up at
//! once (D-40). Only where you can walk; the world stands still while it is open. B goes back a step (puts a
//! picked-up card back, leaves the actions or the summary, or closes); Esc closes. Drawn by pokemon_screen.rs.
use super::name_entry::{self, Entry};
use super::{Preferences, Simulation, battle_screen, field_screen, persistence};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use firered_native_prototype::list_move::{Shape, Wrap, YES_NO, answer};
use firered_native_prototype::core::Pokemon;

/// A button of the panel (the row, the ITEM menu, the HM list) as a mouse target: its place in that list.
#[derive(Component, Clone, Copy)]
pub(super) struct Hit(pub usize);

/// The actions of the panel, in FireRed's order. There is no CANCEL (B goes back) and no NICKNAME (its own button, NICKNAME_KEY).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Summary,
    /// ITEM: its small menu GIVE, TAKE, CANCEL (party_menu.c CursorCB_Item).
    Item,
    /// MAIL (party_menu.c SetPartyMonFieldSelectionActions, CURSOR_OPTION_MAIL): ITEM's place on a Pokemon that holds a MAIL; its small
    /// menu is READ, TAKE, CANCEL (`MAIL_MENU`).
    Mail,
    /// RIDE (R6): in the list of a Pokemon that may carry him here, before CANCEL; GET OFF in its place while he rides that one.
    Ride,
    GetOff,
    /// FOLLOW (FP-1): this Pokemon walks behind the player; WALK ALONE in its place on the one that does. Offered under the rules that have
    /// a follower (Rules::following_pokemon), after ITEM.
    Follow,
    WalkAlone,
    /// A field move the Pokemon knows (field_move.rs): its number in FIELD_MOVES. Not a button of the row since D-588: they are the HM menu's rows.
    Field(usize),
    /// HM (D-588, owner 12-07): one button after SUMMARY on a Pokemon with a usable field move; A opens `Mode::HmMenu`, the list of them.
    Hm,
}
pub(super) const ACTIONS: [Action; 2] = [Action::Summary, Action::Item];
/// NICKNAME's own key on the list (RT on a controller, keys_for): it opens the name entry for the highlighted Pokemon.
pub(super) const NICKNAME_KEY: KeyCode = KeyCode::KeyF;
/// SELECT of the game (the key item's key in the field, View on a controller): on the party's cards it picks the highlighted Pokemon up to
/// switch it with another (FireRed's party menu: SELECT starts the swap); A on another card puts it there, B puts it back. On the MOVES
/// page it picks a move up to switch it with another (pokemon_summary_screen.c SwapMonMoveSlots), the same gesture.
pub(super) const SELECT_KEY: KeyCode = KeyCode::KeyN;
/// The same with RIDE, for a Pokemon that may carry RED here (ride_field::may_ride), and with GET OFF while he rides it.
pub(super) const ACTIONS_RIDE: [Action; 3] = [Action::Summary, Action::Item, Action::Ride];
pub(super) const ACTIONS_GET_OFF: [Action; 3] = [Action::Summary, Action::Item, Action::GetOff];
/// The ITEM menu's choices, in order (party_menu.c sItemMenuActions).
pub(super) const ITEM_MENU: [&str; 3] = ["GIVE", "TAKE", "CANCEL"];
/// The MAIL menu's choices (party_menu.c sPartyMenuActions ACTIONS_MAIL: READ, TAKE MAIL, CANCEL).
pub(super) const MAIL_MENU: [&str; 3] = ["READ", "TAKE", "CANCEL"];
/// The actions of the highlighted Pokemon's panel.
pub(super) fn actions(entry: super::ride_field::Entry) -> &'static [Action] {
    match entry {
        super::ride_field::Entry::None => &ACTIONS,
        super::ride_field::Entry::Ride => &ACTIONS_RIDE,
        super::ride_field::Entry::GetOff => &ACTIONS_GET_OFF,
    }
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Summary => "SUMMARY",
            Action::Item => "ITEM",
            Action::Mail => "MAIL",
            Action::Ride => "RIDE",
            Action::GetOff => "GET OFF",
            Action::Follow => "FOLLOW",
            Action::WalkAlone => "WALK ALONE",
            Action::Field(k) => firered_native_prototype::field_move::FIELD_MOVES[k].1,
            // The button of the moves usable outside battle (Dig, a TM move, is one): FIELD. "HM" names the item only (owner 12-10, row party-menu-hm-button-is-field).
            Action::Hm => "FIELD",
        }
    }
}

/// The Summary's pages (FireRed's POKéMON INFO, POKéMON SKILLS, KNOWN MOVES).
pub(super) const PAGES: [&str; 3] = ["INFO", "SKILLS", "MOVES"];

/// The small menu on the MOVES page, in order (SU-3).
pub(super) const MOVES_MENU: [&str; 3] = ["REMEMBER A MOVE", "FORGET A MOVE", "CANCEL"];

#[derive(Clone, Debug, PartialEq, Default)]
pub(super) enum Mode {
    /// The cards: A opens the actions (FireRed's order: SUMMARY, SWITCH, NICKNAME, ... CANCEL), also when opened by X / T.
    #[default]
    List,
    /// The panel's actions, with the highlighted one.
    Actions(usize),
    /// ITEM's small menu (`ITEM_MENU`), with the highlighted row.
    ItemMenu(usize),
    /// MAIL's small menu (`MAIL_MENU`), with the highlighted row.
    MailMenu(usize),
    /// "Send the removed MAIL to your PC?" (YES highlighted when true).
    MailSend(bool),
    /// "If the MAIL is removed, the message will be lost. Okay?" (YES highlighted when true).
    MailLose(bool),
    /// The Easy Chat screen is up to write the mail just given (`Team::mail_job`): the screen waits under it.
    MailWriting,
    /// HM's small list (D-588): the highlighted Pokemon's usable field moves (`Team::hm_moves`), with the highlighted row.
    HmMenu(usize),
    /// "{mon} is already holding one {item}. Would you like to switch the two items?" (YES highlighted when true).
    SwitchAsk(bool),
    /// The Summary on a page.
    Summary(usize),
    /// The name entry for the highlighted Pokemon.
    Name(Entry),
    /// MOVE MEMORY's small menu (SU-3), A on the MOVES page with the rule on: REMEMBER A MOVE, FORGET A MOVE, CANCEL
    /// (`MOVES_MENU`), with the highlighted row.
    MovesMenu(usize),
    /// FORGET A MOVE (SU-4): "Which move should be forgotten?", with the highlighted move (its place among the known moves).
    Forget(usize),
    /// "Hm! X's Y? That move should be forgotten?" for that move (YES highlighted when true).
    ForgetAsk(usize, bool),
    /// REMEMBER A MOVE (BL-3012), from the small menu: the list, with the highlighted row.
    Remember(usize),
    /// "Forget which move?" for the move chosen there, with the highlighted slot.
    RememberForget(u16, usize),
    /// A script's `special ChoosePartyMon` (party_menu_specials.c 14, PARTY_ACTION_CHOOSE_AND_CLOSE): "Choose a POKéMON."; A on a
    /// card answers at once with no card menu, B cancels (`Effect::Chosen`, `Effect::Cancelled`).
    Choose,
    /// An item from the BAG waits for a Pokemon: "Use on which POKéMON?" (item_flow.rs, 0.10.0 S-7).
    UseItem,
    /// The same item asks which move ("Restore which move?", "Boost PP of which?"), with the highlighted slot.
    UseMove(usize),
    /// "Forget which move?" for this move, a level-up (a RARE CANDY) or a TM waiting to be learned.
    Teach(u16, usize),
    /// A TM or HM with four moves to forget: "Should a move be deleted and replaced with X?" (YES highlighted when true).
    TeachAsk(bool),
    /// "Stop trying to teach X?" (YES highlighted when true).
    TeachStop(bool),
}

/// A mail being written (party_menu.c CB2_WriteMailToGiveMon and its returns): the Pokemon that holds it (its party slot), the MAIL item, the
/// item it held before (back in the BAG until the mail is written) and the Easy Chat screen that writes it.
pub(super) struct MailJob {
    pub mon: usize,
    pub item: u16,
    pub old: Option<u16>,
    pub flow: firered_native_prototype::easy_chat_flow::Flow,
}

#[derive(Resource, Default)]
pub(super) struct Team {
    pub open: bool,
    pub cursor: usize,
    /// SWITCH (or party order): the card picked up.
    pub picked: Option<usize>,
    pub mode: Mode,
    /// The choices of the highlighted Pokemon's card, set each frame by `controls` (SUMMARY, its field moves, SWITCH, NICKNAME,
    /// CANCEL); empty until then, which reads as `ACTIONS`.
    pub actions: Vec<Action>,
    /// The field moves (their numbers in FIELD_MOVES) of the highlighted Pokemon's HM menu, set each frame with `actions`.
    pub hm_moves: Vec<usize>,
    /// The highlighted move on the Summary's MOVES page (SU-2): its numbers and line show under the four.
    pub move_cursor: usize,
    /// SELECT on the MOVES page picked this move (a place in the list of known moves) up to be switched with another (SwapMonMoveSlots).
    pub swapping: Option<usize>,
    /// The mail being written on the Easy Chat screen (item_flow.rs `start_mail_write`): who holds it, what it is and what to put back.
    pub mail_job: Option<MailJob>,
    /// The mail flow of the card's MAIL menu is TAKE (the screen is the item flow's, with the mail's item): the questions of party_menu.c
    /// CursorCB_TakeMail.
    pub mail_take: bool,
    /// The keys of the Easy Chat screen that writes a mail, as the field keeps them for its own (`easy_chat_pad`, `easy_chat_time`, `easy_chat_taps`).
    pub mail_pad: firered_native_prototype::joypad::Joypad,
    pub mail_time: f64,
    pub mail_taps: u16,
    /// The POKéMON screen is the MAILBOX's chooser (player_pc.c Task_PlayerPcGiveMailToMon, PARTY_ACTION_GIVE_MAILBOX_MAIL): the slot of the mail
    /// in `State::mails` that the Pokemon chosen is given.
    pub pc_mail: Option<usize>,
    /// READ on a card: the party slot whose mail is read (the card of the mail is shown over the screen until A or B).
    pub read_mail: Option<usize>,
    /// Opened by X / T (D-40). A on a card opens its actions as everywhere (the owner, 2026-12-04); only the BOXES key reads it.
    pub order: bool,
    /// Closed this frame: the key that closed it (Esc, B, T) must not also act on the field.
    pub just_closed: bool,
    /// A line in place of the help line until A or B (REMEMBER MOVES: what was learned, or why not).
    pub note: Option<String>,
    /// The item from the BAG being used (the screen is its chooser: item_flow.rs), if any.
    pub item: Option<u16>,
    /// A move tutor's lesson (`special ChooseMonForMoveTutor`): the tutor number (0 MEGA PUNCH ... 14 SUBSTITUTE). The screen is then
    /// the item flow's with `TUTOR_ITEM` as its item: the same chooser, the same "Forget which move?", no item used up.
    pub tutor: Option<usize>,
    /// SOFTBOILED or MILK DRINK chosen on this card (the party slot of the user): the screen is the item flow's chooser with `SOFTBOILED_ITEM`;
    /// a fifth of the user's maximum HP goes to the Pokemon chosen (item_flow.rs `softboiled`).
    pub softboiled: Option<usize>,
    /// The last SOFTBOILED made (item_flow.rs `softboiled`): its number (counts up with each use), the giver's slot and the taker's, and
    /// the HP each had before. The screen's bars play it in FireRed's order (fldeff_softboiled.c 53-60): the giver's runs down with
    /// SE_USE_ITEM, then the taker's runs up with SE_USE_ITEM again, and only then is the line said.
    pub soft_run: Option<(u32, usize, usize, u16, u16)>,
    /// FireRed's Cape Brink tutor (tutor numbers 15 to 17 under FireRed original, party_menu.c 5793-5815): no choice is made; the lesson goes straight
    /// to the lead Pokemon the script named (`gPartyMenu.slotId = gSpecialVar_0x8007`, TryTutorSelectedMon). The screen presses A once for it.
    pub auto_pick: bool,
    /// The lines after the one in `note`, said one by one with A.
    pub pages: std::collections::VecDeque<String>,
    /// Moves waiting on "Forget which move?": (party slot, move).
    pub waiting: std::collections::VecDeque<(usize, u16)>,
    /// A stone that makes a Pokemon evolve: (party slot, the kind); the scene starts when the screen closes.
    pub evolve: Option<(usize, u16)>,
    /// A TM or HM being taught: (party slot, item, move).
    pub teaching: Option<(usize, u16, u16)>,
    /// What the screen goes to when the lines in `note` and `pages` are done (a question after them).
    pub after_note: Option<Mode>,
    /// A script's `special ChangePokemonNickname` opened the screen on the name entry of one Pokemon (FireRed's
    /// naming screen over the field): finishing or leaving closes the screen and the script goes on.
    pub script_name: bool,
    /// The highlighted Pokemon's riding entry (R6): none, RIDE or GET OFF. Set by the controls before each press.
    pub ride_entry: super::ride_field::Entry,
    /// The item flow is GIVING the item (a held item, not a use): A on a card gives it (item_flow::give_begin).
    pub give: bool,
    /// The GIVE began on this screen's ITEM menu (the item came from the BAG's pick): when it is done the party list is back, not the BAG.
    pub from_party: bool,
    /// A script's `special SelectMoveDeleterMove` opened the screen on one Pokemon's moves (PSS_MODE_FORGET_MOVE): A on a move
    /// answers with its slot and closes the screen, B closes it with "none". The Move Deleter's script asks the rest.
    pub deleter: bool,
    /// The slot the Move Deleter's chooser has answered this press (MAX_MON_MOVES for none), for `controls` to put in VAR_0x8005.
    pub deleter_answer: Option<u16>,
    /// A script's Move Reminder (Two Island's Move Maniac): `Choose` while `special ChooseMonForMoveRelearner`'s chooser is up (the answer is the
    /// slot in VAR_0x8004 and how many moves it can remember in VAR_0x8005), `Moves` while `special TeachMoveRelearnerMove`'s list is up.
    pub relearn: Relearn,
    /// The Move Reminder's list has taught a move: the screen closes when its line is read, answering VAR_0x8004 = 1.
    pub relearned: bool,
    /// A move was learned from the Bag: its fanfare (MUS_LEVEL_UP, party_menu.c 4827) plays once the line "learned X!" is on the screen (`ui_cries::learned_fanfare`).
    pub fanfare_pending: bool,
    /// What the Move Reminder's list has answered this press (1 learned, 0 none), for `controls` to put in VAR_0x8004.
    pub relearn_answer: Option<u16>,
    /// The JUDGE is on (JE-1): the SKILLS page shows each stat's word in place of its number. A on SKILLS turns it on and off (once
    /// `judge::unlocked`); any other page, or closing the screen, ends it.
    pub judge: bool,
    /// Opened by the boxes' SUMMARY (boxes_screen.rs): the Summary of a party or a boxed Pokemon, up and down stepping through them,
    /// B back to the boxes. Nothing on it changes the Pokemon (a boxed one is a copy): no MOVE MEMORY, no move switching.
    pub boxed: bool,
    /// A trade's chooser under rules that have the boxes (D-566): X (Y on a pad) opens them to choose a boxed Pokemon.
    pub trade_boxes: bool,
}

/// One press on the open screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Press {
    Up,
    Down,
    Left,
    Right,
    /// A (Space or Enter on the keyboard).
    Confirm,
    /// B (Shift on the keyboard).
    Back,
    /// Esc, or T / X again.
    Close,
    /// LB / RB (Q / E): the previous or next Pokemon.
    Prev,
    Next,
}

firered_native_prototype::directional_press!(Press);

/// The shape of USE-style buttons of the POKéMON screen: SUMMARY, SWITCH, NICKNAME and CANCEL side by side.
pub(super) const ACTIONS_SHAPE: Shape = Shape::Row;

impl Mode {
    /// How the choices of this mode are laid out: drawn (pokemon_screen.rs) and moved from this one value.
    pub(super) fn shape(&self) -> Option<Shape> {
        match self {
            Mode::Actions(_) | Mode::ItemMenu(_) | Mode::MailMenu(_) => Some(ACTIONS_SHAPE),
            Mode::HmMenu(_) => Some(Shape::Column),
            Mode::TeachAsk(_) | Mode::TeachStop(_) | Mode::ForgetAsk(..) | Mode::SwitchAsk(_) | Mode::MailSend(_) | Mode::MailLose(_) => Some(YES_NO),
            Mode::List | Mode::Choose => Some(Shape::Column),
            _ => None,
        }
    }
}

/// The keys of the open screen, in the order they are looked at: the one table of the game's input and of its test.
pub(super) const KEY_PRESSES: [(KeyCode, Press); 16] = [
    (KeyCode::ArrowUp, Press::Up),
    (KeyCode::KeyW, Press::Up),
    (KeyCode::ArrowDown, Press::Down),
    (KeyCode::KeyS, Press::Down),
    (KeyCode::ArrowLeft, Press::Left),
    (KeyCode::KeyA, Press::Left),
    (KeyCode::ArrowRight, Press::Right),
    (KeyCode::KeyD, Press::Right),
    (KeyCode::Space, Press::Confirm),
    (KeyCode::Enter, Press::Confirm),
    (KeyCode::ShiftLeft, Press::Back),
    (KeyCode::Backspace, Press::Back),
    (KeyCode::KeyQ, Press::Prev),
    (KeyCode::KeyE, Press::Next),
    (KeyCode::Escape, Press::Close),
    (KeyCode::KeyT, Press::Close),
];

/// The press a key event this frame gives: what `controls` reads.
pub(super) fn press_of(keys: &ButtonInput<KeyCode>) -> Option<Press> {
    KEY_PRESSES.iter().find(|(key, _)| keys.just_pressed(*key)).map(|(_, press)| *press)
}

impl Team {
    /// The shape of what is on screen to choose from, when the screen is open.
    pub(super) fn shape(&self) -> Option<Shape> {
        self.open.then(|| self.mode.shape()).flatten()
    }
}

/// What a press changed in the team.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Effect {
    None,
    Swap(usize, usize),
    /// A new nickname for the slot: None gives the kind's own name back.
    Rename(usize, Option<String>),
    /// A field move chosen in the card (its number in FIELD_MOVES): `controls` says what the world answers.
    FieldMove(usize),
    /// The script's chooser: A on this card (the screen has closed).
    Chosen(usize),
    /// The script's chooser: B or Esc (the screen has closed).
    Cancelled,
    /// RIDE on this card (the screen has closed).
    Ride(usize),
    /// ITEM, GIVE on this card: the BAG opens to pick the item (the screen has closed).
    GiveFromBag(usize),
    /// ITEM, TAKE on this card.
    Take(usize),
    /// MAIL, READ on this card: the mail's card is shown over the screen.
    ReadMail(usize),
    /// MAIL, TAKE on this card: "Send the removed MAIL to your PC?"
    TakeMail(usize),
    /// FOLLOW or WALK ALONE on this card (FP-1): `controls` says what the world answers.
    Follow(usize),
}

/// Which half of the Move Reminder the screen is (a script's `special ChooseMonForMoveRelearner`, then `TeachMoveRelearnerMove`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Relearn {
    #[default]
    No,
    Choose,
    Moves,
}

/// The Move Reminder's moves for the Pokemon in the highlighted card: its level-up moves it can remember (`learn::relearnable`) for his
/// script's list, MOVE MEMORY's list (`learn::rememberable`) otherwise.
pub fn remember_list(team: &Team, data: &firered_native_prototype::core::Data, m: &firered_native_prototype::core::Pokemon) -> Vec<u16> {
    if team.relearn == Relearn::Moves {
        firered_native_prototype::learn::relearnable(data, m)
    } else {
        firered_native_prototype::learn::rememberable(data, m)
    }
}

/// The Move Reminder's list has answered: VAR_0x8004 is 1 when a move was learned, 0 when the list was left (move_relearner.c).
pub(super) fn answer_relearn(state: &mut firered_native_prototype::core::State, team: &mut Team) {
    if let Some(v) = team.relearn_answer.take() {
        let _ = state.events.var_set(0x8004, v);
    }
}

/// The item a move tutor's lesson stands in for in the item flow (no item has this number).
pub(super) const TUTOR_ITEM: u16 = u16::MAX;
/// The item SOFTBOILED and MILK DRINK stand in for in the item flow: the same chooser ("Use on which POKeMON?"), no item used up.
pub(super) const SOFTBOILED_ITEM: u16 = u16::MAX - 1;

/// What a script's chooser answers when nothing is chosen: SLOT_CANCEL (party_menu.c 87) = PARTY_SIZE + 1, which
/// HandleChooseMonCancel (1252) puts in gSpecialVar_0x8004; the scripts test it with `goto_if_ge VAR_0x8004, PARTY_SIZE`.
pub(super) const CHOOSE_CANCEL: u16 = 7;

/// The script's chooser has ended: FireRed's answer in VAR_0x8004 (HandleChooseMonSelection 1200: the slot;
/// HandleChooseMonCancel 1252: SLOT_CANCEL), for the script that waits.
pub(super) fn answer_choice(state: &mut firered_native_prototype::core::State, effect: &Effect) {
    let slot = match effect {
        Effect::Chosen(slot) => *slot as u16,
        Effect::Cancelled => CHOOSE_CANCEL,
        _ => return,
    };
    let _ = state.events.var_set(0x8004, slot);
}

/// The Move Deleter's chooser has answered (`special SelectMoveDeleterMove`): the slot chosen, or MAX_MON_MOVES for none, in
/// VAR_0x8005 for the script that waits (party_menu_specials.c 44: the summary screen leaves it there).
pub(super) fn answer_deleter(state: &mut firered_native_prototype::core::State, team: &mut Team) {
    if let Some(slot) = team.deleter_answer.take() {
        let _ = state.events.var_set(0x8005, slot);
    }
}

impl Team {
    /// Opens on slot 1: from the start menu with the actions (`order` false), or into party order.
    pub fn begin_softboiled(&mut self, user: usize) {
        self.item = Some(SOFTBOILED_ITEM);
        self.softboiled = Some(user);
        self.mode = Mode::UseItem;
        self.from_party = true;
        self.cursor = user;
        self.note = None;
        self.pages.clear();
        self.waiting.clear();
        self.evolve = None;
    }
    pub fn open_at(&mut self, order: bool) {
        self.open = true;
        self.cursor = 0;
        self.picked = None;
        self.mode = Mode::List;
        self.order = order;
        self.note = None;
        self.give = false;
        self.from_party = false;
        self.deleter = false;
        self.deleter_answer = None;
        self.relearn = Relearn::No;
        self.relearned = false;
        self.relearn_answer = None;
        self.boxed = false;
    }
    /// A script's Move Deleter (`special SelectMoveDeleterMove`, party_menu_specials.c 44): the moves of the Pokemon in `slot`, "Which
    /// move should be forgotten?", the cursor on the first.
    pub fn open_for_deleter(&mut self, slot: usize) {
        self.open_at(false);
        self.cursor = slot;
        self.move_cursor = 0;
        self.mode = Mode::Forget(0);
        self.deleter = true;
    }
    /// A script's Move Reminder chooser (`special ChooseMonForMoveRelearner`, party_menu.c: the same chooser as ChoosePartyMon); the answer is
    /// VAR_0x8004 (the slot, or SLOT_CANCEL) and VAR_0x8005, how many moves the Pokemon can remember.
    pub fn open_for_relearn_choice(&mut self) {
        self.open_for_choice();
        self.relearn = Relearn::Choose;
    }
    /// A script's Move Reminder list (`special TeachMoveRelearnerMove`): the moves the Pokemon in `slot` can remember, the cursor on the first.
    pub fn open_for_relearn(&mut self, slot: usize) {
        self.open_at(false);
        self.cursor = slot;
        self.mode = Mode::Remember(0);
        self.relearn = Relearn::Moves;
    }
    /// A script's naming screen for the team's Pokemon in `slot` (field_specials.c ChangePokemonNickname: the naming
    /// screen opens empty, with the Pokemon's picture; naming_screen.h NAMING_SCREEN_NICKNAME, ten letters).
    pub fn open_for_nickname(&mut self, slot: usize) {
        self.open_at(false);
        self.cursor = slot;
        self.mode = Mode::Name(Entry::new("", name_entry::POKEMON_NAME_MAX));
        self.script_name = true;
    }
    /// A script's chooser (`special ChoosePartyMon`): the cursor on the first card, as InitPartyMenu leaves it.
    pub fn open_for_choice(&mut self) {
        self.open_at(false);
        self.mode = Mode::Choose;
    }
    /// A script's move tutor (`special ChooseMonForMoveTutor`, party_menu.c 5793: PARTY_ACTION_MOVE_TUTOR, "Teach which POKéMON?"):
    /// the item flow's chooser, taught the tutor's move. The script's answer is VAR_RESULT: FALSE until a move is learned.
    pub fn open_for_tutor(&mut self, tutor: usize) {
        self.open_for_item(TUTOR_ITEM);
        self.tutor = Some(tutor);
    }
    /// The Cape Brink tutor under FireRed original: the lesson is taught to the party slot the script named, with no choice.
    pub fn open_for_tutor_slot(&mut self, tutor: usize, slot: usize) {
        self.open_for_tutor(tutor);
        self.cursor = slot;
        self.auto_pick = true;
    }
    /// Opens as the chooser for an item from the BAG ("Use on which POKéMON?").
    pub fn open_for_item(&mut self, item: u16) {
        self.open_at(false);
        self.item = Some(item);
        self.mode = Mode::UseItem;
        self.pages.clear();
        self.waiting.clear();
        self.evolve = None;
    }
    /// FLY's map was left with B (CB2_ReturnToPartyMenuFromFlyMap, region_map.c FreeFlyMap): the party menu again, the cursor on the
    /// Pokemon whose FLY it was.
    pub fn reopen_at(&mut self, slot: usize) {
        self.open_at(false);
        self.cursor = slot;
    }
    fn close(&mut self) {
        self.open = false;
        self.softboiled = None;
        self.picked = None;
        self.mode = Mode::List;
        self.deleter = false;
    }
    /// Applies a press on a team of `len`; `name` is the highlighted Pokemon's shown name (for NICKNAME).
    pub fn press(&mut self, press: Press, len: usize, _name: &str) -> Effect {
        let len = len.max(1);
        let step = |cursor: usize, back: bool| if back { (cursor + len - 1) % len } else { (cursor + 1) % len };
        // A script waits on the chooser: whatever closes it (B, Esc) answers "nothing chosen"; A answers the highlighted card.
        if matches!(self.mode, Mode::Choose) {
            match press {
                Press::Up | Press::Prev => self.cursor = step(self.cursor, true),
                Press::Down | Press::Next => self.cursor = step(self.cursor, false),
                Press::Confirm => {
                    let slot = self.cursor.min(len - 1);
                    self.close();
                    return Effect::Chosen(slot);
                }
                Press::Back | Press::Close => {
                    self.close();
                    return Effect::Cancelled;
                }
                Press::Left | Press::Right => {}
            }
            return Effect::None;
        }
        if press == Press::Close && !matches!(self.mode, Mode::Name(_)) {
            self.close();
            return Effect::None;
        }
        let actions = self.list();
        let shape = self.mode.shape();
        match (&mut self.mode, press) {
            (Mode::Name(_), _) => {}
            (Mode::List, Press::Up | Press::Prev) => self.cursor = step(self.cursor, true),
            (Mode::List, Press::Down | Press::Next) => self.cursor = step(self.cursor, false),
            (Mode::List, Press::Confirm) => match self.picked.take() {
                Some(from) if from != self.cursor => return Effect::Swap(from, self.cursor),
                Some(_) => {}
                None => self.mode = Mode::Actions(0),
            },
            (Mode::List, Press::Back) => {
                if self.picked.take().is_none() {
                    self.close();
                }
            }
            (Mode::List, Press::Left | Press::Right) => {}
            // SUMMARY, SWITCH, ITEM (RIDE) are drawn side by side: left and right move them (BL-3244).
            (Mode::Actions(i), Press::Up | Press::Down | Press::Left | Press::Right) => {
                if let (Some(d), Some(shape)) = (press.dir(), shape) {
                    *i = shape.step(*i, actions.len(), d, Wrap::Stops);
                }
            }
            (Mode::Actions(_), Press::Prev) => self.cursor = step(self.cursor, true),
            (Mode::Actions(_), Press::Next) => self.cursor = step(self.cursor, false),
            (Mode::Actions(i), Press::Confirm) => match actions.get(*i).copied() {
                // A choice that is not in the row (the row changed under the press) goes back to the cards, as CANCEL did.
                None => self.mode = Mode::List,
                Some(Action::Field(k)) => return Effect::FieldMove(k),
                Some(Action::Hm) => self.mode = Mode::HmMenu(0),
                Some(Action::Summary) => {
                    self.mode = Mode::Summary(0);
                    self.move_cursor = 0;
                }
                Some(Action::Item) => self.mode = Mode::ItemMenu(0),
                Some(Action::Mail) => self.mode = Mode::MailMenu(0),
                Some(Action::Ride | Action::GetOff) => {
                    let slot = self.cursor;
                    self.close();
                    return Effect::Ride(slot);
                }
                Some(Action::Follow | Action::WalkAlone) => {
                    self.mode = Mode::List;
                    return Effect::Follow(self.cursor);
                }
            },
            (Mode::Actions(_), Press::Back) => self.mode = Mode::List,
            // ITEM's menu: GIVE, TAKE, CANCEL side by side; B goes back to the actions, on ITEM.
            (Mode::ItemMenu(i), Press::Up | Press::Down | Press::Left | Press::Right) => {
                if let (Some(d), Some(shape)) = (press.dir(), shape) {
                    *i = shape.step(*i, ITEM_MENU.len(), d, Wrap::Stops);
                }
            }
            (Mode::ItemMenu(i), Press::Confirm) => {
                let (choice, slot) = (*i, self.cursor);
                match choice {
                    0 => {
                        self.close();
                        return Effect::GiveFromBag(slot);
                    }
                    1 => {
                        self.mode = Mode::List;
                        return Effect::Take(slot);
                    }
                    _ => self.mode = Mode::Actions(actions.iter().position(|a| *a == Action::Item).unwrap_or(0)),
                }
            }
            (Mode::ItemMenu(_), Press::Back) => self.mode = Mode::Actions(actions.iter().position(|a| *a == Action::Item).unwrap_or(0)),
            (Mode::ItemMenu(_), _) => {}
            // MAIL's menu: READ, TAKE, CANCEL side by side; B goes back to the actions, on MAIL.
            (Mode::MailMenu(i), Press::Up | Press::Down | Press::Left | Press::Right) => {
                if let (Some(d), Some(shape)) = (press.dir(), shape) {
                    *i = shape.step(*i, MAIL_MENU.len(), d, Wrap::Stops);
                }
            }
            (Mode::MailMenu(i), Press::Confirm) => {
                let (choice, slot) = (*i, self.cursor);
                match choice {
                    0 => {
                        self.mode = Mode::List;
                        return Effect::ReadMail(slot);
                    }
                    1 => {
                        self.mode = Mode::List;
                        return Effect::TakeMail(slot);
                    }
                    _ => self.mode = Mode::Actions(actions.iter().position(|a| *a == Action::Mail).unwrap_or(0)),
                }
            }
            (Mode::MailMenu(_), Press::Back) => self.mode = Mode::Actions(actions.iter().position(|a| *a == Action::Mail).unwrap_or(0)),
            (Mode::MailMenu(_), _) => {}
            // HM's list (D-588): a column of the usable field moves; A uses the highlighted one through the one path, B goes back to HM.
            (Mode::HmMenu(i), Press::Up | Press::Down | Press::Left | Press::Right) => {
                if let (Some(d), Some(shape)) = (press.dir(), shape) {
                    *i = shape.step(*i, self.hm_moves.len().max(1), d, Wrap::Stops);
                }
            }
            (Mode::HmMenu(i), Press::Confirm) => {
                let at = actions.iter().position(|a| *a == Action::Hm).unwrap_or(0);
                let chosen = self.hm_moves.get(*i).copied();
                self.mode = Mode::Actions(at);
                if let Some(k) = chosen {
                    return Effect::FieldMove(k);
                }
            }
            (Mode::HmMenu(_), Press::Back) => self.mode = Mode::Actions(actions.iter().position(|a| *a == Action::Hm).unwrap_or(0)),
            (Mode::HmMenu(_), _) => {}
            // SU-1: LB and RB (Q and E) and left and right turn the tabs; up and down go to the team's previous and next
            // Pokemon (on the MOVES page they move the highlighted move instead: `step_move`).
            (Mode::Summary(p), Press::Left | Press::Prev) => *p = (*p + PAGES.len() - 1) % PAGES.len(),
            (Mode::Summary(p), Press::Right | Press::Next) => *p = (*p + 1) % PAGES.len(),
            (Mode::Summary(_), Press::Up) => {
                self.cursor = step(self.cursor, true);
                self.move_cursor = 0;
            }
            (Mode::Summary(_), Press::Down) => {
                self.cursor = step(self.cursor, false);
                self.move_cursor = 0;
            }
            // A on the MOVES page opens the small menu (SU-3; the caller leaves A out when MOVE MEMORY is off).
            (Mode::Summary(2), Press::Confirm) if !self.boxed => self.mode = Mode::MovesMenu(0),
            (Mode::Summary(_), Press::Confirm) => {}
            (Mode::Summary(_), Press::Back) if self.boxed => self.close(),
            (Mode::Summary(_), Press::Back) => self.mode = Mode::Actions(0),
            // The keys of the small menu, REMEMBER A MOVE and FORGET A MOVE need the Pokemon's moves: `menu_press`, `remember_press`.
            (Mode::MovesMenu(_) | Mode::Forget(..) | Mode::ForgetAsk(..) | Mode::Remember(_) | Mode::RememberForget(..), _) => {}
            // An item's chooser has its own keys (item_flow::press).
            (Mode::Choose | Mode::UseItem | Mode::UseMove(_) | Mode::Teach(..) | Mode::TeachAsk(_) | Mode::TeachStop(_) | Mode::SwitchAsk(_) | Mode::MailSend(_) | Mode::MailLose(_) | Mode::MailWriting, _) => {}
            (_, Press::Close) => {}
        }
        Effect::None
    }
    /// The choices of the card: the highlighted Pokemon's own, or the plain four before `controls` has set them.
    pub fn list(&self) -> Vec<Action> {
        if self.actions.is_empty() { actions(self.ride_entry).to_vec() } else { self.actions.clone() }
    }
    /// Up or down on the MOVES page: the highlighted move among the `known` moves, wrapping.
    pub fn step_move(&mut self, known: usize, back: bool) {
        let n = known.max(1);
        self.move_cursor = if back { (self.move_cursor.min(n - 1) + n - 1) % n } else { (self.move_cursor.min(n - 1) + 1) % n };
    }
    /// SELECT on the list: the highlighted card is picked up ("Move to where?"); A on another card swaps the two, B puts it back.
    pub fn pick_up(&mut self) {
        if matches!(self.mode, Mode::List) && self.picked.is_none() {
            self.picked = Some(self.cursor);
        }
    }
    /// NICKNAME (its own button on the list): the name entry opens with the Pokemon's shown name.
    pub fn start_nickname(&mut self, name: &str) {
        self.mode = Mode::Name(Entry::new(name, name_entry::POKEMON_NAME_MAX));
    }
    /// SELECT (or A while a move is picked up) on the MOVES page: the first press picks the highlighted move up, the second puts it where
    /// the cursor is, switching the two with their PP and PP UPs (SwapMonMoveSlots); the same place puts it back. Returns whether the
    /// moves changed.
    pub fn switch_moves(&mut self, m: &mut Pokemon) -> bool {
        let slots = known_slots(m);
        if slots.len() < 2 {
            self.swapping = None;
            return false;
        }
        let here = self.move_cursor.min(slots.len() - 1);
        match self.swapping.take() {
            None => {
                self.swapping = Some(here);
                false
            }
            Some(from) => from != here && from < slots.len() && m.swap_moves(slots[from], slots[here]),
        }
    }
    /// A press on the name entry; finishing renames the highlighted Pokemon and goes back to the list.
    pub fn name_press(&mut self, press: name_entry::Press) -> Effect {
        let Mode::Name(entry) = &mut self.mode else { return Effect::None };
        match entry.press(press) {
            name_entry::Outcome::Open => Effect::None,
            name_entry::Outcome::Cancelled => {
                self.mode = Mode::List;
                self.end_script_name();
                Effect::None
            }
            name_entry::Outcome::Done(name) => {
                self.mode = Mode::List;
                self.end_script_name();
                Effect::Rename(self.cursor, name)
            }
        }
    }
    /// A script's name entry ends: the screen closes and the script goes on.
    fn end_script_name(&mut self) {
        if std::mem::take(&mut self.script_name) {
            self.close();
        }
    }
    /// The Easy Chat screen that writes a mail, as it is drawn (easy_chat_draw.rs), while it is up.
    pub fn mail_view(&self) -> Option<firered_native_prototype::easy_chat_flow::View> {
        self.mail_job.as_ref().map(|j| j.flow.view())
    }
    /// The screen is open, or closed this frame: the field leaves the keys alone. Keys are not reset
    /// here, as the controller layer presses a held button's key again when it goes missing.
    pub fn blocks_field(&self) -> bool {
        self.open || self.just_closed
    }
    /// The name entry is open (the controller's buttons mean other keys there).
    pub fn naming(&self) -> bool {
        self.open && matches!(self.mode, Mode::Name(_))
    }
}

/// ChangeBoxPokemonNickname's start (field_specials.c 1629): the Pokemon at box `b`, place `p` takes the party's place for the naming
/// screen (the party is kept in `lend`, nothing is written while it is). False when that place is empty.
pub(super) fn begin_box_naming(data: &firered_native_prototype::core::Data, state: &mut firered_native_prototype::core::State, lend: &mut Option<(Vec<firered_native_prototype::core::Pokemon>, usize, usize)>, b: usize, p: usize) -> bool {
    let Some(boxed) = state.storage.boxes.get(b).and_then(|bx| bx.get(p)).cloned().flatten() else { return false };
    let Ok(mon) = boxed.into_pokemon(data) else { return false };
    *lend = Some((std::mem::replace(&mut state.party, vec![mon]), b, p));
    true
}

/// The naming screen of a boxed Pokemon closed (ChangeBoxPokemonNickname_CB, SetBoxMonNickAt): the party is back and the boxed
/// Pokemon keeps the name given (or its own name). Returns whether a naming was open.
pub(super) fn end_box_naming(state: &mut firered_native_prototype::core::State, lend: &mut Option<(Vec<firered_native_prototype::core::Pokemon>, usize, usize)>) -> bool {
    let Some((party, b, p)) = lend.take() else { return false };
    let named = std::mem::replace(&mut state.party, party);
    if let (Some(m), Some(Some(boxed))) = (named.first(), state.storage.boxes.get_mut(b).and_then(|bx| bx.get_mut(p))) {
        boxed.nickname = m.nickname.clone();
    }
    true
}

/// The name kept on the team's Pokemon in `slot`: what was typed, or, left empty (or the kind's own name typed back),
/// no nickname, so its own name stays (naming_screen.c: an empty name is the species' name).
pub(super) fn rename(data: &firered_native_prototype::core::Data, state: &mut firered_native_prototype::core::State, slot: usize, name: Option<String>) {
    if let Some(m) = state.party.get_mut(slot) {
        let kind = species_name(data, m.species);
        m.nickname = name.filter(|n| *n != kind);
    }
}

/// A species' name as FireRed's texts say it (gSpeciesNames: "MR. MIME", "NIDORAN" with its sign): the one imported table
/// (`Data::species_label`), read by every screen that shows a kind's name.
pub(super) fn species_name(data: &firered_native_prototype::core::Data, species: u16) -> String {
    data.species_label(species)
}

/// Where the screen may open (D-40): where you can walk. Not in a battle, its fade back, the settings,
/// text, a choice, a script or the start question, nor mid-step; and only with a team.
pub(super) fn can_open(
    p: &Preferences,
    s: &Simulation,
    battle: &battle_screen::Screen,
    returning: bool,
    field: &field_screen::Field,
    session: &persistence::Session,
) -> bool {
    !p.menu
        && !p.title
        && !battle.active
        && !returning
        && !s.game.screen_held
        && field_screen::field_takes_keys(field, &s.game)
        && !s.game.busy()
        && !session.state.party.is_empty()
}

/// The name entry's presses this frame. Typed characters come from the keyboard's own events, so the
/// controller's A (which arrives as Space) types the highlighted key while the keyboard's Space types a
/// space. Backspace or B deletes, Enter or Menu finishes, Esc leaves, PageDown or Y changes the page.
pub(super) fn name_presses(keys: &ButtonInput<KeyCode>, typed: &[KeyboardInput]) -> Vec<name_entry::Press> {
    use name_entry::Press as N;
    let mut out = Vec::new();
    let real: Vec<KeyCode> = typed.iter().filter(|e| e.state.is_pressed()).map(|e| e.key_code).collect();
    for e in typed.iter().filter(|e| e.state.is_pressed()) {
        if let Key::Character(s) = &e.logical_key {
            for c in s.chars() {
                out.push(N::Type(c));
            }
        } else if e.logical_key == Key::Space {
            out.push(N::Type(' '));
        }
    }
    let table = [
        (KeyCode::ArrowUp, N::Up),
        (KeyCode::ArrowDown, N::Down),
        (KeyCode::ArrowLeft, N::Left),
        (KeyCode::ArrowRight, N::Right),
        (KeyCode::Backspace, N::Delete),
        (KeyCode::ShiftLeft, N::Delete),
        (KeyCode::Enter, N::Finish),
        (KeyCode::Escape, N::Cancel),
        (KeyCode::PageDown, N::Page),
        (KeyCode::Space, N::Choose),
    ];
    for (key, press) in table {
        // The keyboard's Space types a space (above); only the controller's Space is A.
        if keys.just_pressed(key) && !(key == KeyCode::Space && real.contains(&KeyCode::Space)) {
            out.push(press);
        }
    }
    // The controller's Y (the rival-battle key) and LB / RB (the camera keys) change the page; the same
    // letters typed on the keyboard are letters.
    for key in [KeyCode::KeyB, KeyCode::KeyQ, KeyCode::KeyE] {
        if keys.just_pressed(key) && !real.contains(&key) {
            out.push(N::Page);
        }
    }
    out
}

/// Whether the BOXES key (X, Y on a controller) opens the boxes from the POKéMON screen: on its list, with nothing picked up, and the rule on. The
/// screen's order mode (opened from the field by X) does not stop it: its bar says Y BOXES.
pub(super) fn boxes_key_opens(mode: &Mode, picked: Option<usize>, pressed: bool, rule: bool) -> bool {
    pressed && rule && matches!(mode, Mode::List) && picked.is_none()
}

/// The Easy Chat screen that writes a mail, a game frame at a time at the game's speed as the field runs its own (field_screen.rs
/// `easy_chat_step`): the keys held this frame and any press that came and went since the last game frame. None while it is up; Some(whether a mail was
/// written: VAR_RESULT) when it has been left.
fn step_mail_write(team: &mut Team, session: &mut persistence::Session, keys: &ButtonInput<KeyCode>, delta: f64) -> Option<bool> {
    let mut job = team.mail_job.take()?;
    let persistence::Session { data, state, .. } = &mut *session;
    team.mail_taps |= super::field_screen::easy_chat_input(keys, |k, c| k.just_pressed(c));
    team.mail_time += delta;
    while team.mail_time >= 1. / firered_native_prototype::TICK_HZ && !job.flow.done() {
        team.mail_time -= 1. / firered_native_prototype::TICK_HZ;
        let input = super::field_screen::easy_chat_input(keys, |k, c| k.pressed(c)) | std::mem::take(&mut team.mail_taps);
        team.mail_pad.read(input);
        for _ in job.flow.frame(&team.mail_pad, data, state) {
            super::sound_device::ask("menu.cursor");
        }
    }
    if job.flow.done() {
        team.mail_time = 0.;
        let wrote = job.flow.result != 0;
        team.mail_job = Some(job);
        return Some(wrote);
    }
    team.mail_job = Some(job);
    None
}

/// Before the input system: opens and closes the screen, moves the cursor, swaps slots and renames.
#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut team: ResMut<Team>,
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    p: Res<Preferences>,
    mut s: ResMut<Simulation>,
    battle: Res<battle_screen::Screen>,
    mut field: ResMut<field_screen::Field>,
    mut session: ResMut<persistence::Session>,
    director: Res<super::battle_director::Director>,
    mut boxes: ResMut<super::boxes_screen::BoxesScreen>,
    mut bag: ResMut<super::bag_screen::BagScreen>,
    mut evolution: ResMut<super::evolution_screen::Evolution>,
    mut hand: ResMut<super::hand_back::HandBack>,
    (catalog, mut ride, bars, time): (Option<Res<super::models::Catalog>>, ResMut<super::ride_field::RideAsk>, Option<Res<super::pokemon_screen::PokemonScreen>>, Res<Time>),
    hits: Query<(&Interaction, &Hit), Changed<Interaction>>,
) {
    let typed: Vec<KeyboardInput> = typed.read().cloned().collect();
    team.just_closed = false;
    team.ride_entry = super::ride_field::entry(&s.game, &s.world, &session.data, &|dex| catalog.as_ref().and_then(|c| c.land_mount(dex)).map(|r| r.speed), &session.state.party, team.cursor);
    // FireRed takes no input while SOFTBOILED's two HP bars run (fldeff_softboiled.c 53-60: the tasks hold the menu): the line comes after them.
    if team.open && bars.as_ref().is_some_and(|b| b.bars_running(&team)) {
        return;
    }
    // The boxes have the keys while they are open; the POKéMON screen waits under them.
    if team.open && boxes.blocks_field() && !boxes.viewing() {
        return;
    }
    // The MAILBOX's GIVE (item_pc.rs `Out::GiveMail`): the screen opens as the chooser of who is given that mail.
    if let Some(slot) = field.mail_give_request.take() {
        let item = firered_native_prototype::mail::at(&session.state, slot).item_id;
        if !session.state.party.is_empty() && item != 0 {
            team.open_for_item(item);
            team.give = true;
            team.pc_mail = Some(slot);
            if let Some(first) = session.state.party.iter().position(|m| m.species != 0) {
                team.cursor = first;
            }
        } else {
            field.mail_give_done = true;
        }
    }
    // A mail is read on its card over the screen (mail_card.rs): the keys are the card's until A or B.
    if team.open && team.read_mail.is_some() {
        return;
    }
    // The Easy Chat screen writes a mail (item_flow.rs `start_mail_write`): its keys are its own, the screen waits under it.
    if team.open && team.mail_job.is_some() {
        if let Some(wrote) = step_mail_write(&mut team, &mut session, &keys, time.delta_secs_f64()) {
            let persistence::Session { data, state, .. } = &mut *session;
            if let super::item_flow::Then::Left = super::item_flow::mail_written(&mut team, state, data, wrote) {
                bag.hidden = false;
                hand.by_key();
            }
            team.just_closed = !team.open;
        }
        return;
    }
    // D-566: the boxes took a Pokemon for a trade's chooser: the answer is the party slot, or (a boxed one) the first slot with the
    // box place told to the field, and the chooser ends as it does for a card.
    if team.open && matches!(team.mode, Mode::Choose) {
        if let Some(pick) = boxes.picked.take() {
            match pick {
                super::boxes_screen::Pick::Party(i) => answer_choice(&mut session.state, &Effect::Chosen(i)),
                super::boxes_screen::Pick::Box(b, i) => {
                    field.set_trade_from(b, i);
                    answer_choice(&mut session.state, &Effect::Chosen(0));
                }
            }
            team.close();
            team.just_closed = true;
            hand.by_key();
            return;
        }
    }
    if !team.open {
        if keys.just_pressed(KeyCode::KeyT) && !boxes.blocks_field() && can_open(&p, &s, &battle, director.returning(), &field, &session) {
            team.open_at(true);
        }
        return;
    }
    if battle.active || session.state.party.is_empty() {
        // A script that waits on the chooser still gets its answer ("nothing chosen"), never waits for ever.
        if matches!(team.mode, Mode::Choose) {
            answer_choice(&mut session.state, &Effect::Cancelled);
        }
        team.close();
        team.just_closed = true;
        return;
    }
    let len = session.state.party.len();
    // An item from the BAG is being used (item_flow.rs): its keys, and the BAG comes back when it is done.
    if team.item.is_some() {
        let runnable = battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
        let auto = std::mem::take(&mut team.auto_pick);
        for (key, press) in item_presses() {
            if !auto && !keys.just_pressed(key) {
                continue;
            }
            let press = if auto { Press::Confirm } else { press };
            let persistence::Session { data, state, .. } = &mut *session;
            let from_mailbox = team.pc_mail.is_some();
            match super::item_flow::press(&mut team, press, state, data, &runnable) {
                super::item_flow::Then::Stay => {}
                super::item_flow::Then::Left => {
                    bag.hidden = false;
                    hand.by_key();
                    // The MAILBOX's chooser is over: its list is back (CB2_ReturnToMailboxPc_UpdateScrollVariables).
                    if from_mailbox {
                        field.mail_give_done = true;
                    }
                }
                super::item_flow::Then::Evolve(slot, into) => {
                    bag.hidden = false;
                    hand.by_key();
                    let name = super::battle_screen::party_name_of(data, &state.party[slot]);
                    evolution.run = Some(super::evolution_screen::Run { slot, name, into, phase: super::evolution_screen::Phase::Hold(0.), trade: None });
                }
            }
            break;
        }
        team.just_closed = !team.open;
        team.cursor = team.cursor.min(len.saturating_sub(1));
        return;
    }
    // Whatever closes the screen below hands back by its key.
    let was_open = team.open;
    if team.naming() {
        for press in name_presses(&keys, &typed) {
            if let Effect::Rename(slot, name) = team.name_press(press) {
                let persistence::Session { data, state, .. } = &mut *session;
                rename(data, state, slot, name);
            }
        }
        // A script's name entry closes the screen when it ends: the key that ended it must not also act on the field.
        team.just_closed = !team.open;
        if was_open && !team.open {
            let persistence::Session { state, box_naming, party_lent, .. } = &mut *session;
            if end_box_naming(state, box_naming) {
                *party_lent = false;
            }
            hand.by_key();
        }
        return;
    }
    // A move picked up to be switched stays picked up only on the MOVES page.
    if team.mode != Mode::Summary(2) {
        team.swapping = None;
    }
    if team.mode == Mode::Summary(2) && !team.boxed && keys.just_pressed(SELECT_KEY) {
        select_moves(&mut team, &mut session);
        return;
    }
    // SWITCH is SELECT's: from the list with nothing picked up, on any Pokemon (an egg too), however the screen was opened (T, X or the start menu).
    if matches!(team.mode, Mode::List) && team.picked.is_none() && keys.just_pressed(SELECT_KEY) {
        team.pick_up();
        return;
    }
    // NICKNAME has its own button: from the list with nothing picked up, on a Pokemon that is not an egg.
    if matches!(team.mode, Mode::List) && team.picked.is_none() && keys.just_pressed(NICKNAME_KEY) {
        let cursor = team.cursor;
        if let Some(m) = session.state.party.get(cursor).filter(|m| !m.is_egg) {
            let name = m.nickname.clone().unwrap_or_else(|| species_name(&session.data, m.species));
            // NICKNAME of a Pokemon that is not the player's: FireRed's Name Rater refuses (LavenderTown_House2_EventScript_CheckCanRateMon:
            // IsMonOTIDNotPlayers, IsMonOTNameNotPlayers -> ..._CantNicknameTradeMon) and says the first two lines of
            // LavenderTown_House2_Text_TrulyImpeccableName, in its words; the third ("Take good care of X!") is left out.
            if session.state.is_other_trainer(m) {
                super::sound_device::ask("menu.refuse");
                team.note = Some(format!("{name}, is it?
That is a truly impeccable name!"));
            } else {
                team.start_nickname(&name);
            }
        }
        return;
    }
    // D-566: a trade's chooser can go to the boxes and take a boxed Pokemon from there (the same key as the list's BOXES).
    if matches!(team.mode, Mode::Choose) && team.trade_boxes && keys.just_pressed(KeyCode::KeyX) {
        boxes.open_for_choice();
        return;
    }
    // BOXES (BL-3011): X on the keyboard, Y on a controller, from the list with nothing picked up. (Also on the screen X opens from the field, which
    // is the party-order screen: its bar shows Y BOXES; gating on `order` made the owner's Y do nothing there, receipts 2026-12-06 #4.)
    if boxes_key_opens(&team.mode, team.picked, keys.just_pressed(KeyCode::KeyX), session.state.rules().boxes_from_menu) {
        boxes.open_from_menu();
        return;
    }
    if team.mode != Mode::Summary(1) {
        team.judge = false;
    }
    // The mouse (D-588): pointing at a button of the row, the ITEM menu or the HM list highlights it, a click is A.
    let mut presses: Vec<Press> = KEY_PRESSES.iter().filter(|(key, _)| keys.just_pressed(*key)).map(|(_, press)| *press).collect();
    for (interaction, hit) in &hits {
        if *interaction == Interaction::None {
            continue;
        }
        match &mut team.mode {
            Mode::Actions(i) | Mode::ItemMenu(i) | Mode::MailMenu(i) | Mode::HmMenu(i) => *i = hit.0,
            _ => continue,
        }
        if *interaction == Interaction::Pressed {
            presses.push(Press::Confirm);
        }
    }
    for press in presses {
        if mode_press(&mut team, press, &mut session, &battle) {
            break;
        }
        let name = session.state.party.get(team.cursor).map(|m| m.nickname.clone().unwrap_or_else(|| species_name(&session.data, m.species))).unwrap_or_default();
        // RIDE is in the list of a Pokemon the made files let carry RED on land (R6).
        team.ride_entry = super::ride_field::entry(&s.game, &s.world, &session.data, &|dex| catalog.as_ref().and_then(|c| c.land_mount(dex)).map(|r| r.speed), &session.state.party, team.cursor);
        match team.press(press, len, &name) {
            Effect::Swap(a, b) => {
                if let (Some(first), Some(second), true) = (session.state.party.get(a).map(|m| m.species), session.state.party.get(b).map(|m| m.species), a != b) {
                    session.state.quest_events.push(firered_native_prototype::quest_log_uses::party_order(first, second));
                }
                session.state.party.swap(a, b)
            }
            Effect::Ride(slot) => ride.0 = Some(super::ride_field::Ask::Slot(slot)),
            // ITEM, GIVE: the BAG opens to pick the item to give (bag_screen.rs, `give`); B there comes back to this card.
            Effect::GiveFromBag(slot) => {
                if session.state.party.get(slot).is_some_and(|m| m.species != 0) {
                    bag.open_bag();
                    bag.pocket = 0;
                    bag.give = Some(slot);
                }
            }
            // ITEM, TAKE (CursorCB_TakeItem): the item goes to the BAG, or FireRed's line says why not.
            Effect::Take(slot) => {
                let persistence::Session { data, state, .. } = &mut *session;
                let name = state.party.get(slot).map(|m| super::battle_screen::party_name_of(data, m)).unwrap_or_default();
                team.note = Some(match firered_native_prototype::held_items::take(data, state, slot) {
                    firered_native_prototype::held_items::Take::NotHolding => firered_native_prototype::held_items::not_holding_line(&name),
                    firered_native_prototype::held_items::Take::BagFull(item) => {
                        super::sound_device::ask("menu.refuse");
                        firered_native_prototype::held_items::bag_full_line(&firered_native_prototype::held_items::pocket_word(data, item))
                    }
                    firered_native_prototype::held_items::Take::Took(item) => firered_native_prototype::held_items::took_line(&name, &firered_native_prototype::held_items::item_name(data, item)),
                });
            }
            // MAIL, READ (CursorCB_Read, CB2_ReadHeldMail): the mail's card shows over the screen until A or B.
            Effect::ReadMail(slot) => team.read_mail = Some(slot),
            // MAIL, TAKE (CursorCB_TakeMail): the item flow's chooser asks the questions.
            Effect::TakeMail(slot) => {
                let persistence::Session { data, state, .. } = &mut *session;
                super::item_flow::mail_take_begin(&mut team, state, data, slot);
            }
            effect @ (Effect::Chosen(_) | Effect::Cancelled) => {
                answer_choice(&mut session.state, &effect);
                // The Move Reminder's chooser also answers how many moves the Pokemon can remember (move_relearner.c GetNumMovesSelectedMonCanLearn).
                if let (Effect::Chosen(slot), Relearn::Choose) = (&effect, team.relearn) {
                    let n = session.state.party.get(*slot).map_or(0, |m| firered_native_prototype::learn::relearnable(&session.data, m).len());
                    let _ = session.state.events.var_set(0x8005, n as u16);
                }
            }
            Effect::FieldMove(k) => {
                let who = firered_native_prototype::field_move::doer_from_card(&session.data, &session.state, k, team.cursor);
                let species = who.and_then(|d| d.species(&session.state.party));
                use_field_move(&mut team, &mut field, &mut s, &session, k);
                // the quest log: the card closed, so the move is used (FLY is told where its town is chosen; SOFTBOILED and MILK DRINK where the HP moves)
                if let (false, Some(species)) = (team.open || k == firered_native_prototype::field_move::FLY, species) {
                    let section = field.teleport_use.as_ref().filter(|_| k == firered_native_prototype::field_move::TELEPORT).map(|(dest, ..)| {
                        firered_native_prototype::quest_log_mapsec::id_of(&s.world.map(&dest.map).region_section).unwrap_or(0xFF)
                    });
                    session.state.quest_events.push(firered_native_prototype::quest_log_uses::field_move(species, k, section));
                }
            }
            Effect::Follow(slot) => {
                let model = session.state.party.get(slot).is_some_and(|m| {
                    let key = super::models::species_form_key(&session.data, m.species, m.form);
                    catalog.as_ref().is_some_and(|c| c.has(&key))
                });
                let persistence::Session { data, state, .. } = &mut *session;
                let (line, done) = choose_follower(&mut state.party, data, slot, model);
                if !done {
                    super::sound_device::ask("menu.refuse");
                }
                team.note = Some(line);
            }
            _ => {}
        }
        // One press a frame: a key that opened the name entry must not also type in it.
        break;
    }
    team.just_closed = !team.open;
    if was_open && !team.open {
        hand.by_key();
    }
    team.cursor = team.cursor.min(len.saturating_sub(1));
    // The choices of the card the cursor is on (the field moves its Pokemon knows, after SUMMARY; RIDE or GET OFF before CANCEL).
    team.ride_entry = super::ride_field::entry(&s.game, &s.world, &session.data, &|dex| catalog.as_ref().and_then(|c| c.land_mount(dex)).map(|r| r.speed), &session.state.party, team.cursor);
    let following = session.state.rules().following_pokemon();
    let listed = session.state.party.get(team.cursor).map(|m| card_actions(&session.data, m, team.ride_entry, following.then_some(m.follows))).unwrap_or_default();
    if team.actions != listed {
        team.actions = listed;
    }
    let moves = session.state.party.get(team.cursor).map(|m| card_moves(&session.data, m)).unwrap_or_default();
    if team.hm_moves != moves {
        team.hm_moves = moves;
    }
}

/// The field moves of the card's HM menu (D-588): the moves the Pokemon itself knows (D-1054: no move is listed on a card whose Pokemon does not know it).
pub(super) fn card_moves(data: &firered_native_prototype::core::Data, m: &Pokemon) -> Vec<usize> {
    if m.is_egg {
        return Vec::new();
    }
    firered_native_prototype::field_move::listed(data, m)
}

/// The card's choices for a Pokemon as FireRed lists them (party_menu.c SetPartyMonFieldSelectionActions): SUMMARY, the field
/// moves it knows, ITEM, RIDE or GET OFF when the files let him. No CANCEL, no NICKNAME and no SWITCH: those have their own buttons (SELECT_KEY, NICKNAME_KEY).
pub(super) fn card_actions(data: &firered_native_prototype::core::Data, m: &Pokemon, ride: super::ride_field::Entry, follow: Option<bool>) -> Vec<Action> {
    let mut list = vec![Action::Summary];
    // BR-9: an egg's card lists SUMMARY only (party_menu.c SetPartyMonSelectionActions: no field moves, no item, no nickname).
    if m.is_egg {
        return list;
    }
    // D-588: every usable field move is one HM button, never a button of its own, so the row cannot grow.
    if !card_moves(data, m).is_empty() {
        list.push(Action::Hm);
    }
    // SetPartyMonFieldSelectionActions: the MAIL option stands in ITEM's place for a Pokemon holding a MAIL.
    list.push(if firered_native_prototype::held_items::is_mail(data, m.held_item) { Action::Mail } else { Action::Item });
    // FP-1: FOLLOW, or WALK ALONE on the one that follows (None: the rules have no follower).
    match follow {
        Some(false) => list.push(Action::Follow),
        Some(true) => list.push(Action::WalkAlone),
        None => {}
    }
    match ride {
        super::ride_field::Entry::None => {}
        super::ride_field::Entry::Ride => list.push(Action::Ride),
        super::ride_field::Entry::GetOff => list.push(Action::GetOff),
    }
    list
}

/// FOLLOW or WALK ALONE on the card in `slot` (FP-1, FP-2, FP-14): who walks behind the player is the Pokemon itself. A Pokemon whose model is
/// not installed cannot follow: the line says why and nothing changes (not a stand-in marker trailing behind). The line to show, and whether
/// it was done.
pub(super) fn choose_follower(party: &mut [Pokemon], data: &firered_native_prototype::core::Data, slot: usize, model: bool) -> (String, bool) {
    use firered_native_prototype::follower::{Chosen, choose};
    let Some(mon) = party.get(slot) else { return (String::new(), false) };
    let name = super::battle_screen::party_name_of(data, mon);
    if !model && !mon.follows {
        return (format!("{name} can't follow: its model isn't installed."), false);
    }
    match choose(party, slot) {
        Some(Chosen::Follows) => (format!("{name} will walk behind you."), true),
        Some(Chosen::WalksAlone) => (format!("{name} will walk alone again."), true),
        None => (String::new(), false),
    }
}

/// A field move chosen in the card (CursorCB_FieldMove, party_menu.c): the badge, then what the world allows. CUT in front of a
/// tree closes the screen and runs the tree's own script from its field-effect entry (EventScript_FldEffCut) with this Pokemon's
/// slot; facing nothing, FireRed's "There's nothing to CUT."; a field move not built yet answers one line of ours.
pub(super) fn use_field_move(team: &mut Team, field: &mut field_screen::Field, s: &mut Simulation, session: &persistence::Session, k: usize) {
    use firered_native_prototype::field_move as fm;
    let line = |text: &str| Some(text.replace("\n", " "));
    // Who does it (FH-17): the Pokemon of this card when it knows the move, else the first team Pokemon on FireRed's learner list,
    // else the technique's own default, lent for the moment (FH-18). A move that is no technique: the card's own Pokemon.
    let who = fm::doer_from_card(&session.data, &session.state, k, team.cursor);
    let (slot, species) = match who {
        Some(d) => (d.slot(), d.species(&session.state.party)),
        None => (team.cursor, session.state.party.get(team.cursor).map(|m| m.species)),
    };
    let lent = who.and_then(|d| match d {
        fm::Doer::Lent(species) => Some(species),
        fm::Doer::Team(_) => None,
    });
    let modern = session.state.rules().no_hms();
    use super::field_move_use::{begin, Then};
    team.note = if fm::badge_missing(&session.state, k) {
        line(fm::CANT_USE_UNTIL_NEW_BADGE)
    } else if modern && fm::technique(k).is_some_and(|t| t.wired) && who.is_none() {
        // D-583: under Modern a technique is used only when it is on: the badge AND its HM in the bag.
        line(fm::CANT_USE_HERE)
    } else if k == fm::CUT && fm::cuts_the_dotted_hole_door(&session.state, &s.world.map(&s.game.map).source, s.game.position, s.game.facing) {
        // SetUpFieldMove_Cut (fldeff_cut.c 118-126) asks CutMoveRuinValleyCheck first: before the Dotted Hole's door the Pokemon's CUT scene
        // plays and the door opens (CutMoveOpenDottedHoleDoor, field_screen.rs `dotted_door`).
        match (who, species) {
            (Some(who), _) if modern => match begin(field, s, session, k, who, Then::DottedHoleDoor) {
                true => {
                    team.close();
                    None
                }
                false => line(fm::CANT_USE_HERE),
            },
            (_, Some(species)) => {
                let target = s.game.position.offset(s.game.facing);
                field.fx = Some(field_screen::FieldMoveFx::new(slot, species, fm::move_id(&session.data, k), target));
                field.dotted_door = true;
                s.game.script_locked = true;
                team.close();
                None
            }
            _ => line(fm::CANT_USE_HERE),
        }
    } else if k == fm::CUT {
        let ahead = s.game.position.offset(s.game.facing);
        match field.actors.actors.iter().find(|a| a.present && a.at == ahead && a.object.graphics == "OBJ_EVENT_GFX_CUT_TREE") {
            Some(tree) if modern => {
                let object = tree.object.local_id;
                match who {
                    // D-585: its line first, then FireRed's effect script (field_move_use.rs).
                    Some(who) if begin(field, s, session, k, who, Then::Script { effect: "EventScript_FldEffCut", object }) => {
                        team.close();
                        None
                    }
                    _ => line(fm::CANT_USE_HERE),
                }
            }
            Some(tree) => {
                field.field_move = Some((tree.object.local_id, slot));
                field.field_lent = lent;
                s.game.pending_script = Some(("EventScript_FldEffCut".into(), String::new()));
                s.game.script_locked = true;
                team.close();
                None
            }
            None => line(fm::NOTHING_TO_CUT),
        }
    } else if k == fm::ROCK_SMASH {
        // SetUpFieldMove_RockSmash (fldeff_rocksmash.c): in front of a breakable rock the card closes and the rock's own script runs from its
        // field-effect entry (EventScript_FldEffRockSmash) with this Pokemon's slot, on either preset. Else FireRed's "Can't use that here."
        let ahead = s.game.position.offset(s.game.facing);
        match field.actors.actors.iter().find(|a| a.present && a.at == ahead && a.object.graphics == "OBJ_EVENT_GFX_ROCK_SMASH_ROCK") {
            Some(rock) if modern => {
                let object = rock.object.local_id;
                match who {
                    Some(who) if begin(field, s, session, k, who, Then::Script { effect: "EventScript_FldEffRockSmash", object }) => {
                        team.close();
                        None
                    }
                    _ => line(fm::CANT_USE_HERE),
                }
            }
            Some(rock) => {
                field.field_move = Some((rock.object.local_id, slot));
                field.field_lent = lent;
                s.game.pending_script = Some(("EventScript_FldEffRockSmash".into(), String::new()));
                s.game.script_locked = true;
                team.close();
                None
            }
            None => line(fm::CANT_USE_HERE),
        }
    } else if k == fm::DIG {
        // SetUpFieldMove_Dig (fldeff_dig.c): where the map allows escaping and there is an escape warp to go to, the card closes and
        // the Pokemon's scene plays; its release starts the escape effect (escape_scene.rs). Else FireRed's "Can't use that here."
        match (firered_native_prototype::escape::dig(&s.world, &s.game, &session.state), session.state.party.get(team.cursor)) {
            (Ok(dest), Some(m)) => {
                let target = s.game.position.offset(s.game.facing);
                field.fx = Some(field_screen::FieldMoveFx::new(team.cursor, m.species, fm::move_id(&session.data, k), target));
                field.dig = Some(dest);
                s.game.script_locked = true;
                team.close();
                None
            }
            _ => line(fm::CANT_USE_HERE),
        }
    } else if k == fm::FLY {
        // SetUpFieldMove_Fly (party_menu.c 4180) and Task_FlyMap (region_map.c): only where the map's type allows flying (a route, a
        // town, a city, an ocean route; town_map.rs); the card closes and the town map opens for the choice of a visited town
        // (town_map_screen.rs). Else FireRed's "Can't use that here."
        if firered_native_prototype::town_map::allows_fly(&s.world, &s.game.map) && s.world.town_map.is_some() {
            field.town_map = 1;
            field.town_map_fly = Some(team.cursor);
            s.game.script_locked = true;
            team.close();
            None
        } else {
            line(fm::CANT_USE_HERE)
        }
    } else if k == fm::FLASH {
        // SetUpFieldMove_Flash (fldeff_flash.c): only in a cave, and not while it is lit. Else FireRed's line (DisplayCantUseFlashMessage).
        // Otherwise the card closes and the Pokemon's scene plays; its release lights the cave (field_screen.rs, FldEff_UseFlash).
        match (firered_native_prototype::flash::set_up(s.world.map(&s.game.map), &session.state), species) {
            (Ok(()), Some(_)) if modern => match who {
                Some(who) if begin(field, s, session, k, who, Then::Flash) => {
                    team.close();
                    None
                }
                _ => line(fm::CANT_USE_HERE),
            },
            (Ok(()), Some(species)) => {
                let target = s.game.position.offset(s.game.facing);
                field.fx = Some(field_screen::FieldMoveFx::new(slot, species, fm::move_id(&session.data, k), target));
                field.flash_use = true;
                s.game.script_locked = true;
                team.close();
                None
            }
            (Err(refusal), _) => line(refusal.line()),
            (Ok(()), None) => line(fm::CANT_USE_HERE),
        }
    } else if k == fm::SURF && (fm::is_on(&session.data, &session.state, k) || !session.state.rules().no_hms()) {
        // SetUpFieldMove_Surf (party_menu.c 4061) and DisplayCantUseSurfMessage: where he faces water to surf on, the card closes and the
        // Pokemon's scene plays; its release is the jump onto the water (surf_field.rs). Else FireRed's line for why not. FireRed original:
        // the card's own Pokemon (it knows SURF, or the card would not list it).
        let who = if session.state.rules().no_hms() { who } else { Some(fm::Doer::Team(team.cursor)) };
        match (firered_native_prototype::surf::card(&s.world, &s.game), who) {
            (Ok(()), Some(who)) if modern && begin(field, s, session, k, who, Then::Surf) => {
                team.close();
                None
            }
            (Ok(()), Some(who)) if !modern && super::surf_field::begin(field, s, &session.data, &session.state.party, who) => {
                team.close();
                None
            }
            (Err(why), _) => line(why),
            _ => line(fm::CANT_USE_HERE),
        }
    } else if k == fm::WATERFALL && (fm::is_on(&session.data, &session.state, k) || !session.state.rules().no_hms()) {
        // SetUpFieldMove_Waterfall (party_menu.c 4118): a waterfall ahead and he surfs north: the card closes and the Pokemon's scene plays;
        // its release is the climb (surf_field.rs). Else FireRed's "Can't use that here." FireRed original: the card's own Pokemon does it.
        let who = if session.state.rules().no_hms() { who } else { Some(fm::Doer::Team(team.cursor)) };
        match who {
            Some(who) if modern && firered_native_prototype::waterfall::card(&s.world, &s.game) && begin(field, s, session, k, who, Then::Waterfall) => {
                team.close();
                None
            }
            Some(who) if !modern && firered_native_prototype::waterfall::card(&s.world, &s.game) && super::surf_field::begin_waterfall(field, s, &session.data, &session.state.party, who) => {
                team.close();
                None
            }
            _ => line(fm::CANT_USE_HERE),
        }
    } else if k == fm::STRENGTH && !session.state.rules().no_hms() {
        // SetUpFieldMove_Strength (fldeff_strength.c), FireRed original: in front of a boulder and not surfing the card closes and the boulder's
        // field-effect script runs (EventScript_FldEffStrength) with this Pokemon's slot; it sets FLAG_SYS_USE_STRENGTH. Else "Can't use that here."
        let ahead = s.game.position.offset(s.game.facing);
        match field.actors.actors.iter().find(|a| a.present && a.at == ahead && a.object.graphics == "OBJ_EVENT_GFX_PUSHABLE_BOULDER") {
            Some(boulder) if s.game.surf.is_none() => {
                field.field_move = Some((boulder.object.local_id, slot));
                field.field_lent = None;
                s.game.pending_script = Some(("EventScript_FldEffStrength".into(), String::new()));
                s.game.script_locked = true;
                team.close();
                None
            }
            _ => line(fm::CANT_USE_HERE),
        }
    } else if k == fm::STRENGTH && fm::is_on(&session.data, &session.state, k) {
        // SetUpFieldMove_Strength (fldeff_strength.c): in front of a boulder and not surfing; under Modern it is in use already, so FireRed's
        // words for that. Else "Can't use that here."
        let ahead = s.game.position.offset(s.game.facing);
        let boulder = field.actors.actors.iter().any(|a| a.present && a.at == ahead && a.object.script == "EventScript_StrengthBoulder");
        match who {
            // D-585: the line and the scene (field_move_use.rs); the push stays always on.
            Some(who) if s.game.surf.is_none() && boulder && begin(field, s, session, k, who, Then::Strength) => {
                team.close();
                None
            }
            _ => line(fm::CANT_USE_HERE),
        }
    } else if k == fm::TELEPORT {
        // SetUpFieldMove_Teleport (fldeff_teleport.c): on a route, in a town or a city; the card closes, the Pokemon's scene plays and he is
        // taken to the healing spot last used (field_screen.rs `teleport_drive`: he spins up out and spins down, field_effect.c's own teleport). Indoors and in a cave: FireRed's "Can't use that here."
        match (firered_native_prototype::escape::teleport(&s.world, &s.game, &session.state), session.state.party.get(team.cursor)) {
            (Ok(dest), Some(m)) => {
                let target = s.game.position.offset(s.game.facing);
                field.fx = Some(field_screen::FieldMoveFx::new(team.cursor, m.species, fm::move_id(&session.data, k), target));
                field.teleport_use = Some((dest, s.game.facing, false));
                s.game.script_locked = true;
                team.close();
                None
            }
            _ => line(fm::CANT_USE_HERE),
        }
    } else if k == fm::SOFT_BOILED || k == fm::MILK_DRINK {
        // SetUpFieldMove_SoftBoiled (fldeff_softboiled.c 15-24): the user needs more than a fifth of its HP, else "Not enough HP...";
        // then the team is the chooser, "Use on which POKeMON?" (ChooseMonForSoftboiled; item_flow.rs `softboiled`).
        match session.state.party.get(team.cursor) {
            Some(m) if m.hp > m.stats[0] / 5 => {
                team.begin_softboiled(team.cursor);
                None
            }
            _ => line(&firered_native_prototype::item_use::expand(firered_native_prototype::item_use::word(&session.data, "gText_NotEnoughHp"), "", "")),
        }
    } else if k == fm::SWEET_SCENT {
        // SetUpFieldMove_SweetScent (fldeff_sweetscent.c): always set up; the card closes, the Pokemon's scene plays, and after the scent's
        // wait (64 frames) the map's wild Pokemon answer at once or "Looks like there's nothing here..." (field_screen.rs `sweet_scent_drive`).
        match session.state.party.get(team.cursor) {
            Some(m) => {
                let target = s.game.position.offset(s.game.facing);
                field.fx = Some(field_screen::FieldMoveFx::new(team.cursor, m.species, fm::move_id(&session.data, k), target));
                field.sweet_use = Some(firered_native_prototype::field_move::Scent::default());
                s.game.script_locked = true;
                team.close();
                None
            }
            None => line(fm::CANT_USE_HERE),
        }
    } else {
        line(fm::CANT_USE_HERE)
    };
}

/// The keys of an item's chooser: A, B, the arrows and LB / RB.
pub(super) fn item_presses() -> [(KeyCode, Press); 16] {
    [
        (KeyCode::ArrowUp, Press::Up),
        (KeyCode::KeyW, Press::Up),
        (KeyCode::ArrowDown, Press::Down),
        (KeyCode::KeyS, Press::Down),
        (KeyCode::ArrowLeft, Press::Left),
        (KeyCode::KeyA, Press::Left),
        (KeyCode::ArrowRight, Press::Right),
        (KeyCode::KeyD, Press::Right),
        (KeyCode::Space, Press::Confirm),
        (KeyCode::Enter, Press::Confirm),
        (KeyCode::ShiftLeft, Press::Back),
        (KeyCode::Backspace, Press::Back),
        (KeyCode::KeyQ, Press::Prev),
        (KeyCode::KeyE, Press::Next),
        (KeyCode::Escape, Press::Close),
        (KeyCode::KeyT, Press::Close),
    ]
}

/// The small menu as the shared list part holds it (choice_list.rs): one column of `MOVES_MENU`, the cursor on `cursor`,
/// B answering CANCEL. The screen's keys go through its `press`, and ui_parts::choice_panel draws it.
pub(super) fn moves_menu_list(cursor: usize) -> firered_native_prototype::choice_list::ChoiceList {
    use firered_native_prototype::choice_list::{ChoiceList, Row};
    let rows = MOVES_MENU.iter().map(|l| Row { left: (*l).into(), right: String::new() }).collect();
    ChoiceList::from_rows(rows, cursor, Some(MOVES_MENU.len() as u16 - 1), (0, 0))
}

/// The slots of the Pokemon's known moves, in order: the choices of FORGET A MOVE.
pub(super) fn known_slots(m: &Pokemon) -> Vec<usize> {
    (0..4).filter(|s| m.moves[*s] != 0).collect()
}

/// The keys of MOVE MEMORY's small menu (SU-3) and of FORGET A MOVE (SU-4), on the highlighted Pokemon `m`: up and down
/// through the rows (a YES / NO question flips), A chooses, B goes back a step. FORGET A MOVE asks which move
/// (FuchsiaCity_House3_Text_WhichMoveShouldBeForgotten), then FireRed's question (..._MonsMoveShouldBeForgotten); YES
/// forgets it (`learn::forget`) and says FireRed's "has forgotten ... completely"; a Pokemon with one move is refused in
/// FireRed's words (..._MonOnlyKnowsOneMove) before it asks which.
pub(super) fn menu_press(team: &mut Team, press: Press, m: &mut Pokemon, name: &str, data: &firered_native_prototype::core::Data) {
    use firered_native_prototype::learn;
    let slots = known_slots(m);
    let step = |c: usize, n: usize, back: bool| if n == 0 { 0 } else if back { (c + n - 1) % n } else { (c + 1) % n };
    match (team.mode.clone(), press) {
        // The small menu is the shared choice-list part (choice_list.rs): its cursor, its wrap rule and its B answer.
        (Mode::MovesMenu(c), Press::Up | Press::Down | Press::Left | Press::Right | Press::Confirm | Press::Back) => {
            use firered_native_prototype::choice_list::{Outcome, Press as Key};
            let key = match press {
                Press::Up => Key::Up,
                Press::Down => Key::Down,
                Press::Left => Key::Left,
                Press::Right => Key::Right,
                Press::Confirm => Key::Confirm,
                _ => Key::Back,
            };
            let mut list = moves_menu_list(c);
            match list.press(key, false) {
                Outcome::Nothing => team.mode = Mode::MovesMenu(list.cursor()),
                Outcome::Answer { value: 0, .. } => team.mode = Mode::Remember(0),
                Outcome::Answer { value: 1, .. } if slots.len() <= 1 => {
                    super::sound_device::ask("menu.refuse");
                    team.note = Some(format!("{name} seems to know only one move…"));
                    team.mode = Mode::MovesMenu(1);
                }
                Outcome::Answer { value: 1, .. } => team.mode = Mode::Forget(0),
                Outcome::Answer { .. } => team.mode = Mode::Summary(2),
            }
        }
        (Mode::Forget(c), Press::Up) => team.mode = Mode::Forget(step(c, slots.len(), true)),
        (Mode::Forget(c), Press::Down) => team.mode = Mode::Forget(step(c, slots.len(), false)),
        // The Move Deleter's chooser answers at once (its script asks "…should be forgotten?" itself, FireRed's own question).
        (Mode::Forget(c), Press::Confirm) if team.deleter && c < slots.len() => {
            team.deleter_answer = Some(slots[c] as u16);
            team.close();
        }
        (Mode::Forget(_), Press::Back) if team.deleter => {
            team.deleter_answer = Some(firered_native_prototype::day_care::MAX_MON_MOVES);
            team.close();
        }
        (Mode::Forget(c), Press::Confirm) if c < slots.len() => team.mode = Mode::ForgetAsk(c, true),
        (Mode::Forget(_), Press::Back) => team.mode = Mode::MovesMenu(1),
        (Mode::ForgetAsk(c, yes), Press::Up | Press::Down | Press::Left | Press::Right) => team.mode = Mode::ForgetAsk(c, press.dir().map_or(yes, |d| answer(yes, d))),
        (Mode::ForgetAsk(c, true), Press::Confirm) => {
            let slot = slots.get(c).copied().unwrap_or(4);
            match learn::forget(m, slot) {
                Ok(old) => {
                    team.note = Some(format!("{name} has forgotten {} completely.", learn::move_label(data, old)));
                    team.mode = Mode::Summary(2);
                    team.move_cursor = 0;
                }
                Err(learn::Refusal::OnlyMove) => {
                    team.note = Some(format!("{name} seems to know only one move…"));
                    team.mode = Mode::MovesMenu(1);
                }
                Err(learn::Refusal::NoMove) => team.mode = Mode::Forget(0),
            }
        }
        (Mode::ForgetAsk(c, _), Press::Confirm | Press::Back) => team.mode = Mode::Forget(c),
        _ => {}
    }
}

/// SELECT (or A with a move picked up) on the MOVES page: picks the highlighted move up, or puts it where the cursor is, the two switching
/// with their PP and PP UPs.
fn select_moves(team: &mut Team, session: &mut persistence::Session) {
    let cursor = team.cursor;
    if let Some(m) = session.state.party.get_mut(cursor) {
        team.switch_moves(m);
    }
}

/// The keys the modes with their own lists share (SKILLS' JUDGE, the dismissed line, MOVES, MOVE MEMORY's menus and REMEMBER A MOVE): true when
/// the press was theirs. One function for the screen's `controls` and for the test that walks every flow press by press.
fn mode_press(team: &mut Team, press: Press, session: &mut persistence::Session, battle: &battle_screen::Screen) -> bool {
    // A move is picked up: A puts it down where the cursor is (as FireRed's A does), B puts it back; nothing else leaves the page.
    if team.swapping.is_some() && team.mode == Mode::Summary(2) && matches!(press, Press::Confirm | Press::Back) {
        if press == Press::Confirm {
            select_moves(team, session);
        } else {
            team.swapping = None;
        }
        return true;
    }
    // JE-1: A on SKILLS is the JUDGE's button once the aide has given it (Modern); before that A does nothing there.
    if team.mode == Mode::Summary(1) && press == Press::Confirm && firered_native_prototype::judge::unlocked(&session.state) {
        team.judge = !team.judge;
        return true;
    }
    // A line that replaces the help line (what was forgotten, or why not) goes at the next key; A or B only dismiss it.
    if matches!(team.mode, Mode::Summary(_) | Mode::MovesMenu(_) | Mode::Actions(_) | Mode::List) && team.note.take().is_some() && matches!(press, Press::Confirm | Press::Back) {
        return true;
    }
    // MOVE MEMORY (the rule, BL-2989 G1; SU-3, SU-5): A on the MOVES page opens its menu only with the rule on; with it
    // off A does nothing on any page (the prompt bar shows no A either).
    if matches!(team.mode, Mode::Summary(_)) && press == Press::Confirm && !(team.mode == Mode::Summary(2) && session.state.rules().remember_moves && !team.boxed) {
        return true;
    }
    // On the MOVES page up and down move the highlighted move.
    if team.mode == Mode::Summary(2) && matches!(press, Press::Up | Press::Down) {
        let known = session.state.party.get(team.cursor).map_or(0, |m| m.moves.iter().filter(|&&x| x != 0).count());
        team.step_move(known, press == Press::Up);
        return true;
    }
    if matches!(team.mode, Mode::Remember(_) | Mode::RememberForget(..)) && press != Press::Close {
        remember_press(team, press, session, battle);
        answer_relearn(&mut session.state, team);
        return true;
    }
    if matches!(team.mode, Mode::MovesMenu(_) | Mode::Forget(..) | Mode::ForgetAsk(..)) && press != Press::Close {
        let persistence::Session { data, state, .. } = &mut *session;
        if let Some(m) = state.party.get_mut(team.cursor) {
            let name = m.nickname.clone().unwrap_or_else(|| species_name(data, m.species));
            menu_press(team, press, m, &name, data);
        }
        answer_deleter(&mut session.state, team);
        return true;
    }
    false
}

/// REMEMBER MOVES' keys (BL-3012): up and down through the list, A remembers the highlighted move (into a
/// free slot, else "Forget which move?"), B goes back; a move the battles can't run yet says so instead.
fn remember_press(team: &mut Team, press: Press, session: &mut persistence::Session, battle: &battle_screen::Screen) {
    if team.note.take().is_some() && matches!(press, Press::Confirm | Press::Back) {
        // The Move Reminder's list closes once the line of the move it taught is read.
        if team.relearned {
            team.relearned = false;
            team.relearn_answer = Some(1);
            team.close();
        }
        return;
    }
    let runnable = battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
    let persistence::Session { data, state, .. } = session;
    let Some(m) = state.party.get_mut(team.cursor) else {
        team.mode = Mode::MovesMenu(0);
        return;
    };
    let name = m.nickname.clone().unwrap_or_else(|| species_name(data, m.species));
    let list = remember_list(team, data, m);
    let step = |c: usize, n: usize, back: bool| if n == 0 { 0 } else if back { (c + n - 1) % n } else { (c + 1) % n };
    let label = |id: u16| firered_native_prototype::learn::move_label(data, id);
    match (team.mode.clone(), press) {
        (Mode::Remember(c), Press::Up) => team.mode = Mode::Remember(step(c, list.len(), true)),
        (Mode::Remember(c), Press::Down) => team.mode = Mode::Remember(step(c, list.len(), false)),
        (Mode::Remember(_), Press::Back) if team.relearn == Relearn::Moves => {
            team.relearn_answer = Some(0);
            team.close();
        }
        (Mode::Remember(_), Press::Back) => team.mode = Mode::MovesMenu(0),
        (Mode::Remember(c), Press::Confirm) => {
            let Some(&mv) = list.get(c) else {
                team.mode = Mode::MovesMenu(0);
                return;
            };
            if !runnable.contains(&mv) {
                super::sound_device::ask("menu.refuse");
                team.note = Some(format!("{} can't be used in battle in this version yet.", label(mv)));
            } else if m.moves.contains(&0) {
                if firered_native_prototype::learn::remember(data, m, mv, None).is_ok() {
                    // A move learned closes the MOVE MEMORY and the screen is back on the MOVES page, the learned line said (BL: the
                    // owner's 0.17.4 report); a refusal or a cancel leaves the list as it was.
                    team.note = Some(format!("{name} learned {}!", label(mv)));
                    team.relearned = team.relearn == Relearn::Moves;
                    team.mode = if team.relearned { Mode::Remember(0) } else { Mode::Summary(2) };
                }
            } else {
                team.mode = Mode::RememberForget(mv, 0);
            }
        }
        (Mode::RememberForget(mv, c), Press::Up) => team.mode = Mode::RememberForget(mv, step(c, 5, true)),
        (Mode::RememberForget(mv, c), Press::Down) => team.mode = Mode::RememberForget(mv, step(c, 5, false)),
        // The NEW card (the fifth) is "do not learn".
        (Mode::RememberForget(_, 4), Press::Confirm) => team.mode = Mode::Remember(0),
        (Mode::RememberForget(..), Press::Back) => team.mode = Mode::Remember(0),
        (Mode::RememberForget(_, c), Press::Confirm) if firered_native_prototype::learn::forget_refusal(data, m, c).is_some() => {
            // An HM's move stays: the line, and the choice is still open.
            super::sound_device::ask("menu.refuse");
            team.note = Some(firered_native_prototype::learn::HM_MOVE_CANT_BE_FORGOTTEN.to_string());
        }
        (Mode::RememberForget(mv, c), Press::Confirm) => {
            if let Ok(Some(old)) = firered_native_prototype::learn::remember(data, m, mv, Some(c)) {
                team.note = Some(format!("{name} forgot {}. {name} learned {}!", label(old), label(mv)));
                team.relearned = team.relearn == Relearn::Moves;
                team.mode = if team.relearned { Mode::Remember(0) } else { Mode::Summary(2) };
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    /// Under a warp's black the Team screen does not open; from the light's start it does (BUG-5e1a7c68).
    #[test]
    fn the_party_waits_for_the_light_after_a_warp() {
        use super::*;
        use firered_native_prototype::core;
        let world = firered_native_prototype::World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = firered_native_prototype::Game::new(&world, "pallet");
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let d = core::Data::source();
        let mut rng = core::Rng { state: 3, calls: 0 };
        session.state.party = vec![Pokemon::create(&d, &mut rng, d.ids["SPECIES_CHARMANDER"], 30, 31, Some(0), core::OtId::Player, 1).unwrap()];
        let mut sim = super::super::Simulation {
            went_through: false,
            free: firered_native_prototype::free::Controller::new(&game),
            free_vector: [0.; 2],
            free_active: false,
            free_prev: None,
            world,
            game,
            displayed: Vec3::ZERO,
            blend: true,
            ticks: 0,
            accumulator: 0.,
            controls: firered_native_prototype::Input::default(),
            moving: false,
            dirty: false,
        };
        let (p, field) = (Preferences::load(Default::default()), field_screen::Field::new(0));
        let battle = battle_screen::Screen::new(false);
        sim.game.screen_held = true;
        assert!(!can_open(&p, &sim, &battle, false, &field, &session), "in the black");
        sim.game.screen_held = false;
        assert!(can_open(&p, &sim, &battle, false, &field, &session), "as the light begins");
    }

    /// The Move Reminder's two halves (Two Island's Move Maniac): the chooser answers how many level-up moves the Pokemon can remember, the list is the
    /// kind's level-up moves it does not know (not MOVE MEMORY's forgotten ones), a move learned closes the screen when its line is read and answers
    /// VAR_0x8004 = 1, and leaving the list answers 0.
    #[test]
    fn the_move_reminder_lists_level_up_moves_and_answers_what_it_taught() {
        use firered_native_prototype::{core, Game, World};
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let battle = battle_screen::Screen::new(true);
        let d = core::Data::source();
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mut mon = Pokemon::create(&d, &mut rng, d.ids["SPECIES_CHARMANDER"], 30, 31, Some(0), core::OtId::Player, 1).unwrap();
        mon.moves = [d.ids["MOVE_SCRATCH"], 0, 0, 0];
        mon.forgotten.push(d.ids["MOVE_SURF"]);
        session.state.party = vec![mon];
        let runnable = battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
        let list = firered_native_prototype::learn::relearnable(&session.data, &session.state.party[0]);
        let at = list.iter().position(|m| runnable.contains(m)).expect("a level-up move the battles run");
        assert!(!list.contains(&d.ids["MOVE_SURF"]) && firered_native_prototype::learn::rememberable(&session.data, &session.state.party[0]).contains(&d.ids["MOVE_SURF"]), "the Reminder's list is the level-up moves only");

        let mut team = Team::default();
        team.open_for_relearn(0);
        assert!(team.open && team.mode == Mode::Remember(0) && team.relearn == Relearn::Moves);
        assert_eq!(remember_list(&team, &session.data, &session.state.party[0]), list);
        // B leaves the list with nothing learned: VAR_0x8004 = 0 and the screen is closed.
        session.state.events.var_set(0x8004, 5).unwrap();
        remember_press(&mut team, Press::Back, &mut session, &battle);
        answer_relearn(&mut session.state, &mut team);
        assert!(!team.open && session.state.events.var_get(0x8004).unwrap() == 0);
        // A on a move: it is learned (a free slot), its line is shown, and the screen closes when the line is read, answering 1.
        team.open_for_relearn(0);
        team.mode = Mode::Remember(at);
        remember_press(&mut team, Press::Confirm, &mut session, &battle);
        assert!(team.open && team.relearned && team.note.is_some() && session.state.party[0].moves.contains(&list[at]), "{:?} {:?}", team.note, team.mode);
        answer_relearn(&mut session.state, &mut team);
        assert_eq!(session.state.events.var_get(0x8004).unwrap(), 0, "not answered until the line is read");
        remember_press(&mut team, Press::Confirm, &mut session, &battle);
        answer_relearn(&mut session.state, &mut team);
        assert!(!team.open && session.state.events.var_get(0x8004).unwrap() == 1);
        // The chooser: a card's answer carries the count.
        let n = firered_native_prototype::learn::relearnable(&session.data, &session.state.party[0]).len();
        let mut chooser = Team::default();
        chooser.open_for_relearn_choice();
        assert!(chooser.open && chooser.mode == Mode::Choose && chooser.relearn == Relearn::Choose && n + 1 == list.len());
    }

    /// receipts 2026-12-06 #4: Y (the BOXES key) opens the boxes on the screen X opens from the field (party-order mode), not only from the start menu.
    #[test]
    fn the_boxes_key_opens_the_boxes_also_in_order_mode() {
        assert!(boxes_key_opens(&Mode::List, None, true, true));
        assert!(!boxes_key_opens(&Mode::List, Some(1), true, true), "a card picked up: the key is not BOXES");
        assert!(!boxes_key_opens(&Mode::List, None, true, false), "the rule off");
        assert!(!boxes_key_opens(&Mode::List, None, false, true));
        assert!(!boxes_key_opens(&Mode::Summary(0), None, true, true));
    }

    use super::*;

    #[test]
    fn party_order_picks_up_swaps_puts_back_and_closes() {
        // X / T (D-40) and the start menu alike: A opens the card's actions with SUMMARY focused, never SWAP at once; SWITCH then a second A
        // picks the card up ("Move to where?"), and A on another card moves it.
        let mut t = Team::default();
        t.open_at(true);
        assert_eq!(t.press(Press::Confirm, 3, "A"), Effect::None);
        assert_eq!((t.mode.clone(), t.picked, t.list()[0]), (Mode::Actions(0), None, Action::Summary), "A on a card focuses SUMMARY");
        assert_eq!(t.list(), vec![Action::Summary, Action::Item], "the row has no SWITCH, NICKNAME or CANCEL");
        t.press(Press::Back, 3, "A");
        assert_eq!(t.mode, Mode::List);
        t.pick_up();
        assert_eq!((t.mode.clone(), t.picked), (Mode::List, Some(0)), "SELECT picks it up");
        t.press(Press::Down, 3, "A");
        t.press(Press::Down, 3, "A");
        assert_eq!(t.press(Press::Confirm, 3, "A"), Effect::Swap(0, 2));
        assert_eq!(t.picked, None);
        // B with a slot picked up puts it back and keeps the screen open; B again closes.
        t.pick_up();
        assert!(t.picked.is_some());
        t.press(Press::Back, 3, "A");
        assert!(t.open && t.picked.is_none());
        t.press(Press::Back, 3, "A");
        assert!(!t.open);
        // The cursor wraps; Esc always closes, even with a slot picked up.
        t.open_at(true);
        t.press(Press::Up, 6, "A");
        assert_eq!(t.cursor, 5);
        t.pick_up();
        assert_eq!(t.picked, Some(5));
        t.press(Press::Close, 6, "A");
        assert!(!t.open && t.picked.is_none());
    }

    /// BL-3244, through the game's own key table (`press_of`, what `controls` reads): a key event moves the highlight along
    /// the row of choices on the team card, down does nothing there, and the end of the row does not wrap.
    #[test]
    fn a_key_event_moves_the_row_of_choices_and_it_stops_at_its_ends() {
        let mut keys = ButtonInput::<KeyCode>::default();
        let mut t = Team::default();
        t.open_at(false);
        t.press(Press::Confirm, 3, "SKY");
        assert_eq!((t.mode.clone(), t.shape()), (Mode::Actions(0), Some(Shape::Row)));
        let mut hit = |t: &mut Team, key: KeyCode| {
            keys.reset_all();
            keys.press(key);
            let press = press_of(&keys).expect("the key is one of the screen's");
            t.press(press, 3, "SKY");
            t.mode.clone()
        };
        assert_eq!(hit(&mut t, KeyCode::ArrowRight), Mode::Actions(1));
        assert_eq!(hit(&mut t, KeyCode::ArrowDown), Mode::Actions(1), "down does nothing on a row");
        assert_eq!(hit(&mut t, KeyCode::KeyS), Mode::Actions(1));
        assert_eq!(hit(&mut t, KeyCode::ArrowLeft), Mode::Actions(0));
        assert_eq!(hit(&mut t, KeyCode::ArrowLeft), Mode::Actions(0), "the start of the row does not wrap");
        for _ in 0..6 {
            hit(&mut t, KeyCode::KeyD);
        }
        assert_eq!(t.mode, Mode::Actions(ACTIONS.len() - 1), "the end of the row does not wrap");
        assert_eq!(hit(&mut t, KeyCode::ArrowRight), Mode::Actions(ACTIONS.len() - 1));
    }

    /// MAIL (party_menu.c SetPartyMonFieldSelectionActions 2983): a Pokemon holding a MAIL has MAIL where ITEM was, and its menu is READ, TAKE,
    /// CANCEL side by side; A on READ is the effect that shows the card, on TAKE the one that asks to send it to the PC, on CANCEL the actions again.
    #[test]
    fn a_pokemon_holding_mail_has_a_mail_button_that_reads_or_takes_it() {
        use firered_native_prototype::core;
        let d = core::Data::source();
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mut m = Pokemon::create(&d, &mut rng, d.ids["SPECIES_BULBASAUR"], 20, 31, Some(0), core::OtId::Player, 1).unwrap();
        let entry = super::super::ride_field::Entry::None;
        assert_eq!(card_actions(&d, &m, entry, None), vec![Action::Summary, Action::Item]);
        m.held_item = d.ids["ITEM_RETRO_MAIL"];
        let row = card_actions(&d, &m, entry, None);
        assert_eq!(row, vec![Action::Summary, Action::Mail]);
        assert_eq!((Action::Mail.label(), MAIL_MENU), ("MAIL", ["READ", "TAKE", "CANCEL"]));
        let mut t = Team::default();
        t.open_at(false);
        t.actions = row;
        t.press(Press::Confirm, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Confirm, 3, "SKE");
        assert_eq!(t.mode, Mode::MailMenu(0));
        assert_eq!(t.press(Press::Confirm, 3, "SKE"), Effect::ReadMail(0));
        assert_eq!(t.mode, Mode::List);
        t.press(Press::Confirm, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Confirm, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        assert_eq!(t.press(Press::Confirm, 3, "SKE"), Effect::TakeMail(0));
        // CANCEL goes back to the actions, on MAIL; B there goes back to the cards.
        t.press(Press::Confirm, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Confirm, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Confirm, 3, "SKE");
        assert_eq!(t.mode, Mode::Actions(1));
        t.press(Press::Back, 3, "SKE");
        assert_eq!(t.mode, Mode::List);
    }

    /// The card's entry for a field move (T-3): a Pokemon that knows CUT lists it after SUMMARY and before SWITCH, as
    /// FireRed's party menu does; A on it is the effect that runs the tree's script.
    #[test]
    fn a_pokemon_that_knows_cut_lists_it_after_summary_and_a_on_it_is_the_field_move() {
        use firered_native_prototype::{core, field_move};
        let d = core::Data::source();
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mut m = Pokemon::create(&d, &mut rng, d.ids["SPECIES_BULBASAUR"], 20, 31, Some(0), core::OtId::Player, 1).unwrap();
        m.moves = [d.ids["MOVE_TACKLE"], d.ids["MOVE_CUT"], 0, 0];
        let list = card_actions(&d, &m, super::super::ride_field::Entry::None, None);
        assert_eq!(list, vec![Action::Summary, Action::Hm, Action::Item]);
        assert_eq!(list[1].label(), "FIELD");
        assert_eq!(card_moves(&d, &m), vec![field_move::CUT]);
        m.moves = [d.ids["MOVE_TACKLE"], 0, 0, 0];
        // D-1054: a field move is on a card only when that Pokemon knows it: no FLY on a card that does not know it, once on a card that does.
        assert_eq!(card_actions(&d, &m, super::super::ride_field::Entry::None, None), vec![Action::Summary, Action::Item]);
        assert_eq!(card_moves(&d, &m), Vec::<usize>::new());
        m.moves = [d.ids["MOVE_FLY"], 0, 0, 0];
        assert_eq!(card_moves(&d, &m), vec![field_move::FLY]);
        let mut t = Team::default();
        t.open_at(false);
        t.actions = list;
        t.hm_moves = vec![field_move::CUT, field_move::FLY];
        t.press(Press::Confirm, 1, "SKY");
        assert_eq!(t.mode, Mode::Actions(0));
        t.press(Press::Right, 1, "SKY");
        // A on HM opens the list of the moves, a column; B backs out to the card on HM; A on a move is the field move.
        assert_eq!(t.press(Press::Confirm, 1, "SKY"), Effect::None);
        assert_eq!((t.mode.clone(), t.shape()), (Mode::HmMenu(0), Some(Shape::Column)));
        t.press(Press::Back, 1, "SKY");
        assert_eq!(t.mode, Mode::Actions(1));
        t.press(Press::Confirm, 1, "SKY");
        t.press(Press::Down, 1, "SKY");
        assert_eq!(t.mode, Mode::HmMenu(1));
        assert_eq!(t.press(Press::Confirm, 1, "SKY"), Effect::FieldMove(field_move::FLY));
    }

    /// D-588: the row is SUMMARY, HM, ITEM, FOLLOW or WALK ALONE: never more than four buttons whatever field moves the Pokemon knows or
    /// the player's techniques add (RIDE or GET OFF, a fifth, is the mount's own button and not a move). A Pokemon with none has no HM.
    #[test]
    fn the_row_never_has_more_than_four_buttons_whatever_the_moves() {
        use firered_native_prototype::{core, field_move};
        let d = core::Data::source();
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mut m = Pokemon::create(&d, &mut rng, d.ids["SPECIES_BULBASAUR"], 20, 31, Some(0), core::OtId::Player, 1).unwrap();
        let all: Vec<usize> = (0..field_move::FIELD_MOVES.len()).collect();
        let ids: Vec<u16> = all.iter().map(|k| field_move::move_id(&d, *k)).collect();
        for n in 0..=4usize {
            let mut moves = [0u16; 4];
            for (slot, id) in ids.iter().take(n).enumerate() {
                moves[slot] = *id;
            }
            m.moves = moves;
            {
                for follow in [None, Some(false), Some(true)] {
                    let row = card_actions(&d, &m, super::super::ride_field::Entry::None, follow);
                    assert!(row.len() <= 4, "{n} moves, {follow:?}: {row:?}");
                    assert!(!row.iter().any(|a| matches!(a, Action::Field(_))), "no field move is a button of the row");
                    let any = !card_moves(&d, &m).is_empty();
                    assert_eq!(row.contains(&Action::Hm), any, "FIELD shows only with a usable field move");
                }
            }
        }
    }

    /// FOLLOW from the POKéMON screen, then RED walks from Pallet Town up over the edge onto Route 1: after every step the Pokemon stands on
    /// the tile he left (never nearer, never further), also after the step that crosses the map's edge (the design's test 3; FP-2, FP-3, FP-5).
    #[test]
    fn follow_picked_in_the_team_screen_stands_on_the_tile_red_left_after_each_step() {
        use super::super::follow_field;
        use firered_native_prototype::{Cell, Game, Input, NORTH, World, core, follower};
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let d = core::Data::source();
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mut mon = |name: &str| Pokemon::create(&d, &mut rng, d.ids[name], 20, 31, Some(0), core::OtId::Player, 1).unwrap();
        session.state.party = vec![mon("SPECIES_BULBASAUR"), mon("SPECIES_SQUIRTLE")];
        assert_eq!(follower::who(&session.state.party), None, "nobody follows until the player chooses (FP-2)");

        // The player's own keys: open the card of the second Pokemon, move to FOLLOW, A.
        let mut team = Team::default();
        team.open_at(false);
        team.cursor = 1;
        let following = session.state.rules().following_pokemon();
        assert!(following, "Modern is the default and has the follower");
        team.actions = card_actions(&d, &session.state.party[1], super::super::ride_field::Entry::None, following.then_some(false));
        team.press(Press::Confirm, 2, "SQUIRTLE");
        let at = team.list().iter().position(|a| *a == Action::Follow).expect("FOLLOW is on the card");
        for _ in 0..at {
            team.press(Press::Right, 2, "SQUIRTLE");
        }
        let effect = team.press(Press::Confirm, 2, "SQUIRTLE");
        assert_eq!(effect, Effect::Follow(1));
        let (line, done) = choose_follower(&mut session.state.party, &d, 1, true);
        assert!(done, "{line}");
        assert_eq!(follower::who(&session.state.party), Some(1));

        // A straight way north from Pallet Town onto Route 1: a column free from the town's fourth cell up through the edge and on.
        let free = |x: i32, y: i32| world.destination("pallet", Cell(x, y)).is_some_and(|(m, c)| world.map(&m).walkable(c));
        let x = (0..world.map("pallet").width() as i32).find(|x| (-5..=4).all(|y| free(*x, y))).expect("a column from Pallet Town to Route 1");
        game.map = "pallet".into();
        game.position = Cell(x, 4);
        game.facing = NORTH;
        let steps = 8;
        let mut trail = follower::Trail::default();
        let mut rests = vec![game.position];
        let mut crossed = false;
        // The field looks every frame: the trail starts where he stands before the first step begins.
        follow_field::look(&mut trail, &world, &game, [game.position.0 as f32, game.position.1 as f32]);
        for tick in 0..steps * 16 + 20 {
            game.tick(&world, Input { direction: (tick < steps * 16).then_some(NORTH), run: false, interact: false });
            let at = match &game.motion {
                Some(m) if m.target_map == game.map => [m.from.0 as f32 + (m.to.0 - m.from.0) as f32 * m.progress(), m.from.1 as f32 + (m.to.1 - m.from.1) as f32 * m.progress()],
                _ => [game.position.0 as f32, game.position.1 as f32],
            };
            follow_field::look(&mut trail, &world, &game, at);
            crossed |= game.map == "route1";
            if game.motion.is_none() && rests.last() != Some(&game.position) {
                rests.push(game.position);
                // The tile he left: one south of where he stands now, in this map's own numbers.
                let left = [game.position.0 as f32, (game.position.1 + 1) as f32];
                let there = trail.at();
                assert!((there[0] - left[0]).hypot(there[1] - left[1]) < 1e-3, "after step {} on {}: it stands at {there:?}, the tile he left is {left:?}", rests.len() - 1, game.map);
                assert_eq!(trail.map(), game.map);
            }
            let it = trail.at();
            assert!((at[0] - it[0]).hypot(at[1] - it[1]) < 2., "never more than two tiles from him");
        }
        assert_eq!(rests.len() - 1, steps as usize, "all the steps were taken");
        assert!(crossed, "the walk crossed onto Route 1");
    }

    /// BUG-54744fcb: through a door (another map, no connection between the two) the field's look puts the Pokemon on the cell behind him, the
    /// one opposite his facing; over a map's edge it is carried across as before.
    #[test]
    fn the_fields_look_after_a_door_puts_it_behind_him() {
        use super::super::follow_field;
        use firered_native_prototype::{Cell, Game, SOUTH, World, follower};
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut trail = follower::Trail::default();
        follow_field::look(&mut trail, &world, &game, [game.position.0 as f32, game.position.1 as f32]);
        assert_ne!(trail.at(), [game.position.0 as f32, game.position.1 as f32], "the first look sets it beside him, not on his cell");
        assert!(!world.map("pallet").connections.iter().any(|c| c.map == "pewter"), "pallet and pewter are not joined by an edge");
        game.map = "pewter".into();
        game.position = Cell(6, 8);
        game.facing = SOUTH;
        follow_field::look(&mut trail, &world, &game, [6., 8.]);
        assert_eq!(trail.map(), "pewter");
        assert!((trail.at()[0] - 6.).hypot(trail.at()[1] - 7.) < 1e-3, "on the cell behind him, one north of him: {:?}", trail.at());
        assert_eq!(trail.facing(), [0., 1.], "turned the way he is");
    }

    #[test]
    fn the_actions_summary_switch_nickname_and_back() {
        let mut t = Team::default();
        t.open_at(false);
        // A on a card opens the actions; B leaves them; B again closes.
        t.press(Press::Confirm, 3, "SKY");
        assert_eq!(t.mode, Mode::Actions(0));
        t.press(Press::Back, 3, "SKY");
        assert_eq!(t.mode, Mode::List);
        // SUMMARY (SU-1): three pages; left and right and LB and RB (Prev, Next) turn them and wrap; up and down step
        // the team's Pokemon; B back to the actions.
        t.press(Press::Confirm, 3, "SKY");
        t.press(Press::Confirm, 3, "SKY");
        assert_eq!(t.mode, Mode::Summary(0));
        t.press(Press::Left, 3, "SKY");
        assert_eq!(t.mode, Mode::Summary(2));
        t.press(Press::Prev, 3, "SKY");
        assert_eq!((t.mode.clone(), t.cursor), (Mode::Summary(1), 0), "LB: the page before, the same Pokemon");
        t.press(Press::Next, 3, "SKY");
        t.press(Press::Next, 3, "SKY");
        assert_eq!((t.mode.clone(), t.cursor), (Mode::Summary(0), 0), "RB twice wraps round to INFO");
        t.press(Press::Right, 3, "SKY");
        assert_eq!(t.mode, Mode::Summary(1));
        t.press(Press::Down, 3, "SKY");
        assert_eq!((t.mode.clone(), t.cursor), (Mode::Summary(1), 1), "down: the next Pokemon, the same page");
        t.press(Press::Up, 3, "SKY");
        t.press(Press::Up, 3, "SKY");
        assert_eq!(t.cursor, 2, "up wraps to the last Pokemon");
        t.press(Press::Down, 3, "SKY");
        t.press(Press::Down, 3, "SKY");
        assert_eq!(t.cursor, 1);
        t.press(Press::Confirm, 3, "SKY");
        assert_eq!(t.mode, Mode::Summary(1), "A does nothing on INFO and SKILLS");
        t.press(Press::Back, 3, "SKY");
        assert_eq!(t.mode, Mode::Actions(0));
        // SELECT picks the card up (from the cards); A on another swaps.
        t.press(Press::Down, 3, "SKY");
        assert_eq!(t.mode, Mode::Actions(0), "a row is not moved by up and down");
        t.press(Press::Back, 3, "SKY");
        t.pick_up();
        assert_eq!((t.mode.clone(), t.picked), (Mode::List, Some(1)));
        t.press(Press::Up, 3, "SKY");
        assert_eq!(t.press(Press::Confirm, 3, "SKY"), Effect::Swap(1, 0));
        // NICKNAME (its own button on the list; `controls` calls start_nickname): the entry opens with the shown name; Esc there leaves it, not the screen.
        assert_eq!(t.mode, Mode::List);
        t.start_nickname("SKY");
        assert!(t.naming());
        t.press(Press::Close, 3, "SKY");
        assert!(t.naming(), "Esc and T go to the entry, not the screen");
        assert_eq!(t.name_press(name_entry::Press::Delete), Effect::None);
        assert_eq!(t.name_press(name_entry::Press::Type('E')), Effect::None);
        assert_eq!(t.name_press(name_entry::Press::Finish), Effect::Rename(0, Some("SKE".into())));
        assert_eq!(t.mode, Mode::List, "the cards come back, not the row of choices");
        // ITEM (the row's end now) opens its small menu (GIVE, TAKE, CANCEL); B comes back to the actions, on ITEM.
        t.press(Press::Confirm, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Confirm, 3, "SKE");
        assert_eq!(t.mode, Mode::ItemMenu(0));
        t.press(Press::Back, 3, "SKE");
        assert_eq!(t.mode, Mode::Actions(1));
        t.press(Press::Confirm, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        assert_eq!(t.press(Press::Confirm, 3, "SKE"), Effect::Take(0));
        assert_eq!(t.mode, Mode::List);
        // CANCEL of the ITEM menu goes back to the actions; B there goes back to the cards (the row has no CANCEL).
        t.press(Press::Confirm, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Confirm, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Confirm, 3, "SKE");
        assert_eq!(t.mode, Mode::Actions(1));
        t.press(Press::Back, 3, "SKE");
        assert_eq!(t.mode, Mode::List);
    }

    /// The teach, remember and forget flows through the game's own keys, press by press (owner photo 2026-12-05, common-issue rows C30, C31):
    /// the tutor and the TM (ABLE, NOT ABLE, LEARNED, four moves known), MOVE MEMORY's REMEMBER A MOVE and FORGET A MOVE. Every press changes
    /// what the screen shows (no dead press, no press that opens a menu nobody sees), and every state it stands in has a help line, a prompt
    /// bar, and, where it asks, its YES / NO or its five moves. The keys are the ones the pad's A, B and d-pad give in the field (gamepad.rs).
    #[test]
    fn every_press_of_the_teach_remember_and_forget_flows_leads_to_a_drawn_state() {
        use super::super::pokemon_screen as ps;
        use firered_native_prototype::{Game, World, core, tm_case};
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let battle = battle_screen::Screen::new(true);
        let d = core::Data::source();
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mut mon = |name: &str, level: u8| {
            let mut m = Pokemon::create(&d, &mut rng, d.ids[name], level, 31, Some(0), core::OtId::Player, 1).unwrap();
            m.hp = m.stats[0];
            m
        };
        // A tutor CHARMELEON can learn and PIDGEY cannot.
        let tutor = (0..d.tutor_moves.len()).find(|t| d.can_learn_tutor(d.ids["SPECIES_CHARMELEON"], *t) && !d.can_learn_tutor(d.ids["SPECIES_PIDGEY"], *t)).expect("a tutor for CHARMELEON only");
        let lesson = d.tutor_move(tutor).unwrap();
        let four = [d.ids["MOVE_SCRATCH"], d.ids["MOVE_METAL_CLAW"], d.ids["MOVE_FIRE_FANG"], d.ids["MOVE_EMBER"]];
        let mut charm = mon("SPECIES_CHARMELEON", 23);
        charm.moves = four;
        let mut knows = mon("SPECIES_CHARMELEON", 23);
        knows.moves = [lesson, d.ids["MOVE_SCRATCH"], 0, 0];
        session.state.party = vec![charm, mon("SPECIES_PIDGEY", 20), knows];
        let rules = session.state.rules();
        assert!(rules.remember_moves, "the default rules have MOVE MEMORY");
        let pad = super::super::gamepad::Pad::default();
        let runnable: super::super::item_flow::Runnable = d.ids.iter().filter(|(k, _)| k.starts_with("MOVE_")).map(|(_, v)| *v).collect();
        let keys = |team: &Team, session: &persistence::Session| -> String {
            let m = &session.state.party[team.cursor];
            let help = team.note.clone().unwrap_or_else(|| ps::help(team, &session.data, &session.state.party));
            let prompts = ps::prompts(team, true, &pad, rules, false, true, 4);
            format!("{:?}|{:?}|{:?}|{}|{:?}|{}|{:?}|{:?}", team.mode, team.note, team.pages, help, prompts, team.cursor, ps::panel_lines(team, &session.data, m, "RED"), session.state.party.iter().map(|p| ps::verdict(team, &session.data, p, rules)).collect::<Vec<_>>())
        };
        // One press of a key as `controls` takes it, and the state it leaves.
        let mut press = |team: &mut Team, session: &mut persistence::Session, key: KeyCode, why: &str, said: &mut Vec<String>| {
            let before = if team.open { keys(team, session) } else { String::new() };
            if team.item.is_some() {
                let p = item_presses().iter().find(|(k, _)| *k == key).unwrap().1;
                let persistence::Session { data, state, .. } = &mut *session;
                super::super::item_flow::press(team, p, state, data, &runnable);
            } else {
                let p = KEY_PRESSES.iter().find(|(k, _)| *k == key).unwrap().1;
                if !mode_press(team, p, session, &battle) {
                    let name = String::from("X");
                    let len = session.state.party.len();
                    team.press(p, len, &name);
                }
            }
            if !team.open {
                said.push(format!("{why}: closed"));
                return;
            }
            let after = keys(team, session);
            assert_ne!(before, after, "{why}: the press changed nothing the screen shows ({said:?})");
            let help = team.note.clone().unwrap_or_else(|| ps::help(team, &session.data, &session.state.party));
            assert!(!help.trim().is_empty(), "{why}: no help line in {:?}", team.mode);
            let bar = ps::prompts(team, true, &pad, rules, false, true, 4);
            assert!(!bar.is_empty(), "{why}: no prompt bar in {:?}", team.mode);
            if team.note.is_some() {
                assert_eq!(bar.len(), 1, "{why}: a line waits, the bar is A OK: {bar:?}");
            } else if matches!(team.mode, Mode::TeachAsk(_) | Mode::TeachStop(_) | Mode::ForgetAsk(..) | Mode::SwitchAsk(_) | Mode::MailSend(_) | Mode::MailLose(_)) {
                assert_eq!(team.mode.shape(), Some(YES_NO), "{why}");
                assert!(bar.iter().any(|(_, w)| w == "CHOOSE"), "{why}: {bar:?}");
            }
            if let Mode::Teach(mv, _) | Mode::RememberForget(mv, _) = team.mode {
                assert_eq!(ps::forget_cards(&session.data, &session.state.party[team.cursor], mv).len(), 5, "{why}: the four moves and the new one");
            }
            if team.mode == Mode::UseItem {
                assert!(session.state.party.iter().all(|p| ps::verdict(team, &session.data, p, rules).is_some()), "{why}: every card says ABLE, NOT ABLE or LEARNED");
            }
            said.push(format!("{why}: {:?} {:?}", team.mode, team.note));
        };
        let (a, b, down, right) = (KeyCode::Space, KeyCode::ShiftLeft, KeyCode::ArrowDown, KeyCode::ArrowRight);
        // The pad gives these keys in the field.
        assert!([a, b, down, right].iter().all(|k| KEY_PRESSES.iter().any(|(key, _)| key == k)));

        // 1. TUTOR, ABLE, four moves known: lines, the question, YES, the lines, FORGET A MOVE (five moves), the second move, the lines, closed.
        let mut said = Vec::new();
        let mut team = Team::default();
        team.open_for_tutor(tutor);
        assert_eq!(ps::verdict(&team, &session.data, &session.state.party[0], rules), Some("ABLE"));
        assert_eq!(ps::verdict(&team, &session.data, &session.state.party[1], rules), Some("NOT ABLE"));
        assert_eq!(ps::verdict(&team, &session.data, &session.state.party[2], rules), Some("LEARNED"));
        assert_eq!(ps::teaching_move(&team, &session.data, &session.state.party[0], rules), Some(lesson));
        press(&mut team, &mut session, a, "A on ABLE", &mut said);
        assert!(team.note.is_some(), "A on ABLE says FireRed's first line");
        let mut guard = 0;
        while team.note.is_some() && team.mode == Mode::UseItem && guard < 8 {
            press(&mut team, &mut session, a, "A on a line", &mut said);
            guard += 1;
        }
        assert_eq!(team.mode, Mode::TeachAsk(true), "{said:?}");
        press(&mut team, &mut session, a, "A on YES", &mut said);
        while team.note.is_some() {
            press(&mut team, &mut session, a, "A on a line", &mut said);
        }
        assert!(matches!(team.mode, Mode::Teach(_, 0)), "{:?} {said:?}", team.mode);
        press(&mut team, &mut session, down, "down on the moves", &mut said);
        press(&mut team, &mut session, a, "A forgets the second move", &mut said);
        while team.open {
            press(&mut team, &mut session, a, "A on a line", &mut said);
        }
        assert_eq!(session.state.party[0].moves[1], lesson, "the lesson took the second move's place");
        assert!(team.tutor.is_none() && team.item.is_none());

        // 2. TUTOR, NOT ABLE: A gives FireRed's two lines and the screen closes.
        let known_before = session.state.party[1].moves;
        session.state.party[0].moves = four;
        let mut team = Team::default();
        team.open_for_tutor(tutor);
        press(&mut team, &mut session, down, "down to PIDGEY", &mut said);
        press(&mut team, &mut session, a, "A on NOT ABLE", &mut said);
        assert!(team.note.as_deref().is_some_and(|n| n.contains("not compatible")), "{:?}", team.note);
        while team.open {
            press(&mut team, &mut session, a, "A on a line", &mut said);
        }
        assert_eq!(session.state.party[1].moves, known_before, "NOT ABLE taught nothing");

        // 3. TUTOR, LEARNED: the "already knows" line and the screen closes.
        let mut team = Team::default();
        team.open_for_tutor(tutor);
        press(&mut team, &mut session, down, "down", &mut said);
        press(&mut team, &mut session, down, "down to the one that knows it", &mut said);
        press(&mut team, &mut session, a, "A on LEARNED", &mut said);
        assert!(team.note.as_deref().is_some_and(|n| n.contains("already knows")), "{:?}", team.note);
        while team.open {
            press(&mut team, &mut session, a, "A on a line", &mut said);
        }

        // 4. TUTOR, ABLE, B on the question's NO and "Stop trying to teach?": back through every state.
        let mut team = Team::default();
        team.open_for_tutor(tutor);
        press(&mut team, &mut session, a, "A on ABLE", &mut said);
        while team.note.is_some() {
            press(&mut team, &mut session, a, "A on a line", &mut said);
        }
        assert_eq!(team.mode, Mode::TeachAsk(true));
        press(&mut team, &mut session, right, "right to NO", &mut said);
        press(&mut team, &mut session, a, "A on NO", &mut said);
        assert_eq!(team.mode, Mode::TeachStop(true));
        press(&mut team, &mut session, b, "B on the stop question", &mut said);
        while team.note.is_some() {
            press(&mut team, &mut session, a, "A on the question's lines", &mut said);
        }
        assert_eq!(team.mode, Mode::TeachAsk(true), "{said:?}");
        press(&mut team, &mut session, b, "B on the question", &mut said);
        assert_eq!(team.mode, Mode::TeachStop(true));
        press(&mut team, &mut session, a, "A on YES to stop", &mut said);
        while team.open {
            press(&mut team, &mut session, a, "A on a line", &mut said);
        }
        assert_eq!(session.state.party[0].moves, four, "nothing was taught");

        // 5. TM, ABLE, four moves: the same flow as the tutor's (the cards say ABLE / NOT ABLE / LEARNED, the move shows on the panel).
        let first = d.ids["ITEM_TM01"];
        let tm = (first..first + 50).find(|i| matches!(tm_case::check(&d, &session.state.party[0], *i), Some((tm_case::Teach::Can(_), _))) && matches!(tm_case::check(&d, &session.state.party[1], *i), Some((tm_case::Teach::Cannot, _)))).expect("a TM for CHARMELEON only");
        let mut team = Team::default();
        team.open_for_item(tm);
        assert_eq!(ps::verdict(&team, &session.data, &session.state.party[0], rules), Some("ABLE"));
        assert_eq!(ps::verdict(&team, &session.data, &session.state.party[1], rules), Some("NOT ABLE"));
        assert_eq!(ps::teaching_move(&team, &session.data, &session.state.party[0], rules), d.tm_hm_move(tm));
        press(&mut team, &mut session, a, "A on ABLE (TM)", &mut said);
        while team.note.is_some() && team.mode == Mode::UseItem {
            press(&mut team, &mut session, a, "A on a line (TM)", &mut said);
        }
        assert_eq!(team.mode, Mode::TeachAsk(true), "{said:?}");
        press(&mut team, &mut session, a, "A on YES (TM)", &mut said);
        while team.note.is_some() {
            press(&mut team, &mut session, a, "A on a line (TM)", &mut said);
        }
        assert!(matches!(team.mode, Mode::Teach(_, 0)));
        press(&mut team, &mut session, b, "B on the moves (TM): stop teaching?", &mut said);
        assert_eq!(team.mode, Mode::TeachStop(true));
        press(&mut team, &mut session, a, "A on YES (stop)", &mut said);
        while team.open {
            press(&mut team, &mut session, a, "A on a line (TM)", &mut said);
        }

        // 6. REMEMBER A MOVE and FORGET A MOVE from the summary's MOVES page (MOVE MEMORY on): A opens the menu, REMEMBER lists, A on a move.
        session.state.party[0].moves = four;
        let mut team = Team::default();
        team.open_at(false);
        team.mode = Mode::Summary(2);
        press(&mut team, &mut session, a, "A on MOVES opens MOVE MEMORY", &mut said);
        assert_eq!(team.mode, Mode::MovesMenu(0), "{said:?}");
        press(&mut team, &mut session, a, "A on REMEMBER A MOVE", &mut said);
        assert!(matches!(team.mode, Mode::Remember(0)), "{:?}", team.mode);
        press(&mut team, &mut session, a, "A on a move to remember", &mut said);
        if let Mode::RememberForget(..) = team.mode {
            press(&mut team, &mut session, down, "down on the five moves", &mut said);
            press(&mut team, &mut session, b, "B on the five moves", &mut said);
            assert!(matches!(team.mode, Mode::Remember(0)));
            // Forgetting one to learn it closes the MOVE MEMORY: back on the MOVES page with the line, the move learned.
            let want = firered_native_prototype::learn::rememberable(&session.data, &session.state.party[0])[0];
            press(&mut team, &mut session, a, "A on the move again", &mut said);
            // An HM's move in the picked slot: FireRed's line, and the five cards are still open.
            let kept = session.state.party[0].moves[0];
            session.state.party[0].moves[0] = d.ids["MOVE_CUT"];
            press(&mut team, &mut session, a, "A on an HM's move", &mut said);
            assert!(matches!(team.mode, Mode::RememberForget(..)), "{:?}", team.mode);
            assert_eq!(team.note.as_deref(), Some(firered_native_prototype::learn::HM_MOVE_CANT_BE_FORGOTTEN));
            press(&mut team, &mut session, a, "A on the line", &mut said);
            session.state.party[0].moves[0] = kept;
            press(&mut team, &mut session, a, "A on the first of the five", &mut said);
            assert_eq!(team.mode, Mode::Summary(2), "a learned move closes the list: {said:?}");
            assert!(team.note.as_deref().is_some_and(|n| n.contains("learned")), "{:?}", team.note);
            assert!(session.state.party[0].moves.contains(&want));
            press(&mut team, &mut session, a, "A on the line", &mut said);
            press(&mut team, &mut session, a, "A on MOVES opens MOVE MEMORY", &mut said);
            press(&mut team, &mut session, a, "A on REMEMBER A MOVE", &mut said);
        } else {
            // A move the battles cannot run yet is said, and the list stays.
            assert!(team.note.is_some(), "{:?}", team.mode);
            press(&mut team, &mut session, a, "A on the line", &mut said);
        }
        press(&mut team, &mut session, b, "B on the list", &mut said);
        assert_eq!(team.mode, Mode::MovesMenu(0));
        press(&mut team, &mut session, down, "down to FORGET A MOVE", &mut said);
        press(&mut team, &mut session, a, "A on FORGET A MOVE", &mut said);
        assert!(matches!(team.mode, Mode::Forget(0)), "{:?}", team.mode);
        press(&mut team, &mut session, a, "A on the first move", &mut said);
        assert!(matches!(team.mode, Mode::ForgetAsk(0, true)), "{:?}", team.mode);
        press(&mut team, &mut session, a, "A on YES", &mut said);
        assert_eq!(team.mode, Mode::Summary(2), "{said:?}");
        assert!(team.note.is_some(), "FireRed's line about the forgotten move");
        assert_eq!(session.state.party[0].moves.iter().filter(|m| **m != 0).count(), 3);

        // 7. The Move Deleter's chooser: A on a move answers at once and closes; B closes with none.
        let mut team = Team::default();
        team.open_for_deleter(0);
        press(&mut team, &mut session, down, "down on the Deleter's moves", &mut said);
        press(&mut team, &mut session, a, "A on a move for the Deleter", &mut said);
        assert!(!team.open);
        let mut team = Team::default();
        team.open_for_deleter(0);
        press(&mut team, &mut session, b, "B on the Deleter's moves", &mut said);
        assert!(!team.open);
    }

    /// Switching two moves on the MOVES page through the game's keys (SELECT = N, which a controller's View gives in the field; then A or B), for a
    /// Pokemon with PP spent and a PP UP: the moves switch with their PP and PP UPs, B puts the move back, and a Pokemon with one move picks nothing up.
    #[test]
    fn select_switches_two_moves_with_their_pp_and_pp_ups() {
        use firered_native_prototype::{Game, World, core};
        let world = World::load(&firered_native_prototype::game_data("world.json")).unwrap();
        let mut game = Game::new(&world, "pallet");
        let mut session = persistence::Session::open(Default::default(), false, &mut game, &world);
        let battle = battle_screen::Screen::new(true);
        let d = core::Data::source();
        let mut rng = core::Rng { state: 3, calls: 0 };
        let mut m = Pokemon::create(&d, &mut rng, d.ids["SPECIES_CHARMELEON"], 23, 31, Some(0), core::OtId::Player, 1).unwrap();
        let four = [d.ids["MOVE_SCRATCH"], d.ids["MOVE_METAL_CLAW"], d.ids["MOVE_FIRE_FANG"], d.ids["MOVE_EMBER"]];
        m.moves = four;
        m.pp = [33, 31, 2, 9];
        m.pp_bonuses = 0b01_00_00_00;
        session.state.party = vec![m];
        let mut team = Team::default();
        team.open_at(false);
        team.mode = Mode::Summary(2);
        // SELECT on the first move picks it up; DOWN twice; A puts it on the third: they switch with their PP, and the fourth's PP UP stays.
        select_moves(&mut team, &mut session);
        assert_eq!(team.swapping, Some(0));
        for _ in 0..2 {
            assert!(mode_press(&mut team, Press::Down, &mut session, &battle));
        }
        assert!(mode_press(&mut team, Press::Confirm, &mut session, &battle));
        let m = &session.state.party[0];
        assert_eq!((m.moves, m.pp), ([four[2], four[1], four[0], four[3]], [2, 31, 33, 9]));
        assert_eq!(m.pp_bonuses, 0b01_00_00_00, "the fourth move's PP UP did not move");
        assert_eq!(team.swapping, None);
        // B puts a picked-up move back and nothing changes.
        select_moves(&mut team, &mut session);
        assert!(mode_press(&mut team, Press::Back, &mut session, &battle));
        assert_eq!((team.swapping, session.state.party[0].moves), (None, [four[2], four[1], four[0], four[3]]));
        // One move known: nothing to switch.
        session.state.party[0].moves = [four[0], 0, 0, 0];
        select_moves(&mut team, &mut session);
        assert_eq!(team.swapping, None);
    }

    /// MOVE MEMORY's small menu and FORGET A MOVE (SU-3, SU-4) through the keys: A on MOVES opens the menu, FORGET A MOVE asks
    /// which move and then FireRed's question; NO leaves the move, YES forgets it (the rest shift up, it is on the forgotten
    /// list); a Pokemon with one move is refused in FireRed's words.
    #[test]
    fn forget_a_move_asks_which_then_the_question_and_never_takes_the_last() {
        use firered_native_prototype::core::{Data, OtId, Rng};
        let data = Data::source();
        let id = |k: &str| data.ids[k];
        let (tackle, growl, cut) = (id("MOVE_TACKLE"), id("MOVE_GROWL"), id("MOVE_CUT"));
        let mut rng = Rng { state: 1, calls: 0 };
        let mut m = Pokemon::create(&data, &mut rng, id("SPECIES_BULBASAUR"), 20, 31, Some(0), OtId::Player, 1).unwrap();
        m.moves = [tackle, growl, cut, 0];
        let mut t = Team::default();
        t.open_at(false);
        t.mode = Mode::Summary(2);
        // Up and down on the MOVES page are the move highlight, here three moves round.
        t.step_move(3, false);
        t.step_move(3, false);
        t.step_move(3, false);
        assert_eq!(t.move_cursor, 0);
        t.step_move(3, true);
        assert_eq!(t.move_cursor, 2);
        // A opens the menu; down to FORGET A MOVE; A asks which move.
        t.press(Press::Confirm, 3, "BULBA");
        assert_eq!(t.mode, Mode::MovesMenu(0));
        menu_press(&mut t, Press::Down, &mut m, "BULBA", &data);
        menu_press(&mut t, Press::Confirm, &mut m, "BULBA", &data);
        assert_eq!(t.mode, Mode::Forget(0));
        menu_press(&mut t, Press::Down, &mut m, "BULBA", &data);
        menu_press(&mut t, Press::Confirm, &mut m, "BULBA", &data);
        assert_eq!(t.mode, Mode::ForgetAsk(1, true), "the question about GROWL, YES highlighted");
        // NO (right, A): the move stays and the choice of move comes back.
        menu_press(&mut t, Press::Right, &mut m, "BULBA", &data);
        menu_press(&mut t, Press::Confirm, &mut m, "BULBA", &data);
        assert_eq!((t.mode.clone(), m.moves), (Mode::Forget(1), [tackle, growl, cut, 0]));
        // YES: gone, the rest shifted up, FireRed's line said, GROWL on the forgotten list.
        menu_press(&mut t, Press::Confirm, &mut m, "BULBA", &data);
        menu_press(&mut t, Press::Confirm, &mut m, "BULBA", &data);
        assert_eq!((t.mode.clone(), m.moves), (Mode::Summary(2), [tackle, cut, 0, 0]));
        assert_eq!(t.note.as_deref(), Some("BULBA has forgotten GROWL completely."));
        assert!(firered_native_prototype::learn::rememberable(&data, &m).contains(&growl), "REMEMBER A MOVE offers it again");
        // The last move stays: FORGET A MOVE with one move says so and asks nothing.
        m.moves = [tackle, 0, 0, 0];
        t.note = None;
        t.mode = Mode::MovesMenu(1);
        menu_press(&mut t, Press::Confirm, &mut m, "BULBA", &data);
        assert_eq!((t.mode.clone(), m.moves), (Mode::MovesMenu(1), [tackle, 0, 0, 0]));
        assert_eq!(t.note.as_deref(), Some("BULBA seems to know only one move…"));
        // CANCEL and B go back to the page.
        t.mode = Mode::MovesMenu(2);
        menu_press(&mut t, Press::Confirm, &mut m, "BULBA", &data);
        assert_eq!(t.mode, Mode::Summary(2));
    }

    /// A script's `special ChangePokemonNickname` (the starter's "Give a nickname...?" answered YES): the entry opens empty
    /// on that Pokemon; typing and finishing keeps the name on it and closes the screen for the script; leaving, or an
    /// empty name, keeps its own name.
    #[test]
    fn a_script_s_name_entry_keeps_the_name_or_the_pokemon_s_own() {
        use firered_native_prototype::core::{Data, State};
        let data = Data::source();
        let mut state = State::new(&data, 1, 2);
        let mut mon = firered_native_prototype::core::Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_BULBASAUR"], 5, 31, Some(0), firered_native_prototype::core::OtId::Player, state.trainer_id).unwrap();
        mon.nickname = None;
        state.party = vec![mon];
        let mut t = Team::default();
        t.open_for_nickname(0);
        assert!(t.open && t.naming() && t.script_name && t.cursor == 0);
        for c in "SKY".chars() {
            assert_eq!(t.name_press(name_entry::Press::Type(c)), Effect::None);
        }
        let Effect::Rename(slot, name) = t.name_press(name_entry::Press::Finish) else { panic!("finishing renames") };
        assert!(!t.open && !t.script_name, "the screen closes and the script goes on");
        rename(&data, &mut state, slot, name);
        assert_eq!(state.party[0].nickname.as_deref(), Some("SKY"));
        // Esc: closed, nothing changes. An empty name: the Pokemon's own name stays.
        t.open_for_nickname(0);
        assert_eq!(t.name_press(name_entry::Press::Cancel), Effect::None);
        assert!(!t.open);
        t.open_for_nickname(0);
        let Effect::Rename(slot, name) = t.name_press(name_entry::Press::Finish) else { panic!("finishing renames") };
        rename(&data, &mut state, slot, name);
        assert_eq!(state.party[0].nickname, None, "empty: the kind's own name");
    }

    /// ChangeBoxPokemonNickname: a boxed Pokemon is named through the party's place and keeps the name in its box; the party comes back.
    #[test]
    fn a_boxed_pokemon_is_named_in_its_box() {
        use firered_native_prototype::core::{Data, State};
        let data = Data::source();
        let mut state = State::new(&data, 1, 2);
        for _ in 0..7 {
            let mon = firered_native_prototype::core::Pokemon::create(&data, &mut state.rng, data.ids["SPECIES_CATERPIE"], 5, 31, Some(0), firered_native_prototype::core::OtId::Player, state.trainer_id);
            state.give_mon(&data, mon.unwrap()).unwrap();
        }
        assert_eq!(state.party.len(), 6, "six in the team, the seventh went to the box");
        let (b, p) = (usize::from(state.events.var_get(0x8010).unwrap()), usize::from(state.events.var_get(0x8011).unwrap()));
        let mut lend = None;
        assert!(begin_box_naming(&data, &mut state, &mut lend, b, p) && state.party.len() == 1);
        let mut t = Team::default();
        t.open_for_nickname(0);
        for c in "BOXY".chars() {
            t.name_press(name_entry::Press::Type(c));
        }
        let Effect::Rename(slot, name) = t.name_press(name_entry::Press::Finish) else { panic!("finishing renames") };
        rename(&data, &mut state, slot, name);
        assert!(end_box_naming(&mut state, &mut lend) && state.party.len() == 6);
        assert_eq!(state.storage.boxes[b][p].as_ref().unwrap().nickname.as_deref(), Some("BOXY"), "the name is in the Box");
        assert!(!begin_box_naming(&data, &mut state, &mut lend, b, p + 1), "an empty place is not named");
    }
}

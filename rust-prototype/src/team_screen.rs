//! The POKéMON screen (menu look step L3, BL-2978; designs BL-2961 section 5 and BL-2871 5.1; team design
//! BL-2861 4.3, 15 and 16; decisions D-40, D-13). The six cards on the left, the highlighted Pokemon's panel
//! on the right with SUMMARY, SWITCH, NICKNAME and CANCEL. A on a card opens those actions; SWITCH picks the
//! card up and A on another swaps the two (the order decides who fights first, D-39). Summary shows three
//! pages (Info, Skills, Moves), left and right turn them; LB and RB (Q and E) step to the next Pokemon
//! anywhere on the screen. NICKNAME opens the name entry (name_entry.rs). From the start menu's POKéMON;
//! X on a controller or T on the keyboard opens it straight into party order, where A picks a card up at
//! once (D-40). Only where you can walk; the world stands still while it is open. B goes back a step (puts a
//! picked-up card back, leaves the actions or the summary, or closes); Esc closes. Drawn by pokemon_screen.rs.
use super::name_entry::{self, Entry};
use super::{Preferences, Simulation, battle_screen, field_screen, persistence};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use firered_native_prototype::list_move::{Along, Dir};

/// The actions of the panel, in FireRed's order (no ITEM before held items: D-61).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Summary,
    Switch,
    Nickname,
    Cancel,
}
pub(super) const ACTIONS: [Action; 4] = [Action::Summary, Action::Switch, Action::Nickname, Action::Cancel];
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Summary => "SUMMARY",
            Action::Switch => "SWITCH",
            Action::Nickname => "NICKNAME",
            Action::Cancel => "CANCEL",
        }
    }
}

/// The Summary's pages (FireRed's POKéMON INFO, POKéMON SKILLS, KNOWN MOVES).
pub(super) const PAGES: [&str; 3] = ["INFO", "SKILLS", "MOVES"];

#[derive(Clone, Debug, PartialEq, Default)]
pub(super) enum Mode {
    /// The cards: A opens the actions (or, in party order, picks up).
    #[default]
    List,
    /// The panel's actions, with the highlighted one.
    Actions(usize),
    /// The Summary on a page.
    Summary(usize),
    /// The name entry for the highlighted Pokemon.
    Name(Entry),
    /// REMEMBER MOVES (BL-3012), from the Summary's MOVES page: the list, with the highlighted row.
    Remember(usize),
    /// "Forget which move?" for the move chosen there, with the highlighted slot.
    RememberForget(u16, usize),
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

#[derive(Resource, Default)]
pub(super) struct Team {
    pub open: bool,
    pub cursor: usize,
    /// SWITCH (or party order): the card picked up.
    pub picked: Option<usize>,
    pub mode: Mode,
    /// Opened straight into party order (X / T, D-40): A on a card picks it up.
    pub order: bool,
    /// Closed this frame: the key that closed it (Esc, B, T) must not also act on the field.
    pub just_closed: bool,
    /// A line in place of the help line until A or B (REMEMBER MOVES: what was learned, or why not).
    pub note: Option<String>,
    /// The item from the BAG being used (the screen is its chooser: item_flow.rs), if any.
    pub item: Option<u16>,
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

impl Press {
    /// The arrow this press is, for the shared rule of moving a drawn list (list_move.rs).
    pub(super) fn dir(self) -> Option<Dir> {
        match self {
            Press::Up => Some(Dir::Up),
            Press::Down => Some(Dir::Down),
            Press::Left => Some(Dir::Left),
            Press::Right => Some(Dir::Right),
            _ => None,
        }
    }
}

/// What a press changed in the team.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Effect {
    None,
    Swap(usize, usize),
    /// A new nickname for the slot: None gives the kind's own name back.
    Rename(usize, Option<String>),
}

impl Team {
    /// Opens on slot 1: from the start menu with the actions (`order` false), or into party order.
    pub fn open_at(&mut self, order: bool) {
        self.open = true;
        self.cursor = 0;
        self.picked = None;
        self.mode = Mode::List;
        self.order = order;
        self.note = None;
    }
    /// A script's naming screen for the team's Pokemon in `slot` (field_specials.c ChangePokemonNickname: the naming
    /// screen opens empty, with the Pokemon's picture; naming_screen.h NAMING_SCREEN_NICKNAME, ten letters).
    pub fn open_for_nickname(&mut self, slot: usize) {
        self.open_at(false);
        self.cursor = slot;
        self.mode = Mode::Name(Entry::new("", name_entry::POKEMON_NAME_MAX));
        self.script_name = true;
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
    fn close(&mut self) {
        self.open = false;
        self.picked = None;
        self.mode = Mode::List;
    }
    /// Applies a press on a team of `len`; `name` is the highlighted Pokemon's shown name (for NICKNAME).
    pub fn press(&mut self, press: Press, len: usize, name: &str) -> Effect {
        let len = len.max(1);
        let step = |cursor: usize, back: bool| if back { (cursor + len - 1) % len } else { (cursor + 1) % len };
        if press == Press::Close && !matches!(self.mode, Mode::Name(_)) {
            self.close();
            return Effect::None;
        }
        match (&mut self.mode, press) {
            (Mode::Name(_), _) => {}
            (Mode::List, Press::Up | Press::Prev) => self.cursor = step(self.cursor, true),
            (Mode::List, Press::Down | Press::Next) => self.cursor = step(self.cursor, false),
            (Mode::List, Press::Confirm) => match self.picked.take() {
                Some(from) if from != self.cursor => return Effect::Swap(from, self.cursor),
                Some(_) => {}
                None if self.order => self.picked = Some(self.cursor),
                None => self.mode = Mode::Actions(0),
            },
            (Mode::List, Press::Back) => {
                if self.picked.take().is_none() {
                    self.close();
                }
            }
            (Mode::List, Press::Left | Press::Right) => {}
            // SUMMARY, SWITCH, NICKNAME and CANCEL are drawn side by side: left and right move them (BL-3244).
            (Mode::Actions(i), Press::Up | Press::Down | Press::Left | Press::Right) => {
                if let Some(d) = press.dir() {
                    *i = Along::Row.wrap(*i, ACTIONS.len(), d);
                }
            }
            (Mode::Actions(_), Press::Prev) => self.cursor = step(self.cursor, true),
            (Mode::Actions(_), Press::Next) => self.cursor = step(self.cursor, false),
            (Mode::Actions(i), Press::Confirm) => match ACTIONS[*i] {
                Action::Summary => self.mode = Mode::Summary(0),
                Action::Switch => {
                    self.picked = Some(self.cursor);
                    self.mode = Mode::List;
                }
                Action::Nickname => self.mode = Mode::Name(Entry::new(name, name_entry::POKEMON_NAME_MAX)),
                Action::Cancel => self.mode = Mode::List,
            },
            (Mode::Actions(_), Press::Back) => self.mode = Mode::List,
            (Mode::Summary(p), Press::Left) => *p = (*p + PAGES.len() - 1) % PAGES.len(),
            (Mode::Summary(p), Press::Right) => *p = (*p + 1) % PAGES.len(),
            (Mode::Summary(_), Press::Up | Press::Prev) => self.cursor = step(self.cursor, true),
            (Mode::Summary(_), Press::Down | Press::Next) => self.cursor = step(self.cursor, false),
            // A on the MOVES page: REMEMBER MOVES (BL-3012).
            (Mode::Summary(2), Press::Confirm) => self.mode = Mode::Remember(0),
            (Mode::Summary(_), Press::Back | Press::Confirm) => self.mode = Mode::Actions(0),
            // The keys of REMEMBER MOVES need the Pokemon's moves: `remember_press`.
            (Mode::Remember(_) | Mode::RememberForget(..), _) => {}
            // An item's chooser has its own keys (item_flow::press).
            (Mode::UseItem | Mode::UseMove(_) | Mode::Teach(..) | Mode::TeachAsk(_) | Mode::TeachStop(_), _) => {}
            (_, Press::Close) => {}
        }
        Effect::None
    }
    /// A press on the name entry; finishing renames the highlighted Pokemon and goes back to the actions.
    pub fn name_press(&mut self, press: name_entry::Press) -> Effect {
        let Mode::Name(entry) = &mut self.mode else { return Effect::None };
        match entry.press(press) {
            name_entry::Outcome::Open => Effect::None,
            name_entry::Outcome::Cancelled => {
                self.mode = Mode::Actions(2);
                self.end_script_name();
                Effect::None
            }
            name_entry::Outcome::Done(name) => {
                self.mode = Mode::Actions(2);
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

/// The name kept on the team's Pokemon in `slot`: what was typed, or, left empty (or the kind's own name typed back),
/// no nickname, so its own name stays (naming_screen.c: an empty name is the species' name).
pub(super) fn rename(data: &firered_native_prototype::core::Data, state: &mut firered_native_prototype::core::State, slot: usize, name: Option<String>) {
    if let Some(m) = state.party.get_mut(slot) {
        let kind = species_name(data, m.species);
        m.nickname = name.filter(|n| *n != kind);
    }
}

/// A species' name from the core data ids ("SPECIES_BULBASAUR" -> "BULBASAUR").
pub(super) fn species_name(data: &firered_native_prototype::core::Data, species: u16) -> String {
    data.ids
        .iter()
        .find(|(k, v)| **v == species && k.starts_with("SPECIES_"))
        .map_or_else(|| format!("#{species}"), |(k, _)| k.trim_start_matches("SPECIES_").replace('_', " "))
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
        && s.game.dialogue.is_none()
        && !field.active()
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

/// Before the input system: opens and closes the screen, moves the cursor, swaps slots and renames.
#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut team: ResMut<Team>,
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    p: Res<Preferences>,
    s: Res<Simulation>,
    battle: Res<battle_screen::Screen>,
    field: Res<field_screen::Field>,
    mut session: ResMut<persistence::Session>,
    director: Res<super::battle_director::Director>,
    mut boxes: ResMut<super::boxes_screen::BoxesScreen>,
    mut bag: ResMut<super::bag_screen::BagScreen>,
    mut evolution: ResMut<super::evolution_screen::Evolution>,
    mut hand: ResMut<super::hand_back::HandBack>,
) {
    let typed: Vec<KeyboardInput> = typed.read().cloned().collect();
    team.just_closed = false;
    // The boxes have the keys while they are open; the POKéMON screen waits under them.
    if team.open && boxes.blocks_field() {
        return;
    }
    if !team.open {
        if keys.just_pressed(KeyCode::KeyT) && !boxes.blocks_field() && can_open(&p, &s, &battle, director.returning(), &field, &session) {
            team.open_at(true);
        }
        return;
    }
    if battle.active || session.state.party.is_empty() {
        team.close();
        team.just_closed = true;
        return;
    }
    let len = session.state.party.len();
    // An item from the BAG is being used (item_flow.rs): its keys, and the BAG comes back when it is done.
    if team.item.is_some() {
        let runnable = battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
        for (key, press) in item_presses() {
            if !keys.just_pressed(key) {
                continue;
            }
            let persistence::Session { data, state, .. } = &mut *session;
            match super::item_flow::press(&mut team, press, state, data, &runnable) {
                super::item_flow::Then::Stay => {}
                super::item_flow::Then::Left => {
                    bag.hidden = false;
                    hand.by_key();
                }
                super::item_flow::Then::Evolve(slot, into) => {
                    bag.hidden = false;
                    hand.by_key();
                    let name = super::battle_screen::party_name_of(data, &state.party[slot]);
                    evolution.run = Some(super::evolution_screen::Run { slot, name, into, phase: super::evolution_screen::Phase::Hold(0.) });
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
            hand.by_key();
        }
        return;
    }
    // BOXES (BL-3011): X on the keyboard, Y on a controller, from the list with nothing picked up.
    if matches!(team.mode, Mode::List) && team.picked.is_none() && !team.order && keys.just_pressed(KeyCode::KeyX) && session.state.rules().boxes_from_menu {
        boxes.open_from_menu();
        return;
    }
    let presses = [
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
    for (key, press) in presses {
        if !keys.just_pressed(key) {
            continue;
        }
        // REMEMBER MOVES only with its rule on (BL-2989 G1): A on the MOVES page is then B.
        let press = if team.mode == Mode::Summary(2) && press == Press::Confirm && !session.state.rules().remember_moves { Press::Back } else { press };
        if matches!(team.mode, Mode::Remember(_) | Mode::RememberForget(..)) && press != Press::Close {
            remember_press(&mut team, press, &mut session, &battle);
            break;
        }
        let name = session.state.party.get(team.cursor).map(|m| m.nickname.clone().unwrap_or_else(|| species_name(&session.data, m.species))).unwrap_or_default();
        if let Effect::Swap(a, b) = team.press(press, len, &name) {
            session.state.party.swap(a, b);
        }
        // One press a frame: a key that opened the name entry must not also type in it.
        break;
    }
    team.just_closed = !team.open;
    if was_open && !team.open {
        hand.by_key();
    }
    team.cursor = team.cursor.min(len.saturating_sub(1));
}

/// The keys of an item's chooser: A, B, the arrows and LB / RB.
fn item_presses() -> [(KeyCode, Press); 12] {
    [
        (KeyCode::ArrowUp, Press::Up),
        (KeyCode::KeyW, Press::Up),
        (KeyCode::ArrowDown, Press::Down),
        (KeyCode::KeyS, Press::Down),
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

/// REMEMBER MOVES' keys (BL-3012): up and down through the list, A remembers the highlighted move (into a
/// free slot, else "Forget which move?"), B goes back; a move the battles can't run yet says so instead.
fn remember_press(team: &mut Team, press: Press, session: &mut persistence::Session, battle: &battle_screen::Screen) {
    if team.note.take().is_some() && matches!(press, Press::Confirm | Press::Back) {
        return;
    }
    let runnable = battle_screen::runnable_moves(&session.data, &battle.data, session.state.rules().split);
    let persistence::Session { data, state, .. } = session;
    let Some(m) = state.party.get_mut(team.cursor) else {
        team.mode = Mode::Summary(2);
        return;
    };
    let name = m.nickname.clone().unwrap_or_else(|| species_name(data, m.species));
    let list = firered_native_prototype::learn::rememberable(data, m);
    let step = |c: usize, n: usize, back: bool| if n == 0 { 0 } else if back { (c + n - 1) % n } else { (c + 1) % n };
    let label = |id: u16| firered_native_prototype::learn::move_label(data, id);
    match (team.mode.clone(), press) {
        (Mode::Remember(c), Press::Up) => team.mode = Mode::Remember(step(c, list.len(), true)),
        (Mode::Remember(c), Press::Down) => team.mode = Mode::Remember(step(c, list.len(), false)),
        (Mode::Remember(_), Press::Back) => team.mode = Mode::Summary(2),
        (Mode::Remember(c), Press::Confirm) => {
            let Some(&mv) = list.get(c) else {
                team.mode = Mode::Summary(2);
                return;
            };
            if !runnable.contains(&mv) {
                super::sound_device::ask("menu.refuse");
                team.note = Some(format!("{} can't be used in battle in this version yet.", label(mv)));
            } else if m.moves.contains(&0) {
                if firered_native_prototype::learn::remember(data, m, mv, None).is_ok() {
                    team.note = Some(format!("{name} learned {}!", label(mv)));
                    team.mode = Mode::Remember(0);
                }
            } else {
                team.mode = Mode::RememberForget(mv, 0);
            }
        }
        (Mode::RememberForget(mv, c), Press::Up) => team.mode = Mode::RememberForget(mv, step(c, 4, true)),
        (Mode::RememberForget(mv, c), Press::Down) => team.mode = Mode::RememberForget(mv, step(c, 4, false)),
        (Mode::RememberForget(..), Press::Back) => team.mode = Mode::Remember(0),
        (Mode::RememberForget(mv, c), Press::Confirm) => {
            if let Ok(Some(old)) = firered_native_prototype::learn::remember(data, m, mv, Some(c)) {
                team.note = Some(format!("{name} forgot {}. {name} learned {}!", label(old), label(mv)));
                team.mode = Mode::Remember(0);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn party_order_picks_up_swaps_puts_back_and_closes() {
        // X / T (D-40): A picks up at once.
        let mut t = Team::default();
        t.open_at(true);
        assert_eq!(t.press(Press::Confirm, 3, "A"), Effect::None);
        assert_eq!(t.picked, Some(0));
        t.press(Press::Down, 3, "A");
        t.press(Press::Down, 3, "A");
        assert_eq!(t.press(Press::Confirm, 3, "A"), Effect::Swap(0, 2));
        assert_eq!(t.picked, None);
        // B with a slot picked up puts it back and keeps the screen open; B again closes.
        t.press(Press::Confirm, 3, "A");
        t.press(Press::Back, 3, "A");
        assert!(t.open && t.picked.is_none());
        t.press(Press::Back, 3, "A");
        assert!(!t.open);
        // The cursor wraps; Esc always closes, even with a slot picked up.
        t.open_at(true);
        t.press(Press::Up, 6, "A");
        assert_eq!(t.cursor, 5);
        t.press(Press::Confirm, 6, "A");
        t.press(Press::Close, 6, "A");
        assert!(!t.open && t.picked.is_none());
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
        // SUMMARY: three pages, left and right wrap; LB and RB step Pokemon; B back to the actions.
        t.press(Press::Confirm, 3, "SKY");
        t.press(Press::Confirm, 3, "SKY");
        assert_eq!(t.mode, Mode::Summary(0));
        t.press(Press::Left, 3, "SKY");
        assert_eq!(t.mode, Mode::Summary(2));
        t.press(Press::Next, 3, "SKY");
        assert_eq!(t.cursor, 1);
        t.press(Press::Back, 3, "SKY");
        assert_eq!(t.mode, Mode::Actions(0));
        // SWITCH picks the card up; A on another swaps.
        t.press(Press::Down, 3, "SKY");
        assert_eq!(t.mode, Mode::Actions(0), "a row is not moved by up and down");
        t.press(Press::Right, 3, "SKY");
        t.press(Press::Confirm, 3, "SKY");
        assert_eq!((t.mode.clone(), t.picked), (Mode::List, Some(1)));
        t.press(Press::Up, 3, "SKY");
        assert_eq!(t.press(Press::Confirm, 3, "SKY"), Effect::Swap(1, 0));
        // NICKNAME: the entry opens with the shown name; Esc there leaves it, not the screen.
        t.press(Press::Confirm, 3, "SKY");
        t.press(Press::Right, 3, "SKY");
        t.press(Press::Right, 3, "SKY");
        t.press(Press::Confirm, 3, "SKY");
        assert!(t.naming());
        t.press(Press::Close, 3, "SKY");
        assert!(t.naming(), "Esc and T go to the entry, not the screen");
        assert_eq!(t.name_press(name_entry::Press::Delete), Effect::None);
        assert_eq!(t.name_press(name_entry::Press::Type('E')), Effect::None);
        assert_eq!(t.name_press(name_entry::Press::Finish), Effect::Rename(0, Some("SKE".into())));
        assert_eq!(t.mode, Mode::Actions(2));
        // CANCEL goes back to the cards.
        t.press(Press::Right, 3, "SKE");
        t.press(Press::Confirm, 3, "SKE");
        assert_eq!(t.mode, Mode::List);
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
}
